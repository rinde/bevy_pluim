# `modal.rs`

`Modal`: a `Panel` centered on a dimmed backdrop that covers the window.

Read this before changing `src/modal.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `commands.spawn((Modal::new(panel), ChildOf(ui_root)))`. Spawn it under the UI root: parentless it would become a second `UiRoot`.
- A new modal is open. `ModalState::Closed` / `Open` (immutable) closes and reopens it; `Closed` in the spawn builds it hidden. It never despawns itself.
- `Modal` is immutable: a new one updates the panel in place and keeps the app's contents.
- `ModalRefs::panel()` names the `Panel`, whose `PanelRefs` name body, strip and footer. The refs exist once the commands are applied.
- It owns these fields of its `Node`, also when the app brings the `Node`: `position_type`, `left`, `top`, `width`, `height`, `justify_content`, `align_items` and `padding`. A value the app gave one at spawn is kept; every other field is the app's.

## Closing

- Escape and the panel's close button (shown when it has a `close_icon`) insert `ModalState::Closed` and trigger `ModalClosed` once; don't observe `PanelClosed` too. Nothing is triggered when the app closes or despawns the modal.
- A click or tap on the backdrop does not close it, since a stray press would throw away a dialog's input. An app can observe the pointer on the modal.
- An Escape a widget inside uses first (a `TextField`, a focused popup, a `Popover`) does not reach the modal. With a combo popup open inside, an Escape that does reach it closes the popups only.
- Closing hides the modal, which closes the popups inside, as [any hidden combo](popup.md#closing) does.

## Pointer and touch

- A `FixedNode` the size of the window that blocks picking, so nothing behind is hovered, pressed, panned or wheeled.
- `GlobalZIndex` 900, one more per stacked modal: above the app's UI, below popups (1000), toasts (1100) and tooltips (1150).
- Opening closes every combo popup open outside it; a popover outside closes as the focus leaves it.

## Focus

- A modal `TabGroup`: Tab and Shift+Tab cycle inside, and the UI root's group skips it.
- The one exception is the [buttons of the showing toasts](toast.md#action-and-close-button), which join the cycle of the top modal after its own stops. `tab_through_toasts` takes Tab at the modal or the toast, only where it would pass from one to the other, so a widget that keeps Tab for itself still gets it first.
- A `TabGroup` of the app inside is [not supported](../design/keyboard-focus.md#tab-groups-of-the-app): in the panel, Tab does not reach its controls.
- Opening remembers `InputFocus` and moves it to the panel. Closing or despawning restores it, unless the app moved it elsewhere, and clears it if that entity is gone.
- While a modal shows, focus cleared or set outside the top one is moved back to its panel before keys are dispatched; a button of a toast beside it keeps it.
- A press on something that takes no focus focuses the panel, except in a popup (`Float`).
- A long body with nothing focusable is a tab stop that the keys [scroll](scroll_area.md#keyboard); a press in it focuses it.
- A [`ConfirmDialog`](confirm_dialog.md) starts on one of its buttons instead (`InitialFocus`), returns a lost focus there and keeps it on a press.

## Look and accessibility

- The backdrop is `ThemeColors::backdrop`, translucent, so the theme editor does not offer it.
- The panel is 380 px wide, at most the window less 10 px a side; its body shrinks and scrolls in a low window.
- The panel is a `Role::Dialog` marked modal, labeled by its title.

## Tests

- `WidgetsSetup::Modal` and `tests/ron/modal_*.ron`; `tests/headless/modal.rs` for despawning, stacked modals, a second insert, the dialog node and popups behind.
