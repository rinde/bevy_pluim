//! `TabBar`: a row of tabs, one per item of a [`Selection`], on `bevy_ui_widgets`' tab list.

use std::sync::Arc;

use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusedInput, InputFocus, InputFocusSystems};
use bevy::picking::events::PointerClick;
use bevy::picking::hover::Hovered;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Selected};
use bevy::ui_widgets::{SelectedTab, Tab, TabList, ValueChange};

use crate::HoverLock;
use crate::button::restyle_on;
use crate::disabled::restyle_owner_on;
use crate::focus::{
    AccessibilitySync, HiddenDirty, KeepsDisabledPress, collect_hidden_changes, is_hidden,
    sync_label,
};
use crate::indicator::{self, Indicator};
use crate::list::{NoteViewOf, NoteViews};
use crate::scroll_area::TouchPans;
use crate::segmented_control::segment_colors;
use crate::select::{
    ChangedItems, Item, Selection, SelectionParam, StructureChanges, items_change, items_in_order,
};
use crate::theme::Theme;

const TAB_HEIGHT: f32 = 30.0;
const TAB_MIN_WIDTH: f32 = 48.0;
const TAB_SIDE_PADDING: f32 = 12.0;
const BAR_PADDING: f32 = 3.0;
const TAB_GAP: f32 = 2.0;
const TAB_FONT_SIZE: f32 = 13.0;

/// Registers the systems and observers of [`TabBar`].
#[derive(Debug, Copy, Clone)]
pub struct TabBarPlugin;

impl Plugin for TabBarPlugin {
    fn build(&self, app: &mut App) {
        restyle_on::<TabBar, InteractionDisabled, _>(app, theme_tab_bars);
        restyle_owner_on(app, TabBarTab::owner, theme_tab_bars);
        app.add_systems(
            Update,
            (
                (|| None::<Entity>)
                    .pipe(theme_tab_bars)
                    .run_if(resource_changed::<Theme>),
                sync_bar_views
                    .run_if(any_with_component::<TabBar>)
                    .after(items_change),
                selection_change.after(sync_bar_views),
                hover_change,
                sync_label_text,
                (
                    indicator::spawn::<TabIndicator, TabBar>,
                    indicator::animate::<TabIndicator, TabBar, TabBarTab>,
                )
                    .chain(),
            ),
        )
        .add_systems(
            PostUpdate,
            (
                sync_accessibility.in_set(AccessibilitySync),
                // Run after the tab list's roving `TabIndex`, so a hidden bar's -1 wins.
                sync_tab_index
                    .after(collect_hidden_changes)
                    .after(InputFocusSystems::FocusChangeEvents),
                // The tab list marks and unmarks before the focus change events.
                sync_unindexed_selected.after(InputFocusSystems::FocusChangeEvents),
            ),
        )
        .add_observer(on_insert_selection)
        .add_observer(on_insert_bar)
        .add_observer(on_value_change)
        .add_observer(drop_disabled_tab_index::<InteractionDisabled>)
        .add_observer(drop_disabled_tab_index::<TabIndex>)
        .add_observer(restore_tab_index)
        .add_observer(keep_panned_clicks_from_tab_list)
        .add_observer(keep_navigation_keys)
        .register_type::<TabBar>()
        .register_type::<TabBarTab>();
    }
}

fn own_node() -> Node {
    Node {
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        align_self: AlignSelf::FlexStart,
        padding: UiRect::all(Val::Px(BAR_PADDING)),
        column_gap: Val::Px(TAB_GAP),
        ..default()
    }
}

/// A row of tabs that picks one item.
///
/// Give it a [`Selection`] of [`SelectionValue::One`](crate::select::SelectionValue::One)
/// over [`Item<String>`]s; it shows one [`TabBarTab`] per item.
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use bevy_pluim::tab_bar::TabBar;
/// # use bevy_pluim::select::{Item, Selection};
/// fn setup(mut commands: Commands) {
///     commands.spawn((
///         TabBar,
///         Selection::builder()
///             .one()
///             .build_with_items(["General", "Audio"].map(Item::new)),
///     ));
/// }
/// ```
///
/// The bar is a [`TabList`] and each tab a [`Tab`]; the [`Selection`] decides the selected tab.
#[derive(Component, Debug, Copy, Clone, Default, Reflect)]
#[reflect(Component)]
#[component(on_insert = Self::on_insert, on_add = Self::on_add)]
#[require(
    Name::new("TabBar"),
    Node = own_node(),
    BackgroundColor::default(),
    TabList::default(),
    KeepsDisabledPress,
)]
pub struct TabBar;

impl TabBar {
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
            .run_system_cached_with(theme_tab_bars, Some(context.entity));
    }
}

/// The highlight behind the selected tab of a [`TabBar`].
#[derive(Component, Debug, Copy, Clone)]
#[require(Name::new("TabIndicator"), Node, BackgroundColor::default())]
struct TabIndicator {
    owner: Entity,
}

impl Indicator for TabIndicator {
    fn of(owner: Entity) -> Self {
        Self { owner }
    }

    fn owner(&self) -> Entity {
        self.owner
    }
}

/// One tab of a [`TabBar`]: a [`Tab`] showing one item.
///
/// Read its fields with [`item`](Self::item) and [`owner`](Self::owner).
///
/// ```compile_fail
/// use bevy_pluim::tab_bar::TabBarTab;
/// # let (item, bar) = (bevy::prelude::Entity::PLACEHOLDER, bevy::prelude::Entity::PLACEHOLDER);
/// let _ = TabBarTab { item, owner: bar };
/// ```
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::tab_bar::TabBarTab;
/// fn change(mut tabs: Query<&mut TabBarTab>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(immutable)]
#[require(
    Name::new("TabBarTab"),
    Tab,
    Hovered,
    BackgroundColor::default(),
    KeepsDisabledPress
)]
pub struct TabBarTab {
    item: Entity,
    owner: Entity,
}

impl TabBarTab {
    pub(crate) const fn new(item: Entity, owner: Entity) -> Self {
        Self { item, owner }
    }

    /// The item this tab shows and selects.
    #[must_use]
    pub const fn item(&self) -> Entity {
        self.item
    }

    /// The [`TabBar`] this tab belongs to.
    #[must_use]
    pub const fn owner(&self) -> Entity {
        self.owner
    }
}

#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
struct TabBarTabLabel;

/// Stops the click that follows a finger's pan or long press at the tab: the tab list observes
/// `PointerClick` itself and would select the tab the finger lifts on.
fn keep_panned_clicks_from_tab_list(
    mut click: On<PointerClick>,
    tabs: Query<(), With<TabBarTab>>,
    pans: Res<TouchPans>,
) {
    if tabs.contains(click.entity) && pans.panned(click.pointer.id) {
        click.propagate(false);
    }
}

/// Keeps left, right, Home and End on a focused tab from reaching directional navigation.
///
/// The tab list stops only the first press, so this stops repeats and releases too.
fn keep_navigation_keys(
    mut input: On<FocusedInput<KeyboardInput>>,
    tabs: Query<(), With<TabBarTab>>,
    focus: Res<InputFocus>,
) {
    let tab = input.event_target();
    if focus.get() != Some(tab) || !tabs.contains(tab) {
        return;
    }
    if matches!(
        input.event().input.key_code,
        KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::Home | KeyCode::End
    ) {
        input.propagate(false);
    }
}

/// Selects the item of the tab the tab list asks for.
fn on_value_change(
    change: On<ValueChange<Option<Entity>>>,
    bars: Query<(), With<TabBar>>,
    tabs: Query<&TabBarTab>,
    mut selections: SelectionParam,
) {
    let bar = change.event().source;
    if !bars.contains(bar) {
        return;
    }
    let Some(tab) = change.event().value else {
        return;
    };
    let Ok(tab) = tabs.get(tab) else {
        return;
    };
    if tab.owner() != bar {
        return;
    }
    selections.pick(bar, Some(tab.item()), |selection| {
        selection.set_selection([tab.item()])
    });
}

fn style_bar(theme: &Theme, mut node: Mut<Node>, mut background: Mut<BackgroundColor>) {
    let mut styled = node.clone();
    styled.border_radius = BorderRadius::all(theme.control_radius);
    // Write only on a difference: any write lays the tree out again.
    node.set_if_neq(styled);
    background.set_if_neq(BackgroundColor(theme.colors().segmented_track));
}

fn style_tab(theme: &Theme, mut node: Mut<Node>, mut background: Mut<BackgroundColor>) {
    let mut styled = node.clone();
    styled.height = Val::Px(TAB_HEIGHT);
    styled.min_width = Val::Px(TAB_MIN_WIDTH);
    styled.padding = UiRect::axes(Val::Px(TAB_SIDE_PADDING), Val::ZERO);
    styled.align_items = AlignItems::Center;
    styled.justify_content = JustifyContent::Center;
    styled.border_radius = BorderRadius::all(theme.control_radius);
    node.set_if_neq(styled);
    background.set_if_neq(BackgroundColor(Color::NONE));
}

fn style_indicator(theme: &Theme, mut node: Mut<Node>, mut background: Mut<BackgroundColor>) {
    let mut styled = node.clone();
    styled.border_radius = BorderRadius::all(theme.control_radius);
    node.set_if_neq(styled);
    background.set_if_neq(BackgroundColor(TabIndicator::color(theme)));
}

fn style_label(
    theme: &Theme,
    ink: Color,
    mut text_color: Mut<TextColor>,
    mut text_font: Mut<TextFont>,
) {
    text_color.set_if_neq(TextColor(ink));
    // Write only on a difference: any write lays the tree out again.
    text_font.set_if_neq(TextFont {
        font: theme.body_font.clone().into(),
        font_size: Theme::font_size(TAB_FONT_SIZE),
        weight: FontWeight::SEMIBOLD,
        ..default()
    });
}

/// Themes one bar with `Some(bar)`, or all of them with `None`.
fn theme_tab_bars(
    bar_id: In<Option<Entity>>,
    theme: Res<Theme>,
    selections: SelectionParam,
    children: Query<&Children>,
    mut bars: Query<
        (&mut Node, &mut BackgroundColor),
        (With<TabBar>, Without<TabBarTab>, Without<TabIndicator>),
    >,
    mut tabs: Query<
        (&TabBarTab, &mut Node, &mut BackgroundColor),
        (Without<TabBar>, Without<TabIndicator>),
    >,
    mut indicators: Query<(&TabIndicator, &mut Node, &mut BackgroundColor), Without<TabBarTab>>,
    mut labels: Query<(&ChildOf, &mut TextColor, &mut TextFont), With<TabBarTabLabel>>,
    states: Query<(&TabBarTab, &Hovered, Has<InteractionDisabled>)>,
    disabled_bars: Query<(), (With<TabBar>, With<InteractionDisabled>)>,
    hover_lock: Res<HoverLock>,
) {
    let ink_of = |tab: &TabBarTab, hovered: &Hovered, disabled: bool| {
        if disabled || disabled_bars.contains(tab.owner()) {
            return theme.colors().text_disabled;
        }
        let selected = selections
            .get(tab.owner())
            .is_some_and(|selection| selection.is_selected(tab.item()));
        segment_colors(theme.colors(), selected, hover_lock.hovered(*hovered)).1
    };

    // One bar is reached through its children: walking every bar costs a hover all of them.
    if let Some(id) = bar_id.0 {
        let Ok((node, background)) = bars.get_mut(id) else {
            return;
        };
        style_bar(&theme, node, background);
        let Ok(kids) = children.get(id) else {
            return;
        };
        for kid in kids.iter() {
            if let Ok((indicator, node, background)) = indicators.get_mut(kid) {
                if indicator.owner == id {
                    style_indicator(&theme, node, background);
                }
                continue;
            }
            let Ok((tab, node, background)) = tabs.get_mut(kid) else {
                continue;
            };
            if tab.owner() != id {
                continue;
            }
            style_tab(&theme, node, background);
            let Ok((_, hovered, disabled)) = states.get(kid) else {
                continue;
            };
            let ink = ink_of(tab, hovered, disabled);
            let Ok(grandkids) = children.get(kid) else {
                continue;
            };
            for grandkid in grandkids.iter() {
                if let Ok((_, text_color, text_font)) = labels.get_mut(grandkid) {
                    style_label(&theme, ink, text_color, text_font);
                }
            }
        }
        return;
    }

    for (node, background) in &mut bars {
        style_bar(&theme, node, background);
    }
    for (_, node, background) in &mut tabs {
        style_tab(&theme, node, background);
    }
    for (_, node, background) in &mut indicators {
        style_indicator(&theme, node, background);
    }
    for (child_of, text_color, text_font) in &mut labels {
        let Ok((tab, hovered, disabled)) = states.get(child_of.parent()) else {
            continue;
        };
        let ink = ink_of(tab, hovered, disabled);
        style_label(&theme, ink, text_color, text_font);
    }
}

/// Names each tab after its item's text.
fn sync_accessibility(
    mut tabs: ParamSet<(
        Query<
            (&TabBarTab, &mut AccessibilityNode),
            Or<(Changed<AccessibilityNode>, Changed<TabBarTab>)>,
        >,
        Query<(&TabBarTab, &mut AccessibilityNode)>,
    )>,
    items: Query<&Item<String>>,
    changed_items: ChangedItems<String>,
    views_of_item: Query<&NoteViews>,
) {
    for (tab, mut node) in &mut tabs.p0() {
        if let Ok(item) = items.get(tab.item()) {
            sync_label(&mut node, &item.data);
        }
    }
    let mut all = tabs.p1();
    for (item, _) in changed_items.iter() {
        let (Ok(views), Ok(item)) = (views_of_item.get(item), items.get(item)) else {
            continue;
        };
        for view in views.iter() {
            if let Ok((_, mut node)) = all.get_mut(view) {
                sync_label(&mut node, &item.data);
            }
        }
    }
}

/// Sets the [`TabIndex`] of every tab to -1 while its bar is hidden, so Tab skips it. A disabled
/// tab and the tabs of a disabled bar have none.
///
/// The tab list's roving index is written only on a selection or focus change, so it
/// never hides, disables or restores a bar.
fn sync_tab_index(
    hidden: Res<HiddenDirty>,
    bars: Query<(&SelectedTab, &Children, Has<InteractionDisabled>), With<TabBar>>,
    mut tabs: ParamSet<(
        Query<
            &TabBarTab,
            Or<(
                Added<TabBarTab>,
                Changed<TabIndex>,
                Added<InteractionDisabled>,
            )>,
        >,
        Query<(&mut TabIndex, Has<InteractionDisabled>), With<TabBarTab>>,
    )>,
    mut focus: ResMut<InputFocus>,
    mut previous_focus: Local<Option<Entity>>,
    new_bars: Query<Entity, Added<TabBar>>,
    changed_bars: Query<
        Entity,
        (
            With<TabBar>,
            Or<(
                Changed<SelectedTab>,
                Changed<Children>,
                Added<InteractionDisabled>,
            )>,
        ),
    >,
    tab_owners: Query<&TabBarTab>,
    mut disabled_removed: RemovedComponents<InteractionDisabled>,
    shown: Query<(Option<&Node>, Option<&InheritedVisibility>)>,
    parents: Query<&ChildOf>,
) {
    let mut dirty = EntityHashSet::default();
    dirty.extend(new_bars.iter());
    dirty.extend(changed_bars.iter());
    dirty.extend(tabs.p0().iter().map(TabBarTab::owner));
    for entity in disabled_removed.read() {
        if let Ok(tab) = tab_owners.get(entity) {
            dirty.insert(tab.owner());
        } else if bars.contains(entity) {
            dirty.insert(entity);
        }
    }
    if focus.is_changed() || *previous_focus != focus.get() {
        dirty.extend(
            [*previous_focus, focus.get()]
                .into_iter()
                .flatten()
                .filter_map(|tab| tab_owners.get(tab).ok().map(TabBarTab::owner)),
        );
        *previous_focus = focus.get();
    }
    for bar in hidden.iter_with(&dirty) {
        let Ok((selected_tab, children, bar_disabled)) = bars.get(bar) else {
            continue;
        };
        // Tabs keep no `InteractionDisabled` of their bar's: Bevy would unselect them.
        if bar_disabled && focus.get().is_some_and(|tab| children.contains(&tab)) {
            focus.clear();
        }
        let mut tabs = tabs.p1();
        let enabled = |tab: &Entity| tabs.get(*tab).is_ok_and(|(_, disabled)| !disabled);
        let roving = if bar_disabled || is_hidden(bar, &shown, &parents) {
            None
        } else {
            focus
                .get()
                .filter(|tab| children.contains(tab) && enabled(tab))
                .or_else(|| {
                    selected_tab
                        .0
                        .filter(|tab| children.contains(tab) && enabled(tab))
                })
                .or_else(|| children.iter().find(|tab| enabled(tab)))
        };
        for &tab in children {
            let Ok((mut index, _)) = tabs.get_mut(tab) else {
                continue;
            };
            let wanted = if roving == Some(tab) { 0 } else { -1 };
            if index.0 != wanted {
                index.0 = wanted;
            }
        }
    }
}

// A press focuses whatever has a `TabIndex`, even -1.
fn drop_disabled_tab_index<C: Component>(
    add: On<Add<C>>,
    tabs: Query<(&TabBarTab, Has<InteractionDisabled>), With<TabIndex>>,
    bars: Query<(&Children, Has<InteractionDisabled>), With<TabBar>>,
    mut commands: Commands,
) {
    let entity = add.event().event_target();
    let bar = bars.get(entity);
    let changed = bar.map_or_else(|_| std::slice::from_ref(&entity), |(children, _)| children);
    for &tab in changed {
        let Ok((view, disabled)) = tabs.get(tab) else {
            continue;
        };
        if disabled || bars.get(view.owner()).is_ok_and(|(_, disabled)| disabled) {
            commands.entity(tab).try_remove::<TabIndex>();
        }
    }
}

/// Gives the tabs that are enabled again, on their own and by their bar, a [`TabIndex`] back.
fn restore_tab_index(
    remove: On<Remove<InteractionDisabled>>,
    tabs: Query<(&TabBarTab, Has<InteractionDisabled>)>,
    bars: Query<(&Children, Has<InteractionDisabled>), With<TabBar>>,
    mut commands: Commands,
) {
    // The removed component is still there while this runs.
    let entity = remove.event().event_target();
    if let Ok((children, _)) = bars.get(entity) {
        for &tab in children {
            if tabs.get(tab).is_ok_and(|(_, disabled)| !disabled) {
                commands.entity(tab).try_insert(TabIndex(-1));
            }
        }
    } else if let Ok((view, _)) = tabs.get(entity)
        && bars.get(view.owner()).is_ok_and(|(_, disabled)| !disabled)
    {
        commands.entity(entity).try_insert(TabIndex(-1));
    }
}

/// Keeps [`Selected`] right on the tabs without a [`TabIndex`], which the tab list passes over.
fn sync_unindexed_selected(
    bars: Query<&SelectedTab, With<TabBar>>,
    unmarked: Query<(), (With<TabBarTab>, Without<TabIndex>, Without<Selected>)>,
    marked: Query<(Entity, &TabBarTab), (Without<TabIndex>, With<Selected>)>,
    mut commands: Commands,
) {
    for selected_tab in &bars {
        if let Some(tab) = selected_tab.0.filter(|tab| unmarked.contains(*tab)) {
            commands.entity(tab).insert(Selected);
        }
    }
    for (tab, view) in &marked {
        if bars
            .get(view.owner())
            .is_ok_and(|selected| selected.0 != Some(tab))
        {
            commands.entity(tab).remove::<Selected>();
        }
    }
}

fn hover_change(tabs: Query<&TabBarTab, Changed<Hovered>>, mut commands: Commands) {
    // A new tab counts as changed: restyle each bar once, not once per tab.
    let bars: EntityHashSet = tabs.iter().map(TabBarTab::owner).collect();
    for bar in bars {
        commands.run_system_cached_with(theme_tab_bars, Some(bar));
    }
}

/// Points the [`SelectedTab`] of `bar` at the tab of its selected item, or at none.
fn sync_selected_tab(
    bar: In<Entity>,
    bars: Query<(Option<&Children>, &SelectedTab), With<TabBar>>,
    tabs: Query<&TabBarTab>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    let Ok((children, selected_tab)) = bars.get(*bar) else {
        return;
    };
    let Some(selection) = selections.get(*bar) else {
        return;
    };
    let wanted = children
        .into_iter()
        .flat_map(RelationshipTarget::iter)
        .find(|child| {
            tabs.get(*child)
                .is_ok_and(|tab| selection.is_selected(tab.item()))
        });
    if selected_tab.0 != wanted {
        commands.entity(*bar).insert(SelectedTab(wanted));
    }
}

/// Keeps [`SelectedTab`] and the colors of the tabs in step with the selection.
fn selection_change(
    changed: Query<Entity, Changed<Selection>>,
    bars: Query<Entity, With<TabBar>>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    let changed: EntityHashSet = changed.iter().collect();
    if changed.is_empty() {
        return;
    }
    for bar in &bars {
        if !selections.is_changed(bar, |e| changed.contains(&e)) {
            continue;
        }
        commands.run_system_cached_with(sync_selected_tab, bar);
        commands.run_system_cached_with(theme_tab_bars, Some(bar));
    }
}

fn sync_bar_views(
    mut changes: StructureChanges<TabBar, String>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    for bar in changes.affected(&selections) {
        commands.run_system_cached_with(sync_tabs, bar);
    }
}

/// Spawns, drops and orders the tabs of `bar_ref` to match its items.
fn sync_tabs(
    bar_ref: In<Entity>,
    items_query: Query<&Item<String>>,
    bars: Query<Option<&Children>, With<TabBar>>,
    tabs: Query<(Entity, &TabBarTab)>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    let bar_ref = &bar_ref.0;
    let Ok(children) = bars.get(*bar_ref) else {
        return;
    };
    let items = selections
        .get_items(*bar_ref)
        .map_or(&[][..], |(_, items)| items);
    if children
        .into_iter()
        .flat_map(RelationshipTarget::iter)
        .filter_map(|c| tabs.get(c).ok())
        .map(|(_, tab)| tab.item())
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
    for (tab_id, tab) in children
        .into_iter()
        .flat_map(RelationshipTarget::iter)
        .filter_map(|c| tabs.get(c).ok())
    {
        if !wanted.contains(&tab.item()) || !shown.insert(tab.item()) {
            commands.entity(tab_id).despawn();
        }
    }

    for &item_ref in items.iter().filter(|item_ref| !shown.contains(*item_ref)) {
        let Ok(item) = items_query.get(item_ref) else {
            continue;
        };
        commands.entity(*bar_ref).with_children(|spawner| {
            spawner
                .spawn((
                    TabBarTab::new(item_ref, *bar_ref),
                    NoteViewOf::new(item_ref),
                    Node::default(),
                ))
                .with_children(|parent| {
                    parent.spawn((
                        Text::new(item.data.clone()),
                        TabBarTabLabel,
                        Pickable::IGNORE,
                    ));
                });
        });
    }
    commands.run_system_cached_with(
        order_tabs,
        TabOrder {
            bar_ref: *bar_ref,
            items: items.into(),
        },
    );
    commands.run_system_cached_with(sync_selected_tab, *bar_ref);
    commands.run_system_cached_with(theme_tab_bars, Some(*bar_ref));
}

struct TabOrder {
    bar_ref: Entity,
    items: Arc<[Entity]>,
}

/// Puts the tabs of a bar in the order of its items.
fn order_tabs(
    input: In<TabOrder>,
    bars: Query<&Children, With<TabBar>>,
    tabs: Query<&TabBarTab>,
    mut commands: Commands,
) {
    let TabOrder { bar_ref, items } = &*input;
    let Ok(children) = bars.get(*bar_ref) else {
        return;
    };
    let wanted = items_in_order(children.iter(), items, |child| {
        tabs.get(child).ok().map(TabBarTab::item)
    });
    if !wanted.iter().copied().eq(children.iter()) {
        commands.entity(*bar_ref).replace_children(&wanted);
    }
}

/// Shows the current text of each tab's item.
fn sync_label_text(
    changed_items: ChangedItems<String>,
    items: Query<(&Item<String>, &NoteViews)>,
    tabs: Query<&Children, With<TabBarTab>>,
    mut labels: Query<&mut Text, With<TabBarTabLabel>>,
) {
    for (item, views) in changed_items
        .iter()
        .filter_map(|(item, _)| items.get(item).ok())
    {
        for children in views.iter().filter_map(|view| tabs.get(view).ok()) {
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

fn on_insert_selection(t: On<Insert<Selection>>, mut commands: Commands) {
    commands.run_system_cached_with(sync_tabs, t.event().event_target());
}

/// A bar inserted after its selection and items builds its tabs now.
fn on_insert_bar(t: On<Insert<TabBar>>, mut commands: Commands) {
    commands.run_system_cached_with(sync_tabs, t.event().event_target());
}
