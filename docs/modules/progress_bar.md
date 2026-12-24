# `progress_bar.rs`

`ProgressBar`: a track with a fill that shows how far a task is.

Read this before changing `src/progress_bar.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `ProgressBar::new(name)`: the name for screen readers. Immutable; insert a new one to rename it.
- `Progress` is the live state, a component of its own that a `ProgressBar` requires: `Progress::Done(0.0)` to `Done(1.0)`, or `Progress::Unknown`. It starts at `Done(0.0)`.
- `Progress::fraction` is what the bar shows: a value outside 0 to 1 is clamped and one that is not a number is 0. The component keeps what the app wrote.
- While `Unknown`, a piece of 30% of the track moves from side to side, one way in a second. It slides through `UiTransform`, so it does not run the layout.
- The track is `ThemeColors::slider_track`, the fill `ThemeColors::progress_fill`, which has 3:1 contrast with the track in both default themes.
- 200 by 6 px unless the app's `Node` says otherwise.
- It takes no input and is no tab stop.
- Accessibility: `Role::ProgressIndicator` with the name, and the fraction as numeric value from 0 to 1; no value while `Unknown`.
- `ProgressBarRefs::fill()` reads the fill entity.

## Edge cases

- Writing the value a bar already shows marks no `Node` changed.
- An app that draws only on events has to ask for redraws itself while a piece moves.

## Tests

- `tests/headless/progress_bar.rs`, `progress_bar_shows_value.ron`.
