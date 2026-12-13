# `bevy_pluim_dialogs`

A second crate of the workspace (`crates/bevy_pluim_dialogs`). It does not
depend on `bevy_pluim` and `bevy_pluim` does not depend on it: an app adds it
on its own. Lints, edition and `publish` come from the workspace.

## API

Three `async` functions, each taking a plain options struct and returning a
`Send` future; the app spawns it on a task pool and polls the `Task` without
blocking a frame (see the `dialogs` example).

- `open_file(OpenOptions) -> Option<PathBuf>`: title, `FileFilter`s (name and
  extensions) and a start folder.
- `save_file(SaveOptions) -> Option<PathBuf>`: the same plus a suggested file
  name.
- `ask(Question) -> Answer`: title, text, a `Level` (info, warning) and Yes/No
  buttons.

`Question::safe_answer` is part of the API: the answer given when the dialog
is dismissed without a choice or cannot be shown. The iOS stand-in uses it, and
the UIKit backend (#860) can use it for the cancel style.

Futures rather than `Task`s: making a `Task` needs an initialised pool
(`IoTaskPool::get` panics otherwise), which is the app's concern.

## Backends

- Desktop: rfd 0.18 (`AsyncFileDialog`, `AsyncMessageDialog`). The
  `xdg-portal` feature, on by default, makes rfd use the desktop portal on
  Linux instead of GTK.
- `target_os = "ios"`: rfd is not a dependency (it has no iOS backend). Pickers
  answer `None`; a question answers its `safe_answer`.

Filters are normalised before they reach rfd: leading dots and empty
extensions are dropped, and a filter left with no extension is omitted.

## Tests

Unit tests in `src/lib.rs`: filter normalisation, the stand-in's answers (the
`stand_in` module is compiled for tests on every host), building the rfd
dialogs from options, and that the futures are `Send`. The dialog itself is
checked by hand with `cargo run -p bevy_pluim_dialogs --example dialogs`
(`O` open, `S` save, `Q` question).

`just check-ios` checks the crate for `aarch64-apple-ios` and
`aarch64-apple-ios-sim`; `just ci` runs it on macOS hosts.
