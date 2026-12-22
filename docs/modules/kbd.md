# `kbd.rs`

`Kbd`: a display-only key cap.

Read this before changing `src/kbd.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Kbd::new("Esc")`: a display-only key cap, a box with `border` and `text_secondary` caption text; it has no theme slots of its own.
- Accessibility: `Role::Label` with the key as value.
- Immutable: insert a new value to change the key.

## Edge cases

- Empty text keeps the empty box.
