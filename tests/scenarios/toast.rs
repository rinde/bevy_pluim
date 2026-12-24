//! Scenario tests of `Toast`.

use bevy::prelude::*;
use bevy_pluim::toast::{Toast, ToastStack};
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
