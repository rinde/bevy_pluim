//! `ColorPalette`: a grid of color swatches over a selection of [`Item<Color>`](crate::select::Item).

use std::borrow::Cow;

use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashSet;
use bevy::picking::hover::Hovered;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed, Selected};
use bevy::ui_widgets::ListBoxMultiSelect;

use crate::button::restyle_on;
use crate::disabled::{faded, restyle_entry_on};
use crate::focus::{AccessibilitySync, sync_label};
use crate::list::{
    CornerStyle, ItemView, List, ListLayout, NoDefaultItems, NoteViews, ViewOrder,
    order_item_views, sync_multi_select, sync_selected,
};
use crate::select::{
    ChangedItems, ChangedRows, Item, Selection, SelectionParam, SelectionValue, StructureChanges,
    items_change,
};
use crate::tailwind::color_name;
use crate::theme::{Theme, one_or_all};
use crate::{HoverLock, MouseEvent, MouseKind, track_hold};

const COLOR_SQUARE_SIZE: f32 = 35.0;

/// Registers the systems and observers of [`ColorPalette`].
#[derive(Copy, Clone, Debug, Default)]
pub struct ColorPalettePlugin;

impl Plugin for ColorPalettePlugin {
    fn build(&self, app: &mut App) {
        restyle_on::<ColorPalette, InteractionDisabled, _>(app, theme_items);
        restyle_entry_on::<ItemView, _>(app, restyle_swatch);
        app.add_systems(
            Update,
            (
                (|| None::<Entity>)
                    .pipe(theme_items)
                    .run_if(resource_changed::<Theme>),
                sync_palette_views
                    .run_if(any_with_component::<ColorPalette>)
                    .after(items_change),
                on_selection_change.after(sync_palette_views),
                sync_item_colors,
            ),
        )
        .add_systems(PostUpdate, sync_accessible_names.in_set(AccessibilitySync))
        .add_observer(on_insert_selection)
        .add_observer(on_insert_palette)
        .register_type::<Item<Color>>()
        .register_type::<ColorName>();
    }
}

/// A grid of color swatches for a selection of [`Item<Color>`](crate::select::Item).
///
/// Like a [`List`], it is a [`ListBox`](bevy::ui_widgets::ListBox) whose swatches carry
/// [`Selected`] when in the [`Selection`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Component)]
#[require(
    List,
    ListLayout::VerticalGrid { columns: 6 },
    CornerStyle::None,
    NoDefaultItems,
    Name::new("ColorPalette")
)]
pub struct ColorPalette;

/// A name of its own for the color of an [`Item<Color>`], put on the item entity.
///
/// Its swatch and a [`ColorPaletteCombo`](crate::color_palette_combo::ColorPaletteCombo)
/// use it as the accessible name, in place of [`color_name`].
#[derive(Component, Debug, Clone, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(summary_tick)]
pub struct ColorName(pub String);

pub(crate) fn item_color_name(color: Color, own: Option<&ColorName>) -> Cow<'_, str> {
    own.map_or_else(|| color_name(color).into(), |name| name.0.as_str().into())
}

/// Marks a palette that builds no swatches until [`wake`] runs.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct PaletteDormant;

/// Builds the swatches of a dormant palette.
pub(crate) fn wake(palette: In<Entity>, mut commands: Commands) {
    commands.entity(palette.0).remove::<PaletteDormant>();
    commands.run_system_cached_with(sync_swatches, palette.0);
}

/// Despawns the swatches of a palette and makes it dormant.
pub(crate) fn sleep(
    palette: In<Entity>,
    children: Query<&Children>,
    views: Query<(), With<ItemView>>,
    mut commands: Commands,
) {
    commands.entity(palette.0).insert(PaletteDormant);
    for child in children
        .get(palette.0)
        .into_iter()
        .flat_map(RelationshipTarget::iter)
        .filter(|child| views.contains(*child))
    {
        commands.entity(child).despawn();
    }
}

fn sync_palette_views(
    mut changes: StructureChanges<ColorPalette, Color>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    for palette in changes.affected(&selections) {
        commands.run_system_cached_with(sync_swatches, palette);
    }
}

/// Spawns, drops and orders the swatches of an awake palette to match its items.
fn sync_swatches(
    list_ref: In<Entity>,
    items_query: Query<&Item<Color>>,
    mut commands: Commands,
    lists: Query<(Option<&Children>, Has<PaletteDormant>), With<ColorPalette>>,
    item_views: Query<(Entity, &ItemView)>,
    selections: SelectionParam,
) {
    let list_ref = &list_ref.0;
    let Ok((children, dormant)) = lists.get(*list_ref) else {
        return;
    };
    if dormant {
        return;
    }
    let selection = selections.get(*list_ref);
    let items = selections
        .get_items(*list_ref)
        .map_or(&[][..], |(_, items)| items);

    let existing = children.map_or_default(|c| {
        c.iter()
            .filter_map(|c| item_views.get(c).ok())
            .collect::<Vec<_>>()
    });

    if existing.iter().map(|(_, view)| view.item()).eq(items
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
    let mut shown = HashSet::with_capacity(existing.len());
    for (view_ref, view) in existing {
        if !wanted.contains(&view.item()) || !shown.insert(view.item()) {
            commands.entity(view_ref).despawn();
        }
    }

    for &item_id in items.iter().filter(|item_id| !shown.contains(*item_id)) {
        let Ok(item) = items_query.get(item_id) else {
            continue;
        };
        let is_selected = selection.is_some_and(|selection| selection.is_selected(item_id));
        commands.entity(*list_ref).with_children(|spawner| {
            let mut view = spawner.spawn((
                Name::new("ItemView"),
                Pickable {
                    should_block_lower: false,
                    ..default()
                },
                Node {
                    display: Display::Flex,
                    justify_self: JustifySelf::Stretch,
                    justify_content: JustifyContent::Stretch,
                    align_items: AlignItems::Stretch,
                    padding: UiRect::ZERO,
                    ..default()
                },
                ItemView::new(item_id, *list_ref),
            ));
            view.observe(handle_mouse_events).with_children(|parent| {
                parent.spawn((
                    Node {
                        border: UiRect::all(Val::Px(1.0)),
                        width: Val::Px(COLOR_SQUARE_SIZE),
                        height: Val::Px(COLOR_SQUARE_SIZE),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(item.data),
                    Pickable::IGNORE,
                ));
            });
            if is_selected {
                view.insert(Selected);
            }
        });
    }

    commands.run_system_cached_with(
        order_item_views,
        ViewOrder {
            list_ref: *list_ref,
            items: items.into(),
        },
    );
    commands.run_system_cached_with(theme_items, Some(*list_ref));
}

/// Puts the edited color of an [`Item<Color>`] on its swatches.
fn sync_item_colors(
    changed: ChangedItems<Color>,
    items: Query<&Item<Color>>,
    palettes: Query<(), With<ColorPalette>>,
    selections: SelectionParam,
    views: Query<(Entity, &ItemView, &Hovered)>,
    mut commands: Commands,
    hover_lock: Res<HoverLock>,
) {
    let changed: HashSet<Entity> = changed.iter().map(|(item, _)| item).collect();
    if changed.is_empty() {
        return;
    }
    for (view_id, view, hovered) in &views {
        if !changed.contains(&view.item()) || !palettes.contains(view.list()) {
            continue;
        }
        let Ok(Item { data }) = items.get(view.item()) else {
            continue;
        };
        let selected = selections
            .get(view.list())
            .is_some_and(|selection| selection.is_selected(view.item()));
        commands.run_system_cached_with(
            set_highlight,
            (
                view_id,
                *data,
                HoverState::of(selected, hover_lock.hovered(*hovered)),
            ),
        );
    }
}

/// Keeps the label of each swatch's [`AccessibilityNode`] at the name of its color.
fn sync_accessible_names(
    mut swatches: ParamSet<(
        Query<
            (&ItemView, &mut AccessibilityNode),
            Or<(Changed<AccessibilityNode>, Changed<ItemView>)>,
        >,
        Query<(&ItemView, &mut AccessibilityNode)>,
    )>,
    changed_items: ChangedItems<Color>,
    changed_names: ChangedRows<ColorName>,
    mut removed_names: RemovedComponents<ColorName>,
    views_of_item: Query<&NoteViews>,
    palettes: Query<(), With<ColorPalette>>,
    items: Query<(&Item<Color>, Option<&ColorName>)>,
) {
    for (view, mut node) in &mut swatches.p0() {
        sync_accessible_name(view, &mut node, &palettes, &items);
    }
    let unnamed = removed_names
        .read()
        .filter_map(|item| views_of_item.get(item).ok());
    let mut all = swatches.p1();
    let edited = changed_items
        .iter()
        .map(|(item, _)| item)
        .chain(changed_names.iter())
        .filter_map(|item| views_of_item.get(item).ok());
    for swatch in edited.chain(unnamed).flat_map(NoteViews::iter) {
        if let Ok((view, mut node)) = all.get_mut(swatch) {
            sync_accessible_name(view, &mut node, &palettes, &items);
        }
    }
}

fn sync_accessible_name(
    view: &ItemView,
    node: &mut Mut<AccessibilityNode>,
    palettes: &Query<(), With<ColorPalette>>,
    items: &Query<(&Item<Color>, Option<&ColorName>)>,
) {
    if !palettes.contains(view.list()) {
        return;
    }
    if let Ok((Item { data }, own)) = items.get(view.item()) {
        sync_label(node, &item_color_name(*data, own));
    }
}

fn on_insert_selection(t: On<Insert<Selection>>, mut commands: Commands) {
    commands.run_system_cached_with(sync_swatches, t.event().event_target());
}

fn on_insert_palette(t: On<Insert<ColorPalette>>, mut commands: Commands) {
    commands.run_system_cached_with(sync_swatches, t.event().event_target());
}

fn handle_mouse_events(
    t: On<MouseEvent>,
    selections: SelectionParam,
    color_items: Query<&Item<Color>>,
    item_views: Query<(&ItemView, &Hovered, Has<Pressed>)>,
    disabled: Query<(), With<InteractionDisabled>>,
    hover_lock: Res<HoverLock>,
    mut commands: Commands,
) {
    let Ok((view, &hovered, held)) = item_views.get(t.event().event_target()) else {
        return;
    };
    let (target_item_ref, target_list_ref) = (view.item(), view.list());
    // A disabled swatch keeps the look `theme_items` gave it.
    if disabled.contains(t.event().event_target()) || disabled.contains(target_list_ref) {
        return;
    }
    track_hold(&mut commands, t.event().event_target(), t.event());
    let Ok(Item { data: item_color }) = color_items.get(target_item_ref) else {
        return;
    };
    let Some(selection) = selections.get(target_list_ref) else {
        return;
    };

    let is_selected = selection.is_selected(target_item_ref);

    let highlight = match t.event().kind {
        MouseKind::Pressed(_) => t
            .event()
            .pressed()
            .then(|| HoverState::of(true, t.event().hovered())),
        MouseKind::Over | MouseKind::Out | MouseKind::Cancel(_) => {
            let pressed = t.event().pressed_while(held);
            // A finger that comes or goes leaves the hover look of a mouse that holds.
            let under_mouse = pressed && t.event().touch() && hover_lock.hovered(hovered);
            Some(HoverState::of(
                is_selected || pressed,
                t.event().hovered() || under_mouse,
            ))
        }
        MouseKind::Click(_)
        | MouseKind::Drag { .. }
        | MouseKind::DragEnd(_)
        | MouseKind::Released(_) => None,
    };

    if let Some(hover_state) = highlight {
        commands.run_system_cached_with(
            set_highlight,
            (t.event().event_target(), *item_color, hover_state),
        );
    }
}

fn theme_items(
    list_id: In<Option<Entity>>,
    theme: Res<Theme>,
    mut color_palettes: Query<(Entity, Option<&Children>), With<ColorPalette>>,
    selections: SelectionParam,
    mut item_views: Query<(
        &Children,
        &ItemView,
        &Hovered,
        &mut Node,
        &mut BackgroundColor,
    )>,
    mut color_item_views: Query<&mut Node, Without<ItemView>>,
    color_items: Query<&Item<Color>>,
    mut commands: Commands,
    hover_lock: Res<HoverLock>,
) {
    let no_selection = SelectionValue::default();

    for (color_palette_ref, children) in one_or_all(&mut color_palettes, list_id.0) {
        let Some(children) = children else { continue };
        if (*children).is_empty() {
            continue;
        }
        let selection = selections.get(color_palette_ref).unwrap_or(&no_selection);

        for item_view_id in children {
            let Ok((children, view, hovered, mut outer_node, mut outer_background_color)) =
                item_views.get_mut(*item_view_id)
            else {
                continue;
            };
            let mut wanted = outer_node.clone();
            wanted.border_radius = BorderRadius::all(Val::Px(5.0));
            wanted.padding = UiRect::all(Val::Px(0.5));
            wanted.border = UiRect::all(Val::Px(1.0));
            outer_node.set_if_neq(wanted);
            outer_background_color.0 = theme.colors().background_primary;

            let Some(mut inner_node) = children
                .first()
                .and_then(|child| color_item_views.get_mut(*child).ok())
            else {
                continue;
            };

            let mut wanted = inner_node.clone();
            wanted.border = UiRect::all(Val::Px(1.0));
            wanted.border_radius = BorderRadius::all(Val::Px(5.0));
            inner_node.set_if_neq(wanted);

            let hover_state = HoverState::of(
                selection.is_selected(view.item()),
                hover_lock.hovered(*hovered),
            );
            let Ok(Item { data: item_color }) = color_items.get(view.item()) else {
                continue;
            };
            commands
                .run_system_cached_with(set_highlight, (*item_view_id, *item_color, hover_state));
        }
    }
}

/// Restyles the one `swatch` whose own [`InteractionDisabled`] came or went.
fn restyle_swatch(
    swatch: In<Entity>,
    item_views: Query<(&ItemView, &Hovered)>,
    palettes: Query<(), With<ColorPalette>>,
    color_items: Query<&Item<Color>>,
    selections: SelectionParam,
    hover_lock: Res<HoverLock>,
    mut commands: Commands,
) {
    let Ok((view, hovered)) = item_views.get(swatch.0) else {
        return;
    };
    if !palettes.contains(view.list()) {
        return;
    }
    let Ok(Item { data: item_color }) = color_items.get(view.item()) else {
        return;
    };
    let selected = selections
        .get(view.list())
        .is_some_and(|selection| selection.is_selected(view.item()));
    let hover_state = HoverState::of(selected, hover_lock.hovered(*hovered));
    commands.run_system_cached_with(set_highlight, (swatch.0, *item_color, hover_state));
}

fn on_selection_change(
    q: Query<Entity, Changed<Selection>>,
    selections: SelectionParam,
    color_palettes: Query<(Entity, Option<&Children>, Has<ListBoxMultiSelect>), With<ColorPalette>>,
    item_views: Query<(&ItemView, &Hovered, Has<Selected>)>,
    color_items: Query<&Item<Color>>,
    mut commands: Commands,
    hover_lock: Res<HoverLock>,
) {
    let changed: EntityHashSet = q.iter().collect();
    if changed.is_empty() {
        return;
    }
    for (color_palette_ref, children, is_multi) in color_palettes {
        if !selections.is_changed(color_palette_ref, |e| changed.contains(&e)) {
            continue;
        }
        let Some(selection) = selections.get(color_palette_ref) else {
            continue;
        };
        sync_multi_select(&mut commands, color_palette_ref, is_multi, selection);

        for item_view_id in children.map_or_default(RelationshipTarget::iter) {
            let Ok((item_view, hovered, was_selected)) = item_views.get(item_view_id) else {
                continue;
            };
            sync_selected(
                &mut commands,
                item_view_id,
                was_selected,
                selection.is_selected(item_view.item()),
            );
            let Ok(Item { data: item_color }) = color_items.get(item_view.item()) else {
                continue;
            };
            let hover_state = HoverState::of(
                selection.is_selected(item_view.item()),
                hover_lock.hovered(*hovered),
            );
            commands
                .run_system_cached_with(set_highlight, (item_view_id, *item_color, hover_state));
        }
    }
}

fn set_highlight(
    input: In<(Entity, Color, HoverState)>,
    mut item_views: Query<
        (
            &ItemView,
            &Children,
            &mut BorderColor,
            Has<InteractionDisabled>,
        ),
        With<ItemView>,
    >,
    mut color_squares: Query<(&mut BorderColor, &mut BackgroundColor), Without<ItemView>>,
    disabled_palettes: Query<(), (With<ColorPalette>, With<InteractionDisabled>)>,
    theme: Res<Theme>,
) {
    let (item_view_ref, item_color, hover_state) = *input;
    let Ok((view, children, mut outer_border_color, view_disabled)) =
        item_views.get_mut(item_view_ref)
    else {
        return;
    };
    let disabled = view_disabled || disabled_palettes.contains(view.list());
    let hover_state = if disabled {
        hover_state.without_hover()
    } else {
        hover_state
    };

    let background_color = theme.colors().background_primary;
    let (inner, outer) = match hover_state {
        HoverState::SelectedHover => highlight_color(item_color, background_color, 0.8),
        HoverState::Selected => highlight_color(item_color, background_color, 0.6),
        HoverState::Hover => highlight_color(item_color, background_color, 0.3),
        HoverState::Unselected if item_color.luminance() < 0.5 => (item_color.lighter(0.1), None),
        HoverState::Unselected => (item_color.darker(0.1), None),
    };

    outer_border_color.set_all(outer.unwrap_or(background_color));

    // The ring of a disabled selected swatch stays solid, to tell it from the others.
    let (fill, inner) = match hover_state {
        HoverState::Unselected if disabled => (faded(item_color), faded(inner)),
        _ if disabled => (faded(item_color), inner),
        _ => (item_color, inner),
    };

    if let Some((mut square_border, mut square)) = children
        .first()
        .and_then(|child| color_squares.get_mut(*child).ok())
    {
        square_border.set_all(inner);
        square.set_if_neq(BackgroundColor(fill));
    }
}

fn highlight_color(
    item_color: Color,
    background_color: Color,
    amount: f32,
) -> (Color, Option<Color>) {
    let background_is_light = background_color.luminance() > 0.5;
    let item_color_is_light = item_color.luminance() > 0.5;

    match (background_is_light, item_color_is_light) {
        (true, true) => (item_color.darker(amount), None),
        (true, false) => (item_color.lighter(amount), Some(item_color.darker(amount))),
        (false, true) => (item_color.darker(amount), Some(item_color.lighter(amount))),
        (false, false) => (item_color.lighter(amount), None),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HoverState {
    SelectedHover,
    Selected,
    Unselected,
    Hover,
}

impl HoverState {
    const fn without_hover(self) -> Self {
        match self {
            Self::SelectedHover | Self::Selected => Self::Selected,
            Self::Hover | Self::Unselected => Self::Unselected,
        }
    }

    /// The highlight of a swatch from its state.
    const fn of(selected: bool, hovered: bool) -> Self {
        match (selected, hovered) {
            (true, true) => Self::SelectedHover,
            (true, false) => Self::Selected,
            (false, true) => Self::Hover,
            (false, false) => Self::Unselected,
        }
    }
}
