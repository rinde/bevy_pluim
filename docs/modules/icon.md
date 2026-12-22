# `icon.rs`

`Icon`: an app-provided image tinted with a theme role.

Read this before changing `src/icon.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Icon::bundle(handle, size)` / `bundle_with_color`: an `ImageNode` from an app-provided white-on-transparent image, tinted with the `IconColor` theme role (`TextPrimary` by default).
- `Icon` is immutable: a widget changes the role by inserting `Icon` again.
