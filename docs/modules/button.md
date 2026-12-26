# `button.rs`

Crate-private state, marker restyle and accessibility shared by the button widgets.

Read this before changing `src/button.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer, touch and buttons](../design/pointer-and-buttons.md).

## Behavior

Used by `PushButton`, `IconButton`, `Link` and `ColorPushButton`. Each keeps its own color function, tones, sizes and children: there is no generic button.

- `ButtonState::new(disabled, pressed, hovered, toggle)` is what a color function takes, from the components in a `theme_*` system and from the `MouseEvent` in a hover observer. A button that is no toggle passes `None`; one with `NoDefaultHover` passes `false` for `pressed` and `hovered`.
- `changes_look(kind)` says which `MouseKind`s restyle: a `Click`, a `Drag` or a `DragEnd` does not.
- `restyle_on::<Widget, Marker, _>(app, theme_system)` runs the theme system for a widget when the marker is inserted or removed (`InteractionDisabled`, `NoDefaultHover`, `ToggleState`).
- `restyle_on_release::<Filter>(app, restyle)` restyles a widget that loses `Pressed`: the release out there sends it no event that repaints. Buttons, menu entries, list rows and swatches register it; `PushButton` and `ColorPushButton` leave out `NoDefaultHover`, whose background is the owner's.
- `restyle_on_slide::<Filter>(app, restyle)` restyles a held widget on `Over` and `Out`, for one that restyles from `Hovered`, which a finger never sets: `Checkbox` and `Switch`.
- A `theme_*` system takes `pressed` through `Holders::shows_press`, so a widget restyled after its holder slid off stays at rest.
- `sync_button` writes the accessible name and the toggled state only on a difference. `sync_toggle_buttons` does so for `PushButton` and `IconButton` (`ButtonName`), also when a `ToggleState` is removed.

- `OwnsAccessibility` marks a button whose owner writes its accessibility node, so the button widgets leave it alone. `ComboButton` and `ColorPaletteComboButton` require it.

## Edge cases

- A pressed toggle looks pressed whether it is on or not: `PushButton` and a `Neutral` `IconButton` both show `pressed_background`.
- A `Warning` button and an on `Danger` button keep the fill of their tone.
- A release off a held widget sends it no event, even if a mouse has since arrived on it, and neither does an app removing `Pressed`: only `restyle_on_release` repaints it then.

## Tests

- `a_widget_restyled_while_held_off_it_looks_at_rest` and `a_release_off_a_button_with_no_default_hover_keeps_its_owners_color` in `tests/headless/button.rs`.
- `a_widget_restyled_while_held_on_it_keeps_its_pressed_look` and `a_finger_that_lifts_off_a_button_under_a_mouse_leaves_it_hovered` (`restyle_on_release`) in `tests/headless/button.rs`.
- `a_pressed_toggle_that_is_on_looks_pressed_on_both_buttons` in `tests/headless/icon_button.rs`.
- `a_button_whose_press_another_button_ends_looks_released_and_does_not_activate` in `tests/headless/button.rs`.
- `the_end_of_a_drag_that_left_a_button_does_not_bring_its_hover_look_back` and `a_finger_that_comes_or_goes_leaves_the_hover_look_of_a_resting_mouse` in `tests/headless/button.rs`.
- `a_finger_that_lifts_off_a_widget_leaves_the_hover_look_of_a_mouse_that_arrived_on_it` and `a_widget_whose_pressed_the_app_removes_under_a_finger_looks_at_rest` in `tests/headless/button.rs`.
