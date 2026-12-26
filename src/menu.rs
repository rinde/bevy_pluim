//! `Menu`: a list of actions, in a [`Popover`], over items of [`MenuEntry`].

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed, UiSystems};
use bevy::ui_widgets::{Activate, Button, ScrollIntoView};

use crate::button::{ButtonState, changes_look, restyle_on_release};
use crate::divider::Divider;
use crate::focus::{
    AccessibilitySync, RovingGroup, RovingItem, TabStop, clear_label, collect_hidden_changes,
    is_hidden, sync_label, sync_role,
};
use crate::icon::{Icon, IconColor};
use crate::icon_button::Tone;
use crate::popover::{JustOpened, Popover, PopoverClosed, PopoverState};
use crate::primary_press::Holders;
use crate::select::{Item, SelectionParam, StructureChanges, order_views, plan_views};
use crate::theme::{Theme, ThemeColors, one_or_all};
use crate::{HoverLock, MouseEvent, stack_in_column};

const MIN_WIDTH: f32 = 180.0;
const ROW_GAP: f32 = 2.0;
const COLUMN_GAP: f32 = 10.0;
const SHORTCUT_GAP: f32 = 14.0;
const ICON_SIZE: f32 = 18.0;

/// Registers the systems and observers of [`Menu`].
#[derive(Copy, Clone, Debug)]
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Item<MenuEntry>>()
            .register_type::<MenuEntry>()
            .register_type::<Menu>()
            .register_type::<MenuEntryView>()
            .add_systems(
                Update,
                (
                    sync_entries,
                    (|| None::<Entity>)
                        .pipe(theme_menu_entries)
                        .run_if(resource_changed::<Theme>),
                ),
            )
            .add_systems(
                PostUpdate,
                (
                    // After the roving groups have seen the popover show.
                    focus_opened_menus.after(collect_hidden_changes),
                    // Layout must have capped the popover, or there is nothing to scroll.
                    scroll_to_opened_focus
                        .after(focus_opened_menus)
                        .after(UiSystems::PostLayout),
                    sync_accessibility.in_set(AccessibilitySync),
                ),
            )
            .add_observer(on_activate)
            .add_observer(restyle_on_disabled)
            .add_observer(restyle_on_enabled);
        restyle_on_release::<With<MenuEntryView>>(app, |commands, entry| {
            commands.run_system_cached_with(theme_menu_entries, Some(entry));
        });
    }
}

/// What an entry of a [`Menu`] shows and whether it can be chosen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Reflect)]
pub struct MenuEntry {
    /// The text of the entry, and its accessible name.
    pub label: String,
    /// An icon before the label, white on transparent (see [`Icon`]).
    pub icon: Option<Handle<Image>>,
    /// A shortcut shown at the right, such as "Ctrl+S". The app binds the keys.
    pub shortcut: Option<String>,
    /// What the action means, which sets its color.
    pub tone: Tone,
    /// Whether the entry cannot be chosen.
    pub disabled: bool,
    /// The group of the entry. A divider separates neighboring groups.
    pub group: u32,
}

impl MenuEntry {
    /// An entry with only a label.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..default()
        }
    }

    /// This entry with `icon` before its label.
    #[must_use]
    pub fn with_icon(mut self, icon: Handle<Image>) -> Self {
        self.icon = Some(icon);
        self
    }

    /// This entry with `shortcut` shown at the right.
    #[must_use]
    pub fn with_shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// This entry with `tone`.
    #[must_use]
    pub const fn with_tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// This entry, which cannot be chosen.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// This entry in `group`.
    #[must_use]
    pub const fn in_group(mut self, group: u32) -> Self {
        self.group = group;
        self
    }
}

fn own_node() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(ROW_GAP),
        min_width: Val::Px(MIN_WIDTH),
        flex_shrink: 0.0,
        ..default()
    }
}

/// A list of actions, one per [`Item<MenuEntry>`] of its
/// [`Selection`](crate::select::Selection), which it never changes.
///
/// Make it a child of a [`Popover`] anchored to any button of the app. Opening the popover focuses
/// the first enabled entry; choosing one closes the popover, which triggers [`PopoverClosed`], and
/// triggers [`MenuActivated`] on the menu. Its accessible name is the popover's, unless it has an
/// [`AccessibleLabel`].
#[derive(Component, Debug, Copy, Clone, Default, Reflect)]
#[reflect(Component)]
#[component(on_add = Self::on_add)]
#[require(
    Name::new("Menu"),
    Node = own_node(),
    RovingGroup = RovingGroup::menu(),
    AccessibilityNode = AccessibilityNode::from(accesskit::Node::new(Role::Menu)),
)]
pub struct Menu;

impl Menu {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        stack_in_column(&mut world, context.entity);
        fill_unset_node!(
            world,
            context.entity,
            own_node(),
            row_gap,
            min_width,
            flex_shrink
        );
    }
}

/// Triggered on a [`Menu`] when one of its entries is chosen, after its popover has closed.
#[derive(EntityEvent, Debug, Copy, Clone)]
pub struct MenuActivated {
    /// The [`Menu`].
    pub entity: Entity,
    /// The [`Item<MenuEntry>`] of the chosen entry.
    pub item: Entity,
}

/// One entry of a [`Menu`].
///
/// Read its fields with [`item`](Self::item) and [`owner`](Self::owner).
///
/// ```compile_fail
/// use bevy_pluim::menu::MenuEntryView;
/// # let (item, menu) = (bevy::prelude::Entity::PLACEHOLDER, bevy::prelude::Entity::PLACEHOLDER);
/// let _ = MenuEntryView { item, owner: menu };
/// ```
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::menu::MenuEntryView;
/// fn change(mut entries: Query<&mut MenuEntryView>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct MenuEntryView {
    item: Entity,
    owner: Entity,
}

impl MenuEntryView {
    pub(crate) const fn new(item: Entity, owner: Entity) -> Self {
        Self { item, owner }
    }

    /// The [`Item<MenuEntry>`] this entry shows.
    #[must_use]
    pub const fn item(&self) -> Entity {
        self.item
    }

    /// The [`Menu`] this entry belongs to.
    #[must_use]
    pub const fn owner(&self) -> Entity {
        self.owner
    }
}

/// The children of a [`MenuEntryView`].
#[derive(Component, Debug, Copy, Clone)]
#[component(immutable)]
struct MenuEntryRefs {
    icon: Entity,
    label: Entity,
    shortcut: Entity,
}

#[derive(Component, Debug, Copy, Clone)]
struct GroupDivider;

/// Marks an entry whose [`InteractionDisabled`] comes from [`MenuEntry::disabled`].
#[derive(Component, Debug, Copy, Clone)]
struct DisabledByEntry;

/// Marks an entry focused on opening, still to be scrolled into view.
#[derive(Component, Debug, Copy, Clone)]
struct ScrollOnOpen;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
enum Slot {
    Entry(Entity),
    Divider,
}

/// Brings the entries and dividers of every affected [`Menu`] in line with its items.
fn sync_entries(
    mut changes: StructureChanges<Menu, MenuEntry>,
    menus: Query<Option<&Children>, With<Menu>>,
    entries: Query<&MenuEntryView>,
    dividers: Query<(), With<GroupDivider>>,
    items: Query<&Item<MenuEntry>>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    for menu in changes.affected(&selections) {
        let Ok(children) = menus.get(menu) else {
            continue;
        };
        let values = selections
            .get_items(menu)
            .map_or(&[][..], |(_, values)| values);
        let mut wanted = Vec::new();
        let mut last_group = None;
        for item in values.iter().copied() {
            let Ok(entry) = items.get(item) else {
                continue;
            };
            if last_group.is_some_and(|group| group != entry.data.group) {
                wanted.push(Slot::Divider);
            }
            last_group = Some(entry.data.group);
            wanted.push(Slot::Entry(item));
        }

        let children = children
            .into_iter()
            .flat_map(RelationshipTarget::iter)
            .collect::<Vec<_>>();
        let plan = plan_views(
            children.iter().filter_map(|&child| {
                let slot = entries
                    .get(child)
                    .map(|entry| Slot::Entry(entry.item()))
                    .ok()
                    .or_else(|| dividers.contains(child).then_some(Slot::Divider))?;
                Some((child, Some(slot)))
            }),
            &wanted,
        );
        for &child in &plan.stale {
            commands.entity(child).despawn();
        }
        let views = plan
            .slots
            .iter()
            .zip(&wanted)
            .map(|(kept, slot)| {
                kept.unwrap_or_else(|| match *slot {
                    Slot::Entry(item) => spawn_entry(&mut commands, menu, item),
                    Slot::Divider => commands
                        .spawn((Divider::horizontal(), GroupDivider, ChildOf(menu)))
                        .id(),
                })
            })
            .collect::<Vec<_>>();
        let is_view = |child: Entity| entries.contains(child) || dividers.contains(child);
        if let Some(ordered) = order_views(&children, is_view, &views, &plan.stale) {
            commands.entity(menu).replace_children(&ordered);
        }
        commands.run_system_cached_with(update_entries, menu);
    }
}

fn spawn_entry(commands: &mut Commands, menu: Entity, item: Entity) -> Entity {
    // Reserve the entity first: a parentless `Node` becomes a `UiRoot`.
    let entry = commands.spawn_empty().id();
    let icon = commands
        .spawn((
            Icon::bundle(Handle::default(), ICON_SIZE),
            Pickable::IGNORE,
            ChildOf(entry),
        ))
        .id();
    let label = commands
        .spawn((
            Name::new("MenuEntryLabel"),
            Text::default(),
            Node {
                flex_grow: 1.0,
                ..default()
            },
            Pickable::IGNORE,
            ChildOf(entry),
        ))
        .id();
    let shortcut = commands
        .spawn((
            Name::new("MenuEntryShortcut"),
            Text::default(),
            Node {
                margin: UiRect::left(Val::Px(SHORTCUT_GAP)),
                ..default()
            },
            Pickable::IGNORE,
            ChildOf(entry),
        ))
        .id();
    commands
        .entity(entry)
        .insert((
            Name::new("MenuEntry"),
            MenuEntryView::new(item, menu),
            RovingItem::new(menu, item),
            MenuEntryRefs {
                icon,
                label,
                shortcut,
            },
            Button,
            Hovered::default(),
            TabStop,
            Node {
                align_items: AlignItems::Center,
                column_gap: Val::Px(COLUMN_GAP),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(Color::NONE),
            AccessibilityNode::from(accesskit::Node::new(Role::MenuItem)),
            ChildOf(menu),
        ))
        .observe(handle_hover);
    entry
}

/// Puts the texts, icons and disabled state of the entries of a menu in step with its items.
fn update_entries(
    menu: In<Entity>,
    children: Query<&Children>,
    entries: Query<(&MenuEntryView, &MenuEntryRefs, Has<DisabledByEntry>)>,
    items: Query<&Item<MenuEntry>>,
    mut texts: Query<(&mut Text, &mut Node), Without<Icon>>,
    mut icons: Query<(&mut ImageNode, &mut Node, &mut Visibility), With<Icon>>,
    mut commands: Commands,
) {
    let Ok(children) = children.get(menu.0) else {
        return;
    };
    let shown = || {
        children.iter().filter_map(|child| {
            let (view, refs, by_entry) = entries.get(child).ok()?;
            let item = items.get(view.item()).ok()?;
            Some((child, *refs, by_entry, &item.data))
        })
    };
    // Entries without an icon keep its room, so that the labels line up.
    let any_icon = shown().any(|(.., data)| data.icon.is_some());
    for (entry, refs, by_entry, data) in shown() {
        if let Ok((mut text, _)) = texts.get_mut(refs.label)
            && text.0 != data.label
        {
            data.label.clone_into(&mut text.0);
        }
        if let Ok((mut text, mut node)) = texts.get_mut(refs.shortcut) {
            let shortcut = data.shortcut.as_deref().unwrap_or_default();
            if text.0 != shortcut {
                shortcut.clone_into(&mut text.0);
            }
            let display = if data.shortcut.is_some() {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != display {
                node.display = display;
            }
        }
        if let Ok((mut image, mut node, mut visibility)) = icons.get_mut(refs.icon) {
            let handle = data.icon.clone().unwrap_or_default();
            if image.image != handle {
                image.image = handle;
            }
            let display = if any_icon {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != display {
                node.display = display;
            }
            visibility.set_if_neq(if data.icon.is_some() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
        if data.disabled && !by_entry {
            commands
                .entity(entry)
                .insert((InteractionDisabled, DisabledByEntry));
        } else if !data.disabled && by_entry {
            commands
                .entity(entry)
                .remove::<(DisabledByEntry, InteractionDisabled)>();
        }
        commands.run_system_cached_with(theme_menu_entries, Some(entry));
    }
}

const fn background_for(colors: &ThemeColors, tone: Tone, state: ButtonState) -> Color {
    if state.disabled || !(state.pressed || state.hovered) {
        return Color::NONE;
    }
    match tone {
        Tone::Warning => colors.warning_background,
        Tone::Neutral | Tone::Danger => colors.hovered_item,
    }
}

/// The color of the label and the icon.
const fn ink_for(tone: Tone, disabled: bool) -> IconColor {
    match tone {
        _ if disabled => IconColor::TextDisabled,
        Tone::Neutral => IconColor::TextPrimary,
        // `danger_hover_text` is too faint for text on `hovered_item`.
        Tone::Warning | Tone::Danger => IconColor::WarningText,
    }
}

fn handle_hover(
    trigger: On<MouseEvent>,
    mut entries: Query<
        (&MenuEntryView, &mut BackgroundColor, Has<Pressed>, &Hovered),
        Without<InteractionDisabled>,
    >,
    items: Query<&Item<MenuEntry>>,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    holders: Holders,
) {
    if !changes_look(trigger.event().kind) {
        return;
    }
    if let Ok((view, mut background, held, &under_mouse)) =
        entries.get_mut(trigger.event().event_target())
        && let Ok(item) = items.get(view.item())
    {
        let state = ButtonState::new(
            false,
            trigger
                .event()
                .pressed_while(holders.shows_press(trigger.event().entity, held)),
            trigger.event().hovered_over(&hover_lock, under_mouse),
            None,
        );
        let color = background_for(theme.colors(), item.data.tone, state);
        background.set_if_neq(BackgroundColor(color));
    }
}

fn theme_menu_entries(
    entry: In<Option<Entity>>,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    holders: Holders,
    items: Query<&Item<MenuEntry>>,
    mut entries: Query<(
        Entity,
        &MenuEntryView,
        &MenuEntryRefs,
        &Hovered,
        Has<Pressed>,
        Has<InteractionDisabled>,
        &mut BackgroundColor,
        &mut Node,
    )>,
    mut texts: Query<(&mut TextColor, &mut TextFont)>,
    icons: Query<&Icon>,
    mut commands: Commands,
) {
    for (entity, view, refs, hovered, pressed, disabled, mut background, mut node) in
        one_or_all(&mut entries, entry.0)
    {
        let Ok(item) = items.get(view.item()) else {
            continue;
        };
        let state = ButtonState::new(
            disabled,
            holders.shows_press(entity, pressed),
            hover_lock.hovered(*hovered),
            None,
        );
        let color = background_for(theme.colors(), item.data.tone, state);
        background.set_if_neq(BackgroundColor(color));
        let radius = BorderRadius::all(theme.control_radius);
        if node.border_radius != radius || node.padding != theme.item_padding {
            node.border_radius = radius;
            node.padding = theme.item_padding;
        }
        let ink = ink_for(item.data.tone, disabled);
        let shortcut_ink = if disabled {
            IconColor::TextDisabled
        } else {
            IconColor::TextSecondary
        };
        for (text, color, size) in [
            (refs.label, ink, theme.font_size_secondary),
            (refs.shortcut, shortcut_ink, theme.font_size_small),
        ] {
            if let Ok((mut text_color, mut font)) = texts.get_mut(text) {
                text_color.set_if_neq(TextColor(color.color(theme.colors())));
                font.set_if_neq(TextFont {
                    font: theme.body_font.clone().into(),
                    font_size: Theme::font_size(size),
                    ..default()
                });
            }
        }
        if icons.get(refs.icon).is_ok_and(|icon| icon.color != ink) {
            commands.entity(refs.icon).insert(Icon { color: ink });
        }
    }
}

fn restyle_on_disabled(
    insert: On<Insert<InteractionDisabled>>,
    entries: Query<(), With<MenuEntryView>>,
    mut commands: Commands,
) {
    let entry = insert.event().event_target();
    if entries.contains(entry) {
        commands.run_system_cached_with(theme_menu_entries, Some(entry));
    }
}

fn restyle_on_enabled(
    remove: On<Remove<InteractionDisabled>>,
    entries: Query<(), With<MenuEntryView>>,
    mut commands: Commands,
) {
    let entry = remove.event().event_target();
    if entries.contains(entry) {
        commands.run_system_cached_with(theme_menu_entries, Some(entry));
    }
}

/// Moves the focus from a popover that has just shown to the first enabled entry of its menu.
fn focus_opened_menus(
    opened: Query<Entity, With<JustOpened>>,
    popovers: Query<(), With<Popover>>,
    menus: Query<(), With<Menu>>,
    entries: Query<Has<InteractionDisabled>, With<MenuEntryView>>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    shown: Query<(Option<&Node>, Option<&InheritedVisibility>)>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    for popover in &opened {
        // Still waiting to be placed.
        if is_hidden(popover, &shown, &parents) {
            continue;
        }
        commands.entity(popover).remove::<JustOpened>();
        if focus.get() != Some(popover) {
            continue;
        }
        let first = children
            .iter_descendants_depth_first(popover)
            .filter(|&menu| {
                menus.contains(menu)
                    && parents
                        .iter_ancestors(menu)
                        .find(|&ancestor| popovers.contains(ancestor))
                        == Some(popover)
            })
            .flat_map(|menu| children.get(menu).into_iter().flatten().copied())
            .find(|&entry| entries.get(entry) == Ok(false) && !is_hidden(entry, &shown, &parents));
        if let Some(entry) = first {
            focus.set(entry, FocusCause::Navigated);
            commands.entity(entry).insert(ScrollOnOpen);
        }
    }
}

fn scroll_to_opened_focus(entries: Query<Entity, With<ScrollOnOpen>>, mut commands: Commands) {
    for entity in &entries {
        commands.entity(entity).remove::<ScrollOnOpen>();
        commands.trigger(ScrollIntoView { entity });
    }
}

/// Closes the popover around the menu and reports the chosen entry.
fn on_activate(
    t: On<Activate>,
    entries: Query<&MenuEntryView, Without<InteractionDisabled>>,
    parents: Query<&ChildOf>,
    popovers: Query<&PopoverState, With<Popover>>,
    mut commands: Commands,
) {
    let Ok(entry) = entries.get(t.event().event_target()) else {
        return;
    };
    let menu = entry.owner();
    let popover = parents
        .iter_ancestors(menu)
        .find(|&ancestor| popovers.contains(ancestor))
        .filter(|&popover| popovers.get(popover) == Ok(&PopoverState::Open));
    // Closed first, so the focus is back before the app acts; told last, as the app may despawn.
    if let Some(popover) = popover {
        commands.entity(popover).insert(PopoverState::Closed);
    }
    commands.trigger(MenuActivated {
        entity: menu,
        item: entry.item(),
    });
    if let Some(popover) = popover {
        commands.trigger(PopoverClosed { entity: popover });
    }
}

type EntryNodes<'w, 's, F> = Query<
    'w,
    's,
    (
        &'static MenuEntryView,
        Has<InteractionDisabled>,
        &'static mut AccessibilityNode,
    ),
    F,
>;

/// Keeps each menu a named menu and each entry a menu item. Run after Bevy's button sync.
fn sync_accessibility(
    mut nodes: ParamSet<(
        Query<
            (Entity, &mut AccessibilityNode, Has<AccessibleLabel>),
            (
                With<Menu>,
                Or<(Changed<AccessibilityNode>, Changed<ChildOf>)>,
            ),
        >,
        Query<(Entity, &mut AccessibilityNode, Has<AccessibleLabel>), With<Menu>>,
        EntryNodes<
            '_,
            '_,
            Or<(
                Changed<AccessibilityNode>,
                Changed<MenuEntryView>,
                Added<InteractionDisabled>,
            )>,
        >,
        EntryNodes<'_, '_, ()>,
    )>,
    renamed: Query<Entity, Changed<Popover>>,
    popovers: Query<&Popover>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut enabled: RemovedComponents<InteractionDisabled>,
    items: Query<&Item<MenuEntry>>,
    selections: SelectionParam,
    mut changes: StructureChanges<Menu, MenuEntry>,
) {
    let name_of = |menu| {
        parents
            .iter_ancestors(menu)
            .find_map(|ancestor| popovers.get(ancestor).ok())
            .and_then(|popover| popover.name.as_deref())
    };
    let sync_menu = |menu, node: &mut Mut<AccessibilityNode>, labelled: bool| {
        sync_role(node, Role::Menu);
        if labelled {
            return;
        }
        match name_of(menu) {
            Some(name) => sync_label(node, name),
            None => clear_label(node),
        }
    };
    for (menu, mut node, labelled) in &mut nodes.p0() {
        sync_menu(menu, &mut node, labelled);
    }
    let mut menus = nodes.p1();
    for popover in &renamed {
        for child in children.iter_descendants(popover) {
            if let Ok((menu, mut node, labelled)) = menus.get_mut(child) {
                sync_menu(menu, &mut node, labelled);
            }
        }
    }

    for (view, disabled, mut node) in &mut nodes.p2() {
        sync_entry(view, disabled, &mut node, &items);
    }
    let affected: EntityHashSet = changes.affected(&selections).into_iter().collect();
    let mut all = nodes.p3();
    for entity in enabled.read() {
        if let Ok((view, disabled, mut node)) = all.get_mut(entity) {
            sync_entry(view, disabled, &mut node, &items);
        }
    }
    if affected.is_empty() {
        return;
    }
    for (view, disabled, mut node) in &mut all {
        if affected.contains(&view.owner()) {
            sync_entry(view, disabled, &mut node, &items);
        }
    }
}

fn sync_entry(
    view: &MenuEntryView,
    disabled: bool,
    node: &mut Mut<AccessibilityNode>,
    items: &Query<&Item<MenuEntry>>,
) {
    let Ok(item) = items.get(view.item()) else {
        return;
    };
    sync_role(node, Role::MenuItem);
    sync_label(node, &item.data.label);
    if node.is_disabled() != disabled {
        if disabled {
            node.set_disabled();
        } else {
            node.clear_disabled();
        }
    }
    let shortcut = item.data.shortcut.as_deref();
    if node.keyboard_shortcut() != shortcut {
        match shortcut {
            Some(shortcut) => node.set_keyboard_shortcut(shortcut),
            None => node.clear_keyboard_shortcut(),
        }
    }
}
