# `color_push_button.rs`

`ColorPushButton`: a button showing a color square.

Read this before changing `src/color_push_button.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer, touch and buttons](../design/pointer-and-buttons.md).

## Behavior

- `ColorPushButton { color }` (`ColorPushButton::new(color)`): a button showing a color square. Immutable: insert a new value to change the color; the square, its contrast border (lighter for a dark color, darker for a light one) and the accessible name follow.
- The square is built once (`ColorSquareRef`), also for two inserts in one batch, and is `Pickable::IGNORE`. Do not write its colors: the next insert or theme change overwrites them.
- The accessible name is the color's name (as for a [swatch](color_palette.md)), set by `sync_accessibility` when the color changes or Bevy resets the node. A `ColorPaletteCombo`'s button has no name; its color is its value.
- The background follows `background_for` of the disabled, `Pressed` and `Hovered` state, with the colors of a `PushButton`. A pointer that arrives on a held button leaves it pressed, as does another pointer leaving it while the holder is on it. Once the holder has slid off, an arriving pointer only hovers it. Disabled, the border is `text_disabled`.
- `NoDefaultHover` keeps it at rest under the pointer (the palette combo colors its own button).
- It owns these fields of its `Node`, also when the app brings the `Node`: `justify_content` and `align_items`. A value the app gave one at spawn is kept; every other field is the app's.

## Tests

- `tests/headless/color_push_button.rs` (`*color_push_button*`), `tests/ron/color_push_button_*.ron`.
