# `toast.rs`

`Toast`: a short-lived message stacked along the bottom of its parent.

Read this before changing `src/toast.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Toast::new(text)`, `with_duration` (3 s default): a `Card` spawned as a child of the UI root, moved into that parent's `ToastStack`, a centered column along the bottom (`GlobalZIndex(1100)`), newest at the bottom.
- The first toast under a parent creates the stack, so two roots each get their own.
- A new toast with the text of one already in the stack (or kept earlier this frame) is despawned and restarts that timer with its duration.
- Re-inserting a `Toast` updates its text and label and restarts its timer, keeping entity and position.
- `ToastPlacement { bottom }` (resource, 24 px) lifts the stacks above an app's dock.
- `Pickable::IGNORE`, no tab stop, `Role::Status` (polite) labeled with the text.
- `ToastStack` owns these fields of its `Node`, also when the app brings the `Node`: `position_type`, `left`, `right`, `flex_direction`, `align_items` and `row_gap`. A value the app gave one at spawn is kept; `left` and `right` are filled only when the app set neither, so that a stack anchored on one side stays there. Every other field is the app's. `ToastPlacement` sets `bottom`.

## Edge cases

- Negative and NaN durations mean 0 (gone after the first tick); more than a day, infinity included, is one day (`ToastTimer::for_duration`).
- A toast without a parent logs an `error!` and is despawned.
- Empty text keeps the card and lifetime.
- `place_toasts` runs only while a toast is not yet in a stack, `place_stack` only when the placement changed or a stack was added. An emptied stack stays for reuse.

## Tests and benchmarks

- `a_stack_made_after_idle_frames_gets_a_placement_set_before_it_and_left_unchanged`, `bursts_of_toasts_under_many_parents_keep_one_stack_each_across_idle_frames`, `reinserting_a_shown_toast_after_idle_frames_updates_it_in_its_stack`.
- Workloads `toasts-idle`, `toasts-bursting`.
