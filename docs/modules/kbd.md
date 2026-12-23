# `kbd.rs`

`Kbd`: a display-only key cap.

Read this before changing `src/kbd.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Kbd::new("Esc")`: a display-only key cap, a box with `border` and `text_secondary` caption text; it has no theme slots of its own.
- Accessibility: `Role::Label` with the key as value.
- Immutable: insert a new value to change the key.
- It owns these fields of its `Node`, also when the app brings the `Node`: `min_width`, `padding`, `border`, `border_radius`, `justify_content`, `align_items` and `flex_shrink`. A value the app gave one at spawn is kept; every other field is the app's.

## Edge cases

- Empty text keeps the empty box.
