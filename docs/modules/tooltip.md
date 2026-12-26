# `tooltip.rs`

`Tooltip`: a popup shown after the pointer rests on a node, on a long press, or on keyboard focus on it or in it.

Read this before changing `src/tooltip.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [popups](../design/popups.md).

## Behavior

- `Tooltip { text }`: after the pointer rests on the node for `TOOLTIP_DELAY_SECS` (0.5 s) a `TooltipPopup` `Float` (`card_surface`, `border`, small text) is spawned as a child, hidden until laid out, then centered under the node.
- It stays 6 px inside the window and goes above when it would run off the bottom. It never takes the pointer. `GlobalZIndex` 1150, above toasts, whose buttons have tooltips, or one more than a higher one around the node ([popups](../design/popups.md)).
- It is at most 320 px wide, and 12 px less than a narrower window. Longer text wraps, within a word if the word does not fit. A popup whose width limit changes is placed after it has been laid out again.
- While nothing of the node is inside all of what clips it (scrolled out of a [`ScrollArea`](scroll_area.md), or nested ones that leave no common part of it, say), the popup is hidden, also for keyboard focus; it is back as soon as part of the node is.
- Leaving the node, pressing it or its `Activate` hides it; after a press or `Activate` it stays hidden until the node is hovered or focused anew.
- While a `NumericStepper` scrub holds `HoverLock`, none shows or counts its delay.
- `IconButton` and underlined `Toolbar` buttons get one.

## Accessibility

- The text is the `description` of the node's `AccessibilityNode`, whether the popup shows or not. A node without one is not given one; it is described once it has one.
- A text that is empty or equals the label is left out, since an `IconButton` uses its name for both.
- A `Role::Label` node ([`Label`](label.md), [`EllipsisLabel`](ellipsis_label.md), [`Kbd`](kbd.md)) carries its text as the value, so a text equal to that is left out too. The value of any other role is content, not a name, and does not count. The upper-case form of the text counts too, as an overline `Label`'s value is in upper case.
- `Combo`, `FilterCombo`, `ColorPaletteCombo` and `TextField` take the focus on a part: the button, or the field's input. Their tooltip describes that part; the widgets mark it with the crate-private `FocusNodeOf`. A `Tooltip` on the part itself wins. A popup's contents (a `FilterCombo`'s search box) are not described.
- A description from elsewhere (the app, `Badge`, `SettingRow`, `TextFieldError`) stays. A `Badge` puts its text after an app's description, never after the tooltip's. `TooltipDescription` records what the tooltip wrote, and only that is updated or cleared; when the other description is cleared, the tooltip's returns.
- `sync_accessibility` runs after `AccessibilitySync`, where the labels are set, and visits only changed `Tooltip`s and `AccessibilityNode`s and removed `Tooltip`s.

## Keyboard focus

- The keyboard focus is `InputFocus` while `InputFocusVisible` is set. The nearest `Tooltip` node at or around the focused entity shows its popup after the same delay; it goes when the focus leaves that node, the focused entity is activated or a press clears `InputFocusVisible`.
- So a `Tooltip` on a `TextField`, a `Combo` or an app's own container shows while anything focusable in it has the focus. Moving the focus within the node keeps the popup, and does not bring back a dismissed one.
- An inner `Tooltip` wins, as on hover: a `NumericStepper`'s - and + show their own names, so the stepper's tooltip shows on the keyboard only while its value is being typed.
- The search does not leave a `Float`: focus in a combo's or popover's popup shows no tooltip of the node that holds the popup, which would cover it.
- Focus from a click or a tap shows none, since the press clears `InputFocusVisible`.
- Arrow keys in a `Toolbar` or `SegmentedControl` move the focus, so the popup follows the entry.
- The popup takes neither focus nor keys.

## One at a time

- Each hover start, touch press and keyboard focus coming to a node claims the popup for its node (`TooltipClock::claim`); of the hovered, held and focused nodes only the newest claim shows, so a resting pointer does not compete with Tab.
- When that node is left, the next newest still hovered or focused one shows after the delay.
- Of nested nodes entered in one frame, the inner one claims last.

## Touch (long press)

- A finger is not `Hovered`. `track_touch` observes `MouseEvent`: a press on the node or a descendant starts a `TouchPress`; the first finger wins.
- After the delay, if the finger has not moved more than `DRAG_THRESHOLD` (3 px), the popup shows (`TouchPopup`), above the node when it fits, since the finger covers what is below.
- A lift or cancel of the finger ends the touch and hides the popup, also when no node is told, as of a tap within one frame (`FingerLifted`, [`primary_press.rs`](primary_press.md)). So does leaving the pressed entity, and before the popup shows a drag past the threshold.
- When the popup shows, the finger is claimed (`TouchPans::claim`): `Pressed` is removed from every node under it and their ancestors, each gets a `MouseKind::Cancel(CancelCause::Widget)`, so `Button` fires no `Activate` on the lift.
- The popup takes no input, so a `Slider`, `NumericStepper` or scroll bar that is the `Tooltip` node, lies inside it or contains it keeps its drag and value (a kept slider also its `Pressed`, and a track jump stands). It is the `Tooltip` node that decides, not the node that heard the press. The popup stays up while a slider is dragged and goes once a stepper scrubs (`HoverLock`).
- A `Slider`, `NumericStepper` or scroll bar only seen through another node gives up the finger (`DragTaken`), and stays given up until the lift, also when the finger first moves afterwards.
- The claimed finger counts as panned: its lift sends no `MouseKind::Click`, picks no `List` row or `TabBar` tab and closes no popup, and its drag scrolls nothing. A widget that picks on `Released` would not be covered.
- A short tap shows nothing and activates as usual.
- A node with the crate-private `NoLongPress` starts no `TouchPress`: a [`NumericStepper`](numeric_stepper.md)'s - and + repeat while held instead. Their tooltip still shows on hover, and an ancestor's does not stand in.

A press at or inside a [`ContextMenu`](context_menu.md) node starts no long press: the menu opens instead. Opening a context menu also hides the tooltips at that node until it is hovered or focused anew.

## Edge cases

- Only nodes marked `TooltipActive` (hovered, touched or keyboard-focused) are visited, so a hover counts from the next frame.
- An empty text shows no popup, and emptying it hides a showing one.
- `place_popups` writes `left` / `top` only on a difference.

## Tests and benchmarks

- Unit tests in `tooltip.rs`: `only_a_hovered_or_showing_tooltip_is_visited`, `an_unmarked_tooltip_is_not_visited_in_a_quiet_frame`, `a_touch_is_visited_only_while_it_is_down_or_its_popup_shows`, `a_short_tap_or_a_moving_touch_shows_no_popup`, `only_the_first_finger_counts_and_a_cancel_ends_it`.
- `tests/headless/tooltip.rs`: `a_press_and_a_lift_in_one_frame_leave_no_long_press_waiting`, `a_tap_in_one_frame_on_a_plain_node_shows_no_tooltip`.
- `a_tooltip_stays_hidden_while_a_numeric_stepper_is_scrubbed`, `a_resting_tooltip_marks_no_node_changed`.
- `a_tooltip_describes_its_node_and_follows_a_changed_or_removed_tooltip`, `a_tooltip_that_repeats_the_label_describes_nothing`, `a_tooltip_that_repeats_a_text_nodes_value_describes_nothing`, `a_tooltip_that_repeats_a_value_of_another_role_still_describes_it`, `a_reset_accessibility_node_is_described_again_and_an_idle_frame_writes_none`, `a_description_the_app_set_stays_beside_a_tooltip`, `a_setting_row_keeps_its_description_beside_a_tooltip`, `a_badge_describes_its_button_before_the_tooltip_does`, `a_badge_and_an_app_description_leave_the_tooltip_text_out`.
- `a_long_press_that_shows_a_tooltip_selects_nothing_on_the_lift`, `a_long_press_that_shows_a_tooltip_activates_no_button_outside_its_nodes`, `a_long_press_that_shows_a_tooltip_takes_the_scrub_of_a_stepper_behind_it`, `a_long_press_that_shows_a_tooltip_takes_the_drag_of_a_slider_behind_it`, `a_long_press_that_shows_a_tooltip_puts_back_the_target_of_a_scroll_bar_behind_it`, `a_slider_with_a_tooltip_*`, `a_stepper_with_a_tooltip_*`, `a_slider_beside_another_node_in_a_tooltip_*`, `a_tooltip_on_a_*_describes_its_*`, `a_text_field_error_and_a_tooltip_share_the_description_of_the_input`, in `tests/headless/tooltip.rs`.
- `a_tooltip_that_repeats_a_label_adds_no_description`, `a_long_tooltip_wraps_and_stays_inside_the_window`, `a_tooltip_in_a_narrow_window_is_first_shown_laid_out_at_its_narrower_limit`, `a_focused_tooltip_hides_while_its_node_is_scrolled_out_of_view` and `a_focused_tooltip_hides_while_nested_clips_leave_nothing_of_its_node_visible`, in `tests/scenarios/tooltip.rs`, with real layout.
- Keyboard focus and claims, in `tests/headless/tooltip.rs`: `tab_shows_*`, `activating_a_focused_node_*`, `a_click_or_a_tap_*`, `only_the_node_hovered_or_focused_last_*`, `of_nested_tooltips_*`, `arrow_keys_in_a_*`, `escape_closes_a_modal_*`, `a_tooltip_on_a_text_field_*`, `a_tooltip_on_a_numeric_stepper_*`, `a_tooltip_around_focusable_nodes_*`, `focus_in_a_popup_*`.
- `tooltip_touch_long_press.ron`, `_toolbar.ron`, `_segmented_control.ron`.
- Workloads `tooltips-hovering`, `tooltips-scrubbing`.
