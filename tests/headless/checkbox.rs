//! `checkbox` tests.

use crate::helpers::{
    background, click_with, finger_moves, headless_app_with, hold_still, lay_out, long_press_app,
    move_hover, pointer_location, press_key_on, press_with, real_input, release_with, wheel_app,
};
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::ui::{Checked, InteractionDisabled, Pressed};
use bevy::ui_widgets::{
    ActivateOnPress, Checkbox as HeadlessCheckbox, UiWidgetsPlugins, ValueChange,
};
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::checkbox::{Checkbox, CheckboxRefs};
use bevy_pluim::scroll_area::ScrollContents;
use bevy_pluim::switch::Switch;
use bevy_pluim::theme::DEFAULT_LIGHT_THEME_COLORS;
use bevy_pluim::tooltip::Tooltip;

const PRIMARY: PointerButton = PointerButton::Primary;
const OTHERS: [PointerButton; 2] = [PointerButton::Secondary, PointerButton::Middle];

#[derive(Resource, Default)]
struct Changes(Vec<bool>);

fn record(app: &mut App, entity: Entity) {
    app.init_resource::<Changes>();
    app.world_mut().entity_mut(entity).observe(
        |change: On<ValueChange<bool>>, mut changes: ResMut<Changes>| changes.0.push(change.value),
    );
}

fn changes(app: &App) -> Vec<bool> {
    app.world().get_resource::<Changes>().unwrap().0.clone()
}

fn checked(app: &App, entity: Entity) -> bool {
    app.world().entity(entity).contains::<Checked>()
}

fn spawn_checkbox(app: &mut App) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let checkbox = app
        .world_mut()
        .spawn((Checkbox::new("Show signals"), ChildOf(root)))
        .id();
    app.update();
    app.update();
    record(app, checkbox);
    checkbox
}

fn click(app: &mut App, target: Entity, button: PointerButton, pointer: PointerId) {
    press_with(app, target, button, pointer);
    click_with(app, target, button, pointer);
    release_with(app, target, button, pointer);
}

fn send(app: &mut App, pointer: PointerId, target: Entity, action: PointerAction) {
    real_input(app, pointer, target, Vec2::ZERO, action);
}

#[test]
fn only_a_primary_click_or_a_tap_toggles_a_checkbox() {
    for widgets_first in [true, false] {
        let mut app = headless_app_with(|app| {
            if !widgets_first {
                app.add_plugins(UiWidgetsPlugins);
            }
        });
        let checkbox = spawn_checkbox(&mut app);
        for button in OTHERS {
            click(&mut app, checkbox, button, PointerId::Mouse);
        }
        assert!(!checked(&app, checkbox), "widgets first: {widgets_first}");
        assert!(changes(&app).is_empty());
    }
}

#[test]
fn a_press_on_a_disabled_checkbox_or_switch_leaves_the_focus_where_it_was() {
    for switch in [false, true] {
        let mut app = wheel_app();
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let target = if switch {
            app.world_mut()
                .spawn((Switch::new("a"), InteractionDisabled))
                .id()
        } else {
            app.world_mut()
                .spawn((Checkbox::new("a"), InteractionDisabled))
                .id()
        };
        let elsewhere = app.world_mut().spawn(Node::default()).id();
        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(elsewhere, FocusCause::Navigated);
        app.update();

        for pointer in [PointerId::Mouse, PointerId::Touch(1)] {
            send(&mut app, pointer, target, PointerAction::Press(PRIMARY));
            app.update();
            send(&mut app, pointer, target, PointerAction::Release(PRIMARY));
            app.update();
            let focus = app.world().get_resource::<InputFocus>().unwrap().get();
            assert_eq!(focus, Some(elsewhere), "switch: {switch}, {pointer:?}");
        }
    }
}

#[test]
fn a_click_and_a_tap_toggle_a_checkbox_once_each() {
    let mut app = wheel_app();
    let checkbox = spawn_checkbox(&mut app);
    for (pointer, want) in [(PointerId::Mouse, true), (PointerId::Touch(1), false)] {
        send(&mut app, pointer, checkbox, PointerAction::Press(PRIMARY));
        send(&mut app, pointer, checkbox, PointerAction::Release(PRIMARY));
        app.update();
        assert_eq!(checked(&app, checkbox), want);
    }
    assert_eq!(changes(&app), [true, false]);
}

#[test]
fn another_button_toggles_nothing_and_leaves_the_next_click_working() {
    let mut app = wheel_app();
    let checkbox = spawn_checkbox(&mut app);
    for other in OTHERS {
        send(
            &mut app,
            PointerId::Mouse,
            checkbox,
            PointerAction::Press(other),
        );
        send(
            &mut app,
            PointerId::Mouse,
            checkbox,
            PointerAction::Release(other),
        );
        // While the primary button holds it, and released before that one.
        send(
            &mut app,
            PointerId::Mouse,
            checkbox,
            PointerAction::Press(PRIMARY),
        );
        send(
            &mut app,
            PointerId::Mouse,
            checkbox,
            PointerAction::Press(other),
        );
        send(
            &mut app,
            PointerId::Mouse,
            checkbox,
            PointerAction::Release(other),
        );
        send(
            &mut app,
            PointerId::Mouse,
            checkbox,
            PointerAction::Release(PRIMARY),
        );
    }
    assert!(changes(&app).is_empty());
    send(
        &mut app,
        PointerId::Mouse,
        checkbox,
        PointerAction::Press(PRIMARY),
    );
    send(
        &mut app,
        PointerId::Mouse,
        checkbox,
        PointerAction::Release(PRIMARY),
    );
    app.update();
    assert_eq!(changes(&app), [true]);
}

#[derive(Resource, Default)]
struct ParentClicks(u32);

#[test]
fn an_ancestor_gets_no_click_from_a_checkbox_that_lost_its_press() {
    let mut app = wheel_app();
    app.init_resource::<ParentClicks>();
    let checkbox = spawn_checkbox(&mut app);
    let parent = app.world().get::<ChildOf>(checkbox).unwrap().parent();
    app.world_mut()
        .entity_mut(parent)
        .observe(|_: On<PointerClick>, mut clicks: ResMut<ParentClicks>| clicks.0 += 1);
    for button in [OTHERS[0], OTHERS[1], PRIMARY] {
        send(
            &mut app,
            PointerId::Mouse,
            checkbox,
            PointerAction::Press(button),
        );
        send(
            &mut app,
            PointerId::Mouse,
            checkbox,
            PointerAction::Release(button),
        );
    }
    app.update();
    assert_eq!(app.world().get_resource::<ParentClicks>().unwrap().0, 0);
    assert_eq!(changes(&app), [true]);
}

#[test]
fn a_checkbox_muted_by_a_press_released_elsewhere_toggles_on_the_next_release() {
    let mut app = wheel_app();
    let checkbox = spawn_checkbox(&mut app);
    let elsewhere = app.world_mut().spawn(Node::default()).id();
    let other = PointerAction::Press(OTHERS[0]);
    send(&mut app, PointerId::Mouse, checkbox, other);
    let away = PointerAction::Move { delta: Vec2::ONE };
    send(&mut app, PointerId::Mouse, elsewhere, away);
    let up = PointerAction::Release(OTHERS[0]);
    send(&mut app, PointerId::Mouse, elsewhere, up);
    assert!(app.world().entity(checkbox).contains::<ActivateOnPress>());

    send(
        &mut app,
        PointerId::Mouse,
        checkbox,
        PointerAction::Press(PRIMARY),
    );
    assert!(!checked(&app, checkbox), "toggled on the press");
    send(
        &mut app,
        PointerId::Mouse,
        checkbox,
        PointerAction::Release(PRIMARY),
    );
    app.update();
    assert_eq!(changes(&app), [true]);
}

#[test]
fn another_button_pressed_and_released_in_one_frame_toggles_nothing() {
    let mut app = wheel_app();
    let checkbox = spawn_checkbox(&mut app);
    send(
        &mut app,
        PointerId::Mouse,
        checkbox,
        PointerAction::Press(OTHERS[0]),
    );
    send(
        &mut app,
        PointerId::Mouse,
        checkbox,
        PointerAction::Release(OTHERS[0]),
    );
    let mut location = pointer_location();
    location.position = Vec2::ZERO;
    for action in [
        PointerAction::Press(OTHERS[1]),
        PointerAction::Release(OTHERS[1]),
    ] {
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            location.clone(),
            action,
        ));
    }
    app.update();
    app.update();
    assert!(changes(&app).is_empty());
    assert!(!app.world().entity(checkbox).contains::<Pressed>());
}

#[test]
fn an_apps_checkbox_that_activates_on_press_keeps_doing_so() {
    let mut app = wheel_app();
    let own = app
        .world_mut()
        .spawn((Node::default(), HeadlessCheckbox, ActivateOnPress))
        .id();
    app.update();
    record(&mut app, own);
    send(
        &mut app,
        PointerId::Mouse,
        own,
        PointerAction::Press(OTHERS[0]),
    );
    send(
        &mut app,
        PointerId::Mouse,
        own,
        PointerAction::Release(OTHERS[0]),
    );
    assert!(changes(&app).is_empty());
    for _ in 0..2 {
        send(
            &mut app,
            PointerId::Mouse,
            own,
            PointerAction::Press(PRIMARY),
        );
        send(
            &mut app,
            PointerId::Mouse,
            own,
            PointerAction::Release(PRIMARY),
        );
        assert!(app.world().entity(own).contains::<ActivateOnPress>());
    }
    assert_eq!(changes(&app).len(), 2);
}

#[test]
fn space_toggles_a_focused_checkbox_unless_it_is_disabled() {
    let mut app = headless_app_with(|_| {});
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let checkbox = spawn_checkbox(&mut app);
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(checkbox, FocusCause::Navigated);
    press_key_on(&mut app, KeyCode::Space);
    assert!(checked(&app, checkbox));
    app.world_mut()
        .entity_mut(checkbox)
        .insert(InteractionDisabled);
    press_key_on(&mut app, KeyCode::Space);
    assert!(checked(&app, checkbox));
    assert_eq!(changes(&app), [true]);
}

#[test]
fn the_app_sets_the_state_without_a_value_change_and_the_box_follows() {
    let mut app = headless_app_with(|_| {});
    let checkbox = spawn_checkbox(&mut app);
    let refs = *app.world().get::<CheckboxRefs>(checkbox).unwrap();
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    let looks = |app: &App| {
        (
            background(app, refs.frame()),
            *app.world().get::<Visibility>(refs.mark()).unwrap(),
        )
    };
    let off = (colors.card_surface, Visibility::Hidden);
    assert_eq!(looks(&app), off);
    app.world_mut().entity_mut(checkbox).insert(Checked);
    app.update();
    let on = (colors.accent, Visibility::Inherited);
    assert_eq!(looks(&app), on);
    app.world_mut().entity_mut(checkbox).remove::<Checked>();
    app.update();
    assert_eq!(looks(&app), off);
    assert!(changes(&app).is_empty());
}

#[test]
fn inserting_a_checkbox_again_replaces_the_label_and_keeps_the_state_and_parts() {
    let mut app = headless_app_with(|_| {});
    let checkbox = spawn_checkbox(&mut app);
    let refs = *app.world().get::<CheckboxRefs>(checkbox).unwrap();
    app.world_mut()
        .entity_mut(checkbox)
        .insert(Checked)
        .insert(Checkbox::new("Show tracks"));
    app.update();
    assert!(checked(&app, checkbox));
    assert_eq!(app.world().get::<CheckboxRefs>(checkbox), Some(&refs));
    assert_eq!(
        app.world().get::<Text>(refs.label()).unwrap().0,
        "Show tracks"
    );
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(checkbox)
            .unwrap()
            .label(),
        Some("Show tracks")
    );
}

#[test]
fn two_inserts_of_a_checkbox_in_one_command_batch_build_one_set_of_parts() {
    let mut app = headless_app_with(|_| {});
    let checkbox = app.world_mut().spawn_empty().id();
    app.world_mut().commands().insert_batch([
        (checkbox, Checkbox::new("a")),
        (checkbox, Checkbox::new("b")),
    ]);
    app.update();
    assert_eq!(app.world().get::<Children>(checkbox).unwrap().len(), 2);
    let refs = *app.world().get::<CheckboxRefs>(checkbox).unwrap();
    assert_eq!(app.world().get::<Text>(refs.label()).unwrap().0, "b");
}

#[test]
fn a_checkbox_disabled_while_held_neither_stays_pressed_nor_toggles() {
    let mut app = headless_app_with(|_| {});
    let checkbox = spawn_checkbox(&mut app);
    for enabled_before_the_lift in [false, true] {
        press_with(&mut app, checkbox, PRIMARY, PointerId::Mouse);
        app.world_mut()
            .entity_mut(checkbox)
            .insert(InteractionDisabled);
        app.update();
        assert!(!app.world().entity(checkbox).contains::<Pressed>());
        if enabled_before_the_lift {
            app.world_mut()
                .entity_mut(checkbox)
                .remove::<InteractionDisabled>();
            app.update();
        }
        click_with(&mut app, checkbox, PRIMARY, PointerId::Mouse);
        release_with(&mut app, checkbox, PRIMARY, PointerId::Mouse);
        app.world_mut()
            .entity_mut(checkbox)
            .remove::<InteractionDisabled>();
        app.update();
        assert!(!app.world().entity(checkbox).contains::<Pressed>());
    }
    assert!(changes(&app).is_empty());
    click(&mut app, checkbox, PRIMARY, PointerId::Mouse);
    assert_eq!(changes(&app), [true], "the next click toggles");
}

fn spawn_toggles(app: &mut App) -> [Entity; 2] {
    let checkbox = spawn_checkbox(app);
    let switch = app.world_mut().spawn(Switch::new("a")).id();
    app.update();
    record(app, switch);
    [checkbox, switch]
}

#[test]
fn a_second_pointer_that_taps_a_held_checkbox_or_switch_changes_nothing() {
    let finger = PointerId::Touch(1);
    let second = PointerId::Touch(2);
    for (holder, other) in [
        (finger, second),
        (finger, PointerId::Mouse),
        (PointerId::Mouse, finger),
    ] {
        let mut app = wheel_app();
        for target in spawn_toggles(&mut app) {
            app.world_mut()
                .get_resource_mut::<Changes>()
                .unwrap()
                .0
                .clear();
            send(&mut app, holder, target, PointerAction::Press(PRIMARY));

            send(&mut app, other, target, PointerAction::Press(PRIMARY));
            send(&mut app, other, target, PointerAction::Release(PRIMARY));
            app.update();

            assert!(
                app.world().entity(target).contains::<Pressed>(),
                "{other:?}"
            );
            assert!(changes(&app).is_empty(), "{target}, {other:?}");
            send(&mut app, holder, target, PointerAction::Release(PRIMARY));
            app.update();
            assert_eq!(changes(&app), [true], "{target}, {other:?}");
        }
    }
}

#[test]
fn a_checkbox_or_switch_takes_another_pointer_once_the_press_that_held_it_is_over() {
    let mut app = wheel_app();
    for target in spawn_toggles(&mut app) {
        app.world_mut()
            .get_resource_mut::<Changes>()
            .unwrap()
            .0
            .clear();
        for pointer in [PointerId::Touch(1), PointerId::Touch(2)] {
            send(&mut app, pointer, target, PointerAction::Press(PRIMARY));
            send(&mut app, pointer, target, PointerAction::Release(PRIMARY));
            app.update();
        }
        assert_eq!(changes(&app), [true, false], "{target}");
    }
}

#[test]
fn a_press_that_was_lost_toggles_nothing_after_another_pointers_tap() {
    let finger = PointerId::Touch(1);
    let second = PointerId::Touch(2);
    for (holder, other) in [
        (finger, second),
        (finger, PointerId::Mouse),
        (PointerId::Mouse, finger),
    ] {
        let mut app = wheel_app();
        for target in spawn_toggles(&mut app) {
            app.world_mut()
                .get_resource_mut::<Changes>()
                .unwrap()
                .0
                .clear();
            send(&mut app, holder, target, PointerAction::Press(PRIMARY));
            app.world_mut()
                .entity_mut(target)
                .insert(InteractionDisabled);
            app.update();
            app.world_mut()
                .entity_mut(target)
                .remove::<InteractionDisabled>();
            app.update();

            send(&mut app, other, target, PointerAction::Press(PRIMARY));
            send(&mut app, other, target, PointerAction::Release(PRIMARY));
            send(&mut app, holder, target, PointerAction::Release(PRIMARY));
            app.update();

            assert_eq!(changes(&app), [true], "{target}, {other:?}");
            send(&mut app, holder, target, PointerAction::Press(PRIMARY));
            send(&mut app, holder, target, PointerAction::Release(PRIMARY));
            app.update();
            assert_eq!(changes(&app), [true, false], "{target}, {other:?}");
        }
    }
}

#[test]
fn a_press_taken_by_a_pan_or_a_long_press_toggles_nothing_after_another_pointers_tap() {
    let finger = PointerId::Touch(1);
    for pan in [true, false] {
        for other in [PointerId::Touch(2), PointerId::Mouse] {
            let mut app = if pan { wheel_app() } else { long_press_app() };
            for target in spawn_toggles(&mut app) {
                if pan {
                    let node = Node {
                        overflow: Overflow::scroll_y(),
                        ..default()
                    };
                    let area = app.world_mut().spawn((node, ScrollContents)).id();
                    lay_out(&mut app, area, Vec2::splat(100.0), Vec2::splat(400.0));
                    app.world_mut().entity_mut(target).insert(ChildOf(area));
                } else {
                    app.world_mut()
                        .entity_mut(target)
                        .insert(Tooltip::new("Tip"));
                }
                app.world_mut()
                    .get_resource_mut::<Changes>()
                    .unwrap()
                    .0
                    .clear();
                send(&mut app, finger, target, PointerAction::Press(PRIMARY));
                assert!(app.world().entity(target).contains::<Pressed>());
                if pan {
                    let to = Vec2::new(0.0, -20.0);
                    finger_moves(&mut app, &[target], Vec2::ZERO, to);
                } else {
                    hold_still(&mut app);
                }
                assert!(!app.world().entity(target).contains::<Pressed>());

                send(&mut app, other, target, PointerAction::Press(PRIMARY));
                send(&mut app, other, target, PointerAction::Release(PRIMARY));
                assert_eq!(changes(&app), [true], "{target}, pan: {pan}, {other:?}");
                send(&mut app, finger, target, PointerAction::Release(PRIMARY));
                app.update();

                assert_eq!(changes(&app), [true], "{target}, pan: {pan}, {other:?}");
            }
        }
    }
}

#[test]
fn a_lost_press_toggles_nothing_when_it_lifts_in_the_frame_of_another_pointers_press() {
    let mut app = wheel_app();
    let checkbox = spawn_checkbox(&mut app);
    let finger = PointerId::Touch(1);
    send(&mut app, finger, checkbox, PointerAction::Press(PRIMARY));
    app.world_mut()
        .entity_mut(checkbox)
        .insert(InteractionDisabled);
    app.update();
    app.world_mut()
        .entity_mut(checkbox)
        .remove::<InteractionDisabled>();
    move_hover(&mut app, PointerId::Mouse, &[checkbox]);
    app.update();

    let mut location = pointer_location();
    location.position = Vec2::ZERO;
    for (pointer, action) in [
        (PointerId::Mouse, PointerAction::Press(PRIMARY)),
        (finger, PointerAction::Release(PRIMARY)),
    ] {
        app.world_mut()
            .write_message(PointerInput::new(pointer, location.clone(), action));
    }
    app.update();
    assert!(changes(&app).is_empty());
    send(
        &mut app,
        PointerId::Mouse,
        checkbox,
        PointerAction::Release(PRIMARY),
    );
    app.update();
    assert_eq!(changes(&app), [true]);
}

#[test]
fn a_lost_press_toggles_nothing_after_another_pointers_secondary_click() {
    let mut app = wheel_app();
    let checkbox = spawn_checkbox(&mut app);
    let finger = PointerId::Touch(1);
    send(&mut app, finger, checkbox, PointerAction::Press(PRIMARY));
    app.world_mut()
        .entity_mut(checkbox)
        .insert(InteractionDisabled);
    app.update();
    app.world_mut()
        .entity_mut(checkbox)
        .remove::<InteractionDisabled>();
    app.update();

    for button in OTHERS {
        let press = PointerAction::Press(button);
        send(&mut app, PointerId::Mouse, checkbox, press);
        let release = PointerAction::Release(button);
        send(&mut app, PointerId::Mouse, checkbox, release);
    }
    send(&mut app, finger, checkbox, PointerAction::Release(PRIMARY));
    app.update();
    assert!(changes(&app).is_empty());
    click(&mut app, checkbox, PRIMARY, PointerId::Mouse);
    assert_eq!(changes(&app), [true], "the next click toggles");
}
