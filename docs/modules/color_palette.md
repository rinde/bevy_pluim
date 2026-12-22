# `color_palette.rs`

`ColorPalette`: a grid of color swatches over a selection of `Item<Color>`.

Read this before changing `src/color_palette.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [lists and selection](../design/lists-and-selection.md).

## Details

`ColorPalette`: a grid of color swatches (`ListItem`s, `Selected` when in the selection) over a selection of `Item<Color>`; a swatch's accessible name (label of its `AccessibilityNode`, kept up to date) is the `ColorName(String)` of its item (a reflected component put on the item entity, for colors with names of their own such as "Bright Light Orange") or, without one, the name of its color, `tailwind::color_name`; a name added, edited or removed later is picked up (`a_swatch_and_the_combo_button_use_the_name_of_an_item_and_follow_its_changes`, `color_palette_named_swatch.ron`); its `sync_swatches` reconciles linearly like a `List`'s (a set of wanted and a set of shown items, a second swatch of one item is despawned, #679; `palette-items-adding` bench workload) and then orders the swatches like a `List`'s views (`palette_swatches_follow_the_order_of_their_items`): the Tailwind name (`blue-500`) when it equals one of `COLORS`, else its lowercase sRGB hex (`#3b82f6`, alpha appended only when not 1).

It follows its items as a `List` does: at insert, then through `StructureChanges` (`sync_palette_views`), with no observer on the items (`a_list_or_color_palette_puts_no_observer_on_shared_items`).

**Edited in place (#691):** `sync_item_colors` (change-driven, `Changed<Item<Color>>`) rewrites the square, highlight and hover state of only the swatches of the changed items, without rebuilding them; the accessible name already follows (`editing_an_item_color_in_place_updates_its_swatch_highlight_combo_preview_and_name`).

**Dormant while closed (#680):** a palette that a `ColorPaletteCombo` owns carries the crate-private `PaletteDormant` while its popup is closed and has no `ItemView` children (`sync_swatches` returns early); `wake` removes the marker and builds the swatches, `sleep` inserts it and despawns them, so selection and items stay on the combo and a reopened popup shows the current selection and items

`theme_items` writes a swatch's `Node`s only when they differ, so a new item leaves the other swatches' layout alone (`a_new_swatch_leaves_the_node_of_the_other_swatches_unchanged`).
