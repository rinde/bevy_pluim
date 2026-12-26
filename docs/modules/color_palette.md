# `color_palette.rs`

`ColorPalette`: a grid of color swatches over a selection of `Item<Color>`.

Read this before changing `src/color_palette.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [lists and selection](../design/lists-and-selection.md).

## Behavior

- A grid of swatches (`ListItem`s, `Selected` when in the selection) over a selection of `Item<Color>`.
- With `InteractionDisabled` on the palette, no click, tap, Enter or Space changes the selection, as for a [`List`](list.md).
- Keys are a [`List`](list.md)'s with a `VerticalGrid`: Left and Right move by one swatch and wrap, Up and Down by one row in the same column, stopping at the first and last row (a shorter last row takes the nearest swatch), Page Up and Page Down by the rows in view. The same in the popup of a `ColorPaletteCombo`.
- An item with no `Item<Color>` has no swatch, also when it loses it later; its swatch comes back with the color. The `Selection` is not changed.
- A swatch's accessible name is the `ColorName(String)` of its item (a reflected component on the item entity) or, without one, `tailwind::color_name` of its color (Tailwind name such as `blue-500` when it is one of `COLORS`, else lowercase sRGB hex such as `#3b82f6`, alpha appended only when not 1). A name added, edited or removed later is followed.
- `sync_accessible_names` (`AccessibilitySync`) writes the name only for a swatch that is new or whose node changed (a reset), and for the swatches of an item whose `Item<Color>` or `ColorName` changed or whose `ColorName` was removed, found through `NoteViews`. An idle frame visits none.
- It follows its items as a `List` does: at insert, then through `StructureChanges` (`sync_palette_views`), with no observer on the items. Swatches are reconciled in linear time and kept in item order; a second swatch of one item is despawned.
- Editing an item's color in place (`sync_item_colors`, change-driven) rewrites the square, highlight and hover state of only those swatches, and the name follows.
- `theme_items` writes a swatch's `Node`s only when they differ, so a new item leaves the other swatches' layout alone.
- Look when disabled (see [disabled](disabled.md#look)): a disabled swatch, and every swatch of a disabled palette, draws its color at 40% opacity and has no hover or pressed look; the ring of a selected one stays solid. `InteractionDisabled` coming or going on one swatch restyles only that swatch.
- A swatch has Bevy's `Pressed` while held ([held rows](../design/pointer-and-buttons.md#held-rows-and-swatches)), so a mouse that moves onto a swatch held by a finger leaves it pressed. So does a pointer that leaves while the holder stays on it; once the holder has slid off, the swatch looks at rest, and an arriving mouse only hovers it. A finger that comes or goes leaves the hover look of a mouse on the swatch, held or not. A theme, selection or item color change during the hold keeps the pressed look, or the rest look once the holder has slid off: every such restyle goes through `restyle_swatch`, as does the end of the hold. Disabling the palette ends the hold.
- A swatch the user picks or lets go triggers [`SelectionPicked`](../design/lists-and-selection.md#the-users-picks).

## Edge cases

- Dormant while closed: a palette owned by a `ColorPaletteCombo` has the crate-private `PaletteDormant` while the popup is closed and no `ItemView` children. `wake` builds them, `sleep` despawns them. Selection and items stay on the combo, so a reopened popup shows the current ones.

## Tests and benchmarks

- `palette_swatches_follow_the_order_of_their_items`, `a_swatch_goes_when_its_item_loses_its_color_and_comes_back_with_it`, `a_list_or_color_palette_puts_no_observer_on_shared_items`, `editing_an_item_color_in_place_updates_its_swatch_highlight_combo_preview_and_name`, `a_new_swatch_leaves_the_node_of_the_other_swatches_unchanged`, `a_color_palette_clears_and_refills_as_its_source_is_replaced_emptied_and_restored`, `a_dormant_palette_woken_over_an_empty_source_has_no_swatches_until_its_first_item`, `a_swatch_and_the_combo_button_use_the_name_of_an_item_and_follow_its_changes`, `swatch_names_return_after_a_reset_and_idle_frames_do_not_visit_them`, `a_secondary_or_middle_press_shows_no_custom_row_or_swatch_pressed`.
- `a_mouse_that_arrives_on_a_row_or_swatch_held_by_a_finger_leaves_it_pressed` and `a_row_or_swatch_is_held_until_a_release_a_cancel_or_the_end_of_a_drag` (in `tests/headless/list.rs`).
- `a_held_swatch_keeps_its_pressed_look_when_another_pointer_comes_and_leaves`, `a_swatch_whose_holder_slid_off_looks_at_rest_after_another_pointer_leaves` and `a_finger_that_comes_or_goes_leaves_the_hover_look_of_a_swatch_under_the_mouse`.
- `a_theme_change_keeps_the_pressed_look_of_a_held_row_or_swatch`, `a_selection_change_keeps_the_pressed_look_of_a_held_row_or_swatch`, `an_item_color_edit_keeps_the_pressed_look_of_a_held_swatch`, `disabling_the_list_of_a_held_row_or_swatch_ends_its_pressed_look_for_good` (in `tests/headless/list.rs`).
- `disabling_one_row_or_swatch_restyles_no_other` (in `tests/headless/disabled_look.rs`).
- `a_disabled_list_or_color_palette_changes_no_selection_until_it_is_enabled_again` (in `tests/headless/list.rs`).
- `down_moves_a_row_in_the_popup_of_a_palette_combo_and_tab_still_leads_to_the_default_entry` (in `tests/headless/color_palette_combo.rs`).
- `color_palette_named_swatch.ron`.
- Workloads `palette-items-adding`, `palettes-idle`, `item-extras-idle`, `item-bare-idle`, `picker-views-idle`, `virtual-list-pickers`.
