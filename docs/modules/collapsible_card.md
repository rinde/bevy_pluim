# `collapsible_card.rs`

`CollapsibleCard`: a card with an always-shown header and a body that folds toward the edge it is anchored to, animated.

Read this before changing `src/collapsible_card.rs`. When the module's behavior changes, update this file in the same PR.

## Details

`CollapsibleCard { anchor: FoldEdge, folded: bool }` is an immutable component (`&mut CollapsibleCard` does not compile, guarded by a `compile_fail` doctest) that requires `Card`, a column `Node`, `FoldState` and a `Name`. The app spawns contents as children of the entities in `CollapsibleCardRefs` (`header()`, `body()`; a `compile_fail` doctest guards the private fields). The body sits in a private clip node (`Overflow::clip()`, `flex_shrink: 0`) around the body node, which keeps its natural height (`flex_shrink: 0`) however far the clip is squeezed.

The app says folded or open by inserting a new `CollapsibleCard` (`CollapsibleCard::new(anchor).with_folded(true)`); the parts are built once and the hook's queued commands decide, so two inserts in one flush build one set. Inserting a different `anchor` reorders the children and the clip's alignment.

`anchor` is where the header stays: `FoldEdge::Bottom` puts the clip above the header, so a card anchored at the bottom of the window keeps its header there while the body folds down into it, its content moving with the edge (clip `JustifyContent::Start`); `FoldEdge::Top` mirrors that (`End`).

`animate_folds` (`Update`) moves a private `open` fraction toward 0 or 1 by `delta / FOLD_DURATION_SECS` (180 ms) and sets the clip's height to `smoothstep(open) * natural`. `natural` is the body's `ComputedNode` height, measured on the frame a move begins and while the clip is shown. Reversing mid-way continues from the same `open`, so the height never jumps (`reversing_mid_animation_continues_from_the_current_height`). Open and settled, the clip is `Val::Auto`, so a growing body still grows the card; folded and settled it is `Display::None` and height 0, which gives the body no pointer hits and no tab stops (`focus.rs` treats `Display::None` as hidden) while the header stays interactive (`a_folded_body_takes_no_focus_and_the_header_keeps_its_own`; the real picking backend is exercised by `collapsible_card_folded_body_takes_no_hits.ron`). Unfolding a body that was never laid out (a card spawned folded) shows it at height 0 for one frame to measure it first. A settled card is skipped without a write.

`FoldState` (`Open`, `Folded`, `Moving`) is a public, reflected component the widget keeps current, for an app that needs to know where the pointer is relative to a moving card. It is `Moving` from the first frame of a move until the end height is set.

Accessibility: the card is a `Role::Group` whose `expanded` flag follows the request (`!folded`) at once, not the animation (`the_card_is_exposed_as_expanded_or_collapsed`); `sync_accessibility` looks only at changed cards.

Not built: a header that toggles by itself (the owner decides, say on a click or a hover over the folded header), a configurable duration or easing, and clipping that follows the card's rounded corners.

Tests: `collapsible_cards` in `tests/headless.rs` and the scenario `tests/ron/collapsible_card_folded_body_takes_no_hits.ron` (pointer hits); the overview's "Collapsible cards" page has a bottom-anchored drawer.
