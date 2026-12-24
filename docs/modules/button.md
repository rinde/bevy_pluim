# `button.rs`

Crate-private state, marker restyle and accessibility shared by the button widgets.

Read this before changing `src/button.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer, touch and buttons](../design/pointer-and-buttons.md).

## Behavior

Used by `PushButton`, `IconButton`, `Link` and `ColorPushButton`. Each keeps its own color function, tones, sizes and children: there is no generic button.

- `ButtonState::new(disabled, pressed, hovered, toggle)` is what a color function takes, from the components in a `theme_*` system and from the `MouseEvent` in a hover observer. A button that is no toggle passes `None`; one with `NoDefaultHover` passes `false` for `pressed` and `hovered`.
- `changes_look(kind)` says which `MouseKind`s restyle: a `Click` or a `Drag` does not, nor a secondary or middle press or release, so a held widget keeps its pressed look. `Menu`, `List` rows and the scroll thumb ask it too.
- `restyle_on::<Widget, Marker, _>(app, theme_system)` runs the theme system for a widget when the marker is inserted or removed (`InteractionDisabled`, `NoDefaultHover`, `ToggleState`).
- `sync_button` writes the accessible name and the toggled state only on a difference. `sync_toggle_buttons` does so for `PushButton` and `IconButton` (`ButtonName`), also when a `ToggleState` is removed.

- `OwnsAccessibility` marks a button whose owner writes its accessibility node, so the button widgets leave it alone. `ComboButton` and `ColorPaletteComboButton` require it.

## Edge cases

- A pressed toggle looks pressed whether it is on or not: `PushButton` and a `Neutral` `IconButton` both show `pressed_background`.
- A `Warning` button and an on `Danger` button keep the fill of their tone.

## Tests

- `a_pressed_toggle_that_is_on_looks_pressed_on_both_buttons` in `tests/headless/icon_button.rs`.
- `another_button_leaves_the_pressed_look_of_a_held_button_alone` in `tests/headless/button.rs`.
