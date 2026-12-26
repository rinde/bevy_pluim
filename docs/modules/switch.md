# `switch.rs`

`Switch`: a track with a sliding thumb for a setting that is on or off, over Bevy's headless `bevy::ui_widgets::Checkbox`.

Read this before changing `src/switch.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer, touch and buttons](../design/pointer-and-buttons.md), [keyboard focus and navigation](../design/keyboard-focus.md).

## Behavior

- `Switch::new(label)`: a 36 by 20 px track with a 12 px thumb, and no text: `label` is the accessible name. Made for the control slot of a [`SettingRow`](setting_row.md). The whole node (44 by 28 px) is one pointer target; its parts are `Pickable::IGNORE`.
- The state, the event and the pointer guard are those of [`Checkbox`](checkbox.md): Bevy's `Checked` on the widget, `ValueChange<bool>` on a click, a tap, Space or Enter, none on a change by the app, and [`primary_press.rs`](primary_press.md).
- `Switch` is immutable. Inserting it again replaces the name and keeps `Checked` and the parts.
- On and off differ by the side the thumb is on, so color is not needed.
- Colors come from one function of checked, disabled, pressed and hovered (`look`), with the slots of a checkbox: the thumb is `accent_text` on an `accent` track when on, `text_tertiary` on `card_surface` when off.
- A held switch whose pointers have slid off looks at rest, as a checkbox does.
- One tab stop with the focus ring around the node. `InteractionDisabled` stops pointer and keys and takes it out of the Tab order.
- `SwitchRefs` (`track()`, `thumb()`) names the parts.
- Accessibility: the node has `Role::Switch`, not the checkbox role of the headless widget; the name is synced here; the toggled and disabled states are Bevy's.
- It owns these fields of its `Node`, also when the app brings the `Node`: `width`, `height`, `flex_shrink`, `padding` and `border_radius`. A value the app gave one at spawn is kept; every other field is the app's.

## The slide is drawn by `UiTransform`

- The thumb's `Node` stays at the off end; `UiTransform.translation.x` eases to the on end and back, at the rate of the [indicator](indicator.md), so a slide runs no layout.
- Only a thumb on its way has the crate-private `Sliding` marker, so idle switches cost nothing per frame.
- A thumb that is not laid out (a new or a hidden switch) goes to its goal at once: the restyle writes it there, since the thumb of a new switch may be laid out before the next slide. An observer restyles on `Checked`, so one inserted just after the switch snaps too.
- A switch hidden mid-slide ends its slide on the next frame.

## Tests

- `tests/headless/switch.rs`: snapping, relabeling, batched inserts.
- `a_switch_thumb_slides_by_transform_and_leaves_its_node_alone` and `a_switch_that_is_new_and_on_does_not_slide_in` in `tests/scenarios/switch.rs`.
- `switch_touch.ron`, `switch_accessibility.ron`, `switch_keyboard_and_looks.ron`.
