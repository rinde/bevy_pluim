# `filter_combo.rs`

`FilterCombo`: a `Combo` whose popup has a search box that filters the options.

Read this before changing `src/filter_combo.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [popups](../design/popups.md), [keyboard focus and navigation](../design/keyboard-focus.md).

## Behavior

- A sibling of `Combo` (not a mode of it) whose popup has a search box above the options: `FilterCombo::default().with_name("City")`, on a node with a `Selection` (own or `Selection::Ref`), with an optional `ComboPlaceholder`.
- Built-in texts, each replaced per combo: `with_search_placeholder` ("Search.."), `with_search_name` ("Search") and `with_no_matches_text` ("No matching items"). `FilterCombo` is immutable: inserting a new one follows its name and texts, keeping the query. The button's "Select.." is `ComboPlaceholder`.
- It owns its `Node`'s `flex_direction` (column), also when the app brings the `Node`. The 200 px width is a default: an app that brings its own `Node` chooses the width.
- Insert `InteractionDisabled` on the combo (not its button) to disable it, which also closes an open popup ([popup](popup.md)).
- It reuses `ComboButton`, `ComboList`, `ComboState`, [`popup.rs`](popup.md) and `combo.rs`'s chevron and text helpers.
- `FilterComboRefs` (`button()`, `popup()`, `field()`, `input()`, `list()`, `empty()`) is built by `finish_setup` once the search `TextField` has its input.
- The popup is a `Float` card holding the `TextField`, a `List` (`CornerStyle::Separated`, `Unreachable` so Tab skips it, its own `overflow.y` scroll) and a `FilterEmpty` "No matching items" (or `no_matches_text`) line (`Role::Status`, polite). It closes when an ancestor scrolls ([popups](../design/popups.md)).
- The popup list has rows only while open (`ListDormant`, [popup](popup.md)), as a [`Combo`](combo.md)'s, so a closed combo costs little however many options it has. Items, selection and notes that change while it is closed show at the next opening. A query hides rows of an open popup, it does not remove them.
- The popup shows one frame after the click, once laid out, with every option and the selected one in view. The search box has the focus from the click on, so a key typed before the popup shows counts. A scenario that looks at the popup needs a `Wait(1)`.
- The list shows the full items through `Selection::reference` to the combo's selection. Filtering only sets `Node::display` on each `ItemView` (`Display::None` also removes a row from Tab and the accessibility tree). Never replace `ItemsRef` to filter: it could repair a mandatory selection.
- Matching is a case-insensitive substring of `Item<String>::data`, in source order; notes are not searched.
- The active row (`ActiveOption`, drawn with a focus-ring `Outline`) stays if it still matches, else the first selected match right after opening, else the first match, else none.
- Opening resets the query and focuses the search input. Closing moves the focus to the button only if it was on the input or list.
- A tap on the button opens with the focus in the search input; a tap on an option picks.
- A rename of a selected item, or the removal of its `Item<String>`, updates the button text and the accessible value, which name only the selected items that have text.
- A pick in the popup triggers [`SelectionPicked`](../design/lists-and-selection.md#the-users-picks) on the combo.

## Keyboard

- The input handles the keys (`on_key`, registered after Bevy's `TextInput` observer, whose Up / Down caret move it pops).
- Arrow Down / Up move through shown rows, wrapping, repeats included. Page Down / Up move by the shown rows in view, as in a [`List`](list.md) popup, stop at the ends and keep the active row in view, repeats included.
- Arrows, page keys, Enter and Escape `propagate(false)`, so an app's directional navigation never sees them.
- Enter or numpad Enter (not repeats) toggle the active item through `update_selection`, as a click does, and close for a selection of one at most.
- Escape closes without picking; it is matched by key code, as some key sources fill no logical key. On an app's control in a row it closes too (`popup::close_on_escape`), and the button takes the focus.
- Nothing acts while `EditableText::is_composing()`; that is the only guard for an IME's commit key.
- The input carries the crate-private `OwnKeys` so `text_field.rs` leaves Enter and Escape to the combo.

## Focus and closing

- `close_on_focus_lost` on the popup, so it covers the search box, the list and the app's own controls in item views, closes when focus leaves other than into the popup: a press in the popup gets the input back, and so does a press on the button that takes the focus from the popup, so Escape still closes a popup that the press slid off (a release on the button toggles it through `Activate`); Shift+Tab to the button closes.
- An outside click needs press and release outside; inside is the button, the whole popup and the list's scroll bar.

## Edge cases

- `FilterState { query, active, fresh, settle }` is private. Work is per change: `mark_dirty` (list `Children`, or an `Item<String>` of the open list's source) and `on_field_change` mark, `apply_filters` re-matches. Renames in other sources rematch nothing.
- `keep_active_in_view` (`PostUpdate`, `SETTLE_FRAMES` frames after a change) scrolls the list's own `ScrollPosition` to the active row and clamps it; it never scrolls an enclosing `ScrollArea`.
- `ItemHeader(true)` rows show with an empty query, are hidden once one is typed, and are never active or picked.
- An `ItemViewCreator` put with the `FilterCombo` (read in `on_add`; a later one is ignored) draws the popup rows, running for every option at **each opening** (so it must not keep state in the row), and the button's selected value in a `FilterComboValue` node (`FilterComboRefs::value`) that replaces the label while something is selected. Filtering and the accessible value still read `Item<String>::data`.
- Testing limits: a scenario cannot play a deleting key (the tester's `Tap` carries no logical key) and headless tests have no font layout, so `FilterApp::backspace` sets the text directly.

## Accessibility

The combo's name is its `AccessibleLabel` ([popup](popup.md)), else `FilterCombo::name`; it can change while open, keeping the query.

The button is a `Role::ComboBox` (label the name, none without one; value the selection, `controls` the list, `expanded`). The input is a `Role::ComboBox` too: label the name, else `search_name` or "Search", value the query, `controls` the list, `expanded`, `active_descendant` the active row (also Bevy's `ActiveDescendant`). Hidden rows, the closed popup and an unshown empty line are hidden nodes.

`sync_accessibility` looks only at a combo that is new, whose button or search box node changed, whose `ComboState`, `FilterState`, `FilterCombo` or `AccessibleLabel` changed, or whose selection or a selected item changed or went (`popup.rs`'s `ValueChanges`).

## Tests

- Page keys: `page_keys_move_the_active_option_of_a_filter_combo_by_the_rows_in_view` (`tests/scenarios/filter_combo.rs`).
- `a_filter_combo_shows_the_english_texts_without_a_setting`, `a_filter_combo_shows_the_apps_texts_and_follows_their_change`, `the_name_of_a_filter_combo_wins_over_its_search_name` (also a new name from a new `FilterCombo`).
- `a_filter_combo_takes_its_accessible_name_from_its_accessible_label`, `an_accessible_label_wins_over_the_name_of_a_filter_combo_and_keeps_its_query`.
- `renaming_an_item_updates_a_filter_combos_button_rows_and_matches`, `a_combo_names_only_the_selected_items_that_still_have_text` (in `tests/headless/combo.rs`), `renaming_an_item_of_another_source_does_not_rematch_an_open_filter_combo`, `a_filter_combo_never_activates_or_picks_a_header_and_hides_it_while_typing`, `a_filter_combo_with_a_view_creator_draws_its_options_and_its_button_through_it`, `filter_combo_nodes_follow_renames_and_resets_and_idle_frames_do_not_visit_them`.
- `a_long_filter_combo_first_shows_every_option_with_the_selected_one_in_view`, `a_character_typed_right_after_opening_a_long_filter_combo_filters_it`, `arrow_up_right_after_opening_a_long_filter_combo_does_not_scroll_it` (guards `keep_active_in_view` running before the popup is placed).
- `filter_combo_scroll_closes.ron`, `filter_combo_follows_a_rename.ron` (the `FilterCombos` screen has a "Rename Delft" button, absolute and spawned last), `filter_combo_drag_out_keeps_popup_open.ron`, `filter_combo_keyboard_press_slid_off_keeps_escape.ron`, `filter_combo_touch_types.ron`.
- Workloads `filter-combos-idle` (3 options) and `long-filter-combos-idle` (200).
