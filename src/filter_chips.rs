//! `FilterChips`: a wrapping row of pill-shaped options with optional counts.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{Activate, Button};
use itertools::Either;

use crate::HoverLock;
use crate::button::restyle_on;
use crate::focus::{
    AccessibilitySync, RovingGroup, RovingItem, TabStop, sync_label, sync_role, sync_toggled,
};
use crate::select::{
    ChangedItems, Item, Selection, SelectionParam, StructureChanges, order_views, plan_views,
};
use crate::theme::{Theme, ThemeColors};

const CHIP_HEIGHT: f32 = 30.0;
const CHIP_PADDING: f32 = 11.0;
const CHIP_GAP: f32 = 6.0;
const COUNT_GAP: f32 = 5.0;
const COUNT_ALPHA: f32 = 0.6;

/// Registers the systems and observers of [`FilterChips`].
#[derive(Copy, Clone, Debug)]
pub struct FilterChipsPlugin;

impl Plugin for FilterChipsPlugin {
    fn build(&self, app: &mut App) {
        restyle_on::<ChipView, InteractionDisabled, _>(app, theme_chips);
        app.register_type::<Item<Chip>>()
            .register_type::<Chip>()
            .register_type::<ChipView>()
            .add_systems(
                Update,
                (
                    sync_chips,
                    (|| None::<Entity>)
                        .pipe(theme_chips)
                        .run_if(resource_changed::<Theme>),
                    restyle_changed_chips,
                )
                    .chain(),
            )
            .add_systems(PostUpdate, sync_accessibility.in_set(AccessibilitySync))
            .add_observer(on_activate);
    }
}

fn own_node() -> Node {
    Node {
        flex_wrap: FlexWrap::Wrap,
        align_content: AlignContent::FlexStart,
        column_gap: Val::Px(CHIP_GAP),
        row_gap: Val::Px(CHIP_GAP),
        ..default()
    }
}

/// A wrapping row of pill-shaped options over a [`Selection`] of [`Item<Chip>`]s.
///
/// Put it on an entity with a selection of [`Chip`] items, or a [`Selection::Ref`] to one.
/// Use a `One` selection: activating the active chip changes nothing.
#[derive(Component, Debug, Copy, Clone, Default, Reflect)]
#[reflect(Component)]
#[component(on_add = Self::on_add)]
#[require(
    Name::new("FilterChips"),
    Node = own_node(),
    RovingGroup = RovingGroup::radio(),
    AccessibilityNode = AccessibilityNode::from(accesskit::Node::new(Role::RadioGroup)),
)]
pub struct FilterChips;

impl FilterChips {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(
            world,
            context.entity,
            own_node(),
            flex_wrap,
            align_content,
            column_gap,
            row_gap
        );
    }
}

/// What a chip of [`FilterChips`] shows: a label and an optional count.
#[derive(Debug, Clone, Eq, PartialEq, Reflect)]
pub struct Chip {
    /// The text of the chip.
    pub label: String,
    /// The number shown after the label, if any.
    pub count: Option<usize>,
}

impl Chip {
    /// A chip with only a label.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            count: None,
        }
    }

    /// A chip with a label and a count.
    pub fn with_count(label: impl Into<String>, count: usize) -> Self {
        Self {
            label: label.into(),
            count: Some(count),
        }
    }
}

/// One chip of a [`FilterChips`]: a pill that picks its item when it is activated.
///
/// Read its fields with [`item`](Self::item) and [`owner`](Self::owner).
///
/// ```compile_fail
/// use bevy_pluim::filter_chips::ChipView;
/// # let (item, chips) = (bevy::prelude::Entity::PLACEHOLDER, bevy::prelude::Entity::PLACEHOLDER);
/// let _ = ChipView { item, owner: chips };
/// ```
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::filter_chips::ChipView;
/// fn change(mut chips: Query<&mut ChipView>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(on_add = Self::on_add, immutable)]
pub struct ChipView {
    item: Entity,
    owner: Entity,
}

impl ChipView {
    pub(crate) const fn new(item: Entity, owner: Entity) -> Self {
        Self { item, owner }
    }

    /// The [`Item<Chip>`] this chip shows.
    #[must_use]
    pub const fn item(&self) -> Entity {
        self.item
    }

    /// The [`FilterChips`] this chip belongs to.
    #[must_use]
    pub const fn owner(&self) -> Entity {
        self.owner
    }
}

impl ChipView {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(theme_chips, Some(context.entity));
    }
}

/// The text children of a [`ChipView`], for reading.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::filter_chips::ChipRefs;
/// let _ = ChipRefs { label: Entity::PLACEHOLDER, count: Entity::PLACEHOLDER };
/// ```
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::filter_chips::ChipRefs;
/// fn change(mut refs: Query<&mut ChipRefs>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct ChipRefs {
    label: Entity,
    count: Entity,
}

impl ChipRefs {
    /// The label, marked [`ChipLabel`].
    #[must_use]
    pub const fn label(&self) -> Entity {
        self.label
    }

    /// The count, marked [`ChipCount`]; its text is empty when the chip has no count.
    #[must_use]
    pub const fn count(&self) -> Entity {
        self.count
    }
}

/// Marks the label text of a chip.
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
pub struct ChipLabel;

/// Marks the count text of a chip.
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
pub struct ChipCount;

/// Spawns, drops and orders the chips of a [`FilterChips`] to match its items.
fn sync_chips(
    mut changes: StructureChanges<FilterChips, Chip>,
    chips: Query<Option<&Children>, With<FilterChips>>,
    views: Query<&ChipView>,
    items: Query<&Item<Chip>>,
    selections: SelectionParam,
    theme: Res<Theme>,
    mut commands: Commands,
) {
    for chips_ref in changes.affected(&selections) {
        let Ok(children) = chips.get(chips_ref) else {
            continue;
        };
        let values = selections
            .get_items(chips_ref)
            .map_or(&[][..], |(_, values)| values);
        let wanted = values
            .iter()
            .copied()
            .filter(|item| items.contains(*item))
            .collect::<Vec<_>>();
        let children = children
            .into_iter()
            .flat_map(RelationshipTarget::iter)
            .collect::<Vec<_>>();
        let plan = plan_views(
            children
                .iter()
                .filter_map(|child| Some((*child, Some(views.get(*child).ok()?.item)))),
            &wanted,
        );
        if plan.stale.is_empty() && plan.slots.iter().all(Option::is_some) {
            let kept = plan.slots.iter().flatten().copied();
            if kept.clone().eq(children
                .iter()
                .copied()
                .filter(|child| views.contains(*child)))
            {
                continue;
            }
        }
        for view in &plan.stale {
            commands.entity(*view).despawn();
        }
        let chips_in_order = plan
            .slots
            .iter()
            .zip(&wanted)
            .map(|(kept, item)| {
                kept.unwrap_or_else(|| spawn_chip(&mut commands, &theme, chips_ref, *item))
            })
            .collect::<Vec<_>>();
        if let Some(ordered) = order_views(
            &children,
            |child| views.contains(child),
            &chips_in_order,
            &plan.stale,
        ) {
            commands.entity(chips_ref).replace_children(&ordered);
        }
    }
}

fn chip_font(theme: &Theme) -> TextFont {
    TextFont {
        font: theme.body_font.clone().into(),
        font_size: Theme::font_size(theme.font_size_chip),
        weight: FontWeight::MEDIUM,
        ..default()
    }
}

fn spawn_chip(commands: &mut Commands, theme: &Theme, chips: Entity, item: Entity) -> Entity {
    let chip = commands.spawn_empty().id();
    let label = commands
        .spawn((
            Text::new(""),
            ChipLabel,
            chip_font(theme),
            Pickable::IGNORE,
            ChildOf(chip),
        ))
        .id();
    let count = commands
        .spawn((
            Text::new(""),
            ChipCount,
            chip_font(theme),
            Pickable::IGNORE,
            ChildOf(chip),
        ))
        .id();
    commands.entity(chip).insert((
        Name::new("Chip"),
        ChipView::new(item, chips),
        RovingItem::new(chips, item),
        ChipRefs { label, count },
        Button,
        Hovered::default(),
        TabStop,
        Node {
            height: Val::Px(CHIP_HEIGHT),
            padding: UiRect::horizontal(Val::Px(CHIP_PADDING)),
            border: UiRect::all(theme.border_thickness),
            border_radius: BorderRadius::all(Val::Px(CHIP_HEIGHT / 2.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(Color::NONE),
        BorderColor::all(theme.colors().chip_border),
        ChildOf(chips),
    ));
    chip
}

#[derive(Debug, Copy, Clone, PartialEq)]
struct ChipStyle {
    background: Color,
    border: Color,
    text: Color,
}

/// The look of a chip from its state: active, hovered or at rest.
const fn chip_style(
    colors: &ThemeColors,
    active: bool,
    hovered: bool,
    disabled: bool,
) -> ChipStyle {
    if disabled {
        ChipStyle {
            text: colors.text_disabled,
            ..chip_style(colors, active, false, false)
        }
    } else if active {
        ChipStyle {
            background: colors.chip_on,
            border: colors.chip_on,
            text: colors.chip_on_ink,
        }
    } else {
        ChipStyle {
            background: Color::NONE,
            border: colors.chip_border,
            text: if hovered {
                colors.text_primary
            } else {
                colors.text_secondary
            },
        }
    }
}

/// Puts the text, colors and fonts of one chip, or of every chip when `chip` is `None`, in step with its state.
fn theme_chips(
    chip: In<Option<Entity>>,
    theme: Res<Theme>,
    selections: SelectionParam,
    items: Query<&Item<Chip>>,
    mut views: Query<(
        &ChipView,
        &ChipRefs,
        &Hovered,
        Has<InteractionDisabled>,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut texts: Query<(&mut Text, &mut TextColor, &mut TextFont, &mut Node)>,
    hover_lock: Res<HoverLock>,
) {
    let chips = match chip.0 {
        Some(id) => Either::Left(views.get_mut(id).into_iter()),
        None => Either::Right(views.iter_mut()),
    };
    for (view, refs, hovered, disabled, mut background, mut border) in chips {
        let Ok(item) = items.get(view.item) else {
            continue;
        };
        let active = selections
            .get(view.owner())
            .is_some_and(|selection| selection.is_selected(view.item));
        let hovered = hover_lock.hovered(*hovered);
        let style = chip_style(theme.colors(), active, hovered, disabled);
        background.set_if_neq(BackgroundColor(style.background));
        border.set_if_neq(BorderColor::all(style.border));

        let count_text = item
            .data
            .count
            .map_or_else(String::new, |count| count.to_string());
        let parts = [
            (refs.label, item.data.label.as_str(), style.text, Val::ZERO),
            (
                refs.count,
                count_text.as_str(),
                style.text.with_alpha(COUNT_ALPHA),
                if item.data.count.is_some() {
                    Val::Px(COUNT_GAP)
                } else {
                    Val::ZERO
                },
            ),
        ];
        for (entity, string, color, margin) in parts {
            let Ok((mut text, mut text_color, mut font, mut node)) = texts.get_mut(entity) else {
                continue;
            };
            if text.0 != string {
                string.clone_into(&mut text.0);
            }
            text_color.set_if_neq(TextColor(color));
            if node.margin.left != margin {
                node.margin.left = margin;
            }
            // Write only on a difference: any write lays the tree out again.
            font.set_if_neq(chip_font(&theme));
        }
    }
}

/// Restyles the chips whose hover, [`Chip`] or selection changed.
fn restyle_changed_chips(
    hovered: Query<Entity, (With<ChipView>, Changed<Hovered>)>,
    rows: Query<(Entity, &Children), With<FilterChips>>,
    views: Query<&ChipView>,
    changed_items: ChangedItems<Chip>,
    changed_selections: Query<Entity, Changed<Selection>>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    let changed_selections: EntityHashSet = changed_selections.iter().collect();
    let changed_item_entities: EntityHashSet = changed_items.iter().map(|(item, _)| item).collect();
    let changed_item_owners: EntityHashSet = changed_items
        .iter()
        .filter_map(|(_, owner)| owner)
        .collect();
    let mut restyle = EntityHashSet::default();
    restyle.extend(&hovered);
    if !changed_selections.is_empty() || !changed_item_entities.is_empty() {
        for (row, children) in &rows {
            let selection_changed = !changed_selections.is_empty()
                && selections.is_changed(row, |e| changed_selections.contains(&e));
            let items_changed = !selection_changed
                && !changed_item_entities.is_empty()
                && selections
                    .sources_of(row)
                    .is_some_and(|(_, items)| changed_item_owners.contains(&items));
            if !selection_changed && !items_changed {
                continue;
            }
            for chip in children {
                let Ok(view) = views.get(*chip) else {
                    continue;
                };
                if selection_changed || changed_item_entities.contains(&view.item) {
                    restyle.insert(*chip);
                }
            }
        }
    }
    for chip in restyle {
        commands.run_system_cached_with(theme_chips, Some(chip));
    }
}

fn accessible_name(chip: &Chip) -> String {
    chip.count.map_or_else(
        || chip.label.clone(),
        |count| format!("{} {count}", chip.label),
    )
}

/// Keeps the row a radio group and each chip a radio button. Run after Bevy's button sync.
fn sync_accessibility(
    mut rows: Query<
        &mut AccessibilityNode,
        (
            With<FilterChips>,
            Without<ChipView>,
            Changed<AccessibilityNode>,
        ),
    >,
    mut chips: ParamSet<(
        Query<
            (&ChipView, &mut AccessibilityNode),
            Or<(Changed<AccessibilityNode>, Changed<ChipView>)>,
        >,
        Query<(&ChipView, &mut AccessibilityNode)>,
    )>,
    items: Query<&Item<Chip>>,
    selections: SelectionParam,
    mut changes: StructureChanges<FilterChips, Chip>,
) {
    for mut node in &mut rows {
        sync_role(&mut node, Role::RadioGroup);
    }
    for (view, mut node) in &mut chips.p0() {
        sync_chip(view, &mut node, &items, &selections);
    }
    let affected: EntityHashSet = changes.affected(&selections).into_iter().collect();
    if affected.is_empty() {
        return;
    }
    for (view, mut node) in &mut chips.p1() {
        if affected.contains(&view.owner()) {
            sync_chip(view, &mut node, &items, &selections);
        }
    }
}

fn sync_chip(
    view: &ChipView,
    node: &mut Mut<AccessibilityNode>,
    items: &Query<&Item<Chip>>,
    selections: &SelectionParam,
) {
    let Ok(item) = items.get(view.item) else {
        return;
    };
    let active = selections
        .get(view.owner())
        .is_some_and(|selection| selection.is_selected(view.item));
    sync_role(node, Role::RadioButton);
    sync_label(node, &accessible_name(&item.data));
    sync_toggled(node, Some(active));
}

/// Picks the chip that was used.
///
/// Relies on `toggle_selected` leaving the active chip of a `One` selection alone.
fn on_activate(t: On<Activate>, views: Query<&ChipView>, mut selections: SelectionParam) {
    let Ok(view) = views.get(t.event().event_target()) else {
        return;
    };
    selections.pick(view.owner(), Some(view.item), |selection| {
        selection.toggle_selected(view.item)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS};

    #[test]
    fn a_chip_is_named_after_its_label_and_its_count_without_a_trailing_space() {
        assert_eq!(accessible_name(&Chip::new("All")), "All");
        assert_eq!(accessible_name(&Chip::with_count("All", 4)), "All 4");
    }

    #[test]
    fn the_active_chip_is_filled_and_the_others_are_outlined() {
        for colors in [DEFAULT_LIGHT_THEME_COLORS, DEFAULT_DARK_THEME_COLORS] {
            let active = chip_style(&colors, true, false, false);
            assert_eq!(active.background, colors.chip_on);
            assert_eq!(active.text, colors.chip_on_ink);
            let rest = chip_style(&colors, false, false, false);
            assert_eq!(rest.background, Color::NONE);
            assert_eq!(rest.border, colors.chip_border);
            assert_eq!(rest.text, colors.text_secondary);
        }
    }

    #[test]
    fn hovering_a_chip_that_is_not_active_makes_its_text_primary() {
        let colors = DEFAULT_LIGHT_THEME_COLORS;
        assert_eq!(
            chip_style(&colors, false, true, false).text,
            colors.text_primary
        );
        assert_eq!(
            chip_style(&colors, true, true, false),
            chip_style(&colors, true, false, false)
        );
    }
}
