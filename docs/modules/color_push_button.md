# `color_push_button.rs`

`ColorPushButton`: a button showing a color square.

Read this before changing `src/color_push_button.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer, touch and buttons](../design/pointer-and-buttons.md).

## Details

`ColorPushButton { color }` (`ColorPushButton::new(color)`): a button showing a color square. It is immutable: insert a new value to change the color, and the square, its contrast border (the color lightened when dark, darkened when light) and the accessible name follow. The square is built once (`ColorSquareRef`), also for two inserts in one command batch, and is `Pickable::IGNORE`; do not write its colors, the next insert or theme change overwrites them.

Its accessible name is the name of its color (same rule as a swatch), set by `sync_accessibility` when the color changes or Bevy resets the node. A `ColorPaletteCombo`'s button is not named, its color is its value instead.

The background follows `background_for` from the disabled, `Pressed` and `Hovered` state, with the colors of a `PushButton`; a disabled one has its border in `text_disabled`. `NoDefaultHover` keeps it at rest under the pointer (the palette combo colors its own button).

Tests: `tests/headless.rs` (`*color_push_button*`), `tests/ron/color_push_button_*.ron`.
