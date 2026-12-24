//! Scenario tests of `Label`.

use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_pluim::label::Label;

use crate::common::{spawn_camera_and_root, widgets_app};
use crate::{accessibility_node, named, text_widgets_app};

#[test]
fn a_label_lies_where_its_parents_align_items_puts_it() {
    for flex_direction in [FlexDirection::Row, FlexDirection::Column] {
        for align_items in [
            AlignItems::FlexStart,
            AlignItems::Center,
            AlignItems::FlexEnd,
            AlignItems::Stretch,
        ] {
            let mut app = widgets_app();
            let world = app.world_mut();
            let root = spawn_camera_and_root(world);
            let parent = world
                .spawn((
                    Node {
                        width: Val::Px(300.0),
                        height: Val::Px(300.0),
                        flex_direction,
                        align_items,
                        ..default()
                    },
                    ChildOf(root),
                ))
                .id();
            let label = world.spawn((Label::regular("Row"), ChildOf(parent))).id();
            for _ in 0..4 {
                app.update();
            }

            // Start and end of the node along the parent's cross axis.
            let span = |entity| {
                let node = app.world().get::<ComputedNode>(entity).unwrap();
                let center = app
                    .world()
                    .get::<UiGlobalTransform>(entity)
                    .unwrap()
                    .translation;
                let (center, size) = match flex_direction {
                    FlexDirection::Row => (center.y, node.size().y),
                    _ => (center.x, node.size().x),
                };
                (center - size / 2.0, center + size / 2.0)
            };
            let (start, end) = span(parent);
            let (label_start, label_end) = span(label);
            let near = |a: f32, b: f32| (a - b).abs() <= 1.0;
            let placed = match align_items {
                AlignItems::FlexStart => near(label_start, start) && label_end < end,
                AlignItems::FlexEnd => near(label_end, end) && label_start > start,
                AlignItems::Center => {
                    near(label_start - start, end - label_end) && label_start > start
                }
                _ => near(label_start, start) && near(label_end, end),
            };
            assert!(
                placed,
                "{flex_direction:?} {align_items:?}: {label_start}..{label_end} in {start}..{end}"
            );
        }
    }
}

#[test]
fn a_label_is_a_label_with_its_text_as_value_that_follows_a_new_label() {
    let mut app = text_widgets_app();
    let node = accessibility_node(&mut app, "title");
    assert_eq!(format!("{:?}", node.role()), "Label");
    assert_eq!(node.value(), Some("Trains"));

    let entity = named(&mut app, "title");
    app.world_mut()
        .entity_mut(entity)
        .insert(Label::title("Stops"));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(accessibility_node(&mut app, "title").value(), Some("Stops"));
}
