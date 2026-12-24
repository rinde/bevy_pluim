# `reveal.rs`

`RevealGroup` and `RevealControl`: controls that fade in while the pointer, a tap or focus is inside their group, keep their layout space and take no hits while hidden.

Read this before changing `src/reveal.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- A `RevealGroup` holds `RevealControl` nodes anywhere below it; the nearest group above a control decides, so groups nest. Any widget can sit inside a control.
- A control shows while its group is hovered (the control included), was tapped by a finger, or `InputFocus` is the group or a descendant. An open combo popup is a descendant and takes focus, so it keeps the control shown.
- Hiding keeps the layout: only color alpha changes, over `REVEAL_FADE_SECS` (120 ms).
- During a `NumericStepper` scrub no group becomes hovered; one already hovered stays so while the pointer is on it.
- Touch: a tap anywhere in a group reveals its controls and the next tap activates one. They stay until a tap outside the group or any mouse press. A tap in a nested group shows the outer ones. A pan, slide-off or canceled touch is no tap, nor is a long press that shows a [`Tooltip`](tooltip.md) or opens a [`ContextMenu`](context_menu.md): it reveals and hides nothing.

## Edge cases

- Bevy UI has no group opacity, so the fade scales the alpha of every `BackgroundColor`, `BorderColor`, `TextColor`, `ImageNode` and `BoxShadow` color in the subtree. A color written meanwhile (a theme change) becomes the new base.
- While hidden, the subtree has `Pickable::IGNORE` (the original comes back). It is not `Visibility::Hidden`, so it stays in the tab order, and focus reveals it.
- A fade holds through frames with no time delta (a paused `Time<Virtual>`, an app's first `update`) and carries on when time runs.
- A control added or moved takes its group's state at once, without a fade.

## Tests

- `tests/headless/reveal.rs` (`a_reveal_control_*`, `a_hidden_reveal_control_*`, `focus_inside_a_group_*`, `an_open_popup_keeps_its_reveal_control_shown`, `a_theme_change_while_a_reveal_control_*`, `a_tap_in_a_nested_reveal_group_*`), unit tests in `src/reveal.rs`, `reveal_touch.ron` and `reveal_touch_long_press.ron` (`Reveal` screen). The overview's "Reveal" page.
