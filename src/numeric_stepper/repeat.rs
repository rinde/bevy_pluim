//! Holding a button of a stepper to step again and again.

use std::time::Duration;

use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};

use super::scrub::Scrub;
use super::{Decrease, DisabledSteppers, Increase, StepperPart, Value, ValueChange, ValueRef};
use crate::{MouseEvent, MouseKind};

const DELAY: Duration = Duration::from_millis(400);
const INTERVAL: Duration = Duration::from_millis(50);

/// The press that holds a button. Stays until the press ends, also once it stopped repeating.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct HoldRepeat {
    pointer: PointerId,
    target: Entity,
    elapsed: Duration,
    next: Duration,
    /// The release of a press that repeated steps no more.
    pub(super) repeated: bool,
    stopped: bool,
}

type Buttons<'w, 's> = Query<
    'w,
    's,
    (&'static ValueRef, Has<InteractionDisabled>),
    Or<(With<Decrease>, With<Increase>)>,
>;

pub(super) fn track_holds(
    trigger: On<MouseEvent>,
    buttons: Buttons,
    mut holds: Query<(Entity, &mut HoldRepeat)>,
    mut commands: Commands,
) {
    let event = *trigger.event();
    match event.kind {
        MouseKind::Pressed(PointerButton::Primary) => {
            let Ok((value_ref, false)) = buttons.get(event.entity) else {
                return;
            };
            if holds
                .get(event.entity)
                .is_ok_and(|(_, hold)| hold.pointer != event.pointer)
            {
                return;
            }
            commands.entity(event.entity).insert(HoldRepeat {
                pointer: event.pointer,
                target: value_ref.0,
                elapsed: Duration::ZERO,
                next: DELAY,
                repeated: false,
                stopped: false,
            });
        }
        MouseKind::Out => {
            if let Ok((_, mut hold)) = holds.get_mut(event.entity)
                && hold.pointer == event.pointer
            {
                hold.stopped = true;
            }
        }
        // A release lands on whatever is under the pointer, so match the pointer only.
        MouseKind::Released(PointerButton::Primary) | MouseKind::Cancel(_) => {
            for (button, hold) in &holds {
                if hold.pointer == event.pointer {
                    end_hold(&mut commands, button);
                }
            }
        }
        _ => {}
    }
}

/// Bevy's `Button` keeps `Pressed` when released while disabled, as at a bound.
fn end_hold(commands: &mut Commands, button: Entity) {
    commands
        .entity(button)
        .try_remove::<(HoldRepeat, Pressed)>();
}

pub(super) fn repeat_holds(
    time: Res<Time>,
    mut holds: Query<(
        Entity,
        &mut HoldRepeat,
        &ValueRef,
        &StepperPart,
        Has<Increase>,
        Has<Pressed>,
        Has<InteractionDisabled>,
    )>,
    mut scrubs: Query<&mut Scrub>,
    disabled: DisabledSteppers,
    mut values: Query<&mut Value>,
    mut commands: Commands,
) {
    for (button, mut hold, value_ref, part, up, pressed, button_disabled) in &mut holds {
        if hold.stopped {
            continue;
        }
        let Ok(mut scrub) = scrubs.get_mut(part.0) else {
            continue;
        };
        if button_disabled || disabled.contains(part.0) {
            hold.stopped = true;
            commands.entity(button).try_remove::<Pressed>();
            continue;
        }
        if !pressed || scrub.dragged || value_ref.0 != hold.target {
            hold.stopped = true;
            continue;
        }
        hold.elapsed += time.delta();
        if hold.elapsed < hold.next {
            continue;
        }
        // A long frame is one step, not a burst.
        hold.next = (hold.next + INTERVAL).max(hold.elapsed);
        let Ok(mut value) = values.get_mut(hold.target) else {
            continue;
        };
        let can_step = |value: &Value| {
            if up {
                value.can_increment()
            } else {
                value.can_decrement()
            }
        };
        if can_step(&value) {
            if up {
                value.increment();
            } else {
                value.decrement();
            }
            hold.repeated = true;
            // A scrub that starts now goes on from here, not from the press.
            scrub.rebase(hold.pointer, value.fraction());
            commands.trigger(ValueChange {
                entity: hold.target,
                value: *value,
            });
        }
        if !can_step(&value) {
            hold.stopped = true;
            commands.entity(button).try_remove::<Pressed>();
        }
    }
}

/// Drops the holds whose release reached no node.
pub(super) fn end_stale_holds(
    buttons: Res<ButtonInput<MouseButton>>,
    touches: Option<Res<Touches>>,
    holds: Query<Entity, With<HoldRepeat>>,
    mut commands: Commands,
) {
    if buttons.pressed(MouseButton::Left)
        || touches.is_some_and(|touches| touches.iter().next().is_some())
    {
        return;
    }
    for button in &holds {
        end_hold(&mut commands, button);
    }
}
