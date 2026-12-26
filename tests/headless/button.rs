//! Which pointer buttons activate a headless button.

use crate::helpers::{
    Activations, background, click_with, headless_app, headless_app_with, hold, hover, item_views,
    move_hover, pointer_action, pointer_location, pointer_over_or_out, press, press_with,
    real_input, release_with, slide_off, slide_on, slide_over, spawn_palette, spawn_push_button,
    tap_beside, tap_in_one_frame, toggle_theme, wheel_app,
};
use bevy::picking::events::{Pointer, PointerDragEnd, PointerState};
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::{Activate, ActivateOnPress, Button, Checkbox, UiWidgetsPlugins};
use bevy_pluim::color_push_button::ColorPushButton;
use bevy_pluim::combo::Combo;
use bevy_pluim::icon_button::{IconButton, IconButtonSize};
use bevy_pluim::link::Link;
use bevy_pluim::list::{ItemView, List};
use bevy_pluim::menu::{Menu, MenuEntry, MenuEntryView};
use bevy_pluim::push_button::{NoDefaultHover, PushButton};
use bevy_pluim::select::{Item, Selection, SelectionValue};
use bevy_pluim::switch::Switch;
use bevy_pluim::theme::DEFAULT_LIGHT_THEME_COLORS;

const OTHERS: [PointerButton; 2] = [PointerButton::Secondary, PointerButton::Middle];

/// Bevy's picking emits `Click` before `Release`.
fn tap_with(app: &mut App, target: Entity, button: PointerButton, pointer: PointerId) {
    press_with(app, target, button, pointer);
    click_with(app, target, button, pointer);
    release_with(app, target, button, pointer);
}

fn activations(app: &App) -> u32 {
    app.world().get_resource::<Activations>().unwrap().0
}

/// A `PushButton` and an app's own headless button, with Bevy's observers added before or after.
fn buttons(widgets_first: bool) -> (App, [Entity; 2]) {
    let mut app = headless_app_with(|app| {
        if !widgets_first {
            app.add_plugins(UiWidgetsPlugins);
        }
    });
    let push = spawn_push_button(&mut app);
    let own = app
        .world_mut()
        .spawn((Node::default(), Button))
        .observe(|_: On<Activate>, mut activations: ResMut<Activations>| activations.0 += 1)
        .id();
    app.update();
    (app, [push, own])
}

#[test]
fn only_a_primary_click_or_a_tap_activates_a_button() {
    for widgets_first in [true, false] {
        let (mut app, targets) = buttons(widgets_first);
        for target in targets {
            for button in OTHERS {
                press_with(&mut app, target, button, PointerId::Mouse);
                assert!(!app.world().entity(target).contains::<Pressed>());
                click_with(&mut app, target, button, PointerId::Mouse);
                release_with(&mut app, target, button, PointerId::Mouse);
            }
        }
        assert_eq!(activations(&app), 0, "widgets first: {widgets_first}");
        for target in targets {
            tap_with(&mut app, target, PointerButton::Primary, PointerId::Mouse);
            tap_with(
                &mut app,
                target,
                PointerButton::Primary,
                PointerId::Touch(1),
            );
        }
        assert_eq!(activations(&app), 4, "widgets first: {widgets_first}");
    }
}

#[test]
fn a_secondary_press_does_not_show_a_push_button_pressed() {
    let mut app = wheel_app();
    let push = spawn_push_button(&mut app);
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    pointer_over_or_out(&mut app, push, true);
    hover(&mut app, &[(PointerId::Mouse, push)]);
    app.update();
    press_with(&mut app, push, PointerButton::Secondary, PointerId::Mouse);
    assert_ne!(background(&app, push), colors.pressed_background);
    assert_eq!(background(&app, push), colors.hovered_item);
}

/// The background and the label or icon color of a button.
fn look(app: &App, button: Entity) -> (Color, Vec<Color>) {
    let inks = app
        .world()
        .get::<Children>(button)
        .into_iter()
        .flatten()
        .filter_map(|&child| {
            let child = app.world().entity(child);
            child
                .get::<TextColor>()
                .map(|text| text.0)
                .or_else(|| child.get::<ImageNode>().map(|image| image.color))
        })
        .collect();
    (background(app, button), inks)
}

#[test]
fn a_button_whose_press_another_button_ends_looks_released_and_does_not_activate() {
    let mut app = headless_app();
    app.init_resource::<Activations>();
    let root = app.world_mut().spawn(Node::default()).id();
    let world = app.world_mut();
    let targets = [
        world.spawn(PushButton::from_label("Go")).id(),
        world
            .spawn(IconButton::new(
                Handle::default(),
                "Go",
                IconButtonSize::Regular,
            ))
            .id(),
        world.spawn(Link::new("Go")).id(),
        world.spawn(ColorPushButton::new(Color::BLACK)).id(),
    ];
    for target in targets {
        world
            .entity_mut(target)
            .insert(ChildOf(root))
            .observe(|_: On<Activate>, mut activations: ResMut<Activations>| activations.0 += 1);
    }
    app.update();
    app.update();

    for target in targets {
        for button in OTHERS {
            pointer_over_or_out(&mut app, target, true);
            app.update();
            let hovered = look(&app, target);
            press_with(&mut app, target, PointerButton::Primary, PointerId::Mouse);
            app.update();
            assert_ne!(look(&app, target), hovered, "{target}");

            press_with(&mut app, target, button, PointerId::Mouse);
            assert!(!app.world().entity(target).contains::<Pressed>());
            app.update();
            assert_eq!(look(&app, target), hovered, "{target}, {button:?}");
            release_with(&mut app, target, button, PointerId::Mouse);
            app.update();
            assert_eq!(look(&app, target), hovered, "{target}, {button:?}");

            click_with(&mut app, target, PointerButton::Primary, PointerId::Mouse);
            release_with(&mut app, target, PointerButton::Primary, PointerId::Mouse);
            assert_eq!(activations(&app), 0, "{target}, {button:?}");
        }
    }
}

#[test]
fn a_primary_press_while_another_button_is_held_does_not_look_pressed() {
    let mut app = wheel_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let world = app.world_mut();
    let targets = [
        world.spawn(PushButton::from_label("Go")).id(),
        world
            .spawn(IconButton::new(
                Handle::default(),
                "Go",
                IconButtonSize::Regular,
            ))
            .id(),
        world.spawn(Link::new("Go")).id(),
        world.spawn(ColorPushButton::new(Color::BLACK)).id(),
    ];
    for target in targets {
        world.entity_mut(target).insert(ChildOf(root));
    }
    app.update();
    app.update();

    for target in targets {
        for button in OTHERS {
            hover(&mut app, &[(PointerId::Mouse, target)]);
            pointer_over_or_out(&mut app, target, true);
            app.update();
            let hovered = look(&app, target);
            hold(&mut app, button, target);
            press_with(&mut app, target, button, PointerId::Mouse);
            press_with(&mut app, target, PointerButton::Primary, PointerId::Mouse);
            app.update();
            assert_eq!(look(&app, target), hovered, "{target}, {button:?}");

            app.world_mut()
                .get_resource_mut::<PointerState>()
                .unwrap()
                .clear(PointerId::Mouse);
            release_with(&mut app, target, button, PointerId::Mouse);
            release_with(&mut app, target, PointerButton::Primary, PointerId::Mouse);
            press_with(&mut app, target, PointerButton::Primary, PointerId::Mouse);
            app.update();
            assert_ne!(look(&app, target), hovered, "the next press shows");
            release_with(&mut app, target, PointerButton::Primary, PointerId::Mouse);
        }
    }
}

#[test]
fn a_second_button_clicked_while_the_primary_one_holds_a_button_activates_nothing() {
    let (mut app, [push, _]) = buttons(true);
    press_with(&mut app, push, PointerButton::Primary, PointerId::Mouse);
    tap_with(&mut app, push, PointerButton::Secondary, PointerId::Mouse);
    click_with(&mut app, push, PointerButton::Primary, PointerId::Mouse);
    release_with(&mut app, push, PointerButton::Primary, PointerId::Mouse);
    assert_eq!(activations(&app), 0);
    tap_with(&mut app, push, PointerButton::Primary, PointerId::Mouse);
    assert_eq!(activations(&app), 1, "the next click works");
}

#[test]
fn a_primary_click_while_another_button_holds_a_button_or_its_child_activates_nothing() {
    let (mut app, [_, own]) = buttons(true);
    let child = app.world_mut().spawn((Node::default(), ChildOf(own))).id();
    let grandchild = app
        .world_mut()
        .spawn((Node::default(), ChildOf(child)))
        .id();
    app.update();
    for held in [own, child, grandchild] {
        hold(&mut app, PointerButton::Secondary, held);
        press_with(&mut app, own, PointerButton::Primary, PointerId::Mouse);
        click_with(&mut app, held, PointerButton::Secondary, PointerId::Mouse);
        release_with(&mut app, held, PointerButton::Secondary, PointerId::Mouse);
        assert_eq!(activations(&app), 0, "held on {held}");
        app.world_mut()
            .get_resource_mut::<PointerState>()
            .unwrap()
            .clear(PointerId::Mouse);
    }
}

#[test]
fn a_secondary_press_on_a_disabled_button_leaves_a_later_pressed_alone() {
    let (mut app, [_, own]) = buttons(true);
    app.world_mut().entity_mut(own).insert(InteractionDisabled);
    press_with(&mut app, own, PointerButton::Secondary, PointerId::Mouse);
    app.world_mut()
        .entity_mut(own)
        .remove::<InteractionDisabled>()
        .insert(Pressed);
    app.update();
    assert!(app.world().entity(own).contains::<Pressed>());
}

#[test]
fn only_a_primary_press_or_a_finger_activates_a_button_that_activates_on_press() {
    let mut app = wheel_app();
    app.init_resource::<Activations>();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((Node::default(), Button, ActivateOnPress, ChildOf(root)))
        .observe(|_: On<Activate>, mut activations: ResMut<Activations>| activations.0 += 1)
        .id();
    app.update();
    let send = |app: &mut App, pointer, action| {
        real_input(app, pointer, button, Vec2::ZERO, action);
    };
    for other in OTHERS {
        send(&mut app, PointerId::Mouse, PointerAction::Press(other));
        assert!(!app.world().entity(button).contains::<Pressed>());
        // A primary press while another button is held activates nothing either.
        let primary = PointerButton::Primary;
        send(&mut app, PointerId::Mouse, PointerAction::Press(primary));
        send(&mut app, PointerId::Mouse, PointerAction::Release(primary));
        send(&mut app, PointerId::Mouse, PointerAction::Release(other));
        assert!(app.world().entity(button).contains::<ActivateOnPress>());
    }
    assert_eq!(activations(&app), 0);
    for (count, pointer) in [(1, PointerId::Mouse), (2, PointerId::Touch(1))] {
        let primary = PointerButton::Primary;
        send(&mut app, pointer, PointerAction::Press(primary));
        send(&mut app, pointer, PointerAction::Release(primary));
        assert_eq!(activations(&app), count);
    }
}

#[test]
fn a_button_disabled_while_held_lets_go_of_its_press() {
    let (mut app, targets) = buttons(true);
    let primary = PointerButton::Primary;
    for target in targets {
        for enabled_before_the_lift in [false, true] {
            press_with(&mut app, target, primary, PointerId::Mouse);
            app.world_mut()
                .entity_mut(target)
                .insert(InteractionDisabled);
            app.update();
            assert!(!app.world().entity(target).contains::<Pressed>());
            if enabled_before_the_lift {
                app.world_mut()
                    .entity_mut(target)
                    .remove::<InteractionDisabled>();
                app.update();
            }
            click_with(&mut app, target, primary, PointerId::Mouse);
            release_with(&mut app, target, primary, PointerId::Mouse);
            app.world_mut()
                .entity_mut(target)
                .remove::<InteractionDisabled>();
            app.update();
            assert!(!app.world().entity(target).contains::<Pressed>());
        }
    }
    assert_eq!(activations(&app), 0);
}

#[test]
fn a_mouse_that_arrives_on_a_button_held_by_a_finger_leaves_it_pressed() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let child = ChildOf(root);
    let world = app.world_mut();
    let icon = IconButton::new(Handle::default(), "Pause", IconButtonSize::Regular);
    let entry = Item {
        data: MenuEntry::new("Rename"),
    };
    let menu = world
        .spawn((
            Menu,
            Selection::builder().zero_or_one().build_with_items([entry]),
            child.clone(),
        ))
        .id();
    let mut targets = vec![
        world
            .spawn((PushButton::from_label("Go"), child.clone()))
            .id(),
        world.spawn((icon, child.clone())).id(),
        world
            .spawn((ColorPushButton::new(Color::BLACK), child.clone()))
            .id(),
        world.spawn((Link::new("More"), child)).id(),
    ];
    app.update();
    app.update();
    let entry = app
        .world()
        .get::<Children>(menu)
        .unwrap()
        .iter()
        .find(|&child| app.world().get::<MenuEntryView>(child).is_some())
        .unwrap();
    targets.push(entry);
    for target in targets {
        let rest = background(&app, target);
        press_with(
            &mut app,
            target,
            PointerButton::Primary,
            PointerId::Touch(1),
        );
        let held = background(&app, target);
        assert_ne!(held, rest, "{target}");

        pointer_over_or_out(&mut app, target, true);

        assert!(app.world().entity(target).contains::<Pressed>(), "{target}");
        assert_eq!(background(&app, target), held, "{target}");
    }
}

#[test]
fn the_end_of_a_drag_that_left_a_button_does_not_bring_its_hover_look_back() {
    let mut app = headless_app();
    let button = spawn_push_button(&mut app);
    let rest = background(&app, button);
    press(&mut app, button);
    pointer_over_or_out(&mut app, button, false);

    app.world_mut().trigger(PointerDragEnd {
        entity: button,
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        button: PointerButton::Primary,
        distance: Vec2::X * 100.0,
    });
    app.update();

    assert_eq!(background(&app, button), rest);
}

/// One of each widget with a held look of its own, on a `wheel_app`.
fn held_widgets() -> (App, Vec<Entity>) {
    let mut app = wheel_app();
    // Picking sends `Over` and `Out` only for a pointer with a location.
    let still = PointerAction::Move { delta: Vec2::ZERO };
    pointer_action(&mut app, PointerId::Mouse, Vec2::ZERO, still);
    let root = app.world_mut().spawn(Node::default()).id();
    let child = ChildOf(root);
    let world = app.world_mut();
    let icon = IconButton::new(Handle::default(), "Pause", IconButtonSize::Regular);
    let entry = Item {
        data: MenuEntry::new("Rename"),
    };
    let menu = world
        .spawn((
            Menu,
            Selection::builder().zero_or_one().build_with_items([entry]),
            child.clone(),
        ))
        .id();
    let mut targets = vec![
        world
            .spawn((PushButton::from_label("Go"), child.clone()))
            .id(),
        world.spawn((icon, child.clone())).id(),
        world
            .spawn((ColorPushButton::new(Color::BLACK), child.clone()))
            .id(),
        world.spawn((Link::new("More"), child)).id(),
    ];
    app.update();
    app.update();
    targets.push(
        app.world()
            .get::<Children>(menu)
            .unwrap()
            .iter()
            .find(|&child| app.world().get::<MenuEntryView>(child).is_some())
            .unwrap(),
    );
    (app, targets)
}

#[test]
fn a_finger_that_comes_or_goes_leaves_the_hover_look_of_a_resting_mouse() {
    let primary = PointerButton::Primary;
    let finger = PointerId::Touch(1);
    let (mut app, targets) = held_widgets();
    for target in targets {
        let rest = background(&app, target);
        hover(&mut app, &[(PointerId::Mouse, target)]);
        app.update();
        let hovered = background(&app, target);
        assert_ne!(hovered, rest, "{target}");

        slide_on(&mut app, finger, target);
        assert_eq!(background(&app, target), hovered, "arrived, {target}");
        slide_off(&mut app, finger);
        assert_eq!(background(&app, target), hovered, "left, {target}");

        for action in [
            PointerAction::Press(primary),
            PointerAction::Release(primary),
        ] {
            real_input(&mut app, finger, target, Vec2::ZERO, action);
        }
        assert_eq!(background(&app, target), hovered, "tapped, {target}");

        hover(&mut app, &[]);
        app.update();
        assert_eq!(background(&app, target), rest, "{target}");
    }
}

#[test]
fn a_second_pointer_that_leaves_a_held_button_leaves_it_pressed() {
    let primary = PointerButton::Primary;
    let finger = PointerId::Touch(1);
    for (holder, other) in [(PointerId::Mouse, finger), (finger, PointerId::Mouse)] {
        let (mut app, targets) = held_widgets();
        for target in targets {
            let rest = background(&app, target);
            real_input(
                &mut app,
                holder,
                target,
                Vec2::ZERO,
                PointerAction::Press(primary),
            );
            let held = background(&app, target);
            assert_ne!(held, rest, "{target}");
            slide_over(&mut app, other, target);
            assert!(app.world().entity(target).contains::<Pressed>(), "{target}");
            assert_eq!(background(&app, target), held, "{target}, {holder:?}");

            real_input(
                &mut app,
                holder,
                target,
                Vec2::ZERO,
                PointerAction::Release(primary),
            );
            hover(&mut app, &[]);
            app.update();
        }
    }
}

#[test]
fn a_button_whose_holder_slid_off_looks_at_rest_after_another_pointer_leaves() {
    let primary = PointerButton::Primary;
    let finger = PointerId::Touch(1);
    let (mut app, targets) = held_widgets();
    for target in targets {
        let rest = background(&app, target);
        real_input(
            &mut app,
            finger,
            target,
            Vec2::ZERO,
            PointerAction::Press(primary),
        );
        hover(&mut app, &[]);
        app.update();
        slide_over(&mut app, PointerId::Mouse, target);
        assert!(app.world().entity(target).contains::<Pressed>(), "{target}");
        assert_eq!(background(&app, target), rest, "{target}");

        real_input(
            &mut app,
            finger,
            target,
            Vec2::ZERO,
            PointerAction::Release(primary),
        );
        hover(&mut app, &[]);
        app.update();
    }
}

fn count_activations(app: &mut App, target: Entity) {
    app.init_resource::<Activations>();
    app.world_mut()
        .entity_mut(target)
        .observe(|_: On<Activate>, mut activations: ResMut<Activations>| activations.0 += 1);
}

#[test]
fn a_second_pointer_that_taps_a_held_button_changes_nothing() {
    let primary = PointerButton::Primary;
    let finger = PointerId::Touch(1);
    let second = PointerId::Touch(2);
    for (holder, other) in [(finger, second), (finger, PointerId::Mouse)] {
        let (mut app, targets) = held_widgets();
        for target in targets {
            count_activations(&mut app, target);
            app.world_mut().get_resource_mut::<Activations>().unwrap().0 = 0;
            real_input(
                &mut app,
                holder,
                target,
                Vec2::ZERO,
                PointerAction::Press(primary),
            );
            let held = background(&app, target);

            tap_beside(&mut app, target, other);

            assert!(app.world().entity(target).contains::<Pressed>(), "{target}");
            assert_eq!(background(&app, target), held, "{target}, {other:?}");
            assert_eq!(activations(&app), 0, "{target}, {other:?}");
            real_input(
                &mut app,
                holder,
                target,
                Vec2::ZERO,
                PointerAction::Release(primary),
            );
            assert_eq!(activations(&app), 1, "{target}, {other:?}");
            hover(&mut app, &[]);
            app.update();
        }
    }
}

#[test]
fn a_button_takes_another_pointer_once_the_press_that_held_it_is_over() {
    let primary = PointerButton::Primary;
    let finger = PointerId::Touch(1);
    let second = PointerId::Touch(2);
    let (mut app, targets) = held_widgets();
    for target in targets {
        count_activations(&mut app, target);
        app.world_mut().get_resource_mut::<Activations>().unwrap().0 = 0;
        // The release reaches no node, which leaves the button `Pressed`.
        real_input(
            &mut app,
            finger,
            target,
            Vec2::ZERO,
            PointerAction::Press(primary),
        );
        hover(&mut app, &[]);
        app.update();
        let release = PointerAction::Release(primary);
        pointer_action(&mut app, finger, Vec2::ZERO, release);

        for action in [
            PointerAction::Press(primary),
            PointerAction::Release(primary),
        ] {
            real_input(&mut app, second, target, Vec2::ZERO, action);
        }

        assert_eq!(activations(&app), 1, "{target}");
        assert!(
            !app.world().entity(target).contains::<Pressed>(),
            "{target}"
        );
        hover(&mut app, &[]);
        app.update();
    }
}

/// A button, a checkbox, a slider, a list row and a color swatch.
fn holdable_widgets(app: &mut App) -> Vec<(&'static str, Entity)> {
    let button = spawn_push_button(app);
    let checkbox = app.world_mut().spawn((Node::default(), Checkbox)).id();
    let slider = app
        .world_mut()
        .spawn((Node::default(), bevy::ui_widgets::Slider::default()))
        .id();
    let items = Selection::builder()
        .one()
        .build_with_items([Item::new("a"), Item::new("b")]);
    let selection = app.world_mut().spawn(items).id();
    let root = app.world_mut().spawn(Node::default()).id();
    let list = app
        .world_mut()
        .spawn((List, Selection::reference(selection), ChildOf(root)))
        .id();
    let (_, swatches, _) = spawn_palette(app, Selection::builder().one());
    app.update();
    app.update();
    let rows = item_views(app, list);
    let mut widgets = vec![
        ("button", button),
        ("checkbox", checkbox),
        ("slider", slider),
    ];
    widgets.extend([("row", rows[0]), ("swatch", swatches[0])]);
    widgets
}

fn is_pressed(app: &App, entity: Entity) -> bool {
    app.world().entity(entity).contains::<Pressed>()
}

fn send(app: &mut App, pointer: PointerId, over: Entity, action: PointerAction) {
    real_input(app, pointer, over, Vec2::ZERO, action);
}

#[test]
fn a_press_that_no_release_or_cancel_reaches_leaves_nothing_pressed() {
    let press = PointerAction::Press(PointerButton::Primary);
    let release = PointerAction::Release(PointerButton::Primary);
    let still = PointerAction::Move { delta: Vec2::ZERO };
    let finger = PointerId::Touch(1);
    for (pointer, end) in [(finger, PointerAction::Cancel), (PointerId::Mouse, release)] {
        let mut app = wheel_app();
        let beside = app.world_mut().spawn(Node::default()).id();
        for (name, widget) in holdable_widgets(&mut app) {
            send(&mut app, pointer, widget, still);
            send(&mut app, pointer, widget, press);
            assert!(is_pressed(&app, widget), "{name}");
            // As a scroll under a still pointer does: the hover changes and no drag starts.
            send(&mut app, pointer, beside, still);
            assert!(is_pressed(&app, widget), "{name} while held");
            send(&mut app, pointer, beside, end);
            assert!(!is_pressed(&app, widget), "{name}: {pointer:?}");
        }
    }
}

#[test]
fn a_press_and_a_lift_off_the_widget_in_one_frame_leave_nothing_pressed() {
    let mut app = wheel_app();
    for (id, (name, widget)) in (1..).zip(holdable_widgets(&mut app)) {
        let finger = PointerId::Touch(id);
        hover(&mut app, &[(finger, widget)]);
        // A new finger was over nothing the frame before, so this release reaches no node.
        for action in [
            PointerAction::Press(PointerButton::Primary),
            PointerAction::Release(PointerButton::Primary),
        ] {
            let input = PointerInput::new(finger, pointer_location(), action);
            app.world_mut().write_message(input);
        }
        app.update();
        assert!(!is_pressed(&app, widget), "{name}");
    }
}

/// [`held_widgets`] with a list row and a swatch.
fn held_widgets_rows_and_swatches() -> (App, Vec<Entity>) {
    let (mut app, mut targets) = held_widgets();
    for (name, widget) in holdable_widgets(&mut app) {
        if ["row", "swatch"].contains(&name) {
            // Not the first, which is selected and so hides the hover.
            let owner = app.world().get::<ChildOf>(widget).unwrap().parent();
            targets.push(item_views(&app, owner)[1]);
        }
    }
    (app, targets)
}

/// The background of `target`, and its border and its children's, which show a swatch's hover.
fn hover_look(app: &App, target: Entity) -> (Color, Vec<BorderColor>) {
    let children = app.world().get::<Children>(target).into_iter().flatten();
    let borders = std::iter::once(&target)
        .chain(children)
        .filter_map(|&node| app.world().get::<BorderColor>(node).copied())
        .collect();
    (background(app, target), borders)
}

#[test]
fn a_finger_that_lifts_off_a_widget_leaves_the_hover_look_of_a_mouse_that_arrived_on_it() {
    let primary = PointerButton::Primary;
    let (mouse, finger) = (PointerId::Mouse, PointerId::Touch(1));
    let away = Vec2::X * 50.0;
    let still = PointerAction::Move { delta: Vec2::ZERO };
    let (mut app, targets) = held_widgets_rows_and_swatches();
    for target in targets {
        hover(&mut app, &[(mouse, target)]);
        app.update();
        let hovering = hover_look(&app, target);
        hover(&mut app, &[]);
        app.update();

        let press = PointerAction::Press(primary);
        real_input(&mut app, finger, target, Vec2::ZERO, press);
        move_hover(&mut app, finger, &[]);
        pointer_action(&mut app, finger, away, PointerAction::Move { delta: away });
        real_input(&mut app, mouse, target, Vec2::ZERO, still);
        pointer_action(&mut app, finger, away, PointerAction::Release(primary));

        assert!(!is_pressed(&app, target), "{target}");
        assert_eq!(hover_look(&app, target), hovering, "{target}");
        hover(&mut app, &[]);
        app.update();
    }
}

#[test]
fn a_widget_whose_pressed_the_app_removes_under_a_finger_looks_at_rest() {
    let press = PointerAction::Press(PointerButton::Primary);
    let release = PointerAction::Release(PointerButton::Primary);
    let finger = PointerId::Touch(1);
    let (mut app, targets) = held_widgets_rows_and_swatches();
    for target in targets {
        let rest = hover_look(&app, target);
        send(&mut app, finger, target, press);
        assert_ne!(hover_look(&app, target), rest, "{target}");

        app.world_mut().entity_mut(target).remove::<Pressed>();
        app.update();

        assert_eq!(hover_look(&app, target), rest, "{target}");
        send(&mut app, finger, target, release);
        hover(&mut app, &[]);
        app.update();
    }
}

#[test]
fn a_tap_in_one_frame_leaves_the_look_at_rest() {
    let (mut app, targets) = held_widgets_rows_and_swatches();
    for (id, target) in (3..).zip(targets) {
        let finger = PointerId::Touch(id);
        let rest = hover_look(&app, target);
        hover(&mut app, &[(finger, target)]);
        tap_in_one_frame(&mut app, finger);
        hover(&mut app, &[]);
        app.update();
        assert_eq!(hover_look(&app, target), rest, "{target}");
    }
}

#[test]
fn a_mouse_that_arrives_and_clicks_in_one_frame_is_left_hovering() {
    let (mut app, targets) = held_widgets_rows_and_swatches();
    for target in targets {
        let rest = hover_look(&app, target);
        hover(&mut app, &[(PointerId::Mouse, target)]);
        app.update();
        let hovering = hover_look(&app, target);
        assert_ne!(hovering, rest, "{target}");
        hover(&mut app, &[]);
        app.update();

        hover(&mut app, &[(PointerId::Mouse, target)]);
        tap_in_one_frame(&mut app, PointerId::Mouse);
        app.update();

        assert!(!is_pressed(&app, target), "{target}");
        assert_eq!(hover_look(&app, target), hovering, "{target}");
        hover(&mut app, &[]);
        app.update();
    }
}

#[test]
fn a_press_still_held_elsewhere_stays_when_another_pointer_loses_its_own() {
    let press = PointerAction::Press(PointerButton::Primary);
    let cancel = PointerAction::Cancel;
    let (first, second) = (PointerId::Touch(1), PointerId::Touch(2));
    let mut app = wheel_app();
    let beside = app.world_mut().spawn(Node::default()).id();
    let outer = spawn_push_button(&mut app);
    // A held button takes no second press, but a button inside it does.
    let inner = app
        .world_mut()
        .spawn((Node::default(), Button, ChildOf(outer)))
        .id();
    app.update();

    send(&mut app, first, outer, press);
    send(&mut app, second, inner, press);
    assert!(is_pressed(&app, inner), "the second finger holds it");
    send(&mut app, second, beside, cancel);
    assert!(!is_pressed(&app, inner));
    assert!(is_pressed(&app, outer), "the first finger holds it");
    send(&mut app, first, beside, cancel);
    assert!(!is_pressed(&app, outer));
}

#[test]
fn a_button_inside_a_held_button_takes_another_pointer() {
    let primary = PointerButton::Primary;
    let finger = PointerId::Touch(1);
    let second = PointerId::Touch(2);
    let (mut app, targets) = held_widgets();
    let outer = targets[0];
    let inner = app
        .world_mut()
        .spawn((Node::default(), Button, ChildOf(outer)))
        .id();
    app.update();
    count_activations(&mut app, inner);
    real_input(
        &mut app,
        finger,
        outer,
        Vec2::ZERO,
        PointerAction::Press(primary),
    );

    for action in [
        PointerAction::Press(primary),
        PointerAction::Release(primary),
    ] {
        real_input(&mut app, second, inner, Vec2::ZERO, action);
    }

    assert_eq!(activations(&app), 1);
    assert!(app.world().entity(outer).contains::<Pressed>());
}

/// [`look`], with the border colors of the widget and its children.
fn look_and_borders(app: &App, widget: Entity) -> (Color, Vec<Color>, Vec<Option<BorderColor>>) {
    let children = app.world().get::<Children>(widget).into_iter().flatten();
    let borders = std::iter::once(&widget)
        .chain(children)
        .map(|&entity| app.world().get::<BorderColor>(entity).copied())
        .collect();
    let (background, inks) = look(app, widget);
    (background, inks, borders)
}

/// Presses `target` with the mouse, drags off it, changes the theme and back, and releases.
///
/// Returns the look after the theme changes, while still held.
fn restyle_while_held_off(
    app: &mut App,
    target: Entity,
) -> (Color, Vec<Color>, Vec<Option<BorderColor>>) {
    let primary = PointerButton::Primary;
    let away = Vec2::X * 50.0;
    let mouse = PointerId::Mouse;
    real_input(
        app,
        mouse,
        target,
        Vec2::ZERO,
        PointerAction::Press(primary),
    );
    move_hover(app, mouse, &[]);
    pointer_action(app, mouse, away, PointerAction::Move { delta: away });
    for _ in 0..2 {
        toggle_theme(app);
        app.update();
    }
    assert!(app.world().entity(target).contains::<Pressed>(), "{target}");
    let held = look_and_borders(app, target);
    pointer_action(app, mouse, away, PointerAction::Release(primary));
    app.update();
    assert!(
        !app.world().entity(target).contains::<Pressed>(),
        "{target}"
    );
    pointer_action(app, mouse, Vec2::ZERO, PointerAction::Move { delta: -away });
    held
}

#[test]
fn a_widget_restyled_while_held_off_it_looks_at_rest() {
    let (mut app, mut targets) = held_widgets();
    let (_, swatches, _) = spawn_palette(&mut app, Selection::builder().zero_or_one());
    let root = app.world_mut().spawn(Node::default()).id();
    let items = [Item {
        data: "a".to_string(),
    }];
    let list = app
        .world_mut()
        .spawn((
            List,
            Selection::builder().zero_or_one().build_with_items(items),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    targets.push(item_views(&app, list)[0]);
    targets.push(swatches[0]);

    for target in targets {
        let rest = look_and_borders(&app, target);
        let held = restyle_while_held_off(&mut app, target);
        assert_eq!(held, rest, "held {target}");
        assert_eq!(look_and_borders(&app, target), rest, "released {target}");
    }
}

#[test]
fn a_release_off_a_button_with_no_default_hover_keeps_its_owners_color() {
    let mut app = wheel_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let world = app.world_mut();
    let targets = [
        world
            .spawn((PushButton::from_label("Go"), NoDefaultHover, ChildOf(root)))
            .id(),
        world
            .spawn((
                ColorPushButton::new(Color::BLACK),
                NoDefaultHover,
                ChildOf(root),
            ))
            .id(),
    ];
    app.update();
    app.update();
    let owners = Color::srgb(1.0, 0.0, 1.0);
    for target in targets {
        let primary = PointerButton::Primary;
        app.world_mut()
            .entity_mut(target)
            .insert(BackgroundColor(owners));
        for action in [
            PointerAction::Press(primary),
            PointerAction::Release(primary),
        ] {
            real_input(&mut app, PointerId::Mouse, target, Vec2::ZERO, action);
        }
        assert_eq!(background(&app, target), owners, "{target}");
    }
}

#[test]
fn a_selection_change_leaves_a_row_or_swatch_held_off_it_at_rest() {
    let (mut app, targets) = held_widgets_rows_and_swatches();
    let away = Vec2::X * 50.0;
    let mouse = PointerId::Mouse;
    for target in targets {
        if app.world().get::<ItemView>(target).is_none() {
            continue;
        }
        let owner = app.world().get::<ChildOf>(target).unwrap().parent();
        let first = app.world().get::<ItemView>(item_views(&app, owner)[0]);
        let first = first.unwrap().item();
        let selection = app.world().get::<Selection>(owner).unwrap();
        let selection = selection.as_ref().copied().unwrap_or(owner);
        let rest = look_and_borders(&app, target);
        let primary = PointerButton::Primary;
        let press = PointerAction::Press(primary);
        real_input(&mut app, mouse, target, Vec2::ZERO, press);
        move_hover(&mut app, mouse, &[]);
        pointer_action(&mut app, mouse, away, PointerAction::Move { delta: away });
        for value in [None, Some(first)] {
            let value = Selection::Value(SelectionValue::ZeroOrOne(value));
            app.world_mut().entity_mut(selection).insert(value);
            app.update();
            app.update();
            assert_eq!(look_and_borders(&app, target), rest, "{target}");
        }
        pointer_action(&mut app, mouse, away, PointerAction::Release(primary));
        pointer_action(
            &mut app,
            mouse,
            Vec2::ZERO,
            PointerAction::Move { delta: -away },
        );
    }
}

// A finger hovers nothing, so the pressed look differs from the resting one on every widget.
#[test]
fn a_widget_restyled_while_held_on_it_keeps_its_pressed_look() {
    let (mut app, targets) = held_widgets_rows_and_swatches();
    let primary = PointerButton::Primary;
    for (id, target) in (3..).zip(targets) {
        let finger = PointerId::Touch(id);
        let rest = look_and_borders(&app, target);
        let press = PointerAction::Press(primary);
        real_input(&mut app, finger, target, Vec2::ZERO, press);
        let pressed = look_and_borders(&app, target);
        assert_ne!(pressed, rest, "{target}");

        for _ in 0..2 {
            toggle_theme(&mut app);
            app.update();
        }
        assert_eq!(look_and_borders(&app, target), pressed, "theme {target}");

        if app.world().get::<ItemView>(target).is_some() {
            let owner = app.world().get::<ChildOf>(target).unwrap().parent();
            let first = app.world().get::<ItemView>(item_views(&app, owner)[0]);
            let first = first.unwrap().item();
            let selection = app.world().get::<Selection>(owner).unwrap();
            let selection = selection.as_ref().copied().unwrap_or(owner);
            for value in [None, Some(first)] {
                let value = Selection::Value(SelectionValue::ZeroOrOne(value));
                app.world_mut().entity_mut(selection).insert(value);
                app.update();
                app.update();
                assert_eq!(look_and_borders(&app, target), pressed, "{target}");
            }
        }

        let release = PointerAction::Release(primary);
        real_input(&mut app, finger, target, Vec2::ZERO, release);
        hover(&mut app, &[]);
        app.update();
    }
}

#[test]
fn a_finger_that_lifts_off_a_button_under_a_mouse_leaves_it_hovered() {
    let (mut app, targets) = held_widgets();
    let primary = PointerButton::Primary;
    let still = PointerAction::Move { delta: Vec2::ZERO };
    let away = Vec2::X * 50.0;
    let mouse = PointerId::Mouse;
    // The push, icon and color push button.
    for (id, &target) in (3..).zip(&targets[..3]) {
        let finger = PointerId::Touch(id);
        real_input(&mut app, mouse, target, Vec2::ZERO, still);
        let hovered = look_and_borders(&app, target);
        move_hover(&mut app, mouse, &[]);
        pointer_action(&mut app, mouse, Vec2::ZERO, still);

        let press = PointerAction::Press(primary);
        real_input(&mut app, finger, target, Vec2::ZERO, press);
        move_hover(&mut app, finger, &[]);
        pointer_action(&mut app, finger, away, PointerAction::Move { delta: away });
        real_input(&mut app, mouse, target, Vec2::ZERO, still);
        assert!(app.world().entity(target).contains::<Pressed>(), "{target}");
        assert_ne!(look_and_borders(&app, target), hovered, "{target}");

        pointer_action(&mut app, finger, away, PointerAction::Release(primary));
        app.update();
        assert_eq!(look_and_borders(&app, target), hovered, "{target}");
        move_hover(&mut app, mouse, &[]);
        pointer_action(&mut app, mouse, Vec2::ZERO, still);
    }
}

/// A checkbox, a switch and a combo's button.
fn held_toggles_and_combo() -> (App, Vec<Entity>) {
    let mut app = wheel_app();
    let still = PointerAction::Move { delta: Vec2::ZERO };
    pointer_action(&mut app, PointerId::Mouse, Vec2::ZERO, still);
    let root = app.world_mut().spawn(Node::default()).id();
    let child = ChildOf(root);
    let items = [Item {
        data: "a".to_string(),
    }];
    let world = app.world_mut();
    let checkbox = world
        .spawn((bevy_pluim::checkbox::Checkbox::new("Sound"), child.clone()))
        .id();
    let switch = world.spawn((Switch::new("Wifi"), child.clone())).id();
    let combo = world
        .spawn((
            Combo,
            Selection::builder().zero_or_one().build_with_items(items),
            child,
        ))
        .id();
    app.update();
    app.update();
    let button = app.world().get::<Children>(combo).unwrap()[0];
    assert!(app.world().get::<Button>(button).is_some());
    (app, vec![checkbox, switch, button])
}

#[test]
fn a_toggle_or_combo_button_held_off_it_looks_at_rest_until_slid_back() {
    let (mut app, targets) = held_toggles_and_combo();
    let primary = PointerButton::Primary;
    for (id, target) in (3..).zip(targets) {
        for pointer in [PointerId::Mouse, PointerId::Touch(id)] {
            let rest = look_and_borders(&app, target);
            let press = PointerAction::Press(primary);
            real_input(&mut app, pointer, target, Vec2::ZERO, press);
            let pressed = look_and_borders(&app, target);
            assert_ne!(pressed, rest, "{target} {pointer:?}");

            let still = PointerAction::Move { delta: Vec2::ZERO };
            move_hover(&mut app, pointer, &[]);
            pointer_action(&mut app, pointer, Vec2::ZERO, still);
            app.update();
            assert_eq!(
                look_and_borders(&app, target),
                rest,
                "off {target} {pointer:?}"
            );
            for _ in 0..2 {
                toggle_theme(&mut app);
                app.update();
            }
            assert_eq!(
                look_and_borders(&app, target),
                rest,
                "theme {target} {pointer:?}"
            );

            real_input(&mut app, pointer, target, Vec2::ZERO, still);
            app.update();
            assert_eq!(
                look_and_borders(&app, target),
                pressed,
                "back {target} {pointer:?}"
            );

            move_hover(&mut app, pointer, &[]);
            pointer_action(&mut app, pointer, Vec2::ZERO, still);
            let release = PointerAction::Release(primary);
            pointer_action(&mut app, pointer, Vec2::ZERO, release);
            app.update();
            assert_eq!(
                look_and_borders(&app, target),
                rest,
                "released {target} {pointer:?}"
            );
        }
    }
}
