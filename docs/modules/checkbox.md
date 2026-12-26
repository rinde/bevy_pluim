# `checkbox.rs`

`Checkbox`: a box with a label that is on or off, over Bevy's headless `bevy::ui_widgets::Checkbox`.

Read this before changing `src/checkbox.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer, touch and buttons](../design/pointer-and-buttons.md), [keyboard focus and navigation](../design/keyboard-focus.md).

## Behavior

- `Checkbox::new(label)`: an 18 px box with a check mark, then the label. The whole node is one pointer target; its parts are `Pickable::IGNORE`.
- The state is Bevy's `Checked` on the widget; the app may spawn, insert or remove it. A click, a tap, Space or Enter (Bevy's) sends `ValueChange<bool>`, and a global observer inserts or removes `Checked` from it. A change by the app sends none.
- `Checkbox` is immutable. Inserting it again replaces the label and keeps `Checked` and the parts.
- Colors come from one function of checked, disabled, pressed and hovered (`look`): the row takes the hover and pressed fills of a button, a checked box `accent` with an `accent_text` mark and a `selection_ring` border, an unchecked one `card_surface` with a `text_tertiary` border, a disabled one `text_disabled`.
- A held checkbox looks at rest once every pointer pressing it has slid off, and pressed again when one slides back. `restyle_on_slide` ([`button.rs`](button.md)) repaints it for a finger, which changes no `Hovered`.
- One tab stop with the focus ring around box and label. `InteractionDisabled` stops pointer and keys and takes it out of the Tab order.
- `StaleToggles` and `on_value_change` are shared with [`Switch`](switch.md).
- `CheckboxRefs` (`frame()`, `mark()`, `label()`) names the parts.
- Accessibility: `Role::CheckBox` and the toggled and disabled states are Bevy's; the label is synced here.
- It owns these fields of its `Node`, also when the app brings the `Node`: `align_items` and `padding`. A value the app gave one at spawn is kept; every other field is the app's.

## Edge cases

- Bevy's checkbox toggles on any click, `Pressed` or not. [`primary_press.rs`](primary_press.md) holds back other buttons, and a press that a touch pan or a tooltip long press took over. While one pointer holds it, another's tap does nothing to it. Once that press is taken over or the box disabled, another's tap toggles it and the first pointer's lift does nothing.
- Not built: a mixed state, and a group over one `Selection`.

## Tests

- `tests/headless/checkbox.rs`: buttons, keys, app changes, relabeling.
- `checkbox_touch.ron`, `checkbox_accessibility.ron`, `checkbox_keyboard_and_buttons.ron`.
