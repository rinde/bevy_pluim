# `numeric_stepper.rs`

`NumericStepper` and its validated `Value`: - / + buttons, arrow, Home, End and Page keys, drag to scrub, click or F2 to type.

Read this before changing `src/numeric_stepper.rs` or the files under `src/numeric_stepper/`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [keyboard focus and navigation](../design/keyboard-focus.md), [pointer, touch and buttons](../design/pointer-and-buttons.md).

## Files

- `numeric_stepper.rs`: the widget: the plugin, the component and its parts, `ValueRef` / `ValueReferrers`, disabling, theming, the buttons, the keys and keeping the display in step with the value.
- `numeric_stepper/value.rs`: `Value`, `FloatValue`, `UIntValue<T>`, `UInt`, `ValueError` and `ValueChange`, re-exported from `numeric_stepper`.
- `numeric_stepper/parse.rs`: `parse_number`.
- `numeric_stepper/repeat.rs`: holding - or + to step repeatedly.
- `numeric_stepper/scrub.rs`: the pointer handler (a drag scrubs, a click opens the editor), the scrub state and its end.
- `numeric_stepper/editor.rs`: the number editor: opening, commit, focus loss and closing.

## Values

- `Value::new_u8` / `new_u16` / `new_u32` / `new_f32` return `Result<Value, ValueError>`. Rejected: minimum above maximum, zero integer step, non-finite float value or bound, float step not finite and positive. Bounds are never swapped, a step never replaced; a valid initial value is clamped. Equal bounds and a step larger than the range are valid.
- `Value::F32` holds a `FloatValue`; it and `UIntValue<T>` have private fields with `value()` / `min()` / `max()` / `step()` and a validated `new`. `Value` is mutable but exposes no mutable fields. To change a float's bounds build a new `FloatValue`.
- Integers step with checked arithmetic. A float steps and scrubs through [`StepRange`](step_range.md): a value on a step reaches a bound exactly, a typed one keeps its offset, and a step that would cross a bound or not move the value does nothing. `can_increment` / `can_decrement` agree.
- `ValueChange` is triggered by a step, key, scrub or typed number that moves the value, never by spawning or by the app setting `Value`.
- Insert a prepared `Value` in a scene with `~{value}`.

## Behavior

- Parts: "-" and "+" small `IconButton`s (names `decrease_name` / `increase_name`, "Decrease" / "Increase"; icons `decrease_icon` / `increase_icon`, drawn minus and plus by default) around a value label.
- `format` (`fn(&Value) -> String`, default `Display`) renders the value in a label at least `label_min_width` wide (`DEFAULT_LABEL_MIN_WIDTH_PX`, 54 px, shared with `Slider`), so the buttons do not move.
- Fields are read when the component is inserted.
- A button that cannot step gets `InteractionDisabled`. Only the buttons are tab stops.
- Keys bubble from a focused button to the stepper: arrows move one step (up / right increase), Page Up / Page Down ten steps, stopping at the bound, and Home / End go to the minimum / maximum. The stepper consumes them, also at a limit.
- A float ten steps from a value off the steps keeps its offset. A page or Home / End reaches a bound an arrow would not cross.
- `ValueRef` (immutable relationship; `ValueReferrers` is its target) lets steppers mirror a shared `Value`. `on_change` visits only the referrers of a changed `Value` and writes only differences.

## Which value, and retargeting

- A stepper's own `Value` wins over a `ValueRef`; with both, in any order, the `ValueRef` is removed with one `error!`.
- Inserting another `ValueRef` or a `Value` on a built stepper is enough: the parts are retargeted in place, so a focused button keeps focus, an open editor closes without committing and a scrub in progress stops moving. This also works after the old target despawned.
- A target with no `Value` logs an `error!`: nothing steps and the display keeps the last value until it gets one.
- A stepper with neither, or whose `ValueRef` target is missing or has no `Value`, logs an `error!` and is not built. A target never spawned (`Entity::PLACEHOLDER`) also fails a command in Bevy's relationship hook, which the app's error handler gets (it panics by default).

## Children

- The stepper owns only its parts (`StepperPart`) and an open `ScrubEditor`. Inserting it, also the first time on an entity with children, keeps app children and adds the parts after them.
- Parts are replaced by a queued command, so two inserts in one batch leave one set, from the last.

## Scrubbing

- A horizontal drag anywhere on the stepper, buttons included, moves the value by `distance.x / width` of the range from the press, snapped to the step. It needs `DRAG_THRESHOLD` (3 px) first.
- `ScrubTrack` spans the gap between the buttons (inset 30 px) and holds `ScrubFill` (`slider_fill` at 25 % alpha), `Value::fraction()` of the track wide. The value label has `flex_grow: 1`, so the app can set the stepper's width.
- While scrubbing, a drag that ends on a button does not step it. `end_scrub` (`Last`) clears the scrub once no button or finger is down, and releases the cursor and `HoverLock`; then [`restore_hover`](lib.md) shows hover again under the mouse.
- Only the primary button or a touch presses, drags and clicks. As for the other widgets ([primary press](primary_press.md)), a primary press while a secondary or middle button is held on the stepper or a child of it neither scrubs nor opens the editor, and such a button pressed there during a primary press ends it: no editor opens, and a scrub under way keeps its value and moves no more. `Scrub.pointer` is the pointer that went down; a second finger is ignored.
- A second finger that pans an area over a stepper another finger holds steps nothing: the pan's `Cancel` ends its own press.
- A [context menu](context_menu.md)'s long press takes the scrub of a stepper that is, is in or is around its node or is seen through it; a [tooltip](tooltip.md)'s only that of a stepper seen through another node, so a stepper with a tooltip can be held and then scrubbed.
- A finger that pans a scroll area in front of the stepper, or whose touch stops the [fling](scroll_area.md#fling) of a scroll area around it or in front of it, takes the scrub: the value goes back to what it was before it, with a `ValueChange`. Steps from holding - or + stay, and a stepper another finger holds is left alone.

## Holding a button

- A - or + held by the primary button or a finger steps after 0.4 s, then every 0.05 s, each step with a `ValueChange`. A long frame is one step. A shorter press is one step on the release; a press that repeated adds none on the release.
- It stops for good at a bound, when the pointer leaves the button, on a cancel, when the stepper or button is disabled, when the value is retargeted and when the press turns into a scrub. The scrub goes on from the repeated value.
- At a bound or disabled, the button's `Pressed` is removed ([disabled](disabled.md)).
- The buttons show no tooltip on a long press (`NoLongPress`, see [`tooltip.md`](tooltip.md)); the hover tooltip stays.
- A `HoldRepeat` on the held button lasts until the release or cancel of its pointer, or `Last` with nothing down; a second pointer's presses and lifts do not reach the held button ([primary press](primary_press.md)), so it steps nothing and the hold goes on.

## Typing

- A click or tap on the value, or F2 on a focused button (not a repeat; Enter is that button's `Activate`), opens a `TextField` `ScrubEditor` named by the stepper's `name`, else "Value", empty with the value as placeholder, in place of the label.
- Enter, or a press or tap elsewhere, sets the leading number of the text (`parse_number`: a point is the decimal point, and so is a comma when the text has one comma and no point, so "7,5" is 7.5 and "1,000" is 1; `set_number` clamps and rounds integers, no snapping; no number changes nothing). Escape leaves the value.
- Closing with the focus unclaimed returns it to the part that had it (`ScrubEditor::restore_focus`).
- While the editor is open, the keys above and scrubbing leave the stepper alone. It is closed in `Last`, after the focus-loss commit.

## Disabled

The app puts `InteractionDisabled` on the stepper, not on its buttons. Then: buttons disabled and no tab stops; `Activate`, arrows, Home, End and Page keys (still consumed), F2, scrub and click do nothing; an open editor closes and drops its text; a scrub ends; label and fill use `text_disabled`; default cursor; the spin button node is disabled. The app may still set the `Value`. It is per stepper, so other steppers on a shared `Value` still step.

## Cursors

The stepper has `EntityCursor` `ColResize`, the value label (which blocks the stepper below) and the editor `Text`, the buttons the default. A scrub holds `ColResize` through `OverrideCursor`. `WidgetsPlugin::finish` adds `CursorIconPlugin` unless the app has it.

## Accessibility

The stepper node is one `Role::SpinButton` with numeric value, minimum, maximum and step from the `Value`, `value` the formatted text (also on mirrors), label `name` (none by default). The value text is a plain `Text` with no node of its own.

## Tests and benchmarks

- Values and steps: unit tests of `fraction`, `set_fraction`, `set_number`, `parse_number`; `a_primary_drag_scrubs_but_a_right_button_drag_does_not`, `a_primary_press_while_another_button_is_held_on_a_stepper_does_nothing`, `another_button_joining_a_press_on_a_stepper_opens_no_editor`, `another_button_joining_a_scrub_ends_it`, `scrubbing_a_mirror_stepper_changes_the_shared_value`, `home_end_and_page_keys_move_an_integer_stepper_within_its_bounds`, `home_end_and_page_keys_move_a_float_stepper_that_is_off_its_steps`, `the_scrub_fill_follows_the_value`, `a_numeric_stepper_shows_a_resize_cursor_and_a_text_cursor_on_its_value`.
- `the_number_editor_of_a_stepper_takes_its_name_and_follows_a_change`.
- Sharing and reinsertion: `an_external_value_change_updates_only_the_steppers_that_show_that_value`, `a_stepper_with_its_own_value_and_a_value_ref_changes_only_its_own_value`, `a_value_or_value_ref_inserted_later_leaves_the_stepper_on_its_own_value`, `a_stepper_whose_target_was_despawned_moves_to_the_next_value`, `a_value_ref_replaced_on_a_built_stepper_moves_every_input_and_the_display`, `replacing_a_value_ref_drops_an_open_number_editor`, `a_stepper_with_a_value_ref_to_a_missing_entity_logs_an_error_and_is_not_built`, `inserting_a_numeric_stepper_keeps_app_children_at_first_and_every_later_insert`, `two_inserts_of_a_numeric_stepper_in_one_command_batch_build_one_set_of_parts_and_the_last_wins`, `reinserting_a_numeric_stepper_while_its_number_editor_is_open_keeps_app_children_and_leaves_no_stale_editor`.
- Scenarios `numeric_stepper_drag_scrubs.ron`, `_type_number.ron`, `_keyboard_editor.ron`, `_touch_scrub.ron`, `_touch_tap.ron`, `_touch_second_finger.ron`, `_touch_releases_hover_lock.ron`, `_touch_editor.ron`, `_scrub_lift_restores_hover.ron`; `disabling_a_scrubbed_stepper_shows_hover_under_the_mouse`.
- Holding: `tests/headless/stepper_repeat.rs`; `numeric_stepper_hold_repeats.ron`.
- Workloads `steppers-*`.
