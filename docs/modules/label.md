# `label.rs`

`Label`: themed text in the styles of the type scale.

Read this before changing `src/label.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Label::{Title, Regular, Secondary, Caption, Overline}` (`Label::header` is also `Title`), sized and colored from the theme's type scale and text slots.
- `Overline` is upper case, semibold, with 0.5 px letter spacing.
- It requires Bevy's `ui::widget::Label`, so it is a `Role::Label` node with its text as value; the hook inserts that marker again so a new `Label` updates the value.
- Immutable (like `Kbd`, `Pill`, `Toast` and `Badge`): insert a new value to change it.
- A restyle writes `TextFont`, `TextColor` and `LetterSpacing` only on a difference.
- A `Label` in a disabled entry (a gallery card's second line) carries the crate-private `DisabledLabel` and uses `text_disabled`.

## Edge cases

- Empty text keeps the node and its styling.

## Tests

- `restyling_text_widgets_*` in `tests/headless/theme.rs`; `compile_fail` doctests pin the immutability.
