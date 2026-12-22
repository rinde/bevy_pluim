# `button.rs`

Crate-private state, marker restyle and accessibility shared by the button widgets.

Read this before changing `src/button.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer, touch and buttons](../design/pointer-and-buttons.md).

## Details

For `PushButton`, `IconButton`, `Link` and `ColorPushButton`. Each keeps its own color function, tones, sizes and children: there is no generic button.

- `ButtonState::new(disabled, pressed, hovered, toggle)` is what a color function takes, from the components in a `theme_*` system and from the `MouseEvent` in a hover observer. A button that is no toggle passes `None`, and one with `NoDefaultHover` passes `false` for `pressed` and `hovered`.
- `changes_look(kind)` says which `MouseKind`s restyle: a `Click` or a `Drag` does not.
- `restyle_on::<Widget, Marker, _>(app, theme_system)` runs the theme system for a widget when the marker is inserted or removed (`InteractionDisabled`, `NoDefaultHover`, `ToggleState`).
- `sync_button` writes the accessible name and the toggled state on a difference only; `sync_toggle_buttons` is the system that does so for `PushButton` and `IconButton` (`ButtonName`), also when a `ToggleState` is removed.
- `OwnsAccessibility` marks a button whose owner writes its accessibility node, so the button widgets leave it alone. `ComboButton` and `ColorPaletteComboButton` require it.

A pressed toggle looks pressed whether it is on or not: `PushButton` and a `Neutral` `IconButton` both show `selected_hovered_item` (`a_pressed_toggle_that_is_on_looks_pressed_on_both_buttons` in `tests/headless.rs`). A `Warning` button and an on `Danger` button keep the fill of their tone.
