//! The scroll bars that lie over what they scroll: a popup list's and a text field's.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the parent module re-exports these to the rest of the crate"
)]

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{ControlOrientation, Scrollbar};

use super::{
    MIN_THUMB_LENGTH, ScrollBar, ScrollContents, ThumbData, ThumbFilter, max_scroll, overflow,
    theme_bar,
};
use crate::HoverLock;
use crate::theme::{Theme, one_or_all};

/// The vertical scroll bar of a popup that scrolls itself: a [`Combo`](crate::combo::Combo)'s
/// or [`FilterCombo`](crate::filter_combo::FilterCombo)'s list capped to the window, or a
/// [`Popover`](crate::popover::Popover).
///
/// A child of the list it scrolls, kept at the list's visible top by `place_popup_scroll_bars`.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct PopupScrollBar {
    list: Entity,
    stand_in: Entity,
    /// The position when the stand-in and the list last agreed.
    shown: f32,
}

impl PopupScrollBar {
    /// The list this bar scrolls.
    pub(crate) const fn list(self) -> Entity {
        self.list
    }
}

/// A vertical scroll bar that is not in the grid of a [`ScrollArea`](super::ScrollArea), so it
/// is themed here.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct OverlayScrollBar;

/// What an [`OverlayScrollBar`] for `target` needs besides its `Node`.
pub(crate) fn overlay_scroll_bar(target: Entity) -> impl Bundle {
    (
        ScrollBar,
        Scrollbar::new(target, ControlOrientation::Vertical, MIN_THUMB_LENGTH),
        OverlayScrollBar,
        Hovered::default(),
        Pickable::default(),
        // Over what it lies on, or a press on the bar also reaches that.
        ZIndex(1),
        Visibility::Hidden,
    )
}

/// A child of a bar that stands in for what it scrolls, as its `Scrollbar` target.
///
/// `complete` gets the stand-in and returns the rest of the bar.
pub(crate) fn scroll_stand_in<B: Bundle>(
    name: &'static str,
    complete: impl FnOnce(Entity) -> B + Send + Sync + 'static,
) -> impl Bundle {
    Children::spawn(SpawnWith(move |bar: &mut ChildSpawner| {
        let bar_entity = bar.target_entity();
        let stand_in = bar
            .spawn((
                Name::new(name),
                ScrollPosition::default(),
                ComputedNode::default(),
            ))
            .id();
        bar.world_mut()
            .entity_mut(bar_entity)
            .insert(complete(stand_in));
    }))
}

/// The bundle of a [`PopupScrollBar`] for `list`, a child of it.
pub(crate) fn popup_scroll_bar(list: Entity) -> impl Bundle {
    // Not `list` itself: Bevy's `Scrollbar` leaves the borders out of how far its target scrolls.
    let stand_in = scroll_stand_in("PopupScrollProxy", move |stand_in| {
        (
            overlay_scroll_bar(stand_in),
            PopupScrollBar {
                list,
                stand_in,
                shown: 0.0,
            },
        )
    });
    (
        Node {
            position_type: PositionType::Absolute,
            ..default()
        },
        stand_in,
        ChildOf(list),
    )
}

/// Puts each popup bar at the right edge of the visible part of its list, shows it only while
/// the list's rows overflow and keeps its stand-in and the list scrolled alike.
pub(super) fn place_popup_scroll_bars(
    mut lists: Query<(&ComputedNode, &mut ScrollPosition, &Node), Without<PopupScrollBar>>,
    mut bars: Query<(&mut PopupScrollBar, &mut Node, &mut Visibility)>,
    mut stand_ins: Query<(&mut ScrollPosition, &mut ComputedNode), Without<Node>>,
) {
    for (mut bar, mut node, mut visibility) in &mut bars {
        let Ok((computed, mut position, list_node)) = lists.get_mut(bar.list) else {
            continue;
        };
        if let Ok((mut dragged, mut stand_in_node)) = stand_ins.get_mut(bar.stand_in) {
            // Bevy scrolls to `content_size - size`: give it what layout allows, borders included.
            let size = computed.size();
            let content = size + overflow(computed);
            let scale = computed.inverse_scale_factor();
            if stand_in_node.size != size
                || stand_in_node.content_size != content
                || stand_in_node.inverse_scale_factor.to_bits() != scale.to_bits()
            {
                stand_in_node.size = size;
                stand_in_node.content_size = content;
                stand_in_node.inverse_scale_factor = scale;
            }
            let by_bar = bar.shown.to_bits() != dragged.y.to_bits();
            if by_bar && position.y.to_bits() != dragged.y.to_bits() {
                position.y = dragged.y;
            }
            if dragged.y.to_bits() != position.y.to_bits() {
                dragged.y = position.y;
            }
            if bar.shown.to_bits() != position.y.to_bits() {
                bar.shown = position.y;
            }
        }
        let scale = computed.inverse_scale_factor();
        let visible = computed.size().y * scale;
        // Layout counts the bottom padding of a padded list as overflow; it is not.
        let bottom_padding = match list_node.padding.bottom {
            Val::Px(px) => px.max(0.0),
            _ => 0.0,
        };
        let hidden_rows = max_scroll(computed).y - bottom_padding;
        if visible < f32::EPSILON {
            continue;
        }
        visibility.set_if_neq(if hidden_rows <= 0.0 {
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

pub(super) fn theme_overlay_scroll_bars(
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
            With<OverlayScrollBar>,
            With<ScrollBar>,
            Without<ScrollContents>,
        ),
    >,
    mut thumbs: Query<ThumbData, ThumbFilter>,
    hover_lock: Res<HoverLock>,
) {
    for (scrollbar, mut node, mut background, children) in one_or_all(&mut bars, bar.0) {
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

/// Themes a new overlay bar, and one that has just got its thumb.
pub(super) fn theme_new_overlay_scroll_bars(
    new: Query<
        Entity,
        (
            With<OverlayScrollBar>,
            Or<(Added<OverlayScrollBar>, Changed<Children>)>,
        ),
    >,
    mut commands: Commands,
) {
    for bar in &new {
        commands.run_system_cached_with(theme_overlay_scroll_bars, Some(bar));
    }
}
