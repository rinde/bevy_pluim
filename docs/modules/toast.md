# `toast.rs`

`Toast`: a short-lived message stacked along the bottom of its parent, with an optional action and close button.

Read this before changing `src/toast.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Toast::new(text)`, `with_duration` (3 s default), `with_tone`: a `Card` spawned as a child of the UI root, moved into that parent's `ToastStack`, a centered column along the bottom (`GlobalZIndex(1100)`), newest at the bottom.
- A stack shows at most `ToastLimit` (resource, 5 by default) toasts. The others are its children too, `Display::None` (so hidden from assistive technology and not announced), and take the free places in the order they came, across frames and within one. A waiting toast's time does not run until it shows, and its buttons take no focus; one the app despawns is skipped.
- Lowering `ToastLimit` takes no showing toast away: the next shows once fewer than the limit do. Raising it shows waiting ones at once. Zero makes all wait.
- The first toast under a parent creates the stack, so two roots each get their own.
- `ToastTone` is `Neutral` (default), `Info`, `Warning` or `Problem`. `Neutral` is a plain card with the text. The others color the border and put an icon of their own shape before the text, so that they can be told apart without color: a circle with an "i" (`info_text`), a triangle with a "!" (`wait_text`) and an octagon with a cross (`warning_text`). The text stays `text_primary`.
- The message is a child of the toast, after the icon (an `Icon`) and before the buttons; read the entities from `ToastRefs`. The toast entity has no `Text` of its own.
- A toast is at most 480 px wide, and no wider than its stack's parent. A longer message wraps between words, and a word too long for a line (a path, a URL) breaks between characters (`LineBreak::WordOrCharacter`), so the toast grows taller. The action and close button are not squeezed by the message. The action button is at most 200 px wide: a longer label wraps between words and the button, and with it the toast, grows taller. A narrow parent does not shrink the button below the longest word. Only a word too long for the button breaks between characters: once layout finds the label wider than the button, its `TextLayout` becomes `WordOrCharacter` (a frame later), until the label or its font changes. Such a button can then shrink in a narrow parent and split its other words too.
- An action that would leave the message less than 120 px beside it (a long label or a narrow parent, whatever the message says) goes on a second row, under the message and close button and aligned to their end. It goes back beside the message once there is room. This follows layout, so it takes effect a frame later. The action button is a grid (`Display::Grid`), which layout holds to its column.
- The toast is a grid (`grid_auto_flow: Column`), because a flex row takes its content's width up to `max_width` even in a narrower parent.
- A `TextLayout` (justification, line breaking) on the toast entity is passed on to the message, at spawn or inserted later; removing it restores the message's own default, left justified with `LineBreak::WordOrCharacter`. It replaces the whole layout, line breaking included: `TextLayout::justify(..)` alone brings back word-boundary breaking, so a long word can then run out of the toast; `TextLayout::new(justify, LineBreak::WordOrCharacter)` keeps it breaking. Change it by inserting a new one: a mutation in place is not seen. While the toast has one, it replaces what the app set on the `ToastRefs::text()` entity; without one, that entity's layout is left alone.
- A new toast with the text, tone and close button of one already in the stack, showing or waiting (or kept earlier this frame), is despawned and gives that one its duration: a showing toast restarts, a waiting one keeps its place in line. A toast with an action never merges: it has its own observers.
- Re-inserting a `Toast` updates its text, tone and accessibility node and restarts its timer, keeping entity and position.
- `ToastPlacement { bottom }` (resource, 24 px) lifts the stacks above an app's dock.
- Labeled with the text: `Role::Status` (polite) for `Neutral` and `Info`, `Role::Alert` (assertive) for `Warning` and `Problem`.
- A toast without an action or close button is `Pickable::IGNORE` and has no tab stop.
- It owns these fields of its `Node`, also when the app brings the `Node`: `display`, `grid_auto_flow`, `justify_content`, `padding`, `max_width`, `column_gap` and `align_items`. A value the app gave one at spawn is kept; every other field is the app's.
- `ToastStack` owns these fields of its `Node`, also when the app brings the `Node`: `position_type`, `left`, `right`, `flex_direction`, `align_items` and `row_gap`. A value the app gave one at spawn is kept; `left` and `right` are filled only when the app set neither, so that a stack anchored on one side stays there. Every other field is the app's. `ToastPlacement` sets `bottom`.

## Action and close button

- `with_action("Undo")` adds a compact `PushButton` after the text. Activating it triggers `ToastAction` on the toast, applies what its observers queued, then despawns it; observe it on the spawned entity.
- `dismissible()` adds a small `IconButton` with a cross, named and tooltipped by `close_name` (`"Close"`, or `with_close_name`). It despawns the toast without an event.
- With either, the toast is hoverable but blocks nothing: the pointer also reaches what lies beneath its message and padding. The toast itself does not take or clear the focus on a press there; what lies beneath handles the press as usual, so one that nothing focusable takes clears the focus.
- The time stops while a mouse or finger is on the toast or a button, or the focus is in it, and goes on with what was left.
- The buttons are ordinary tab stops in the root's tab order (no trap).
- While a `Modal` is open, the buttons of the showing toasts join the Tab cycle of the top one, after the dialog's own stops: oldest toast first (tree order), the action before the close button. Tab on the dialog's last stop goes to the first of them and on their last back to the dialog's first stop; Shift+Tab is the reverse, also from the panel. A dialog without a stop has its panel in that place. Only toasts under the modal's topmost ancestor and in no modal's own tree join.
- A focus on such a button stays there, however it got there. A new toast does not take it. Escape there does not close the modal.
- A modal that closes or is despawned leaves a focus in a toast where it is; when that toast goes, the focus returns to where the modal would have returned it.
- A modal opened from a toast, by a shortcut or by its action, does not replace that toast's way back with a stop or button that goes with the toast. Once the modal has closed the toast leads where it did before, also after Tab has returned to it, and if the toast goes while the modal is open, the modal returns there instead. A toast that goes with the focus in it while the modal is open still gives the focus back to the dialog stop it came from.
- When a toast with the focus in it goes, the focus returns to where it was before it entered a toast; if that is gone beside an open modal, to where the modal puts a lost focus. Focus that has left stays where it is.
- Inserting a `Toast` again adds, updates and removes the buttons. A focus on a removed button goes back as above, and a way back to it (a modal opened from it, say) leads where the toast did instead. So does a way back to another toast's button that goes, with it or by a new insert, also one kept from before a modal.
- Two toasts never lead to each other: a toast reached from a modal opened from one that leads to it keeps its own way back from before, so both still lead to what was behind them.

## Edge cases

- A toast has `3 s` by default whether or not it can be answered; give one with an action longer.
- Negative and NaN durations mean 0 (gone after the first tick); more than a day, infinity included, is one day (`ToastTimer::for_duration`).
- A toast without a parent logs an `error!` and is despawned.
- Empty text keeps the card and lifetime.
- A place freed by a toast that goes is taken on the next frame.
- `place_toasts` runs only while a toast is not yet in a stack, `show_toasts` only when the children of a stack or `ToastLimit` changed, `place_stack` only when the placement changed or a stack was added. An emptied stack stays for reuse.

## Tests and benchmarks

- `WidgetsSetup::Toast`, `tests/ron/toast_*.ron`; `tests/headless/toast.rs` for the event, the timer, the focus, two toasts with an action and toasts beside a modal.
- `a_long_word_wraps_inside_the_toast_with_and_without_icon_and_buttons`, `a_long_message_does_not_squeeze_the_action_button`, `a_long_action_label_wraps_in_its_button_and_leaves_the_message_room`, `a_long_word_as_action_label_breaks_inside_its_button`, `a_long_action_goes_below_the_message_in_a_narrow_parent`, `a_short_action_stays_beside_the_message_at_320`, `a_short_action_label_stays_on_one_line_in_a_narrow_parent` and `a_toast_is_no_wider_than_a_narrow_parent_and_wraps_its_message` (`tests/scenarios/toast.rs`, which lays text out).
- `each_toast_tone_has_its_look_and_follows_a_change_of_the_theme`, `a_warning_and_a_problem_toast_are_alerts_and_the_others_polite_statuses`, `toasts_with_one_text_and_other_tones_are_two_toasts`; the accents' contrast is in `theme.rs`'s `the_default_themes_meet_wcag_aa_contrast`.
- `a_stack_made_after_idle_frames_gets_a_placement_set_before_it_and_left_unchanged`, `bursts_of_toasts_under_many_parents_keep_one_stack_each_across_idle_frames`, `reinserting_a_shown_toast_after_idle_frames_updates_it_in_its_stack`.
- `a_text_layout_on_a_toast_reaches_its_message`, `a_toast_without_a_text_layout_leaves_the_one_on_its_message`.
- The limit: `a_burst_shows_five_toasts_and_the_others_take_their_turn_in_order`, `a_waiting_toasts_time_starts_when_it_shows`, `each_stack_has_its_own_places_and_its_own_line`, `a_toast_with_the_text_of_a_waiting_one_gives_it_its_duration`, `a_change_of_the_toast_limit_shows_waiting_toasts_and_takes_none_away`, `a_waiting_toast_takes_only_a_toast_of_its_own_tone`, `toasts_with_an_action_over_the_limit_wait_without_focus_or_time_and_show_in_turn`.
- Workloads `toasts-idle`, `toasts-bursting`.
