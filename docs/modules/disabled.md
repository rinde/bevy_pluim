# `disabled.rs`

Crate-private: passes a composite widget's `InteractionDisabled` on to its item buttons.

Read this before changing `src/disabled.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [disabled widgets](../design/keyboard-focus.md#disabled-widgets).

## Behavior

- Covers every widget with a `RovingGroup`: `SegmentedControl`, `FilterChips`, `Toolbar`, `Gallery` and `LightDarkToggle`. A new one is covered without code of its own. `TabBar` has no `RovingGroup`, see [tab bar](tab_bar.md).
- Observers only, so nothing runs per frame: the group gaining or losing `InteractionDisabled`, and an item (`RovingItem`) being added.
- An item it disabled carries `DisabledByOwner`, and only such an item is enabled again. Without the marker the component is the app's.

## Edge cases

- The app inserting `InteractionDisabled` on a marked item takes it over: the marker goes. So `sync_disabled` inserts the component and the marker separately.
- The app removing it from an item of a disabled group gets it put back.
- `Pressed` is removed with it: a disabled Bevy `Button` never removes it itself.

## Tests

- `tests/headless/disabled.rs`.
