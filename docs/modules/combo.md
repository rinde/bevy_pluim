# `combo.rs`

`Combo`: a button that opens a `List` in a popup.

Read this before changing `src/combo.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [popups](../design/popups.md), [lists and selection](../design/lists-and-selection.md).

## Behavior

- A button that opens a `List` in a `Float`; `ComboState` is open or closed.
- It owns its `Node`'s `flex_direction` (column), also when the app brings the `Node`. The 200 px width is a default: an app that brings its own `Node` chooses the width.
- The button is a label-only `PushButton` with a `Chevron` `Icon` (16 px, `text_primary`). With nothing selected it shows `ComboPlaceholder(String)` ("Select.." by default); inserting one later changes a live combo.
- While open, [`popup.rs`](popup.md) puts the list under the button, left edges aligned, so it follows a scrolling button. It stays 10 px inside the window and goes above the button when it would run off the bottom.
- It closes on an outside click (press and release outside), on a pick over a selection of one item at most, and when an ancestor scrolls. The list and its scroll bar count as inside.
- `close_on_picks` (also used by `FilterCombo`): the list's `ValueChange` and `ReselectListRow` close a combo that holds one item at most, so a click on a header, the popup's padding or a button in a custom row closes nothing.
- An `ItemHeader(true)` item is a non-selectable heading row in the popup ([list](list.md)).
- The combo follows its own `Selection` and the one it refers to: a new `Selection::Ref` updates the button text and points the popup list at the new source.
- Renaming a selected item updates the button text; the placeholder stays while nothing is selected.
- `ComboRefs` (`button()`, `list()`; immutable, built by the widget); `ComboButton` and `ComboList` are public markers.
- Button colors (highlighted while open, hovered or pressed; resting when disabled; applied in `Last`), open/close side effects, placement, closing and accessibility come from [`popup.rs`](popup.md), as for the other combos.
- Accessibility: `ComboButton` is a `Role::ComboBox` without a label, value the selected texts joined with ", " (empty for none, not the placeholder), `expanded` while open, `controls` the `ComboList`.
- `sync_accessibility` looks only at a combo that is new, whose button node changed (a reset), or whose selection or a selected item changed or went (`popup.rs`'s `ValueChanges`). An idle frame visits none, open or closed.

## Tests

- `a_combo_shows_its_placeholder_while_nothing_is_selected_and_the_selection_after`, `renaming_the_selected_item_updates_a_combos_button_and_popup_but_not_its_placeholder`, `a_combo_pointed_at_another_selection_follows_it_and_picks_into_it_only`, `a_combo_popup_skips_a_header_for_keys_and_clicks_and_follows_the_theme`, `a_combo_button_*`, `a_theme_change_keeps_an_open_combo_button_highlighted`, `a_disabled_combo_button_is_not_highlighted`, `combo_values_follow_renames_and_resets_and_idle_frames_do_not_visit_them`.
- `panel_scroll_closes_combo.ron`, `combo_keeps_list_inside_window.ron`, `combo_header_click_keeps_popup_open.ron`, `combo_drag_out_keeps_popup_open.ron`, `combo_keyboard_press_slid_off_keeps_escape.ron`, `combo_accessible_combo_box.ron`.
- Workload `combos-idle`.
