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
use bevy::platform::collections::HashMap;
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

/// What each pointer's primary button went down on, kept until it lifts.
pub(crate) type Presses = HashMap<PointerId, Vec<Entity>>;

/// A lift of a primary button or finger.
#[derive(Debug)]
pub(crate) struct Release {
    pub(crate) pointer: PointerId,
    pressed_on: Vec<Entity>,
}

/// The primary releases since the last call. Call it every run, so that no press is missed.
pub(crate) fn primary_releases(
    inputs: &mut MessageReader<PointerInput>,
    pointers: &PopupPointers,
    presses: &mut Presses,
) -> Vec<Release> {
    let mut releases = Vec::new();
    for input in inputs.read() {
        let pointer = input.pointer_id;
        match input.action {
            PointerAction::Press(PointerButton::Primary) => {
                presses.insert(pointer, pointers.hovered_by(pointer));
            }
            PointerAction::Release(PointerButton::Primary) => releases.push(Release {
                pointer,
                pressed_on: presses.remove(&pointer).unwrap_or_default(),
            }),
            PointerAction::Cancel => {
                presses.remove(&pointer);
            }
            _ => {}
        }
    }
    releases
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
        let under = |hits: &EntityHashMap<HitData>| hits.keys().any(|&hit| self.within(hit, &test));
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

    fn hovered_by(&self, pointer: PointerId) -> Vec<Entity> {
        self.hover_map
            .get(&pointer)
            .map_or_else(Vec::new, |hits| hits.keys().copied().collect())
    }

    fn within(&self, hit: Entity, test: &impl Fn(Entity) -> bool) -> bool {
        test(hit) || self.parents.iter_ancestors(hit).any(test)
    }

    /// Whether the press or the lift of `release` was on `entity` or inside it.
    pub(crate) fn touched(&self, release: &Release, entity: Entity) -> bool {
        let is_entity = |hit| hit == entity;
        self.over(Some(release.pointer), entity)
            || release
                .pressed_on
                .iter()
                .any(|&hit| self.within(hit, &is_entity))
    }

    /// Whether the press or the lift of `release` was on the scroll bar of `list`.
    pub(crate) fn touched_scroll_bar(&self, release: &Release, list: Entity) -> bool {
        let is_bar = |hit| self.bars.get(hit).is_ok_and(|bar| bar.list() == list);
        self.over_scroll_bar(Some(release.pointer), list)
            || release
                .pressed_on
                .iter()
                .any(|&hit| self.within(hit, &is_bar))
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

/// Whether a primary release closes the popup: only if neither it nor its press was on the
/// button or the popup.
pub(crate) const fn closes_on_outside_release(
    open: bool,
    touched_button: bool,
    touched_popup: bool,
) -> bool {
    open && !touched_button && !touched_popup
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
    fn only_an_open_popup_untouched_by_press_and_release_closes() {
        assert!(closes_on_outside_release(true, false, false));
        assert!(!closes_on_outside_release(false, false, false));
        assert!(!closes_on_outside_release(true, true, false));
        assert!(!closes_on_outside_release(true, false, true));
    }
}
