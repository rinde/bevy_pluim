//! Scenario tests of `Toast`.

use bevy::prelude::*;
use bevy::text::TextLayoutInfo;
use bevy_pluim::push_button::PushButtonRefs;
use bevy_pluim::theme::Theme;
use bevy_pluim::toast::{Toast, ToastRefs, ToastStack, ToastTone};
use bevy_stagecraft::{Registry, load_ron_file};

use crate::common::{spawn_camera_and_root, widgets_app};
use crate::{accessibility_node, laid_out, named};

#[test]
fn the_toast_scenario_passes_when_frames_are_shorter_than_a_sixtieth_of_a_second() {
    // Real-window frames can be shorter than 1/60 s, so wait on time, not a frame count.
    let registry = Registry::default();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/ron/toast_shows_stacks_and_goes.ron"
    );
    let scenario = load_ron_file(path, &registry).unwrap();
    let mut app = widgets_app();
    registry.install(app.world_mut());
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_micros(4_167),
    ));
    let report = scenario.run_in(&mut app);
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn a_toast_is_a_live_status_that_ignores_the_pointer_and_stacks_newest_last() {
    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    world.spawn((Toast::new("First"), Name::new("first"), ChildOf(root)));
    world.spawn((Toast::new("Second"), Name::new("second"), ChildOf(root)));
    for _ in 0..4 {
        app.update();
    }
    let node = accessibility_node(&mut app, "first");
    assert_eq!(format!("{:?}", node.role()), "Status");
    assert_eq!(node.label(), Some("First"));
    assert_eq!(format!("{:?}", node.live()), "Some(Polite)");

    let first = named(&mut app, "first");
    let second = named(&mut app, "second");
    let stack = app
        .world_mut()
        .query_filtered::<Entity, With<ToastStack>>()
        .single(app.world())
        .unwrap();
    let children: Vec<Entity> = app.world().get::<Children>(stack).unwrap().to_vec();
    assert_eq!(children, [first, second]);
    let pickable = app.world().get::<Pickable>(first).unwrap();
    assert!(!pickable.should_block_lower && !pickable.is_hoverable);
}

#[test]
fn a_toast_stack_the_app_anchors_on_the_right_stays_there() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let stacks = [px(300.0), Val::Auto].map(|width| {
        let stack = app
            .world_mut()
            .spawn((
                ToastStack,
                Node {
                    position_type: PositionType::Absolute,
                    right: px(16.0),
                    width,
                    ..default()
                },
                ChildOf(root),
            ))
            .id();
        let toast = app
            .world_mut()
            .spawn((
                Node {
                    width: px(50.0),
                    height: px(20.0),
                    ..default()
                },
                ChildOf(stack),
            ))
            .id();
        (stack, toast)
    });
    for _ in 0..3 {
        app.update();
    }

    let edge = laid_out(&app, root).max.x - 16.0;
    for (stack, _) in stacks {
        let right = laid_out(&app, stack).max.x;
        assert!(
            (right - edge).abs() < 0.5,
            "stack ends at {right}, not {edge}"
        );
    }
    // A stack as wide as its toasts ends where they do.
    let right = laid_out(&app, stacks[1].1).max.x;
    assert!(
        (right - edge).abs() < 0.5,
        "toast ends at {right}, not {edge}"
    );
}

#[test]
fn a_long_word_wraps_inside_the_toast_with_and_without_icon_and_buttons() {
    let plain = Toast::new("x".repeat(120));
    let toned = plain.clone().with_tone(ToastTone::Problem);
    let answerable = toned.clone().with_action("Undo").dismissible();
    for toast in [plain, toned, answerable] {
        let mut app = widgets_app();
        let root = spawn_camera_and_root(app.world_mut());
        let toast = app.world_mut().spawn((toast, ChildOf(root))).id();
        for _ in 0..4 {
            app.update();
        }
        let refs = *app.world().get::<ToastRefs>(toast).unwrap();
        let bounds = laid_out(&app, toast);
        assert!(bounds.width() <= 480.5, "toast is {} wide", bounds.width());
        let parts = [refs.icon(), Some(refs.text()), refs.action(), refs.close()];
        for part in parts.into_iter().flatten() {
            let part = laid_out(&app, part);
            assert!(
                part.min.x >= bounds.min.x && part.max.x <= bounds.max.x,
                "{part:?} leaves {bounds:?}"
            );
        }
        let glyphs = app.world().get::<TextLayoutInfo>(refs.text()).unwrap();
        let text = laid_out(&app, refs.text());
        assert!(
            !glyphs.glyphs.is_empty() && glyphs.size.x <= text.width() + 0.5,
            "glyphs {} wide in a node of {}",
            glyphs.size.x,
            text.width()
        );
        if let Some(close) = refs.close() {
            assert_eq!(laid_out(&app, close).size(), Vec2::splat(30.0));
        }
    }
}

const LONG_MESSAGE: &str = "Could not save the file because the disk is full. \
    Could not save the file because the disk is full. \
    Could not save the file because the disk is full. \
    Could not save the file because the disk is full. ";

fn answerable_toast(message: &str, label: &str) -> (App, Entity) {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let toast = Toast::new(message)
        .with_tone(ToastTone::Problem)
        .with_action(label)
        .dismissible();
    let toast = app.world_mut().spawn((toast, ChildOf(root))).id();
    for _ in 0..4 {
        app.update();
    }
    (app, toast)
}

/// The size of the action button, once its label is found inside it.
fn action_holding_its_label(app: &App, toast: Entity) -> Vec2 {
    let refs = *app.world().get::<ToastRefs>(toast).unwrap();
    let action = refs.action().unwrap();
    let label = app.world().get::<PushButtonRefs>(action).unwrap().label();
    let button = laid_out(app, action);
    let text = laid_out(app, label);
    let glyphs = app.world().get::<TextLayoutInfo>(label).unwrap().size;
    assert!(
        button.contains(text.min) && button.contains(text.max),
        "label {text:?} leaves {button:?}"
    );
    assert!(
        glyphs.x <= button.width() && glyphs.y <= button.height(),
        "glyphs of {glyphs} leave {button:?}"
    );
    button.size()
}

#[test]
fn a_long_message_does_not_squeeze_the_action_button() {
    let [short, long] = ["Saved", LONG_MESSAGE].map(|message| {
        let (app, toast) = answerable_toast(message, "Open containing folder");
        action_holding_its_label(&app, toast)
    });
    assert_eq!(long, short);
}

#[test]
fn a_long_action_label_wraps_in_its_button_and_leaves_the_message_room() {
    let labels = [
        "Show the saved file in its containing folder now",
        "Show the saved file in its containing folder now and select it in the list",
    ];
    for label in labels {
        for message in ["Saved", LONG_MESSAGE] {
            let (mut app, toast) = answerable_toast(message, label);
            // A restyle sets the button's height again.
            app.world_mut()
                .get_resource_mut::<Theme>()
                .unwrap()
                .set_changed();
            app.update();
            app.update();
            action_holding_its_label(&app, toast);
            let refs = *app.world().get::<ToastRefs>(toast).unwrap();
            let bounds = laid_out(&app, toast);
            let text = laid_out(&app, refs.text());
            assert!(
                bounds.height() <= 260.0,
                "toast is {} tall",
                bounds.height()
            );
            if message == LONG_MESSAGE {
                assert!(text.width() >= 150.0, "message is {} wide", text.width());
            } else {
                assert!(text.height() < 30.0, "message is {} tall", text.height());
            }
            let close = laid_out(&app, refs.close().unwrap());
            assert!(bounds.contains(close.min) && bounds.contains(close.max));
        }
    }
}

#[test]
fn a_long_word_as_action_label_breaks_inside_its_button() {
    for message in ["Saved", LONG_MESSAGE] {
        let (mut app, toast) = answerable_toast(message, &"x".repeat(60));
        let size = action_holding_its_label(&app, toast);
        assert!(size.x <= 200.5, "button is {} wide", size.x);

        // A replaced label breaks too.
        app.world_mut().entity_mut(toast).insert(
            Toast::new(message)
                .with_action("y".repeat(80))
                .dismissible(),
        );
        for _ in 0..4 {
            app.update();
        }
        let size = action_holding_its_label(&app, toast);
        assert!(size.x <= 200.5, "button is {} wide", size.x);

        // So does one in a new font.
        app.world_mut()
            .get_resource_mut::<Theme>()
            .unwrap()
            .font_size_small *= 1.5;
        for _ in 0..4 {
            app.update();
        }
        action_holding_its_label(&app, toast);
    }
}

#[test]
fn a_short_action_label_stays_on_one_line_in_a_narrow_parent() {
    for parent_width in [120.0, 160.0, 200.0, 240.0] {
        for label in ["Undo", "Reconfigure"] {
            for message in ["Saved", LONG_MESSAGE] {
                let mut app = widgets_app();
                let root = spawn_camera_and_root(app.world_mut());
                let node = Node {
                    width: px(parent_width),
                    height: px(400),
                    ..default()
                };
                let parent = app.world_mut().spawn((node, ChildOf(root))).id();
                let toast = Toast::new(message)
                    .with_tone(ToastTone::Problem)
                    .with_action(label)
                    .dismissible();
                let toast = app.world_mut().spawn((toast, ChildOf(parent))).id();
                for _ in 0..4 {
                    app.update();
                }
                let refs = *app.world().get::<ToastRefs>(toast).unwrap();
                let button = refs.action().unwrap();
                let text = app.world().get::<PushButtonRefs>(button).unwrap().label();
                let height = laid_out(&app, text).height();
                assert!(
                    height < 20.0,
                    "{label} is {height} tall in {parent_width} beside {message}"
                );
                action_holding_its_label(&app, toast);
            }
        }
    }
}

#[test]
fn a_toast_is_no_wider_than_a_narrow_parent_and_wraps_its_message() {
    let words = "a long message of ordinary words ".repeat(8);
    let answerable = |text: &str| {
        Toast::new(text)
            .with_tone(ToastTone::Problem)
            .with_action("Undo")
            .dismissible()
    };
    let toasts = [
        Toast::new(words.trim_end()),
        answerable(words.trim_end()),
        answerable(&"x".repeat(120)),
        answerable(words.trim_end())
            .with_action("Show the saved file in its containing folder now"),
    ];
    for (parent_width, width) in [(320.0, 320.0), (800.0, 480.0)] {
        for toast in &toasts {
            for anchored_right in [false, true] {
                let mut app = widgets_app();
                let root = spawn_camera_and_root(app.world_mut());
                let node = Node {
                    width: px(parent_width),
                    height: px(400),
                    ..default()
                };
                let parent = app.world_mut().spawn((node, ChildOf(root))).id();
                if anchored_right {
                    let node = Node {
                        right: px(0),
                        ..default()
                    };
                    app.world_mut().spawn((ToastStack, node, ChildOf(parent)));
                }
                let toast = app.world_mut().spawn((toast.clone(), ChildOf(parent))).id();
                for _ in 0..4 {
                    app.update();
                }
                let refs = *app.world().get::<ToastRefs>(toast).unwrap();
                let outer = laid_out(&app, parent);
                let bounds = laid_out(&app, toast);
                assert!(
                    (bounds.width() - width).abs() < 0.5
                        && bounds.min.x >= outer.min.x - 0.5
                        && bounds.max.x <= outer.max.x + 0.5,
                    "{bounds:?} in {outer:?}"
                );
                let parts = [refs.icon(), Some(refs.text()), refs.action(), refs.close()];
                for part in parts.into_iter().flatten() {
                    let part = laid_out(&app, part);
                    assert!(
                        part.min.x >= bounds.min.x && part.max.x <= bounds.max.x,
                        "{part:?} leaves {bounds:?}"
                    );
                }
                let text = laid_out(&app, refs.text());
                let glyphs = app.world().get::<TextLayoutInfo>(refs.text()).unwrap();
                assert!(
                    text.min.x + glyphs.size.x <= bounds.max.x && text.height() > 30.0,
                    "glyphs {} in {text:?}",
                    glyphs.size
                );
                if let Some(close) = refs.close() {
                    assert_eq!(laid_out(&app, close).size(), Vec2::splat(30.0));
                }
            }
        }
    }
}

#[test]
fn a_long_action_goes_below_the_message_in_a_narrow_parent() {
    let label = "Show the saved file in its containing folder now";
    let cases = [
        ("Saved", ToastTone::Problem, true),
        (LONG_MESSAGE, ToastTone::Problem, true),
        (LONG_MESSAGE, ToastTone::Neutral, false),
    ];
    for (message, tone, dismissible) in cases {
        let mut app = widgets_app();
        let root = spawn_camera_and_root(app.world_mut());
        let node = Node {
            width: px(800),
            height: px(600),
            ..default()
        };
        let parent = app.world_mut().spawn((node, ChildOf(root))).id();
        let mut toast = Toast::new(message).with_tone(tone).with_action(label);
        toast.dismissible = dismissible;
        let toast = app.world_mut().spawn((toast, ChildOf(parent))).id();
        // Narrow, narrower, and wide again.
        for (width, below) in [(800.0, false), (320.0, true), (200.0, true), (800.0, false)] {
            app.world_mut().get_mut::<Node>(parent).unwrap().width = px(width);
            for _ in 0..6 {
                app.update();
            }
            let refs = *app.world().get::<ToastRefs>(toast).unwrap();
            let outer = laid_out(&app, parent);
            let bounds = laid_out(&app, toast);
            let text = laid_out(&app, refs.text());
            let action = laid_out(&app, refs.action().unwrap());
            let close = refs.close().map(|close| laid_out(&app, close));
            assert!(
                bounds.min.x >= outer.min.x - 0.5 && bounds.max.x <= outer.max.x + 0.5,
                "{bounds:?} in {outer:?}"
            );
            for part in [Some(text), Some(action), close].into_iter().flatten() {
                assert!(
                    bounds.contains(part.min) && bounds.contains(part.max),
                    "{part:?} leaves {bounds:?}"
                );
            }
            assert_eq!(
                action.min.y >= text.max.y,
                below,
                "action {action:?}, message {text:?} at {width}"
            );
            if let Some(close) = close {
                assert!(
                    close.min.x >= text.max.x && (!below || close.max.y <= action.min.y),
                    "{close:?} beside {text:?} and {action:?}"
                );
            }
            if message == LONG_MESSAGE {
                let least = if width < 300.0 { 90.0 } else { 150.0 };
                assert!(text.width() >= least, "message is {} wide", text.width());
            }
            action_holding_its_label(&app, toast);
        }
    }
}

#[test]
fn a_short_action_stays_beside_the_message_at_320() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let node = Node {
        width: px(320),
        height: px(400),
        ..default()
    };
    let parent = app.world_mut().spawn((node, ChildOf(root))).id();
    let toast = Toast::new(LONG_MESSAGE)
        .with_tone(ToastTone::Problem)
        .with_action("Undo")
        .dismissible();
    let toast = app.world_mut().spawn((toast, ChildOf(parent))).id();
    for _ in 0..6 {
        app.update();
    }
    let refs = *app.world().get::<ToastRefs>(toast).unwrap();
    let text = laid_out(&app, refs.text());
    let action = laid_out(&app, refs.action().unwrap());
    assert!(action.min.x >= text.max.x, "{action:?} below {text:?}");
}
