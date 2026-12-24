//! Scenario tests of `Panel`.

use bevy::prelude::*;
use bevy::ui::ComputedNode;
use bevy_pluim::combo::Combo;
use bevy_pluim::numeric_stepper::{NumericStepper, Value};
use bevy_pluim::panel::{Panel, PanelRefs};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::select::{Item, Selection};
use bevy_pluim::slider::Slider;

use crate::common::{spawn_camera_and_root, widgets_app};

fn panel_body_height(rows: usize) -> (f32, f32) {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let panel = app
        .world_mut()
        .spawn((
            Panel::new("Trains").with_max_body_height(200.0).unwrap(),
            ChildOf(root),
        ))
        .id();
    let refs = *app.world().get::<PanelRefs>(panel).unwrap();
    for _ in 0..rows {
        app.world_mut().spawn((
            Node {
                height: px(50),
                width: px(100),
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(refs.body()),
        ));
    }
    for _ in 0..6 {
        app.update();
    }
    let height = |e: Entity| {
        let computed = app.world().get::<ComputedNode>(e).unwrap();
        computed.size().y * computed.inverse_scale_factor()
    };
    let overflow = {
        let contents = *app
            .world()
            .get::<Children>(refs.scroll_area())
            .unwrap()
            .first()
            .unwrap();
        let computed = app.world().get::<ComputedNode>(contents).unwrap();
        (computed.content_size().y - computed.size().y) * computed.inverse_scale_factor()
    };
    (height(refs.scroll_area()), overflow)
}

#[test]
fn a_panel_body_grows_with_its_content_up_to_its_maximum_and_then_scrolls() {
    let (short, short_overflow) = panel_body_height(2);
    // Content 100 plus 3 px of scroll-content padding per side for focus rings.
    assert!((short - 106.0).abs() < 1.5, "grows to its content: {short}");
    assert!(short_overflow < 1.0, "nothing to scroll: {short_overflow}");

    let (tall, tall_overflow) = panel_body_height(10);
    assert!((tall - 200.0).abs() < 1.5, "stops at the maximum: {tall}");
    assert!(
        (tall_overflow - 306.0).abs() < 1.5,
        "the rest scrolls: {tall_overflow}"
    );
}

#[test]
fn a_panel_body_with_control_groups_scrolls_past_its_maximum_height() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let panel = app
        .world_mut()
        .spawn((
            Panel::new("Controls").with_max_body_height(100.0).unwrap(),
            ChildOf(root),
        ))
        .id();
    let body = app.world().get::<PanelRefs>(panel).unwrap().body();
    for index in 0..12 {
        let group = app
            .world_mut()
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    flex_shrink: 0.0,
                    ..default()
                },
                ChildOf(body),
            ))
            .id();
        let row = app
            .world_mut()
            .spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    ..default()
                },
                ChildOf(group),
            ))
            .id();
        app.world_mut().spawn((
            PushButton::from_label(format!("Action {}", index + 1)),
            ChildOf(row),
        ));
        app.world_mut().spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["Red", "White", "Blue", "Yellow"].map(Item::new)),
            ChildOf(row),
        ));
        app.world_mut()
            .spawn((Slider::new(0.5, 0.0, 1.0).unwrap(), ChildOf(group)));
        app.world_mut().spawn((
            NumericStepper::default(),
            Value::new_u8(index, 0, 20, 1).unwrap(),
            ChildOf(group),
        ));
    }
    for _ in 0..6 {
        app.update();
    }
    let refs = app.world().get::<PanelRefs>(panel).unwrap();
    let area = refs.scroll_area();
    let contents = *app.world().get::<Children>(area).unwrap().first().unwrap();
    let computed = app.world().get::<ComputedNode>(contents).unwrap();
    let overflow =
        (computed.content_size().y - computed.size().y) * computed.inverse_scale_factor();
    assert!(
        overflow > 1.0,
        "control panel should scroll, overflow is {overflow}"
    );
}
