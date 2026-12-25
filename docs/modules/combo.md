# `combo.rs`

`Combo`: a button that opens a `List` in a popup.

Read this before changing `src/combo.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [popups](../design/popups.md), [lists and selection](../design/lists-and-selection.md).

## Behavior

- A button that opens a `List` in a `Float`; `ComboState` is open or closed.
- Insert `InteractionDisabled` on the combo (not its button) to disable it, which also closes an open popup ([popup](popup.md)).
- It owns its `Node`'s `flex_direction` (column), also when the app brings the `Node`. The 200 px width is a default: an app that brings its own `Node` chooses the width.
- The button is a label-only `PushButton` with a `Chevron` `Icon` (16 px, `text_primary`). With nothing selected it shows `ComboPlaceholder(String)` ("Select.." by default); inserting one later changes a live combo.
- The popup list has rows only while open (`ListDormant`, [popup](popup.md)), so a closed combo costs little however many options it has. Items, selection and notes that change while it is closed show at the next opening. An `ItemViewCreator` on the list runs for every option at **each opening**, so it must not keep state in the row. An app that builds its own rows (`NoDefaultItems` on the list) keeps them.
- The popup shows one frame after the click, once laid out, scrolled just far enough to show the active row, else the first selected one (with neither, it keeps its last scroll position), also after a key pressed right after opening. A scenario that looks at it needs a `Wait(1)`.
- While open, [`popup.rs`](popup.md) puts the list under the button, left edges aligned and at least as wide as it (wider for a longer option), so it follows a scrolling or resized button. It stays 10 px inside the window and goes above the button when it would run off the bottom.
- It closes on an outside click (press and release outside), on a pick over a selection of one item at most, and when an ancestor scrolls. The list and its scroll bar count as inside.
- `close_on_picks` (also used by `FilterCombo`): the list's `ValueChange` and `ReselectListRow` close a combo that holds one item at most, so a click on a header, the popup's padding or a button in a custom row closes nothing.
- An `ItemHeader(true)` item is a non-selectable heading row in the popup ([list](list.md)).
- The combo follows its own `Selection` and the one it refers to: a new `Selection::Ref` updates the button text and points the popup list at the new source.
- Renaming a selected item, or removing its `Item<String>`, updates the button text, which names only the selected items that have text (empty when none does); the placeholder stays while nothing is selected.
- `ComboRefs` (`button()`, `list()`; immutable, built by the widget); `ComboButton` and `ComboList` are public markers.
- Button colors (highlighted while open, hovered or pressed; resting when disabled; applied in `Last`), open/close side effects, placement, closing and accessibility come from [`popup.rs`](popup.md), as for the other combos.
- Accessibility: `ComboButton` is a `Role::ComboBox`, label the combo's `AccessibleLabel` ([popup](popup.md); none without one), value the selected texts joined with ", " (an item without text is left out; empty for none, not the placeholder), `expanded` while open, `controls` the `ComboList`.
- `sync_accessibility` looks only at a combo that is new, whose button node changed (a reset), whose selection or a selected item changed or went (`popup.rs`'s `ValueChanges`), or whose `AccessibleLabel` was inserted or removed. An idle frame visits none, open or closed.
- A pick in the popup triggers [`SelectionPicked`](../design/lists-and-selection.md#the-users-picks) on the combo.

## Tests

- `a_combo_builds_its_rows_at_each_opening_from_what_changed_while_closed`, `a_long_combo_first_shows_its_popup_in_place_with_the_selected_row_in_view`, `a_key_right_after_opening_a_long_combo_keeps_the_active_row_in_view`.
- `a_combo_takes_its_accessible_name_from_its_accessible_label`.
- `a_combo_shows_its_placeholder_while_nothing_is_selected_and_the_selection_after`, `renaming_the_selected_item_updates_a_combos_button_and_popup_but_not_its_placeholder`, `a_combo_names_only_the_selected_items_that_still_have_text` (also `FilterCombo`), `a_combo_pointed_at_another_selection_follows_it_and_picks_into_it_only`, `a_combo_popup_skips_a_header_for_keys_and_clicks_and_follows_the_theme`, `a_combo_button_*`, `a_theme_change_keeps_an_open_combo_button_highlighted`, `a_disabled_combo_button_is_not_highlighted`, `combo_values_follow_renames_and_resets_and_idle_frames_do_not_visit_them`.
- `panel_scroll_closes_combo.ron`, `combo_keeps_list_inside_window.ron`, `combo_header_click_keeps_popup_open.ron`, `combo_drag_out_keeps_popup_open.ron`, `combo_keyboard_press_slid_off_keeps_escape.ron`, `combo_accessible_combo_box.ron`.
- Workloads `combos-idle` (3 options), `combos-theme-switching` (the same combos while the theme switches) and `long-combos-idle` (200).
