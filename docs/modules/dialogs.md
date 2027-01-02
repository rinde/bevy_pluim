# `bevy_pluim_dialogs`

A second crate of the workspace (`crates/bevy_pluim_dialogs`). It does not
depend on `bevy_pluim` and `bevy_pluim` does not depend on it: an app adds it
on its own. Lints, edition and `publish` come from the workspace.

## API

Four `async` functions, each taking a plain options struct and returning a
`Send` future; the app spawns it on a task pool and polls the `Task` without
blocking a frame (see the `dialogs` example).

- `open_file(OpenOptions) -> Option<PathBuf>`: title, `FileFilter`s (name and
  `FileType`s) and a start folder.
- `save_file(SaveOptions) -> Option<PathBuf>`: the same plus a suggested file
  name.
- `export_file(ExportOptions) -> io::Result<bool>`: title, the file to export
  and a start folder. Copies an existing file to the place the user picks and
  leaves the original: `true` when copied, `false` when the user cancels or the
  picker cannot be shown. The app writes the file before calling it, so the
  export is the same on every platform. A missing file, or a path that is not a
  file, is an error and no picker is shown. The answer is no path, since on iOS
  the app cannot read the destination without security-scoped access.
- `ask(Question) -> Answer`: title, text, a `Level` (info, warning) and Yes/No
  buttons.

A `FileType` is `Extension` (leading dots are ignored; it may be compound, such
as `tar.gz`) or `Identifier` (a type identifier such as `com.example.map`),
never guessed from the text. Only iOS can use an identifier, so give an
extension next to it for the file to be pickable on every platform.

`Question::safe_answer` is part of the API: the answer given when the dialog
is dismissed without a choice or cannot be shown. The UIKit backend styles
that button as cancel.

Futures rather than `Task`s: making a `Task` needs an initialised pool
(`IoTaskPool::get` panics otherwise), which is the app's concern.

## Backends

- Desktop: rfd 0.18 (`AsyncFileDialog`, `AsyncMessageDialog`). The
  `xdg-portal` feature, on by default, makes rfd use the desktop portal on
  Linux instead of GTK.
- `target_os = "ios"`: UIKit through `objc2-ui-kit` and
  `objc2-uniform-type-identifiers` (iOS targets only, with only the features
  `Cargo.toml` names). rfd is not a dependency there (it has no iOS backend).
  `src/uikit.rs` holds it; `unsafe_code = "forbid"` stays, since
  `define_class!` and the safe bindings need no `unsafe` of ours. Every dialog is
  built and presented on the main queue (`dispatch2`), and the `async`
  function waits on a small channel (`src/oneshot.rs`) that the dialog's block
  or delegate completes, so nothing blocks while it is up. Presenting is from
  the topmost view controller of the key window's root that is not being
  dismissed. A dialog that cannot be presented (there is no such controller, or
  UIKit refuses), or is released unanswered, answers `None` / the safe answer.
  A document picker may have no presenting controller right after it is
  presented and still show (seen on an iPad), so that does not mean refused: its
  delegate is kept, and only if it still has neither a presenting controller nor
  a view in a window after 3 seconds is it dropped, answering `None`.
  - `ask`: `UIAlertController` (alert style), a Yes and a No action. The safe
    answer's action is `Cancel`; the other is `Destructive` for a `Warning`.
  - `open_file`: `UIDocumentPickerViewController` for opening content types, as
    a copy: the system copies the picked file into the app's temporary folder,
    so the path answered is readable without
    `startAccessingSecurityScopedResource`, and the app owns the copy. Picks one
    file. The start folder is `directoryURL`. A delegate class
    (`BevyPluimDocumentPickerDelegate`, no ivars) completes it; the picker holds
    its delegate weakly, so the delegates wait in a thread-local until they
    answer.
  - `save_file`: iOS has no save picker over an app's own folder, so a
    `UIAlertController` with a text field prefilled with `file_name` and Save and
    Cancel buttons. The answer is the start folder (`std::env::temp_dir()` when
    none) joined with the typed name and the first extension of the filters
    (unless the name ends with it); a `/` in the name becomes `_`; an empty
    name is a cancel. The app writes the file.
  - `export_file`: `UIDocumentPickerViewController` for exporting the file's URL
    as a copy, under the file's own name, with the same delegate as
    `open_file`. The system writes the copy and reports its own failures, so
    the only error here is the missing source file.
  - Types: an `Identifier` is one the app declares in its `Info.plist`
    (`UTExportedTypeDeclarations` or `UTImportedTypeDeclarations`), or one of
    the system's, looked up with `UTType::typeWithIdentifier`. An `Extension`
    is mapped with `UTType::typeWithFilenameExtension`; the picker matches a
    file by its last extension, so `tar.gz` offers every `gz` file (the save
    dialog still appends `.tar.gz`). Unknown types are skipped; with none left
    the picker offers `public.item` (any file). Button titles are English.

On desktop `export_file` is rfd's save picker suggesting the file's name,
followed by a copy of the contents (safe when the user picks the file itself);
a failed write is its error.

rfd takes extensions only, so desktop leaves identifiers out, along with
leading dots and empty extensions. A filter left with no extension is omitted:
when it was the only one, the picker offers any file.

## Tests

Unit tests in `src/lib.rs`: the filters rfd is given, building the rfd dialogs from
options, the export's source check, suggested name and copy, and that the
futures are `Send`. The logic around the UIKit dialogs is
plain and compiled for tests on every host: `src/mapping.rs` (the types the
picker is given, the save path from a typed name, the answer of a
button, the controller to present from) and `src/oneshot.rs` (the channel). The dialog itself is
checked by hand with `cargo run -p bevy_pluim_dialogs --example dialogs`:
its Open, Save, Export and Question buttons (or `O`, `S`, `E`, `Q`) open each
dialog and the answers go to the log.

The UIKit dialogs are checked in the iOS Simulator with `just ios-dialogs`
(macOS with Xcode; an optional argument names the simulator, by default the
first available iPhone). It builds the example for `aarch64-apple-ios-sim`,
bundles it with `ios/Info.plist`, signs it ad hoc, boots the simulator,
installs and launches it, and streams the app's log, where the answers
appear (Bevy logs to the unified log on iOS, not to stdout). On iOS the
example makes its window fill the screen, since an alert is centered in the
window and Bevy's default 1280 x 720 window reaches past the screen, and it
passes no start folder, as an app's working directory there is `/`. The
buttons are needed there: winit passes iOS key presses only as text, without a
`KeyCode`. To try the picker's filter, put files in the simulator's Files app.

`just check-ios` checks the crate for `aarch64-apple-ios` and
`aarch64-apple-ios-sim`; `just ci` runs it on macOS hosts.
