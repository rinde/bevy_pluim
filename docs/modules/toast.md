# `toast.rs`

`Toast`: a short-lived message stacked along the bottom of its parent.

Read this before changing `src/toast.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Toast::new(text)`, `with_duration` (3 s default): a `Card` spawned as a child of the UI root, moved into that parent's `ToastStack`, a centered column along the bottom (`GlobalZIndex(1100)`), newest at the bottom.
- A stack shows at most `ToastLimit` (resource, 5 by default) toasts. The others are its children too, `Display::None` (so hidden from assistive technology and not announced), and take the free places in the order they came, across frames and within one. A waiting toast's time does not run until it shows; one the app despawns is skipped.
- Lowering `ToastLimit` takes no showing toast away: the next shows once fewer than the limit do. Raising it shows waiting ones at once. Zero makes all wait.
- The first toast under a parent creates the stack, so two roots each get their own.
- A new toast with the text of one already in the stack, showing or waiting (or kept earlier this frame), is despawned and gives that one its duration: a showing toast restarts, a waiting one keeps its place in line.
- Re-inserting a `Toast` updates its text and label and restarts its timer, keeping entity and position.
- `ToastPlacement { bottom }` (resource, 24 px) lifts the stacks above an app's dock.
- `Pickable::IGNORE`, no tab stop, `Role::Status` (polite) labeled with the text.
- `ToastStack` owns these fields of its `Node`, also when the app brings the `Node`: `position_type`, `left`, `right`, `flex_direction`, `align_items` and `row_gap`. A value the app gave one at spawn is kept; `left` and `right` are filled only when the app set neither, so that a stack anchored on one side stays there. Every other field is the app's. `ToastPlacement` sets `bottom`.

## Edge cases

- Negative and NaN durations mean 0 (gone after the first tick); more than a day, infinity included, is one day (`ToastTimer::for_duration`).
- A toast without a parent logs an `error!` and is despawned.
- Empty text keeps the card and lifetime.
- A place freed by a toast that goes is taken on the next frame.
- `place_toasts` runs only while a toast is not yet in a stack, `show_toasts` only when the children of a stack or `ToastLimit` changed, `place_stack` only when the placement changed or a stack was added. An emptied stack stays for reuse.

## Tests and benchmarks

- `a_stack_made_after_idle_frames_gets_a_placement_set_before_it_and_left_unchanged`, `bursts_of_toasts_under_many_parents_keep_one_stack_each_across_idle_frames`, `reinserting_a_shown_toast_after_idle_frames_updates_it_in_its_stack`.
- The limit: `a_burst_shows_five_toasts_and_the_others_take_their_turn_in_order`, `a_waiting_toasts_time_starts_when_it_shows`, `each_stack_has_its_own_places_and_its_own_line`, `a_toast_with_the_text_of_a_waiting_one_gives_it_its_duration`, `a_change_of_the_toast_limit_shows_waiting_toasts_and_takes_none_away`.
- Workloads `toasts-idle`, `toasts-bursting`.
