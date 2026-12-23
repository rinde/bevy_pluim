# `indicator.rs`

Crate-private sliding highlight behind the selected item of a track (segmented control, tab bar, light-dark toggle).

Read this before changing `src/indicator.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

The sliding highlight behind the selected item of a track, shared by `SegmentedControl`, `TabBar` and `LightDarkToggle`.

- The `Indicator` trait (`of(owner)`, `owner()`, `color(theme)`, `segmented_selected` by default). Each widget has its own component (`SegmentIndicator`, public; `TabIndicator` and `OptionIndicator`, crate-private), registers the two systems and makes its items transparent (`Color::NONE`). Text and icon colors still follow the state at once.
- `spawn::<I, Track>` gives a track its indicator: a child, absolutely placed behind the items (`ZIndex(-1)`, `Pickable::IGNORE`), hidden until placed.
- `animate::<I, Track, Item>` slides it to the laid-out box of the `Selected` item with an exponential ease (`INDICATOR_RATE`, 18 per second). It snaps at the first placement and under `INDICATOR_SNAP` (0.5 px), and hides without a selected item.

## The slide is drawn by `UiTransform`

- The indicator's `Node` `left` / `top` / `width` / `height` hold the goal and are written only when it moves by `GOAL_EPSILON` (0.01 px) or more. A sliding frame writes no `Node` and dirties no layout.
- `UiTransform` translation and scale ease to zero and one, and are written only on change. When the goal moves, they are recomputed so what is seen stays put.
- A scenario reads the drawn position from `UiGlobalTransform`, or the drawn left from `UiTransform.translation.x.0`, never `Node.left` alone. The scale slightly stretches the corner radius mid-slide.
- Hiding resets the `UiTransform`.
- [`Switch`](switch.md) slides its thumb with the same rate and snap distance.

## Edge cases

- `spawn` looks only at tracks whose component changed, or at all of them once an indicator of its kind was removed. A track has one when a child of its own names it as owner.
- An indicator reparented away without being removed is put back under its track on the next pass, so there is never a second one.
- Style the track, items and indicator with `set_if_neq`: any `Node` write makes taffy dirty layout up to the root.

## Tests and benchmarks

- `every_track_has_exactly_one_indicator_after_reinsertions`, `a_removed_indicator_is_made_again_once_and_other_tracks_keep_theirs`, `an_indicator_reparented_away_from_its_track_is_taken_back_not_doubled`, `a_sliding_indicator_moves_by_transform_and_leaves_its_node_alone`, `an_indicator_hidden_mid_slide_has_its_transform_back_at_rest`, `reinserting_a_segmented_controls_selection_does_not_change_any_node`, `a_tab_bar_slides_its_indicator_to_a_newly_selected_tab`, `a_light_dark_toggle_slides_its_indicator_to_a_newly_chosen_option`, `a_segmented_control_slides_its_indicator_to_a_newly_selected_segment`.
- Workloads `indicators-animating` (baseline: `bevy-nodes-resizing`) and `indicators-removed`.
