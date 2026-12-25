# `virtual_list.rs`

`VirtualList`: rows of one height (or item and header rows of two) for many thousands of items, rendering only those in view.

Read this before changing `src/virtual_list.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [lists and selection](../design/lists-and-selection.md), [keyboard focus and navigation](../design/keyboard-focus.md), [scrolling](../design/scrolling.md).

## Behavior

- `VirtualList::new(RowHeight)`: rows of one height for many thousands of items, rendering only those in view. Its node is as tall as all rows, so the nearest ancestor `ScrollArea` with vertical scroll (else the window) scrolls it. The search stops at a popup's `FixedNode`: a list in a popup with no area of its own is windowed by the screen, and its keys scroll nothing outside the popup.
- A pool of absolutely placed `VirtualListRow { list, shown: Option<ShownItem { index, item }> }`s (`ListItem`s) covers the view, one part row and `OVERSCAN_ROWS` (2) beyond each edge. `show_rows` (`PostUpdate`, before layout) hands rows to the items now in view; scrolling spawns and despawns nothing, and the pool only grows.
- A row shows an `Item<String>`'s text (none for an item without one), or `List`'s `ItemViewCreator` fills it, running again on the emptied row when it gets another item.
- `RowHeight::new(f32)` is finite and at least `MIN_ROW_HEIGHT` (10 px), which bounds the pool. The fields are private.
- Accessibility: `Role::ListBox` with `size_of_set` the item count; each shown row a list item with `position_in_set` (index + 1). Headers are not counted, see [header rows](#header-rows).
- It owns these fields of its `Node`, also when the app brings the `Node`: `width`, which is 100% where the app left `Val::Auto` (its rows are placed absolutely and give it none). A value the app gave one at spawn is kept; every other field is the app's.
- Row names: a default row has its `Item<String>`'s text as its label, updated in the same frame as a hand-over or a text edit, and none when it shows no item or one without a string. The active row (`ActiveDescendant`) is read by that name. An `ItemViewCreator` names its own rows, on `ItemViewSpawner::view` (its `AccessibilityNode`, keeping the node, or an `AccessibleLabel`); both are removed when the row is handed on, before the creator runs again. `sync_accessibility` visits the pooled rows only and writes only on a difference.
- Look when disabled (see [disabled](disabled.md#look)): Rows of a disabled list look like those of a disabled [`List`](list.md). Disabling a single row is not supported.
- A click or Enter / Space pick triggers [`SelectionPicked`](../design/lists-and-selection.md#the-users-picks).

## Selection and keyboard

- Selection is as for a `List`; only a primary click or tap toggles, and other buttons pick nothing, so a secondary click is free for a [`ContextMenu`](context_menu.md).
- With `InteractionDisabled` on the list, no click, tap, Enter or Space changes the selection, also if it is disabled while focused; the navigation keys still move the active row, and it scrolls as before. Removing the component undoes this.
- It is not a `ListBox` (that would see only pooled rows) but one tab stop with its own observer: arrows move the active row to the next or previous item row, wrapping; Page Up / Down move by a view of rows, stopping at the ends (first Page Down goes to the first item row) and, when they land on a [header](#header-rows), going on to the next item row in that direction, else back to the last one; Home / End go to the first and last item row; Enter / Space toggle it (`toggle_selected`, so a `One` keeps its item). Moving scrolls the row into view, in the areas around the nearest one too, as does Tab to the list for the active row, pooled or not. These keys do not propagate.
- `ActiveDescendant` names the active row while it is pooled. Focus loss clears the active row.
- `show_rows` and `activate_on_focus` run before `DrawFocusRing`, so the ring is right the same frame. `activate_on_focus` reads `InputFocus` rather than observing `FocusGained`, which comes after layout.

## Separated look

`VirtualList::separated(RowHeight)` looks like a `CornerStyle::Separated` list: 6 px inset, 2 px gaps, rounded rows, `selection_ring` border and `hovered_selected_item` on the selected row, using `list.rs`'s constants. The row height includes padding and ring and must exceed the 22 px of them. Row `i` is at `6 + i * (row_height + 2)`; paging, scrolling and the pool use that pitch.

## Header rows

- `VirtualListHeaders::new(RowHeight, indices)` next to the list (immutable) makes those rows headers of their own height. Indices are sorted and deduplicated; ones past the end are ignored; `contains`, `indices()`, `height()` read them.
- A header row is `Role::Heading`, as in a `List`, without `position_in_set` / `size_of_set`; the positions and sizes of the list and its item rows count items only. A row handed from a header to an item is a list item again; a role an app gave an item row, a heading too, is left alone; a heading on a header row is removed when the row is handed on.
- A default header row draws its label as a [`List`](list.md) header does (`HeaderLabel`: `text_secondary`, caption size), disabled or not, in the plain and the separated list. `show_rows` adds or removes the marker as the pooled label changes between header and item. A row an `ItemViewCreator` fills keeps the app's look.
- As a `List`'s header, a header row, with a default or a created view, cannot be picked or made the active row, and there is no opt-out. A click or tap changes neither selection nor active row and sends no `SelectionPicked`; a `Button` in it keeps working. It never has `Selected`, the hover or selected background or the selection border, also when the app put its item in the `Selection`.
- Automatic picks do not know `VirtualListHeaders`: give header items [`ItemHeader(true)`](list.md) too, or a `One` or `OneOrMore` may pick one on its own.
- The [keys](#selection-and-keyboard) skip headers. On focus the active row is the first selected item row, else the first item row, also when a press on a header gave the focus. Inserted headers that cover the active row move it to the next item row, else the previous one. A list of only headers has no active row and the keys change nothing.
- Scrolling shows the active row and no more: a header above it is not revealed.
- An `ItemViewCreator` can tell a header by `VirtualListRow::shown`'s index.
- In a separated list a header height is not checked against the 22 px.
- Inserting or removing headers runs the creator again for shown rows; the scroll offset stays.
- Geometry is in the private `Rows`; lookups are O(log headers), never O(rows). The pool is sized by the smaller pitch; paging uses the item pitch.

## Edge cases

- A source that does not resolve (a despawned selection behind `Selection::Ref`) is empty: the rows clear and the height drops.
- A source with no items clears the rows and active row.

## Tests and benchmarks

- `invalid_virtual_list_row_heights_are_rejected_and_the_minimum_keeps_the_pool_bounded`, `separated_virtual_list_rejects_a_row_height_at_or_below_its_chrome`, `only_a_primary_click_or_touch_picks_a_virtual_list_row`, `enter_or_space_on_a_selected_virtual_list_row_deselects_it_as_far_as_the_selection_allows`, `a_virtual_list_is_cleared_when_the_source_behind_its_selection_is_despawned`, `lookups_do_not_walk_the_rows`, `the_keys_of_a_virtual_list_in_a_popup_scroll_nothing_outside_the_popup`, `virtual_list_rows_are_named_by_their_item_through_scrolling_and_edits`, `the_active_virtual_list_row_is_named_by_its_item`, `a_custom_virtual_list_row_loses_the_apps_name_when_handed_to_another_item`, `a_disabled_virtual_list_changes_no_selection_until_it_is_enabled_again`, `a_default_virtual_list_row_draws_no_text_for_an_item_without_a_string`, `a_virtual_list_header_row_is_a_heading_that_no_position_counts`, `a_virtual_list_leaves_a_heading_an_app_gave_an_item_row`, `a_click_or_tap_on_a_virtual_list_header_row_picks_nothing_and_moves_no_active_row`, `the_keys_of_a_virtual_list_never_make_a_header_row_active`, `enter_and_space_never_toggle_a_virtual_list_header_and_only_headers_have_no_active_row`, `focusing_a_virtual_list_makes_its_first_selected_or_first_item_row_active`, `a_virtual_list_header_row_never_looks_selected_or_hovered`, `headers_inserted_over_the_active_virtual_list_row_move_it_to_an_item_row`, `a_default_virtual_list_header_row_draws_its_label_as_a_list_header_does`, `a_virtual_list_leaves_the_text_of_a_header_an_app_creator_drew`, `the_item_row_lookups_match_a_walk_over_every_set_of_headers`.
- `keys_in_a_virtual_list_in_a_nested_scroll_area_scroll_both_areas` (`tests/scenarios/scroll_area.rs`).
- `virtual_list_keyboard_pages.ron`, `virtual_list_tab_scrolls_to_the_selected_row.ron`, `virtual_list_separated_ring_follows_selection.ron`, `virtual_list_separated_keyboard_pages.ron` (`SeparatedVirtualList`), `virtual_list_headers_scrolls_and_picks.ron` (`GroupedVirtualList`).
- `virtual_list_press_focuses_the_list.ron`, `virtual_list_separated_press_focuses_the_list.ron`, `virtual_list_grouped_press_focuses_the_list.ron`: a click or tap on an item or header row leaves the focus on the list.
- Workloads `virtual-list`, `virtual-lists`, `virtual-list-scrolling`, `virtual-list-pickers`.
