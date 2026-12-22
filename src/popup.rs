//! What the combos share: button look, popup open/close effects, outside click and ancestor scroll
//! rules and accessibility node.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the module is crate-private, while its items keep pub(crate) to say how far they reach (pub would trip unreachable_pub), as in focus.rs"
)]

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::system::SystemParam;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::backend::HitData;
use bevy::picking::hover::{HoverMap, PreviousHoverMap};
use bevy::picking::pointer::{
    PointerAction, PointerButton, PointerId, PointerInput, PointerPressState,
};
use bevy::prelude::*;

use crate::MouseKind;
use crate::focus::{Unreachable, clear_label, sync_controls, sync_role, sync_value};
use crate::scroll_area::{PopupScrollBar, TouchPans};
use crate::theme::Theme;

/// How a combo's button is colored.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum ButtonLook {
    Resting,
    Highlighted,
}

/// The look the button takes for a pointer event, or `None` to leave it as it is.
///
/// `hovered` is `MouseEvent::hovered`, false for a finger.
pub(crate) const fn button_look(kind: MouseKind, hovered: bool, open: bool) -> Option<ButtonLook> {
    match (kind, open) {
        (MouseKind::Drag { .. }, _) => None,
        (_, true) | (MouseKind::Pressed(_), false) => Some(ButtonLook::Highlighted),
        (MouseKind::Over, false) => {
            if hovered {
                Some(ButtonLook::Highlighted)
            } else {
                None
            }
        }
        (MouseKind::Out | MouseKind::Cancel(_), false) => Some(ButtonLook::Resting),
        (MouseKind::Released(_) | MouseKind::Click(_), false) => {
            if hovered {
                None
            } else {
                Some(ButtonLook::Resting)
            }
        }
    }
}

pub(crate) fn apply_look(
    look: ButtonLook,
    theme: &Theme,
    background_color: &mut BackgroundColor,
    border_color: &mut BorderColor,
) {
    match look {
        ButtonLook::Highlighted => {
            *background_color = BackgroundColor(theme.colors().background_secondary);
            *border_color = BorderColor::all(theme.colors().border_highlight);
        }
        ButtonLook::Resting => {
            *background_color = BackgroundColor(theme.colors().background_primary);
            *border_color = BorderColor::all(theme.colors().border);
        }
    }
}

/// The pointers that lifted their primary button since the last call. Call it once per run.
pub(crate) fn primary_releases(inputs: &mut MessageReader<PointerInput>) -> Vec<PointerId> {
    inputs
        .read()
        .filter(|input| matches!(input.action, PointerAction::Release(PointerButton::Primary)))
        .map(|input| input.pointer_id)
        .collect()
}

/// Where the pointers are, fingers included, read from the hover map.
#[derive(SystemParam)]
pub(crate) struct PopupPointers<'w, 's> {
    hover_map: Res<'w, HoverMap>,
    previous: Res<'w, PreviousHoverMap>,
    pressing: Query<'w, 's, (&'static PointerId, &'static PointerPressState)>,
    parents: Query<'w, 's, &'static ChildOf>,
    bars: Query<'w, 's, &'static PopupScrollBar>,
    pans: Res<'w, TouchPans>,
}

impl PopupPointers<'_, '_> {
    /// Whether the finger's last press was a scroll pan.
    pub(crate) fn panned(&self, pointer: PointerId) -> bool {
        self.pans.panned(pointer)
    }

    /// A finger that just lifted is gone from the hover map: look it up in the previous one.
    fn hit(&self, pointer: Option<PointerId>, test: impl Fn(Entity) -> bool) -> bool {
        let under = |hits: &EntityHashMap<HitData>| {
            hits.keys()
                .any(|&hit| test(hit) || self.parents.iter_ancestors(hit).any(&test))
        };
        pointer.map_or_else(
            || self.hover_map.values().any(under),
            |id| {
                self.hover_map
                    .get(&id)
                    .or_else(|| self.previous.get(&id))
                    .is_some_and(under)
            },
        )
    }

    pub(crate) fn over(&self, pointer: Option<PointerId>, entity: Entity) -> bool {
        self.hit(pointer, |hit| hit == entity)
    }

    pub(crate) fn over_scroll_bar(&self, pointer: Option<PointerId>, list: Entity) -> bool {
        self.hit(pointer, |hit| {
            self.bars.get(hit).is_ok_and(|bar| bar.list() == list)
        })
    }

    pub(crate) fn pressed_over(&self, entity: Entity) -> bool {
        self.pressing
            .iter()
            .any(|(&id, press)| press.is_primary_pressed() && self.over(Some(id), entity))
    }
}

/// Finds combos under a scroll area that scrolled: their popups close.
#[derive(SystemParam)]
pub(crate) struct AncestorScroll<'w, 's> {
    parents: Query<'w, 's, &'static ChildOf>,
    scrolled: Query<'w, 's, (), Changed<ScrollPosition>>,
}

impl AncestorScroll<'_, '_> {
    pub(crate) fn above(&self, combo: Entity) -> bool {
        self.parents
            .iter_ancestors(combo)
            .any(|ancestor| self.scrolled.contains(ancestor))
    }
}

/// Whether a primary release closes the popup.
pub(crate) const fn closes_on_outside_release(
    open: bool,
    over_button: bool,
    over_inside_of_popup: bool,
) -> bool {
    open && !over_button && !over_inside_of_popup
}

/// Shows or hides `visible_part`; `popup` is a tab stop only while open.
pub(crate) fn show_popup(commands: &mut Commands, open: bool, popup: Entity, visible_part: Entity) {
    commands.entity(visible_part).insert(if open {
        Visibility::Visible
    } else {
        Visibility::Hidden
    });
    if open {
        commands.entity(popup).remove::<Unreachable>();
    } else {
        commands.entity(popup).insert(Unreachable);
    }
}

/// Moves the focus into the popup on open and back to the button on close.
pub(crate) fn move_focus(focus: &mut InputFocus, open: bool, popup: Entity, button: Entity) {
    if open {
        focus.set(popup, FocusCause::Navigated);
    } else if focus.get() == Some(popup) {
        focus.set(button, FocusCause::Navigated);
    }
}

pub(crate) fn set_expanded(node: &mut AccessibilityNode, open: bool) {
    node.set_expanded(open);
}

pub(crate) fn sync_combo_box(node: &mut Mut<AccessibilityNode>, value: &str, popup: Entity) {
    sync_role(node, Role::ComboBox);
    clear_label(node);
    sync_value(node, value);
    sync_controls(node, popup);
}

#[cfg(test)]
mod tests {
    use bevy::math::Vec2;
    use bevy::picking::pointer::PointerButton;

    use super::*;
    use crate::CancelCause;

    const DRAG: MouseKind = MouseKind::Drag {
        button: PointerButton::Primary,
        distance: Vec2::ZERO,
    };

    #[test]
    fn a_closed_button_highlights_on_over_and_press_and_rests_on_out() {
        assert_eq!(
            button_look(MouseKind::Over, true, false),
            Some(ButtonLook::Highlighted)
        );
        assert_eq!(
            button_look(MouseKind::Pressed(PointerButton::Primary), true, false),
            Some(ButtonLook::Highlighted)
        );
        assert_eq!(
            button_look(MouseKind::Out, true, false),
            Some(ButtonLook::Resting)
        );
    }

    #[test]
    fn a_closed_button_ignores_drags_releases_and_clicks() {
        let click = MouseKind::Click(PointerButton::Primary);
        for kind in [DRAG, MouseKind::Released(PointerButton::Primary), click] {
            assert_eq!(button_look(kind, true, false), None);
        }
    }

    #[test]
    fn a_finger_highlights_a_closed_button_only_while_it_is_down() {
        let click = MouseKind::Click(PointerButton::Primary);
        assert_eq!(button_look(MouseKind::Over, false, false), None);
        assert_eq!(
            button_look(MouseKind::Pressed(PointerButton::Primary), false, false),
            Some(ButtonLook::Highlighted)
        );
        for kind in [
            MouseKind::Released(PointerButton::Primary),
            click,
            MouseKind::Out,
            MouseKind::Cancel(CancelCause::System),
        ] {
            assert_eq!(button_look(kind, false, false), Some(ButtonLook::Resting));
        }
    }

    #[test]
    fn an_open_button_stays_highlighted_except_for_a_drag() {
        let click = MouseKind::Click(PointerButton::Primary);
        for kind in [
            MouseKind::Over,
            MouseKind::Pressed(PointerButton::Primary),
            MouseKind::Released(PointerButton::Primary),
            click,
            MouseKind::Out,
            MouseKind::Cancel(CancelCause::System),
        ] {
            assert_eq!(
                button_look(kind, false, true),
                Some(ButtonLook::Highlighted)
            );
        }
        assert_eq!(button_look(DRAG, false, true), None);
    }

    #[test]
    fn only_an_open_popup_with_the_pointer_outside_closes_on_release() {
        assert!(closes_on_outside_release(true, false, false));
        assert!(!closes_on_outside_release(false, false, false));
        assert!(!closes_on_outside_release(true, true, false));
        assert!(!closes_on_outside_release(true, false, true));
    }
}
