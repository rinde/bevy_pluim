# `icon_button.rs`

`IconButton`: an icon-only button with sizes, tones and an optional toggle state.

Read this before changing `src/icon_button.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer, touch and buttons](../design/pointer-and-buttons.md).

## Behavior

- `IconButton::new(handle, name, size)`: a borderless `Button` of control radius with an `Icon` child (`IconButtonRefs`). An app observes `Activate`.
- Sizes: `Regular` 44 px (22 px icon), `Small` 30 px (16 px), `Large` 54 px (24 px). Small icons are secondary text until hovered.
- A pressed button that is not disabled shows `pressed_background` with a `TextPrimary` icon (`Warning` keeps its own colors). A pointer that arrives on a held one leaves it pressed, as does another pointer leaving it while the holder is on it. Once the holder has slid off, an arriving pointer only hovers it.
- `name` is the accessible label; a system keeps it, as Bevy clears a text-less button's label on add.
- Inserting `IconButton` again swaps icon, name or size.
- `IconButton` inserts a `Tooltip` with its name.
- It owns these fields of its `Node`, also when the app brings the `Node`: `justify_content` and `align_items`. A value the app gave one at spawn is kept; every other field is the app's.

## Toggle

- An optional immutable `ToggleState(bool)` makes it on/off: `Activate` inserts the flipped value, and an app can insert one too.
- On: `accent_subtle` background (`accent_subtle_hovered` hovered, as a `PushButton`), `AccentSubtleText` icon and a 2 px `accent_subtle_bar` child along the bottom edge (spawned with the first `ToggleState`), inset by the control radius to stay on the straight part.
- A pressed `Neutral` on button keeps the bar.
- Removing `ToggleState` restores the resting look and hides the bar.
- Accessibility: `toggled` follows `ToggleState`; without one there is no `toggled`.

## Tones

`with_tone(Tone)`, also the tone of a `Tool`:

- `Neutral` (default).
- `Warning`: `warning_background`, 1 px `warning_border`, `WarningText` icon and large shadow; hovered or on mixes 25 % of the border color into the background; on shows a 3 px `warning_border` bar. A 54 px warning button with a `Badge` is the warnings button.
- `Danger`: `danger_hover_text` icon when hovered; filled with `danger` and `DangerText` when on, without a bar.

## Edge cases

- Two inserts in one command flush build one set of parts, the last winning ([deferred construction](../conventions.md#deferred-construction-decides-at-run-time)).

## Tests

- `two_inserts_of_*_in_one_command_batch_*` in `tests/headless/`, `icon_button_accessible_toggle.ron`, `icon_button_touch_looks.ron`; `theme.rs`'s contrast guard covers every pressed icon.
