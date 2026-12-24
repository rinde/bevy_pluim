# `confirm_dialog.rs`

`ConfirmDialog`: a [`Modal`](modal.md) with a title, a text and two buttons, which asks before an action is taken.

Read this before changing `src/confirm_dialog.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `commands.spawn((ConfirmDialog::new(title, text, confirm_label, cancel_label), ChildOf(ui_root)))`, plus `.dangerous()` for an action that cannot be taken back. The library adds no text of its own.
- The entity is also the `Modal`: it has `ModalState`, `ModalRefs` and the stacking, backdrop and focus of any modal. A new one is open; `ModalState::Closed` in the spawn builds it hidden, and inserting `ModalState::Open` asks again.
- The panel has no close button. The text is a `Label` in its body; the footer holds cancel, then confirm, right-aligned, wrapping if the labels are long.
- `ConfirmDialogRefs` names `text()`, `cancel()` and `confirm()`.
- Immutable: a new value updates title, text, labels and the confirm button's tone in place. A changed `dangerous` moves the starting focus the next time the focus is placed, not at once.

## Answers

- `ConfirmAnswered { entity, confirmed }` is triggered once per opening, after the dialog closed: confirm says yes; cancel and Escape say no. A click or tap on the backdrop does nothing.
- Nothing is triggered when the app closes or despawns the dialog. It never despawns itself.
- Observe `ConfirmAnswered`, not `ModalClosed`, which only Escape triggers here.

## Focus

- Starts on confirm, or on cancel when `dangerous`; Enter and Space activate the focused button.
- Unlike in a plain modal, a press on nothing focusable leaves the focus on its button, and a focus cleared or moved outside returns to the starting button (but stays on a [toast's button](toast.md#action-and-close-button)).
- Closing returns the focus to where it was, as a `Modal` does.

## Look and accessibility

- The panel is a `Role::AlertDialog` marked modal, named by its title and described by its text.
- A long text wraps and, in a low window, scrolls while the buttons stay in view. Tab then reaches the body, and the keys [scroll it](scroll_area.md#keyboard); a press in it moves the focus there from the button.
- The confirm button of a dangerous action has [`Tone::Danger`](push_button.md#tone).

## Tests

- `tests/headless/confirm_dialog.rs`: answers, focus, stacked dialogs, accessibility, a second insert.
- `WidgetsSetup::ConfirmDialog` and `tests/ron/confirm_dialog_*.ron`: keyboard, touch, the low window.
