# `primary_press.rs`

Crate-private guard that lets only a primary button or a finger drive Bevy's headless `Button`, `Checkbox`, `Slider` and `Scrollbar`, the app's own too, and lets go of a press whose end reached no node.

Read this before changing `src/primary_press.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer, touch and buttons](../design/pointer-and-buttons.md#buttons-are-bevyui_widgetsbutton).

## Behavior

A press or drag is rejected when its button is not the primary one, or when a secondary or middle button is held on the same widget (or a child of it). A finger is the primary button.

Bevy's observers run in no set order with ours, and all see the world as it was before any of their commands, so each effect is held back where it can be:

- `Pressed` (buttons, checkboxes, sliders): removed as Bevy's queued insert adds it.
- A checkbox's click: Bevy's toggles on it without looking at `Pressed`, so a checkbox that lost a press (rejected here, taken over through `end_press`, or disabled while held) is muted with an `ActivateOnPress`, which its click observer skips. It is removed after its last button's release, or before the next press is sent, since a muted checkbox would toggle on that press. Pointers still down on it when it is unmuted have lost their press: their release is kept off it (`hide_lost_presses`), or their lift would toggle it. Its click is stopped at the checkbox, as Bevy stops an unmuted one, so no ancestor gets it.
- `Activate` of an `ActivateOnPress` button, the `ValueChange` of a slider track click and the page scroll of a scroll bar track cannot be taken back. A system before picking's `pointer_events` reads the `PointerInput` presses and the `HoverMap`, then removes `ActivateOnPress`, sets `TrackClick::Drag` and records the target's `ScrollPosition`; a system after it restores all three.
- Focus: Bevy's checkbox takes it on any press, also when disabled. For a press on a disabled one the system before `pointer_events` keeps the whole `InputFocus`, and the one after puts it back, so no focus events are sent.
- Drags: Bevy marks the `SliderDragState` or `ScrollbarDragState` as dragging at `PointerDragStart`; a queued command unmarks it before the first `PointerDrag`. A slider also loses `Pressed` and its pointer capture. The same is done for a finger whose drag of the widget was taken (`TouchPans::took`, [scrolling](../design/scrolling.md)), whenever it first moves.

A widget that one pointer holds is kept from the others: `set_aside_other_pointers` takes a `Holder` out of the hover maps for another pointer's button events and `put_hits_back` restores them after `pointer_events`. A hit that is new in such a frame has had no `Over` yet, so `catch_up` keeps it out of the previous map in the next frame, and picking sends `Over` and `Enter` then, or no `Out` if the pointer has left. What the pointer came from is deferred with it: `defer_departures` takes it out of the previous map and `catch_up` puts it back in the next frame, so `Out` and `Leave` are sent along with `Over` and `Enter`, and the shared ancestors get neither a `Leave` nor an `Enter` of their own. A hit is kept off only if the first button, checkbox, slider, scroll thumb or item view at or above it is the held one, so a button inside a held row or button still works for another pointer. An `Over` leaves a held button, item view or thumb looking pressed, and so does another pointer's `Out` while the holder is on it (`Holders`, which tells the `MouseEvent` producer). `Slider` uses it with a holder of its own. Every headless `Button` and `Checkbox`, the app's own and a [`Switch`](switch.md) too, and every [`ItemView`](list.md) is held by the pointer whose primary press it took, while it has `Pressed`: another pointer's tap neither activates, toggles nor picks it, nor ends the press, and once the press is over (a lift, a cancel, a pan or long press that takes it) the next pointer gets it. The - and + of a `NumericStepper` are such buttons. A [`ScrollArea`](scroll_area.md) bar with a held thumb keeps only its track from other pointers, through `SetAside::hold_back`.

Every system that takes hits out of the hover maps runs in the `HidesHits` set: after picking has read them for `Interaction`, `Hovered` and `DirectlyHovered`, so a hidden mouse hit drops no hover state, and before `pointer_events`.

A scroll thumb is held too, from a primary press on it until that pointer lifts or is canceled: Bevy's `Scrollbar` would let another pointer's drag reset or end the one under way.

Hiding a held widget does not reach a secondary or middle button that was already down on it. While another pointer holds the primary button on the same slider or scroll thumb, `set_aside_outside_presses` takes that press and its drag out of `PointerState` in frames where its pointer moves or lifts, and `put_presses_back` restores them after `pointer_events`, unless the button was let go. So picking sends no drag events for it then, not even a `PointerDragEnd`, and it still keeps a primary press of its own pointer off the widget.

`Holders` also answers for the looks: `shows_press` is false for a `Pressed` node once every pointer pressing it has slid off.

The [`NumericStepper`](numeric_stepper.md)'s own scrub handler asks `Rejection::held_by_another` for the same rule.

A release goes to what the pointer is over, and so does a cancel, so a press that the pointer left gets neither: a finger slid off and was canceled, or the content scrolled away under a held mouse that never moved, and no drag ended. `remember_ending_presses` reads from `PointerState` what each lifting or canceled pointer has pressed (and from the `HoverMap`, for a press of the same frame), and `end_lost_presses` removes `Pressed` from those `Button`s, `Checkbox`es, `Slider`s, `ItemView`s and scroll thumbs and their ancestors after `pointer_events`, unless a primary press of some pointer is still on them. Looks painted from events would stay pressed, so each node let go gets a `Cancel(CancelCause::System)`, and an `Over` of the mouse if it rests there (a tap whose press and lift share a frame gets no `Out`).

A tap within one frame on a node that gets no `Pressed` leaves nothing to let go, but a long press would still be waiting on it. So `report_lifted_fingers` triggers `FingerLifted` for every finger lifted or canceled, which the long presses of [`Tooltip`](tooltip.md) and [`ContextMenu`](context_menu.md) end on.

A rejected press does not look pressed either: `Rejection` tells the `MouseEvent` producer in `lib.rs`, so `MouseEvent::pressed` is false for it on a button, checkbox, slider or scroll thumb. Its kind stays `Pressed`.

## Edge cases

- Another button that starts to drag a slider during a primary drag ends the drag with a final `ValueChange`: Bevy has moved the drag's origin by then.
- A `PointerPress` triggered by hand, past picking, is only held back from leaving `Pressed`.
- A pointer that moves onto a held widget and presses in one frame gets `Over` and `Enter` a frame late, and the node it came from gets `Out` and `Leave` as late.
- If it also releases or cancels in that frame, the departure is not deferred, since a `Release` goes to what it came from and a canceled finger is gone a frame later: the shared ancestors get `Leave` then and `Enter` a frame later.
- `Enter` bubbles in Bevy, so the shared ancestors still see the one sent to the held widget, as on any move onto it.
- If in the next frame it moves off the held widget and releases, what it came from gets `Out` and `Leave` a frame after that, and the shared ancestors get a second `Enter`.
- An app's observer of `ActivateOnPress` sees it removed and added again around a rejected press.
- A wheel scroll of the same area in the frame of a rejected press on its bar is undone with the page.

## Tests

- `tests/headless/slider.rs`, `scroll_area.rs`: `a_mouse_that_jumps_onto_*`.
- `tests/headless/slider.rs`, a pointer that arrives on a held one: `a_mouse_that_only_crosses_a_held_slider_with_a_press_is_never_over_nor_out`, `a_mouse_that_leaves_for_a_held_slider_keeps_their_ancestors_entered`, `a_mouse_that_leaves_a_held_thumb_for_its_slider_with_a_press_stays_entered`, `a_finger_canceled_as_it_jumps_onto_a_held_slider_leaves_what_it_was_on` and `ancestors_stay_entered_when_what_a_mouse_left_for_a_held_slider_is_despawned`.
- `tests/headless/button.rs`: which clicks and taps activate a button, with Bevy's observers added before and after the library's, and which presses activate an `ActivateOnPress` button, and what a second pointer that leaves a held button does to its look.
- `tests/headless/button.rs`, `list.rs`, `stepper_repeat.rs`: what a second pointer's tap does to a held button or row: `a_second_pointer_that_taps_a_held_button_changes_nothing`, `a_button_takes_another_pointer_once_the_press_that_held_it_is_over`, `a_button_inside_a_held_button_takes_another_pointer`, `a_second_pointer_that_taps_a_held_row_neither_picks_nor_releases_it`, `a_held_button_stays_pressed_when_a_second_pointer_presses_it`.
- `tests/headless/button.rs`: `a_press_that_no_release_or_cancel_reaches_leaves_nothing_pressed`, `a_press_and_a_lift_off_the_widget_in_one_frame_leave_nothing_pressed`, `a_tap_in_one_frame_leaves_the_look_at_rest`, `a_mouse_that_arrives_and_clicks_in_one_frame_is_left_hovering` and `a_press_still_held_elsewhere_stays_when_another_pointer_loses_its_own`.
- `tests/headless/checkbox.rs`, `checkbox_touch.ron`: rejected buttons, pans and long presses on a checkbox, and what a second pointer's tap does to a held checkbox or switch: `a_second_pointer_that_taps_a_held_checkbox_or_switch_changes_nothing`, `a_checkbox_or_switch_takes_another_pointer_once_the_press_that_held_it_is_over`, `a_press_that_was_lost_toggles_nothing_after_another_pointers_tap` and `a_press_taken_by_a_pan_or_a_long_press_toggles_nothing_after_another_pointers_tap`.
- `tests/headless/slider.rs`: `a_secondary_or_middle_press_or_drag_leaves_a_slider_alone` and the tests after it.
- `tests/headless/scroll_area.rs`: `only_a_primary_press_or_a_finger_drives_a_scroll_bar`, `a_held_scroll_thumb_follows_only_the_pointer_that_started_the_drag`, `a_tap_on_a_scroll_thumb_in_one_frame_leaves_it_not_pressed`, `a_mouse_that_returns_to_a_dragged_scroll_thumb_and_releases_in_one_frame_lets_go`, `another_button_held_on_a_scroll_thumb_before_a_finger_took_it_leaves_the_drag_alone`, `a_tap_on_a_scroll_thumb_leaves_a_button_held_before_it_rejecting_a_primary_press` and `a_primary_press_on_a_scroll_thumb_held_by_another_button_does_not_look_pressed`.
