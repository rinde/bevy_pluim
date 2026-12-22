# `divider.rs`

`Divider`: a 1 px horizontal or vertical rule.

Read this before changing `src/divider.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Divider::horizontal()` / `vertical()`: a 1 px rule in `ThemeColors::divider`, stretching along the other axis unless the caller sets a length.
- `horizontal_scene()` / `vertical_scene()` are the same for `bsn!`.
