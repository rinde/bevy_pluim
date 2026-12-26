//! `ContextMenu`: opens a [`Menu`] with a secondary click, a long press or the menu key.

use std::cmp::Reverse;

use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{FocusedInput, InputFocus};
use bevy::math::FloatOrd;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, InteractionDisabled, UiGlobalTransform};
use bevy::ui_widgets::{ActiveDescendant, ListItem};

use crate::float::UiViewport;
use crate::list::{HeaderRow, ItemView, List};
use crate::menu::Menu;
use crate::popover::{Popover, PopoverState};
use crate::popup::{AtPoint, PopupParts};
use crate::primary_press::FingerLifted;
use crate::scroll_area::TouchPans;
use crate::select::SelectionParam;
use crate::tooltip::{self, TOOLTIP_DELAY_SECS};
use crate::virtual_list::{VirtualList, VirtualListHeaders, VirtualListRow, VirtualListState};
use crate::{CancelCause, DRAG_THRESHOLD, MouseEvent, MouseKind};

/// Registers the systems and observers of [`ContextMenu`].
#[derive(Copy, Clone, Debug)]
pub struct ContextMenuPlugin;

impl Plugin for ContextMenuPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<ContextMenu>()
            .register_type::<ContextTarget>()
            .init_resource::<LongPress>()
            .init_resource::<Clicked>()
            .add_observer(note_secondary_click)
            .add_observer(track_long_press)
            .add_observer(end_lifted_long_press)
            .add_observer(open_on_menu_key)
            .add_observer(forget_target)
            .add_systems(
                Update,
                (
                    open_on_secondary_click.run_if(|clicked: Res<Clicked>| clicked.0.is_some()),
                    open_on_long_press.run_if(|press: Res<LongPress>| press.0.is_some()),
                ),
            );
    }
}

/// Opens a [`Menu`] on this node, and on everything inside it.
///
/// A secondary click opens it at the pointer, a finger held for
/// [`TOOLTIP_DELAY_SECS`] without moving where the finger is, and the menu key or Shift+F10 at
/// the focused node, or the active row of a focused list. The nearest `ContextMenu` around what
/// was pointed at counts: with [`InteractionDisabled`] on its node, no menu opens.
///
/// The [`Menu`] is a child of a [`Popover`] that starts closed, spawned as any popover is: not
/// inside this node. Many nodes may name one menu; [`ContextTarget`] on it says which one opened
/// it. While it is open there, the popover's anchor is this node.
///
/// Immutable: insert a new value to name another menu.
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::context_menu::ContextMenu;
///
/// fn edit(mut menus: Query<&mut ContextMenu>) {}
/// bevy::ecs::system::assert_is_system(edit);
/// ```
#[derive(Component, Debug, Copy, Clone, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct ContextMenu {
    /// The [`Menu`] to open.
    pub menu: Entity,
}

impl ContextMenu {
    /// Opens `menu`.
    #[must_use]
    pub const fn new(menu: Entity) -> Self {
        Self { menu }
    }
}

/// On a [`Menu`] a [`ContextMenu`] has opened: what it was opened on.
///
/// Set before the menu shows, so read it on
/// [`MenuActivated`](crate::menu::MenuActivated), or observe its insert to adjust the entries. It
/// is removed when the popover is opened some other way.
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::context_menu::ContextTarget;
///
/// fn edit(mut targets: Query<&mut ContextTarget>) {}
/// bevy::ecs::system::assert_is_system(edit);
/// ```
#[derive(Component, Debug, Copy, Clone, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct ContextTarget {
    node: Entity,
    item: Option<Entity>,
}

impl ContextTarget {
    /// The node with the [`ContextMenu`].
    #[must_use]
    pub const fn node(&self) -> Entity {
        self.node
    }

    /// The item of the row of a [`List`] or [`VirtualList`] it was opened on, if it was on one.
    #[must_use]
    pub const fn item(&self) -> Option<Entity> {
        self.item
    }
}

/// A [`ContextMenu`] found around a node.
#[derive(Debug, Copy, Clone)]
pub(crate) struct Found {
    node: Entity,
    menu: Entity,
    popover: Entity,
}

/// Finds the [`ContextMenu`] that a node belongs to.
#[derive(SystemParam)]
pub(crate) struct ContextNodes<'w, 's> {
    contexts: Query<'w, 's, (&'static ContextMenu, Has<InteractionDisabled>)>,
    parents: Query<'w, 's, &'static ChildOf>,
    menus: Query<'w, 's, (), With<Menu>>,
    popovers: Query<'w, 's, (), With<Popover>>,
}

impl ContextNodes<'_, '_> {
    fn chain(&self, from: Entity) -> impl Iterator<Item = Entity> {
        std::iter::once(from).chain(self.parents.iter_ancestors(from))
    }

    /// The nearest context menu at or around `target`, unless `target` is in that menu's popover.
    pub(crate) fn at(&self, target: Entity) -> Option<Found> {
        let (node, (&ContextMenu { menu }, disabled)) = self
            .chain(target)
            .find_map(|node| Some((node, self.contexts.get(node).ok()?)))?;
        if disabled {
            return None;
        }
        let popover = self
            .menus
            .contains(menu)
            .then(|| {
                self.chain(menu)
                    .find(|&ancestor| self.popovers.contains(ancestor))
            })
            .flatten();
        let Some(popover) = popover else {
            error!("ContextMenu on {node} names {menu}, which is no Menu in a Popover");
            return None;
        };
        (!self.chain(target).any(|entity| entity == popover)).then_some(Found {
            node,
            menu,
            popover,
        })
    }
}

/// Says which list item a node shows.
#[derive(SystemParam)]
struct Rows<'w, 's> {
    parents: Query<'w, 's, &'static ChildOf>,
    views: Query<'w, 's, &'static ItemView, (With<ListItem>, Without<HeaderRow>)>,
    pooled: Query<'w, 's, &'static VirtualListRow>,
    headers: Query<'w, 's, &'static VirtualListHeaders>,
    lists: Query<'w, 's, (), Or<(With<List>, With<VirtualList>)>>,
}

impl Rows<'_, '_> {
    /// The item of the row at or around `target`.
    fn item_at(&self, target: Entity) -> Option<Entity> {
        for entity in std::iter::once(target).chain(self.parents.iter_ancestors(target)) {
            if let Ok(row) = self.pooled.get(entity) {
                let headers = self.headers.get(row.list).ok();
                return row
                    .shown
                    .filter(|shown| !headers.is_some_and(|headers| headers.contains(shown.index)))
                    .map(|shown| shown.item);
            }
            if let Ok(view) = self.views.get(entity) {
                return Some(view.item());
            }
            if self.lists.contains(entity) {
                return None;
            }
        }
        None
    }
}

/// A menu to open, with its point in UI coordinates.
#[derive(Debug, Copy, Clone)]
struct Opening {
    found: Found,
    item: Option<Entity>,
    point: Vec2,
}

fn open(opening: In<Opening>, mut popups: Query<&mut PopupParts>, mut commands: Commands) {
    let Opening {
        found: Found {
            node,
            menu,
            popover,
        },
        item,
        point,
    } = opening.0;
    let Ok(mut parts) = popups.get_mut(popover) else {
        return;
    };
    parts.button = node;
    commands.entity(menu).insert(ContextTarget { node, item });
    commands
        .entity(popover)
        .insert((AtPoint(point), PopoverState::Open));
}

/// A node under a pointer. The nodes under it each get their own event, in no particular order.
#[derive(Debug, Copy, Clone)]
struct Under {
    target: Entity,
    position: Vec2,
    /// How far behind the front the hit is: by camera order, then depth.
    rank: (Reverse<isize>, FloatOrd),
}

/// Reads [`Under`] nodes off events and says which of them is in front.
#[derive(SystemParam)]
struct Front<'w, 's> {
    cameras: Query<'w, 's, &'static Camera>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl Front<'_, '_> {
    fn under(&self, event: &MouseEvent) -> Under {
        let (camera, depth) = event.press_hit.unwrap_or((Entity::PLACEHOLDER, 0.0));
        let order = self.cameras.get(camera).map_or(0, |camera| camera.order);
        Under {
            target: event.entity,
            position: event.position,
            rank: (Reverse(order), FloatOrd(depth)),
        }
    }

    /// Whether `new` is in front of `old`; at the same depth, whether it is inside it.
    fn is_before(&self, new: Under, old: Under) -> bool {
        new.rank < old.rank
            || (new.rank == old.rank
                && self
                    .parents
                    .iter_ancestors(new.target)
                    .any(|ancestor| ancestor == old.target))
    }
}

/// The front-most node of a secondary click that has a [`ContextMenu`].
#[derive(Resource, Debug, Default)]
struct Clicked(Option<Under>);

fn note_secondary_click(
    t: On<MouseEvent>,
    contexts: ContextNodes,
    front: Front,
    mut clicked: ResMut<Clicked>,
) {
    let event = t.event();
    if !matches!(event.kind, MouseKind::Click(PointerButton::Secondary))
        || contexts.at(event.entity).is_none()
    {
        return;
    }
    let under = front.under(event);
    if clicked.0.is_none_or(|old| front.is_before(under, old)) {
        clicked.0 = Some(under);
    }
}

fn open_on_secondary_click(
    mut clicked: ResMut<Clicked>,
    contexts: ContextNodes,
    rows: Rows,
    viewport: UiViewport,
    mut commands: Commands,
) {
    let Some(under) = clicked.0.take() else {
        return;
    };
    let Some(found) = contexts.at(under.target) else {
        return;
    };
    let opening = Opening {
        found,
        item: rows.item_at(under.target),
        point: viewport.ui_point(found.node, under.position),
    };
    commands.run_system_cached_with(open, opening);
    // A tooltip would draw over the menu.
    commands.run_system_cached_with(tooltip::dismiss_at, under.target);
}

/// The finger that is being held on a [`ContextMenu`].
#[derive(Resource, Debug, Default)]
struct LongPress(Option<Held>);

#[derive(Debug, Copy, Clone)]
struct Held {
    pointer: PointerId,
    under: Under,
    elapsed: f32,
}

fn track_long_press(
    t: On<MouseEvent>,
    contexts: ContextNodes,
    front: Front,
    mut press: ResMut<LongPress>,
) {
    let event = t.event();
    if !event.touch() {
        return;
    }
    if matches!(event.kind, MouseKind::Pressed(_)) {
        if contexts.at(event.entity).is_none() {
            return;
        }
        let under = front.under(event);
        let wins = press
            .0
            .is_none_or(|held| held.pointer == event.pointer && front.is_before(under, held.under));
        if wins {
            press.0 = Some(Held {
                pointer: event.pointer,
                under,
                elapsed: 0.0,
            });
        }
        return;
    }
    let Some(held) = press.0.filter(|held| held.pointer == event.pointer) else {
        return;
    };
    let ends = match event.kind {
        MouseKind::Released(_) | MouseKind::Cancel(CancelCause::System) => true,
        MouseKind::Out => event.entity == held.under.target,
        MouseKind::Drag { distance, .. } => distance.length() > DRAG_THRESHOLD,
        _ => false,
    };
    if ends {
        press.0 = None;
    }
}

fn end_lifted_long_press(lifted: On<FingerLifted>, mut press: ResMut<LongPress>) {
    if press.0.is_some_and(|held| held.pointer == lifted.0) {
        press.0 = None;
    }
}

fn open_on_long_press(
    time: Res<Time>,
    mut press: ResMut<LongPress>,
    contexts: ContextNodes,
    rows: Rows,
    viewport: UiViewport,
    mut pans: ResMut<TouchPans>,
    mut commands: Commands,
) {
    let Some(held) = press.0.as_mut() else {
        return;
    };
    held.elapsed += time.delta_secs();
    if held.elapsed < TOOLTIP_DELAY_SECS {
        return;
    }
    let Held { pointer, under, .. } = *held;
    press.0 = None;
    // A touch that stopped a fling is no press.
    let Some(found) = contexts.at(under.target).filter(|_| !pans.panned(pointer)) else {
        return;
    };
    // A menu takes every drag: no value may change behind it.
    pans.claim(
        &mut commands,
        pointer,
        under.target,
        |child| contexts.parents.get(child).ok().map(ChildOf::parent),
        |_| false,
    );
    let opening = Opening {
        found,
        item: rows.item_at(under.target),
        point: viewport.ui_point(found.node, under.position),
    };
    commands.run_system_cached_with(open, opening);
}

/// What the keys need to know of the focused node.
#[derive(SystemParam)]
struct Focused<'w, 's> {
    active: Query<'w, 's, &'static ActiveDescendant>,
    virtual_lists: Query<'w, 's, &'static VirtualListState>,
    selections: SelectionParam<'w, 's>,
    nodes: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform)>,
}

impl Focused<'_, '_> {
    /// The active row of a list, else `focused` itself.
    fn start(&self, focused: Entity) -> Entity {
        self.active
            .get(focused)
            .ok()
            .and_then(|active| active.0)
            .unwrap_or(focused)
    }

    /// The item of an active row that a [`VirtualList`] has no view for.
    fn unseen_item(&self, list: Entity) -> Option<Entity> {
        let index = self.virtual_lists.get(list).ok()?.active()?;
        let (_, items) = self.selections.get_item_values(list)?;
        items.get(index).copied()
    }

    /// The bottom left corner of `node`, in UI coordinates.
    fn corner(&self, node: Entity) -> Vec2 {
        self.nodes
            .get(node)
            .map_or(Vec2::ZERO, |(computed, transform)| {
                let half = computed.size() / 2.0;
                (transform.translation + Vec2::new(-half.x, half.y))
                    * computed.inverse_scale_factor()
            })
    }
}

fn open_on_menu_key(
    mut input: On<FocusedInput<KeyboardInput>>,
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<InputFocus>,
    contexts: ContextNodes,
    rows: Rows,
    focused: Focused,
    mut commands: Commands,
) {
    let target = input.original_event_target();
    // Once, at the first node of the bubbling.
    if input.event_target() != target || focus.get() != Some(target) {
        return;
    }
    let key = &input.event().input;
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let asked = key.key_code == KeyCode::ContextMenu || (key.key_code == KeyCode::F10 && shift);
    if !asked || !key.state.is_pressed() {
        return;
    }
    let start = focused.start(target);
    let Some(found) = contexts.at(start) else {
        return;
    };
    input.propagate(false);
    if input.event().input.repeat {
        return;
    }
    let item = rows.item_at(start).or_else(|| focused.unseen_item(target));
    let opening = Opening {
        found,
        item,
        point: focused.corner(start),
    };
    commands.run_system_cached_with(open, opening);
    commands.run_system_cached_with(tooltip::dismiss_at, start);
}

/// Drops the [`ContextTarget`] of a menu that the app opens itself.
fn forget_target(
    insert: On<Insert<PopoverState>>,
    popovers: Query<(&PopoverState, Has<AtPoint>)>,
    targets: Query<(), With<ContextTarget>>,
    children: Query<&Children>,
    mut commands: Commands,
) {
    let popover = insert.event().event_target();
    if popovers.get(popover) != Ok((&PopoverState::Open, false)) {
        return;
    }
    for menu in children.iter_descendants(popover) {
        if targets.contains(menu) {
            commands.entity(menu).remove::<ContextTarget>();
        }
    }
}
