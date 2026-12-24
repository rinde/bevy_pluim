//! Scenario tests of `Tooltip`.

use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy::window::{PrimaryWindow, WindowResized};
use bevy_pluim::scroll_area::{ScrollArea, ScrollContents};
use bevy_pluim::tooltip::{Tooltip, TooltipPopup};
use bevy_stagecraft::{Registry, load_ron_file};

use crate::common::{spawn_camera_and_root, widgets_app};

#[test]
fn a_long_tooltip_wraps_and_stays_inside_the_window() {
    /// The popup's and its text's rectangles in an app `window` big, for a node at `node_at`.
    fn show(window: Vec2, node_at: Vec2, text: &str) -> (Rect, Rect) {
        let mut app = widgets_app();
        let world = app.world_mut();
        let (entity, mut primary) = world
            .query_filtered::<(Entity, &mut Window), With<PrimaryWindow>>()
            .single_mut(world)
            .unwrap();
        primary.resolution.set(window.x, window.y);
        world.write_message(WindowResized {
            window: entity,
            width: window.x,
            height: window.y,
        });
        world.spawn(Camera2d);
        // A short text first, so the long one replaces it in a showing popup.
        let node = world
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(node_at.x),
                    top: px(node_at.y),
                    width: px(20),
                    height: px(20),
                    ..default()
                },
                Tooltip::new("Tip"),
            ))
            .id();
        app.update();
        app.world_mut()
            .insert_resource(InputFocus::from_entity(node));
        app.world_mut().insert_resource(InputFocusVisible(true));
        for _ in 0..60 {
            app.update();
        }
        app.world_mut().entity_mut(node).insert(Tooltip::new(text));
        for _ in 0..8 {
            app.update();
        }
        let world = app.world_mut();
        let (popup, children) = world
            .query_filtered::<(Entity, &Children), With<TooltipPopup>>()
            .single(world)
            .unwrap();
        let text = children[0];
        let rect = |entity| {
            let computed = world.get::<ComputedNode>(entity).unwrap();
            let transform = world.get::<UiGlobalTransform>(entity).unwrap();
            let scale = computed.inverse_scale_factor();
            Rect::from_center_size(transform.translation * scale, computed.size() * scale)
        };
        (rect(popup), rect(text))
    }

    let words = "word ".repeat(42);
    let unbroken = "w".repeat(210);
    let normal = Vec2::new(1280.0, 720.0);
    let narrow = Vec2::new(200.0, 600.0);
    for text in [&words, &unbroken] {
        for (window, node_at, width) in [
            (normal, Vec2::new(600.0, 100.0), 320.0),
            (normal, Vec2::new(1250.0, 100.0), 320.0),
            (narrow, Vec2::new(90.0, 100.0), 188.0),
            (normal, Vec2::new(600.0, 690.0), 320.0),
        ] {
            let (popup, label) = show(window, node_at, text);
            let case = format!("{window} {node_at}: {popup:?} {label:?}");
            assert!((popup.width() - width).abs() < 1.0, "{case}");
            assert!(popup.height() > 3.0 * 16.0, "not wrapped, {case}");
            assert!(
                popup.min.x >= 5.5 && popup.max.x <= window.x - 5.5,
                "{case}"
            );
            assert!(
                popup.min.y >= 5.5 && popup.max.y <= window.y - 5.5,
                "{case}"
            );
            assert!(
                label.min.x >= popup.min.x && label.max.x <= popup.max.x,
                "text runs out, {case}"
            );
            if node_at.y + 20.0 + popup.height() > window.y {
                assert!(popup.max.y <= node_at.y, "not above the node, {case}");
            }
        }
    }
}

#[test]
fn the_tooltip_scenario_passes_when_frames_are_shorter_than_a_sixtieth_of_a_second() {
    // Real-window frames can be shorter than 1/60 s, so wait on time, not a frame count.
    let registry = Registry::default();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/ron/tooltip_shows_after_hover_and_hides_on_leave.ron"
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
fn a_focused_tooltip_hides_while_its_node_is_scrolled_out_of_view() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let sized = |height| Node {
        width: px(100),
        height: px(height),
        flex_shrink: 0.0,
        ..default()
    };
    app.world_mut().spawn((
        ChildOf(root),
        ScrollArea::bundle(
            move |contents| {
                contents.spawn((sized(20), Tooltip::new("Tip")));
                contents.spawn(sized(400));
            },
            true,
            false,
        ),
        sized(100),
    ));
    app.update();
    let world = app.world_mut();
    let node = world
        .query_filtered::<Entity, With<Tooltip>>()
        .single(world)
        .unwrap();
    let contents = world
        .query_filtered::<Entity, With<ScrollContents>>()
        .single(world)
        .unwrap();
    world.insert_resource(InputFocus::from_entity(node));
    world.insert_resource(InputFocusVisible(true));

    let mut visibility_at = |scroll: f32| {
        app.world_mut()
            .get_mut::<ScrollPosition>(contents)
            .unwrap()
            .y = scroll;
        for _ in 0..60 {
            app.update();
        }
        let world = app.world_mut();
        *world
            .query_filtered::<&Visibility, With<TooltipPopup>>()
            .single(world)
            .unwrap()
    };
    assert_eq!(visibility_at(0.0), Visibility::Inherited);
    assert_eq!(visibility_at(10.0), Visibility::Inherited, "partly in view");
    assert_eq!(visibility_at(200.0), Visibility::Hidden, "scrolled away");
    assert_eq!(visibility_at(0.0), Visibility::Inherited, "scrolled back");
}
