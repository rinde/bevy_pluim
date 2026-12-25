# `text_field.rs`

`TextField`: a text input of one line or several with change and commit events, and `TextFieldError` for a wrong value.

Read this before changing `src/text_field.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [keyboard focus and navigation](../design/keyboard-focus.md).

## Behavior

- `TextField::new(value)`, `with_placeholder`, `with_name`, `with_min_width`, `with_max_width`, `with_icon`, `with_max_characters`, `with_filter`, `with_lines`: an input over Bevy's `TextInput` / `EditableText`, of one line by default (see [Several lines](#several-lines)).
- A bordered box (1 px `border`, `card_surface`, control radius, 10 / 7 px padding) holding the input (`TextFieldRefs::input()`, a tab stop, body text, scrolls inside; one line does not wrap) and a placeholder (`placeholder()`, `text_tertiary`, shown while empty).
- A click or tap on the box or its border focuses the input (see [Several lines](#several-lines) for when a finger does); a press elsewhere takes focus off. Enter (also numpad) gives it up in a field of one line; Escape restores the text from focus and gives it up. Both are matched by key code and do not propagate.
- Events on the field: `TextFieldChange { value }` on every edit (and an Escape restore); `TextFieldCommit { value }` when focus leaves other than by Escape, changed or not.
- Insert a new `TextField` to set text (no change event), placeholder, name, widths, lines or [limits](#limits).
- A value longer than the field shows its start (the first lines of several), when it was inserted into an input without the focus. The caret is at the end of the text all the same: focus by Tab, or by a press on the border or icon, scrolls to it, and a press on the text places it where pressed. A value inserted into the focused input shows the end.
- The focus ring is on the box, after a click too (`RingOn` / `RingTarget`).
- Accessibility: `Role::TextInput`, or `Role::MultilineTextInput` with several lines, with the text as value and `name` as label.
- It owns these fields of its `Node`, also when the app brings the `Node`: `border` and `overflow`. A value the app gave one at spawn is kept; every other field is the app's. `min_width` and `max_width` come from the component (see [Widths](#widths)).

## Clipboard

Copy, cut and paste are Bevy's, through its `Clipboard` resource. The system clipboard needs the app to turn on Bevy's `system_clipboard` feature (see the [README](../../README.md#copy-and-paste)); the library does not.

- Without it, on Windows, macOS and Linux, the clipboard is a buffer inside the app: text moves between the app's own inputs, nothing comes from or goes to other programs, and it is gone when the app exits. Bevy logs a warning on the first copy and on the first paste; the field shows nothing.
- On the web the browser's clipboard is used with or without the feature, so it has no effect there. A paste arrives when the browser answers, and the browser may refuse it.
- On Android and iOS, the documentation of `bevy_clipboard` 0.20.1 says the feature has no effect and the buffer inside the app is used. Do not rely on that: with `arboard` 3.6.1 behind it, an Android build with the feature does not compile, and an iOS build compiles but looks for an X11 server (from the source, not run on a device), so copy and paste would fail even inside the app. Leave the feature off on both.

A paste into a field of one line turns each line break (`\n`, `\r\n`, `\r`, U+2028, U+2029) into a space and drops those at its ends. It does so before the [limits](#limits) are checked, and leaves the clipboard alone. A field of [several lines](#several-lines) keeps the breaks, and a `value` set from code is not changed.

`join_pasted_lines` does this ahead of Bevy's `apply_text_edits`: it takes each queued `TextEdit::Paste`, reads the clipboard itself and hands the joined text to Bevy as `EditableText::pending_paste`.

## Error

- The app inserts `TextFieldError(message)` on the field while it holds a wrong value, inserts a new one to change the message and removes it afterwards. What is wrong is the app's to decide. It is not a field of `TextField`, as inserting a new `TextField` sets the text while the person may be typing.
- Text, caret and focus are left alone, and no event is sent. A new `TextField` keeps the error.
- The box's border is `warning_border`. The message (`TextFieldRefs::error()`, `warning_text`, secondary size) hangs below the box, wraps within its width and takes no pointer.
- The field keeps room for it in `margin.bottom`, sized after layout to the wrapped height (so it settles a frame later). It owns that margin while the error is there and puts the earlier value back when the error is removed.
- The input's accessibility node is marked invalid (`Invalid::True`) with the message as its description; both are cleared with the error. A [`Tooltip`](tooltip.md) on the field describes the input while it has no error.
- A disabled field keeps showing its error.
- The box clips only sideways (`Overflow::clip_x`), so the message can hang below it. An app that gives the field's `Node` another `overflow` that clips vertically hides the message.

## Several lines

With `lines` above 1 (0 counts as 1) the input is `lines` lines high (`EditableText::visible_lines`), long lines and the placeholder wrap (`LineBreak::WordOrCharacter`), a placeholder longer than the field is cut off at its last line (the frame around `placeholder()` clips it), and the icon sits beside the first line. The field does not grow with its text.

- Enter, with or without Shift, starts a line. Ctrl+Enter or Command+Enter (either modifier on every platform) gives up the focus, so it commits; so does leaving the field. Escape restores the text as with one line.
- Up and Down move the caret (Bevy's), Page Up and Page Down move it `lines` lines; Shift selects. The view follows the caret. These keys do not propagate. A field of one line lets Page Up and Page Down go on.
- A text longer than the field scrolls by the wheel over any part of the box: the text takes the wheel, also at either end, and no scroll area around it moves. A text that fits leaves the wheel to the area.
- Such a text has a vertical [scroll bar](#scroll-bar) at the right edge of the box.
- A finger that drags over such a field scrolls the text, past `DRAG_THRESHOLD`, and neither selects in it nor pans the area around it. A finger lifted while moving flings the text as a scroll area flings ([scrolling](../design/scrolling.md)); the wheel, the bar, a caret that moves the view and a new finger stop it. A text that fits is panned over as with one line.
- A finger on such a text acts as on [a field a pan scrolls an area from](#a-finger-on-a-field-in-a-scroll-area).
- A disabled field still scrolls by wheel, finger and bar.
- A mouse drag selects and scrolls at the edges (Bevy's).

### Scroll bar

A field of several lines has a bar (`TextFieldRefs::scroll_bar()`), themed as a `ScrollArea`'s and hidden while the text fits. It lies over the input's right padding, so a `scroll_bar_width` above 10 px covers some text. Its thumb drags and a press on the track pages, as in a scroll area; neither moves the focus. It is Bevy's `Scrollbar`, which scrolls a `ScrollPosition`: a child of the bar without a `Node` stands in for the text, and `sync_scroll_bars` carries the position between it and `EditableText::viewport.offset` after layout, so the thumb is one frame behind the text.

`src/text_field/scrolling.rs` holds the bar, `TextScroller` (what `scroll_area.rs`'s wheel handler and `pan.rs` ask to scroll and fling a text, down in a field of several lines and sideways in a field of one), `keep_finger_drags_from_selecting`, which drops the selection edits Bevy queues for a finger's drag that scrolls (it reads the frame's `PointerDrag` messages besides the live drags, as a lift or cancel in the same frame as the last move ends the drag before the filter runs), and the held press: while a finger's press is delivered the input has no `TabIndex`, so nothing focuses it, and the caret edits Bevy queued are set aside until the tap.

A line break is a character like any other to the [limits](#limits): it counts towards `max_characters`, and a `filter` that refuses `'\n'` keeps the field to one line.

## A finger on a field in a scroll area

This holds for a field of one line or of several. When a pan from the field goes to a [scroll area](scroll_area.md) (one with something to scroll), the field's own text does ([several lines](#several-lines)), or an area around the field is flinging:

- the field takes the focus and places the caret only when the finger lifts as a tap. A pan, a long press on a `Tooltip` or a touch that stops a fling leaves focus, caret and selection as they were, so no other field commits;
- a finger's drag selects nothing, also in a focused field. A double tap still selects a word.

A focused field of one line whose text is wider than it shows keeps a mostly sideways drag (ties included), decided as it passes `DRAG_THRESHOLD`: the finger scrolls the text, and the area stays where it is. A finger lifted while moving flings the text as for [several lines](#several-lines), except that the wheel does not stop it: over a field of one line the wheel goes to the scroll area, and the text keeps flinging. A mostly vertical drag pans the area as from any other field. Without the focus, or with a text that fits, the field keeps no drag.

A mouse press acts at once. A field with no area around it that has something to scroll, and no fling around it, acts on a finger's press and drag-selects by finger, as Bevy's input does.

## Widths

- `min_width` / `max_width` are `Val`s (160 and 320 px by default) passed to the field's `Node` as they are, so `Auto`, percentages and viewport units work.
- When the minimum resolves above the maximum it wins, as in Bevy's layout. This is not an error.

## Limits

- `max_characters: Option<usize>` counts `char`s. `filter: Option<fn(char) -> bool>` accepts the characters it returns `true` for. Both are `None` by default.
- They are passed to the input's `EditableText::max_characters` and `EditableTextFilter`. A typed, pasted or IME-committed text that would go past the maximum, or holds a refused character, is ignored as a whole, with no `TextFieldChange`.
- Neither applies to text set from code: a `value` that breaks one is shown as it is and logged with `error!`, and Escape restores the text from focus even if it breaks one. While the text is too long, deleting works, and typing or pasting works only where the result, without the selection it replaces, fits the maximum.
- A new `TextField` without a limit takes it off.
- In `bsn!`: `max_characters: {Some(6)}`, `filter: {Some::<fn(char) -> bool>(|c| c.is_ascii_digit())}`.
- `filter` is not reflected.
- An IME composition is checked only when it commits: until then its preedit text shows and replaces a selection, with a `TextFieldChange` for the removal. A refused commit puts the text and selection back, with another `TextFieldChange`. A composition that ends without a commit, canceled in the input method say, leaves the selection removed, as in GTK and Qt fields; Escape restores the text from focus. Edits queued in the same frame ahead of a composition are not in the remembered selection, and a refused commit drops them.
- An IME commit of nothing but control characters, `'\n'` apart, is dropped and ends the composition as a cancel does. winit 0.30.13's X11 backend sends one (`"\u{1b}"`, `"\u{8}"`) for a key pressed while it still believes it is composing, as after [ibus 1.5.29 leaves a composition open](#edge-cases). A commit that holds other text as well goes in whole.
- An IME commit goes in as typing does (`TextEdit::Insert`), so the maximum is counted without the selection it replaces. `keep_selection_from_refused_commits` rewrites Bevy's `ImeCommit` for this, which does not.

## Leading icon

- `with_icon(image)` (white on transparent): a 16 px `Icon` first in the box, 10 px in, `text_secondary`; input and placeholder start after it. `TextFieldRefs::icon()`.
- It is decoration: its `AccessibilityNode` is removed, and a press on it focuses the input.
- In `bsn!`, `TextField { .. }` patches `TextFieldTemplate`, written by hand so that fields not written are those of `TextField::default()` (a derive would give `Auto` widths). The icon is `icon: {Some(HandleTemplate::Handle(h))}`; `~{TextField::new(..)}` does not compile as `TextField` is not `Unpin`.

## Disabled

- The app inserts `InteractionDisabled` on the field (not on its input, which the field owns), at spawn or later; removing it undoes all of this.
- Typing, paste, IME, pointer selection and focus by click or Tab are blocked, also for a tap whose finger was down when the field was disabled. A press on the field [leaves the focus where it was](../design/keyboard-focus.md#a-press-leaves-the-focus-where-it-was).
- The field forwards the component to the input with `TextReadWriteMode::Static` (Bevy still edits a disabled `Editable` input); a disabled input has no `TabIndex`, as for every [tab stop](../design/keyboard-focus.md#disabled-widgets).
- Text, placeholder and icon are `text_disabled` (box and border stay), and the input's accessibility node is disabled.
- A field disabled while focused gives up focus and sends no `TextFieldCommit`, as the person did not confirm the text, and no `TextFieldChange`: the text stays.
- Inserting a new `TextField` still sets the text.
- An app that focuses a disabled input itself cannot edit it and gets no commit from it.

## Edge cases

- It needs `TextInputPlugin` and `PointerFocusPlugin` from `UiWidgetsPlugins`; `WidgetsPlugin` does not add them. It adds `ScrollbarPlugin`, which the scroll bar needs.
- No on-screen keyboard: Bevy has no API for it.
- With ibus 1.5.29 (Ubuntu 24.04's) over XIM on X11, emptying a composition with Backspace or canceling it with Escape sends the app no `Ime` event, so the field keeps showing the preedit and cannot tell. ibus's XIM server drops the daemon's "hide preedit"; 1.5.30 handles it. On 1.5.29, starting `ibus-daemon` with `IBUS_ENABLE_SYNC_MODE=0` in its environment avoids it.
- Caret placement by tap is untested; it is left to Bevy's `EditableText`.

## Tests

- `a_text_field_error_*` in `tests/headless/text_field.rs`; `a_long_text_field_error_wraps_within_the_field_and_has_room_below_it` in `tests/scenarios/text_field.rs`; the contrast of `warning_border` and `warning_text` in `src/theme.rs`.
- `enter_and_numpad_enter_commit_the_text_and_stop_there`, `escape_puts_the_text_back_without_a_commit_and_stops_like_enter`, `tab_commits_the_text_even_when_it_did_not_change`, `inserting_a_new_text_field_sets_the_text_without_a_change_event` in `tests/headless/text_field.rs` (with `TextPlugin` so edits apply).
- `a_text_field_with_a_minimum_above_its_maximum_is_as_wide_as_the_minimum`, `a_text_field_icon_sits_at_the_left_edge_and_the_text_and_placeholder_start_after_it`, `clicking_the_icon_of_a_text_field_focuses_its_input` in `tests/scenarios/text_field.rs`.
- `a_text_field_from_a_scene_keeps_its_default_widths` in `tests/scenarios/text_field.rs`.
- Where a long value shows: `a_long_text_field_value_*` in `tests/scenarios/text_field.rs`.
- Pasted line breaks in one line: `a_paste_into_a_field_of_one_line_*` in `tests/headless/text_field.rs`, and in `tests/scenarios/text_field.rs` for one after a copy.
- A finger on a field in a scroll area: `a_finger_that_pans_the_area_from_a_field_*`, `a_finger_that_drags_a_focused_field_*`, `a_finger_that_taps_a_field_of_one_line_*`, `a_touch_that_stops_an_outer_fling_*`, `a_finger_that_stops_an_outer_fling_*`, `a_finger_drag_selects_in_a_field_with_nothing_to_pan`, `a_finger_scrolls_a_focused_long_field_of_one_line_sideways`, `a_mostly_vertical_drag_on_a_focused_long_field_pans_the_area`, `a_sideways_drag_leaves_a_long_field_without_the_focus_as_it_was`, `a_swipe_flings_the_text_of_a_field_of_one_line_and_a_touch_stops_it`, `the_wheel_over_a_flinging_field_of_one_line_scrolls_the_area_and_not_the_fling` and `a_focused_long_field_in_a_sideways_row_keeps_sideways_drags_and_gives_up_vertical_ones` in `tests/scenarios/text_field.rs`.
- Several lines: `*_of_several_lines*`, `control_or_command_enter_*`, `pasted_line_breaks_*` and `the_lines_of_a_text_field_*` in `tests/headless/text_field.rs`; with a laid-out text, `a_text_field_of_three_lines_*`, `the_wheel_over_a_text_field_*`, `a_finger_*`, `a_swipe_over_a_text_field_*`, `a_touch_stops_the_fling_*`, `the_wheel_stops_the_fling_*`, `the_scroll_bar_of_a_text_field_*`, `a_mouse_press_still_focuses_*`, `the_caret_keys_*`, `a_long_line_wraps_*` and `a_long_placeholder_*` in `tests/scenarios/text_field.rs`.
- `text_field_accessible_text_input.ron`, `text_field_border_click_focuses.ron`, `text_field_touch_border_tap_focuses.ron`, `text_field_touch_tap_elsewhere_commits.ron`.
- `an_ime_*` in `tests/scenarios/text_field.rs` (compositions over a selection against the limits), `a_canceled_ime_composition_leaves_the_selection_removed_until_escape` there; `an_ime_commit_of_a_control_character_*` and `an_ime_commit_of_a_line_break_is_inserted` there.
- `typing_respects_the_limits_of_a_text_field`, `pasting_respects_the_limits_of_a_text_field`, `a_value_that_breaks_a_limit_is_shown_as_it_is_and_escape_restores_it`, `a_new_text_field_changes_and_takes_off_the_limits` in `tests/headless/text_field.rs`; `a_text_field_value_that_breaks_a_limit_is_logged` in `tests/logs.rs`; `a_text_field_from_a_scene_takes_limits`, `a_text_field_value_over_its_maximum_takes_deletions_and_replacements_that_fit` in `tests/scenarios/text_field.rs`.
- `a_disabled_text_field_*`, `a_text_field_disabled_*` and `enabling_a_text_field_*` in `tests/headless/text_field.rs`; `text_field_disabled_ignores_the_pointer.ron`, `text_field_disabled_is_skipped_by_tab.ron`.
