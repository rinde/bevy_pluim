//! A finger's pan over a scroll area, and the fling it lets go into.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the parent module re-exports these to the rest of the crate"
)]

use std::cmp::Reverse;
use std::collections::{HashMap, VecDeque};

use bevy::camera::Camera;
use bevy::ecs::system::SystemParam;
use bevy::math::FloatOrd;
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::ui::FixedNode;
use bevy::ui_widgets::Scrollbar;

use super::{max_scroll, scroll_by, scroll_room};
use crate::text_field::TextScroller;
use crate::{DRAG_THRESHOLD, MouseEvent, MouseKind, end_press, end_press_on};

/// Where each finger's last press began and whether it became a pan.
///
/// Entries outlive the lift, as the click arrives a frame after the last drag, and go with their
/// pointer entity.
#[derive(Resource, Debug, Default)]
pub(crate) struct TouchPans {
    pans: HashMap<PointerId, Pan>,
    /// Fingers whose press reached a flinging area, for [`catch_flings`] to resolve once the
    /// whole press has been delivered.
    pub(super) on_fling: Vec<PointerId>,
    /// Offers for [`send_taken_drags`] to send.
    taken: Vec<DragTaken>,
}

impl TouchPans {
    /// Whether the finger's last press moved past [`DRAG_THRESHOLD`] over a scroll area, so
    /// what it lifts on is not a tap: nothing is activated, picked or closed by it.
    pub(crate) fn panned(&self, pointer: PointerId) -> bool {
        self.pans
            .get(&pointer)
            .is_some_and(|pan| pan.panning || pan.claimed || pan.caught().is_some())
    }

    /// Takes over the finger's press, as a long press on `target` does: its drag pans nothing,
    /// its lift is no tap, and the press ends on every node under the finger.
    ///
    /// Each [`OwnsTouchDrag`] widget under the finger gets a [`DragTaken`], unless `keeps` says
    /// that it keeps its drag, and with it its own press.
    pub(crate) fn claim(
        &mut self,
        commands: &mut Commands,
        pointer: PointerId,
        target: Entity,
        parent_of: impl Fn(Entity) -> Option<Entity>,
        keeps: impl Fn(Entity) -> bool,
    ) {
        let pan = self.pans.entry(pointer).or_default();
        pan.claimed = true;
        let starts = pan.pressed.iter().filter_map(|&node| {
            match pan.own_drags.iter().find(|own| own.node == node) {
                Some(own) if !keeps(own.widget) => parent_of(own.widget),
                _ => Some(node),
            }
        });
        for start in std::iter::once(target).chain(starts) {
            for node in std::iter::successors(Some(start), |&node| parent_of(node)) {
                // A widget ends its own press on `DragTaken`, or keeps it.
                if !pan.own_drags.iter().any(|own| own.widget == node) {
                    end_press_on(commands, pointer, node);
                }
            }
        }
        let offers: Vec<_> = pan
            .offers(pointer)
            .filter(|offer| !keeps(offer.entity))
            .collect();
        for offer in offers {
            pan.dropped.push(offer.entity);
            commands.trigger(offer);
        }
    }

    /// Whether the finger's last press took the drag of the [`OwnsTouchDrag`] `widget`.
    pub(crate) fn took(&self, pointer: PointerId, widget: Entity) -> bool {
        self.pans
            .get(&pointer)
            .is_some_and(|pan| pan.dropped.contains(&widget))
    }
}

/// What the drag of a press moves.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
enum PanTarget {
    #[default]
    Nothing,
    /// The front-most scroll area under the finger, or the innermost one nested in it.
    Area(Entity),
    /// The finger went down on a slider, a stepper or a scroll bar, which keeps the drag: for
    /// a whole press only when it is inside the area that would pan, or in front of it, and it
    /// is not a slider or stepper in a flinging area.
    OwnDrag(Entity),
}

/// Which area a drag moves and along which axes, decided as it becomes a pan.
#[derive(Debug, Default, Copy, Clone)]
enum AxisLock {
    /// The area the press resolved to, a sideways-only one taking a vertical drag as horizontal.
    #[default]
    Unlocked,
    /// A sideways row in a vertical area, following the finger's horizontal travel only.
    Row,
    /// The vertical area around a sideways row, which stays where it is.
    Around(Entity),
}

#[derive(Debug, Default)]
struct Pan {
    /// Every node the press went down on, whatever it scrolls.
    pressed: Vec<Entity>,
    /// The nodes under the finger when it went down that some scroll area scrolls.
    under: Vec<UnderFinger>,
    /// The nodes under the finger when it went down that belong to an [`OwnsTouchDrag`] widget.
    own_drags: Vec<OwnDragNode>,
    /// The widgets whose drag was taken from the finger.
    dropped: Vec<Entity>,
    target: PanTarget,
    /// The press may still reach further nodes; one press sends each its own event.
    pressing: bool,
    /// How much of the finger's travel since the press has been scrolled.
    applied: Vec2,
    panning: bool,
    lock: AxisLock,
    /// A long press took the press over.
    claimed: bool,
    /// The finger's travel since the press at the times it was seen (seconds of [`Time`]),
    /// the last ~[`VELOCITY_WINDOW`] of it, from which the fling starts.
    samples: VecDeque<(f32, Vec2)>,
}

/// How far behind the front a hit is: by camera order, then depth. Less is further in front.
type HitRank = (Reverse<isize>, FloatOrd);

/// A node the finger went down on, with the scroll area above it.
#[derive(Debug)]
struct UnderFinger {
    area: Entity,
    rank: HitRank,
    /// Those of `area` and the areas around it that were flinging then, innermost first.
    flinging: Vec<Entity>,
}

/// A node the finger went down on, with the [`OwnsTouchDrag`] widget it belongs to.
#[derive(Debug)]
struct OwnDragNode {
    node: Entity,
    widget: Entity,
    rank: HitRank,
    /// A slider or stepper in a flinging area: the touch only stops the fling.
    yields: bool,
    /// The flings the touch stops while the widget keeps the drag: those around what a scroll
    /// bar scrolls.
    stops: Vec<Entity>,
}

/// The flinging areas a node of a press is concerned with.
#[derive(Debug, Default)]
struct Flings {
    /// The area around the node, unless it is a scroll bar's.
    area: Option<Entity>,
    /// Those flinging around `area`, or around what the scroll bar scrolls, innermost first.
    flinging: Vec<Entity>,
}

impl Pan {
    /// The flinging areas at and around the one the press resolves to, if any: the finger stops
    /// them, and its lift is not a tap.
    fn caught(&self) -> Option<&[Entity]> {
        let PanTarget::Area(target) = self.target else {
            return None;
        };
        self.under
            .iter()
            .find(|hit| hit.area == target && !hit.flinging.is_empty())
            .map(|hit| hit.flinging.as_slice())
    }

    /// Takes in one node of the press. The nodes arrive in no particular order.
    fn add(
        &mut self,
        node: Entity,
        found: PanTarget,
        rank: HitRank,
        flings: Flings,
        hierarchy: &Query<(Option<&ChildOf>, Has<FixedNode>)>,
    ) {
        self.pressed.push(node);
        match found {
            PanTarget::Nothing => return,
            PanTarget::OwnDrag(widget) => {
                let Flings { area, mut flinging } = flings;
                let yields = area.is_some() && !flinging.is_empty();
                if let Some(area) = area.filter(|_| yields) {
                    self.under.push(UnderFinger {
                        area,
                        rank,
                        flinging: std::mem::take(&mut flinging),
                    });
                }
                self.own_drags.push(OwnDragNode {
                    node,
                    widget,
                    rank,
                    yields,
                    stops: flinging,
                });
            }
            PanTarget::Area(area) => self.under.push(UnderFinger {
                area,
                rank,
                flinging: flings.flinging,
            }),
        }
        self.target = self.resolve(hierarchy);
    }

    /// Ends the press on every node under the finger, inside the panned area or not, and on their
    /// ancestors: a `Button` among them would fire on the lift. A widget that drags ends its own
    /// press on [`DragTaken`], as another finger may hold it.
    fn end_presses(
        &self,
        commands: &mut Commands,
        pointer: PointerId,
        parent_of: impl Fn(Entity) -> Option<Entity>,
    ) {
        for &node in &self.pressed {
            let own = self.own_drags.iter().find(|own| own.node == node);
            let Some(first) = own.map_or(Some(node), |own| parent_of(own.widget)) else {
                continue;
            };
            end_press(commands, pointer, first, Entity::PLACEHOLDER, &parent_of);
        }
    }

    /// The area the nodes gathered so far pan, unless a widget inside it or in front of it keeps
    /// the drag. One behind it, outside it, does not, nor one that yields to a fling.
    fn resolve(&self, hierarchy: &Query<(Option<&ChildOf>, Has<FixedNode>)>) -> PanTarget {
        let PanTarget::Area(area) = target_area(&self.under, hierarchy) else {
            return PanTarget::Nothing;
        };
        let Some(front) = self
            .under
            .iter()
            .filter(|hit| hit.area == area)
            .map(|hit| hit.rank)
            .min()
        else {
            return PanTarget::Nothing;
        };
        self.own_drags
            .iter()
            .find(|own| !own.yields && (own.rank <= front || inside(hierarchy, own.node, area)))
            .map_or(PanTarget::Area(area), |own| PanTarget::OwnDrag(own.widget))
    }

    /// The offers to the widgets seen through the area being panned to give up the finger.
    fn offers(&self, pointer: PointerId) -> impl Iterator<Item = DragTaken> {
        self.own_drags.iter().map(move |own| DragTaken {
            entity: own.widget,
            node: own.node,
            pointer,
        })
    }
}

/// Whether `outer` is an ancestor of `node`.
fn inside(
    hierarchy: &Query<(Option<&ChildOf>, Has<FixedNode>)>,
    mut node: Entity,
    outer: Entity,
) -> bool {
    while let Some(parent) = parent_in(hierarchy, node) {
        node = parent;
        if node == outer {
            return true;
        }
    }
    false
}

/// The area of the front-most node, or the front-most of those nested in it, and so on inwards.
fn target_area(
    under: &[UnderFinger],
    hierarchy: &Query<(Option<&ChildOf>, Has<FixedNode>)>,
) -> PanTarget {
    let front_most = |outer: Option<Entity>| {
        under
            .iter()
            .filter(|hit| outer.is_none_or(|outer| inside(hierarchy, hit.area, outer)))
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
pub(super) fn close_presses(mut pans: ResMut<TouchPans>) {
    for pan in pans.pans.values_mut() {
        pan.pressing = false;
    }
}

/// Drops what is known of a finger with its pointer, as each touch gets an id of its own.
pub(super) fn forget_pointer(
    removed: On<Remove<PointerId>>,
    pointers: Query<&PointerId>,
    mut pans: ResMut<TouchPans>,
) {
    if let Ok(pointer) = pointers.get(removed.entity) {
        pans.pans.remove(pointer);
    }
}

/// Scrolls the front-most scroll area under a finger, or the innermost one nested in it, as the
/// finger drags, once it has moved past [`DRAG_THRESHOLD`], and ends the press under the finger
/// so the lift neither activates nor picks anything. A mostly vertical drag on a sideways row
/// moves the vertical area around it instead ([`AxisLock`]), as one on a focused field of one
/// line with more text than it shows moves the area around the field.
///
/// A finger that goes down on an [`OwnsTouchDrag`] node inside that area, or in front of it,
/// keeps its own drag and does not pan. One seen through the area gets a [`DragTaken`], as does
/// a slider or stepper in a flinging area: the touch only stops the fling. A scroll bar keeps
/// its drag and stops the flings around what it scrolls.
pub(super) fn pan_with_finger(
    t: On<MouseEvent>,
    mut pans: ResMut<TouchPans>,
    hierarchy: Query<(Option<&ChildOf>, Has<FixedNode>)>,
    around: PansAround,
    mut scrolled: Query<(&mut ScrollPosition, &ComputedNode, &Node)>,
    flinging: Query<(), With<Fling>>,
    bars: Query<&Scrollbar>,
    cameras: Query<&Camera>,
    time: Res<Time>,
    mut texts: TextScroller,
    mut commands: Commands,
) {
    let event = *t.event();
    let now = time.elapsed_secs();
    if !event.touch() {
        return;
    }
    match event.kind {
        MouseKind::Pressed(PointerButton::Primary) => {
            let found = around.target(event.entity, |entity| text_pans(entity, &around, &texts));
            let (area, scrolled_by) = match found {
                PanTarget::Area(area) => (Some(area), Some(area)),
                PanTarget::OwnDrag(widget) => bars.get(widget).map_or_else(
                    |_| {
                        let area = area_around(widget, &around, &texts);
                        (area, area)
                    },
                    |bar| (None, Some(bar.target)),
                ),
                PanTarget::Nothing => (None, None),
            };
            let flings = Flings {
                area,
                flinging: scrolled_by.map_or_else(Vec::new, |scrolled| {
                    flinging_around(scrolled, &around, &flinging)
                }),
            };
            if !flings.flinging.is_empty() {
                pans.on_fling.push(event.pointer);
            }
            let pan = pans.pans.entry(event.pointer).or_default();
            if !pan.pressing {
                *pan = Pan {
                    pressing: true,
                    samples: VecDeque::from([(now, Vec2::ZERO)]),
                    ..default()
                };
            }
            let (camera, depth) = event.press_hit.unwrap_or((Entity::PLACEHOLDER, 0.0));
            let order = cameras.get(camera).map_or(0, |camera| camera.order);
            pan.add(
                event.entity,
                found,
                (Reverse(order), FloatOrd(depth)),
                flings,
                &hierarchy,
            );
        }
        MouseKind::Drag {
            button: PointerButton::Primary,
            distance,
        } => {
            let TouchPans {
                pans: by_pointer,
                taken,
                ..
            } = &mut *pans;
            let Some(pan) = by_pointer.get_mut(&event.pointer) else {
                return;
            };
            let PanTarget::Area(mut target) = pan.target else {
                return;
            };
            if pan.claimed {
                return;
            }
            record_sample(&mut pan.samples, now, distance);
            if !pan.panning {
                let starts = distance.length() > DRAG_THRESHOLD;
                // A finger that stopped a fling is no tap, so even its wobble drags nothing.
                if starts || pan.caught().is_some() {
                    pan.dropped
                        .extend(pan.own_drags.iter().map(|own| own.widget));
                    taken.extend(pan.offers(event.pointer));
                }
                if !starts {
                    return;
                }
                pan.panning = true;
                pan.end_presses(&mut commands, event.pointer, |child| {
                    parent_in(&hierarchy, child)
                });
                // A mostly vertical drag on a field of one line is the area's around it.
                if texts.overflows_sideways(target)
                    && distance.y.abs() > distance.x.abs()
                    && let Some(outer) = area_around(target, &around, &texts)
                {
                    target = outer;
                    pan.target = PanTarget::Area(outer);
                }
                pan.lock = axis_lock(target, distance, &around, &texts);
            }
            let delta = distance - pan.applied;
            pan.applied = distance;
            let target = match pan.lock {
                AxisLock::Around(outer) => outer,
                AxisLock::Unlocked | AxisLock::Row => target,
            };
            if texts.axis(target).is_some() {
                texts.scroll(target, -delta);
                return;
            }
            let Ok((mut scroll_position, computed, node)) = scrolled.get_mut(target) else {
                return;
            };
            let sideways_only = node.overflow.y != OverflowAxis::Scroll;
            let redirect = sideways_only && matches!(pan.lock, AxisLock::Unlocked);
            let dx = if redirect && delta.y.abs() > delta.x.abs() {
                delta.y
            } else {
                delta.x
            };
            scroll_by(&mut scroll_position, computed, node, dx, delta.y);
        }
        _ => {}
    }
}

/// Lets the panned area fling on as its finger lifts. Reads the input, as a lift over nothing, or
/// over a slider another finger holds, sends no [`MouseKind::Released`].
pub(super) fn fling_on_lift(
    mut inputs: MessageReader<PointerInput>,
    mut pans: ResMut<TouchPans>,
    scrolled: Query<(&ScrollPosition, &Node)>,
    time: Res<Time>,
    texts: TextScroller,
    mut commands: Commands,
) {
    let now = time.elapsed_secs();
    for input in inputs.read() {
        if !matches!(input.action, PointerAction::Release(PointerButton::Primary)) {
            continue;
        }
        // Only a finger's press is in `pans`.
        let Some(pan) = pans.pans.get_mut(&input.pointer_id) else {
            continue;
        };
        let samples = std::mem::take(&mut pan.samples);
        let (PanTarget::Area(target), true) = (pan.target, pan.panning) else {
            continue;
        };
        let mut finger = release_velocity(&samples, now);
        let area = match pan.lock {
            AxisLock::Unlocked => target,
            AxisLock::Row => {
                finger.y = 0.0;
                target
            }
            AxisLock::Around(around) => around,
        };
        let (velocity, expected) =
            if let (Some(axis), Some(offset)) = (texts.axis(area), texts.offset(area)) {
                (-finger * axis, offset)
            } else {
                let Ok((scroll_position, node)) = scrolled.get(area) else {
                    continue;
                };
                (fling_velocity(finger, node), scroll_position.0)
            };
        if velocity.length() >= MIN_FLING_SPEED {
            commands
                .entity(area)
                .try_insert(Fling { velocity, expected });
        }
    }
}

/// Sends the offers of the frame's pans once every pointer event is handled: a widget's own drag
/// of the same event may run after the pan, and would move what the widget had put back.
pub(super) fn send_taken_drags(mut pans: ResMut<TouchPans>, mut commands: Commands) {
    for offer in pans.taken.drain(..) {
        commands.trigger(offer);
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

/// A pan or a long press took the finger from an [`OwnsTouchDrag`] widget: unless another
/// finger holds it, the widget ends the press from `node` and goes back to its value from before.
///
/// A tooltip's long press takes none from a widget that is, is in or is around its node.
#[derive(EntityEvent, Debug, Copy, Clone)]
pub(crate) struct DragTaken {
    pub(crate) entity: Entity,
    /// The node of the widget the finger went down on.
    pub(crate) node: Entity,
    pub(crate) pointer: PointerId,
}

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
    mut texts: TextScroller,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (entity, mut fling, mut position, computed, node) in &mut flinging {
        if let Some(offset) = texts.offset(entity) {
            if !step_text_fling(&mut fling, offset, dt, entity, &mut texts) {
                commands.entity(entity).try_remove::<Fling>();
            }
            continue;
        }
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

/// Moves the flinging text of the field `entity` on, from `offset`; false when the fling is over.
fn step_text_fling(
    fling: &mut Fling,
    offset: Vec2,
    dt: f32,
    entity: Entity,
    texts: &mut TextScroller,
) -> bool {
    if offset != fling.expected {
        return false;
    }
    let (distance, velocity) = decelerate(fling.velocity, dt);
    texts.scroll(entity, distance);
    let Some(moved) = texts.offset(entity) else {
        return false;
    };
    // Short of the distance, the text is at its end.
    let stopped = (moved - offset - distance).length() > 0.01;
    fling.velocity = velocity;
    fling.expected = moved;
    !stopped && velocity.length() >= STOP_FLING_SPEED
}

/// Stops the flings of the area a finger's press resolves to and of the areas around it, and
/// ends the press under the finger, so its lift activates nothing; as on iOS. Runs after the
/// frame's pointer events, so the whole press is gathered and `Pressed` is inserted.
///
/// A scroll bar that keeps the drag stops its flings and ends no press.
pub(super) fn catch_flings(
    mut pans: ResMut<TouchPans>,
    hierarchy: Query<(Option<&ChildOf>, Has<FixedNode>)>,
    mut commands: Commands,
) {
    let TouchPans { pans, on_fling, .. } = &mut *pans;
    for pointer in on_fling.drain(..) {
        let Some(pan) = pans.get_mut(&pointer) else {
            continue;
        };
        // A bar seen through the panned area stops nothing of its own.
        if !matches!(pan.target, PanTarget::Area(_)) {
            for &area in pan.own_drags.iter().flat_map(|own| &own.stops) {
                commands.entity(area).try_remove::<Fling>();
            }
        }
        let Some(caught) = pan.caught().map(<[Entity]>::to_vec) else {
            continue;
        };
        for area in caught {
            commands.entity(area).try_remove::<Fling>();
        }
        pan.dropped
            .extend(pan.own_drags.iter().map(|own| own.widget));
        for offer in pan.offers(pointer) {
            commands.trigger(offer);
        }
        pan.end_presses(&mut commands, pointer, |child| parent_in(&hierarchy, child));
    }
}

/// Those of `area` and its ancestors that are flinging, innermost first.
fn flinging_around(
    area: Entity,
    around: &PansAround,
    flinging: &Query<(), With<Fling>>,
) -> Vec<Entity> {
    around
        .up(area)
        .filter(|&entity| flinging.contains(entity))
        .collect()
}

/// The area around a slider or stepper, unless a fixed node cuts it off.
fn area_around(widget: Entity, around: &PansAround, texts: &TextScroller) -> Option<Entity> {
    let parent = around.up(widget).nth(1)?;
    match around.target(parent, |entity| text_pans(entity, around, texts)) {
        PanTarget::Area(area) => Some(area),
        PanTarget::Nothing | PanTarget::OwnDrag(_) => None,
    }
}

/// Whether the text of the field `entity` is what a pan from it scrolls.
fn text_pans(entity: Entity, around: &PansAround, texts: &TextScroller) -> bool {
    texts.overflows(entity) || texts.overflows_sideways(entity) && around.scrolls(entity)
}

/// The lock of a pan on `target` that begins with the finger `travel` from its press.
fn axis_lock(target: Entity, travel: Vec2, around: &PansAround, texts: &TextScroller) -> AxisLock {
    if texts.overflows(target) {
        return AxisLock::Unlocked;
    }
    match around.vertical_around(target) {
        None => AxisLock::Unlocked,
        Some(outer) if travel.y.abs() > travel.x.abs() => AxisLock::Around(outer),
        Some(_) => AxisLock::Row,
    }
}

/// Where a finger's pan from a node goes.
#[derive(SystemParam)]
pub(crate) struct PansAround<'w, 's> {
    nodes: Query<
        'w,
        's,
        (
            Option<&'static ChildOf>,
            Option<(&'static Node, &'static ComputedNode)>,
            Has<FixedNode>,
            Has<OwnsTouchDrag>,
            Has<Fling>,
        ),
    >,
}

impl PansAround<'_, '_> {
    /// Whether a pan from `entity` goes to an area, which then has somewhere to scroll. A text
    /// that overflows is for the caller to check.
    pub(crate) fn scrolls(&self, entity: Entity) -> bool {
        matches!(self.target(entity, |_| false), PanTarget::Area(_))
    }

    /// `entity` and its ancestors, innermost first; a fixed node ends them, as for the wheel.
    fn up(&self, entity: Entity) -> impl Iterator<Item = Entity> {
        std::iter::successors(Some(entity), |&entity| {
            let (parent, _, fixed, ..) = self.nodes.get(entity).ok()?;
            parent.filter(|_| !fixed).map(ChildOf::parent)
        })
    }

    /// What a finger that went down on `entity` pans; `overflows` adds the areas that scroll
    /// without an [`OverflowAxis::Scroll`].
    fn target(&self, entity: Entity, overflows: impl Fn(Entity) -> bool) -> PanTarget {
        for entity in self.up(entity) {
            if self
                .nodes
                .get(entity)
                .is_ok_and(|(_, _, _, own_drag, _)| own_drag)
            {
                return PanTarget::OwnDrag(entity);
            }
            if overflows(entity) || self.room(entity).any() {
                return PanTarget::Area(entity);
            }
        }
        PanTarget::Nothing
    }

    /// The area a sideways-only `area` hands a vertical drag to: the nearest around it with
    /// somewhere to scroll vertically.
    fn vertical_around(&self, area: Entity) -> Option<Entity> {
        if self.axes(area) != BVec2::new(true, false) {
            return None;
        }
        self.up(area).skip(1).find(|&outer| self.room(outer).y)
    }

    /// The axes `entity` scrolls.
    fn axes(&self, entity: Entity) -> BVec2 {
        let Ok((_, Some((node, _)), ..)) = self.nodes.get(entity) else {
            return BVec2::FALSE;
        };
        BVec2::new(
            node.overflow.x == OverflowAxis::Scroll,
            node.overflow.y == OverflowAxis::Scroll,
        )
    }

    /// The axes `entity` scrolls and has somewhere to go on.
    fn room(&self, entity: Entity) -> BVec2 {
        let Ok((_, Some((node, computed)), ..)) = self.nodes.get(entity) else {
            return BVec2::FALSE;
        };
        scroll_room(node, computed)
    }

    /// Whether `entity` or an area around it is flinging.
    pub(crate) fn flinging(&self, entity: Entity) -> bool {
        self.up(entity)
            .any(|entity| self.nodes.get(entity).is_ok_and(|(.., flinging)| flinging))
    }
}

fn parent_in(
    hierarchy: &Query<(Option<&ChildOf>, Has<FixedNode>)>,
    entity: Entity,
) -> Option<Entity> {
    let (parent, _) = hierarchy.get(entity).ok()?;
    parent.map(ChildOf::parent)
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

    #[test]
    fn a_pan_from_a_node_stops_at_a_drag_and_a_fixed_node_and_a_row_hands_on() {
        let mut world = World::new();
        let area = |overflow, content: Vec2| {
            (
                Node {
                    overflow,
                    ..default()
                },
                ComputedNode {
                    size: Vec2::splat(100.0),
                    content_size: content,
                    ..default()
                },
            )
        };
        let page = world
            .spawn(area(Overflow::scroll_y(), Vec2::new(100.0, 500.0)))
            .id();
        let row = world
            .spawn((
                area(Overflow::scroll_x(), Vec2::new(500.0, 100.0)),
                ChildOf(page),
            ))
            .id();
        let fitting = world
            .spawn((
                area(Overflow::scroll_x(), Vec2::splat(100.0)),
                ChildOf(page),
            ))
            .id();
        let leaf = world.spawn((Node::default(), ChildOf(row))).id();
        let drag = world.spawn((OwnsTouchDrag, ChildOf(row))).id();
        let fixed = world.spawn((Node::default(), FixedNode, ChildOf(row))).id();
        let mut state = bevy::ecs::system::SystemState::<PansAround>::new(&mut world);
        let around = state.get(&world).unwrap();

        let target = |entity| around.target(entity, |_| false);
        assert_eq!(target(leaf), PanTarget::Area(row));
        assert_eq!(target(fitting), PanTarget::Area(page));
        assert_eq!(target(drag), PanTarget::OwnDrag(drag));
        assert_eq!(target(fixed), PanTarget::Nothing);
        assert_eq!(around.vertical_around(row), Some(page));
        assert_eq!(around.vertical_around(page), None);
        assert!(around.scrolls(leaf));
        assert!(!around.scrolls(drag) && !around.scrolls(fixed));
    }
}
