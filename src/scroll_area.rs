//! `ScrollArea`: scrollable contents with vertical and/or horizontal scroll bars.
//!
//! Built on the `bevy_ui_widgets` [`Scrollbar`]s.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::camera::Camera;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::spawn::SpawnWith;
use bevy::ecs::template::TemplateContext;
use bevy::ecs::world::DeferredWorld;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::math::FloatOrd;
use bevy::picking::hover::{HoverMap, Hovered};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::scene::EmptySceneEffect;
use bevy::ui::{FixedNode, Pressed, UiSystems};
use bevy::ui_widgets::{
    ControlOrientation, ScrollIntoView, Scrollbar, ScrollbarDragState, ScrollbarThumb,
};
use itertools::Either;

use crate::focus::FOCUS_RING_REACH;
use crate::theme::{Theme, ThemeColors};
use crate::{DRAG_THRESHOLD, MouseEvent, MouseKind, end_press};

/// Registers the systems and observers of [`ScrollArea`].
#[derive(Copy, Clone, Debug)]
pub struct ScrollAreaPlugin;

impl Plugin for ScrollAreaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TouchPans>()
            .add_observer(scroll_into_view)
            .add_observer(pan_with_finger)
            .add_observer(forget_pointer)
            .add_systems(First, close_presses)
            .add_systems(Update, update_scroll_position)
            .add_systems(Update, step_flings.run_if(any_with_component::<Fling>))
            .add_systems(
                Update,
                end_caught_presses.run_if(|pans: Res<TouchPans>| !pans.caught.is_empty()),
            )
            .add_systems(
                PostUpdate,
                (
                    refresh_changed_scroll_bars.before(UiSystems::Layout),
                    show_scroll_bars,
                    restyle_thumbs_on_drag_change,
                    place_popup_scroll_bars.before(UiSystems::Layout),
                ),
            )
            .add_systems(
                Update,
                (
                    (|| None::<Entity>)
                        .pipe(theme_popup_scroll_bars)
                        .run_if(resource_changed::<Theme>),
                    theme_new_popup_scroll_bars,
                ),
            )
            .add_systems(
                Update,
                (|| None::<Entity>)
                    .pipe(theme_scroll_area)
                    .run_if(resource_changed::<Theme>),
            )
            .add_systems(
                Update,
                (|| None::<Entity>)
                    .pipe(clear_of_corners)
                    .run_if(resource_changed::<Theme>),
            )
            .register_type::<ClearOfCorners>()
            .register_type::<ScrollBar>()
            .register_type::<ScrollAreaRefs>();
    }
}

/// A node with scroll bars. Build one with [`ScrollArea::bundle`], or with [`ScrollArea::scene`]
/// in a `bsn!` scene.
#[derive(Component, Clone, Copy, Debug, Reflect)]
#[reflect(Component)]
#[require(
    Node::default(),
    Name::new("ScrollArea"),
    AccessibilityNode = AccessibilityNode::from(accesskit::Node::new(Role::ScrollView)),
)]
#[component(on_insert=Self::on_insert)]
pub struct ScrollArea;

impl ScrollArea {
    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let mut entity = world.entity_mut(context.entity);
        let Some(mut node) = entity.get_mut::<Node>() else {
            return;
        };

        node.display = Display::Grid;
        node.grid_template_columns =
            vec![RepeatedGridTrack::flex(1, 1.), RepeatedGridTrack::auto(1)];
        node.grid_template_rows = vec![RepeatedGridTrack::flex(1, 1.), RepeatedGridTrack::auto(1)];
    }
}

/// Opt-in that gives a [`ScrollArea`] a bottom margin of the card's corner radius
/// (`Theme::panel_radius`), so its square clip stays inside a rounded
/// [`Card`](crate::card::Card).
#[derive(Component, Clone, Copy, Debug, Default, Reflect)]
#[reflect(Component)]
#[component(on_add=Self::on_add, on_remove=Self::on_remove)]
pub struct ClearOfCorners;

impl ClearOfCorners {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(clear_of_corners, Some(context.entity));
    }

    fn on_remove(mut world: DeferredWorld, context: HookContext) {
        if let Some(mut node) = world.get_mut::<Node>(context.entity) {
            node.margin.bottom = Val::ZERO;
        }
    }
}

fn clear_of_corners(
    area: In<Option<Entity>>,
    theme: Res<Theme>,
    mut areas: Query<&mut Node, With<ClearOfCorners>>,
) {
    let iter = if let Some(area) = area.0 {
        Either::Left(areas.get_mut(area).into_iter())
    } else {
        Either::Right(areas.iter_mut())
    };
    for mut node in iter {
        if node.margin.bottom != theme.panel_radius {
            node.margin.bottom = theme.panel_radius;
        }
    }
}

/// Marks the node holding the scrolled contents of a [`ScrollArea`].
#[derive(Component, Clone, Copy, Debug, Reflect)]
#[reflect(Component)]
pub struct ScrollContents;

#[derive(Component, Clone, Copy, Debug, Reflect)]
struct ScrollAreaRefs {
    v_scrollbar: Option<Entity>,
    h_scrollbar: Option<Entity>,
}

impl ScrollArea {
    /// A scroll area whose contents are spawned by `contents_spawner`.
    ///
    /// `v_scroll` and `h_scroll` enable scrolling (and a scroll bar) on that axis.
    pub fn bundle<F>(contents_spawner: F, v_scroll: bool, h_scroll: bool) -> impl Bundle
    where
        F: FnOnce(&mut ChildSpawner) + Send + Sync + 'static,
    {
        let overflow = Overflow {
            x: if h_scroll {
                OverflowAxis::Scroll
            } else {
                OverflowAxis::Hidden
            },
            y: if v_scroll {
                OverflowAxis::Scroll
            } else {
                OverflowAxis::Hidden
            },
        };
        (
            Self,
            Children::spawn(SpawnWith(move |s: &mut ChildSpawner| {
                let contents_ref = s
                    .spawn((
                        ScrollContents,
                        Children::spawn(SpawnWith(contents_spawner)),
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            overflow,
                            // Explicit: auto-placement misplaces a bar when the other is absent.
                            grid_row: GridPlacement::start(1),
                            grid_column: GridPlacement::start(1),
                            // Not `Stretch`: it leaves the maximum scroll 2 px short.
                            align_items: AlignItems::FlexStart,
                            // Room for the focus ring of an edge child.
                            padding: UiRect::all(Val::Px(FOCUS_RING_REACH)),
                            ..default()
                        },
                    ))
                    .id();

                let mut spawn_bar = |orientation| {
                    s.spawn((ScrollBar, Scrollbar::new(contents_ref, orientation, 0.0)))
                        .id()
                };
                let refs = ScrollAreaRefs {
                    v_scrollbar: v_scroll.then(|| spawn_bar(ControlOrientation::Vertical)),
                    h_scrollbar: h_scroll.then(|| spawn_bar(ControlOrientation::Horizontal)),
                };
                s.world_mut().entity_mut(contents_ref).insert(refs);
                s.world_mut()
                    .commands()
                    .run_system_cached_with(theme_scroll_area, Some(contents_ref));
            })),
        )
    }

    /// A scroll area for a `bsn!` scene, whose contents the scene list `contents()` makes.
    ///
    /// The factory runs for every build, so clone what the contents capture inside it:
    ///
    /// ```ignore
    /// ScrollArea::scene(move || bsn_list! { @squares(icon.clone()) }, true, false)
    /// ```
    pub fn scene<L: SceneList>(
        contents: impl Fn() -> L + Send + Sync + 'static,
        v_scroll: bool,
        h_scroll: bool,
    ) -> impl Scene {
        let contents = Arc::new(contents);
        bsn! {
            template(move |context| {
                let contents = Arc::clone(&contents);
                Ok(insert_after_scene(context, Self::bundle(
                    move |parent: &mut ChildSpawner| {
                        let target = parent.target_entity();
                        parent
                            .world_mut()
                            .entity_mut(target)
                            .queue_spawn_related_scenes::<Children>(contents());
                    },
                    v_scroll,
                    h_scroll,
                )))
            })
        }
    }
}

/// Inserts `bundle` once the scene has been applied, so the scene's own `Node` does not
/// overwrite what the area's hooks set.
fn insert_after_scene(context: &mut TemplateContext, bundle: impl Bundle) -> EmptySceneEffect {
    let entity = context.entity.id();
    context.entity.world_scope(|world| {
        world.commands().entity(entity).insert(bundle);
    });
    EmptySceneEffect
}

/// Marks a scroll bar of a [`ScrollArea`]. It needs a [`Scrollbar`] on the same entity, whose
/// `orientation` gives the axis.
#[derive(Component, Clone, Copy, Debug, Default, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert)]
#[require(
    Node::default(),
    Visibility::Inherited,
    Name::new("ScrollBar"),
    OwnsTouchDrag
)]
pub struct ScrollBar;

impl ScrollBar {
    /// Queues the thumb setup as one idempotent command: two inserts still leave one thumb.
    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let bar = context.entity;
        let orientation = world
            .get::<Scrollbar>(bar)
            .map(|scrollbar| scrollbar.orientation);
        if let (Some(orientation), Some(mut node)) = (orientation, world.get_mut::<Node>(bar)) {
            place(&mut node, orientation);
        }
        world.commands().queue(move |world: &mut World| {
            let has_thumb = world.get::<Children>(bar).is_some_and(|children| {
                children
                    .iter()
                    .any(|child| world.get::<ScrollThumb>(child).is_some())
            });
            if !has_thumb && world.get_entity(bar).is_ok() {
                world
                    .spawn((ScrollThumb, ChildOf(bar)))
                    .observe(handle_hover);
            }
        });
    }
}

/// Puts a bar in the grid cell of its axis: the vertical bar right of the contents, the
/// horizontal bar below them, whichever bars the area has.
fn place(node: &mut Node, orientation: ControlOrientation) {
    let (row, column) = match orientation {
        ControlOrientation::Horizontal => (2, 1),
        ControlOrientation::Vertical => (1, 2),
    };
    node.grid_row = GridPlacement::start(row);
    node.grid_column = GridPlacement::start(column);
}

/// Sets the thickness of a bar across its axis.
const fn size_bar(node: &mut Node, orientation: ControlOrientation, thickness: Val) {
    match orientation {
        ControlOrientation::Horizontal => {
            node.height = thickness;
            node.width = Val::Auto;
        }
        ControlOrientation::Vertical => {
            node.width = thickness;
            node.height = Val::Auto;
        }
    }
}

/// Places and sizes a bar again when its [`Scrollbar`]'s orientation was changed.
fn refresh_changed_scroll_bars(
    theme: Res<Theme>,
    mut bars: Query<(&Scrollbar, &mut Node), (With<ScrollBar>, Changed<Scrollbar>)>,
) {
    for (scrollbar, mut node) in &mut bars {
        let mut placed = node.clone();
        place(&mut placed, scrollbar.orientation);
        size_bar(&mut placed, scrollbar.orientation, theme.scroll_bar_width);
        node.set_if_neq(placed);
    }
}

/// The thumb of a [`ScrollBar`].
#[derive(Component, Clone, Copy, Debug)]
#[require(ScrollbarThumb, Hovered, Pickable::default(), Name::new("ScrollThumb"))]
struct ScrollThumb;

/// The thumb's background for a state; shared by the pointer handler, the drag restyle and the theme system.
const fn thumb_background(colors: &ThemeColors, hovered: bool, pressed: bool) -> Color {
    if pressed {
        colors.selected_hovered_item
    } else if hovered {
        colors.hovered_item
    } else {
        colors.scroll_thumb_background
    }
}

fn handle_hover(
    trigger: On<MouseEvent>,
    mut query: Query<(&mut BackgroundColor, Option<&ScrollbarDragState>)>,
    theme: Res<Theme>,
    mut commands: Commands,
) {
    let kind = trigger.event().kind;
    if matches!(kind, MouseKind::Click(_) | MouseKind::Drag { .. }) {
        return;
    }
    let thumb = trigger.event().event_target();
    let Ok((mut background, drag)) = query.get_mut(thumb) else {
        return;
    };
    let hovered = trigger.event().hovered();
    let dragging = drag.is_some_and(|drag| drag.dragging);
    let pressed = trigger.event().pressed() || (dragging && hovered);
    if pressed {
        commands.entity(thumb).insert(Pressed);
    } else {
        commands.entity(thumb).remove::<Pressed>();
    }
    *background = BackgroundColor(thumb_background(theme.colors(), hovered, pressed));
}

/// Restyles a thumb whose drag started or ended; a drag ending off the thumb sends it no release.
fn restyle_thumbs_on_drag_change(
    mut thumbs: Query<
        (
            &ScrollbarDragState,
            &Hovered,
            &mut BackgroundColor,
            Has<Pressed>,
        ),
        (With<ScrollThumb>, Changed<ScrollbarDragState>),
    >,
    theme: Res<Theme>,
) {
    for (drag, hovered, mut background, pressed) in &mut thumbs {
        let color = thumb_background(theme.colors(), hovered.get(), pressed || drag.dragging);
        background.set_if_neq(BackgroundColor(color));
    }
}

/// Scrolls the [`ScrollContents`] around an entity just far enough to show it and its focus ring.
///
/// Answers [`ScrollIntoView`]. An entity in a [`FixedNode`] scrolls that popup or nothing, never
/// the area around it.
fn scroll_into_view(
    mut event: On<ScrollIntoView>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    parents: Query<&ChildOf>,
    fixed_nodes: Query<(), With<FixedNode>>,
    mut contents: Query<(&mut ScrollPosition, &Node), Or<(With<ScrollContents>, With<FixedNode>)>>,
) {
    let target = event.entity;
    let Ok((target_computed, target_transform)) = nodes.get(target) else {
        return;
    };
    let Some(area) = parents
        .iter_ancestors(target)
        .find(|ancestor| contents.contains(*ancestor))
    else {
        return;
    };
    let Ok((area_computed, area_transform)) = nodes.get(area) else {
        return;
    };
    let Ok((mut scroll_position, node)) = contents.get_mut(area) else {
        return;
    };
    if fixed_nodes.contains(area)
        && node.overflow.x != OverflowAxis::Scroll
        && node.overflow.y != OverflowAxis::Scroll
    {
        return;
    }
    event.propagate(false);

    let target_scale = target_computed.inverse_scale_factor();
    let area_scale = area_computed.inverse_scale_factor();
    let target_size = target_computed.size() * target_scale;
    let area_size = area_computed.size() * area_scale;
    // The target's position already includes its current scroll position.
    let target_top_left = target_transform.translation * target_scale - target_size * 0.5;
    let area_top_left = area_transform.translation * area_scale - area_size * 0.5;
    let ring = Vec2::splat(FOCUS_RING_REACH);
    let local_top_left = target_top_left - area_top_left + scroll_position.0 - ring;
    let local_bottom_right = local_top_left + target_size + ring * 2.0;
    let max = ((area_computed.content_size() - area_computed.size()) * area_scale).max(Vec2::ZERO);

    if node.overflow.x == OverflowAxis::Scroll {
        let view = scroll_position.x;
        if local_top_left.x < view {
            scroll_position.x = local_top_left.x.clamp(0.0, max.x);
        } else if local_bottom_right.x > view + area_size.x {
            scroll_position.x = (local_bottom_right.x - area_size.x).clamp(0.0, max.x);
        }
    }
    if node.overflow.y == OverflowAxis::Scroll {
        let view = scroll_position.y;
        if local_top_left.y < view {
            scroll_position.y = local_top_left.y.clamp(0.0, max.y);
        } else if local_bottom_right.y > view + area_size.y {
            scroll_position.y = (local_bottom_right.y - area_size.y).clamp(0.0, max.y);
        }
    }
}

/// Scrolls the nodes under the pointer by the mouse wheel.
///
/// Moves any [`ScrollPosition`] under the pointer, not only a [`ScrollContents`]. Nested areas
/// scroll only the innermost, even at its limit; fixed nodes stop the ancestor search.
pub(crate) fn update_scroll_position(
    mut mouse_wheel_events: MessageReader<MouseWheel>,
    hover_map: Res<HoverMap>,
    mut scrolled_node_query: Query<(&mut ScrollPosition, &ComputedNode, &Node)>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    hierarchy: Query<(Option<&ChildOf>, Has<FixedNode>)>,
    flinging: Query<(), With<Fling>>,
    mut commands: Commands,
    mut scratch: Local<WheelScratch>,
) {
    if mouse_wheel_events.is_empty() {
        return;
    }
    let WheelScratch {
        targets,
        outer_targets,
        resolved,
    } = &mut *scratch;
    resolved.clear();
    for pointer_map in hover_map.values() {
        targets.clear();
        for entity in pointer_map.keys() {
            let mut current = Some(*entity);
            while let Some(entity) = current {
                if let Ok((_, _, node)) = scrolled_node_query.get(entity)
                    && (node.overflow.x == OverflowAxis::Scroll
                        || node.overflow.y == OverflowAxis::Scroll)
                {
                    targets.insert(entity);
                    break;
                }
                let Ok((parent, fixed)) = hierarchy.get(entity) else {
                    break;
                };
                if fixed {
                    break;
                }
                current = parent.map(ChildOf::parent);
            }
        }
        outer_targets.clear();
        for &target in targets.iter() {
            let mut current = hierarchy.get(target).ok().and_then(|(parent, fixed)| {
                if fixed {
                    None
                } else {
                    parent.map(ChildOf::parent)
                }
            });
            while let Some(entity) = current {
                if targets.contains(&entity) {
                    outer_targets.insert(entity);
                }
                let Ok((parent, fixed)) = hierarchy.get(entity) else {
                    break;
                };
                if fixed {
                    break;
                }
                current = parent.map(ChildOf::parent);
            }
        }
        resolved.extend(targets.difference(outer_targets).copied());
    }

    let ctrl = keyboard_input.pressed(KeyCode::ControlLeft)
        || keyboard_input.pressed(KeyCode::ControlRight);
    for mouse_wheel_event in mouse_wheel_events.read() {
        let (mut dx, mut dy) = match mouse_wheel_event.unit {
            MouseScrollUnit::Line => (mouse_wheel_event.x * 21., mouse_wheel_event.y * 21.),
            MouseScrollUnit::Pixel => (mouse_wheel_event.x, mouse_wheel_event.y),
        };

        if ctrl {
            std::mem::swap(&mut dx, &mut dy);
        }

        for entity in resolved.iter() {
            let Ok((mut scroll_position, computed, node)) = scrolled_node_query.get_mut(*entity)
            else {
                continue;
            };
            // A mouse wheel only turns vertically: sideways-only areas take it as horizontal.
            let dx = if dx == 0.0 && node.overflow.y != OverflowAxis::Scroll {
                dy
            } else {
                dx
            };
            if flinging.contains(*entity) {
                commands.entity(*entity).try_remove::<Fling>();
            }
            scroll_by(&mut scroll_position, computed, node, dx, dy);
        }
    }
}

/// Scrolls `scroll_position` by `(-dx, -dy)` logical pixels along the axes `node` scrolls,
/// clamped to the overflow.
///
/// Write only a position that moves: a spurious change closes a combo in an ancestor.
fn scroll_by(
    scroll_position: &mut Mut<ScrollPosition>,
    computed: &ComputedNode,
    node: &Node,
    dx: f32,
    dy: f32,
) {
    let overflow = max_scroll(computed);
    let new_x = (node.overflow.x == OverflowAxis::Scroll)
        .then(|| (scroll_position.x - dx).clamp(0.0, overflow.x));
    let new_y = (node.overflow.y == OverflowAxis::Scroll)
        .then(|| (scroll_position.y - dy).clamp(0.0, overflow.y));
    if new_x.is_some_and(|x| x.to_bits() != scroll_position.x.to_bits())
        || new_y.is_some_and(|y| y.to_bits() != scroll_position.y.to_bits())
    {
        if let Some(x) = new_x {
            scroll_position.x = x;
        }
        if let Some(y) = new_y {
            scroll_position.y = y;
        }
    }
}

/// How far the contents of `computed` overflow it, in logical pixels.
fn max_scroll(computed: &ComputedNode) -> Vec2 {
    ((computed.content_size() - computed.size()) * computed.inverse_scale_factor()).max(Vec2::ZERO)
}

/// Where each finger's last press began and whether it became a pan.
///
/// Entries outlive the lift, as the click arrives a frame after the last drag, and go with their
/// pointer entity.
#[derive(Resource, Debug, Default)]
pub(crate) struct TouchPans {
    pans: HashMap<PointerId, Pan>,
    /// Presses that landed on a flinging area, as the finger, the node pressed and the area,
    /// whose pressed look is ended by [`end_caught_presses`] once the press has been delivered.
    caught: Vec<(PointerId, Entity, Entity)>,
}

impl TouchPans {
    /// Whether the finger's last press moved past [`DRAG_THRESHOLD`] over a scroll area, so
    /// what it lifts on is not a tap: nothing is activated, picked or closed by it.
    pub(crate) fn panned(&self, pointer: PointerId) -> bool {
        self.pans
            .get(&pointer)
            .is_some_and(|pan| pan.panning || pan.caught)
    }
}

/// What the drag of a press moves.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
enum PanTarget {
    #[default]
    Nothing,
    /// The front-most scroll area under the finger, or the innermost one nested in it.
    Area(Entity),
    /// The finger went down on a slider, a stepper or a scroll bar, which keeps the drag.
    OwnDrag,
}

#[derive(Debug, Default)]
struct Pan {
    /// The nodes under the finger when it went down that some scroll area scrolls.
    under: Vec<UnderFinger>,
    target: PanTarget,
    /// The press may still reach further nodes; one press sends each its own event.
    pressing: bool,
    /// How much of the finger's travel since the press has been scrolled.
    applied: Vec2,
    panning: bool,
    /// The finger went down on an area that was flinging and stopped it: like a pan, its lift
    /// is not a tap.
    caught: bool,
    /// The finger's travel since the press at the times it was seen (seconds of [`Time`]),
    /// the last ~[`VELOCITY_WINDOW`] of it, from which the fling starts.
    samples: VecDeque<(f32, Vec2)>,
}

/// How far behind the front a hit is: by camera order, then depth. Less is further in front.
type HitRank = (Reverse<isize>, FloatOrd);

/// A node the finger went down on, with the scroll area above it.
#[derive(Debug)]
struct UnderFinger {
    node: Entity,
    area: Entity,
    rank: HitRank,
}

impl Pan {
    /// Takes in one node of the press. The nodes arrive in no particular order.
    fn add(
        &mut self,
        node: Entity,
        found: PanTarget,
        rank: HitRank,
        hierarchy: &Query<(Option<&ChildOf>, Has<FixedNode>)>,
    ) {
        match found {
            PanTarget::Nothing => {}
            PanTarget::OwnDrag => self.target = found,
            PanTarget::Area(area) => {
                self.under.push(UnderFinger { node, area, rank });
                if self.target != PanTarget::OwnDrag {
                    self.target = target_area(&self.under, hierarchy);
                }
            }
        }
    }
}

/// The area of the front-most node, or the front-most of those nested in it, and so on inwards.
fn target_area(
    under: &[UnderFinger],
    hierarchy: &Query<(Option<&ChildOf>, Has<FixedNode>)>,
) -> PanTarget {
    let inside = |mut node: Entity, outer: Entity| {
        while let Some(parent) = parent_in(hierarchy, node) {
            node = parent;
            if node == outer {
                return true;
            }
        }
        false
    };
    let front_most = |outer: Option<Entity>| {
        under
            .iter()
            .filter(|hit| outer.is_none_or(|outer| inside(hit.area, outer)))
            .min_by_key(|hit| hit.rank)
            .map(|hit| hit.area)
    };
    let Some(mut target) = front_most(None) else {
        return PanTarget::Nothing;
    };
    while let Some(inner) = front_most(Some(target)) {
        target = inner;
    }
    PanTarget::Area(target)
}

/// Ends the gathering of last frame's presses, so the next press starts over.
fn close_presses(mut pans: ResMut<TouchPans>) {
    for pan in pans.pans.values_mut() {
        pan.pressing = false;
    }
}

/// Drops what is known of a finger with its pointer, as each touch gets an id of its own.
fn forget_pointer(
    removed: On<Remove<PointerId>>,
    pointers: Query<&PointerId>,
    mut pans: ResMut<TouchPans>,
) {
    if let Ok(pointer) = pointers.get(removed.entity) {
        pans.pans.remove(pointer);
    }
}

/// Scrolls the front-most scroll area under a finger, or the innermost one nested in it, as the
/// finger drags, once it has moved past [`DRAG_THRESHOLD`], and ends the press the drag began on
/// so the lift neither activates nor picks it.
///
/// A finger that goes down on an [`OwnsTouchDrag`] node keeps its own drag and does not pan.
fn pan_with_finger(
    t: On<MouseEvent>,
    mut pans: ResMut<TouchPans>,
    hierarchy: Query<(Option<&ChildOf>, Has<FixedNode>)>,
    own_drag: Query<(), With<OwnsTouchDrag>>,
    mut scrolled: Query<(&mut ScrollPosition, &ComputedNode, &Node)>,
    flinging: Query<(), With<Fling>>,
    cameras: Query<&Camera>,
    time: Res<Time>,
    mut commands: Commands,
) {
    let event = *t.event();
    let now = time.elapsed_secs();
    if !event.touch() {
        return;
    }
    match event.kind {
        MouseKind::Pressed(PointerButton::Primary) => {
            let found = find_pan_target(event.entity, &hierarchy, &own_drag, &scrolled);
            let area = match found {
                PanTarget::Area(area) => Some(area),
                PanTarget::Nothing | PanTarget::OwnDrag => None,
            };
            // As on iOS, a finger landing on a flinging area stops it and is not a tap.
            let caught = area.is_some_and(|area| flinging.contains(area));
            if let Some(area) = area.filter(|_| caught) {
                commands.entity(area).try_remove::<Fling>();
                pans.caught.push((event.pointer, event.entity, area));
            }
            let pan = pans.pans.entry(event.pointer).or_default();
            if !pan.pressing {
                *pan = Pan {
                    pressing: true,
                    samples: VecDeque::from([(now, Vec2::ZERO)]),
                    ..default()
                };
            }
            pan.caught |= caught;
            let (camera, depth) = event.press_hit.unwrap_or((Entity::PLACEHOLDER, 0.0));
            let order = cameras.get(camera).map_or(0, |camera| camera.order);
            pan.add(
                event.entity,
                found,
                (Reverse(order), FloatOrd(depth)),
                &hierarchy,
            );
        }
        MouseKind::Drag {
            button: PointerButton::Primary,
            distance,
        } => {
            let Some(pan) = pans.pans.get_mut(&event.pointer) else {
                return;
            };
            let PanTarget::Area(target) = pan.target else {
                return;
            };
            record_sample(&mut pan.samples, now, distance);
            if !pan.panning {
                if distance.length() <= DRAG_THRESHOLD {
                    return;
                }
                pan.panning = true;
                for hit in pan.under.iter().filter(|hit| hit.area == target) {
                    end_press(&mut commands, event.pointer, hit.node, target, |child| {
                        parent_in(&hierarchy, child)
                    });
                }
            }
            let delta = distance - pan.applied;
            pan.applied = distance;
            let Ok((mut scroll_position, computed, node)) = scrolled.get_mut(target) else {
                return;
            };
            let sideways_only = node.overflow.y != OverflowAxis::Scroll;
            let dx = if sideways_only && delta.y.abs() > delta.x.abs() {
                delta.y
            } else {
                delta.x
            };
            scroll_by(&mut scroll_position, computed, node, dx, delta.y);
        }
        MouseKind::Released(PointerButton::Primary) => {
            let Some(pan) = pans.pans.get_mut(&event.pointer) else {
                return;
            };
            let samples = std::mem::take(&mut pan.samples);
            let (PanTarget::Area(area), true) = (pan.target, pan.panning) else {
                return;
            };
            let Ok((scroll_position, _, node)) = scrolled.get(area) else {
                return;
            };
            let velocity = fling_velocity(release_velocity(&samples, now), node);
            if velocity.length() >= MIN_FLING_SPEED {
                commands.entity(area).try_insert(Fling {
                    velocity,
                    expected: scroll_position.0,
                });
            }
        }
        _ => {}
    }
}

/// How long a finger's last movement counts towards the speed it lets go with, in seconds.
const VELOCITY_WINDOW: f32 = 0.1;

/// The slowest release, in logical pixels a second, that still flings.
const MIN_FLING_SPEED: f32 = 100.0;

/// A fling ends when slower than this, in logical pixels a second.
const STOP_FLING_SPEED: f32 = 30.0;

/// How much of its speed a fling keeps each millisecond: iOS `DecelerationRate.normal`.
const DECELERATION_PER_MS: f32 = 0.998;

/// Adds the finger's travel `distance` at time `now` to `samples`, dropping those older than
/// [`VELOCITY_WINDOW`] but the newest of them.
fn record_sample(samples: &mut VecDeque<(f32, Vec2)>, now: f32, distance: Vec2) {
    samples.push_back((now, distance));
    while samples
        .get(1)
        .is_some_and(|&(time, _)| time <= now - VELOCITY_WINDOW)
    {
        samples.pop_front();
    }
}

/// The finger's velocity in logical pixels a second at `now`, from the last [`VELOCITY_WINDOW`]
/// of `samples`; none when it rested for the whole window.
fn release_velocity(samples: &VecDeque<(f32, Vec2)>, now: f32) -> Vec2 {
    let (Some(&(then, from)), Some(&(_, to))) = (
        samples
            .iter()
            .rev()
            .find(|&&(time, _)| time <= now - VELOCITY_WINDOW)
            .or_else(|| samples.front()),
        samples.back(),
    ) else {
        return Vec2::ZERO;
    };
    let elapsed = now - then;
    if elapsed <= f32::EPSILON {
        return Vec2::ZERO;
    }
    (to - from) / elapsed
}

/// The scroll velocity a finger moving at `finger` gives the area `node`: opposite to the finger,
/// along the axes the area scrolls.
fn fling_velocity(finger: Vec2, node: &Node) -> Vec2 {
    let scrolls_x = node.overflow.x == OverflowAxis::Scroll;
    let scrolls_y = node.overflow.y == OverflowAxis::Scroll;
    let x = if !scrolls_y && finger.y.abs() > finger.x.abs() {
        finger.y
    } else {
        finger.x
    };
    Vec2::new(
        if scrolls_x { -x } else { 0.0 },
        if scrolls_y { -finger.y } else { 0.0 },
    )
}

/// A widget that a finger drags itself, so the drag pans no scroll area around it.
#[derive(Component, Debug, Copy, Clone, Default)]
pub(crate) struct OwnsTouchDrag;

/// A scroll area that keeps scrolling after a finger let go of it, slowing down.
#[derive(Component, Debug)]
pub(crate) struct Fling {
    /// Scroll velocity in logical pixels a second.
    velocity: Vec2,
    /// Where the fling left the [`ScrollPosition`]. Anything else moving it (the wheel, a scroll
    /// bar, scrolling a row into view) shows as a difference, and ends the fling.
    expected: Vec2,
}

/// How far a speed of `velocity` (logical pixels a second) travels in `dt` seconds while it decays
/// by [`DECELERATION_PER_MS`] each millisecond, and what it is after. Exact in `dt`, so the frame
/// rate does not change the distance.
fn decelerate(velocity: Vec2, dt: f32) -> (Vec2, Vec2) {
    // `v(t) = v0 * r^(1000 t)` for `r` per millisecond; its integral is `v0 (f - 1) / ln_rate`.
    let ln_rate = DECELERATION_PER_MS.ln() * 1000.0;
    let kept = (ln_rate * dt).exp();
    (velocity * ((kept - 1.0) / ln_rate), velocity * kept)
}

/// Moves each flinging area on by the time since the last frame, stopping an axis at its limit and
/// the fling when it is slow, or when something else moved the area.
///
/// Write the [`ScrollPosition`] only on a difference: a spurious change closes a combo in it.
pub(crate) fn step_flings(
    time: Res<Time>,
    mut flinging: Query<(
        Entity,
        &mut Fling,
        &mut ScrollPosition,
        &ComputedNode,
        &Node,
    )>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (entity, mut fling, mut position, computed, node) in &mut flinging {
        if position.0 != fling.expected {
            commands.entity(entity).try_remove::<Fling>();
            continue;
        }
        let (distance, velocity) = decelerate(fling.velocity, dt);
        let max = max_scroll(computed);
        let wanted = position.0 + distance;
        let moved = wanted.clamp(Vec2::ZERO, max);
        let scrolls_x = node.overflow.x == OverflowAxis::Scroll;
        let scrolls_y = node.overflow.y == OverflowAxis::Scroll;
        let velocity = Vec2::new(
            if scrolls_x && moved.x.to_bits() == wanted.x.to_bits() {
                velocity.x
            } else {
                0.0
            },
            if scrolls_y && moved.y.to_bits() == wanted.y.to_bits() {
                velocity.y
            } else {
                0.0
            },
        );
        let moved = Vec2::new(
            if scrolls_x { moved.x } else { position.x },
            if scrolls_y { moved.y } else { position.y },
        );
        if moved != position.0 {
            position.0 = moved;
        }
        if velocity.length() < STOP_FLING_SPEED {
            commands.entity(entity).try_remove::<Fling>();
        } else {
            fling.velocity = velocity;
            fling.expected = moved;
        }
    }
}

/// Ends the pressed look of the nodes a finger landed on while their area was flinging, so its
/// lift activates nothing. Runs after the frame's pointer events, which may press the node late.
fn end_caught_presses(
    mut pans: ResMut<TouchPans>,
    hierarchy: Query<(Option<&ChildOf>, Has<FixedNode>)>,
    mut commands: Commands,
) {
    for (pointer, started_on, area) in std::mem::take(&mut pans.caught) {
        end_press(&mut commands, pointer, started_on, area, |child| {
            parent_in(&hierarchy, child)
        });
    }
}

/// What a finger that went down on `entity` pans.
fn find_pan_target(
    entity: Entity,
    hierarchy: &Query<(Option<&ChildOf>, Has<FixedNode>)>,
    own_drag: &Query<(), With<OwnsTouchDrag>>,
    scrolled: &Query<(&mut ScrollPosition, &ComputedNode, &Node)>,
) -> PanTarget {
    let mut found = None;
    let mut current = Some(entity);
    while let Some(entity) = current {
        if own_drag.contains(entity) {
            return PanTarget::OwnDrag;
        }
        if found.is_none()
            && scrolled.get(entity).is_ok_and(|(_, _, node)| {
                node.overflow.x == OverflowAxis::Scroll || node.overflow.y == OverflowAxis::Scroll
            })
        {
            found = Some(entity);
        }
        let Ok((parent, fixed)) = hierarchy.get(entity) else {
            return PanTarget::Nothing;
        };
        if found.is_some() || fixed {
            break;
        }
        current = parent.map(ChildOf::parent);
    }
    found.map_or(PanTarget::Nothing, PanTarget::Area)
}

fn parent_in(
    hierarchy: &Query<(Option<&ChildOf>, Has<FixedNode>)>,
    entity: Entity,
) -> Option<Entity> {
    let (parent, _) = hierarchy.get(entity).ok()?;
    parent.map(ChildOf::parent)
}

/// Buffers [`update_scroll_position`] keeps between frames.
#[derive(Default)]
pub(crate) struct WheelScratch {
    targets: HashSet<Entity>,
    outer_targets: HashSet<Entity>,
    resolved: Vec<Entity>,
}

/// Hides a scroll bar while the contents fit along its axis.
fn show_scroll_bars(
    scroll_contents: Query<(Ref<ComputedNode>, &ScrollAreaRefs)>,
    mut scroll_bars: Query<(Ref<Scrollbar>, &mut Visibility), With<ScrollBar>>,
) {
    for (contents, refs) in scroll_contents {
        let axis = |orientation| match orientation {
            ControlOrientation::Horizontal => (contents.size().x, contents.content_size().x),
            ControlOrientation::Vertical => (contents.size().y, contents.content_size().y),
        };
        // Plain `size()` matches the `Scrollbar`'s visible length: `scrollbar_size` is zero here.
        for bar in [refs.h_scrollbar, refs.v_scrollbar].into_iter().flatten() {
            let Ok((scrollbar, mut visibility)) = scroll_bars.get_mut(bar) else {
                continue;
            };
            if !contents.is_changed() && !scrollbar.is_changed() {
                continue;
            }
            let (visible_length, contents_length) = axis(scrollbar.orientation);
            if visible_length < f32::EPSILON {
                continue;
            }
            visibility.set_if_neq(if visible_length >= contents_length {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            });
        }
    }
}

fn theme_scroll_area(
    scroll_area_ref: In<Option<Entity>>,
    theme: Res<Theme>,
    mut scroll_contents: Query<(&mut BackgroundColor, &ScrollAreaRefs), With<ScrollContents>>,
    mut scroll_bars: Query<
        (
            &Scrollbar,
            &mut Node,
            &mut BackgroundColor,
            Option<&Children>,
        ),
        (With<ScrollBar>, Without<ScrollContents>),
    >,
    mut scroll_thumbs: Query<ThumbData, ThumbFilter>,
) {
    let it = if let Some(scroll_area_ref) = scroll_area_ref.as_ref() {
        Either::Left(scroll_contents.get_mut(*scroll_area_ref).into_iter())
    } else {
        Either::Right(scroll_contents.iter_mut())
    };

    for (mut background_color, refs) in it {
        background_color.0 = theme.colors().background_primary;
        for entity in [refs.v_scrollbar, refs.h_scrollbar].into_iter().flatten() {
            let Ok((scrollbar, mut sb_node, mut sb_background_color, children)) =
                scroll_bars.get_mut(entity)
            else {
                continue;
            };

            theme_bar(
                &theme,
                scrollbar,
                &mut sb_node,
                &mut sb_background_color,
                children,
                &mut scroll_thumbs,
            );
        }
    }
}

type ThumbData = (
    &'static mut ScrollbarThumb,
    &'static mut BackgroundColor,
    &'static mut BorderColor,
    &'static Hovered,
    Has<Pressed>,
    Option<&'static ScrollbarDragState>,
);
type ThumbFilter = (
    With<ScrollThumb>,
    Without<ScrollContents>,
    Without<ScrollBar>,
);

/// Themes one scroll bar and its marked thumb.
fn theme_bar(
    theme: &Theme,
    scrollbar: &Scrollbar,
    node: &mut Node,
    background: &mut BackgroundColor,
    children: Option<&Children>,
    thumbs: &mut Query<ThumbData, ThumbFilter>,
) {
    size_bar(node, scrollbar.orientation, theme.scroll_bar_width);
    background.0 = theme.colors().background_secondary;
    node.border_radius = BorderRadius::all(theme.control_radius);

    for thumb_entity in children.into_iter().flatten() {
        let Ok((mut thumb, mut thumb_color, mut thumb_border, hovered, pressed, drag)) =
            thumbs.get_mut(*thumb_entity)
        else {
            continue;
        };
        thumb_color.0 = thumb_background(
            theme.colors(),
            hovered.get(),
            pressed || drag.is_some_and(|drag| drag.dragging),
        );
        thumb.border_radius = BorderRadius::all(theme.control_radius);
        thumb_border.set_all(theme.colors().border);
    }
}

/// The vertical scroll bar of a popup list that scrolls itself (a [`Combo`](crate::combo::Combo)'s
/// or [`FilterCombo`](crate::filter_combo::FilterCombo)'s list capped to the window).
///
/// A child of the list it scrolls, kept at the list's visible top by `place_popup_scroll_bars`.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct PopupScrollBar {
    list: Entity,
}

impl PopupScrollBar {
    /// The list this bar scrolls.
    pub(crate) const fn list(self) -> Entity {
        self.list
    }
}

/// The bundle of a [`PopupScrollBar`] for `list`, a child of it.
pub(crate) fn popup_scroll_bar(list: Entity) -> impl Bundle {
    (
        ScrollBar,
        Scrollbar::new(list, ControlOrientation::Vertical, 0.0),
        PopupScrollBar { list },
        Hovered::default(),
        Pickable::default(),
        Node {
            position_type: PositionType::Absolute,
            ..default()
        },
        // Over the rows, or a press on the bar also picks the row behind it.
        ZIndex(1),
        Visibility::Hidden,
        ChildOf(list),
    )
}

/// Puts each popup bar at the right edge of the visible part of its list and shows it only
/// while the list's rows overflow.
fn place_popup_scroll_bars(
    lists: Query<(&ComputedNode, &ScrollPosition, &Node), Without<PopupScrollBar>>,
    mut bars: Query<(&PopupScrollBar, &mut Node, &mut Visibility)>,
) {
    for (bar, mut node, mut visibility) in &mut bars {
        let Ok((computed, position, list_node)) = lists.get(bar.list) else {
            continue;
        };
        let scale = computed.inverse_scale_factor();
        let visible = computed.size().y * scale;
        // Layout counts the bottom padding of a padded list as overflow; it is not.
        let bottom_padding = match list_node.padding.bottom {
            Val::Px(px) => px.max(0.0),
            _ => 0.0,
        };
        let contents = computed.content_size().y.mul_add(scale, -bottom_padding);
        if visible < f32::EPSILON {
            continue;
        }
        visibility.set_if_neq(if visible >= contents {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        let top = Val::Px(position.0.y);
        let height = Val::Px(visible);
        let right = Val::Px(0.0);
        if node.top != top || node.height != height || node.right != right {
            node.top = top;
            node.height = height;
            node.right = right;
        }
    }
}

fn theme_popup_scroll_bars(
    bar: In<Option<Entity>>,
    theme: Res<Theme>,
    mut bars: Query<
        (
            &Scrollbar,
            &mut Node,
            &mut BackgroundColor,
            Option<&Children>,
        ),
        (
            With<PopupScrollBar>,
            With<ScrollBar>,
            Without<ScrollContents>,
        ),
    >,
    mut thumbs: Query<ThumbData, ThumbFilter>,
) {
    let it = if let Some(bar) = bar.0 {
        Either::Left(bars.get_mut(bar).into_iter())
    } else {
        Either::Right(bars.iter_mut())
    };
    for (scrollbar, mut node, mut background, children) in it {
        theme_bar(
            &theme,
            scrollbar,
            &mut node,
            &mut background,
            children,
            &mut thumbs,
        );
    }
}

/// Themes a new popup bar, and one that has just got its thumb.
fn theme_new_popup_scroll_bars(
    new: Query<
        Entity,
        (
            With<PopupScrollBar>,
            Or<(Added<PopupScrollBar>, Changed<Children>)>,
        ),
    >,
    mut commands: Commands,
) {
    for bar in &new {
        commands.run_system_cached_with(theme_popup_scroll_bars, Some(bar));
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests may abort loudly")]
mod tests {
    use super::*;

    fn samples(points: &[(f32, f32)]) -> VecDeque<(f32, Vec2)> {
        points
            .iter()
            .map(|&(t, y)| (t, Vec2::new(0.0, y)))
            .collect()
    }

    #[test]
    fn what_is_known_of_a_finger_goes_with_its_pointer() {
        let mut app = App::new();
        app.init_resource::<TouchPans>()
            .init_resource::<bevy::picking::pointer::PointerMap>()
            .add_observer(forget_pointer);
        let finger = app.world_mut().spawn(PointerId::Touch(1)).id();
        for pointer in [PointerId::Touch(1), PointerId::Touch(2)] {
            app.world_mut()
                .get_resource_mut::<TouchPans>()
                .unwrap()
                .pans
                .insert(pointer, Pan::default());
        }

        app.world_mut().despawn(finger);

        let pans = &app.world().get_resource::<TouchPans>().unwrap().pans;
        assert_eq!(pans.keys().collect::<Vec<_>>(), [&PointerId::Touch(2)]);
    }

    #[test]
    fn the_release_velocity_is_the_travel_over_the_last_tenth_of_a_second() {
        let mut recorded = VecDeque::new();
        for frame in 0..30_u8 {
            record_sample(
                &mut recorded,
                f32::from(frame) / 60.0,
                Vec2::new(0.0, -10.0 * f32::from(frame)),
            );
        }
        let velocity = release_velocity(&recorded, 29.0 / 60.0);
        assert!((velocity.y + 600.0).abs() < 1.0, "{velocity}");
        assert!(recorded.len() <= 8, "{}", recorded.len());
    }

    #[test]
    fn a_pan_that_sped_up_at_the_end_lets_go_at_the_end_speed() {
        // Slow for a second (1 px per frame), then 10 px per frame for the last tenth.
        let mut recorded = VecDeque::new();
        let mut y = 0.0;
        for frame in 0..60_u8 {
            y -= 1.0;
            record_sample(&mut recorded, f32::from(frame) / 60.0, Vec2::new(0.0, y));
        }
        for frame in 60..66_u8 {
            y -= 10.0;
            record_sample(&mut recorded, f32::from(frame) / 60.0, Vec2::new(0.0, y));
        }
        let velocity = release_velocity(&recorded, 65.0 / 60.0);
        assert!(velocity.y < -400.0, "{velocity}");
    }

    #[test]
    fn a_finger_that_rested_for_the_window_lets_go_at_no_speed() {
        let recorded = samples(&[(0.0, 0.0), (0.05, -40.0)]);
        assert_eq!(release_velocity(&recorded, 0.3), Vec2::ZERO);
        assert_eq!(release_velocity(&VecDeque::new(), 0.3), Vec2::ZERO);
        assert_eq!(release_velocity(&samples(&[(0.2, 0.0)]), 0.2), Vec2::ZERO);
    }

    #[test]
    fn a_fling_goes_opposite_to_the_finger_along_the_axes_the_area_scrolls() {
        let vertical = Node {
            overflow: Overflow::scroll_y(),
            ..default()
        };
        let sideways = Node {
            overflow: Overflow::scroll_x(),
            ..default()
        };
        let finger = Vec2::new(30.0, -400.0);
        assert_eq!(fling_velocity(finger, &vertical), Vec2::new(0.0, 400.0));
        assert_eq!(fling_velocity(finger, &sideways), Vec2::new(400.0, 0.0));
        assert_eq!(
            fling_velocity(
                finger,
                &Node {
                    overflow: Overflow::scroll(),
                    ..default()
                }
            ),
            Vec2::new(-30.0, 400.0)
        );
    }

    #[test]
    fn velocity_decays_by_0_998_a_millisecond_whatever_the_frame_length() {
        let (_, after) = decelerate(Vec2::new(1000.0, 0.0), 0.1);
        assert!(
            (after.x - 0.998_f32.powi(100).mul_add(1000.0, 0.0)).abs() < 0.01,
            "{after}"
        );
        let run = |frames: u32| {
            let dt = 10.0 / frames as f32;
            let (mut velocity, mut travelled) = (Vec2::new(1000.0, 0.0), 0.0);
            for _ in 0..frames {
                let (distance, next) = decelerate(velocity, dt);
                travelled += distance.x;
                velocity = next;
            }
            travelled
        };
        // About 1000 px a second over `1 / (1000 * -ln 0.998)` seconds in all.
        assert!((run(600) - 499.5).abs() < 2.0, "{}", run(600));
        assert!((run(600) - run(2400)).abs() < 0.1);
        assert!((run(600) - run(7)).abs() < 0.1);
    }

    #[test]
    fn a_fling_ends_on_stopping_and_an_idle_area_has_none_to_visit() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f32(1.0 / 60.0),
        ));
        app.add_systems(Update, step_flings.run_if(any_with_component::<Fling>));
        let area = app
            .world_mut()
            .spawn((
                Node {
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                ScrollPosition::default(),
                ComputedNode {
                    size: Vec2::splat(100.0),
                    content_size: Vec2::splat(10_000.0),
                    inverse_scale_factor: 1.0,
                    ..default()
                },
                Fling {
                    velocity: Vec2::new(0.0, 200.0),
                    expected: Vec2::ZERO,
                },
            ))
            .id();
        app.update();
        for _ in 0..600 {
            app.update();
        }
        assert!(!app.world().entity(area).contains::<Fling>());
        let rested = app.world().get::<ScrollPosition>(area).unwrap().0;
        assert!(rested.y > 50.0 && rested.x == 0.0, "{rested}");
        app.update();
        assert_eq!(app.world().get::<ScrollPosition>(area).unwrap().0, rested);
    }
}
