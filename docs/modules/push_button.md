# `push_button.rs`

`PushButton`: a label and optional icon; the reference widget to copy.

Read this before changing `src/push_button.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer, touch and buttons](../design/pointer-and-buttons.md).

## Behavior

- A label with an optional icon (a text glyph). **The reference widget to copy.**
- `ButtonSize::Compact`: 28 px high, 10 px side padding, 6 px radius, semibold 12 px label, no shadow (`Theme::compact_button_*`, `font_size_small`). `Regular` is the default.
- `IconPlacement::{Left, Right (default), Top, Bottom}` sets the icon's side through the `Node`'s flex direction; children are not respawned.
- Inserting a `PushButton` again changes a live button: the label text is set in place, the icon child updated, spawned or despawned (`PushButtonRefs` follows), observers registered once.
- `NoDefaultHover` (also honored by `ColorPushButton`) may be inserted or removed at any time; the button restyles.
- A pointer that arrives on a held button leaves it pressed, as does another pointer leaving it while the holder is on it. Once the holder has slid off, an arriving pointer only hovers it.
- Accessibility: the label is the text, not the icon (a combo's button is a combo box and has none).
- It stays separate from `IconButton`, which takes an image `Handle`, a name and `ToggleState`.
- It owns these fields of its `Node`, also when the app brings the `Node`: `justify_content` and `align_items`. A value the app gave one at spawn is kept; every other field is the app's.

## Tone

- `with_tone(Tone)` (`icon_button.rs`'s type); `Neutral` is the default. Inserting a value with another tone restyles the button.
- `Danger`: `warning_text` label and icon and a `warning_border` border on the usual background; on (a toggle), the `danger` fill with `danger_text`.
- `Warning`: `warning_background` fill (10% toward `warning_border` when hovered), `warning_border` border, `warning_text`; on, a `warning_text` fill with `warning_background` text.
- Pressed, `pressed_background` with `text_primary`, the tone's border kept. Disabled, the neutral disabled look.

## Toggle

- An optional immutable `ToggleState(bool)` (`icon_button.rs`'s type and `toggle_on_activate`): `Activate` flips it.
- On: `accent_subtle` background (`accent_subtle_hovered` hovered) with `accent_subtle_text` text. Pressed, on or not, `pressed_background` with `text_primary` text.
- `toggled` follows it; removing it restores the resting look.

## Tests

- `inserting_a_push_button_again_changes_its_text_in_place_and_keeps_its_label_in_step`, `a_push_button_gains_and_loses_its_icon_when_inserted_again`.
- `push_button_toggle.ron` (`Buttons` screen; its "Toggle" button is spawned last to keep the tab order). `ButtonNames` is the screen for button labels.
- `a_toned_push_button_keeps_its_tone_through_hover_press_and_a_new_theme`; the contrast of every tone and state is in `theme.rs`.
