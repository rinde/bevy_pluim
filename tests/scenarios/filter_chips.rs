//! Scenario tests of `FilterChips`.

use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use bevy_pluim::filter_chips::{Chip, ChipView, FilterChips};
use bevy_pluim::select::{Item, Selection};

use crate::common::{spawn_camera_and_root, widgets_app};

fn chip_lines(width: f32) -> usize {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let wrapper = app
        .world_mut()
        .spawn((
            Node {
                width: px(width),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let chips = app
        .world_mut()
        .spawn((
            FilterChips,
            Selection::builder().one().build_with_items(
                [
                    Chip::with_count("All", 4),
                    Chip::with_count("Running", 2),
                    Chip::with_count("At stop", 1),
                    Chip::with_count("Problems", 1),
                ]
                .map(|data| Item { data }),
            ),
            ChildOf(wrapper),
        ))
        .id();
    for _ in 0..6 {
        app.update();
    }
    let children = app.world().entity(chips).get::<Children>().unwrap();
    let mut lines = children
        .iter()
        .filter(|c| app.world().entity(*c).contains::<ChipView>())
        .map(|c| {
            app.world()
                .get::<UiGlobalTransform>(c)
                .unwrap()
                .translation
                .y
                .round() as i32
        })
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 4, "four chips");
    lines.sort_unstable();
    lines.dedup();
    lines.len()
}

#[test]
fn filter_chips_wrap_onto_more_lines_in_a_narrower_row() {
    assert_eq!(
        chip_lines(2000.0),
        1,
        "a wide row holds the chips on one line"
    );
    assert!(
        chip_lines(100.0) > 1,
        "a row narrower than the chips wraps them"
    );
}
