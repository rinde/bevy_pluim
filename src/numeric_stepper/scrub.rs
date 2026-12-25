//! Dragging a stepper to change its value, and the click that is not a drag.

use bevy::picking::cursor::{EntityCursor, OverrideCursor};
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::window::SystemCursorIcon;

use super::editor::{ScrubEditor, open_editor};
use super::{
    DisabledSteppers, NumericStepper, NumericStepperLabel, Value, ValueChange, ValueRef,
    value_entity,
};
use crate::primary_press::Rejection;
use crate::scroll_area::DragTaken;
use crate::{HoverLock, MouseEvent, MouseKind, end_press};

#[derive(Component, Clone, Copy, Debug)]
pub(super) struct ScrubFill(pub(super) Entity);
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct Scrub {
    pub(super) start: Option<f64>,
    pub(super) dragged: bool,
    pointer: Option<PointerId>,
    /// The value a scrub that is taken away goes back to.
    origin: Option<Value>,
    /// The pointer whose press another button spoiled: its click opens no editor.
    refused: Option<PointerId>,
}

impl Scrub {
    /// Moves the start of the scrub that `pointer` may begin.
    pub(super) fn rebase(&mut self, pointer: PointerId, value: Value) {
        if self.start.is_some() && self.pointer == Some(pointer) {
            self.start = Some(value.fraction());
            self.origin = Some(value);
        }
    }
}

pub(super) const SCRUB_CURSOR: EntityCursor = EntityCursor::System(SystemCursorIcon::ColResize);

fn stepper_of(
    entity: Entity,
    parents: &Query<&ChildOf>,
    steppers: &Query<(), With<NumericStepper>>,
) -> Option<Entity> {
    let mut at = entity;
    for _ in 0..8 {
        if steppers.contains(at) {
            return Some(at);
        }
        at = parents.get(at).ok()?.parent();
    }
    None
}

pub(super) fn on_mouse(
    trigger: On<MouseEvent>,
    parents: Query<&ChildOf>,
    steppers: Query<(), With<NumericStepper>>,
    configs: Query<&NumericStepper>,
    disabled: DisabledSteppers,
    computed: Query<(&ComputedNode, Option<&ValueRef>)>,
    mut scrubs: Query<&mut Scrub>,
    labels: Query<&NumericStepperLabel>,
    editors: Query<&ScrubEditor>,
    children: Query<&Children>,
    mut values: Query<&mut Value>,
    mut nodes: Query<&mut Node>,
    mut commands: Commands,
    (mut cursor_override, mut hover_lock): (
        Option<ResMut<OverrideCursor>>,
        Option<ResMut<HoverLock>>,
    ),
    rejection: Rejection,
) {
    let event = *trigger.event();
    let (MouseKind::Pressed(_)
    | MouseKind::Click(PointerButton::Primary)
    | MouseKind::Drag {
        button: PointerButton::Primary,
        ..
    }) = event.kind
    else {
        return;
    };
    let Some(stepper) = stepper_of(event.entity, &parents, &steppers) else {
        return;
    };
    if disabled.contains(stepper) || editors.iter().any(|editor| editor.stepper == stepper) {
        return;
    }
    let Ok((computed_node, value_ref)) = computed.get(stepper) else {
        return;
    };
    let value_entity = value_entity(stepper, values.contains(stepper), value_ref);
    let Ok(mut scrub) = scrubs.get_mut(stepper) else {
        return;
    };
    match event.kind {
        MouseKind::Pressed(PointerButton::Primary) => {
            if scrub.start.is_some() && scrub.pointer != Some(event.pointer) {
                return;
            }
            scrub.dragged = false;
            scrub.pointer = Some(event.pointer);
            if rejection.held_by_another(event.pointer, stepper) {
                scrub.start = None;
                scrub.refused = Some(event.pointer);
                return;
            }
            scrub.refused = None;
            scrub.origin = values.get(value_entity).ok().copied();
            scrub.start = scrub.origin.as_ref().map(Value::fraction);
        }
        // Another button joining the press ends it; a scrub keeps the value it reached.
        MouseKind::Pressed(_) => {
            if scrub.start.is_some() && scrub.pointer == Some(event.pointer) {
                scrub.start = None;
                scrub.refused = Some(event.pointer);
                if scrub.dragged {
                    release_drag(cursor_override.as_mut(), hover_lock.as_mut());
                }
            }
        }
        MouseKind::Drag { distance, .. } => {
            let Some(start) = scrub.start else {
                return;
            };
            if scrub.pointer != Some(event.pointer) {
                return;
            }
            if !scrub.dragged && distance.x.abs() < crate::DRAG_THRESHOLD {
                return;
            }
            if !scrub.dragged {
                // The drag owns the cursor; the other controls ignore the pointer.
                if let Some(cursor) = cursor_override.as_deref_mut() {
                    cursor.0 = Some(SCRUB_CURSOR);
                }
                if let Some(lock) = hover_lock.as_deref_mut() {
                    lock.0 = true;
                }
            }
            scrub.dragged = true;
            let width = f64::from(computed_node.size().x * computed_node.inverse_scale_factor());
            if width <= 0.0 {
                return;
            }
            let Ok(mut value) = values.get_mut(value_entity) else {
                return;
            };
            let target = start + f64::from(distance.x) / width;
            // Look first, so a drag that does not move the value does not mark it changed.
            let mut moved = *value;
            if moved.set_fraction(target) {
                *value = moved;
                commands.trigger(ValueChange {
                    entity: value_entity,
                    value: moved,
                });
            }
        }
        _ => {
            if scrub.dragged || scrub.refused == Some(event.pointer) {
                return;
            }
            let Ok(label) = labels.get(event.entity) else {
                return;
            };
            open_editor(
                label.0,
                event.entity,
                None,
                value_entity,
                &children,
                &values,
                &configs,
                &mut nodes,
                &mut commands,
            );
        }
    }
}

/// Drops a scrub that a scroll area in front took, undoing what it changed.
pub(super) fn drop_taken_scrub(
    taken: On<DragTaken>,
    mut scrubs: Query<(&mut Scrub, Option<&ValueRef>)>,
    mut values: Query<&mut Value>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
    mut cursor_override: Option<ResMut<OverrideCursor>>,
    mut hover_lock: Option<ResMut<HoverLock>>,
) {
    let stepper = taken.entity;
    let Ok((mut scrub, value_ref)) = scrubs.get_mut(stepper) else {
        return;
    };
    if scrub.start.is_some() && scrub.pointer != Some(taken.pointer) {
        return;
    }
    end_press(&mut commands, taken.pointer, taken.node, stepper, |child| {
        parents.get(child).ok().map(ChildOf::parent)
    });
    if scrub.start.take().is_none() || !scrub.dragged {
        return;
    }
    release_drag(cursor_override.as_mut(), hover_lock.as_mut());
    let value_entity = value_entity(stepper, values.contains(stepper), value_ref);
    if let Some(origin) = scrub.origin
        && let Ok(mut value) = values.get_mut(value_entity)
        && value.fraction().to_bits() != origin.fraction().to_bits()
    {
        *value = origin;
        commands.trigger(ValueChange {
            entity: value_entity,
            value: origin,
        });
    }
}

/// Gives back the cursor and the hover of the other controls, which a scrub owns.
// Takes the `ResMut`s: `as_deref_mut` marks them changed, and `restore_hover` watches the lock.
pub(super) fn release_drag(
    cursor_override: Option<&mut ResMut<OverrideCursor>>,
    hover_lock: Option<&mut ResMut<HoverLock>>,
) {
    if let Some(cursor) = cursor_override
        && cursor.0 == Some(SCRUB_CURSOR)
    {
        cursor.0 = None;
    }
    if let Some(lock) = hover_lock
        && lock.0
    {
        lock.0 = false;
    }
}

/// A stale press must not swallow a later keyboard `Activate`.
pub(super) fn end_scrub(
    buttons: Res<ButtonInput<MouseButton>>,
    touches: Option<Res<Touches>>,
    mut scrubs: Query<&mut Scrub>,
    mut cursor_override: Option<ResMut<OverrideCursor>>,
    mut hover_lock: Option<ResMut<HoverLock>>,
) {
    if buttons.pressed(MouseButton::Left)
        || touches.is_some_and(|touches| touches.iter().next().is_some())
    {
        return;
    }
    for mut scrub in &mut scrubs {
        if scrub.start.is_some() || scrub.dragged || scrub.refused.is_some() {
            *scrub = Scrub::default();
        }
    }
    release_drag(cursor_override.as_mut(), hover_lock.as_mut());
}
