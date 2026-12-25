# `segmented_control.rs`

`SegmentedControl`: a track of segments that picks one item (or, over a zero-or-one selection, one or none), with optional icons.

Read this before changing `src/segmented_control.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [keyboard focus and navigation](../design/keyboard-focus.md), [lists and selection](../design/lists-and-selection.md).

## Behavior

- A track of `Segment` `Button`s over a `Selection` of `Item<String>` (own or `Selection::Ref`), normally `One`. `Activate` sets the selection to the item.
- One tab stop at the selected segment; arrows move and pick (`RovingGroup`).
- The selected look is a `SegmentIndicator` ([indicator](indicator.md)); segment backgrounds are transparent and text colors follow selection and hover.
- A changed item text updates in place; inserted or reordered items are ordered without respawning the others; a second segment of one item is despawned.
- An item with no `Item<String>` has no segment, also when it loses it later; its segment comes back with the string. The `Selection` is not changed.
- It can be inserted before or after its `Selection`. It is its own widget, not a `List` style.
- `InteractionDisabled` goes on the widget: it is passed on to every segment, also one added later, so no click, tap or key picks and there is no tab stop. An entry can also be disabled by itself, and stays so ([disabled widgets](../design/keyboard-focus.md#disabled-widgets)).
- Touch: a tap picks, a finger that slides off picks nothing, no hover look stays, and the roving stop follows the tap.
- Accessibility: `Role::RadioGroup` of `Role::RadioButton`s with `toggled` following `Selected`; the segments keep `Button`, so `Role(role: Button, ..)` still finds them.
- It owns these fields of its `Node`, also when the app brings the `Node`: `padding`, `column_gap` and `align_items`. A value the app gave one at spawn is kept; every other field is the app's.
- Look when disabled (see [disabled](disabled.md#look)): a disabled segment has `text_disabled` text and icon and no hover look; the indicator stays behind the selected one.
- A segment the user picks or clears triggers [`SelectionPicked`](../design/lists-and-selection.md#the-users-picks).

## Clearable (`ZeroOrOne`)

- Activating the picked segment (click, tap, Space, Enter) clears the selection; no segment looks selected and the indicator hides.
- It reads as toggle buttons: a `Role::Group` of `Role::Button`s with `toggled`. Nodes re-sync when the selection's variant changes.
- Over `One` the picked segment stays picked. `ZeroOrMore` and `OneOrMore` are not supported.

## Icons and labels

- `ItemIcon(Handle<Image>)` next to an item's `Item<String>` (works in `bsn!`) gives its segment a `SegmentIcon`: a plain 16 px `ImageNode` before the text (not an `Icon`: no `IconColor` role is `segmented_selected_text`), tinted with the text color.
- `SegmentLabels::{Shown (default), Hidden}` (immutable): `Hidden` hides the text of items with an icon and gives the segment a `Tooltip` with it; items without an icon keep their text. The accessible name is always the text.
- The widget removes only tooltips it added (`OwnedTooltip`); an app's `Tooltip` with other text is never overwritten. An app tooltip with exactly the same text cannot be told apart.
- Icons, text display and tooltips update in place.

## Edge cases

- A despawned source (the selection behind `Selection::Ref`) clears the segments; pointing at a live one brings them back.
- Work is per change and per affected control: `selection_change` follows only controls whose own or referenced selection changed, a hover change or an added icon restyles each control once, a changed item text or icon reaches only the segments showing that item (each records itself on its item with the list's `NoteViewOf`), and a segment's `TextFont` and `Node`s are written only on a difference.

## Tests and benchmarks

- `a_segmented_control_slides_its_indicator_to_a_newly_selected_segment`, `changing_an_items_text_updates_its_segment_in_place`, `a_segment_goes_when_its_item_loses_its_string_and_comes_back_with_it`, `an_item_inserted_in_the_middle_puts_its_segment_there`, `reordering_items_reorders_their_segments`, `a_segmented_control_added_after_its_selection_shows_its_segments`, `a_segmented_control_follows_only_the_selection_it_draws_from`, `replacing_one_controls_selection_restyles_only_that_control`, `thousands_of_tabs_and_segments_are_built_and_reordered_in_item_order`, `restyling_segments_tabs_and_toggle_options_with_an_unchanged_font_writes_no_text_font`, `a_segmented_control_is_cleared_when_the_source_behind_its_selection_is_despawned`, `renaming_a_shared_item_updates_the_segment_of_every_control_that_shows_it`, `a_change_of_one_item_leaves_the_segments_of_other_items_alone`.
- Icons: `changing_or_removing_an_item_icon_updates_its_segment_in_place`, `many_icon_segmented_controls_keep_one_icon_and_hidden_label_per_segment`, `segmented_control_icons_*.ron`.
- Clearable: `a_clearable_segmented_control_is_a_group_of_toggle_buttons`, `clicking_the_picked_segment_of_a_zero_or_one_control_clears_it`, `enter_or_space_on_the_picked_segment_of_a_zero_or_one_control_clears_it`, `activating_the_picked_segment_of_a_one_control_keeps_it`.
- `segmented_control_accessible_radio_group.ron`, `segmented_control_touch_*.ron`.
- Workloads `segment-items-adding`, `segmented-controls-idle`, `segmented-controls-selection-changing`, `item-extras-idle`, `item-bare-idle`, `virtual-list-pickers`.
