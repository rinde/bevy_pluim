# `filter_chips.rs`

`FilterChips`: a wrapping row of pill chips that picks one `Item<Chip>`.

Read this before changing `src/filter_chips.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [keyboard focus and navigation](../design/keyboard-focus.md), [lists and selection](../design/lists-and-selection.md).

## Behavior

- A wrapping row (6 px gap) of 30 px pill `ChipView`s over a `One` `Selection` (own or `Selection::Ref`) of `Item<Chip>` (`Chip { label, count: Option<usize> }`).
- Each chip is a `Button` that picks its item on `Activate`. The row is one tab stop with arrow keys that move and pick (a `RovingGroup`, see [composite widgets](../design/keyboard-focus.md#composite-widgets-are-one-tab-stop-with-arrow-keys)).
- The active chip is filled with `chip_on` / `chip_on_ink`; others are outlined in `chip_border` with `text_secondary` text (`text_primary` on hover) and the count at 0.6 alpha. Text size is `Theme::font_size_chip`.
- A chip's `ChipRefs` is read-only: `label()` and `count()` are its text children.
- Editing a `Chip` updates its text in place. Adding, removing or reordering items reconciles by item (`plan_views` / `order_views`): a kept chip keeps its entity, focus and hover.
- `InteractionDisabled` goes on the widget: it is passed on to every chip, also one added later, so no click, tap or key picks and there is no tab stop. An entry can also be disabled by itself, and stays so ([disabled widgets](../design/keyboard-focus.md#disabled-widgets)).
- Touch: a tap picks, a finger that slides off picks nothing, no hover look stays, and the roving stop follows the tapped item.
- Accessibility: the row is a `Role::RadioGroup`, each chip a `Role::RadioButton` labeled with label and count (`Waiting 3`), toggled while active.
- It owns these fields of its `Node`, also when the app brings the `Node`: `flex_wrap`, `align_content`, `column_gap` and `row_gap`. A value the app gave one at spawn is kept; every other field is the app's.
- Look when disabled (see [disabled](disabled.md#look)): a disabled chip has `text_disabled` text, its count a fainter shade, and no hover look; the active chip keeps its fill.
- A chip the user picks or lets go triggers [`SelectionPicked`](../design/lists-and-selection.md#the-users-picks).

## Edge cases

Work is per change, never per frame:

- `sync_chips` looks only at the widgets `StructureChanges::affected` names.
- `restyle_changed_chips` restyles only the chips of rows whose selection changed, hovered chips and chips of a changed item.
- `TextFont` is written only when it differs: a write makes Bevy lay the whole tree out again.

## Tests and benchmarks

- `a_structural_change_to_chips_keeps_the_views_and_the_focus_of_the_items_that_stay`, `filter_chips_do_not_look_at_their_chips_in_a_frame_without_a_change`, `filter_chips_restyle_only_the_rows_whose_selection_changed`, `a_hover_and_an_item_edit_are_restyled_in_a_frame_where_a_selection_changed`, `restyling_filter_chips_with_an_unchanged_font_writes_no_text_font`, `hovering_a_filter_chip_writes_no_text_font`, `restyling_filter_chips_with_a_changed_font_still_writes_it`, `filter_chips_leave_their_accessibility_nodes_alone_on_idle_frames_and_for_other_chips`, `a_filter_chips_row_clears_and_refills_as_its_source_is_replaced_emptied_and_restored`.
- `filter_chips_accessible_radio_group.ron`, `filter_chips_touch.ron`.
- Workloads `filter-chips-idle`, `-editing`, `-one-changing`, `-selection-changing`, `-restyling`.
