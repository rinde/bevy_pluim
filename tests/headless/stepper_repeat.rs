//! Holding a button of a `numeric_stepper`.

use std::time::Duration;

use crate::helpers::{
    background, click_and_release, give_width, headless_app, hover, pointer_location, press,
    press_and_drag, press_with, scrub_stepper_app, wheel_app,
};
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::picking::backend::HitData;
use bevy::picking::events::{
    Pointer, PointerCancel, PointerClick, PointerDrag, PointerOut, PointerRelease,
};
use bevy::picking::pointer::{
    PointerAction, PointerButton, PointerId, PointerInput, PointerLocation,
};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy_pluim::numeric_stepper::{NumericStepper, Value, ValueChange, ValueRef};
use bevy_pluim::tooltip::TooltipPopup;

const FINGER: PointerId = PointerId::Touch(0);

#[derive(Resource, Default)]
struct Changes(Vec<u8>);

fn frames(app: &mut App, count: u32) {
    for _ in 0..count {
        app.update();
    }
}

struct Held {
    app: App,
    stepper: Entity,
    decrease: Entity,
    increase: Entity,
}

/// A stepper on 10 of 0 to `max`, in frames of 10 ms: the first repeat is 40 frames after a press.
fn stepper(max: u8) -> Held {
    let mut app = headless_app();
    app.init_resource::<Changes>();
    app.add_observer(|change: On<ValueChange>, mut seen: ResMut<Changes>| {
        seen.0.push(change.value.as_u8().unwrap());
    });
    let root = app.world_mut().spawn(Node::default()).id();
    let stepper = app
        .world_mut()
        .spawn((
            NumericStepper::default(),
            Value::new_u8(10.min(max), 0, max, 1).unwrap(),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        10,
    )));
    let children = app.world().entity(stepper).get::<Children>().unwrap();
    let (decrease, increase) = (children[1], children[3]);
    Held {
        app,
        stepper,
        decrease,
        increase,
    }
}

impl Held {
    fn value(&self) -> u8 {
        let value = self.app.world().get::<Value>(self.stepper).unwrap();
        value.as_u8().unwrap()
    }

    fn mouse_down(&mut self, button: Entity) {
        self.app
            .world_mut()
            .get_resource_mut::<ButtonInput<MouseButton>>()
            .unwrap()
            .press(MouseButton::Left);
        press(&mut self.app, button);
    }

    fn touch(&mut self, phase: TouchPhase) {
        self.app.world_mut().write_message(TouchInput {
            phase,
            position: Vec2::ZERO,
            window: Entity::PLACEHOLDER,
            force: None,
            id: 0,
        });
    }

    fn finger_down(&mut self, button: Entity) {
        self.touch(TouchPhase::Started);
        press_with(&mut self.app, button, PointerButton::Primary, FINGER);
    }

    /// The release on the button, with its click.
    fn finger_up(&mut self, button: Entity) {
        self.touch(TouchPhase::Ended);
        let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
        self.app.world_mut().trigger(PointerClick {
            entity: button,
            pointer: Pointer::new(FINGER, pointer_location()),
            count: 1,
            button: PointerButton::Primary,
            hit: hit.clone(),
            duration: Duration::ZERO,
        });
        self.app.world_mut().trigger(PointerRelease {
            entity: button,
            pointer: Pointer::new(FINGER, pointer_location()),
            button: PointerButton::Primary,
            hit,
        });
        self.app.update();
    }

    fn out(&mut self, button: Entity, pointer: PointerId) {
        self.app.world_mut().trigger(PointerOut {
            entity: button,
            pointer: Pointer::new(pointer, pointer_location()),
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        });
        self.app.update();
    }

    fn pressed(&self, button: Entity) -> bool {
        self.app.world().entity(button).contains::<Pressed>()
    }
}

#[test]
fn a_held_button_repeats_after_the_delay_and_the_release_adds_no_step() {
    let mut held = stepper(100);
    let increase = held.increase;
    held.mouse_down(increase);
    frames(&mut held.app, 38);
    assert_eq!(held.value(), 10);
    frames(&mut held.app, 1);
    assert_eq!(held.value(), 11);
    frames(&mut held.app, 4);
    assert_eq!(held.value(), 11);
    frames(&mut held.app, 1);
    assert_eq!(held.value(), 12);
    frames(&mut held.app, 10);
    click_and_release(&mut held.app, increase);
    frames(&mut held.app, 20);
    assert_eq!(held.value(), 14);
    assert_eq!(
        held.app.world().get_resource::<Changes>().unwrap().0,
        [11, 12, 13, 14]
    );
}

#[test]
fn a_short_press_is_one_step_on_the_release() {
    let mut held = stepper(100);
    let decrease = held.decrease;
    held.mouse_down(decrease);
    frames(&mut held.app, 30);
    assert_eq!(held.value(), 10);
    click_and_release(&mut held.app, decrease);
    frames(&mut held.app, 40);
    assert_eq!(held.value(), 9);
}

#[test]
fn a_held_finger_repeats_and_shows_no_tooltip() {
    let mut held = stepper(100);
    let increase = held.increase;
    held.finger_down(increase);
    frames(&mut held.app, 79);
    assert_eq!(held.value(), 19);
    let popups = held
        .app
        .world_mut()
        .query::<&TooltipPopup>()
        .iter(held.app.world())
        .count();
    assert_eq!(popups, 0);
    held.finger_up(increase);
    assert_eq!(held.value(), 19);

    held.finger_down(increase);
    frames(&mut held.app, 5);
    held.finger_up(increase);
    assert_eq!(held.value(), 20, "a tap is still one step");
}

#[test]
fn a_secondary_button_does_not_repeat() {
    let mut held = stepper(100);
    held.app
        .world_mut()
        .get_resource_mut::<ButtonInput<MouseButton>>()
        .unwrap()
        .press(MouseButton::Right);
    press_with(
        &mut held.app,
        held.increase,
        PointerButton::Secondary,
        PointerId::Mouse,
    );
    frames(&mut held.app, 60);
    assert_eq!(held.value(), 10);
}

#[test]
fn a_repeat_stops_at_a_bound_and_leaves_the_button_unpressed() {
    let mut held = stepper(12);
    let increase = held.increase;
    held.mouse_down(increase);
    assert_eq!(held.value(), 10);
    frames(&mut held.app, 80);
    assert_eq!(held.value(), 12);
    assert!(!held.pressed(increase));
    held.app
        .world_mut()
        .entity_mut(held.stepper)
        .insert(Value::new_u8(0, 0, 12, 1).unwrap());
    frames(&mut held.app, 20);
    assert_eq!(held.value(), 0, "it does not start again");
}

#[test]
fn a_repeat_stops_when_the_pointer_leaves_the_button() {
    for pointer in [PointerId::Mouse, FINGER] {
        let mut held = stepper(100);
        let increase = held.increase;
        if pointer == FINGER {
            held.finger_down(increase);
        } else {
            held.mouse_down(increase);
        }
        frames(&mut held.app, 39);
        held.out(increase, pointer);
        let value = held.value();
        frames(&mut held.app, 40);
        assert_eq!(held.value(), value, "{pointer:?}");
    }
}

#[test]
fn a_canceled_press_stops_a_repeat() {
    let mut held = stepper(100);
    let increase = held.increase;
    held.finger_down(increase);
    frames(&mut held.app, 39);
    held.app.world_mut().trigger(PointerCancel {
        entity: increase,
        pointer: Pointer::new(FINGER, pointer_location()),
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    let value = held.value();
    frames(&mut held.app, 40);
    assert_eq!(held.value(), value);
}

#[test]
fn disabling_the_stepper_stops_a_repeat_for_good() {
    let mut held = stepper(100);
    let increase = held.increase;
    held.mouse_down(increase);
    frames(&mut held.app, 39);
    held.app
        .world_mut()
        .entity_mut(held.stepper)
        .insert(InteractionDisabled);
    frames(&mut held.app, 20);
    let value = held.value();
    assert_eq!(value, 11);
    assert!(!held.pressed(increase));
    held.app
        .world_mut()
        .entity_mut(held.stepper)
        .remove::<InteractionDisabled>();
    frames(&mut held.app, 60);
    assert_eq!(held.value(), value);
}

#[test]
fn a_release_that_reaches_no_node_does_not_swallow_the_next_activate() {
    let mut held = stepper(100);
    let increase = held.increase;
    held.mouse_down(increase);
    frames(&mut held.app, 39);
    held.app
        .world_mut()
        .get_resource_mut::<ButtonInput<MouseButton>>()
        .unwrap()
        .release(MouseButton::Left);
    frames(&mut held.app, 1);
    held.app
        .world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: increase });
    held.app.update();
    assert_eq!(held.value(), 12);
}

#[test]
fn a_press_that_turns_into_a_scrub_stops_repeating() {
    let (mut app, _, stepper, _) = scrub_stepper_app(0);
    give_width(&mut app, stepper);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        10,
    )));
    app.world_mut()
        .get_resource_mut::<ButtonInput<MouseButton>>()
        .unwrap()
        .press(MouseButton::Left);
    let increase = app.world().get::<Children>(stepper).unwrap()[3];
    press_and_drag(&mut app, increase, PointerButton::Primary, 4.0);
    let value = |app: &App| app.world().get::<Value>(stepper).unwrap().as_u8();
    let scrubbed = value(&app);
    frames(&mut app, 60);
    assert_eq!(value(&app), scrubbed);
}

#[test]
fn a_scrub_after_some_repeats_goes_on_from_the_repeated_value() {
    let (mut app, _, stepper, _) = scrub_stepper_app(0);
    give_width(&mut app, stepper);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        10,
    )));
    app.world_mut()
        .get_resource_mut::<ButtonInput<MouseButton>>()
        .unwrap()
        .press(MouseButton::Left);
    let increase = app.world().get::<Children>(stepper).unwrap()[3];
    press(&mut app, increase);
    frames(&mut app, 58);
    let value = |app: &App| app.world().get::<Value>(stepper).unwrap().as_u8();
    assert_eq!(value(&app), Some(4));
    app.world_mut().trigger(PointerDrag {
        entity: increase,
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        button: PointerButton::Primary,
        distance: Vec2::new(4.0, 0.0),
        delta: Vec2::new(4.0, 0.0),
    });
    app.update();
    assert_eq!(value(&app), Some(4));
}

#[test]
fn pointing_the_stepper_at_another_value_stops_a_repeat() {
    let mut held = stepper(100);
    let [old, new] = [20, 50].map(|initial| {
        let value = Value::new_u8(initial, 0, 100, 1).unwrap();
        held.app.world_mut().spawn(value).id()
    });
    held.app
        .world_mut()
        .entity_mut(held.stepper)
        .remove::<Value>()
        .insert(ValueRef(old));
    held.app.update();
    let increase = held.increase;
    held.mouse_down(increase);
    frames(&mut held.app, 38);
    held.app
        .world_mut()
        .entity_mut(held.stepper)
        .insert(ValueRef(new));
    frames(&mut held.app, 40);
    let value = |entity| held.app.world().get::<Value>(entity).unwrap().as_u8();
    assert_eq!([value(old), value(new)], [Some(20), Some(50)]);
}

#[test]
fn a_long_frame_is_one_step_and_no_burst_follows() {
    let mut held = stepper(100);
    let increase = held.increase;
    held.mouse_down(increase);
    held.app
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            200,
        )));
    frames(&mut held.app, 5);
    assert_eq!(held.value(), 14);
    held.app
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            10,
        )));
    frames(&mut held.app, 10);
    assert_eq!(held.value(), 17);
}

#[test]
fn a_held_button_stays_pressed_when_a_second_pointer_presses_it() {
    for second in [PointerId::Touch(8), PointerId::Mouse] {
        let mut app = wheel_app();
        let root = app.world_mut().spawn(Node::default()).id();
        let stepper = app
            .world_mut()
            .spawn((
                NumericStepper::default(),
                Value::new_u8(10, 0, 100, 1).unwrap(),
                ChildOf(root),
            ))
            .id();
        app.update();
        // Picking sends a finger no `Over` without its pointer entity.
        for id in [7, 8] {
            app.world_mut().spawn((
                PointerId::Touch(id),
                PointerLocation::new(pointer_location()),
            ));
        }
        app.update();
        let increase = app.world().get::<Children>(stepper).unwrap()[3];
        let rest = background(&app, increase);
        let press = PointerAction::Press(PointerButton::Primary);
        let stay = PointerAction::Move { delta: Vec2::ZERO };
        let input = |app: &mut App, under: &[PointerId], pointer, action| {
            if let PointerId::Touch(id) = pointer {
                let phase = match action {
                    PointerAction::Press(_) => TouchPhase::Started,
                    _ => TouchPhase::Moved,
                };
                app.world_mut().write_message(TouchInput {
                    phase,
                    position: Vec2::ZERO,
                    window: Entity::PLACEHOLDER,
                    force: None,
                    id,
                });
            }
            let under: Vec<_> = under.iter().map(|&under| (under, increase)).collect();
            hover(app, &under);
            app.world_mut()
                .write_message(PointerInput::new(pointer, pointer_location(), action));
            app.update();
        };
        let first = PointerId::Touch(7);
        input(&mut app, &[first], first, press);
        let held = background(&app, increase);
        assert_ne!(held, rest, "{second:?}");

        input(&mut app, &[first, second], second, press);
        input(&mut app, &[first, second], second, stay);
        assert_eq!(background(&app, increase), held, "{second:?}");
        assert!(app.world().get::<Pressed>(increase).is_some(), "{second:?}");
    }
}
