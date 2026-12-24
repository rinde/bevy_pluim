//! Scenario tests of `LineBadge`.

use bevy::prelude::*;
use bevy::ui::ComputedNode;

use crate::common::{spawn_camera_and_root, widgets_app};

/// The ink of the laid-out text of a badge, as `(left, top, right, bottom)` in logical pixels
/// from the top left of the badge, and the badge's size.
fn line_badge_ink(
    text: &str,
    size: bevy_pluim::line_badge::LineBadgeSize,
) -> ((f32, f32, f32, f32), Vec2) {
    line_badge_ink_at(text, size, Color::BLACK, 1.0)
}

/// [`line_badge_ink`] for a fill, at a scale factor (`UiScale` multiplies the camera's).
fn line_badge_ink_at(
    text: &str,
    size: bevy_pluim::line_badge::LineBadgeSize,
    color: Color,
    scale_factor: f32,
) -> ((f32, f32, f32, f32), Vec2) {
    let mut app = widgets_app();
    app.insert_resource(UiScale(scale_factor));
    let root = spawn_camera_and_root(app.world_mut());
    let badge = app
        .world_mut()
        .spawn((
            bevy_pluim::line_badge::LineBadge::new(text, color).with_size(size),
            ChildOf(root),
        ))
        .id();
    for _ in 0..8 {
        app.update();
    }
    let computed = app.world().get::<ComputedNode>(badge).unwrap();
    let info = app
        .world()
        .get::<bevy::text::TextLayoutInfo>(badge)
        .unwrap();
    let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for glyph in &info.glyphs {
        let half = glyph.atlas_info.rect.size() / 2.0;
        left = left.min(glyph.position.x - half.x);
        right = right.max(glyph.position.x + half.x);
        top = top.min(glyph.position.y - half.y);
        bottom = bottom.max(glyph.position.y + half.y);
    }
    // Bevy draws the text block from the top left of the content box.
    let block_left = computed.padding.min_inset.x;
    let block_top = computed.padding.min_inset.y;
    let scale = computed.inverse_scale_factor();
    (
        (
            (block_left + left) * scale,
            (block_top + top) * scale,
            (block_left + right) * scale,
            (block_top + bottom) * scale,
        ),
        computed.size() * scale,
    )
}

#[test]
fn a_line_badge_centers_the_glyphs_not_the_line_box_in_the_circle() {
    use bevy_pluim::line_badge::LineBadgeSize;
    for size in [LineBadgeSize::Regular, LineBadgeSize::Small] {
        for text in ["L3", "7", "IC", "L10"] {
            let ((left, top, right, bottom), badge) = line_badge_ink(text, size);
            let offset = f32::midpoint(top, bottom) - badge.y / 2.0;
            assert!(
                offset.abs() <= 0.5,
                "{text} {size:?}: the glyphs are {offset} px off the middle"
            );
            if text.chars().count() <= 2 {
                let across = f32::midpoint(left, right) - badge.x / 2.0;
                assert!(
                    across.abs() <= 0.5,
                    "{text} {size:?}: the glyphs are {across} px off the middle across"
                );
            }
        }
    }
}

#[test]
fn a_line_badge_centers_its_ink_at_every_scale_factor() {
    use bevy_pluim::line_badge::LineBadgeSize;
    for scale in [1.0, 1.5, 2.0] {
        for size in [LineBadgeSize::Regular, LineBadgeSize::Small] {
            for text in ["7", "L3", "IC12"] {
                let ((left, top, right, bottom), badge) =
                    line_badge_ink_at(text, size, Color::BLACK, scale);
                let offset = f32::midpoint(top, bottom) - badge.y / 2.0;
                assert!(
                    offset.abs() <= 1.0,
                    "{text} {size:?} at {scale}x: the ink is {offset} px off the middle"
                );
                if text.chars().count() <= 2 {
                    let across = f32::midpoint(left, right) - badge.x / 2.0;
                    assert!(
                        across.abs() <= 1.0,
                        "{text} {size:?} at {scale}x: the ink is {across} px off across"
                    );
                }
            }
        }
    }
}

#[test]
fn a_line_badge_with_a_light_fill_keeps_its_dark_ink_inside_at_every_scale_factor() {
    use bevy::color::palettes::tailwind::YELLOW_300;
    use bevy_pluim::line_badge::LineBadgeSize;
    for scale in [1.0, 1.5, 2.0] {
        for size in [LineBadgeSize::Regular, LineBadgeSize::Small] {
            for text in ["S1", "IC2", "S3"] {
                let ((left, top, right, bottom), badge) =
                    line_badge_ink_at(text, size, YELLOW_300.into(), scale);
                assert!(
                    left >= 0.0 && top >= 0.0 && right <= badge.x && bottom <= badge.y,
                    "{text} {size:?} at {scale}x: the ink {left},{top},{right},{bottom} leaves \
                     the {badge} badge"
                );
            }
        }
    }
}

#[test]
fn a_line_badge_keeps_the_ink_of_its_text_inside_the_circle_or_pill_with_a_margin() {
    use bevy_pluim::line_badge::LineBadgeSize;
    for size in [LineBadgeSize::Regular, LineBadgeSize::Small] {
        for text in ["1", "L1", "L10", "AB9", "AB99", "WW", "MW", "W10", "WWW"] {
            let ((left, top, right, bottom), badge) = line_badge_ink(text, size);
            let radius = badge.y / 2.0;
            // The shape is a stadium: the points within `radius` of the segment between the
            // centers of its two end caps; a circle is a stadium with a segment of no length.
            let (first, last) = (radius, badge.x - radius);
            let margin = 0.05 * badge.y;
            for corner in [(left, top), (right, top), (left, bottom), (right, bottom)] {
                let along = corner.0.clamp(first, last);
                let distance = (corner.0 - along).hypot(corner.1 - radius);
                assert!(
                    distance <= radius - margin,
                    "{text} {size:?}: the ink corner {corner:?} is {distance} px from the \
                     middle of a {badge} badge, which needs at most {}",
                    radius - margin
                );
            }
        }
    }
}

#[test]
fn a_line_badge_leaves_the_padding_of_other_text_alone() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let text = app
        .world_mut()
        .spawn((Node::default(), Text::new("Some text"), ChildOf(root)))
        .id();
    for _ in 0..8 {
        app.update();
    }
    assert_eq!(
        app.world().get::<Node>(text).unwrap().padding,
        UiRect::default()
    );
}
