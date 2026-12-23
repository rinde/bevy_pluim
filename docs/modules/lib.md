# `lib.rs`

`WidgetsPlugin` (the one plugin an app adds), `UiRoot`, and the crate-private `MouseEvent` every widget reacts to.

Read this before changing `src/lib.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer, touch and buttons](../design/pointer-and-buttons.md).

## Behavior

- `WidgetsPlugin`: the one plugin an app adds. `UiRoot`: the UI root marker.
- `MouseEvent` (crate-private): an entity, its pointer and a `MouseKind` that carries the button and, for a `Drag`, the distance, and, for a press, the camera and depth of its hit. `Cancel` says whether the system or a widget caused it. `touch()` and `hovered()` are derived ([touch](../design/pointer-and-buttons.md#touch-793-795)).
- The observers here produce it; widgets observe `MouseEvent`, not raw pointer events.
- `HoverLock` (crate-private) is on during a `NumericStepper` scrub, so no other control highlights: `MouseKind::Over` is dropped, and a look reads `Hovered` through `HoverLock::hovered`, which is false. A `RevealGroup` reveals nothing new, but keeps what it shows. A control left under the pointer at the lift may stay at rest until the pointer enters it again.
- `end_press` lets a widget take a press over: it removes `Pressed` and sends a `Cancel` from the pressed node up to a last node.
