# `spinner.rs`

`Spinner`: a turning ring that shows something is busy.

Read this before changing `src/spinner.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Spinner::new("Loading")`: a ring with a gap of a quarter that turns clockwise once a second. The text is the name for screen readers; the library adds no English text.
- `with_size(px)` sets the width and height in logical pixels, as for an `Icon` (16 by default). `with_color(IconColor)` picks the theme role (`TextPrimary` by default).
- Immutable: insert a new value to change it.
- It takes no input (`Pickable::IGNORE`) and is no tab stop.
- Accessibility: `Role::ProgressIndicator` with the name and no value, set again after Bevy turns the `ImageNode` into an unnamed image.
- The ring turns through `UiTransform::rotation`, so no `Node` changes and no layout runs. The angle follows `Res<Time>`: all spinners turn in step, and a paused virtual time stops them.
- Only shown spinners are turned: a private marker follows `Visibility` and `Display::None` of the node and its ancestors (from `focus.rs`'s hidden changes).
- The ring is one image from `glyph_images.rs`, 128 pixels with mip levels down to 8 and a linear sampler, so it is sharp up to 64 logical pixels at a scale factor of 2 and smooth when small.
- It owns `width` and `height` of its `Node` (set from `size`) and `flex_shrink` (0 unless the app set one); every other field is the app's.

## Edge cases

- An app that draws only on events must ask for redraws while a spinner shows.
- Without `Assets<Image>` it has no ring until inserted again.

## Tests

- `tests/headless/spinner.rs`; `tests/ron/spinner_is_named_and_follows_theme.ron`.
- The `Spinners` scenario screen.
