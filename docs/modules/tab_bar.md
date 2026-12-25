# `tab_bar.rs`

`TabBar`: Bevy's tab list over a selection of `Item<String>`.

Read this before changing `src/tab_bar.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [keyboard focus and navigation](../design/keyboard-focus.md), [lists and selection](../design/lists-and-selection.md).

## Behavior

- Bevy's `TabList` of text `TabBarTab`s (Bevy `Tab`s) over a `Selection` of `Item<String>` (own or `Selection::Ref`), normally `One`, styled from the `segmented_*` slots.
- The selected look is a `TabIndicator` ([indicator](indicator.md)); tab backgrounds are transparent.
- `Selection` keeps the last word: `tablist_self_update` is not registered, and the list's `ValueChange<Option<Entity>>` goes through `update_selection` (`set_selection`). `SelectedTab` follows the selection.
- Tabs are not `Button`s (a `Button` would stop the click before the list sees it) nor `TabStop`s. Bevy's `TabPlugin` (added by `WidgetsPlugin` unless present) gives the selected or focused tab `TabIndex` 0, so the bar is one tab stop with arrows, Home and End.
- A changed item text updates in place; inserted or reordered items are ordered without respawning; a second tab of one item is despawned.
- An item with no `Item<String>` has no tab, also when it loses it later; its tab comes back with the string. The `Selection` is not changed.
- The bar can be inserted before or after its `Selection`.
- `InteractionDisabled` goes on the bar: no click, tap or key picks, also not on a tab added later, and there is no tab stop. It is not passed on to the tabs. Neither its tabs nor a tab disabled by itself have a `TabIndex`, and a press on them leaves the focus where it was; the bar keeps `Selected` on the tab of its selection itself, as Bevy's tab list passes over such tabs. A tab can be disabled by itself ([disabled widgets](../design/keyboard-focus.md#disabled-widgets)).
- Touch: a tap picks, a finger that slides off, pans a scroll area or has shown a [tooltip](tooltip.md) or opened a [context menu](context_menu.md) picks nothing (`keep_panned_clicks_from_tab_list` holds the click back from Bevy's tab list), no hover look stays, and the roving stop follows the tap.
- Accessibility: `Role::TabList`; each `Role::Tab` labeled with its text, `selected` while it is `SelectedTab`, also when disabled. Bevy's tab list removes `Selected` from a disabled tab, so `sync_unindexed_selected` puts it back after it in `PostUpdate`.
- It owns these fields of its `Node`, also when the app brings the `Node`: `padding`, `column_gap` and `align_items`. A value the app gave one at spawn is kept; every other field is the app's.
- Look when disabled (see [disabled](disabled.md#look)): a disabled tab, and every tab of a disabled bar, has `text_disabled` text and no hover look. The indicator stays behind the selected tab, also when the bar or that tab is disabled.
- A tab the user picks triggers [`SelectionPicked`](../design/lists-and-selection.md#the-users-picks).

## Edge cases

- A hidden bar (`Display::None` on it or an ancestor, or hidden visibility) gives all tabs -1, so Tab skips it; the 0 returns when shown. `tab_bar.rs`'s `sync_tab_index` runs after Bevy's and visibility propagation and looks only at changed bars.
- A despawned source clears the tabs; pointing at a live one brings them back.
- Work is per change: only bars whose selection changed are followed, a hover restyles each bar once, restyling one bar reaches only its own parts through `Children` (a theme change still restyles all), a changed item text reaches only the tabs showing that item (each records itself on its item with the list's `NoteViewOf`), and `TextFont` and `Node`s are written only on a difference.

## Tests and benchmarks

- `a_tab_bar_follows_only_the_selection_it_draws_from`, `a_tab_bar_slides_its_indicator_to_a_newly_selected_tab`, `changing_an_items_text_updates_its_tab_in_place`, `a_tab_goes_when_its_item_loses_its_string_and_comes_back_with_it`, `an_item_inserted_in_the_middle_puts_its_tab_there`, `reordering_items_reorders_their_tabs`, `a_tab_bar_added_after_its_selection_shows_its_tabs`, `a_tab_bar_is_cleared_when_the_source_behind_its_selection_is_despawned`, `a_hidden_tab_bar_gives_its_tabs_tab_index_minus_one_until_shown`, `tab_skips_a_tab_bar_in_a_hidden_stack_panel`, `replacing_one_bars_selection_restyles_only_that_bar`, `hovering_a_tab_restyles_only_its_bar`, `renaming_a_shared_item_updates_the_tab_of_every_bar_that_shows_it`.
- `a_disabled_selected_tab_stays_selected` (`tests/scenarios/tab_bar.rs`, which has the UI plugin that announces `Selected`).
- `tab_bar_accessible_tab_list.ron`, `tab_bar_touch_tap.ron`.
- Workloads `tab-bars-idle`, `tab-items-adding`, `item-extras-idle`, `item-bare-idle`, `virtual-list-pickers`.
