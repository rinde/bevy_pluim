# `list.rs`

`List`: a `ListBox` of item views over a `Selection`, with layouts, corner styles, notes and custom views.

Read this before changing `src/list.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [lists and selection](../design/lists-and-selection.md), [keyboard focus and navigation](../design/keyboard-focus.md), [scrolling](../design/scrolling.md).

## Behavior

- A `ListBox` that renders the items of its `Selection` as `ItemView`s (`ListItem`s), in item order, `Selected` included. An `ItemView` is immutable: read it with `item()` and `list()`. A `NoDefaultItems` list builds its own with `ItemView::new(item, list)`.
- Only a primary click or a tap picks a row; a secondary or middle click stops at its row ([why](../design/lists-and-selection.md#lists-are-listboxes-and-selection-keeps-the-last-word)). A finger that panned picks nothing, even on the row it began on.
- Keys of a focused list, as in a [`VirtualList`](virtual_list.md) (so in a `Combo` popup and a `ColorPalette` too): the arrows step through the rows, wrapping, once per press and repeat (in a `VerticalGrid`, Left and Right do, and Up and Down move by a row as below); Home and End go to the first and last row on a press; Page Up and Page Down, repeats included, move by the rows in view and stop at the ends. Each step scrolls the active row into view. Bevy's `ListBox` handles the first press of the arrows, Home and End, `move_by_repeat_or_page` and `move_by_grid_row` the rest.
- In a `VerticalGrid`, Up and Down, repeats included, move to the next row and keep the column; they stop at the first and last row. A row without that column (a shorter last row) takes its nearest, and a row of headers only is passed over. This needs every `ListItem` to be a direct `ItemView` child of the list or inside one. In a `NoDefaultItems` grid with rows in wrapper nodes, or `ListItem`s without an `ItemView`, Up and Down step to the neighbor as Left and Right do, held keys included (`rows_are_cells`). The `ListBox` still steps to a neighbor on a first press, so `move_by_grid_row` is each list's own observer (those run after the global ones) and puts the row and the scroll positions right.
- A page is the furthest row no more than a view's length from the active one (one row on at least), measured on the last layout: the height (width in a `Horizontal` list) of the list or the nearest node around it that scrolls, else of the window; a popup never takes the size of what is around it. A grid keeps the column, as near as the target row has it. Without an active or selected row both page keys go to the first one.
- With `InteractionDisabled` on the list, no click, tap, Enter or Space changes the selection, also if it is disabled while focused; arrows, Page Up, Page Down, Home and End still move the active row, and it scrolls as before. Removing the component undoes this.
- While focused it keeps arrow, Home, End and page keys from bubbling on, but lets those of a focused descendant (a button in a row) past ([directional navigation](../design/keyboard-focus.md#directional-navigation-is-the-apps)).
- A list does not scroll and has no maximum height, by design: put it in a `ScrollArea` with a `max_height`, which grows with the rows up to it and then scrolls.
- A `List` spawns a view per item; use a [`VirtualList`](virtual_list.md) for long lists.
- Look of a selected row: a joined row (every `CornerStyle` but `Separated`, so combo popups too) is filled with the amber `selected_item`, `selected_hovered_item` while hovered, with `text_primary`; a hovered row that is not selected is the blue `hovered_item`. A `Separated` one has `hovered_selected_item` and a `selection_ring` border, hovered or not.
- Look when disabled (see [disabled](disabled.md#look)): a disabled row, and every row of a disabled list, has `text_disabled` label and note and no hover or pressed look. A selected one is filled with `hovered_selected_item` and keeps its border. Header rows are no entries and do not change, and a custom view draws its own contents. `InteractionDisabled` coming or going on one row restyles only that row.
- A row has Bevy's `Pressed` while held ([held rows](../design/pointer-and-buttons.md#held-rows-and-swatches)), so a mouse that moves onto a row held by a finger leaves it pressed, or only hovers it once the finger has slid off. A theme or selection change during the hold keeps the pressed look, or the rest look once the holder has slid off, and the end of the hold restyles the row; disabling the list ends it. A finger that comes or goes leaves the hover tint of a mouse on the row.
- A custom row follows the mouse's `Hovered`; when the mouse leaves one that another pointer is still pressing on, it stays pressed. A held one rests while the finger that holds it is off it and is pressed again when the finger returns.
- A row the user picks or lets go triggers [`SelectionPicked`](../design/lists-and-selection.md#the-users-picks).

## Building and following items

- Views are built when the `List` or its `Selection` is inserted, whichever is last (a scene inserts them in its own order).
- `sync_list_views` then follows `StructureChanges` (new, removed or reordered items, an `Item<String>` added, edited or removed, new `Selection` or `ItemsRef`, despawned source), with no observer on the items. It reconciles in linear time: a view stays while its item is wanted and is its only view, others are despawned, and `order_item_views` puts them in item order (non-view children, such as a popup's scroll bar, keep their side). Arrow keys and corner rounding follow that order.
- Views that already match are not restyled. Selection changes are collected, and each list is visited once per frame.
- Without an `ItemViewCreator`, an item with no `Item<String>` has no row, also when it loses it later; its row comes back with the string. The `Selection` is not changed.
- With one, the same holds for [headers](#headers) only: a header row is drawn from the string, so it goes with it, and the creator does not run in its place. Other rows stay.

## Layout and corners

- `ListLayout`: `Vertical` (default) is a flex column and `Horizontal` a flex row, because Taffy lays out thousands of rows in a grid several times slower; only `VerticalGrid { columns }` is a grid. `columns: 0` is laid out as 1 and logs an `error!`.
- The list sets only the `Node` fields it owns (`display`, `flex_direction`, `position_type`, `grid_auto_flow`, `grid_template_columns`), so the app's `width`, `margin` or `flex_grow` survive, also on reinsertion.
- Rows have `flex_shrink: 0`, so in a narrow `Horizontal` list they keep their content width and overflow.
- `CornerStyle::FollowLayout` rounds on each row only the list corners that row lies in (`outer_corners`); a grid with a partial last row has no bottom-right row.
- `CornerStyle::Separated` is the panel style: 6 px padding, 2 px gaps, all corners rounded, 1 px `selection_ring` border on the selected row. It overwrites the list's padding and gaps and restores the app's on leaving, except fields the app changed meanwhile.
- Both are immutable: a new value restyles the list and rows.
- `theme_items` and `theme_lists` write `Node` with `set_if_neq`, so a new item changes only the rows whose look differs.

## Rows, notes and renames

- A default row is two entities, view and label, with hover and press handled by one global `handle_mouse_events` observer (views marked `DefaultRow`). Palette swatches and custom views have their own.
- Renaming an `Item<String>` updates the `ItemLabel` of its default rows, in every list sharing it. Custom views are left alone.
- `ItemNote { text, tone }` (`ItemNote::new`, `::warning`) on an item adds a note after its label in the caption size, `text_secondary` / `warning_text`, or `text_primary` where that tone misses 4.5:1 on the row's background (`note_ink`). A combo's popup shows it, its button does not. Custom views do not get it.
- The row's accessible name is the label followed by the note. A changed, removed or empty note updates the row in place.
- `sync_item_labels` (`AccessibilitySync`) writes the name only for a row that is new or whose node changed, and for the rows of an item whose text or note changed or was removed, found through `NoteViews`. An idle frame visits none.
- `sync_item_notes` looks only at the rows a note change concerns, through the `NoteViewOf` / `NoteViews` relationship; a theme change looks at all.

## Headers

- `ItemHeader(true)`, set when the item is created, makes a heading row (also in a `Combo` popup). One array can hold both: `build_with_items([(Item::new("A"), ItemHeader(true)), (Item::new("b"), ItemHeader(false))])`.
- Its view has no `ListItem` or `Selectable` (marker `HeaderRow`): arrows, Home and End skip it, clicks and Enter never pick it, `on_value_change` never hears of it. An `ItemViewCreator` does not run for it.
- Label in `text_secondary`, caption size (`HeaderLabel`), no hover or selected background, `Role::Heading`.
- [A selection](select.md#which-items-a-selection-holds) never picks a header on its own.
- `FilterCombo` hides headers while a query is typed ([filter_combo](filter_combo.md)).

## Edge cases

- Adding, removing or flipping `ItemHeader` on an item that has a row does not change the row.
- Nothing stops an app from putting a header into the `Selection` in code.

## Tests and benchmarks

- Views: `the_overview_scroll_area_page_has_rows_and_visible_scroll_bars`, `a_list_keeps_its_views_and_their_children_when_items_are_added_and_removed`, `a_list_despawns_a_second_view_of_the_same_item`, `list_views_follow_the_order_of_their_items`, `a_list_row_goes_when_its_item_loses_its_string_and_comes_back_with_it`, `a_header_row_of_a_custom_view_list_goes_when_its_item_loses_its_string`, `a_list_of_thousands_of_items_gets_one_view_each_and_marks_the_selected_one`, `a_list_or_color_palette_puts_no_observer_on_shared_items`, `a_list_pointed_at_other_items_ignores_changes_to_the_old_ones`, `simultaneous_selection_changes_update_only_the_lists_that_follow_them`.
- Layout: `an_item_rounds_only_the_corners_of_the_list_it_lies_in`, `inserting_a_layout_or_corner_style_restyles_a_live_list_and_its_rows`, `leaving_the_separated_style_keeps_the_spacing_the_app_set`, `a_horizontal_list_in_a_narrow_parent_keeps_the_content_width_of_its_rows`, `a_list_in_a_scroll_area_with_a_maximum_height_grows_with_its_rows_and_then_scrolls`, `a_new_row_leaves_the_node_of_the_rows_that_keep_their_corners_unchanged`.
- Rows: `a_default_list_row_is_a_view_and_a_label_with_no_observer_entity_and_still_follows_the_pointer`, `only_a_primary_click_or_touch_picks_a_list_row`, `a_secondary_or_middle_press_shows_no_custom_row_or_swatch_pressed`, `another_button_leaves_the_pressed_look_of_a_held_default_row_alone`, `a_mouse_that_arrives_on_a_row_or_swatch_held_by_a_finger_leaves_it_pressed`, `a_row_or_swatch_is_held_until_a_release_a_cancel_or_the_end_of_a_drag`, `a_custom_row_that_a_finger_slid_off_drops_its_pressed_look_on_the_lift`, `a_finger_that_comes_or_goes_leaves_the_hover_tint_of_a_row_under_the_mouse`, `a_theme_change_keeps_the_pressed_look_of_a_held_row_or_swatch`, `a_selection_change_keeps_the_pressed_look_of_a_held_row_or_swatch`, `disabling_the_list_of_a_held_row_or_swatch_ends_its_pressed_look_for_good`, `a_mouse_that_leaves_a_custom_row_held_by_a_finger_leaves_it_pressed`, `a_mouse_that_leaves_a_custom_row_that_no_finger_is_still_on_leaves_it_at_rest`, `a_finger_that_slides_off_a_held_custom_row_leaves_it_at_rest_until_it_returns`, `a_finger_holding_a_custom_row_keeps_it_pressed_over_its_children_and_not_past_them`, `a_finger_that_slides_off_a_custom_row_after_the_mouse_left_it_leaves_it_at_rest`, `a_finger_that_slides_off_a_custom_row_under_the_mouse_leaves_it_hovered_until_the_mouse_leaves`, `renaming_an_item_updates_the_visible_and_accessible_text_of_every_list_that_shows_it`, `a_note_change_resyncs_only_the_rows_of_its_item_and_a_theme_change_all_of_them`, `an_item_header_can_be_attached_through_build_with_items`, `a_header_item_is_a_heading_row_that_keys_and_clicks_skip_and_that_follows_the_theme`, `a_list_drops_selected_from_its_views_when_cleared_and_gives_a_one_selection_its_first_item`, `list_row_labels_follow_the_item_and_note_and_idle_frames_do_not_visit_them`.
- Keys, in `tests/scenarios/list.rs`: `held_arrows_and_page_keys_move_a_list_in_a_scroll_area_and_keep_the_active_row_in_view`, `a_list_without_a_scroll_area_pages_by_the_window_and_keeps_its_keys`, `page_keys_keep_the_column_of_a_grid_and_run_along_a_horizontal_list`, `held_arrows_and_page_keys_work_in_the_popup_of_a_combo`.
- Disabled: `disabling_one_row_or_swatch_restyles_no_other` (in `tests/headless/disabled_look.rs`), `a_disabled_list_or_color_palette_changes_no_selection_until_it_is_enabled_again`, `a_row_of_a_disabled_list_still_scrolls_its_area_with_the_wheel_and_a_finger`.
- Grid rows: `up_and_down_move_by_a_row_of_a_grid_and_stop_at_the_first_and_last`, `a_held_up_or_down_arrow_moves_by_rows_of_a_grid_and_left_and_right_still_wrap`, `up_and_down_step_through_a_grid_whose_rows_are_not_item_view_children`, `a_row_step_keeps_the_column_and_skips_rows_without_a_pickable_cell` (unit), and in `tests/scenarios/list.rs` `up_and_down_scroll_a_grid_in_a_scroll_area_only_to_the_row_they_move_to`.
- `combo_option_notes.ron`, `list_touch_pan_picks_nothing.ron`.
- Workloads `list-items-initial`, `-adding`, `-horizontal-adding`, `-grid-adding`, `list-notes-changing`, `-idle`, `lists-selection-*`, `lists-items-changing`, `item-extras-idle`, `item-bare-idle`, `picker-views-idle`, `virtual-list-pickers`.
