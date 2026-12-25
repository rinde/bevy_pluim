# `lib.rs`

`WidgetsPlugin` (the one plugin an app adds), `UiRoot`, and the crate-private `MouseEvent` every widget reacts to.

Read this before changing `src/lib.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer, touch and buttons](../design/pointer-and-buttons.md).

## Behavior

- `WidgetsPlugin`: the one plugin an app adds. `UiRoot`: the UI root marker, on a parentless node, spawned so or detached later; a node that gets a parent or loses its `Node` loses it, with the `Name` and `TabGroup` it brought but not the app's. A non-modal `TabGroup` of the app directly under the root is [not supported](../design/keyboard-focus.md#tab-groups-of-the-app). No root is fine; a `UiRoot` added while there is another logs an error in `Last` ([`UiRoot`](../design/pointer-and-buttons.md#uiroot); tests in `tests/logs.rs`).
- `MouseEvent` (crate-private): an entity, its pointer and a `MouseKind` that carries the button and, for a `Drag`, the distance, for a press or a click, the camera and depth of its hit, and the pointer's position (zero for the events the library makes itself). For an `Out`, it also says whether another pointer presses the entity and is still on it, so that `pressed_while` keeps the pressed look. `Cancel` says whether the system or a widget caused it. `pressed()` is false for a press the widget rejects ([`primary_press.rs`](primary_press.md)). `touch()`, `hovered()` and `hovered_over()` (which keeps a resting mouse's hover for a finger's event) are derived ([touch](../design/pointer-and-buttons.md#touch-793-795)).
- The observers here produce it; widgets observe `MouseEvent`, not raw pointer events.
- `track_hold` puts `Pressed` on a held `ItemView` and takes it off when the press ends ([held rows](../design/pointer-and-buttons.md#held-rows-and-swatches)).
- `HoverLock` (crate-private) is on during a `NumericStepper` scrub, so no other control highlights: `MouseKind::Over` is dropped, and a look reads `Hovered` through `HoverLock::hovered`, which is false. A `RevealGroup` reveals nothing new, but keeps what it shows. When the lock is released (the lift, or the stepper being disabled), `restore_hover` shows hover again on what the mouse rests on: it inserts each true `Hovered` again (for the looks on `Changed<Hovered>`) and sends `MouseKind::Over` to what is in the mouse's hover map.
- `repaint_lost_press` sends the `Cancel`, and for a resting mouse the `Over`, that repaint a node whose press [`primary_press.rs`](primary_press.md) let go.
- `end_press` lets a widget take a press over: it removes `Pressed` and sends a `Cancel` from the pressed node up to a last node, and mutes a headless checkbox among them ([`primary_press.rs`](primary_press.md)).
