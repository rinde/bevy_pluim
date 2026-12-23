# `collapsible_card.rs`

`CollapsibleCard`: a card with an always-shown header and a body that folds toward the edge it is anchored to, animated.

Read this before changing `src/collapsible_card.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `CollapsibleCard { anchor: FoldEdge, folded: bool }` is immutable and requires `Card`, a column `Node`, `FoldState` and a `Name`.
- It owns its `Node`'s `flex_direction` (column), also when the app brings the `Node`, and the [`Card`](card.md) fields `border` and `border_radius`; every other field is the app's.
- The app spawns contents as children of the entities in `CollapsibleCardRefs` (`header()`, `body()`).
- The app folds or opens it by inserting a new value (`CollapsibleCard::new(anchor).with_folded(true)`). The parts are built once, so two inserts in one flush build one set.
- `anchor` is where the header stays. `FoldEdge::Bottom` puts the body above the header, so a card at the bottom of the window keeps its header there while the body folds down into it (clip `JustifyContent::Start`); `Top` mirrors that (`End`). Inserting another anchor reorders the children.
- `FoldState` (`Open`, `Folded`, `Moving`) is public and kept current, for an app that needs to know where a moving card is. It is `Moving` until the end height is set.
- Accessibility: a `Role::Group` whose `expanded` follows the request (`!folded`) at once, not the animation.

## Animation

- The body sits in a private clip node (`Overflow::clip()`, `flex_shrink: 0`) and keeps its natural height (`flex_shrink: 0`) however far the clip is squeezed.
- `animate_folds` (`Update`) moves an `open` fraction toward 0 or 1 by `delta / FOLD_DURATION_SECS` (180 ms) and sets the clip height to `eased(open)` (smoothstep) times the body's height, measured when a move begins and while the clip shows.
- Reversing mid-way continues from the same `open`, so the height never jumps.

## Edge cases

- Open and settled, the clip is `Val::Auto`, so a growing body still grows the card.
- Folded and settled, the clip is `Display::None` with height 0: no pointer hits and no tab stops in the body (`focus.rs` treats `Display::None` as hidden). The header stays interactive.
- A card spawned folded shows its body at height 0 for one frame when first unfolded, to measure it.
- A settled card is skipped without a write.
- Not built: a header that toggles by itself (the owner decides), a configurable duration or easing, clipping to the rounded corners.

## Tests

- `tests/headless/collapsible_card.rs`, including `reversing_mid_animation_continues_from_the_current_height`, `a_folded_body_takes_no_focus_and_the_header_keeps_its_own` and `the_card_is_exposed_as_expanded_or_collapsed`.
- `collapsible_card_folded_body_takes_no_hits.ron` (real picking). The overview's "Collapsible cards" page has a bottom-anchored drawer.
