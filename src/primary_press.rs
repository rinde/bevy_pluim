//! Lets only a primary button or a finger drive Bevy's headless buttons, checkboxes, sliders and
//! scroll bars, keeps the focus off a disabled checkbox and other pointers off a held widget, item
//! view or scroll thumb, keeps a taken drag from starting, lets go of a press whose end reached
//! no node, and reports every lifted finger.

#![expect(clippy::redundant_pub_crate, reason = "pub would trip unreachable_pub")]

use bevy::ecs::entity::{EntityHashMap, EntityHashSet};
use bevy::ecs::query::QueryFilter;
use bevy::ecs::system::SystemParam;
use bevy::input_focus::InputFocus;
use bevy::picking::PickingSystems;
use bevy::picking::backend::HitData;
use bevy::picking::events::{PointerButtonState, PointerState, pointer_events};
use bevy::picking::hover::{
    HoverMap, Hovered, PointerCaptureMap, PreviousHoverMap, update_interactions,
    update_is_directly_hovered, update_is_hovered,
};
use bevy::picking::pointer::{PointerAction, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::{
    ActivateOnPress, Button, Checkbox, Scrollbar, ScrollbarDragState, Slider, SliderDragState,
    SliderValue, TrackClick, ValueChange,
};

use crate::list::ItemView;
use crate::scroll_area::{OwnsTouchDrag, TouchPans};
use crate::{HoverLock, repaint_lost_press};

/// Guards the headless widgets, which take any pointer button.
#[derive(Debug, Copy, Clone)]
pub(crate) struct PrimaryPressPlugin;

impl Plugin for PrimaryPressPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RejectedPress>()
            .init_resource::<Suspended>()
            .init_resource::<SetAside>()
            .init_resource::<OutsidePresses>()
            .init_resource::<EndingPresses>()
            .add_observer(reject_other_presses)
            .add_observer(drop_rejected_press)
            .add_observer(end_other_drags)
            .add_observer(end_taken_drags)
            .add_observer(unmute_on_release)
            .add_observer(stop_muted_click)
            .configure_sets(
                PreUpdate,
                HidesHits
                    .after(update_interactions)
                    // Or a hidden mouse hit drops `Hovered`.
                    .after(update_is_hovered)
                    .after(update_is_directly_hovered)
                    .before(pointer_events)
                    .in_set(PickingSystems::Hover),
            )
            .add_systems(
                PreUpdate,
                (
                    suspend_press_reactions
                        .after(update_interactions)
                        .before(pointer_events)
                        .run_if(resource_exists::<Messages<PointerInput>>),
                    // Before `HidesHits` fills the lists again.
                    catch_up
                        .after(update_interactions)
                        .before(HidesHits)
                        .run_if(resource_exists::<Messages<PointerInput>>),
                    defer_departures
                        .after(HidesHits)
                        .before(pointer_events)
                        .run_if(resource_exists::<Messages<PointerInput>>),
                    set_aside_outside_presses
                        .after(suspend_press_reactions)
                        .before(pointer_events)
                        .run_if(resource_exists::<Messages<PointerInput>>),
                    remember_ending_presses
                        .after(update_interactions)
                        .before(pointer_events)
                        .run_if(resource_exists::<Messages<PointerInput>>),
                    (
                        restore_press_reactions,
                        put_hits_back,
                        put_presses_back,
                        forget_lost_presses,
                    )
                        .after(pointer_events),
                    end_lost_presses.after(put_presses_back),
                    report_lifted_fingers
                        .after(pointer_events)
                        .run_if(resource_exists::<Messages<PointerInput>>),
                )
                    .in_set(PickingSystems::Hover),
            )
            .add_systems(
                PreUpdate,
                hide_lost_presses
                    .after(suspend_press_reactions)
                    .in_set(HidesHits)
                    .run_if(resource_exists::<Messages<PointerInput>>),
            )
            .add_systems(
                PreUpdate,
                (
                    remember_press_holds,
                    // A button, checkbox or item view is held only while its press lasts.
                    set_aside_other_pointers::<
                        PressHold,
                        Or<(With<ScrollbarDragState>, With<Pressed>)>,
                    >,
                )
                    .chain()
                    .in_set(HidesHits)
                    .run_if(resource_exists::<Messages<PointerInput>>),
            )
            .add_systems(
                Last,
                forget_press_holds.run_if(resource_exists::<Messages<PointerInput>>),
            );
    }
}

/// A finger that lifted or was canceled: picking tells no node of a tap within one frame.
#[derive(Event, Debug, Copy, Clone)]
pub(crate) struct FingerLifted(pub PointerId);

fn report_lifted_fingers(mut inputs: MessageReader<PointerInput>, mut commands: Commands) {
    let mut lifted = Vec::new();
    for input in inputs.read() {
        let pointer = input.pointer_id;
        if !matches!(pointer, PointerId::Touch(_)) {
            continue;
        }
        match input.action {
            PointerAction::Press(_) => lifted.retain(|&other| other != pointer),
            PointerAction::Release(_) | PointerAction::Cancel => lifted.push(pointer),
            PointerAction::Move { .. } | PointerAction::Scroll { .. } => {}
        }
    }
    for pointer in lifted {
        commands.trigger(FingerLifted(pointer));
    }
}

/// The systems that take hits out of the hover maps until picking has sent its events.
#[derive(SystemSet, Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub(crate) struct HidesHits;

/// The finger or mouse holding the widget it is on, for [`set_aside_other_pointers`].
pub(crate) trait Holder: Component {
    fn pointer(&self) -> PointerId;
}

/// What takes a press itself, so it does not count as one on the widget around it.
type TakesPresses = Or<(
    With<Button>,
    With<Checkbox>,
    With<Slider>,
    With<ScrollbarDragState>,
    With<ItemView>,
)>;

/// The hits kept from picking while it sends its events.
#[derive(Resource, Default)]
pub(crate) struct SetAside {
    /// The pointer, whether from the previous hover map, and the hit.
    hits: Vec<(PointerId, bool, Entity, HitData)>,
    /// The hits held back before picking could send `Over` for them.
    unseen: Vec<(PointerId, Entity)>,
    /// What a pointer left for an unseen hit, until picking may know.
    departed: Vec<(PointerId, Entity, HitData, EntityHashSet)>,
}

impl SetAside {
    /// Keeps a hit of the current hover map that the caller removed, and the previous map's,
    /// until the events are sent.
    pub(crate) fn hold_back(
        &mut self,
        pointer: PointerId,
        hit: Entity,
        data: HitData,
        previous: &mut PreviousHoverMap,
    ) {
        self.hits.push((pointer, false, hit, data));
        // Or picking sends `Out` for a hit the pointer rests on.
        if !self.take_previous(pointer, hit, previous) {
            self.unseen.push((pointer, hit));
        }
    }

    fn take_previous(
        &mut self,
        pointer: PointerId,
        hit: Entity,
        previous: &mut PreviousHoverMap,
    ) -> bool {
        let data = previous
            .get_mut(&pointer)
            .and_then(|hits| hits.remove(&hit));
        data.map(|data| self.hits.push((pointer, true, hit, data)))
            .is_some()
    }
}

fn pointers_with(
    inputs: &mut MessageReader<PointerInput>,
    wanted: fn(&PointerAction) -> bool,
) -> Vec<PointerId> {
    inputs
        .read()
        .filter(|input| wanted(&input.action))
        .map(|input| input.pointer_id)
        .collect()
}

// The hover map has moved on to the previous one, so picking would take the unseen hits for seen.
fn catch_up(
    mut inputs: MessageReader<PointerInput>,
    previous: Option<ResMut<PreviousHoverMap>>,
    pointers: Option<ResMut<PointerState>>,
    mut aside: ResMut<SetAside>,
) {
    let released = pointers_with(&mut inputs, |action| {
        matches!(action, PointerAction::Release(_))
    });
    let (Some(mut previous), Some(mut pointers)) = (previous, pointers) else {
        return;
    };
    for (pointer, hit) in std::mem::take(&mut aside.unseen) {
        aside.take_previous(pointer, hit, &mut previous);
    }
    aside.departed.retain(|(pointer, hit, data, ancestors)| {
        // A release goes to the previous hits, which the pointer is no longer on.
        if released.contains(pointer) {
            return true;
        }
        // Or picking sends `Enter` to the ancestors the pointer never left.
        pointers
            .hovered_entity_ancestors
            .entry(*hit)
            .or_insert_with(|| ancestors.clone());
        previous
            .entry(*pointer)
            .or_default()
            .insert(*hit, data.clone());
        false
    });
}

// Picking must not see a pointer leave for a hit it cannot see yet, or it sends `Leave` to the
// ancestors the two share. A release of this frame still has to reach what the pointer left, and a
// canceled finger is gone before `catch_up`.
fn defer_departures(
    mut inputs: MessageReader<PointerInput>,
    hover_map: Option<Res<HoverMap>>,
    previous: Option<ResMut<PreviousHoverMap>>,
    pointers: Option<Res<PointerState>>,
    parents: Query<&ChildOf>,
    mut aside: ResMut<SetAside>,
) {
    let ending = pointers_with(&mut inputs, |action| {
        matches!(action, PointerAction::Release(_) | PointerAction::Cancel)
    });
    let (Some(hover_map), Some(mut previous), Some(pointers)) = (hover_map, previous, pointers)
    else {
        return;
    };
    // Taken now: what was left may be despawned by the time it is put back.
    let left_behind = |pointer: PointerId, hit: Entity, data: &HitData| {
        let ancestors = pointers.get_ancestors(&hit).cloned();
        let ancestors = ancestors.unwrap_or_else(|| parents.iter_ancestors(hit).collect());
        (pointer, hit, data.clone(), ancestors)
    };
    let SetAside {
        hits,
        unseen,
        departed,
    } = &mut *aside;
    let arrived = |pointer: PointerId| {
        !ending.contains(&pointer) && unseen.iter().any(|&(other, _)| other == pointer)
    };
    let still_on = |pointer: PointerId, entity: Entity| {
        hover_map
            .get(&pointer)
            .is_some_and(|on| on.contains_key(&entity))
            || hits.iter().any(|&(other, from_previous, hit, _)| {
                !from_previous && other == pointer && hit == entity
            })
    };
    // What it left of a held widget is out of the previous map already.
    for &(pointer, from_previous, hit, ref data) in hits.iter() {
        if from_previous && arrived(pointer) && !still_on(pointer, hit) {
            departed.push(left_behind(pointer, hit, data));
        }
    }
    for (&pointer, left) in previous.iter_mut() {
        if !arrived(pointer) {
            continue;
        }
        left.retain(|&hit, data| {
            let keep = still_on(pointer, hit);
            if !keep {
                departed.push(left_behind(pointer, hit, data));
            }
            keep
        });
    }
}

// A button event of any other pointer reaches Bevy's headless widget, which takes it, so hide the
// held widget from that pointer. Run in `HidesHits`.
pub(crate) fn set_aside_other_pointers<H: Holder, F: QueryFilter + 'static>(
    mut inputs: MessageReader<PointerInput>,
    hover_map: Option<ResMut<HoverMap>>,
    previous: Option<ResMut<PreviousHoverMap>>,
    held: Query<&H, F>,
    takes_presses: Query<(), TakesPresses>,
    parents: Query<&ChildOf>,
    mut aside: ResMut<SetAside>,
) {
    let (Some(mut hover_map), Some(mut previous)) = (hover_map, previous) else {
        return;
    };
    for input in inputs.read() {
        if !matches!(
            input.action,
            PointerAction::Press(_) | PointerAction::Release(_) | PointerAction::Cancel
        ) {
            continue;
        }
        let pointer = input.pointer_id;
        let on_held = |hit: Entity| {
            std::iter::once(hit)
                .chain(parents.iter_ancestors(hit))
                .find(|&node| held.contains(node) || takes_presses.contains(node))
                .and_then(|node| held.get(node).ok())
                .is_some_and(|holder| holder.pointer() != pointer)
        };
        hide_hits(pointer, &mut hover_map, &mut previous, &mut aside, on_held);
    }
}

// A button event of `pointer` goes to nothing that is `hidden`.
fn hide_hits(
    pointer: PointerId,
    hover_map: &mut HoverMap,
    previous: &mut PreviousHoverMap,
    aside: &mut SetAside,
    hidden: impl Fn(Entity) -> bool,
) {
    if let Some(hits) = hover_map.get_mut(&pointer) {
        hits.retain(|&hit, data| {
            let keep = !hidden(hit);
            if !keep {
                aside.hold_back(pointer, hit, data.clone(), previous);
            }
            keep
        });
    }
    // A release is sent to what the pointer was over the frame before.
    if let Some(hits) = previous.get_mut(&pointer) {
        hits.retain(|&hit, data| {
            let keep = !hidden(hit);
            if !keep {
                aside.hits.push((pointer, true, hit, data.clone()));
            }
            keep
        });
    }
}

// Everything else still needs to know where the pointer is: a popup closes on a lift outside it.
fn put_hits_back(
    mut aside: ResMut<SetAside>,
    hover_map: Option<ResMut<HoverMap>>,
    previous: Option<ResMut<PreviousHoverMap>>,
) {
    if aside.hits.is_empty() {
        return;
    }
    let (Some(mut hover_map), Some(mut previous)) = (hover_map, previous) else {
        return;
    };
    for (pointer, from_previous, hit, data) in aside.hits.drain(..) {
        let map = if from_previous {
            &mut **previous
        } else {
            &mut **hover_map
        };
        map.entry(pointer).or_default().insert(hit, data);
    }
}

/// The finger or mouse holding a button, checkbox, item view or scroll thumb, until it lifts.
#[derive(Component, Debug, Copy, Clone)]
struct PressHold(PointerId);

impl Holder for PressHold {
    fn pointer(&self) -> PointerId {
        self.0
    }
}

// Bevy's buttons, checkbox and scroll bar take any pointer, which would end the press or drag under way.
fn remember_press_holds(
    mut inputs: MessageReader<PointerInput>,
    hover_map: Option<Res<HoverMap>>,
    parents: Query<&ChildOf>,
    widgets: Query<
        (
            Has<Slider>,
            Has<ScrollbarDragState>,
            Has<Pressed>,
            Has<PressHold>,
        ),
        TakesPresses,
    >,
    mut commands: Commands,
) {
    // The commands below are not applied yet for a second press of the same frame.
    let mut taken = EntityHashSet::default();
    for input in inputs.read() {
        if !matches!(input.action, PointerAction::Press(PointerButton::Primary)) {
            continue;
        }
        let Some(hits) = hover_map
            .as_ref()
            .and_then(|map| map.get(&input.pointer_id))
        else {
            continue;
        };
        for &hit in hits.keys() {
            let Some(widget) = std::iter::once(hit)
                .chain(parents.iter_ancestors(hit))
                .find(|&entity| widgets.contains(entity))
            else {
                continue;
            };
            let Ok((slider, thumb, pressed, held)) = widgets.get(widget) else {
                continue;
            };
            // A hold on a press that has ended gives way, but a thumb is held until the lift.
            if !slider && (!held || !thumb && !pressed) && taken.insert(widget) {
                commands
                    .entity(widget)
                    .try_insert(PressHold(input.pointer_id));
            }
        }
    }
}

fn forget_press_holds(
    mut inputs: MessageReader<PointerInput>,
    widgets: Query<(Entity, &PressHold)>,
    mut commands: Commands,
) {
    for input in inputs.read() {
        if !matches!(
            input.action,
            PointerAction::Release(PointerButton::Primary) | PointerAction::Cancel
        ) {
            continue;
        }
        for (widget, hold) in &widgets {
            if hold.0 == input.pointer_id {
                commands.entity(widget).try_remove::<PressHold>();
            }
        }
    }
}

/// The presses and drags kept from picking while it sends its events.
#[derive(Resource, Debug, Default)]
struct OutsidePresses(Vec<(PointerId, PointerButton, PointerButtonState)>);

// Bevy's drags take any pointer, so a press made before another pointer took the widget would
// still move or end that pointer's drag. Put it back afterwards: `is_rejected` reads it.
fn set_aside_outside_presses(
    mut inputs: MessageReader<PointerInput>,
    pointers: Option<ResMut<PointerState>>,
    draggables: Query<(), Or<(With<SliderDragState>, With<ScrollbarDragState>)>>,
    parents: Query<&ChildOf>,
    mut aside: ResMut<OutsidePresses>,
) {
    let inputs: Vec<_> = inputs.read().collect();
    let Some(mut pointers) = pointers else {
        return;
    };
    let draggable = |held: Entity| {
        std::iter::once(held)
            .chain(parents.iter_ancestors(held))
            .find(|&node| draggables.contains(node))
    };
    let taken: Vec<(PointerId, Entity)> = pointers
        .pointer_buttons
        .iter()
        .filter(|((_, button), _)| *button == PointerButton::Primary)
        .flat_map(|(&(pointer, _), state)| {
            state
                .pressing
                .keys()
                .filter_map(move |&held| Some((pointer, draggable(held)?)))
        })
        .collect();
    let mut outside = Vec::new();
    for (&(pointer, button), state) in &pointers.pointer_buttons {
        // Only a move or a release sends drag events; a press needs the record left in place.
        if button == PointerButton::Primary
            || !inputs.iter().any(|input| {
                input.pointer_id == pointer
                    && matches!(
                        input.action,
                        PointerAction::Move { .. } | PointerAction::Release(_)
                    )
            })
        {
            continue;
        }
        for &held in state.pressing.keys() {
            if let Some(widget) = draggable(held)
                && taken
                    .iter()
                    .any(|&(other, taken)| other != pointer && taken == widget)
            {
                outside.push((pointer, button, held));
            }
        }
    }
    for (pointer, button, held) in outside {
        let state = pointers.get_mut(pointer, button);
        let mut kept = PointerButtonState::default();
        if let Some(press) = state.pressing.remove(&held) {
            kept.pressing.insert(held, press);
        }
        if let Some(drag) = state.dragging.remove(&held) {
            kept.dragging.insert(held, drag);
        }
        let let_go = inputs.iter().any(|input| {
            input.pointer_id == pointer
                && match input.action {
                    PointerAction::Release(released) => released == button,
                    PointerAction::Cancel => true,
                    _ => false,
                }
        });
        if !let_go {
            aside.0.push((pointer, button, kept));
        }
    }
}

fn put_presses_back(mut aside: ResMut<OutsidePresses>, pointers: Option<ResMut<PointerState>>) {
    if aside.0.is_empty() {
        return;
    }
    let Some(mut pointers) = pointers else {
        return;
    };
    for (pointer, button, kept) in aside.0.drain(..) {
        let state = pointers.get_mut(pointer, button);
        state.pressing.extend(kept.pressing);
        state.dragging.extend(kept.dragging);
    }
}

/// What the pointers that lift or are canceled in this frame have pressed, and which one.
#[derive(Resource, Debug, Default)]
struct EndingPresses(EntityHashMap<PointerId>);

fn remember_ending_presses(
    mut inputs: MessageReader<PointerInput>,
    hover_map: Option<Res<HoverMap>>,
    pointers: Option<Res<PointerState>>,
    mut ending: ResMut<EndingPresses>,
) {
    let inputs: Vec<_> = inputs.read().collect();
    for input in &inputs {
        if !matches!(
            input.action,
            PointerAction::Release(PointerButton::Primary) | PointerAction::Cancel
        ) {
            continue;
        }
        let pointer = input.pointer_id;
        if let Some(state) = pointers
            .as_ref()
            .and_then(|pointers| pointers.get(pointer, PointerButton::Primary))
        {
            ending
                .0
                .extend(state.pressing.keys().map(|&node| (node, pointer)));
        }
        // Picking has not recorded a press of this same frame yet.
        let pressed_now = inputs.iter().any(|other| {
            other.pointer_id == pointer
                && matches!(other.action, PointerAction::Press(PointerButton::Primary))
        });
        if pressed_now && let Some(hits) = hover_map.as_ref().and_then(|map| map.get(&pointer)) {
            ending.0.extend(hits.keys().map(|&node| (node, pointer)));
        }
    }
}

// A release or cancel is sent to what the pointer is over, so a press it left, by sliding off or
// by the content scrolling away, gets no end.
fn end_lost_presses(
    mut ending: ResMut<EndingPresses>,
    pointers: Option<Res<PointerState>>,
    parents: Query<&ChildOf>,
    pressed: Query<(), (With<Pressed>, TakesPresses)>,
    hovered: Query<&Hovered>,
    hover_lock: Res<HoverLock>,
    mut commands: Commands,
) {
    if ending.0.is_empty() {
        return;
    }
    let with_ancestors = |node: Entity| std::iter::once(node).chain(parents.iter_ancestors(node));
    let held: EntityHashSet = pointers
        .iter()
        .flat_map(|pointers| &pointers.pointer_buttons)
        .filter(|((_, button), _)| *button == PointerButton::Primary)
        .flat_map(|(_, state)| state.pressing.keys())
        .flat_map(|&node| with_ancestors(node))
        .collect();
    for (node, pointer) in ending.0.drain() {
        for entity in with_ancestors(node) {
            if pressed.contains(entity) && !held.contains(&entity) {
                commands.entity(entity).try_remove::<Pressed>();
                let mouse_on_it = hovered
                    .get(entity)
                    .is_ok_and(|&hovered| hover_lock.hovered(hovered));
                repaint_lost_press(&mut commands, pointer, entity, mouse_on_it);
            }
        }
    }
}

/// Whether a press or drag with `button` must leave `target` alone: it is not the primary
/// button, or another one is held on `target` too.
fn is_rejected(
    button: PointerButton,
    pointer: PointerId,
    target: Entity,
    pointers: Option<&PointerState>,
    parents: &Query<&ChildOf>,
) -> bool {
    button != PointerButton::Primary
        || pointers.is_some_and(|pointers| {
            [PointerButton::Secondary, PointerButton::Middle]
                .into_iter()
                .filter_map(|other| pointers.get(pointer, other))
                .flat_map(|held| held.pressing.keys())
                // Picking records the hovered node, which may be a child of the widget.
                .any(|&held| held == target || parents.iter_ancestors(held).any(|a| a == target))
        })
}

/// Tells a press that the guarded widget under it will not act on.
#[derive(SystemParam)]
pub(crate) struct Rejection<'w, 's> {
    // A `ScrollbarDragState` is on the scroll thumb.
    guarded: Query<
        'w,
        's,
        (),
        Or<(
            With<Button>,
            With<Checkbox>,
            With<Slider>,
            With<ScrollbarDragState>,
        )>,
    >,
    pointers: Option<Res<'w, PointerState>>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl Rejection<'_, '_> {
    /// Whether another button held on `widget` keeps a primary press of `pointer` off it.
    pub(crate) fn held_by_another(&self, pointer: PointerId, widget: Entity) -> bool {
        is_rejected(
            PointerButton::Primary,
            pointer,
            widget,
            self.pointers.as_deref(),
            &self.parents,
        )
    }

    pub(crate) fn rejects(
        &self,
        button: PointerButton,
        pointer: PointerId,
        target: Entity,
    ) -> bool {
        self.guarded.contains(target)
            && is_rejected(
                button,
                pointer,
                target,
                self.pointers.as_deref(),
                &self.parents,
            )
    }
}

/// Tells which widgets a pointer presses and is still on.
#[derive(SystemParam)]
pub(crate) struct Holders<'w, 's> {
    pointers: Option<Res<'w, PointerState>>,
    hover_map: Option<Res<'w, HoverMap>>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl Holders<'_, '_> {
    /// Whether a pointer other than `pointer` has its primary button or finger down on `widget`
    /// and is over it.
    pub(crate) fn other_than(&self, pointer: PointerId, widget: Entity) -> bool {
        self.holds(Some(pointer), widget)
    }

    /// Whether any pointer has its primary button or finger down on `widget` and is over it.
    pub(crate) fn any(&self, widget: Entity) -> bool {
        self.holds(None, widget)
    }

    /// Whether a node that is `pressed` shows it: not once every pointer pressing it has slid off.
    pub(crate) fn shows_press(&self, widget: Entity, pressed: bool) -> bool {
        pressed && (self.any(widget) || !self.pressing(widget))
    }

    fn pressing(&self, widget: Entity) -> bool {
        self.pointers.as_ref().is_some_and(|pointers| {
            pointers
                .pointer_buttons
                .iter()
                .filter(|((_, button), _)| *button == PointerButton::Primary)
                .flat_map(|(_, state)| state.pressing.keys())
                .any(|&held| {
                    held == widget || self.parents.iter_ancestors(held).any(|a| a == widget)
                })
        })
    }

    fn holds(&self, except: Option<PointerId>, widget: Entity) -> bool {
        let (Some(pointers), Some(hover_map)) = (&self.pointers, &self.hover_map) else {
            return false;
        };
        let inside =
            |node: Entity| node == widget || self.parents.iter_ancestors(node).any(|a| a == widget);
        hover_map.iter().any(|(&other, hits)| {
            Some(other) != except
                && hits.keys().any(|&hit| inside(hit))
                && pointers
                    .get(other, PointerButton::Primary)
                    .is_some_and(|state| state.pressing.keys().any(|&held| inside(held)))
        })
    }
}

/// A headless checkbox made to ignore clicks by an [`ActivateOnPress`].
#[derive(Component, Debug, Copy, Clone)]
struct Muted;

/// Keeps a checkbox from toggling on the click of a press it lost: Bevy's toggles on any click,
/// `Pressed` or not. Does nothing to another entity.
pub(crate) fn mute(commands: &mut Commands, entity: Entity) {
    commands.queue(move |world: &mut World| {
        if let Ok(mut entity) = world.get_entity_mut(entity)
            && entity.contains::<Checkbox>()
            && !entity.contains::<ActivateOnPress>()
        {
            entity.insert((ActivateOnPress, Muted));
        }
    });
}

/// The pointers still down on a checkbox that lost their press, though it is no longer muted.
#[derive(Component, Debug)]
struct LostPresses(Vec<PointerId>);

/// The pointers with a button or finger down on `target` or a child of it.
fn pressing_on(
    pointers: &PointerState,
    target: Entity,
    parents: &Query<&ChildOf>,
) -> Vec<PointerId> {
    pointers
        .pointer_buttons
        .iter()
        .filter(|(_, state)| {
            state
                .pressing
                .keys()
                .any(|&held| held == target || parents.iter_ancestors(held).any(|a| a == target))
        })
        .map(|(&(pointer, _), _)| pointer)
        .collect()
}

// The click of a lost press would toggle an unmuted checkbox, so remember who must not reach it.
fn unmute(
    commands: &mut Commands,
    entity: Entity,
    pressing: &PointerId,
    pointers: Option<&PointerState>,
    parents: &Query<&ChildOf>,
) {
    let mut entity_commands = commands.entity(entity);
    entity_commands.try_remove::<(ActivateOnPress, Muted)>();
    let mut lost =
        pointers.map_or_else(Vec::new, |pointers| pressing_on(pointers, entity, parents));
    lost.retain(|other| other != pressing);
    if !lost.is_empty() {
        entity_commands.try_insert(LostPresses(lost));
    }
}

fn hide_lost_presses(
    mut inputs: MessageReader<PointerInput>,
    hover_map: Option<ResMut<HoverMap>>,
    previous: Option<ResMut<PreviousHoverMap>>,
    lost: Query<&LostPresses, Without<Muted>>,
    takes_presses: Query<(), TakesPresses>,
    parents: Query<&ChildOf>,
    mut aside: ResMut<SetAside>,
) {
    let (Some(mut hover_map), Some(mut previous)) = (hover_map, previous) else {
        return;
    };
    for input in inputs.read() {
        if !matches!(input.action, PointerAction::Release(_)) {
            continue;
        }
        let pointer = input.pointer_id;
        let lost_here = |hit: Entity| {
            std::iter::once(hit)
                .chain(parents.iter_ancestors(hit))
                .find(|&node| takes_presses.contains(node))
                .and_then(|node| lost.get(node).ok())
                .is_some_and(|lost| lost.0.contains(&pointer))
        };
        hide_hits(
            pointer,
            &mut hover_map,
            &mut previous,
            &mut aside,
            lost_here,
        );
    }
}

fn forget_lost_presses(
    mut lost: Query<(Entity, &mut LostPresses)>,
    pointers: Option<Res<PointerState>>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    let Some(pointers) = pointers else {
        return;
    };
    for (entity, mut lost) in &mut lost {
        let pressing = pressing_on(&pointers, entity, &parents);
        lost.0.retain(|pointer| pressing.contains(pointer));
        if lost.0.is_empty() {
            commands.entity(entity).try_remove::<LostPresses>();
        }
    }
}

// Bevy's checkbox swallows its clicks, but not one that has an `ActivateOnPress`.
fn stop_muted_click(mut click: On<PointerClick>, muted: Query<(), With<Muted>>) {
    if muted.contains(click.entity) {
        click.propagate(false);
    }
}

// The click comes before the release, so a muted checkbox is done once its last button is up.
fn unmute_on_release(
    release: On<PointerRelease>,
    muted: Query<(), With<Muted>>,
    pointers: Option<Res<PointerState>>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    let entity = release.entity;
    if !muted.contains(entity) {
        return;
    }
    let pointers = pointers.as_deref();
    let held = pointers.is_some_and(|pointers| {
        [
            PointerButton::Primary,
            PointerButton::Secondary,
            PointerButton::Middle,
        ]
        .into_iter()
        .filter(|&button| button != release.button)
        .filter_map(|button| pointers.get(release.pointer.id, button))
        .any(|state| state.pressing.contains_key(&entity))
    });
    if !held {
        unmute(
            &mut commands,
            entity,
            &release.pointer.id,
            pointers,
            &parents,
        );
    }
}

/// The button, checkbox or slider that is about to get a [`Pressed`] it must not keep.
#[derive(Resource, Debug, Default)]
struct RejectedPress(Option<Entity>);

// Bevy's observer only queues its `Pressed`, so this runs first whatever their order.
fn reject_other_presses(
    press: On<PointerPress>,
    widgets: Query<
        (Has<Pressed>, Has<InteractionDisabled>),
        Or<(With<Button>, With<Checkbox>, With<Slider>)>,
    >,
    pointers: Option<Res<PointerState>>,
    parents: Query<&ChildOf>,
    mut rejected: ResMut<RejectedPress>,
    mut commands: Commands,
) {
    let Ok((pressed, disabled)) = widgets.get(press.entity) else {
        return;
    };
    if !is_rejected(
        press.button,
        press.pointer.id,
        press.entity,
        pointers.as_deref(),
        &parents,
    ) {
        rejected.0 = None;
        return;
    }
    mute(&mut commands, press.entity);
    if pressed {
        // Bevy would activate on the click of any button while the primary one holds it.
        commands.entity(press.entity).try_remove::<Pressed>();
    } else if !disabled {
        rejected.0 = Some(press.entity);
    }
}

fn drop_rejected_press(
    add: On<Add<Pressed>>,
    mut rejected: ResMut<RejectedPress>,
    mut commands: Commands,
) {
    let entity = add.event().event_target();
    if rejected.0 == Some(entity) {
        rejected.0 = None;
        commands.entity(entity).try_remove::<Pressed>();
    }
}

/// What Bevy's press observers would act on at once, set aside while a rejected press is sent.
#[derive(Resource, Debug, Default)]
struct Suspended {
    activate_on_press: Vec<Entity>,
    track_clicks: Vec<(Entity, TrackClick)>,
    scroll_positions: Vec<(Entity, Vec2)>,
    focus: Option<InputFocus>,
}

// An `Activate`, a `ValueChange` and a page scroll cannot be taken back, so act before the press.
fn suspend_press_reactions(
    mut inputs: MessageReader<PointerInput>,
    hover_map: Option<Res<HoverMap>>,
    pointers: Option<Res<PointerState>>,
    parents: Query<&ChildOf>,
    buttons: Query<
        (),
        (
            Or<(With<Button>, With<Checkbox>)>,
            With<ActivateOnPress>,
            Without<Muted>,
        ),
    >,
    muted: Query<(), With<Muted>>,
    mut sliders: Query<&mut Slider>,
    bars: Query<&Scrollbar>,
    positions: Query<&ScrollPosition>,
    disabled_boxes: Query<(), (With<Checkbox>, With<InteractionDisabled>)>,
    focus: Option<Res<InputFocus>>,
    mut suspended: ResMut<Suspended>,
    mut commands: Commands,
) {
    for input in inputs.read() {
        let PointerAction::Press(button) = input.action else {
            continue;
        };
        let Some(hits) = hover_map
            .as_ref()
            .and_then(|map| map.get(&input.pointer_id))
        else {
            continue;
        };
        for &hit in hits.keys() {
            for target in std::iter::once(hit).chain(parents.iter_ancestors(hit)) {
                // Removed before the press is sent, or Bevy's checkbox would toggle on it.
                if muted.contains(target) {
                    let pointers = pointers.as_deref();
                    unmute(&mut commands, target, &input.pointer_id, pointers, &parents);
                }
                if disabled_boxes.contains(target) {
                    suspended.focus = focus.as_deref().cloned();
                }
                if !is_rejected(
                    button,
                    input.pointer_id,
                    target,
                    pointers.as_deref(),
                    &parents,
                ) {
                    continue;
                }
                if buttons.contains(target) {
                    commands.entity(target).try_remove::<ActivateOnPress>();
                    suspended.activate_on_press.push(target);
                }
                if let Ok(mut slider) = sliders.get_mut(target)
                    && slider.track_click != TrackClick::Drag
                {
                    suspended.track_clicks.push((target, slider.track_click));
                    slider.track_click = TrackClick::Drag;
                }
                if let Ok(bar) = bars.get(target)
                    && let Ok(position) = positions.get(bar.target)
                {
                    suspended.scroll_positions.push((bar.target, position.0));
                }
            }
        }
    }
}

fn restore_press_reactions(
    mut suspended: ResMut<Suspended>,
    mut sliders: Query<&mut Slider>,
    mut positions: Query<&mut ScrollPosition>,
    disabled_boxes: Query<(), (With<Checkbox>, With<InteractionDisabled>)>,
    focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    // Bevy's checkbox takes the focus on press even when disabled; the whole resource goes back,
    // so no focus events are sent.
    if let Some(saved) = suspended.focus.take()
        && let Some(mut focus) = focus
        && focus.get() != saved.get()
        && focus
            .get()
            .is_some_and(|taken| disabled_boxes.contains(taken))
    {
        *focus = saved;
    }
    for entity in suspended.activate_on_press.drain(..) {
        commands
            .entity(entity)
            .try_insert(ActivateOnPress)
            .try_remove::<Muted>();
    }
    for (entity, track_click) in suspended.track_clicks.drain(..) {
        if let Ok(mut slider) = sliders.get_mut(entity) {
            slider.track_click = track_click;
        }
    }
    for (entity, offset) in suspended.scroll_positions.drain(..) {
        if let Ok(mut position) = positions.get_mut(entity)
            && position.0 != offset
        {
            position.0 = offset;
        }
    }
}

// Bevy's observers mark the drag at once; the queued command unmarks it before the first `Drag`.
fn end_other_drags(
    start: On<PointerDragStart>,
    draggables: Query<(), Or<(With<SliderDragState>, With<ScrollbarDragState>)>>,
    pointers: Option<Res<PointerState>>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    let (entity, button, pointer) = (start.entity, start.button, start.pointer.id);
    if !draggables.contains(entity)
        || !is_rejected(button, pointer, entity, pointers.as_deref(), &parents)
    {
        return;
    }
    // Another button joining a live primary drag ends it: Bevy has already moved its origin.
    let ends_primary = pointers.is_some_and(|pointers| {
        let pressed_at = |button| {
            pointers
                .get(pointer, button)?
                .pressing
                .iter()
                .find(|&(&held, _)| {
                    held == entity || parents.iter_ancestors(held).any(|a| a == entity)
                })
                .map(|(_, (_, at, _))| *at)
        };
        matches!(
            (pressed_at(PointerButton::Primary), pressed_at(button)),
            (Some(primary), Some(joined)) if primary < joined
        )
    });
    commands.queue(move |world: &mut World| end_drag(world, entity, pointer, ends_primary));
}

// A drag taken before the finger first moved: Bevy's observers start it all the same.
fn end_taken_drags(
    start: On<PointerDragStart>,
    draggables: Query<(), Or<(With<SliderDragState>, With<ScrollbarDragState>)>>,
    widgets: Query<(), With<OwnsTouchDrag>>,
    pans: Option<Res<TouchPans>>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    let (entity, pointer) = (start.entity, start.pointer.id);
    if !draggables.contains(entity) {
        return;
    }
    // A scroll bar's drag is on its thumb.
    let widget = std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .find(|&node| widgets.contains(node));
    if let Some(pans) = pans
        && widget.is_some_and(|widget| pans.took(pointer, widget))
    {
        commands.queue(move |world: &mut World| end_drag(world, entity, pointer, false));
    }
}

fn end_drag(world: &mut World, entity: Entity, pointer: PointerId, ends_primary: bool) {
    let Ok(mut target) = world.get_entity_mut(entity) else {
        return;
    };
    if let Some(mut drag) = target.get_mut::<ScrollbarDragState>() {
        drag.dragging = false;
    }
    let Some(mut drag) = target.get_mut::<SliderDragState>() else {
        return;
    };
    if !drag.dragging {
        return;
    }
    drag.dragging = false;
    target.remove::<Pressed>();
    let value = target.get::<SliderValue>().map(|value| value.0);
    if let Some(mut captures) = world.get_resource_mut::<PointerCaptureMap>()
        && captures
            .get(&pointer)
            .is_some_and(|(held, _)| held == entity)
    {
        captures.release(pointer);
    }
    if ends_primary && let Some(value) = value {
        world.trigger(ValueChange {
            source: entity,
            value,
            is_final: true,
        });
    }
}
