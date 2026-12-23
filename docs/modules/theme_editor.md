# `theme_editor.rs`

`ThemeEditor`: a card that edits the `Theme` in use, every color slot and number, while the widgets follow.

Read this before changing `src/theme_editor.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- A `Card` (440 px wide by default) that edits the `Theme` in use while the widgets follow: a mode label over a scroll area (up to 520 px) with one column of rows.
- It owns its `Node`'s `flex_direction` (column), also when the app brings the `Node`, and the [`Card`](card.md) fields `border` and `border_radius`. It also gives the `Node` its 12 px `padding` and 10 px `row_gap` where the app left the default. The 440 px width is a default: an app that brings its own `Node` chooses it.
- "Colors": a row per color slot opaque in both default themes (`editable_color_slots`, reflected from `ThemeColors`), with a `ThemeColorSwatch` and a `ColorPaletteCombo` (`ThemeColorSlot`) over `tailwind::COLORS`. A pick sets the slot of the mode in use.
- Numbers: a `NumericStepper` (`ThemeParameterEditor(name)`) per entry of `theme_parameters()`, in sections Shapes, Text sizes, Padding and Shadow. A `ThemeParameter { name, label, section, min, max }` reads and writes one number (`value` / `apply`, a `Val` in px).
- `show_theme` brings swatches, steppers, label and combo selections back in step after any theme change; a color not in the palette selects nothing. `on_pick` does not touch an unchanged slot, and selects the slot's color again after a click on the selected swatch deselects it.
- Not editable: fonts and the translucent shadow colors. There is no export (the `overview` page has one).

## Edge cases

- A number outside its row's range widens that stepper's range (`range_in`); a row never goes missing.
- A non-finite number shows the minimum with a `warn!`; the theme keeps it until a step. A non-pixel `Val` reads as 0, warns once per parameter and becomes pixels on the first step.
- Rows, labels and swatches are `should_block_lower: false`, or the wheel would not reach the scroll area over them.
- The rows go in their own column, since a scroll area's contents lay children out in a row.

## Tests

- `every_number_of_the_theme_has_a_row_in_the_theme_editor` walks `Theme` by reflection and fails for a `Val`, `f32`, `UiRect` or `ShadowStyle` field without a row.
- `a_theme_number_above_its_range_still_has_a_row_with_the_range_widened_to_it`, `a_theme_number_that_is_nan_still_has_a_row_at_its_minimum`, `a_theme_number_that_is_not_in_pixels_shows_0`.
- Warnings, in `tests/logs.rs`: `a_theme_number_that_is_nan_is_warned_about_once_by_name`, `a_theme_number_that_is_not_in_pixels_is_warned_about_once`.
- The `ThemeEditor` screen: `theme_editor_rows_are_stacked.ron`, `_picks_a_color.ron`, `_repicking_the_selected_color_keeps_it_shown.ron`, `_repicks_a_color_after_a_mode_switch.ron`, `_steps_a_number.ron`.
- Workload `theme-editors-idle`.
