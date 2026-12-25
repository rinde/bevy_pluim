# `scroll_area.rs`

`ScrollArea`: scrolling contents with themed scroll bars, the wheel handler, keyboard scrolling and scroll-into-view.

Read this before changing `src/scroll_area.rs` or the files under `src/scroll_area/`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [scrolling](../design/scrolling.md).

## Files

- `scroll_area.rs`: the widget: the plugin, `ScrollArea`, its bars and thumbs, scroll-into-view, the wheel and theming.
- `scroll_area/pan.rs`: a finger's pan (`TouchPans`, `OwnsTouchDrag`) and fling (`Fling`, `step_flings`).
- `scroll_area/bar_drag.rs`: a scroll bar gives up a finger on `DragTaken`.
- `scroll_area/keys.rs`: the tab stop of an area with nothing focusable inside, the keys that scroll an area and a popover's.
- `scroll_area/popup_bar.rs`: `PopupScrollBar`, the bar of a popup that scrolls itself, and `OverlayScrollBar`, what it shares with a multi-line text field's bar.

## Building

- `ScrollArea::bundle` (through `Commands`) or `ScrollArea::scene(contents, vertical, horizontal)` for `bsn!`, where `contents` is a factory `impl Fn() -> impl SceneList`. It runs on every build, so each area gets fresh contents and its own scroll bar targets; clone captured data inside the closure.
- Put a `List` or palette in one to scroll it.
- The end of a scroll (`max_scroll`) is where layout puts it, borders included. `ComputedNode::content_size` alone leaves them out, as Bevy's headless scroll bar does: see [Popup scroll bar](#popup-scroll-bar).
- Scroll-into-view leaves an axis alone on which the target spans the whole view, within a physical pixel of layout rounding (`scroll_to_show`, also used by `VirtualList`).
- A target longer than the view moves by the least that fills the view with it: its end meets the view's end when it comes from before, its start the view's start when it comes from after. So in a `VirtualList` with rows taller than the view, Down shows the top of the next row and Up the bottom of the previous one.
- `ScrollContents` has 3 px padding (`FOCUS_RING_REACH`) so an edge focus ring is not clipped; `scroll_into_view` counts it.
- Scroll-into-view moves every area around the entity, not only the nearest, up to a `FixedNode` popup; unlike the wheel ([scrolling](../design/scrolling.md#a-scroll-area-scrolls-what-the-keys-focus-into-view)).
- Accessibility: the area is a `Role::ScrollView`; bars and thumbs have no node.

## Scroll bars

- `ScrollBar` is a zero-sized immutable marker. The axis is the `orientation` of the `bevy_ui_widgets` `Scrollbar` on the same entity. A bar without a `Scrollbar` does nothing.
- Its hook queues one idempotent command that reuses or spawns exactly one `ScrollThumb` (also a `ScrollbarThumb`, no `Node` of ours), so the widget sizes, places and drags it and pages on a track click. A secondary or middle button neither pages nor drags, and another pointer leaves a held thumb alone ([`primary_press.rs`](primary_press.md)).
- While a finger or the mouse holds a thumb, a press by another on the rest of that bar does nothing.
- A thumb is at least 24 px long (`MIN_THUMB_LENGTH`, shared with the popup bar), or as long as a shorter track. Bevy's drag ignores the minimum, so a thumb at it falls behind the pointer by up to its own length.
- `show_scroll_bars` hides a bar whose axis fits, looking again when the contents lay out or the `Scrollbar` changes; `refresh_changed_scroll_bars` re-places a changed bar.
- Theming touches only the marked thumb; other children of a bar are the app's.
- The thumb background is `thumb_background(colors, hovered, pressed)` (`scroll_thumb_background`, `hovered_item`, `pressed_background`), used by the pointer handler, the `ScrollbarDragState` restyle and `theme_scroll_area`, so a theme change keeps the hover color.

## Wheel

- `update_scroll_position` scrolls any `ScrollPosition` under the pointer. Each message is applied and clamped in turn, never summed; a frame without one returns at once.
- It writes only a position that changes, so a wheel at a limit marks nothing changed and leaves an open `Combo` open.
- Events go to the nearest scrollable ancestor of the hovered node, stopping at a `FixedNode`. Over nested areas only the innermost scrolls; nothing is passed on at a limit.
- A sideways-only area takes a vertical turn as horizontal.
- Ctrl swaps the two parts of an event. Shift does too, unless the event already has a horizontal part: macOS turns the wheel itself then. A swapped plain wheel step does nothing in an area that scrolls only up and down.
- A line turn moves by Bevy's `MouseScrollPixelsPerLine` (100 px by default, also without the resource); a pixel turn by the pixels it reports.

## Keyboard

- An area is a tab stop (with the focus ring) only while its contents overflow on an axis it scrolls and nothing inside has a `TabIndex` of 0 or more, so its contents could not be reached otherwise. A scroll area inside does not count; the outer and the inner one are then both stops.
- `sync_scroll_stops` looks inside an area again when it starts or stops overflowing, a `TabIndex` changes or goes, or something focusable is reparented or hidden. Not for a scroll alone, so scrolling walks no subtree. An area that stops qualifying while focused stays a stop until the focus leaves.
- The stop is a `TabStop` with the crate-private `ScrollStop` marker; a `TabIndex` the app put on an area is left alone.
- While the area itself is focused, the arrows move a wheel line (`MouseScrollPixelsPerLine`), Page Up and Page Down the visible length, Home and End go to the ends (up and down, or sideways in a sideways-only area). Keys of an axis it scrolls do not bubble on, also at a limit.
- The same keys bubbling up from a focused descendant, one that no widget kept, scroll the area too, so text around the controls can be reached. The area keeps a key only if it moves: at a limit, or on an axis it does not scroll, the key goes on to an area around it and then to the app. A held key or a release can so reach the app after the press that reached the limit was kept.
- A descendant's key is left alone when it comes through a `FixedNode` below the area (a popup, a modal), while Control, Alt or Super is held, and, for the arrows, when the focused node has `AutoDirectionalNavigation` or an edge that way in the `DirectionalNavigationMap` ([directional navigation](../design/keyboard-focus.md#directional-navigation-is-the-apps)). Page Up, Page Down, Home and End still scroll then.
- A key that moves the area ends its fling, as any other move of the `ScrollPosition` does.
- A press in such an area (text, a scroll bar) focuses it, as for any tab stop.
- A [`Popover`](popover.md) that overflows takes the same keys while it has the focus itself, with or without something focusable inside. One that fits lets them go on.

## Rounded corners

An area clips to a rectangle. One at the bottom of a rounded `Card` needs the opt-in `ClearOfCorners`, which keeps a bottom margin of `panel_radius`; removing it sets that margin to zero. `Panel` does this for its body itself.

## Popup scroll bar

`PopupScrollBar { list }` is the bar of a popup that scrolls itself (a capped combo list, a `Popover`). It is a child of it, inside its borders, above its rows (`ZIndex(1)`, so a press does not pick the row behind). `place_popup_scroll_bars` keeps it at the visible top and right edge, hidden while the rows fit inside the borders. A press or release on it counts as inside the popup.

Its `Scrollbar` targets not the list but a stand-in child of the bar (`scroll_stand_in`, shared with the multi-line [text field](text_field.md)): Bevy scrolls to `content_size - size`, which on a bordered node stops short of `max_scroll`. The stand-in's `ComputedNode` is the list's size with that range, and `place_popup_scroll_bars` keeps the two `ScrollPosition`s alike, so a drag or track click reaches the list in `PostUpdate`, before layout.

## Touch

- A finger drag on a thumb scrolls and a tap on the track pages; the thumb rests again after the lift.
- **Pan:** a one-finger drag over contents scrolls (`pan_with_finger`, through `scroll_by`, shared with the wheel). Each node under the finger names an area as the wheel would; the one of the front-most hit (camera order, then depth, never event order) wins, or the innermost one nested in it. A sideways-only area takes a mostly vertical drag as horizontal, unless a vertical area is around it (next bullet). A press on a node with the crate-private `OwnsTouchDrag` marker (required by `Slider`, `NumericStepper` and `ScrollBar`) inside that area or in front of it keeps its own drag (but see [Fling](#fling) for a slider or stepper in a flinging area); one behind it and outside it does not stop the pan, and gets a `DragTaken` when the pan starts or the touch stops a fling ([`scrolling.md`](../design/scrolling.md#a-scroll-areas-scroll-position-is-kept-in-range)).
- **A sideways row in a list:** unlike the wheel, which over such a row scrolls only the row, a finger can move the area around it. This applies when the area the press resolves to scrolls sideways only and an ancestor scrolls vertically (two-way included) with something to scroll; the nearest such ancestor is taken, and a `FixedNode` ends the search outwards (it can be that ancestor). The finger's travel as it first passes `DRAG_THRESHOLD` decides until the lift (`AxisLock`): mostly vertical (`|y| > |x|`) pans and flings the ancestor, with nothing passed back to the row at its limit; otherwise, ties included, the row follows the horizontal travel only, for the pan and the fling. Which flings a press stops does not change.
- `TouchPans` forgets a finger when its pointer entity is despawned.
- It is a pan once the finger moves more than `DRAG_THRESHOLD` (3 px). Then the content follows the whole travel, and the press is ended on every node under the finger and its ancestors, inside the area or not (`end_press`, `Cancel(CancelCause::Widget)`), so buttons do not activate; a slider, stepper or scroll bar seen through it ends its own on `DragTaken`; a scroll bar also puts its target back where it was at the press. `TouchPans` remembers it, `lib.rs` sends no `Click`, and combos ignore the lift. A shorter drag is a tap.
- A long press can claim a finger (`TouchPans::claim`, from [`ContextMenu`](context_menu.md) or a [`Tooltip`](tooltip.md)): it then counts as panned, and its drag scrolls nothing and flings nothing.

## Fling

- A pan lifted while moving keeps scrolling and slows down. Velocity is per axis over the last `VELOCITY_WINDOW` (100 ms) of samples; under `MIN_FLING_SPEED` (100 px/s) there is none.
- Only the flung area has the crate-private `Fling { velocity, expected }`; `step_flings` runs only when one exists. Decay is exponential (`DECELERATION_PER_MS`, 0.998) and integrated exactly, so travel does not depend on frame rate.
- It ends under `STOP_FLING_SPEED` (30 px/s), when every axis is at a limit, or when something else moved the position (`expected` differs: scroll bar drag, `scroll_into_view`, layout). A wheel turn removes it.
- A moving fling closes a `Combo` in the area. No rubber band or bounce (a non-goal).
- A touch whose press resolves to an area (the one a pan would scroll) that is flinging, or is nested in a flinging one, stops those flings and is no tap, for any node under the finger; a pan then picks its area as any other does (the innermost one, but see *A sideways row in a list* under [Touch](#touch)). A `FixedNode` ends the search outwards, and a flinging area not around the resolved one runs on. `catch_flings` runs in `Update`, once the whole press is gathered and Bevy has inserted `Pressed`; a pan continues from there.
- A slider or stepper inside a flinging area is content like any other: the touch stops the fling and the control gets a `DragTaken`, so it keeps its value and a drag pans. One outside the area, in front of it, keeps its drag and leaves the fling running.
- A scroll bar keeps its drag and stops the flings of what it scrolls and of the areas around that, unless it is only seen through the panned area.
- Known edges: a lift outside any pickable node sends no `Released`, so no fling starts.

## Tests and benchmarks

- Scenes: `a_scroll_area_scene_gives_every_build_its_own_fresh_contents`, `a_cached_scroll_area_scene_builds_fresh_contents_each_time_it_is_spawned`, `a_scroll_area_factory_with_a_captured_handle_builds_asset_scenes_again_and_again`.
- Popup bar: `a_popup_bar_shows_for_rows_that_overflow_by_no_more_than_the_borders`, `dragging_the_thumb_of_a_bordered_popup_reaches_the_end`, `a_track_click_of_a_bordered_popup_pages_to_the_end`, `the_thumb_of_a_popup_follows_a_list_scrolled_without_it`.
- Bars and wheel: `a_scroll_thumb_over_ten_thousand_rows_is_long_enough_to_grab`, `the_thumb_of_a_long_combo_popup_is_long_enough_to_grab`, `dragging_the_thumb_of_a_long_virtual_list_over_its_track_shows_the_last_row`, `changing_the_headless_orientation_shows_or_hides_the_bar_by_its_new_axis`, `an_app_owned_child_of_a_scroll_bar_survives_theming_and_reinserting_the_marker`, `a_wheel_that_cannot_move_a_scroll_area_does_not_mark_its_position_changed`, `a_wheel_at_the_limit_leaves_an_open_combo_in_the_scroll_area_open`, `a_wheel_line_moves_areas_popup_lists_and_virtual_lists_by_bevys_pixels_per_line`, `a_wheel_line_is_bevys_default_in_an_app_without_pixels_per_line`, `shift_or_control_turns_a_wheel_step_sideways`, `shift_leaves_a_wheel_event_with_a_horizontal_part_as_it_is`, `control_swaps_both_parts_of_a_wheel_event_with_or_without_shift`, `a_shift_wheel_step_does_nothing_in_an_area_that_scrolls_only_up_and_down`, `an_area_that_scrolls_only_sideways_takes_a_wheel_step_with_or_without_shift`; `scroll_area_thumb_colors.ron`, `scroll_area_wheel_vertical_turn_scrolls_horizontal_area.ron`, `scroll_area_wheel_nested_horizontal_in_vertical.ron`, `scroll_area_in_card_stays_clear_of_rounded_corners.ron`, `scroll_area_accessible_scroll_view.ron`, `combo_popup_scroll_bar.ron`.
- Keyboard: `tab_reaches_a_panel_body_with_nothing_focusable_and_the_keys_scroll_it`, `a_panel_body_that_fits_or_holds_something_focusable_is_no_tab_stop`, `a_focused_area_that_stops_overflowing_is_a_stop_until_the_focus_leaves`, `the_keys_scroll_the_body_of_a_modal_that_holds_only_text`, `scrolling_alone_does_not_look_inside_an_area_again`, `a_scrolling_key_stops_a_fling`, `the_keys_a_focused_control_leaves_scroll_the_area_around_it`, `a_key_that_cannot_move_the_area_around_the_focus_goes_on`, `a_shortcut_or_a_directional_navigation_arrow_does_not_scroll_the_area_around_the_focus`, `the_keys_of_a_text_field_do_not_scroll_the_area_around_it`, `the_keys_of_a_popup_do_not_scroll_the_area_around_it`, `an_inner_area_at_its_end_hands_the_keys_to_the_area_around_it`.
- Touch: `a_vertical_drag_on_a_row_in_a_list_pans_and_flings_the_list_not_the_row`, `a_row_locked_drag_that_turns_vertical_moves_and_flings_nothing_more`, `a_diagonal_drag_on_a_row_in_a_list_is_the_rows`, `a_row_takes_a_vertical_drag_sideways_when_no_area_around_it_can_scroll`, `a_vertical_drag_on_a_row_pans_the_nearest_area_around_it_that_can_scroll`, `a_finger_that_stops_a_fling_on_a_row_still_pans_the_list_vertically`, `scroll_area_touch_row_in_list.ron`, `a_pan_activates_no_button_under_the_finger_outside_its_area`, `catching_a_fling_activates_no_button_under_the_finger_outside_its_area`, `a_press_pans_the_front_most_of_unrelated_areas_under_the_finger`, `a_hit_on_a_higher_camera_is_in_front_whatever_its_depth`, `nesting_and_depth_pick_the_same_area_in_every_order_of_three`, `what_is_known_of_a_finger_goes_with_its_pointer`, `a_finger_on_a_slider_or_a_numeric_stepper_pans_no_scroll_area`, `a_slider_behind_the_front_most_scroll_area_does_not_veto_the_pan`, `a_slider_in_front_of_the_scroll_area_under_the_finger_vetoes_the_pan`, `a_slider_inside_the_panned_area_vetoes_the_pan_even_behind_its_other_nodes`, `a_finger_that_moves_past_the_threshold_pans_and_activates_nothing_and_one_that_does_not_taps`, `a_finger_that_pans_an_area_leaves_the_value_of_a_slider_seen_through_it`, `a_finger_that_pans_an_area_leaves_the_value_of_a_stepper_seen_through_it`, `a_finger_that_stops_a_fling_leaves_the_value_of_a_slider_seen_through_it`, `a_finger_that_taps_an_area_still_reaches_a_slider_seen_through_it`, `a_pan_over_a_disabled_slider_leaves_the_value_the_app_set`, `a_second_finger_that_pans_an_area_leaves_the_drag_of_a_slider_to_the_first`, `a_second_finger_that_pans_an_area_leaves_the_scrub_of_a_stepper_to_the_first`, `a_finger_that_pans_an_area_puts_back_the_target_of_a_scroll_bar_seen_through_it`, `a_finger_that_taps_an_area_still_pages_a_scroll_bar_seen_through_it`, `a_finger_that_stops_a_fling_leaves_a_scroll_bar_seen_through_it`, `a_second_finger_that_pans_an_area_leaves_the_drag_of_a_scroll_thumb_to_the_first`, `a_second_finger_pages_no_track_of_a_bar_until_its_thumb_is_let_go`; `scroll_area_touch_thumb_drag.ron`, `_tap_pages.ron`, `_looks.ron`, `scroll_area_touch_pan_*.ron`, `list_touch_pan_picks_nothing.ron`, `virtual_list_touch_pan_rows_follow.ron`, `combo_touch_pan_capped_popup.ron`, `combo_touch_popup_scroll_bar.ron`, `panel_touch_pan_body.ron`.
- Fling: `a_fling_travels_as_far_in_frames_of_a_quarter_the_length`, `a_fling_into_the_end_of_the_area_stops_at_the_end_without_overshoot`, `a_slow_pan_does_not_fling`, `a_pan_that_rests_before_the_finger_lifts_does_not_fling`, `a_sideways_only_area_flings_on_a_vertical_pan`, `a_new_touch_stops_a_fling_and_taps_nothing`, `a_finger_catches_only_the_fling_of_the_area_its_press_resolves_to`, `a_finger_on_a_flinging_area_stops_it_unless_a_slider_is_in_front`, `a_finger_on_an_area_nested_in_a_flinging_one_stops_it_and_taps_nothing`, `a_finger_on_a_slider_in_a_flinging_area_stops_it_and_leaves_the_value`, `a_finger_on_a_stepper_in_a_flinging_area_stops_it_and_steps_nothing`, `a_finger_on_a_scroll_bar_stops_the_fling_of_its_area_and_keeps_the_drag`, `a_finger_on_a_scroll_bar_outside_a_flinging_area_leaves_it_running`, `a_wheel_turn_stops_a_fling`, `a_fling_that_moves_closes_a_combo_in_the_area_and_one_at_its_limit_marks_nothing_changed`, unit tests in `src/scroll_area/pan.rs`; `scroll_area_touch_fling.ron`, `_slow_drag_does_not_fling.ron`, `_fling_stops_at_the_limit.ron`, `_fling_stopped_by_touch_and_wheel.ron`.
- Scroll-into-view: `every_scroll_area_around_a_target_scrolls_to_show_it`, `an_outer_area_scrolls_for_a_target_the_inner_one_already_shows`, `an_outer_area_shows_only_what_the_inner_one_shows_of_a_large_target`, `a_target_longer_than_the_view_is_aligned_by_its_nearest_edge` (unit test in `src/scroll_area.rs`), `a_longer_target_partly_in_view_moves_to_its_nearest_edge_on_both_axes_and_stays_there`, `keys_put_the_nearest_edge_of_a_virtual_list_row_taller_than_the_view_at_that_edge`, `an_axis_on_which_a_target_spans_the_view_keeps_its_scroll_position`, `a_spanning_target_with_an_edge_less_than_a_pixel_inside_the_view_keeps_the_scroll_position`, `a_key_keeps_the_sideways_scroll_of_a_wider_virtual_list_at_a_fractional_ui_scale`, `a_key_leaves_the_scroll_position_of_a_virtual_list_row_that_spans_the_view`, `a_scroll_into_view_stops_at_a_popup_that_scrolls`, `a_scroll_into_view_that_propagates_is_answered_once`, `keys_in_a_list_in_a_nested_scroll_area_scroll_both_areas`; `scroll_area_keyboard_scrolls_item_into_view.ron`, `scroll_area_tab_scrolls_the_focus_into_view.ron`, `scroll_area_tab_scrolls_the_active_row_into_view.ron`.
- Workloads `scroll-flings-idle`, `scroll-flings-active` ([benchmarks](../benchmarks.md#fling-801)), `wheel-deep`, `wheel-deep-idle`.
