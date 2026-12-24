//! Scenario tests of `Callout`.

use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy::window::{PrimaryWindow, WindowResized};
use bevy_pluim::callout::{Callout, CalloutAt};

use crate::common::{spawn_camera_and_root, widgets_app};

#[test]
fn a_capped_callout_moves_above_once_it_fits_there() {
    fn resize(app: &mut App, window_height: f32) {
        let world = app.world_mut();
        let (window, mut primary) = world
            .query_filtered::<(Entity, &mut Window), With<PrimaryWindow>>()
            .single_mut(world)
            .unwrap();
        primary.resolution.set(800.0, window_height);
        world.write_message(WindowResized {
            window,
            width: 800.0,
            height: window_height,
        });
    }
    fn place(app: &mut App, callout: Entity, window_height: f32, point_y: f32) -> (f32, f32) {
        resize(app, window_height);
        app.world_mut().get_mut::<CalloutAt>(callout).unwrap().0 = Vec2::new(100.0, point_y);
        for _ in 0..8 {
            app.update();
        }
        let world = app.world();
        let computed = world.get::<ComputedNode>(callout).unwrap();
        let scale = computed.inverse_scale_factor();
        let height = computed.size().y * scale;
        let center = world
            .get::<UiGlobalTransform>(callout)
            .unwrap()
            .translation
            .y
            * scale;
        (center - height / 2.0, height)
    }
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let callout = app
        .world_mut()
        .spawn((Callout::new("a line\n".repeat(12)), ChildOf(root)))
        .id();
    let (_, full) = place(&mut app, callout, 2000.0, 20.0);
    let (_, capped) = place(&mut app, callout, full / 2.0, 20.0);
    assert!(capped < full - 40.0, "capped: {capped} of {full}");
    // Below has room for the capped height but not the whole one; above has room for it all.
    let point_y = full + 40.0;
    let (top, height) = place(&mut app, callout, point_y + full, point_y);
    assert!((height - full).abs() < 1.0, "whole: {height} of {full}");
    assert!(
        (top + height - (point_y - 16.0)).abs() < 1.0,
        "above: {top} + {height}, point {point_y}"
    );
}
