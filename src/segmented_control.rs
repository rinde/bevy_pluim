//! `SegmentedControl`: a track of segments, one per item of a [`Selection`], that picks one.
//! A segment shows the item's text, an icon, or both.

use std::sync::Arc;

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::picking::hover::Hovered;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Selected};
use bevy::ui_widgets::{Activate, Button};

use crate::HoverLock;
use crate::button::restyle_on;
use crate::disabled::restyle_owner_on;
use crate::focus::{
    AccessibilitySync, RovingGroup, RovingItem, TabStop, sync_label, sync_role, sync_toggled,
};
use crate::indicator::{self, Indicator};
use crate::list::{NoteViewOf, NoteViews, sync_selected};
use crate::select::{
    ChangedItems, ChangedRows, Item, Selection, SelectionParam, SelectionValue, StructureChanges,
    items_change, items_in_order,
};
use crate::theme::{Theme, ThemeColors};
use crate::tooltip::{OwnedTooltip, Tooltip};

const SEGMENT_HEIGHT: f32 = 28.0;
const SEGMENT_MIN_WIDTH: f32 = 40.0;
const SEGMENT_SIDE_PADDING: f32 = 10.0;
const TRACK_PADDING: f32 = 3.0;
const SEGMENT_GAP: f32 = 2.0;
const SEGMENT_ICON_SIZE: f32 = 16.0;
const SEGMENT_ICON_GAP: f32 = 6.0;
const SEGMENT_FONT_SIZE: f32 = 13.0;

/// Registers the systems and observers of [`SegmentedControl`].
#[derive(Debug, Copy, Clone)]
pub struct SegmentedControlPlugin;

impl Plugin for SegmentedControlPlugin {
    fn build(&self, app: &mut App) {
        restyle_on::<SegmentedControl, InteractionDisabled, _>(app, theme_segmented_controls);
        restyle_owner_on(app, Segment::owner, theme_segmented_controls);
        app.add_systems(
            Update,
            (
                (|| None::<Entity>)
                    .pipe(theme_segmented_controls)
                    .run_if(resource_changed::<Theme>),
                sync_control_views.run_if(any_with_component::<SegmentedControl>),
                selection_change,
                sync_icons,
                sync_label_text,
                hover_change,
                indicator::spawn::<SegmentIndicator, SegmentedControl>,
                indicator::animate::<SegmentIndicator, SegmentedControl, Segment>,
            )
                .chain()
                .after(items_change),
        )
        .add_systems(PostUpdate, sync_accessibility.in_set(AccessibilitySync))
        .add_observer(on_insert_selection)
        .add_observer(on_insert_control)
        .register_type::<SegmentedControl>()
        .register_type::<Segment>()
        .register_type::<SegmentIndicator>()
        .register_type::<SegmentIcon>()
        .register_type::<SegmentLabels>()
        .register_type::<ItemIcon>();
    }
}

fn own_node() -> Node {
    Node {
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        align_self: AlignSelf::FlexStart,
        padding: UiRect::all(Val::Px(TRACK_PADDING)),
        column_gap: Val::Px(SEGMENT_GAP),
        ..default()
    }
}

/// A track of segments that picks one item.
///
/// Give it a [`Selection`] of [`SelectionValue::One`]
/// over [`Item<String>`]s; it shows one [`Segment`] per item. Over a
/// [`SelectionValue::ZeroOrOne`] it is clearable:
/// activating the picked segment picks nothing, and no indicator is shown.
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use bevy_pluim::segmented_control::SegmentedControl;
/// # use bevy_pluim::select::{Item, Selection};
/// fn setup(mut commands: Commands) {
///     commands.spawn((
///         SegmentedControl,
///         Selection::builder()
///             .one()
///             .build_with_items(["Auto", "Manual"].map(Item::new)),
///     ));
/// }
/// ```
///
/// A segment shows its item's text, and an [`ItemIcon`] before it when the item has one.
#[derive(Component, Debug, Copy, Clone, Default, Reflect)]
#[reflect(Component)]
#[component(on_insert = Self::on_insert, on_add = Self::on_add)]
#[require(
    Name::new("SegmentedControl"),
    Node = own_node(),
    BackgroundColor::default(),
    SegmentLabels,
    RovingGroup = RovingGroup::radio(),
    AccessibilityNode = AccessibilityNode::from(accesskit::Node::new(Role::RadioGroup)),
)]
pub struct SegmentedControl;

impl SegmentedControl {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(
            world,
            context.entity,
            own_node(),
            padding,
            column_gap,
            align_items
        );
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(theme_segmented_controls, Some(context.entity));
    }
}

/// An icon for the segment of an item of a [`SegmentedControl`], put on the item entity.
///
/// The image is white on transparent, like those of [`Icon`](crate::icon::Icon).
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
#[component(summary_tick)]
pub struct ItemIcon(pub Handle<Image>);

/// Whether the segments of a [`SegmentedControl`] show their text next to their icon.
///
/// Only items with an [`ItemIcon`] are affected; hidden text goes to a [`Tooltip`].
#[derive(Component, Debug, Copy, Clone, Default, PartialEq, Eq, Reflect)]
#[reflect(Component)]
pub enum SegmentLabels {
    /// The text is shown, after the icon if there is one.
    #[default]
    Shown,
    /// Segments with an icon show the icon alone.
    Hidden,
}

/// The icon of a [`Segment`] whose item has an [`ItemIcon`].
#[derive(Component, Debug, Copy, Clone, Default, Reflect)]
#[reflect(Component)]
#[require(Name::new("SegmentIcon"))]
pub struct SegmentIcon;

/// One segment of a [`SegmentedControl`]: a button showing one item.
///
/// Read its fields with [`item`](Self::item) and [`owner`](Self::owner).
///
/// ```compile_fail
/// use bevy_pluim::segmented_control::Segment;
/// # let (item, control) = (bevy::prelude::Entity::PLACEHOLDER, bevy::prelude::Entity::PLACEHOLDER);
/// let _ = Segment { item, owner: control };
/// ```
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::segmented_control::Segment;
/// fn change(mut segments: Query<&mut Segment>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(immutable)]
#[require(
    Name::new("Segment"),
    Button,
    Hovered,
    TabStop,
    BackgroundColor::default()
)]
pub struct Segment {
    item: Entity,
    owner: Entity,
}

impl Segment {
    pub(crate) const fn new(item: Entity, owner: Entity) -> Self {
        Self { item, owner }
    }

    /// The item this segment shows and selects.
    #[must_use]
    pub const fn item(&self) -> Entity {
        self.item
    }

    /// The [`SegmentedControl`] this segment belongs to.
    #[must_use]
    pub const fn owner(&self) -> Entity {
        self.owner
    }
}

/// The highlight behind the selected [`Segment`] of a [`SegmentedControl`].
///
/// Read its control with [`owner`](Self::owner).
///
/// ```compile_fail
/// use bevy_pluim::segmented_control::SegmentIndicator;
/// # let control = bevy::prelude::Entity::PLACEHOLDER;
/// let _ = SegmentIndicator { owner: control };
/// ```
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::segmented_control::SegmentIndicator;
/// fn change(mut indicators: Query<&mut SegmentIndicator>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(immutable)]
#[require(Name::new("SegmentIndicator"), Node, BackgroundColor::default())]
pub struct SegmentIndicator {
    owner: Entity,
}

impl SegmentIndicator {
    /// The [`SegmentedControl`] this indicator belongs to.
    #[must_use]
    pub const fn owner(&self) -> Entity {
        self.owner
    }
}

impl Indicator for SegmentIndicator {
    fn of(owner: Entity) -> Self {
        Self { owner }
    }

    fn owner(&self) -> Entity {
        self.owner
    }
}

#[derive(Component, Debug, Copy, Clone)]
struct SegmentLabel;

/// The background and text color of a segment from its state.
pub(crate) const fn segment_colors(
    colors: &ThemeColors,
    selected: bool,
    hovered: bool,
) -> (Color, Color) {
    if selected {
        (colors.segmented_selected, colors.segmented_selected_text)
    } else if hovered {
        (colors.segmented_track, colors.text_primary)
    } else {
        (colors.segmented_track, colors.text_secondary)
    }
}

fn on_activate(t: On<Activate>, segments: Query<&Segment>, mut selections: SelectionParam) {
    let Ok(segment) = segments.get(t.event().entity) else {
        return;
    };
    selections.pick(segment.owner(), Some(segment.item()), |selection| {
        if is_clearable(selection) && selection.is_selected(segment.item()) {
            selection.clear()
        } else {
            selection.set_selection([segment.item()])
        }
    });
}

/// Whether activating the picked segment un-picks it: a selection of zero or one.
const fn is_clearable(selection: &SelectionValue) -> bool {
    matches!(selection, SelectionValue::ZeroOrOne(_))
}

fn owner_is_clearable(selections: &SelectionParam, owner: Entity) -> bool {
    selections.get(owner).is_some_and(is_clearable)
}

/// Writes `styled` into `node` only on a difference: any write lays the tree out again.
fn set_node(node: &mut Mut<Node>, styled: Node) {
    node.set_if_neq(styled);
}

fn style_control(theme: &Theme, mut node: Mut<Node>, mut background: Mut<BackgroundColor>) {
    let mut styled = node.clone();
    styled.border_radius = BorderRadius::all(theme.control_radius);
    set_node(&mut node, styled);
    background.set_if_neq(BackgroundColor(theme.colors().segmented_track));
}

fn style_segment(theme: &Theme, mut node: Mut<Node>, mut background: Mut<BackgroundColor>) {
    let mut styled = node.clone();
    styled.height = Val::Px(SEGMENT_HEIGHT);
    styled.min_width = Val::Px(SEGMENT_MIN_WIDTH);
    styled.padding = UiRect::axes(Val::Px(SEGMENT_SIDE_PADDING), Val::ZERO);
    styled.align_items = AlignItems::Center;
    styled.justify_content = JustifyContent::Center;
    styled.column_gap = Val::Px(SEGMENT_ICON_GAP);
    styled.border_radius = BorderRadius::all(theme.control_radius);
    set_node(&mut node, styled);
    background.set_if_neq(BackgroundColor(Color::NONE));
}

fn style_indicator(theme: &Theme, mut node: Mut<Node>, mut background: Mut<BackgroundColor>) {
    let mut styled = node.clone();
    styled.border_radius = BorderRadius::all(theme.control_radius);
    set_node(&mut node, styled);
    background.set_if_neq(BackgroundColor(theme.colors().segmented_selected));
}

fn style_label(
    theme: &Theme,
    ink: Color,
    mut text_color: Mut<TextColor>,
    mut text_font: Mut<TextFont>,
) {
    text_color.set_if_neq(TextColor(ink));
    text_font.set_if_neq(TextFont {
        font: theme.body_font.clone().into(),
        font_size: Theme::font_size(SEGMENT_FONT_SIZE),
        weight: FontWeight::SEMIBOLD,
        ..default()
    });
}

/// Themes one control with `Some(control)`, or all of them with `None`.
fn theme_segmented_controls(
    control_id: In<Option<Entity>>,
    theme: Res<Theme>,
    selections: SelectionParam,
    children: Query<&Children>,
    mut controls: Query<
        (Entity, &mut Node, &mut BackgroundColor),
        (
            With<SegmentedControl>,
            Without<Segment>,
            Without<SegmentIndicator>,
        ),
    >,
    mut segments: Query<
        (&Segment, &mut Node, &mut BackgroundColor),
        (Without<SegmentedControl>, Without<SegmentIndicator>),
    >,
    mut indicators: Query<
        (&SegmentIndicator, &mut Node, &mut BackgroundColor),
        (Without<SegmentedControl>, Without<Segment>),
    >,
    mut labels: Query<(&ChildOf, &mut TextColor, &mut TextFont), With<SegmentLabel>>,
    mut icons: Query<(&ChildOf, &mut ImageNode), With<SegmentIcon>>,
    states: Query<(&Segment, &Hovered, Has<InteractionDisabled>)>,
    hover_lock: Res<HoverLock>,
) {
    let ink_of = |segment: &Segment, hovered: &Hovered, disabled: bool| {
        if disabled {
            return theme.colors().text_disabled;
        }
        let selected = selections
            .get(segment.owner())
            .is_some_and(|selection| selection.is_selected(segment.item()));
        segment_colors(theme.colors(), selected, hover_lock.hovered(*hovered)).1
    };

    if let Some(id) = control_id.0 {
        let Ok((_, node, background)) = controls.get_mut(id) else {
            return;
        };
        style_control(&theme, node, background);
        let Ok(kids) = children.get(id) else {
            return;
        };
        for kid in kids.iter() {
            if let Ok((indicator, node, background)) = indicators.get_mut(kid) {
                if indicator.owner() == id {
                    style_indicator(&theme, node, background);
                }
                continue;
            }
            let Ok((segment, node, background)) = segments.get_mut(kid) else {
                continue;
            };
            if segment.owner() != id {
                continue;
            }
            style_segment(&theme, node, background);
            let Ok((_, hovered, disabled)) = states.get(kid) else {
                continue;
            };
            let ink = ink_of(segment, hovered, disabled);
            let Ok(grandkids) = children.get(kid) else {
                continue;
            };
            for grandkid in grandkids.iter() {
                if let Ok((_, text_color, text_font)) = labels.get_mut(grandkid) {
                    style_label(&theme, ink, text_color, text_font);
                }
                if let Ok((_, mut image)) = icons.get_mut(grandkid)
                    && image.color != ink
                {
                    image.color = ink;
                }
            }
        }
        return;
    }

    for (_, node, background) in &mut controls {
        style_control(&theme, node, background);
    }
    for (_, node, background) in &mut segments {
        style_segment(&theme, node, background);
    }
    for (_, node, background) in &mut indicators {
        style_indicator(&theme, node, background);
    }
    for (child_of, text_color, text_font) in &mut labels {
        let Ok((segment, hovered, disabled)) = states.get(child_of.parent()) else {
            continue;
        };
        let ink = ink_of(segment, hovered, disabled);
        style_label(&theme, ink, text_color, text_font);
    }
    for (child_of, mut image) in &mut icons {
        let Ok((segment, hovered, disabled)) = states.get(child_of.parent()) else {
            continue;
        };
        let ink = ink_of(segment, hovered, disabled);
        if image.color != ink {
            image.color = ink;
        }
    }
}

/// Keeps each segment's icon, text visibility and tooltip in step with its [`ItemIcon`] and [`SegmentLabels`].
fn sync_icons(
    changed_icons: ChangedRows<ItemIcon>,
    mut removed_icons: RemovedComponents<ItemIcon>,
    changed_labels: Query<&Children, (With<SegmentedControl>, Changed<SegmentLabels>)>,
    changed_items: ChangedItems<String>,
    views_of_item: Query<&NoteViews>,
    added: Query<Entity, Added<Segment>>,
    segments: Query<(
        &Segment,
        Option<&Tooltip>,
        Option<&OwnedTooltip>,
        Option<&Children>,
    )>,
    item_icons: Query<&ItemIcon>,
    items: Query<&Item<String>>,
    controls: Query<&SegmentLabels>,
    mut icons: Query<&mut ImageNode, With<SegmentIcon>>,
    mut labels: Query<&mut Node, With<SegmentLabel>>,
    mut commands: Commands,
) {
    let mut affected: EntityHashSet = added.iter().collect();
    affected.extend(changed_labels.iter().flat_map(RelationshipTarget::iter));
    for item in removed_icons
        .read()
        .chain(changed_icons.iter())
        .chain(changed_items.iter().map(|(item, _)| item))
    {
        if let Ok(views) = views_of_item.get(item) {
            affected.extend(views.iter());
        }
    }
    let mut restyle = EntityHashSet::default();
    for segment_id in affected {
        let Ok((segment, tooltip, owned, children)) = segments.get(segment_id) else {
            continue;
        };
        let children = children.map_or(&[][..], |c| &c[..]);
        let icon = item_icons.get(segment.item()).ok();
        let hidden = controls
            .get(segment.owner())
            .is_ok_and(|labels| *labels == SegmentLabels::Hidden)
            && icon.is_some();
        let existing_id = children.iter().copied().find(|c| icons.contains(*c));
        match (icon, existing_id) {
            (Some(icon), Some(id)) => {
                if let Ok(mut image) = icons.get_mut(id)
                    && image.image != icon.0
                {
                    image.image = icon.0.clone();
                }
            }
            (Some(icon), None) => {
                let id = commands
                    .spawn((
                        SegmentIcon,
                        ImageNode::new(icon.0.clone()),
                        Node {
                            width: Val::Px(SEGMENT_ICON_SIZE),
                            height: Val::Px(SEGMENT_ICON_SIZE),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .id();
                commands.entity(segment_id).insert_children(0, &[id]);
                restyle.insert(segment.owner());
            }
            (None, Some(id)) => {
                commands.entity(id).despawn();
            }
            (None, None) => {}
        }
        let display = if hidden { Display::None } else { Display::Flex };
        for &child in children {
            if let Ok(mut node) = labels.get_mut(child)
                && node.display != display
            {
                node.display = display;
            }
        }
        // A tooltip with other text is the app's: leave it.
        let owned = match (owned, tooltip) {
            (Some(owned), Some(tooltip)) if owned.0 == tooltip.text => true,
            (Some(_), _) => {
                commands.entity(segment_id).remove::<OwnedTooltip>();
                false
            }
            (None, _) => false,
        };
        if hidden {
            if let Ok(item) = items.get(segment.item())
                && (tooltip.is_none() || owned)
                && tooltip.is_none_or(|t| t.text != item.data)
            {
                commands.entity(segment_id).insert((
                    Tooltip::new(item.data.clone()),
                    OwnedTooltip(item.data.clone()),
                ));
            }
        } else if owned {
            commands
                .entity(segment_id)
                .remove::<(Tooltip, OwnedTooltip)>();
        }
    }
    for control in restyle {
        commands.run_system_cached_with(theme_segmented_controls, Some(control));
    }
}

/// Shows the current text of each segment's item.
fn sync_label_text(
    changed_items: ChangedItems<String>,
    items: Query<(&Item<String>, &NoteViews)>,
    segments: Query<&Children, With<Segment>>,
    mut labels: Query<&mut Text, With<SegmentLabel>>,
) {
    for (item, views) in changed_items
        .iter()
        .filter_map(|(item, _)| items.get(item).ok())
    {
        for children in views.iter().filter_map(|view| segments.get(view).ok()) {
            for &child in children {
                if let Ok(mut text) = labels.get_mut(child)
                    && text.0 != item.data
                {
                    text.0.clone_from(&item.data);
                }
            }
        }
    }
}

/// Keeps the control a radio group and each segment a radio button, or a group of toggle buttons when clearable. Run after Bevy's button sync.
fn sync_accessibility(
    mut controls: ParamSet<(
        Query<
            (&mut AccessibilityNode, Entity),
            (
                With<SegmentedControl>,
                Without<Segment>,
                Changed<AccessibilityNode>,
            ),
        >,
        Query<&mut AccessibilityNode, (With<SegmentedControl>, Without<Segment>)>,
    )>,
    all_controls: Query<Entity, With<SegmentedControl>>,
    mut segments: ParamSet<(
        Query<
            (&Segment, &mut AccessibilityNode, Has<Selected>),
            Or<(
                Changed<AccessibilityNode>,
                Changed<Segment>,
                Added<Selected>,
            )>,
        >,
        Query<(&Segment, &mut AccessibilityNode, Has<Selected>)>,
    )>,
    items: Query<&Item<String>>,
    changed_items: ChangedItems<String>,
    views_of_item: Query<&NoteViews>,
    changed_selections: Query<Entity, Changed<Selection>>,
    children: Query<&Children>,
    selections: SelectionParam,
    mut deselected: RemovedComponents<Selected>,
) {
    for (mut node, entity) in &mut controls.p0() {
        sync_role(
            &mut node,
            control_role(owner_is_clearable(&selections, entity)),
        );
    }
    for (segment, mut node, selected) in &mut segments.p0() {
        let clearable = owner_is_clearable(&selections, segment.owner());
        sync_segment(segment, &mut node, selected, clearable, &items);
    }
    let changed_selections: EntityHashSet = changed_selections.iter().collect();
    if !changed_selections.is_empty() {
        for control in &all_controls {
            if !selections.is_changed(control, |e| changed_selections.contains(&e)) {
                continue;
            }
            let clearable = owner_is_clearable(&selections, control);
            if let Ok(mut node) = controls.p1().get_mut(control) {
                sync_role(&mut node, control_role(clearable));
            }
            let mut all = segments.p1();
            for child in children
                .get(control)
                .into_iter()
                .flat_map(RelationshipTarget::iter)
            {
                if let Ok((segment, mut node, selected)) = all.get_mut(child) {
                    sync_segment(segment, &mut node, selected, clearable, &items);
                }
            }
        }
    }
    let mut touched: EntityHashSet = deselected.read().collect();
    for (item, _) in changed_items.iter() {
        if let Ok(views) = views_of_item.get(item) {
            touched.extend(views.iter());
        }
    }
    if touched.is_empty() {
        return;
    }
    let mut all = segments.p1();
    for entity in touched {
        if let Ok((segment, mut node, selected)) = all.get_mut(entity) {
            let clearable = owner_is_clearable(&selections, segment.owner());
            sync_segment(segment, &mut node, selected, clearable, &items);
        }
    }
}

const fn control_role(clearable: bool) -> Role {
    if clearable {
        Role::Group
    } else {
        Role::RadioGroup
    }
}

fn sync_segment(
    segment: &Segment,
    node: &mut Mut<AccessibilityNode>,
    selected: bool,
    clearable: bool,
    items: &Query<&Item<String>>,
) {
    if let Ok(item) = items.get(segment.item()) {
        sync_label(node, &item.data);
    }
    sync_role(
        node,
        if clearable {
            Role::Button
        } else {
            Role::RadioButton
        },
    );
    sync_toggled(node, Some(selected));
}

fn hover_change(segments: Query<&Segment, Changed<Hovered>>, mut commands: Commands) {
    // A new segment counts as changed: restyle each control once, not once per segment.
    let controls: EntityHashSet = segments.iter().map(Segment::owner).collect();
    for control in controls {
        commands.run_system_cached_with(theme_segmented_controls, Some(control));
    }
}

/// Keeps [`Selected`] and the colors of the segments in step with the selection.
fn selection_change(
    changed: Query<Entity, Changed<Selection>>,
    controls: Query<(Entity, Option<&Children>), With<SegmentedControl>>,
    segments: Query<(&Segment, Has<Selected>)>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    let changed: EntityHashSet = changed.iter().collect();
    if changed.is_empty() {
        return;
    }
    for (control, children) in &controls {
        if !selections.is_changed(control, |e| changed.contains(&e)) {
            continue;
        }
        let Some(selection) = selections.get(control) else {
            continue;
        };
        for child in children.into_iter().flat_map(RelationshipTarget::iter) {
            let Ok((segment, was_selected)) = segments.get(child) else {
                continue;
            };
            sync_selected(
                &mut commands,
                child,
                was_selected,
                selection.is_selected(segment.item()),
            );
        }
        commands.run_system_cached_with(theme_segmented_controls, Some(control));
    }
}

fn sync_control_views(
    mut changes: StructureChanges<SegmentedControl, String>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    for control in changes.affected(&selections) {
        commands.run_system_cached_with(sync_segments, control);
    }
}

/// Spawns, drops and orders the segments of `control_ref` to match its items.
fn sync_segments(
    control_ref: In<Entity>,
    items_query: Query<&Item<String>>,
    controls: Query<Option<&Children>, With<SegmentedControl>>,
    segments: Query<(Entity, &Segment)>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    let control_ref = &control_ref.0;
    let Ok(children) = controls.get(*control_ref) else {
        return;
    };
    let selection = selections.get(*control_ref);
    let items = selections
        .get_items(*control_ref)
        .map_or(&[][..], |(_, items)| items);
    if children
        .into_iter()
        .flat_map(RelationshipTarget::iter)
        .filter_map(|c| segments.get(c).ok())
        .map(|(_, segment)| segment.item())
        .eq(items
            .iter()
            .copied()
            .filter(|item| items_query.contains(*item)))
    {
        return;
    }

    let wanted: HashSet<Entity> = items
        .iter()
        .copied()
        .filter(|item| items_query.contains(*item))
        .collect();
    let mut shown = HashSet::new();
    for (segment_id, segment) in children
        .into_iter()
        .flat_map(RelationshipTarget::iter)
        .filter_map(|c| segments.get(c).ok())
    {
        if !wanted.contains(&segment.item()) || !shown.insert(segment.item()) {
            commands.entity(segment_id).despawn();
        }
    }

    for &item_ref in items.iter().filter(|item_ref| !shown.contains(*item_ref)) {
        let Ok(item) = items_query.get(item_ref) else {
            continue;
        };
        let is_selected = selection.is_some_and(|selection| selection.is_selected(item_ref));
        commands.entity(*control_ref).with_children(|spawner| {
            let mut segment = spawner.spawn((
                Segment::new(item_ref, *control_ref),
                RovingItem::new(*control_ref, item_ref),
                NoteViewOf::new(item_ref),
                Node::default(),
            ));
            segment.observe(on_activate).with_children(|parent| {
                parent.spawn((Text::new(item.data.clone()), SegmentLabel, Pickable::IGNORE));
            });
            if is_selected {
                segment.insert(Selected);
            }
        });
    }
    commands.run_system_cached_with(
        order_segments,
        SegmentOrder {
            control_ref: *control_ref,
            items: items.into(),
        },
    );
    commands.run_system_cached_with(theme_segmented_controls, Some(*control_ref));
}

struct SegmentOrder {
    control_ref: Entity,
    items: Arc<[Entity]>,
}

/// Puts the segments of a control in the order of its items, before the indicator.
fn order_segments(
    input: In<SegmentOrder>,
    controls: Query<&Children, With<SegmentedControl>>,
    segments: Query<&Segment>,
    mut commands: Commands,
) {
    let SegmentOrder { control_ref, items } = &*input;
    let Ok(children) = controls.get(*control_ref) else {
        return;
    };
    let wanted = items_in_order(children.iter(), items, |child| {
        segments.get(child).ok().map(Segment::item)
    });
    if !wanted.iter().copied().eq(children.iter()) {
        commands.entity(*control_ref).replace_children(&wanted);
    }
}

fn on_insert_selection(t: On<Insert<Selection>>, mut commands: Commands) {
    commands.run_system_cached_with(sync_segments, t.event().event_target());
}

/// A control inserted after its selection and items builds its segments now.
fn on_insert_control(t: On<Insert<SegmentedControl>>, mut commands: Commands) {
    commands.run_system_cached_with(sync_segments, t.event().event_target());
}
