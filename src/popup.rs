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
use bevy::platform::collections::HashMap;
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
    fn only_an_open_popup_untouched_by_press_and_release_closes() {
        assert!(closes_on_outside_release(true, false, false));
        assert!(!closes_on_outside_release(false, false, false));
        assert!(!closes_on_outside_release(true, true, false));
        assert!(!closes_on_outside_release(true, false, true));
    }
}
