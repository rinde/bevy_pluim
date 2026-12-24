//! `Float`: a popup layer placed in the viewport, used by combos and tooltips.

use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::system::SystemParam;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;
use bevy::ui::{ComputedUiRenderTargetInfo, ComputedUiTargetCamera, FixedNode};
use bevy::window::PrimaryWindow;

use crate::list::List;
use crate::theme::{Theme, one_or_all};

/// Registers the systems of [`Float`].
#[derive(Copy, Clone, Debug)]
pub struct FloatPlugin;

impl Plugin for FloatPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (|| None::<Entity>)
                .pipe(theme_float)
                .run_if(resource_changed::<Theme>),
        );
    }
}

pub(crate) const FLOAT_Z: i32 = 1000;

/// A popup layer placed by `left` and `top` in the viewport, outside its ancestors' layout and clipping.
#[derive(Component, Copy, Clone, Debug, Default, Eq, PartialEq, Reflect)]
#[reflect(Component)]
#[require(FixedNode, GlobalZIndex(FLOAT_Z), BoxShadow::default())]
#[component(on_insert=Self::on_insert)]
pub struct Float;

impl Float {
    /// Component hook: styles the node from the theme.
    pub fn on_insert(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(theme_float, Some(context.entity));
    }
}

fn theme_float(
    float_id: In<Option<Entity>>,
    theme: Res<Theme>,
    mut query: Query<(&mut Node, &mut BoxShadow, Has<List>), With<Float>>,
) {
    for (mut node, mut bs, is_list) in one_or_all(&mut query, float_id.0) {
        let mut wanted = node.clone();
        wanted.position_type = PositionType::Absolute;
        // A list's own theming rounds its corners; writing both would change the node twice.
        if !is_list {
            wanted.border_radius = BorderRadius::all(theme.panel_radius);
        }
        node.set_if_neq(wanted);
        *bs = BoxShadow::from(theme.large_shadow());
    }
}

/// `base`, raised above the `GlobalZIndex` of each of `around`: Bevy does not order equal ones
/// by nesting.
pub(crate) fn z_above(
    base: i32,
    around: impl Iterator<Item = Entity>,
    z_indices: &Query<&GlobalZIndex>,
) -> GlobalZIndex {
    GlobalZIndex(
        z_indices
            .iter_many(around)
            .matched()
            .map(|z| z.0.saturating_add(1))
            .fold(base, i32::max),
    )
}

/// The logical size of the UI target, falling back to `window` when `target` is unusable.
pub(crate) fn target_size(target: Option<(UVec2, f32)>, window: Option<Vec2>) -> Option<Vec2> {
    target
        .filter(|(size, scale)| size.x > 0 && size.y > 0 && scale.is_finite() && *scale > 0.0)
        .map(|(size, scale)| size.as_vec2() / scale)
        .or(window)
}

/// Looks up the UI target size of a node, see [`target_size`].
#[derive(SystemParam)]
pub(crate) struct UiViewport<'w, 's> {
    targets: Query<'w, 's, &'static ComputedUiRenderTargetInfo>,
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    cameras: Query<'w, 's, &'static ComputedUiTargetCamera>,
    camera: Query<'w, 's, &'static Camera>,
}

impl UiViewport<'_, '_> {
    /// `position`, a pointer's in logical pixels of its render target, in the UI coordinates of
    /// `node`; unchanged where its camera is unknown.
    pub(crate) fn ui_point(&self, node: Entity, position: Vec2) -> Vec2 {
        let camera = self
            .cameras
            .get(node)
            .ok()
            .and_then(ComputedUiTargetCamera::get)
            .and_then(|camera| self.camera.get(camera).ok());
        let scale = self
            .targets
            .get(node)
            .ok()
            .map(ComputedUiRenderTargetInfo::scale_factor);
        let (Some(camera), Some(scale)) = (camera, scale.filter(|&scale| scale > 0.0)) else {
            return position;
        };
        let (Some(target_scale), Some(viewport)) = (
            camera.target_scaling_factor(),
            camera.physical_viewport_rect(),
        ) else {
            return position;
        };
        (position * target_scale - viewport.min.as_vec2()) / scale
    }

    pub(crate) fn size_of(&self, node: Entity) -> Option<Vec2> {
        let target = self
            .targets
            .get(node)
            .ok()
            .map(|info| (info.physical_size(), info.scale_factor()));
        target_size(
            target,
            self.windows
                .iter()
                .next()
                .map(|window| Vec2::new(window.width(), window.height())),
        )
    }
}

pub(crate) const WINDOW_MARGIN: f32 = 10.0;

/// `left` moved in until a popup `width` wide is `margin` from both window edges.
pub(crate) fn keep_in_window_x(left: f32, width: f32, window_width: f32, margin: f32) -> f32 {
    left.min(window_width - margin - width).max(margin)
}

/// The `top` of a popup `height` high that is never capped: below the button, or above it when
/// it would run off the bottom or `prefer_above` and there is room.
pub(crate) fn below_or_above(
    button_top: f32,
    button_bottom: f32,
    gap: f32,
    height: f32,
    window_height: Option<f32>,
    margin: f32,
    prefer_above: bool,
) -> f32 {
    let below = button_bottom + gap;
    let above = button_top - gap - height;
    if prefer_above && above >= margin {
        above
    } else if window_height.is_none_or(|window| below + height + margin <= window) {
        below
    } else {
        above.max(margin)
    }
}

pub(crate) const MIN_POPUP_HEIGHT: f32 = 100.0;

/// A popup's `top` and `max_height`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct VerticalFit {
    pub top: f32,
    pub max_height: f32,
}

/// Places a popup `height` high below or above the button.
///
/// `max_height` is always the room of the chosen side, so applying it never flips the side.
pub(crate) fn fit_vertically(
    button_top: f32,
    button_bottom: f32,
    gap: f32,
    height: f32,
    window_height: f32,
) -> VerticalFit {
    let below = button_bottom + gap;
    let room_below = window_height - WINDOW_MARGIN - below;
    let room_above = button_top - gap - WINDOW_MARGIN;
    let window_room = (window_height - WINDOW_MARGIN - WINDOW_MARGIN).max(0.0);
    let go_below = height <= room_below || (height > room_above && room_below >= room_above);
    let room = if go_below { room_below } else { room_above };
    let max_height = room.max(MIN_POPUP_HEIGHT).min(window_room);
    let height = height.min(max_height);
    let top = if go_below {
        below.min(window_height - WINDOW_MARGIN - height)
    } else {
        (button_top - gap - height).max(WINDOW_MARGIN)
    };
    VerticalFit { top, max_height }
}

/// Where a popup pinned to a point goes, see [`fit_at_point`].
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct PointFit {
    pub left: f32,
    pub top: f32,
    pub max_height: f32,
}

/// Places a popup `size` big at `offset` below and right of `point`.
///
/// It flips to the left of the point when it would run off the right edge and above it when it
/// would run off the bottom, then goes through [`keep_in_window_x`] and [`fit_vertically`], so it
/// is [`WINDOW_MARGIN`] inside the window on every side. A point outside the window counts as the
/// nearest point on its edge.
pub(crate) fn fit_at_point(point: Vec2, offset: Vec2, size: Vec2, window: Vec2) -> PointFit {
    let point = point.clamp(Vec2::ZERO, window.max(Vec2::ZERO));
    let right = point.x + offset.x;
    let left = if right + size.x + WINDOW_MARGIN <= window.x {
        right
    } else {
        point.x - offset.x - size.x
    };
    let VerticalFit { top, max_height } =
        fit_vertically(point.y, point.y, offset.y, size.y, window.y);
    PointFit {
        left: keep_in_window_x(left, size.x, window.x, WINDOW_MARGIN),
        top,
        max_height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popup_at_a_point_sits_below_right_and_flips_at_the_edges() {
        let size = Vec2::new(100.0, 40.0);
        let offset = Vec2::new(16.0, 16.0);
        let window = Vec2::new(1000.0, 700.0);
        let fit = fit_at_point(Vec2::new(200.0, 200.0), offset, size, window);
        assert_eq!((fit.left, fit.top), (216.0, 216.0));
        // Near the right edge: left of the point.
        let fit = fit_at_point(Vec2::new(950.0, 200.0), offset, size, window);
        assert_eq!((fit.left, fit.top), (834.0, 216.0));
        // Near the bottom: above the point.
        let fit = fit_at_point(Vec2::new(200.0, 680.0), offset, size, window);
        assert_eq!((fit.left, fit.top), (216.0, 624.0));
        // The corner: both.
        let fit = fit_at_point(Vec2::new(990.0, 695.0), offset, size, window);
        assert_eq!((fit.left, fit.top), (874.0, 639.0));
    }

    #[test]
    fn a_popup_at_a_point_stays_inside_the_window_wherever_the_point_is() {
        let size = Vec2::new(100.0, 40.0);
        let window = Vec2::new(300.0, 200.0);
        for x in [-50.0, 0.0, 5.0, 150.0, 295.0, 300.0, 400.0] {
            for y in [-50.0, 0.0, 5.0, 100.0, 195.0, 200.0, 400.0] {
                let fit = fit_at_point(Vec2::new(x, y), Vec2::new(16.0, 16.0), size, window);
                assert!(fit.left >= WINDOW_MARGIN, "{x},{y}: {fit:?}");
                assert!(
                    fit.left + size.x <= window.x - WINDOW_MARGIN,
                    "{x},{y}: {fit:?}"
                );
                assert!(fit.top >= WINDOW_MARGIN, "{x},{y}: {fit:?}");
                assert!(
                    fit.top + size.y <= window.y - WINDOW_MARGIN,
                    "{x},{y}: {fit:?}"
                );
            }
        }
    }

    #[test]
    fn the_target_size_is_the_viewport_in_logical_pixels_else_the_window() {
        let window = Some(Vec2::new(1280.0, 720.0));
        // A restricted viewport of a scale 2 target.
        assert_eq!(
            target_size(Some((UVec2::new(600, 400), 2.0)), window),
            Some(Vec2::new(300.0, 200.0))
        );
        // Unavailable or unusable target data uses the primary window, else nothing.
        assert_eq!(target_size(None, window), window);
        assert_eq!(target_size(Some((UVec2::ZERO, 1.0)), window), window);
        assert_eq!(target_size(Some((UVec2::new(10, 10), 0.0)), window), window);
        assert_eq!(
            target_size(Some((UVec2::new(10, 10), f32::NAN)), window),
            window
        );
        assert_eq!(target_size(None, None), None);
    }

    #[test]
    fn a_popup_is_kept_inside_the_window_margins() {
        assert!(
            (keep_in_window_x(500.0, 100.0, 1000.0, WINDOW_MARGIN) - 500.0).abs() < f32::EPSILON
        );
        assert!(
            (keep_in_window_x(950.0, 100.0, 1000.0, WINDOW_MARGIN) - 890.0).abs() < f32::EPSILON
        );
        assert!((keep_in_window_x(-5.0, 100.0, 1000.0, WINDOW_MARGIN) - 10.0).abs() < f32::EPSILON);
        assert!((keep_in_window_x(0.0, 2000.0, 1000.0, WINDOW_MARGIN) - 10.0).abs() < f32::EPSILON);
    }

    #[test]
    fn an_uncapped_popup_goes_below_unless_it_runs_off_or_prefers_above() {
        let top = |button_top: f32, window, prefer_above| {
            below_or_above(
                button_top,
                button_top + 30.0,
                6.0,
                40.0,
                window,
                6.0,
                prefer_above,
            )
        };
        assert!((top(100.0, Some(720.0), false) - 136.0).abs() < f32::EPSILON);
        assert!((top(680.0, Some(720.0), false) - 634.0).abs() < f32::EPSILON);
        assert!((top(100.0, Some(720.0), true) - 54.0).abs() < f32::EPSILON);
        // No room above: a preference for above gives way.
        assert!((top(20.0, Some(720.0), true) - 56.0).abs() < f32::EPSILON);
        // Neither side fits: above, kept at the margin.
        assert!((top(20.0, Some(80.0), false) - 6.0).abs() < f32::EPSILON);
        assert!((top(680.0, None, false) - 716.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_popup_goes_above_its_button_when_it_would_run_off_the_bottom() {
        let fit = fit_vertically(100.0, 130.0, 3.0, 200.0, 720.0);
        assert!((fit.top - 133.0).abs() < f32::EPSILON);
        let fit = fit_vertically(600.0, 630.0, 3.0, 200.0, 720.0);
        assert!((fit.top - 397.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_popup_too_tall_for_either_side_is_capped_to_the_larger_room_inside_the_window() {
        // Room below 720 - 10 - 133 = 577, above 600 - 3 - 10 = 587 (taller wins).
        let fit = fit_vertically(600.0, 630.0, 3.0, 2000.0, 720.0);
        assert!((fit.max_height - 587.0).abs() < f32::EPSILON);
        assert!((fit.top - 10.0).abs() < f32::EPSILON);
        let fit = fit_vertically(100.0, 130.0, 3.0, 2000.0, 720.0);
        assert!((fit.max_height - 577.0).abs() < f32::EPSILON);
        assert!((fit.top - 133.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_popup_keeps_a_minimum_height_and_stays_in_the_window_where_there_is_no_room() {
        // Room below 720 - 10 - 683 = 27, above 650 - 3 - 10 = 637 would fit: above.
        let fit = fit_vertically(650.0, 680.0, 3.0, 2000.0, 720.0);
        assert!(fit.max_height >= MIN_POPUP_HEIGHT);
        // A short window: 150 high, button in the middle.
        let fit = fit_vertically(60.0, 90.0, 0.0, 500.0, 150.0);
        assert!((fit.max_height - MIN_POPUP_HEIGHT).abs() < f32::EPSILON);
        assert!(fit.top >= WINDOW_MARGIN);
        assert!(fit.top + fit.max_height <= 150.0 - WINDOW_MARGIN + f32::EPSILON);
    }

    #[test]
    fn the_side_chosen_is_stable_once_the_height_is_capped() {
        let first = fit_vertically(100.0, 130.0, 3.0, 2000.0, 720.0);
        let again = fit_vertically(100.0, 130.0, 3.0, first.max_height, 720.0);
        assert_eq!(first, again);
        let first = fit_vertically(650.0, 680.0, 3.0, 2000.0, 720.0);
        let again = fit_vertically(650.0, 680.0, 3.0, first.max_height, 720.0);
        assert_eq!(first, again);
    }
}
