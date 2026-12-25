# `color_palette_combo.rs`

`ColorPaletteCombo`: a `ColorPalette` in a combo-style popup.

Read this before changing `src/color_palette_combo.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [popups](../design/popups.md), [lists and selection](../design/lists-and-selection.md).

## Behavior

- A `ColorPalette` in a popup as high as its contents, up to 250 px (less where the window has less room), then it scrolls: a `Float` child of the combo, centered under the button, 10 px inside the window, above the button when it would run off the bottom. It follows the button while open and closes when an ancestor scrolls ([popups](../design/popups.md)).
- It owns its `Node`'s `flex_direction` (column), also when the app brings the `Node`, so the button fills the combo's width.
- The palette gets `Selection::Ref` to the combo's selection; the private `PaletteOwner` on it names the combo. Replacing the combo's `ItemsRef` therefore rebuilds the swatches.
- The button is a `ColorPushButton` with `NoDefaultHover`. The combo inserts a new one when the selection changes, or an `Item<Color>` is added, edited or removed such that the first selected color differs (`Srgba::NONE` for none).
- Over a selection of many (`OneOrMore`, `ZeroOrMore`) the square shows the first selected color in selection order (`Srgba::NONE` when none is usable), with no split swatch or counter. A pick or Enter / Space leaves the popup open; Escape, an outside click, focus loss and the button close it.
- A swatch click closes a popup of one. A press in the popup released outside leaves it open.
- `ColorPaletteDefault { label }` on the combo (immutable; insert, replace or remove at any time) adds a full-width `PushButton` (`ColorPaletteDefaultButton`, named so) below the swatches, outside their scrolling part so it is always in view, that stands for no color. It clears the selection, so it shows only for `ZeroOrOne` and `ZeroOrMore` (hidden for `One` and `OneOrMore`), and is a toggle that is on while the selection is empty. A pick closes a popup of one; with many it stays open.
- The entry is the popup's second tab stop: Tab from the palette reaches it without closing, Tab or a click elsewhere from it closes as from the palette, Escape closes. A close that had the focus in the popup returns it to the combo button.
- Insert `InteractionDisabled` on the combo (not its button) to disable it, which also closes an open popup ([popup](popup.md)).
- State and parts: `ColorPaletteComboState` (alias of `combo::ComboState`, reflected as `ComboState`), `ColorPaletteComboRefs` (`button()`, `popup()`, `palette()`; immutable, built by the widget), markers `ColorPaletteComboButton` and `ColorPaletteComboFloat` (the popup, named `<combo name> popup`).
- Button colors, placement, open/close side effects and ways of closing come from [`popup.rs`](popup.md). A disabled button keeps the `text_disabled` border of a `ColorPushButton`.
- Accessibility: `Role::ComboBox`, label the combo's `AccessibleLabel` ([popup](popup.md); none without one), value the names (the item's `ColorName`, else `tailwind::color_name`, see [`color_palette.rs`](color_palette.md)) of the selected items that have an `Item<Color>`, joined with ", " in selection order (empty for none or a pending selection; the `ColorPaletteDefault` label when the entry is offered and nothing is selected), `controls` the palette.
- `sync_accessibility` looks only at a combo that is new, whose button node changed (a reset), whose `AccessibleLabel` was inserted or removed, whose `ColorPaletteDefault` was inserted, replaced or removed, or whose selection, or the `Item<Color>` or `ColorName` of a selected item, changed or went (`popup.rs`'s `ValueChanges`, one for each).
- A pick in the popup triggers [`SelectionPicked`](../design/lists-and-selection.md#the-users-picks) on the combo, with `item: None` for the default entry.

## Edge cases

- Lazy popup ([popup](popup.md)): the swatches exist only while it is open, and it appears one frame after the click (scenarios `Wait(1)`). A closed popup has no swatches to check.

## Tests

- `a_color_palette_combo_takes_its_accessible_name_from_its_accessible_label`.
- `a_closed_color_palette_combo_builds_no_swatches_until_it_opens`, `despawning_color_palette_combos_open_or_dormant_leaves_no_swatches_behind`, `editing_an_item_color_in_place_updates_its_swatch_highlight_combo_preview_and_name`, `a_swatch_and_the_combo_button_use_the_name_of_an_item_and_follow_its_changes`, `a_palette_combo_value_returns_after_a_reset_and_follows_an_edited_color`, `the_square_of_a_palette_combo_follows_selected_items_that_lose_and_regain_their_color`.
- `color_palette_combo_scroll_closes.ron`, `color_palette_combo_keyboard_press_slid_off_keeps_escape.ron`, `color_palette_combo_drag_out_keeps_popup_open.ron`, `color_palette_named_swatch.ron`, `color_palette_combo_default_entry_*.ron`, `color_palette_combo_popup_fits_its_content.ron`, `the_default_entry_of_a_palette_taller_than_the_popup_stays_in_view`.
- Workloads `palette-combos-idle`, `item-extras-idle`, `item-bare-idle`.
