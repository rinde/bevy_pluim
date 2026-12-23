//! `Combo`: a button that opens a [`List`] in a [`Float`].

use bevy::a11y::AccessibilityNode;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui_widgets::{ReselectListRow, ValueChange};
use itertools::Itertools;

use crate::button::OwnsAccessibility;
use crate::float::Float;
use crate::focus::AccessibilitySync;
use crate::glyph_images::{GlyphKey, shared};
use crate::icon::Icon;
use crate::list::{ItemView, List, ListDormant, NoDefaultItems, OwnsPointer};
pub use crate::popup::ComboState;
use crate::popup::{self, ComboNames, ComboPartOf, PopupKind, PopupParts, ValueChanges};
use crate::push_button::{NoDefaultHover, PushButton, PushButtonLabel, PushButtonRefs};
use crate::scroll_area::popup_scroll_bar;
use crate::select::{ChangedItems, Item, PickedFor, Selection, SelectionParam, SelectionValue};
use crate::stack_in_column;

/// Registers the systems and observers of [`Combo`].
#[derive(Debug, Copy, Clone)]
pub struct ComboPlugin;

impl Plugin for ComboPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (selection_change, item_text_change))
            .add_systems(PostUpdate, sync_accessibility.in_set(AccessibilitySync))
            .add_observer(on_insert_combo)
            .add_observer(on_insert_placeholder);
    }
}

/// A button that opens a [`List`] in a [`Float`].
///
/// Name it for screen readers with Bevy's [`AccessibleLabel`].
///
/// The popup closes on an outside click, Escape, lost focus or an ancestor scrolling. Its rows
/// exist only while it is open, and it shows one frame after opening, once laid out.
#[derive(Component, Debug, Clone, Copy, Reflect)]
#[reflect(Component)]
#[component(on_add=Self::on_add)]
#[require(
    Node {
        width: Val::Px(200.0),
        flex_direction: FlexDirection::Column,
        position_type: PositionType::Relative,
        ..default()
    },
    Name::new("Combo"),
    OwnsPointer,
)]
pub struct Combo;

/// Marks the button of a [`Combo`].
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[require(Name::new("ComboButton"), OwnsAccessibility)]
pub struct ComboButton;

/// The text a [`Combo`]'s button shows while nothing is selected, "Select.." by default.
///
/// Removing it leaves the button as is; insert `ComboPlaceholder::default()` to restore the default.
#[derive(Component, Debug, Clone, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct ComboPlaceholder(pub String);

impl Default for ComboPlaceholder {
    fn default() -> Self {
        Self(PLACEHOLDER_TEXT.to_string())
    }
}

/// The parts of a [`Combo`]. Only the widget builds it.
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct ComboRefs {
    button_id: Entity,
    list_id: Entity,
}

impl ComboRefs {
    /// The button.
    #[must_use]
    pub const fn button(&self) -> Entity {
        self.button_id
    }

    /// The popup list.
    #[must_use]
    pub const fn list(&self) -> Entity {
        self.list_id
    }
}

/// Marks the popup list of a [`Combo`].
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[require(Name::new("ComboList"), Hovered)]
pub struct ComboList;

pub(crate) const PLACEHOLDER_TEXT: &str = "Select..";

pub(crate) const CHEVRON_SIZE: f32 = 16.0;

pub(crate) fn chevron() -> Image {
    const SIZE: u32 = 16;
    let mut data = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 5..11u32 {
        let half_width = 6 - (y - 5);
        for x in (8 - half_width)..(8 + half_width) {
            let at = ((y * SIZE + x) * 4) as usize;
            if let Some(pixel) = data.get_mut(at..at + 4) {
                pixel.copy_from_slice(&[255; 4]);
            }
        }
    }
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

impl Combo {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        stack_in_column(&mut world, context.entity);
        let mut button_id = Entity::PLACEHOLDER;
        let mut list_id = Entity::PLACEHOLDER;
        let placeholder = world
            .get::<ComboPlaceholder>(context.entity)
            .map_or_else(|| PLACEHOLDER_TEXT.to_string(), |p| p.0.clone());
        let chevron = shared(&mut world, GlyphKey::Chevron, chevron);
        world.commands().entity(context.entity).with_children(|x| {
            button_id = x
                .spawn((
                    PushButton::from_label(placeholder),
                    ComboButton,
                    ComboPartOf(context.entity),
                    NoDefaultHover,
                    Pickable {
                        should_block_lower: false,
                        ..default()
                    },
                ))
                .with_children(|button| {
                    button.spawn((
                        Icon::bundle(chevron, CHEVRON_SIZE),
                        Name::new("Chevron"),
                        Pickable::IGNORE,
                    ));
                })
                .id();

            x.spawn(Node::DEFAULT).with_children(|spawner| {
                list_id = spawner
                    .spawn((
                        List,
                        Float,
                        // `List` ignores the pointer; without this a click would reach what lies below.
                        Pickable::default(),
                        Visibility::Hidden,
                        ComboList,
                        PickedFor(context.entity),
                        ListDormant,
                    ))
                    .id();
            });
        });

        world.commands().spawn(popup_scroll_bar(list_id));

        let combo_id = context.entity;
        world
            .commands()
            .entity(list_id)
            .observe(popup::close_on_key(combo_id))
            .observe(popup::close_on_focus_lost(combo_id));
        close_on_picks(&mut world.commands(), combo_id, list_id);
        let parts = PopupParts {
            kind: PopupKind::List,
            button: button_id,
            popup: list_id,
            focus: list_id,
            list: list_id,
            footer: None,
        };
        world.commands().entity(combo_id).insert((
            ComboState::Closed,
            ComboRefs { button_id, list_id },
            parts,
        ));
        world
            .commands()
            .entity(button_id)
            .observe(popup::toggle_on_activate(combo_id));
    }
}

fn on_insert_combo(t: On<Insert<Combo>>, mut commands: Commands) {
    commands.run_system_cached_with(update_selection, t.event().event_target());
}

fn on_insert_placeholder(t: On<Insert<ComboPlaceholder>>, mut commands: Commands) {
    commands.run_system_cached_with(update_selection, t.event().event_target());
}

fn selection_change(
    changed: Query<(), Changed<Selection>>,
    combos: Query<(Entity, &Selection), (With<Combo>, Without<NoDefaultItems>)>,
    mut commands: Commands,
) {
    if changed.is_empty() {
        return;
    }
    for (combo, selection) in &combos {
        if selection.is_changed(combo, |e| changed.contains(e)) {
            commands.run_system_cached_with(update_selection, combo);
        }
    }
}

fn item_text_change(
    renamed: ChangedItems<String>,
    combos: Query<Entity, (With<Combo>, Without<NoDefaultItems>)>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    let renamed: Vec<Entity> = renamed.iter().map(|(item, _)| item).collect();
    if renamed.is_empty() {
        return;
    }
    for combo in &combos {
        if let Some(selection) = selections.get(combo)
            && selection.iter().any(|item| renamed.contains(&item))
        {
            commands.run_system_cached_with(update_selection, combo);
        }
    }
}

fn update_selection(
    In(combo): In<Entity>,
    selections: SelectionParam,
    combo_sub_refs: Query<&ComboRefs>,
    pblr: Query<&PushButtonRefs>,
    items: Query<&Item<String>>,
    placeholders: Query<&ComboPlaceholder>,
    mut labels: Query<&mut Text, With<PushButtonLabel>>,
    mut commands: Commands,
) {
    let (Ok(sub_refs), Some((selection_ref, selection))) =
        (combo_sub_refs.get(combo), selections.get_with_ref(combo))
    else {
        return;
    };

    if selections
        .get_ref(sub_refs.list_id)
        .is_none_or(|existing_ref| existing_ref != selection_ref)
    {
        commands
            .entity(sub_refs.list_id)
            .insert(Selection::reference(selection_ref));
    }

    let Ok(refs) = pblr.get(sub_refs.button_id) else {
        return;
    };
    let Ok(mut text) = labels.get_mut(refs.label()) else {
        return;
    };
    let label = if selection.is_empty() {
        placeholders
            .get(combo)
            .map_or_else(|_| PLACEHOLDER_TEXT.to_string(), |p| p.0.clone())
    } else {
        selected_text(selection, &items)
    };
    text.0 = label;
}

pub(crate) fn selected_text(selection: &SelectionValue, items: &Query<&Item<String>>) -> String {
    selection
        .iter()
        .map(|item| items.get(item).map_or("", |item| item.data.as_str()))
        .join(", ")
}

/// Must run after Bevy resets the node to a button.
fn sync_accessibility(
    mut nodes: ParamSet<(
        Query<&ComboPartOf, Changed<AccessibilityNode>>,
        Query<&mut AccessibilityNode>,
    )>,
    built: Query<Entity, Changed<ComboRefs>>,
    mut changes: ValueChanges<Item<String>>,
    edited: ChangedItems<String>,
    mut names: ComboNames,
    combos: Query<(Entity, &ComboRefs), With<Combo>>,
    selections: SelectionParam,
    items: Query<&Item<String>>,
) {
    let mut affected = changes.affected(
        combos.iter().map(|(combo, _)| combo),
        &selections,
        edited.iter().map(|(item, _)| item),
    );
    affected.extend(nodes.p0().iter().map(|part| part.0));
    affected.extend(built.iter());
    affected.extend(names.affected());
    let mut nodes = nodes.p1();
    for combo in affected {
        let Ok((_, sub_refs)) = combos.get(combo) else {
            continue;
        };
        let Ok(mut node) = nodes.get_mut(sub_refs.button_id) else {
            continue;
        };
        let value = selections
            .get(combo)
            .map_or_else(String::new, |selection| selected_text(selection, &items));
        popup::sync_combo_box(&mut node, names.get(combo), &value, sub_refs.list_id);
    }
}

#[derive(Debug, Copy, Clone)]
struct Pick {
    combo: Entity,
    list: Entity,
    row: Entity,
}

/// Closes a combo whose selection holds one item at most once its list picks a row.
pub(crate) fn close_on_picks(commands: &mut Commands, combo: Entity, list: Entity) {
    let pick = move |row| Pick { combo, list, row };
    commands
        .entity(list)
        .observe(move |t: On<ValueChange<Entity>>, mut commands: Commands| {
            commands.run_system_cached_with(close_on_pick, pick(t.value));
        })
        .observe(move |t: On<ReselectListRow>, mut commands: Commands| {
            commands.run_system_cached_with(close_on_pick, pick(t.row));
        });
}

fn close_on_pick(
    pick: In<Pick>,
    item_views: Query<&ItemView>,
    states: Query<&ComboState>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    let Pick { combo, list, row } = pick.0;
    // A nested list can report a row of the list around it.
    if item_views.get(row).is_ok_and(|view| view.list() == list)
        && states.get(combo) == Ok(&ComboState::Open)
        && selections
            .get(list)
            .is_some_and(|selection| !selection.allow_multiple())
    {
        commands.entity(combo).insert(ComboState::Closed);
    }
}
