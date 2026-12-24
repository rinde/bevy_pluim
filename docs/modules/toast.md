# `toast.rs`

`Toast`: a short-lived message stacked along the bottom of its parent.

Read this before changing `src/toast.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Toast::new(text)`, `with_duration` (3 s default), `with_tone`: a `Card` spawned as a child of the UI root, moved into that parent's `ToastStack`, a centered column along the bottom (`GlobalZIndex(1100)`), newest at the bottom.
- A stack shows at most `ToastLimit` (resource, 5 by default) toasts. The others are its children too, `Display::None` (so hidden from assistive technology and not announced), and take the free places in the order they came, across frames and within one. A waiting toast's time does not run until it shows; one the app despawns is skipped.
- Lowering `ToastLimit` takes no showing toast away: the next shows once fewer than the limit do. Raising it shows waiting ones at once. Zero makes all wait.
- The first toast under a parent creates the stack, so two roots each get their own.
- `ToastTone` is `Neutral` (default), `Info`, `Warning` or `Problem`. `Neutral` is a plain card with the text. The others color the border and put an icon of their own shape before the text, so that they can be told apart without color: a circle with an "i" (`info_text`), a triangle with a "!" (`wait_text`) and an octagon with a cross (`warning_text`). The text stays `text_primary`.
- The message is a child of the toast, after the icon (an `Icon`); read both entities from `ToastRefs`. The toast entity has no `Text` of its own.
- A new toast with the text and tone of one already in the stack, showing or waiting (or kept earlier this frame), is despawned and gives that one its duration: a showing toast restarts, a waiting one keeps its place in line.
- Re-inserting a `Toast` updates its text, tone and accessibility node and restarts its timer, keeping entity and position.
- `ToastPlacement { bottom }` (resource, 24 px) lifts the stacks above an app's dock.
- `Pickable::IGNORE`, no tab stop, labeled with the text: `Role::Status` (polite) for `Neutral` and `Info`, `Role::Alert` (assertive) for `Warning` and `Problem`.
- It fills `column_gap` and `align_items` of its `Node` when the app left them unset.
- `ToastStack` owns these fields of its `Node`, also when the app brings the `Node`: `position_type`, `left`, `right`, `flex_direction`, `align_items` and `row_gap`. A value the app gave one at spawn is kept; `left` and `right` are filled only when the app set neither, so that a stack anchored on one side stays there. Every other field is the app's. `ToastPlacement` sets `bottom`.

## Edge cases

- Negative and NaN durations mean 0 (gone after the first tick); more than a day, infinity included, is one day (`ToastTimer::for_duration`).
- A toast without a parent logs an `error!` and is despawned.
- Empty text keeps the card and lifetime.
- A place freed by a toast that goes is taken on the next frame.
- `place_toasts` runs only while a toast is not yet in a stack, `show_toasts` only when the children of a stack or `ToastLimit` changed, `place_stack` only when the placement changed or a stack was added. An emptied stack stays for reuse.

## Tests and benchmarks

- `each_toast_tone_has_its_look_and_follows_a_change_of_the_theme`, `a_warning_and_a_problem_toast_are_alerts_and_the_others_polite_statuses`, `toasts_with_one_text_and_other_tones_are_two_toasts`; the accents' contrast is in `theme.rs`'s `the_default_themes_meet_wcag_aa_contrast`.
- `a_stack_made_after_idle_frames_gets_a_placement_set_before_it_and_left_unchanged`, `bursts_of_toasts_under_many_parents_keep_one_stack_each_across_idle_frames`, `reinserting_a_shown_toast_after_idle_frames_updates_it_in_its_stack`.
- The limit: `a_burst_shows_five_toasts_and_the_others_take_their_turn_in_order`, `a_waiting_toasts_time_starts_when_it_shows`, `each_stack_has_its_own_places_and_its_own_line`, `a_toast_with_the_text_of_a_waiting_one_gives_it_its_duration`, `a_change_of_the_toast_limit_shows_waiting_toasts_and_takes_none_away`, `a_waiting_toast_takes_only_a_toast_of_its_own_tone`.
- Workloads `toasts-idle`, `toasts-bursting`.
