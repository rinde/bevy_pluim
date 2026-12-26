//! `List`: renders the items of a [`Selection`] as views and keeps them in sync.

use std::sync::Arc;

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::system::{SystemId, SystemParam};
use bevy::ecs::world::DeferredWorld;
use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{FocusedInput, InputFocus, InputFocusVisible};
use bevy::picking::events::PointerClick;
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerId;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed, Selectable, Selected};
use bevy::ui_widgets::{
    ActiveDescendant, Button, Checkbox as HeadlessCheckbox, ListBox, ListBoxMultiSelect, ListItem,
    ReselectListRow, ScrollIntoView, ValueChange,
};
use bevy::window::PrimaryWindow;

use crate::button::{restyle_on, restyle_on_release};
use crate::disabled::restyle_entry_on;
use crate::float::UiViewport;
use crate::focus::{AccessibilitySync, KeepsDisabledPress, TabStop, sync_label, sync_role};
use crate::primary_press::Holders;
use crate::scroll_area::TouchPans;
use crate::select::{
    ChangedItems, ChangedRows, Item, Selection, SelectionParam, SelectionValue, StructureChanges,
    items_change, items_in_order, order_views,
};
use crate::theme::{Theme, ThemeColors, contrast_ratio, one_or_all};
use crate::virtual_list::{VirtualList, VirtualListRow};
use crate::{HoverLock, MouseEvent, MouseKind, track_hold};

/// Padding around a [`CornerStyle::Separated`] list.
pub(crate) const SEPARATED_LIST_PADDING: Val = Val::Px(6.0);
/// Gap between the rows of a [`CornerStyle::Separated`] list.
pub(crate) const SEPARATED_ROW_GAP: Val = Val::Px(2.0);
/// Width of the ring on the selected row of a [`CornerStyle::Separated`] list.
pub(crate) const SEPARATED_RING_WIDTH: Val = Val::Px(1.0);
/// Padding inside a row of a [`CornerStyle::Separated`] list: 10 pixels by 12.
pub(crate) const SEPARATED_ITEM_PADDING: UiRect = UiRect::axes(Val::Px(12.0), Val::Px(10.0));

pub(crate) struct ListPlugin;

impl Plugin for ListPlugin {
    fn build(&self, app: &mut App) {
        // Bevy's own type; registered so a check can read the row the keyboard is on.
        app.register_type::<ActiveDescendant>().add_systems(
            Update,
            (
                (|| None::<Entity>)
                    .pipe(theme_items)
                    .run_if(resource_changed::<Theme>),
                (|| None::<Entity>)
                    .pipe(theme_lists)
                    .run_if(resource_changed::<Theme>),
                (|| None::<Entity>)
                    .pipe(theme_item_labels)
                    .run_if(resource_changed::<Theme>),
                sync_list_views
                    .run_if(any_with_component::<List>)
                    .after(items_change),
                selection_change.after(sync_list_views),
                custom_view_hover,
                sync_item_notes.run_if(item_notes_changed),
                sync_item_label_text,
                note_ink_follows_row.after(selection_change),
            ),
        );
        restyle_on::<List, InteractionDisabled, _>(app, restyle_rows);
        restyle_on::<VirtualList, InteractionDisabled, _>(app, restyle_rows);
        restyle_entry_on::<ItemView, _>(app, restyle_row);
        restyle_on_release::<With<ItemView>>(app, |commands, row| {
            commands.run_system_cached_with(restyle_row, row);
        });
        app.add_systems(PostUpdate, sync_item_labels.in_set(AccessibilitySync))
            .add_observer(on_insert_selection)
            .add_observer(on_insert_list)
            .add_observer(end_held_views_of_disabled_list)
            .add_observer(on_value_change)
            .add_observer(on_reselect_row)
            .add_observer(keep_panned_clicks_from_list)
            .add_observer(keep_other_buttons_from_picking)
            .add_observer(keep_navigation_keys)
            .add_observer(move_by_repeat_or_page)
            .add_observer(pass_first_presses_from_descendants)
            .add_observer(handle_custom_view_mouse_events)
            .add_observer(repaint_held_custom_rows)
            .add_observer(handle_mouse_events)
            .register_type::<ItemView>()
            .register_type::<ItemNote>()
            .register_type::<ItemHeader>()
            .register_type::<NoteTone>()
            .register_type::<ListLayout>()
            .register_type::<CornerStyle>();
    }
}

/// Renders the items of a [`Selection`] as views, one per item, and keeps them in sync.
///
/// It is a [`ListBox`] of [`ListItem`]s. It does not scroll: wrap it in a
/// [`ScrollArea`](crate::scroll_area::ScrollArea) with a `max_height`. A view costs several
/// entities per item, so use a [`VirtualList`] for thousands.
#[derive(Component, Debug, Copy, Clone, Default, Reflect)]
#[reflect(Component)]
#[component(on_add = Self::on_add, on_insert = Self::on_insert)]
#[require(
    Name::new("List"),
    ListBox,
    TabStop,
    AppSpacing,
    Node {
        position_type: PositionType::Relative,
        display: Display::Grid,
        ..default()
    },
    ListLayout::Vertical,
    CornerStyle::FollowLayout,
    Pickable {
        should_block_lower: false,
        ..default()
    },
)]
pub struct List;

/// The padding and gaps a list had before [`CornerStyle::Separated`] overwrote them.
#[derive(Component, Debug, Default)]
struct AppSpacing(Option<Spacing>);

#[derive(Debug, Clone, Copy)]
struct Spacing {
    padding: UiRect,
    row_gap: Val,
    column_gap: Val,
}

/// How the item views of a [`List`] are arranged.
///
/// Immutable: insert a new value to change it. It cannot be queried mutably:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::list::ListLayout;
/// fn edit(mut widgets: Query<&mut ListLayout>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert)]
pub enum ListLayout {
    /// One item per row.
    Vertical,
    /// One item per column.
    Horizontal,
    /// A grid that fills row by row.
    VerticalGrid {
        /// The number of columns; `0` is laid out as `1` and logs an `error!`.
        columns: u16,
    },
}

impl ListLayout {
    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        if matches!(
            world.entity(context.entity).get::<Self>(),
            Some(Self::VerticalGrid { columns: 0 })
        ) {
            error!(
                "ListLayout::VerticalGrid {{ columns: 0 }} on {}: laying out as one column",
                context.entity
            );
        }
        apply_layout(&mut world, context.entity);
        restyle(&mut world, context.entity);
    }
}

/// Which corners of a [`List`] and its item views are rounded.
///
/// Immutable: insert a new value to change it. It cannot be queried mutably:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::list::CornerStyle;
/// fn edit(mut widgets: Query<&mut CornerStyle>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert)]
pub enum CornerStyle {
    /// Round the outer corners of the list.
    FollowLayout,
    /// Round the corners on the outside of a tab bar only.
    Tabs,
    /// Square corners.
    None,
    /// Rows that stand apart, each rounded on all corners, with a ring on the selected row.
    Separated,
}

impl CornerStyle {
    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        restyle(&mut world, context.entity);
    }
}

/// Restyles a [`List`] and the rows it already has.
fn restyle(world: &mut DeferredWorld, entity: Entity) {
    if !world.entity(entity).contains::<List>() {
        return;
    }
    let mut commands = world.commands();
    commands.run_system_cached_with(theme_lists, Some(entity));
    commands.run_system_cached_with(theme_items, Some(entity));
}

/// A widget that handles the pointer itself inside the custom view of a [`List`] row.
#[derive(Component, Debug, Copy, Clone, Default)]
pub(crate) struct OwnsPointer;

/// What keeps the pointer from the row of the custom view it is in.
type NestedWidget = Or<(
    With<Button>,
    With<HeadlessCheckbox>,
    With<List>,
    With<OwnsPointer>,
)>;

/// Makes a [`List`] build the contents of its item views with a system of the app's own.
///
/// The creator runs once per view and adds children to [`ItemViewSpawner::view`]; a
/// [`Combo`](crate::combo::Combo) or [`FilterCombo`](crate::filter_combo::FilterCombo) builds its
/// views, and so runs it, at each opening. A nested [`Button`], [`List`], `Combo` or
/// `FilterCombo` handles its own pointer. Add it with the [`List`], before the first update.
#[derive(Component, Debug, Copy, Clone)]
pub struct ItemViewCreator {
    /// The system that spawns the contents of a view, through the [`ItemViewSpawner`] it is given.
    pub create: SystemId<In<ItemViewSpawner>>,
}

impl ItemViewCreator {
    /// A list whose views are filled by `create`.
    #[must_use]
    pub const fn new(create: SystemId<In<ItemViewSpawner>>) -> Self {
        Self { create }
    }
}

/// Given to the creator system of an [`ItemViewCreator`].
#[derive(Debug, Copy, Clone)]
pub struct ItemViewSpawner {
    /// The item the view shows.
    pub item: Entity,
    /// The [`ItemView`] node to spawn the contents under.
    pub view: Entity,
}

/// Marks an [`ItemView`] whose contents come from an [`ItemViewCreator`].
#[derive(Component, Debug, Copy, Clone)]
struct CustomView;

/// Marks a list that builds no item views until [`wake`] runs.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct ListDormant;

/// Builds the views of a dormant list.
pub(crate) fn wake(list: In<Entity>, mut commands: Commands) {
    commands.entity(list.0).remove::<ListDormant>();
    commands.run_system_cached_with(sync_item_views, list.0);
}

/// Despawns the views of a list and makes it dormant; a list with its own views keeps them.
pub(crate) fn sleep(
    list: In<Entity>,
    children: Query<&Children>,
    views: Query<(), With<ItemView>>,
    lists: Query<(), (With<List>, Without<NoDefaultItems>)>,
    mut commands: Commands,
) {
    if !lists.contains(list.0) {
        return;
    }
    // The active row goes with the views.
    commands
        .entity(list.0)
        .insert((ListDormant, ActiveDescendant::default()));
    for child in children
        .get(list.0)
        .into_iter()
        .flat_map(RelationshipTarget::iter)
        .filter(|child| views.contains(*child))
    {
        commands.entity(child).despawn();
    }
}

/// Opt out of the default item views, for a [`List`] that renders its items itself.
#[derive(Component, Copy, Clone, Default, Debug)]
pub struct NoDefaultItems;

impl List {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        // Has to be the list's own observer: see `move_by_grid_row`.
        world
            .commands()
            .entity(context.entity)
            .observe(move_by_grid_row);
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        apply_layout(&mut world, context.entity);
        world
            .commands()
            .run_system_cached_with(theme_lists, Some(context.entity));
    }
}

/// Sets the fields of the [`Node`] of `entity` that its [`ListLayout`] owns, and no others.
fn apply_layout(world: &mut DeferredWorld, entity: Entity) {
    let Some(layout) = world.entity(entity).get::<ListLayout>().copied() else {
        return;
    };
    if !world.entity(entity).contains::<List>() {
        return;
    }
    let grid_auto_flow = match layout {
        ListLayout::Vertical | ListLayout::VerticalGrid { columns: _ } => GridAutoFlow::RowDense,
        ListLayout::Horizontal => GridAutoFlow::ColumnDense,
    };
    let grid_template_columns = match layout {
        ListLayout::Vertical | ListLayout::Horizontal => vec![],
        ListLayout::VerticalGrid { columns } => vec![RepeatedGridTrack::auto(columns.max(1))],
    };
    let Some(mut node) = world.get_mut::<Node>(entity) else {
        return;
    };
    node.position_type = PositionType::Relative;
    node.grid_auto_flow = grid_auto_flow;
    node.grid_template_columns = grid_template_columns;
    match layout {
        // A flex row or column lays out as a grid does and is far cheaper in Taffy.
        ListLayout::Vertical => {
            node.display = Display::Flex;
            node.flex_direction = FlexDirection::Column;
        }
        ListLayout::Horizontal => {
            node.display = Display::Flex;
            node.flex_direction = FlexDirection::Row;
        }
        ListLayout::VerticalGrid { columns: _ } => node.display = Display::Grid,
    }
}

/// One item of a [`List`] (or [`ColorPalette`](crate::color_palette::ColorPalette)).
///
/// Its relationships are read-only; a list with [`NoDefaultItems`] builds its rows with
/// [`new`](Self::new).
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::list::ItemView;
/// # let (item_ref, list_ref) = (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
/// let _ = ItemView { item_ref, list_ref };
/// ```
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::list::ItemView;
/// fn change(mut q: Query<&mut ItemView>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[require(Hovered, ListItem, KeepsDisabledPress)]
#[component(immutable, on_insert = ItemView::on_insert)]
pub struct ItemView {
    item_ref: Entity,
    list_ref: Entity,
}

impl ItemView {
    /// The view of `item` in `list`.
    #[must_use]
    pub const fn new(item: Entity, list: Entity) -> Self {
        Self {
            item_ref: item,
            list_ref: list,
        }
    }

    /// The item this view shows.
    #[must_use]
    pub const fn item(&self) -> Entity {
        self.item_ref
    }

    /// The list this view belongs to.
    #[must_use]
    pub const fn list(&self) -> Entity {
        self.list_ref
    }

    /// Records the view on its item, so a change to the item's note finds the views to look at.
    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let Some(item) = world.get::<Self>(context.entity).map(|view| view.item_ref) else {
            return;
        };
        world
            .commands()
            .entity(context.entity)
            .insert(NoteViewOf(item));
    }
}

/// Private relationship from a view to the item it shows.
#[derive(Component, Debug, Clone, Copy)]
#[relationship(relationship_target = NoteViews)]
pub(crate) struct NoteViewOf(Entity);

impl NoteViewOf {
    pub(crate) const fn new(item: Entity) -> Self {
        Self(item)
    }
}

/// The views that show an item.
#[derive(Component, Debug)]
#[relationship_target(relationship = NoteViewOf)]
pub(crate) struct NoteViews(Vec<Entity>);

impl NoteViews {
    pub(crate) fn iter(&self) -> impl Iterator<Item = Entity> {
        self.0.iter().copied()
    }
}

/// A note shown after the label of an item.
///
/// It goes on the item entity next to its [`Item<String>`]. A [`Combo`](crate::combo::Combo) button
/// never shows it; a screen reader reads the label followed by the note.
#[derive(Component, Debug, Clone, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(summary_tick)]
pub struct ItemNote {
    /// The text of the note.
    pub text: String,
    /// The color the note is shown in.
    pub tone: NoteTone,
}

impl ItemNote {
    /// A note in the secondary text color.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tone: NoteTone::Secondary,
        }
    }

    /// A note in the warning text color.
    pub fn warning(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tone: NoteTone::Warning,
        }
    }
}

/// The color of an [`ItemNote`], a slot of the theme.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Reflect)]
pub enum NoteTone {
    /// `text_secondary`.
    #[default]
    Secondary,
    /// `warning_text`.
    Warning,
}

/// Makes an item a header (`ItemHeader(true)`): a heading row in the list that no one can pick.
///
/// It goes on the item entity next to its [`Item<String>`] when the item is created, so a [`List`]
/// (a [`Combo`](crate::combo::Combo) popup too) shows the label as a heading between the runs of
/// items around it. The row is no `ListItem`: arrow keys, Home and End skip it, a click or Enter
/// never picks it, and it never shows as selected or hovered. A
/// [`FilterCombo`](crate::filter_combo::FilterCombo) hides it while a query is typed. A list with
/// an [`ItemViewCreator`] shows it the same way and does not run the creator for it. A header
/// without an [`Item<String>`] has no row. The flag is a
/// field so that one array of items, which has one bundle type, can hold headers and options:
/// `(Item::new("Ordinary"), ItemHeader(false))` next to `(Item::new("Switches"), ItemHeader(true))`.
/// Changing it on an item that already has a row does not change that row. A selection never picks a
/// header on its own, but nothing stops an app from selecting one in code.
#[derive(Component, Debug, Copy, Clone, Default, PartialEq, Eq, Reflect)]
#[reflect(Component)]
pub struct ItemHeader(pub bool);

/// Marks the [`ItemView`] of an [`ItemHeader`] item.
#[derive(Component, Debug, Copy, Clone, Default)]
pub(crate) struct HeaderRow;

/// Marks the text of an [`ItemNote`] inside a default [`ItemView`].
#[derive(Component, Debug, Clone, Copy)]
struct ItemNoteView(NoteTone);

/// The ink of a note of `tone` on a row drawn on `background`, at least 4.5:1.
pub(crate) fn note_ink(colors: &ThemeColors, tone: NoteTone, background: Color) -> Color {
    let own = match tone {
        NoteTone::Secondary => colors.text_secondary,
        NoteTone::Warning => colors.warning_text,
    };
    // A transparent row has no color to measure against.
    if background.alpha() == 0.0 || contrast_ratio(own, background) >= 4.5 {
        own
    } else {
        colors.text_primary
    }
}

/// [`note_ink`], unless the row is disabled.
fn row_note_ink(colors: &ThemeColors, tone: NoteTone, background: Color, disabled: bool) -> Color {
    if disabled {
        colors.text_disabled
    } else {
        note_ink(colors, tone, background)
    }
}

/// Puts the backgrounds, labels and notes of the rows of `list` in step with what is disabled.
fn restyle_rows(
    list: In<Option<Entity>>,
    lists: Query<&Children, Or<(With<List>, With<VirtualList>)>>,
    rows: Query<(&BackgroundColor, &Children, Has<InteractionDisabled>), With<ItemView>>,
    virtual_rows: Query<&Children, With<VirtualListRow>>,
    labels: Query<(), With<ItemLabel>>,
    mut notes: Query<(&ItemNoteView, &mut TextColor)>,
    disabled_entities: Query<(), With<InteractionDisabled>>,
    theme: Res<Theme>,
    mut commands: Commands,
) {
    let Some(list) = list.0 else {
        return;
    };
    let Ok(children) = lists.get(list) else {
        return;
    };
    commands.run_system_cached_with(theme_items, Some(list));
    for row in children {
        let item_row = rows.get(*row);
        let Ok(parts) = item_row
            .map(|(_, parts, _)| parts)
            .or_else(|_| virtual_rows.get(*row))
        else {
            continue;
        };
        restyle_labels(parts, &labels, &mut commands);
        if let Ok((background, _, row_disabled)) = item_row {
            let disabled = row_disabled || disabled_entities.contains(list);
            restyle_notes(parts, background.0, disabled, &mut notes, theme.colors());
        }
    }
}

/// [`restyle_rows`] for the one `row` whose own [`InteractionDisabled`] came or went.
fn restyle_row(
    row: In<Entity>,
    mut rows: Query<(
        &ItemView,
        Option<&Children>,
        &Hovered,
        &mut BackgroundColor,
        Has<HeaderRow>,
        Has<InteractionDisabled>,
        Has<Pressed>,
    )>,
    lists: Query<(&CornerStyle, Has<NoDefaultItems>, Has<InteractionDisabled>), With<List>>,
    labels: Query<(), With<ItemLabel>>,
    mut notes: Query<(&ItemNoteView, &mut TextColor)>,
    selections: SelectionParam,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    holders: Holders,
    mut commands: Commands,
) {
    let Ok((view, parts, hovered, mut background, is_header, row_disabled, held)) =
        rows.get_mut(row.0)
    else {
        return;
    };
    let Ok((style, own_items, list_disabled)) = lists.get(view.list_ref) else {
        return;
    };
    let disabled = row_disabled || list_disabled;
    // The app, or the palette, draws the backgrounds of its own rows.
    if !own_items {
        let selected = !is_header
            && selections
                .get(view.list_ref)
                .is_some_and(|selection| selection.is_selected(view.item_ref));
        let hovered = !is_header && hover_lock.hovered(*hovered);
        background.set_if_neq(BackgroundColor(row_background(
            theme.colors(),
            *style,
            selected || holders.shows_press(row.0, held) && !disabled,
            hovered,
            disabled,
        )));
    }
    let Some(parts) = parts else {
        return;
    };
    restyle_labels(parts, &labels, &mut commands);
    restyle_notes(parts, background.0, disabled, &mut notes, theme.colors());
}

fn restyle_labels(parts: &[Entity], labels: &Query<(), With<ItemLabel>>, commands: &mut Commands) {
    for &part in parts {
        if labels.contains(part) {
            commands.run_system_cached_with(theme_item_labels, Some(part));
        }
    }
}

fn restyle_notes(
    parts: &[Entity],
    background: Color,
    disabled: bool,
    notes: &mut Query<(&ItemNoteView, &mut TextColor)>,
    colors: &ThemeColors,
) {
    for &part in parts {
        if let Ok((ItemNoteView(tone), mut color)) = notes.get_mut(part) {
            let ink = row_note_ink(colors, *tone, background, disabled);
            color.set_if_neq(TextColor(ink));
        }
    }
}

/// Keeps the note of a row readable when the row's background changes.
fn note_ink_follows_row(
    rows: Query<
        (
            &BackgroundColor,
            &Children,
            &ItemView,
            Has<InteractionDisabled>,
        ),
        Changed<BackgroundColor>,
    >,
    disabled_lists: Query<(), (With<List>, With<InteractionDisabled>)>,
    mut notes: Query<(&ItemNoteView, &mut TextColor)>,
    theme: Res<Theme>,
) {
    for (background, children, view, row_disabled) in &rows {
        let disabled = row_disabled || disabled_lists.contains(view.list_ref);
        for child in children {
            if let Ok((ItemNoteView(tone), mut color)) = notes.get_mut(*child) {
                let ink = row_note_ink(theme.colors(), *tone, background.0, disabled);
                color.set_if_neq(TextColor(ink));
            }
        }
    }
}

/// Whether a note, or a view that may show one, changed since the last run.
fn item_notes_changed(
    notes: ChangedRows<ItemNote>,
    new_views: Query<(), Added<ItemView>>,
    removed: RemovedComponents<ItemNote>,
    theme: Res<Theme>,
) -> bool {
    notes.any() || !new_views.is_empty() || !removed.is_empty() || theme.is_changed()
}

/// Shows, updates and removes the note text in each default view to match the item's
/// [`ItemNote`].
fn sync_item_notes(
    views: Query<
        (
            Entity,
            &ItemView,
            Option<&Children>,
            &BackgroundColor,
            Has<InteractionDisabled>,
        ),
        Without<CustomView>,
    >,
    disabled_lists: Query<(), (With<List>, With<InteractionDisabled>)>,
    changed_notes: ChangedRows<ItemNote>,
    mut removed_notes: RemovedComponents<ItemNote>,
    new_views: Query<Entity, Added<ItemView>>,
    views_of_item: Query<&NoteViews>,
    notes: Query<&ItemNote>,
    mut note_texts: Query<(&mut Text, &mut TextColor, &mut TextFont, &mut ItemNoteView)>,
    theme: Res<Theme>,
    mut commands: Commands,
) {
    // Touch only the new views and those of changed notes, unless the theme changed.
    let affected: Vec<Entity> = if theme.is_changed() {
        views.iter().map(|(view, ..)| view).collect()
    } else {
        let mut affected: Vec<Entity> = new_views.iter().collect();
        for item in changed_notes.iter().chain(removed_notes.read()) {
            if let Ok(of_item) = views_of_item.get(item) {
                affected.extend(of_item.0.iter().copied());
            }
        }
        affected
    };
    // Drain the removals the theme branch skipped, or they are read again.
    removed_notes.clear();
    for view in affected {
        let Ok((view, ItemView { item_ref, list_ref }, children, background, row_disabled)) =
            views.get(view)
        else {
            continue;
        };
        let disabled = row_disabled || disabled_lists.contains(*list_ref);
        let wanted = notes
            .get(*item_ref)
            .ok()
            .filter(|note| !note.text.is_empty());
        let existing = children
            .into_iter()
            .flatten()
            .copied()
            .find(|child| note_texts.contains(*child));
        let color =
            |note: &ItemNote| row_note_ink(theme.colors(), note.tone, background.0, disabled);
        let font = || TextFont {
            font: theme.body_font.clone().into(),
            font_size: Theme::font_size(theme.font_size_caption),
            ..default()
        };
        match (wanted, existing) {
            (Some(note), Some(child)) => {
                if let Ok((mut text, mut text_color, mut text_font, mut view_tone)) =
                    note_texts.get_mut(child)
                {
                    if view_tone.0 != note.tone {
                        view_tone.0 = note.tone;
                    }
                    if text.0 != note.text {
                        text.0.clone_from(&note.text);
                    }
                    text_color.set_if_neq(TextColor(color(note)));
                    text_font.set_if_neq(font());
                }
            }
            (Some(note), None) => {
                commands.entity(view).with_children(|parent| {
                    parent.spawn((
                        Text(note.text.clone()),
                        ItemNoteView(note.tone),
                        TextColor(color(note)),
                        font(),
                        Node {
                            margin: UiRect::left(Val::Px(8.0)),
                            align_self: AlignSelf::Center,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                });
            }
            (None, Some(child)) => commands.entity(child).despawn(),
            (None, None) => {}
        }
    }
}

/// Shows the new text of a renamed `Item<String>` in its default rows.
fn sync_item_label_text(
    renamed: ChangedItems<String>,
    items: Query<(&Item<String>, &NoteViews)>,
    views: Query<&Children, (With<ItemView>, Without<CustomView>)>,
    mut labels: Query<&mut Text, With<ItemLabel>>,
) {
    for (item, of_item) in renamed.iter().filter_map(|(item, _)| items.get(item).ok()) {
        for view in &of_item.0 {
            let Ok(children) = views.get(*view) else {
                continue;
            };
            for child in children {
                if let Ok(mut text) = labels.get_mut(*child)
                    && text.0 != item.data
                {
                    text.0.clone_from(&item.data);
                }
            }
        }
    }
}

/// Names each default row to assistive technology: its label, then its note.
fn sync_item_labels(
    mut views: ParamSet<(
        Query<
            (&ItemView, &mut AccessibilityNode, Has<HeaderRow>),
            (
                Without<CustomView>,
                Or<(
                    Changed<AccessibilityNode>,
                    Changed<ItemView>,
                    Added<HeaderRow>,
                )>,
            ),
        >,
        Query<(&ItemView, &mut AccessibilityNode, Has<HeaderRow>), Without<CustomView>>,
    )>,
    changed_items: ChangedItems<String>,
    changed_notes: ChangedRows<ItemNote>,
    mut removed_notes: RemovedComponents<ItemNote>,
    views_of_item: Query<&NoteViews>,
    items: Query<&Item<String>>,
    notes: Query<&ItemNote>,
) {
    for (view, mut node, is_header) in &mut views.p0() {
        sync_item_label(view, &mut node, is_header, &items, &notes);
    }
    let unnoted = removed_notes
        .read()
        .filter_map(|item| views_of_item.get(item).ok());
    let mut all = views.p1();
    let edited = changed_items
        .iter()
        .map(|(item, _)| item)
        .chain(changed_notes.iter())
        .filter_map(|item| views_of_item.get(item).ok());
    for view in edited.chain(unnoted).flat_map(NoteViews::iter) {
        if let Ok((view, mut node, is_header)) = all.get_mut(view) {
            sync_item_label(view, &mut node, is_header, &items, &notes);
        }
    }
}

fn sync_item_label(
    view: &ItemView,
    node: &mut Mut<AccessibilityNode>,
    is_header: bool,
    items: &Query<&Item<String>>,
    notes: &Query<&ItemNote>,
) {
    if is_header {
        sync_role(node, Role::Heading);
    }
    let Ok(item) = items.get(view.item_ref) else {
        return;
    };
    match notes
        .get(view.item_ref)
        .ok()
        .filter(|note| !note.text.is_empty())
    {
        Some(shown) => sync_label(node, &format!("{} {}", item.data, shown.text)),
        None => sync_label(node, &item.data),
    }
}

/// The text of a default item view, themed when it is inserted and when the [`Theme`] changes.
#[derive(Component, Debug, Clone, Copy)]
#[component(on_insert=Self::on_insert)]
pub(crate) struct ItemLabel;

/// Marks the [`ItemLabel`] of a header row, which is themed as a caption.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct HeaderLabel;

impl ItemLabel {
    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(theme_item_labels, Some(context.entity));
    }
}

/// Marks a default [`ItemView`] of a [`List`], colored by the global `handle_mouse_events`.
#[derive(Component, Debug, Copy, Clone, Default)]
struct DefaultRow;

fn handle_mouse_events(
    t: On<MouseEvent>,
    selections: SelectionParam,
    mut item_views: Query<
        (&ItemView, &Hovered, &mut BackgroundColor, Has<Pressed>),
        With<DefaultRow>,
    >,
    disabled: Query<(), With<InteractionDisabled>>,
    styles: Query<&CornerStyle>,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    mut commands: Commands,
) {
    let kind = t.event().kind;
    if matches!(kind, MouseKind::Click(_) | MouseKind::Drag { .. }) || kind.of_another_button() {
        return;
    }
    let Ok((
        ItemView {
            item_ref: target_item_entity,
            list_ref,
        },
        &under_mouse,
        mut background_color,
        held,
    )) = item_views.get_mut(t.event().event_target())
    else {
        return;
    };
    // A disabled row keeps the look `theme_items` gave it.
    if disabled.contains(t.event().event_target()) || disabled.contains(*list_ref) {
        return;
    }
    track_hold(&mut commands, t.event().event_target(), t.event());
    // A drag or its end can arrive after the pointer left the view, so it must not recolor it.
    if matches!(kind, MouseKind::DragEnd(_)) {
        return;
    }
    let Some(selection) = selections.get(*list_ref) else {
        return;
    };
    let is_selected = selection.is_selected(*target_item_entity);

    let hovered = t.event().hovered_over(&hover_lock, under_mouse);
    let pressed = t.event().pressed_while(held);
    let style = styles.get(*list_ref).copied().unwrap_or(CornerStyle::None);
    background_color.0 = item_background(theme.colors(), style, is_selected || pressed, hovered);
}

/// The [`ItemView`] a pointer event on `target` belongs to, if it is a custom view's.
fn custom_view_of(
    target: Entity,
    parents: &Query<&ChildOf>,
    views: &Query<(), With<CustomView>>,
    nested: &Query<(), NestedWidget>,
) -> Option<Entity> {
    let mut current = target;
    loop {
        if views.contains(current) {
            return Some(current);
        }
        if nested.contains(current) {
            return None;
        }
        current = parents.get(current).ok()?.parent();
    }
}

/// Stops a click that began inside a button, checkbox, list, combo or filter combo in a custom view from
/// reaching the outer list.
///
/// The `ListBox` finds a row from any ancestor of the original target, so a click on a nested
/// combo would otherwise pick the row.
fn keep_nested_clicks_from_row(
    mut click: On<PointerClick>,
    parents: Query<&ChildOf>,
    custom_views: Query<(), With<CustomView>>,
    nested: Query<(), NestedWidget>,
) {
    let row = click.entity;
    if custom_view_of(
        click.original_event_target(),
        &parents,
        &custom_views,
        &nested,
    ) != Some(row)
    {
        click.propagate(false);
    }
}

fn handle_custom_view_mouse_events(
    t: On<MouseEvent>,
    parents: Query<&ChildOf>,
    custom_views: Query<(), With<CustomView>>,
    nested: Query<(), NestedWidget>,
    selections: SelectionParam,
    mut item_views: Query<(&ItemView, &Hovered, &mut BackgroundColor)>,
    disabled: Query<(), With<InteractionDisabled>>,
    styles: Query<&CornerStyle>,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    mut commands: Commands,
) {
    let pressed = t.event().pressed();
    if !(pressed
        || matches!(
            t.event().kind,
            MouseKind::Released(PointerButton::Primary)
                | MouseKind::DragEnd(PointerButton::Primary)
                | MouseKind::Cancel(_)
        ))
    {
        return;
    }
    let Some(view) = custom_view_of(t.event().event_target(), &parents, &custom_views, &nested)
    else {
        return;
    };
    let Ok((item_view, hovered, mut background_color)) = item_views.get_mut(view) else {
        return;
    };
    if disabled.contains(view) || disabled.contains(item_view.list_ref) {
        return;
    }
    track_hold(&mut commands, view, t.event());
    let Some(is_selected) = selections
        .get(item_view.list_ref)
        .map(|selection| selection.is_selected(item_view.item_ref))
    else {
        return;
    };
    let style = styles
        .get(item_view.list_ref)
        .copied()
        .unwrap_or(CornerStyle::None);
    if pressed {
        background_color.0 =
            item_background(theme.colors(), style, true, hover_lock.hovered(*hovered));
        return;
    }
    background_color.0 = item_background(
        theme.colors(),
        style,
        is_selected,
        hover_lock.hovered(*hovered),
    );
}

/// A finger changes no `Hovered`, so its moves repaint the held custom rows here.
fn repaint_held_custom_rows(
    t: On<MouseEvent>,
    parents: Query<&ChildOf>,
    mut item_views: Query<
        (&ItemView, &Hovered, &mut BackgroundColor),
        (With<CustomView>, With<Pressed>),
    >,
    disabled: Query<(), With<InteractionDisabled>>,
    selections: SelectionParam,
    styles: Query<&CornerStyle>,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    holders: Holders,
) {
    if t.event().pointer == PointerId::Mouse
        || !matches!(t.event().kind, MouseKind::Over | MouseKind::Out)
    {
        return;
    }
    // Not `custom_view_of`: a held row is also left from a widget nested in it.
    let target = t.event().event_target();
    for row in std::iter::once(target).chain(parents.iter_ancestors(target)) {
        let Ok((item_view, hovered, mut background_color)) = item_views.get_mut(row) else {
            continue;
        };
        if disabled.contains(row) || disabled.contains(item_view.list_ref) {
            continue;
        }
        let style = styles
            .get(item_view.list_ref)
            .copied()
            .unwrap_or(CornerStyle::None);
        let is_selected = selections
            .get(item_view.list_ref)
            .is_some_and(|selection| selection.is_selected(item_view.item_ref));
        background_color.0 = item_background(
            theme.colors(),
            style,
            is_selected || holders.any(row),
            hover_lock.hovered(*hovered),
        );
    }
}

/// Colors a custom view when the pointer enters or leaves it or anything inside it.
fn custom_view_hover(
    mut item_views: Query<
        (
            Entity,
            &ItemView,
            &Hovered,
            &mut BackgroundColor,
            Has<Pressed>,
        ),
        (With<CustomView>, Changed<Hovered>),
    >,
    disabled: Query<(), With<InteractionDisabled>>,
    selections: SelectionParam,
    styles: Query<&CornerStyle>,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    holders: Holders,
) {
    for (row, item_view, hovered, mut background_color, held) in &mut item_views {
        let style = styles
            .get(item_view.list_ref)
            .copied()
            .unwrap_or(CornerStyle::None);
        let is_selected = selections
            .get(item_view.list_ref)
            .is_some_and(|selection| selection.is_selected(item_view.item_ref));
        let hovered = hover_lock.hovered(*hovered);
        let disabled = disabled.contains(row) || disabled.contains(item_view.list_ref);
        // `Hovered` is the mouse's, so another pointer can still hold a row it has left.
        let pressed = held && !disabled && (hovered || holders.other_than(PointerId::Mouse, row));
        background_color.0 = row_background(
            theme.colors(),
            style,
            is_selected || pressed,
            hovered,
            disabled,
        );
    }
}

/// [`item_background`], or for a disabled row no hover and a quieter fill when selected.
pub(crate) const fn row_background(
    colors: &ThemeColors,
    style: CornerStyle,
    selected: bool,
    hovered: bool,
    disabled: bool,
) -> Color {
    if !disabled {
        item_background(colors, style, selected, hovered)
    } else if selected {
        colors.hovered_selected_item
    } else {
        item_background(colors, style, false, false)
    }
}

/// The background of an [`ItemView`] from its state.
pub(crate) const fn item_background(
    colors: &ThemeColors,
    style: CornerStyle,
    selected: bool,
    hovered: bool,
) -> Color {
    if matches!(style, CornerStyle::Separated) {
        return match (selected, hovered) {
            (true, _) => colors.hovered_selected_item,
            (false, true) => colors.hovered_item,
            (false, false) => Color::NONE,
        };
    }
    match (selected, hovered) {
        (true, true) => colors.selected_hovered_item,
        (true, false) => colors.selected_item,
        (false, true) => colors.hovered_item,
        (false, false) => colors.background_primary,
    }
}

/// The border color of an [`ItemView`].
pub(crate) const fn item_border(colors: &ThemeColors, style: CornerStyle, selected: bool) -> Color {
    match (style, selected) {
        (CornerStyle::Separated, true) => colors.selection_ring,
        (CornerStyle::Separated, false) => Color::NONE,
        (_, true) => colors.border_highlight,
        (_, false) => colors.border,
    }
}

/// A release on a disabled list's view is ignored, so its `Pressed` would outlast the hold.
fn end_held_views_of_disabled_list(
    add: On<Add<InteractionDisabled>>,
    lists: Query<&Children, With<List>>,
    held: Query<(), (With<ItemView>, With<Pressed>)>,
    mut commands: Commands,
) {
    for &view in lists.get(add.entity).into_iter().flatten() {
        if held.contains(view) {
            commands.entity(view).try_remove::<Pressed>();
        }
    }
}

/// Stops a secondary or middle click at its row: the `ListBox` picks on any button.
fn keep_other_buttons_from_picking(
    mut click: On<PointerClick>,
    rows: Query<(), (With<ItemView>, With<ListItem>)>,
) {
    if click.button != PointerButton::Primary && rows.contains(click.entity) {
        click.propagate(false);
    }
}

/// Selects the item whose row the [`ListBox`] picked (a click, or Enter or Space on the
/// active row), as far as the [`Selection`] allows.
///
/// `listbox_update_selection` is not registered: it would set [`Selected`] past the rules of the
/// [`Selection`]. `selection_change` sets it. The `ListBox` also sends this for a click on a
/// selected row, which deselects it where the selection allows. A disabled list picks nothing.
fn on_value_change(
    t: On<ValueChange<Entity>>,
    lists: Query<(), (With<List>, Without<InteractionDisabled>)>,
    item_views: Query<&ItemView>,
    mut selections: SelectionParam,
) {
    let ValueChange { source, value, .. } = *t.event();
    if lists.get(source).is_err() {
        return;
    }
    let Ok(item_view) = item_views.get(value) else {
        return;
    };
    // A nested list can report a row of the list around it.
    if item_view.list_ref != source {
        return;
    }
    selections.pick(source, Some(item_view.item_ref), |selection| {
        selection.toggle_selected(item_view.item_ref)
    });
}

/// Stops the click that follows a finger's pan at the row: the `ListBox` observes `PointerClick`
/// itself and would pick the row the finger lifts on.
fn keep_panned_clicks_from_list(
    mut click: On<PointerClick>,
    rows: Query<(), With<ItemView>>,
    pans: Res<TouchPans>,
) {
    if rows.contains(click.entity) && pans.panned(click.pointer.id) {
        click.propagate(false);
    }
}

/// Toggles the already-selected row the `ListBox` reports as chosen again; a `One` keeps it.
fn on_reselect_row(
    t: On<ReselectListRow>,
    lists: Query<(), (With<List>, Without<InteractionDisabled>)>,
    item_views: Query<&ItemView>,
    mut selections: SelectionParam,
) {
    let ReselectListRow { source, row } = *t.event();
    if lists.get(source).is_err() {
        return;
    }
    let Ok(item_view) = item_views.get(row) else {
        return;
    };
    if item_view.list_ref != source {
        return;
    }
    selections.pick(source, Some(item_view.item_ref), |selection| {
        selection.toggle_selected(item_view.item_ref)
    });
}

/// Keeps the keys a focused [`List`] navigates with from bubbling past it.
///
/// The `ListBox` stops a first press of its own keys but lets repeats, releases and the page
/// keys bubble to the window, where directional navigation would move the focus out. Keys from a focused
/// descendant go on: see [`pass_first_presses_from_descendants`].
fn keep_navigation_keys(
    mut input: On<FocusedInput<KeyboardInput>>,
    lists: Query<(), With<List>>,
    focus: Res<InputFocus>,
) {
    let list = input.event_target();
    if focus.get() != Some(list) || !lists.contains(list) {
        return;
    }
    let key_code = input.event().input.key_code;
    if is_navigation_key(key_code) || matches!(key_code, KeyCode::PageUp | KeyCode::PageDown) {
        input.propagate(false);
    }
}

/// Moves the active row of a focused [`List`] for what the `ListBox` leaves out: held arrow
/// keys (but for up and down a grid of cells), Page Up and Page Down.
fn move_by_repeat_or_page(
    input: On<FocusedInput<KeyboardInput>>,
    focus: Res<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
    lists: Query<(&ActiveDescendant, &ListLayout), With<List>>,
    children: Query<&Children>,
    items: Query<Has<Selected>, With<ListItem>>,
    views: Query<(), With<ItemView>>,
    pages: Pages,
    mut commands: Commands,
) {
    let list = input.event_target();
    if focus.get() != Some(list) {
        return;
    }
    let Ok((active, &layout)) = lists.get(list) else {
        return;
    };
    let key = &input.event().input;
    // `move_by_grid_row` moves up and down a grid of cells.
    if matches!(layout, ListLayout::VerticalGrid { .. })
        && matches!(key.key_code, KeyCode::ArrowUp | KeyCode::ArrowDown)
        && rows_are_cells(
            list,
            &children,
            |e| views.contains(e),
            |e| items.contains(e),
        )
    {
        return;
    }
    let (forward, page) = match key.key_code {
        KeyCode::ArrowUp | KeyCode::ArrowLeft if key.repeat => (false, false),
        KeyCode::ArrowDown | KeyCode::ArrowRight if key.repeat => (true, false),
        KeyCode::PageUp => (false, true),
        KeyCode::PageDown => (true, true),
        _ => return,
    };
    if key.state != ButtonState::Pressed {
        return;
    }
    // The rows the `ListBox` itself steps through.
    let rows: Vec<Entity> = children
        .iter_descendants(list)
        .filter(|row| items.contains(*row))
        .collect();
    let Some(bottom) = rows.len().checked_sub(1) else {
        return;
    };
    let current = rows
        .iter()
        .position(|row| Some(*row) == active.0)
        .or_else(|| rows.iter().position(|row| items.get(*row) == Ok(true)));
    let next = match (current, page) {
        (Some(current), true) => pages.from(list, layout, &rows, current, forward),
        (None, true) => 0,
        (Some(current), false) if forward && current < bottom => current + 1,
        (Some(current), false) if !forward && current > 0 => current - 1,
        (_, false) if forward => 0,
        (_, false) => bottom,
    };
    let Some(&row) = rows.get(next) else {
        return;
    };
    focus_visible.0 = true;
    commands.entity(list).insert(ActiveDescendant(Some(row)));
    commands.trigger(ScrollIntoView { entity: row });
}

/// Moves the active row of a focused grid [`List`] one row up or down, keeping the column.
///
/// The `ListBox` also steps to a neighbor on a first press, from a global observer. An entity's
/// own observer runs after those, so what this one queues replaces that step and its scrolling.
fn move_by_grid_row(
    input: On<FocusedInput<KeyboardInput>>,
    focus: Res<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
    lists: Query<(&ActiveDescendant, &ListLayout), With<List>>,
    children: Query<&Children>,
    views: Query<(Has<ListItem>, Has<Selected>), With<ItemView>>,
    items: Query<(), With<ListItem>>,
    parents: Query<&ChildOf>,
    scrolled: Query<&ScrollPosition>,
    mut commands: Commands,
) {
    let list = input.event_target();
    let key = &input.event().input;
    let forward = match key.key_code {
        KeyCode::ArrowUp => false,
        KeyCode::ArrowDown => true,
        _ => return,
    };
    if key.state != ButtonState::Pressed || focus.get() != Some(list) {
        return;
    }
    let Ok((active, &ListLayout::VerticalGrid { columns })) = lists.get(list) else {
        return;
    };
    if !rows_are_cells(
        list,
        &children,
        |e| views.contains(e),
        |e| items.contains(e),
    ) {
        return;
    }
    // Every view takes a cell, but only a `ListItem` can be the active row.
    let cells: Vec<(Entity, bool, bool)> = children
        .get(list)
        .into_iter()
        .flatten()
        .filter_map(|&view| {
            let (pickable, selected) = views.get(view).ok()?;
            Some((view, pickable, selected))
        })
        .collect();
    let pickable: Vec<bool> = cells.iter().map(|&(_, pickable, _)| pickable).collect();
    let current = cells
        .iter()
        .position(|&(view, ..)| Some(view) == active.0)
        .or_else(|| cells.iter().position(|&(.., selected)| selected));
    let next = match current {
        Some(current) => {
            row_step(&pickable, usize::from(columns.max(1)), current, forward).unwrap_or(current)
        }
        None if forward => pickable.iter().position(|&it| it).unwrap_or(0),
        None => pickable.iter().rposition(|&it| it).unwrap_or(0),
    };
    let Some(&(row, true, _)) = cells.get(next) else {
        return;
    };

    let positions: Vec<(Entity, Vec2)> = std::iter::once(list)
        .chain(parents.iter_ancestors(list))
        .filter_map(|entity| Some((entity, scrolled.get(entity).ok()?.0)))
        .collect();
    commands.queue(move |world: &mut World| {
        for (entity, position) in positions {
            if let Some(mut scroll) = world.get_mut::<ScrollPosition>(entity)
                && scroll.0 != position
            {
                scroll.0 = position;
            }
        }
    });
    if current != Some(next) {
        focus_visible.0 = true;
    }
    commands.entity(list).insert(ActiveDescendant(Some(row)));
    commands.trigger(ScrollIntoView { entity: row });
}

/// Whether every `ListItem` of a grid `list` is a direct [`ItemView`] child or inside one. If not,
/// the rows have no known columns, and up and down step through them as left and right do.
fn rows_are_cells(
    list: Entity,
    children: &Query<&Children>,
    is_view: impl Fn(Entity) -> bool,
    is_row: impl Fn(Entity) -> bool,
) -> bool {
    children
        .get(list)
        .into_iter()
        .flatten()
        .filter(|&&child| !is_view(child))
        .all(|&child| !is_row(child) && !children.iter_descendants(child).any(&is_row))
}

/// The cell of a grid of `columns` in the nearest row past the one of `from` that has a pickable
/// cell, as near to the column of `from` as that row has one.
fn row_step(pickable: &[bool], columns: usize, from: usize, forward: bool) -> Option<usize> {
    let column = from % columns;
    let mut row = from / columns;
    loop {
        row = if forward {
            row + 1
        } else {
            row.checked_sub(1)?
        };
        let start = row * columns;
        if start >= pickable.len() {
            return None;
        }
        let nearest = (start..pickable.len().min(start + columns))
            .filter(|&cell| pickable.get(cell) == Some(&true))
            .min_by_key(|&cell| (cell % columns).abs_diff(column));
        if nearest.is_some() {
            return nearest;
        }
    }
}

/// Measures how far Page Up and Page Down move in a [`List`], from the last layout.
#[derive(SystemParam)]
pub(crate) struct Pages<'w, 's> {
    nodes: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform)>,
    areas: Query<'w, 's, (&'static Node, Has<FixedNode>)>,
    parents: Query<'w, 's, &'static ChildOf>,
    viewport: UiViewport<'w, 's>,
}

impl Pages<'_, '_> {
    /// The index in `rows` a page on from `current`: the furthest row within the length of
    /// the view, one row on at least, and the end of the list when there is none.
    pub(crate) fn from(
        &self,
        list: Entity,
        layout: ListLayout,
        rows: &[Entity],
        current: usize,
        forward: bool,
    ) -> usize {
        let horizontal = matches!(layout, ListLayout::Horizontal);
        // Where a row is along the paging axis and across it.
        let spot = |row: Entity| {
            let (computed, transform) = self.nodes.get(row).ok()?;
            let center = transform.translation * computed.inverse_scale_factor();
            let spot = if horizontal { center } else { center.yx() };
            (computed.size() != Vec2::ZERO).then_some(spot)
        };
        let end = if forward {
            rows.len().saturating_sub(1)
        } else {
            0
        };
        let Some(from) = rows.get(current).and_then(|row| spot(*row)) else {
            return current;
        };
        let sign = if forward { 1.0 } else { -1.0 };
        // Each row further on: its index, how far on it is and how far to the side.
        let further: Vec<(usize, f32, f32)> = rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| {
                let to = spot(*row)?;
                let on = (to.x - from.x) * sign;
                (on > 0.5).then(|| (index, on, (to.y - from.y).abs()))
            })
            .collect();
        let length = self.view_length(list, horizontal) + 0.5;
        let reach = further
            .iter()
            .map(|&(_, on, _)| on)
            .filter(|on| *on <= length)
            .max_by(f32::total_cmp)
            .or_else(|| further.iter().map(|&(_, on, _)| on).min_by(f32::total_cmp));
        let Some(reach) = reach else {
            return end;
        };
        further
            .iter()
            .filter(|(_, on, _)| (on - reach).abs() <= 0.5)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map_or(end, |&(index, ..)| index)
    }

    /// The length of what `list` scrolls in, itself or around it, else of the window.
    fn view_length(&self, list: Entity, horizontal: bool) -> f32 {
        let along = |size: Vec2| if horizontal { size.x } else { size.y };
        for entity in std::iter::once(list).chain(self.parents.iter_ancestors(list)) {
            let Ok((node, fixed)) = self.areas.get(entity) else {
                continue;
            };
            let overflow = if horizontal {
                node.overflow.x
            } else {
                node.overflow.y
            };
            if overflow == OverflowAxis::Scroll
                && let Ok((computed, _)) = self.nodes.get(entity)
            {
                return along(computed.size() * computed.inverse_scale_factor());
            }
            // A popup is not clipped by what is around it.
            if fixed {
                break;
            }
        }
        self.viewport.size_of(list).map_or(0.0, along)
    }
}

/// Lets a first press of an arrow key, Home or End from a focused descendant of a [`List`]
/// (a button in a custom item view) go on past the list.
///
/// The `ListBox` takes any first press that reaches it, so stop it on the child it comes
/// through and send it on from the list's parent.
fn pass_first_presses_from_descendants(
    mut input: On<FocusedInput<KeyboardInput>>,
    parents: Query<&ChildOf>,
    lists: Query<Option<&ChildOf>, With<List>>,
    windows: Query<Entity, With<PrimaryWindow>>,
    mut commands: Commands,
) {
    let key = &input.event().input;
    if key.state != ButtonState::Pressed || key.repeat || !is_navigation_key(key.key_code) {
        return;
    }
    let Ok(child_of) = parents.get(input.event_target()) else {
        return;
    };
    let Ok(list_parent) = lists.get(child_of.parent()) else {
        return;
    };
    let Some(next) = list_parent
        .map(ChildOf::parent)
        .or_else(|| windows.iter().next())
    else {
        return;
    };
    input.propagate(false);
    let mut passed = input.event().clone();
    passed.focused_entity = next;
    commands.trigger(passed);
}

/// Whether `key_code` is one a `ListBox` moves its active row with on a first press.
const fn is_navigation_key(key_code: KeyCode) -> bool {
    matches!(
        key_code,
        KeyCode::ArrowUp
            | KeyCode::ArrowDown
            | KeyCode::ArrowLeft
            | KeyCode::ArrowRight
            | KeyCode::Home
            | KeyCode::End
    )
}

/// Puts [`Selected`] on a view, or takes it off, to match its item.
pub(crate) fn sync_selected(
    commands: &mut Commands,
    view: Entity,
    was_selected: bool,
    is_selected: bool,
) {
    match (was_selected, is_selected) {
        (false, true) => {
            commands.entity(view).insert(Selected);
        }
        (true, false) => {
            commands.entity(view).remove::<Selected>();
        }
        (false, false) | (true, true) => {}
    }
}

/// Puts [`ListBoxMultiSelect`] on a list, or takes it off, to match its selection.
pub(crate) fn sync_multi_select(
    commands: &mut Commands,
    list: Entity,
    was_multi: bool,
    selection: &SelectionValue,
) {
    match (was_multi, selection.allow_multiple()) {
        (false, true) => {
            commands.entity(list).insert(ListBoxMultiSelect);
        }
        (true, false) => {
            commands.entity(list).remove::<ListBoxMultiSelect>();
        }
        (false, false) | (true, true) => {}
    }
}

fn selection_change(
    q: Query<Entity, Changed<Selection>>,
    selections: SelectionParam,
    lists: Query<
        (
            Entity,
            Option<&Children>,
            &Selection,
            &CornerStyle,
            Has<ListBoxMultiSelect>,
        ),
        (With<List>, Without<NoDefaultItems>),
    >,
    mut item_views: Query<(
        &ItemView,
        &Hovered,
        &mut BackgroundColor,
        &mut BorderColor,
        Has<Selected>,
        Has<HeaderRow>,
        Has<InteractionDisabled>,
        Has<Pressed>,
    )>,
    disabled_lists: Query<(), (With<List>, With<InteractionDisabled>)>,
    theme: Res<Theme>,
    mut commands: Commands,
    hover_lock: Res<HoverLock>,
    holders: Holders,
) {
    let changed: EntityHashSet = q.iter().collect();
    if changed.is_empty() {
        return;
    }
    for (list_ref, children, list_selection, style, is_multi) in lists {
        if !list_selection.is_changed(list_ref, |e| changed.contains(&e)) {
            continue;
        }
        let Some(selection) = selections.get(list_ref) else {
            continue;
        };
        sync_multi_select(&mut commands, list_ref, is_multi, selection);

        for item_view_id in children.map_or_default(RelationshipTarget::iter) {
            let Ok((
                item_view,
                hovered,
                mut bg,
                mut border_color,
                was_selected,
                is_header,
                row_disabled,
                held,
            )) = item_views.get_mut(item_view_id)
            else {
                continue;
            };
            if is_header {
                continue;
            }

            let is_selected = selection.is_selected(item_view.item_ref);
            sync_selected(&mut commands, item_view_id, was_selected, is_selected);
            let disabled = row_disabled || disabled_lists.contains(list_ref);
            bg.0 = row_background(
                theme.colors(),
                *style,
                is_selected || holders.shows_press(item_view_id, held) && !disabled,
                hover_lock.hovered(*hovered),
                disabled,
            );
            border_color.set_all(item_border(theme.colors(), *style, is_selected));
        }
    }
}

/// The items of a list or palette, in the order their views should have.
pub(crate) struct ViewOrder {
    pub(crate) list_ref: Entity,
    pub(crate) items: Arc<[Entity]>,
}

fn sync_list_views(
    mut changes: StructureChanges<List, String>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    for list_ref in changes.affected(&selections) {
        commands.run_system_cached_with(sync_item_views, list_ref);
    }
}

/// Spawns, drops and orders the item views of `list_ref` to match its items.
fn sync_item_views(
    list_ref: In<Entity>,
    items_query: Query<&Item<String>>,
    headers: Query<&ItemHeader>,
    mut commands: Commands,
    lists: Query<
        (Option<&Children>, Option<&ItemViewCreator>),
        (With<List>, Without<NoDefaultItems>, Without<ListDormant>),
    >,
    item_views: Query<(Entity, &ItemView)>,
    header_rows: Query<(), With<HeaderRow>>,
    selections: SelectionParam,
) {
    let list_ref = &list_ref.0;
    let Ok((children, creator)) = lists.get(*list_ref) else {
        return;
    };
    let selection = selections.get(*list_ref);
    let items = selections
        .get_items(*list_ref)
        .map_or(&[][..], |(_, items)| items);

    let existing = children.map_or_default(|c| {
        c.iter()
            .filter_map(|c| item_views.get(c).ok())
            .collect::<Vec<_>>()
    });

    // A header row is drawn from the string; the creator draws the other rows without one.
    let keeps = |view: Entity, item: Entity| {
        items_query.contains(item) || (creator.is_some() && !header_rows.contains(view))
    };
    let builds = |item: Entity| {
        items_query.contains(item)
            || (creator.is_some() && !headers.get(item).is_ok_and(|header| header.0))
    };
    let kept: HashSet<Entity> = existing
        .iter()
        .filter(|(view_ref, view)| keeps(*view_ref, view.item_ref))
        .map(|(_, view)| view.item_ref)
        .collect();
    let buildable = |item: &Entity| kept.contains(item) || builds(*item);
    if existing
        .iter()
        .all(|(view_ref, view)| keeps(*view_ref, view.item_ref))
        && existing
            .iter()
            .map(|(_, view)| view.item_ref)
            .eq(items.iter().copied().filter(buildable))
    {
        return;
    }

    let mut commands_run = Vec::new();
    let wanted: HashSet<Entity> = items.iter().copied().filter(buildable).collect();
    let mut shown = HashSet::with_capacity(existing.len());
    for (view_ref, ItemView { item_ref, .. }) in existing {
        if !keeps(view_ref, *item_ref) || !wanted.contains(item_ref) || !shown.insert(*item_ref) {
            // a view without a buildable item, or a second view of one
            commands.entity(view_ref).despawn();
        }
    }

    for &item_ref in items.iter().filter(|item_ref| !shown.contains(*item_ref)) {
        if !builds(item_ref) {
            continue;
        }
        let item = items_query.get(item_ref).ok();
        let is_selected = selection.is_some_and(|selection| selection.is_selected(item_ref));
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
                    // A horizontal flex row overflows a narrow list instead of squeezing rows.
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::Stretch,
                    align_items: AlignItems::Stretch,
                    padding: UiRect::ZERO,
                    ..default()
                },
                ItemView {
                    item_ref,
                    list_ref: *list_ref,
                },
            ));
            if headers.get(item_ref).is_ok_and(|header| header.0)
                && let Some(item) = item
            {
                // No `ListItem`: the `ListBox` neither walks to the row nor picks it.
                view.remove::<(ListItem, Selectable)>()
                    .insert(HeaderRow)
                    .with_children(|parent| {
                        parent.spawn((
                            Text(item.data.clone()),
                            ItemLabel,
                            HeaderLabel,
                            Pickable::IGNORE,
                        ));
                    });
                return;
            }
            if is_selected {
                view.insert(Selected);
            }
            if let Some(creator) = creator {
                let spawner = ItemViewSpawner {
                    item: item_ref,
                    view: view.id(),
                };
                view.insert(CustomView).observe(keep_nested_clicks_from_row);
                let create = creator.create;
                commands_run.push((create, spawner));
            } else if let Some(item) = item {
                view.insert(DefaultRow).with_children(|parent| {
                    parent.spawn((Text(item.data.clone()), ItemLabel, Pickable::IGNORE));
                });
            }
        });
    }

    for (create, spawner) in commands_run {
        commands.run_system_with(create, spawner);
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

/// Puts the item views of a list or palette in the order of its items; other children keep
/// their side of the views.
pub(crate) fn order_item_views(
    input: In<ViewOrder>,
    lists: Query<&Children>,
    item_views: Query<&ItemView>,
    mut commands: Commands,
) {
    let ViewOrder { list_ref, items } = &*input;
    let Ok(children) = lists.get(*list_ref) else {
        return;
    };
    let is_view = |child| item_views.contains(child);
    let views = items_in_order(
        children.iter().filter(|child| is_view(*child)),
        items,
        |child| item_views.get(child).ok().map(|view| view.item_ref),
    );
    if let Some(ordered) = order_views(children, is_view, &views, &[]) {
        commands.entity(*list_ref).replace_children(&ordered);
    }
}

fn on_insert_selection(t: On<Insert<Selection>>, mut commands: Commands) {
    commands.run_system_cached_with(sync_item_views, t.event().event_target());
}

/// A list inserted after its selection and items builds its views now.
fn on_insert_list(t: On<Insert<List>>, mut commands: Commands) {
    commands.run_system_cached_with(sync_item_views, t.event().event_target());
}

fn theme_items(
    list_id: In<Option<Entity>>,
    mut lists: Query<
        (Entity, Option<&Children>, &ListLayout, &CornerStyle),
        (With<List>, Without<NoDefaultItems>),
    >,
    theme: Res<Theme>,
    mut item_views: Query<(
        &ItemView,
        &Hovered,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
        Has<HeaderRow>,
        Has<InteractionDisabled>,
        Has<Pressed>,
    )>,
    disabled_lists: Query<(), (With<List>, With<InteractionDisabled>)>,
    selections: SelectionParam,
    hover_lock: Res<HoverLock>,
    holders: Holders,
) {
    let no_selection = SelectionValue::default();

    for (list_ref, children, layout, corner_style) in one_or_all(&mut lists, list_id.0) {
        let Some(children) = children else {
            continue;
        };
        // A popup list also holds its scroll bar, which is no row.
        let views = children
            .iter()
            .filter(|child| item_views.contains(*child))
            .collect::<Vec<_>>();
        let count = views.len();
        let selection = selections.get(list_ref).unwrap_or(&no_selection);

        for (i, item_view_id) in views.into_iter().enumerate() {
            let Ok((
                ItemView { item_ref, .. },
                hovered,
                mut node,
                mut bg,
                mut border_color,
                is_header,
                row_disabled,
                held,
            )) = item_views.get_mut(item_view_id)
            else {
                continue;
            };

            // A header is never selected or hovered.
            let is_selected = !is_header && selection.is_selected(*item_ref);
            let hovered = !is_header && hover_lock.hovered(*hovered);

            let disabled = row_disabled || disabled_lists.contains(list_ref);
            bg.0 = row_background(
                theme.colors(),
                *corner_style,
                is_selected || holders.shows_press(item_view_id, held) && !disabled,
                hovered,
                disabled,
            );
            border_color.set_all(item_border(theme.colors(), *corner_style, is_selected));

            let mut wanted = node.clone();
            wanted.padding = theme.item_padding;
            theme_item_border(&mut wanted, *corner_style, *layout, i, count, &theme);
            node.set_if_neq(wanted);
        }
    }
}

fn theme_item_labels(
    item_label: In<Option<Entity>>,
    mut item_labels: Query<
        (
            &mut TextColor,
            &mut TextFont,
            Has<HeaderLabel>,
            Option<&ChildOf>,
        ),
        With<ItemLabel>,
    >,
    rows: Query<(Option<&ItemView>, Option<&VirtualListRow>)>,
    disabled: Query<(), With<InteractionDisabled>>,
    theme: Res<Theme>,
) {
    for (mut text_color, mut text_font, is_header, child_of) in
        one_or_all(&mut item_labels, item_label.0)
    {
        let row = child_of.map(ChildOf::parent);
        let list = row
            .and_then(|row| rows.get(row).ok())
            .and_then(|(view, virtual_row)| {
                view.map(|view| view.list_ref)
                    .or_else(|| virtual_row.map(|row| row.list))
            });
        let is_disabled = [row, list]
            .into_iter()
            .flatten()
            .any(|entity| disabled.contains(entity));
        let (ink, size) = if is_header {
            (
                theme.colors().text_secondary,
                Theme::font_size(theme.font_size_caption),
            )
        } else {
            (
                if is_disabled {
                    theme.colors().text_disabled
                } else {
                    theme.colors().text_primary
                },
                Theme::font_size(theme.font_size_secondary),
            )
        };
        text_color.set_if_neq(TextColor(ink));
        let font = theme.body_font.clone().into();
        if text_font.font != font {
            text_font.font = font;
        }
        if text_font.font_size != size {
            text_font.font_size = size;
        }
    }
}

fn theme_lists(
    list: In<Option<Entity>>,
    theme: Res<Theme>,
    mut lists: Query<
        (
            &mut Node,
            &mut BackgroundColor,
            &mut BorderColor,
            &mut AppSpacing,
            &ListLayout,
            &CornerStyle,
        ),
        With<List>,
    >,
) {
    for (mut node, mut background, mut border, mut spacing, layout, corner_style) in
        one_or_all(&mut lists, list.0)
    {
        let mut wanted = node.clone();
        wanted.border = match *corner_style {
            CornerStyle::FollowLayout | CornerStyle::None => UiRect::all(theme.border_thickness),
            CornerStyle::Tabs | CornerStyle::Separated => UiRect::ZERO,
        };
        if matches!(*corner_style, CornerStyle::Separated) {
            background.0 = Color::NONE;
            separate(&mut wanted, &mut spacing);
        } else {
            background.0 = theme.colors().background_primary;
            join(&mut wanted, &mut spacing);
        }
        border.set_all(theme.colors().border);

        let radius = match *corner_style {
            CornerStyle::FollowLayout => BorderRadius::all(theme.control_radius),
            CornerStyle::Tabs => match *layout {
                ListLayout::Vertical | ListLayout::VerticalGrid { .. } => {
                    BorderRadius::left(theme.control_radius)
                }
                ListLayout::Horizontal => BorderRadius::top(theme.control_radius),
            },
            CornerStyle::None | CornerStyle::Separated => BorderRadius::all(Val::Px(0.0)),
        };
        wanted.border_radius = radius;
        node.set_if_neq(wanted);
    }
}

/// Puts the padding and gaps of [`CornerStyle::Separated`] on a list, keeping the app's own.
fn separate(node: &mut Node, spacing: &mut AppSpacing) {
    let padding = UiRect::all(SEPARATED_LIST_PADDING);
    let app = spacing.0.get_or_insert(Spacing {
        padding: node.padding,
        row_gap: node.row_gap,
        column_gap: node.column_gap,
    });
    // A value the app set since the last restyle replaces the one remembered.
    if node.padding != padding {
        app.padding = node.padding;
    }
    if node.row_gap != SEPARATED_ROW_GAP {
        app.row_gap = node.row_gap;
    }
    if node.column_gap != SEPARATED_ROW_GAP {
        app.column_gap = node.column_gap;
    }
    node.padding = padding;
    node.row_gap = SEPARATED_ROW_GAP;
    node.column_gap = SEPARATED_ROW_GAP;
}

/// Undoes [`separate`], leaving alone what the app has changed since.
fn join(node: &mut Node, spacing: &mut AppSpacing) {
    let Some(app) = spacing.0.take() else {
        return;
    };
    if node.padding == UiRect::all(SEPARATED_LIST_PADDING) {
        node.padding = app.padding;
    }
    if node.row_gap == SEPARATED_ROW_GAP {
        node.row_gap = app.row_gap;
    }
    if node.column_gap == SEPARATED_ROW_GAP {
        node.column_gap = app.column_gap;
    }
}

/// Which corners of a list of `count` items the item at `index` lies in: top left, top right,
/// bottom right and bottom left.
fn outer_corners(index: usize, count: usize, layout: ListLayout) -> [bool; 4] {
    let columns = match layout {
        ListLayout::Vertical => 1,
        ListLayout::Horizontal => count,
        ListLayout::VerticalGrid { columns } => usize::from(columns),
    }
    .max(1);
    let top = index < columns;
    let bottom = index / columns == count.saturating_sub(1) / columns;
    let left = index.is_multiple_of(columns);
    let right = index % columns == columns - 1;
    [top && left, top && right, bottom && right, bottom && left]
}

fn theme_item_border(
    node: &mut Node,
    corner_style: CornerStyle,
    layout: ListLayout,
    i: usize,
    count: usize,
    theme: &Theme,
) {
    match corner_style {
        CornerStyle::Tabs => {
            node.border_radius = match layout {
                ListLayout::Vertical | ListLayout::VerticalGrid { .. } => {
                    BorderRadius::left(theme.control_radius)
                }
                ListLayout::Horizontal => BorderRadius::top(theme.control_radius),
            };
            node.border = UiRect::all(Val::Px(1.0));
        }
        CornerStyle::FollowLayout => {
            node.border = UiRect::ZERO;
            let radius = |round| {
                if round {
                    theme.control_radius
                } else {
                    Val::ZERO
                }
            };
            let [top_left, top_right, bottom_right, bottom_left] =
                outer_corners(i, count, layout).map(radius);
            node.border_radius = BorderRadius::new(top_left, top_right, bottom_right, bottom_left);
        }
        CornerStyle::None => {
            node.border = UiRect::ZERO;
            node.border_radius = BorderRadius::ZERO;
        }
        CornerStyle::Separated => {
            // A transparent border keeps selecting a row from moving its content.
            node.border = UiRect::all(SEPARATED_RING_WIDTH);
            node.border_radius = BorderRadius::all(theme.control_radius);
            node.padding = SEPARATED_ITEM_PADDING;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS};

    #[test]
    fn a_note_keeps_its_tone_on_a_resting_row_and_turns_primary_on_a_selected_one() {
        for c in [DEFAULT_LIGHT_THEME_COLORS, DEFAULT_DARK_THEME_COLORS] {
            assert_eq!(note_ink(&c, NoteTone::Warning, Color::NONE), c.warning_text);
            assert_eq!(
                note_ink(&c, NoteTone::Secondary, c.background_primary),
                c.text_secondary
            );
            assert_eq!(
                note_ink(&c, NoteTone::Secondary, c.selected_item),
                c.text_primary
            );
            assert_eq!(
                note_ink(&c, NoteTone::Warning, c.selected_hovered_item),
                c.text_primary
            );
        }
    }

    #[test]
    fn a_row_step_keeps_the_column_and_skips_rows_without_a_pickable_cell() {
        // Two full rows, a row of headers and a short last row.
        let cells = [
            true, true, true, true, true, true, false, false, false, true,
        ];

        assert_eq!(row_step(&cells, 3, 1, true), Some(4));
        assert_eq!(row_step(&cells, 3, 4, true), Some(9));
        assert_eq!(row_step(&cells, 3, 9, false), Some(3));
        assert_eq!(row_step(&cells, 3, 9, true), None);
        assert_eq!(row_step(&cells, 3, 2, false), None);
    }

    #[test]
    fn an_item_rounds_only_the_corners_of_the_list_it_lies_in() {
        const fn grid(columns: u16) -> ListLayout {
            ListLayout::VerticalGrid { columns }
        }
        // Each row: layout, item count, then per item the corners in the order tl tr br bl.
        let cases: &[(ListLayout, &[&str])] = &[
            (ListLayout::Vertical, &["xxxx"]),
            (ListLayout::Vertical, &["xx..", "....", "..xx"]),
            (ListLayout::Horizontal, &["xxxx"]),
            (ListLayout::Horizontal, &["x..x", "....", ".xx."]),
            (grid(0), &["xx..", "..xx"]),
            (grid(1), &["xxxx"]),
            (grid(3), &["x..x"]),
            (grid(3), &["x..x", "....", ".xx."]),
            (grid(3), &["x...", "....", ".x..", "...x", "....", "..x."]),
            (grid(3), &["x...", "....", ".x..", "...x", "...."]),
            (grid(3), &["x...", "....", ".x..", "...x"]),
        ];
        for (layout, items) in cases {
            for (index, expected) in items.iter().enumerate() {
                let actual: String = outer_corners(index, items.len(), *layout)
                    .map(|round| if round { 'x' } else { '.' })
                    .iter()
                    .collect();
                assert_eq!(
                    &actual,
                    expected,
                    "item {index} of {}, {layout:?}",
                    items.len()
                );
            }
        }
    }
}
