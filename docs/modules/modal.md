# `modal.rs`

`Modal`: a `Panel` centered on a dimmed backdrop that covers the window.

Read this before changing `src/modal.rs`. When the module's behavior changes, update this file in the same PR.

## Details

**Use.** `commands.spawn((Modal::new(panel), ChildOf(ui_root)))`. A new modal is open; `ModalState::Closed` / `Open` (an immutable component) closes and reopens it, and `ModalState::Closed` in the spawn builds it hidden. The modal does not despawn itself. `Modal` is immutable: inserting a new one updates the panel in place and keeps the app's contents. `ModalRefs::panel()` names the `Panel`, whose `PanelRefs` name the body, strip and footer; the refs exist after the commands have applied, as a panel's do. Spawn it under the UI root, not parentless (it would become a second `UiRoot`).

**Closing.** Escape and the panel's close button (there is one when the panel has a `close_icon`) insert `ModalState::Closed` and trigger `ModalClosed` on the modal, once. The app does not observe `PanelClosed` as well. Nothing is triggered when the app closes or despawns the modal. **A click or tap on the backdrop does not close it**: a stray press would throw away what was entered in a dialog, and an app that wants that can observe the pointer on the modal itself. An Escape that a widget inside uses first (a `TextField`, a popup that has the focus) does not reach the modal. While a combo popup inside is open, an Escape that does reach it (from the combo's button or any other widget) closes the popups and leaves the modal open. Closing the modal, however it is done, closes the popups inside it, which its `Display::None` would not hide.

**Pointer and touch.** The modal is a `FixedNode` as large as the window, so it follows the window, and it blocks picking, so nothing behind it is hovered, pressed, panned or wheeled. Its `GlobalZIndex` is 900 (one more for each modal opened over another): above the app's UI, below popups and tooltips (1000, so those inside show above it) and toasts (1100). Opening a modal closes every `Combo`, `FilterCombo` and `ColorPaletteCombo` popup open outside it, which would otherwise sit above the backdrop.

**Focus.** The modal is a modal `TabGroup`, so Tab and Shift+Tab cycle inside it and the UI root's group skips it. Opening remembers the `InputFocus` and moves it to the panel (the dialog itself, so it is announced and the first Tab goes to its first control). Closing, or despawning, puts it back, unless the app has moved it outside the modal by then, and clears it if that entity is gone. While a modal shows, a focus that is cleared or set outside the top one is moved back to its panel before keys are dispatched: an app's own popup or field outside the modal cannot take the keyboard. A press on something that takes no focus focuses the panel, as a click-away does elsewhere (a `TextField` commits), except in a popup (`Float`), whose list keeps the focus.

**Look and accessibility.** The backdrop is `ThemeColors::backdrop`, translucent, so the theme editor does not offer it. The panel is 380 px wide, at most the window less 10 px on each side, and its body shrinks and scrolls when the window is too low. The panel is a `Role::Dialog` marked modal, labeled by its title.

Tests: `WidgetsSetup::Modal` and `tests/ron/modal_*.ron`; `tests/headless.rs` for despawning, stacked modals, a second insert, the dialog node and popups behind.
