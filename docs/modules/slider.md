# `slider.rs`

`Slider`: a themed horizontal range control over Bevy's headless slider.

Read this before changing `src/slider.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [keyboard focus and navigation](../design/keyboard-focus.md).

## Behavior

- `Slider::new(value, min, max)` and `with_step` return `Result<_, SliderError>` (`NonFiniteValue`, `NonFiniteBound`, `ReversedBounds`, `RangeTooWide`, `InvalidStep`). Bounds are finite with `min <= max` and a finite `f32` width; an out-of-range value is clamped; a step is positive and finite, and may exceed the range. `min == max` is valid.
- `value()`, `min()`, `max()`, `step()` read the private fields. `with_format` (`fn(f32) -> String`), `with_name`, `with_label_min_width`.
- A horizontal control over Bevy's headless slider (`SliderValue`, `SliderRange`, `SliderStep`, `TrackClick::Snap`): 200 px wide unless the `Node` has a width, 20 px high, 4 px track, fill, and a 16 px thumb inside a `SliderTravel` one thumb narrower, as the headless pointer math assumes.
- The track is `slider_track` and the fill `slider_fill`, which has 3:1 contrast with the track in both default themes. The thumb is `card_surface` with a 2 px `slider_fill` border and the small shadow; it is `accent_subtle` when hovered and `accent` when pressed or dragged.
- Colors come from one function of disabled, pressed or dragged, and hovered (`look`). Disabled draws the thumb in `card_surface` and its border, the fill and the label in `text_disabled`, and ignores pointer and keys.
- With a `format`, the value shows in a `SliderLabel` (at least 54 px) absolutely placed in a right margin the slider reserves, so the track does not move. Such a slider owns its `margin.right`.
- One tab stop; left / right move by `step` (a hundredth of the range without one), Home / End to the ends. Those keys do not bubble; up and down do.
- A tap or press on the track jumps the thumb, a drag moves it. A secondary or middle button does neither ([`primary_press.rs`](primary_press.md)).
- Fields are read at insert, and parts are rebuilt by a queued command, so two inserts in one batch leave one set.
- A finger's drag is taken by a pan of a scroll area it is seen through, by a fling catch of one it is seen through or in, and by a [context menu](context_menu.md)'s or a [tooltip](tooltip.md)'s long press (a tooltip on, in or around the slider leaves it): the value goes back to the one before the press, with a final `ValueChange`, and that finger drags it no more until it lifts.
- The pointer that goes down on a slider holds it until it lifts or is canceled, also once a scroll area has taken its drag. Any other finger or the mouse changes nothing on it: the slider is hidden from picking while their presses, lifts and cancels are sent, so app pointer observers on the slider get none of those either.
- `SliderRefs` (`track()`, `fill()`, `travel()`, `thumb()`, `label()`) names the parts.
- Accessibility: `Role::Slider` with value, bounds and step; `value` is the formatted text, the label `name`.

## Values and snapping

- A global observer snaps the headless slider's `ValueChange<f32>` to the step (`Slider::snap`, [`StepRange::snap`](step_range.md)) before app observers see it.
- An app sets the value by inserting `SliderValue`. An observer then replaces it with its snapped value if it differs, so the last of several writes wins. App observers of the insert see the value as inserted.
- A `SliderValue` spawned beside the `Slider` is replaced by the configured value.
- So the value is always in range and on a step (or `max`); non-finite becomes `min`, and nothing non-finite reaches layout.
- The observer does not snap its own insert.

## Edge cases

- `restyle_sliders` visits only sliders whose hover, value, drag, pressed or disabled state changed.
- Bevy's headless slider clears `Pressed` and the drag only on release, so `end_canceled_presses` does it for the sliders a canceled finger holds.
- A finger that pans a scroll area in front of the slider, or whose touch stops the [fling](scroll_area.md#fling) of a scroll area around it or in front of it, changes nothing: the slider drops the drag, releases the pointer capture and returns to its value from before the press, with a final `ValueChange`. A disabled slider and one another finger holds are left alone ([`scrolling.md`](../design/scrolling.md#a-scroll-areas-scroll-position-is-kept-in-range)).

## Tests and benchmarks

- `two_inserts_of_a_slider_in_one_command_batch_build_one_set_of_parts_and_the_last_wins`, `two_inserts_of_a_slider_value_in_one_batch_end_on_the_last`, `the_configured_value_wins_over_a_slider_value_spawned_beside_the_slider`, `an_inserted_slider_value_is_brought_into_the_range_and_onto_a_step`, `an_inserted_slider_value_stays_where_the_step_reaches_the_f32_spacing`, `a_slider_is_a_slider_node_with_its_value_bounds_and_step`.
- Restyle: `a_slider_released_away_from_the_control_goes_back_to_rest`, `a_slider_follows_being_disabled_and_enabled_again`, `a_slider_follows_a_drag_and_a_value_change`, `a_slider_pressed_and_enabled_in_the_same_frame_ends_up_resting_and_enabled`, `a_theme_change_restyles_a_pressed_slider_and_idle_frames_leave_it_alone`.
- `a_second_finger_changes_nothing_on_a_slider_another_finger_holds`, `a_finger_drives_a_slider_once_the_finger_that_held_it_is_gone`.
- `slider_touch_tap_and_drag.ron`, `slider_touch_looks.ron`.
- Workloads `sliders-idle`, `sliders-pressing`.
