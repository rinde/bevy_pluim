# `toast.rs`

`Toast`: a short-lived message stacked along the bottom of its parent, with an optional action and close button.

Read this before changing `src/toast.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Toast::new(text)`, `with_duration` (3 s default): a `Card` spawned as a child of the UI root, moved into that parent's `ToastStack`, a centered column along the bottom (`GlobalZIndex(1100)`), newest at the bottom.
- The first toast under a parent creates the stack, so two roots each get their own.
- A new toast with the text and close button of one already in the stack (or kept earlier this frame) is despawned and restarts that timer with its duration. A toast with an action never merges: it has its own observers.
- Re-inserting a `Toast` updates its text and label and restarts its timer, keeping entity and position.
- `ToastPlacement { bottom }` (resource, 24 px) lifts the stacks above an app's dock.
- `Role::Status` (polite) labeled with the text. The message is a child text (`ToastRefs::label()`), not a `Text` on the toast.
- A toast without an action or close button is `Pickable::IGNORE` and has no tab stop.

## Action and close button

- `with_action("Undo")` adds a compact `PushButton` after the text. Activating it triggers `ToastAction` on the toast, then despawns it; observe it on the spawned entity.
- `dismissible()` adds a small `IconButton` with a cross, named and tooltipped by `close_name` (`"Close"`, or `with_close_name`). It despawns the toast without an event.
- With either, the toast is hoverable but blocks nothing: the pointer also reaches what lies beneath its message and padding. A press there leaves the focus where it is.
- The time stops while a mouse or finger is on the toast or a button, or the focus is in it, and goes on with what was left.
- The buttons are ordinary tab stops in the root's tab order (no trap). An open `Modal` keeps the focus to itself, so Tab does not reach a toast then.
- When a toast with the focus in it goes, the focus returns to where it was before it entered a toast. Focus that has left stays where it is.
- Inserting a `Toast` again adds, updates and removes the buttons. A focus on a removed button goes back as above.
- `ToastStack` owns these fields of its `Node`, also when the app brings the `Node`: `position_type`, `left`, `right`, `flex_direction`, `align_items` and `row_gap`. A value the app gave one at spawn is kept; `left` and `right` are filled only when the app set neither, so that a stack anchored on one side stays there. Every other field is the app's. `ToastPlacement` sets `bottom`.

## Edge cases

- A toast has `3 s` by default whether or not it can be answered; give one with an action longer.
- Negative and NaN durations mean 0 (gone after the first tick); more than a day, infinity included, is one day (`ToastTimer::for_duration`).
- A toast without a parent logs an `error!` and is despawned.
- Empty text keeps the card and lifetime.
- `place_toasts` runs only while a toast is not yet in a stack, `place_stack` only when the placement changed or a stack was added. An emptied stack stays for reuse.

## Tests and benchmarks

- `WidgetsSetup::Toast`, `tests/ron/toast_*.ron`; `tests/headless/toast.rs` for the event, the timer, the focus and two toasts with an action.
- `a_stack_made_after_idle_frames_gets_a_placement_set_before_it_and_left_unchanged`, `bursts_of_toasts_under_many_parents_keep_one_stack_each_across_idle_frames`, `reinserting_a_shown_toast_after_idle_frames_updates_it_in_its_stack`.
- Workloads `toasts-idle`, `toasts-bursting`.
