# `context_menu.rs`

`ContextMenu`: opens a `Menu` on a node with a secondary click, a long press or the menu key.

Read this before changing `src/context_menu.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer and buttons](../design/pointer-and-buttons.md#touch-793-795), [popups](../design/popups.md#a-context-menu-is-a-popover-opened-at-a-point).

## Behavior

- `ContextMenu::new(menu)` on a node names a [`Menu`](menu.md) in a closed [`Popover`](popover.md), spawned as any popover is (under the UI root, not inside the node). Many nodes may name one menu. It opens for the node and everything in it; the nearest `ContextMenu` counts.

  ```rust,ignore
  commands.spawn((List, ContextMenu::new(menu), selection));
  // In the menu's `MenuActivated` observer:
  let item = targets.get(chosen.entity)?.item();
  ```

- A secondary click opens it at the pointer. A finger held `TOOLTIP_DELAY_SECS` without moving opens it where the finger went down, and the lift activates, picks and closes nothing, also on a node under the finger outside the `ContextMenu` node. A finger that moves past the drag threshold pans as before and opens nothing.
- The menu key and Shift+F10 open it at the bottom left corner of the focused node, or of the active row of a focused list.
- `fit_at_point` keeps it in the window.
- `ContextTarget` on the `Menu` says what it was opened on: `node()`, the one with the `ContextMenu`, and `item()`, the item of the row of a `List` or `VirtualList`. It is set before the menu shows, so an observer of its insert can adjust the entries. It stays after the menu closes, as `MenuActivated` comes after, and is removed when the popover is opened some other way.
- It closes as a [`Menu`](menu.md) does. A press on the node closes it too.
- No menu opens with `InteractionDisabled` on the nearest node with a `ContextMenu` (an outer one does not take over), from a point inside the menu's own popover, or when `menu` is no `Menu` in a `Popover` (which logs an `error!`).

## Edge cases

- Picking sends an event to every node under the pointer (a row and its non-blocking `List`); the front-most one counts, so a click is noted and opened in `Update`.
- A `Tooltip` at or inside the node gets no long press, and its popup goes when the menu opens.
- A long press on a `TabBar` tab does not select it.
- A lift or cancel of the finger ends the wait, also when no node is told, as of a tap within one frame (`FingerLifted`, [`primary_press.rs`](primary_press.md)).
- A long press that opens the menu takes the drag of every `Slider`, `NumericStepper` and scroll bar under the finger, also one that is, is in or is around the node: each goes back to its value from before the press (`DragTaken`, see [`scrolling.md`](../design/scrolling.md)) and that finger drags nothing until it lifts. Steps already made by holding a stepper's - or + stay.
- A secondary click on a `List` row does not pick it. A header row of a `List` or `VirtualList` (one of its [`VirtualListHeaders`](virtual_list.md#header-rows)), and the background of a list, give no item.
- A virtual list's active row that is scrolled out of view still gives its item; the menu then opens at the list's corner.
- On a row of a combo popup, the menu draws above the popup and a press in it keeps the combo open.
- Submenus are not built.

## Tests

- `tests/headless/context_menu.rs`: a plain node, `List` and scrolled `VirtualList` rows, `VirtualList` header rows, a `Tooltip` node, taps and moving fingers, a button beside the node under the finger, a press lost in one frame, also on a plain node, the drag of a slider, stepper and scroll bar, the keys.
- `WidgetsSetup::ContextMenu` and `tests/ron/context_menu_*.ron`: pointer, finger and keyboard.
