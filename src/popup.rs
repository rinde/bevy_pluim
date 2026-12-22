//! What the combos share: button look, popup open/close effects, outside click and ancestor scroll
//! rules and accessibility node.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the module is crate-private, while its items keep pub(crate) to say how far they reach (pub would trip unreachable_pub), as in focus.rs"
)]

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::query::QueryItem;
use bevy::ecs::system::SystemParam;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::backend::HitData;
use bevy::picking::hover::{HoverMap, Hovered, PreviousHoverMap};
use bevy::picking::pointer::{
    PointerAction, PointerButton, PointerId, PointerInput, PointerPressState,
};
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};

use crate::focus::{Unreachable, clear_label, sync_controls, sync_role, sync_value};
use crate::scroll_area::{PopupScrollBar, TouchPans};
use crate::theme::Theme;

/// How a combo's button is colored.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum ButtonLook {
    Resting,
    Highlighted,
    Disabled,
}

/// What the look of a combo's button follows from.
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent facts of a button's state"
)]
#[derive(Debug, Copy, Clone)]
pub(crate) struct ButtonState {
    pub(crate) open: bool,
    pub(crate) hovered: bool,
    pub(crate) pressed: bool,
    pub(crate) disabled: bool,
}

pub(crate) const fn button_look(state: ButtonState) -> ButtonLook {
    if state.disabled {
        ButtonLook::Disabled
    } else if state.open || state.hovered || state.pressed {
        ButtonLook::Highlighted
    } else {
        ButtonLook::Resting
    }
}

/// The parts of a combo's button that its look reads and writes.
pub(crate) type LookParts = (
    &'static Hovered,
    Has<Pressed>,
    Has<InteractionDisabled>,
    &'static mut BackgroundColor,
    &'static mut BorderColor,
);

/// Colors a button for its state, writing only on a difference.
///
/// `disabled_border` differs between the kinds of button.
pub(crate) fn style_button(
    open: bool,
    (hovered, pressed, disabled, mut background_color, mut border_color): QueryItem<LookParts>,
    disabled_border: Color,
    theme: &Theme,
) {
    let colors = theme.colors();
    let (background, border) = match button_look(ButtonState {
        open,
        hovered: hovered.get(),
        pressed,
        disabled,
    }) {
        ButtonLook::Highlighted => (colors.background_secondary, colors.border_highlight),
        ButtonLook::Resting => (colors.background_primary, colors.border),
        ButtonLook::Disabled => (colors.background_primary, disabled_border),
    };
    background_color.set_if_neq(BackgroundColor(background));
    border_color.set_if_neq(BorderColor::all(border));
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
    use super::*;

    #[test]
    fn a_button_is_highlighted_while_open_hovered_or_pressed_unless_disabled() {
        for bits in 0..16_u8 {
            let [open, hovered, pressed, disabled] = [1, 2, 4, 8].map(|bit| bits & bit != 0);
            let expected = if disabled {
                ButtonLook::Disabled
            } else if bits == 0 {
                ButtonLook::Resting
            } else {
                ButtonLook::Highlighted
            };
            let state = ButtonState {
                open,
                hovered,
                pressed,
                disabled,
            };
            assert_eq!(button_look(state), expected, "{state:?}");
        }
    }

    #[test]
    fn only_an_open_popup_with_the_pointer_outside_closes_on_release() {
        assert!(closes_on_outside_release(true, false, false));
        assert!(!closes_on_outside_release(false, false, false));
        assert!(!closes_on_outside_release(true, true, false));
        assert!(!closes_on_outside_release(true, false, true));
    }
}
