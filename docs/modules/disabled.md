# `disabled.rs`

Crate-private: passes a composite widget's `InteractionDisabled` on to its item buttons, and holds what the widgets share to draw a disabled entry.

Read this before changing `src/disabled.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [disabled widgets](../design/keyboard-focus.md#disabled-widgets).

## Behavior

- Covers every widget with a `RovingGroup`: `SegmentedControl`, `FilterChips`, `Toolbar`, `Gallery`, `LightDarkToggle` and `Menu`. A new one is covered without code of its own. `TabBar` has no `RovingGroup`, see [tab bar](tab_bar.md).
- Observers only, so nothing runs per frame: the group gaining or losing `InteractionDisabled`, and an item (`RovingItem`) being added.
- A `Menu` also disables the entries whose `MenuEntry::disabled` is set, see [menu](menu.md).
- An item it disabled carries `DisabledByOwner`, and only such an item is enabled again. Without the marker the component is the app's.

## Look

Each widget draws its own entries, in its module; the rules they share:

- An entry is disabled when it, or its widget, has `InteractionDisabled`.
- Text and icons use `text_disabled`, fainter parts (a chip's count, a key hint) a fainter shade of it.
- No hover or pressed look. The selected entry keeps what marks it.
- A picture or swatch with colors of its own is drawn at 40% opacity (`DISABLED_OPACITY`).
- `restyle_owner_on` restyles a widget when the component comes or goes on one of its entries, and `button::restyle_on` when it does on the widget.

## Edge cases

- The app inserting `InteractionDisabled` on a marked item takes it over: the marker goes. So `sync_disabled` inserts the component and the marker separately.
- The app removing it from an item of a disabled group gets it put back.
- `Pressed` is removed with it: a disabled Bevy `Button` never removes it itself.

## Tests

- `tests/headless/disabled.rs`: what a disabled widget does.
- `tests/headless/disabled_look.rs`: how it looks, for every selection widget.
