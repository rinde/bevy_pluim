//! The scroll bar of a popup list that scrolls itself.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the parent module re-exports these to the rest of the crate"
)]

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{ControlOrientation, Scrollbar};
use itertools::Either;

use super::{MIN_THUMB_LENGTH, ScrollBar, ScrollContents, ThumbData, ThumbFilter, theme_bar};
use crate::HoverLock;
use crate::theme::Theme;

/// The vertical scroll bar of a popup that scrolls itself: a [`Combo`](crate::combo::Combo)'s
/// or [`FilterCombo`](crate::filter_combo::FilterCombo)'s list capped to the window, or a
/// [`Popover`](crate::popover::Popover).
///
/// A child of the list it scrolls, kept at the list's visible top by `place_popup_scroll_bars`.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct PopupScrollBar {
    list: Entity,
}

impl PopupScrollBar {
    /// The list this bar scrolls.
    pub(crate) const fn list(self) -> Entity {
        self.list
    }
}

/// The bundle of a [`PopupScrollBar`] for `list`, a child of it.
pub(crate) fn popup_scroll_bar(list: Entity) -> impl Bundle {
    (
        ScrollBar,
        Scrollbar::new(list, ControlOrientation::Vertical, MIN_THUMB_LENGTH),
        PopupScrollBar { list },
        Hovered::default(),
        Pickable::default(),
        Node {
            position_type: PositionType::Absolute,
            ..default()
        },
        // Over the rows, or a press on the bar also picks the row behind it.
        ZIndex(1),
        Visibility::Hidden,
        ChildOf(list),
    )
}

/// Puts each popup bar at the right edge of the visible part of its list and shows it only
/// while the list's rows overflow.
pub(super) fn place_popup_scroll_bars(
    lists: Query<(&ComputedNode, &ScrollPosition, &Node), Without<PopupScrollBar>>,
    mut bars: Query<(&PopupScrollBar, &mut Node, &mut Visibility)>,
) {
    for (bar, mut node, mut visibility) in &mut bars {
        let Ok((computed, position, list_node)) = lists.get(bar.list) else {
            continue;
        };
        let scale = computed.inverse_scale_factor();
        let visible = computed.size().y * scale;
        // Layout counts the bottom padding of a padded list as overflow; it is not.
        let bottom_padding = match list_node.padding.bottom {
            Val::Px(px) => px.max(0.0),
            _ => 0.0,
        };
        let contents = computed.content_size().y.mul_add(scale, -bottom_padding);
        if visible < f32::EPSILON {
            continue;
        }
        visibility.set_if_neq(if visible >= contents {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        let top = Val::Px(position.0.y);
        // Inside the borders, or the bar itself overflows a bordered node.
        let border = computed.border.min_inset.y + computed.border.max_inset.y;
        let height = Val::Px(border.mul_add(-scale, visible));
        let right = Val::Px(0.0);
        if node.top != top || node.height != height || node.right != right {
            node.top = top;
            node.height = height;
            node.right = right;
        }
    }
}

pub(super) fn theme_popup_scroll_bars(
    bar: In<Option<Entity>>,
    theme: Res<Theme>,
    mut bars: Query<
        (
            &Scrollbar,
            &mut Node,
            &mut BackgroundColor,
            Option<&Children>,
        ),
        (
            With<PopupScrollBar>,
            With<ScrollBar>,
            Without<ScrollContents>,
        ),
    >,
    mut thumbs: Query<ThumbData, ThumbFilter>,
    hover_lock: Res<HoverLock>,
) {
    let it = if let Some(bar) = bar.0 {
        Either::Left(bars.get_mut(bar).into_iter())
    } else {
        Either::Right(bars.iter_mut())
    };
    for (scrollbar, mut node, mut background, children) in it {
        theme_bar(
            &theme,
            scrollbar,
            &mut node,
            &mut background,
            children,
            &mut thumbs,
            &hover_lock,
        );
    }
}

/// Themes a new popup bar, and one that has just got its thumb.
pub(super) fn theme_new_popup_scroll_bars(
    new: Query<
        Entity,
        (
            With<PopupScrollBar>,
            Or<(Added<PopupScrollBar>, Changed<Children>)>,
        ),
    >,
    mut commands: Commands,
) {
    for bar in &new {
        commands.run_system_cached_with(theme_popup_scroll_bars, Some(bar));
    }
}
