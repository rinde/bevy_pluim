# `popover.rs`

`Popover`: a `Float` beside an anchor node that holds the app's own contents.

Read this before changing `src/popover.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [popups](../design/popups.md). The controller it shares with the combos: [popup](popup.md).

## Behavior

- `commands.spawn((Popover::new(button).with_name("Filters"), ChildOf(ui_root)))`, with the contents as its children. A new popover is open; `PopoverState::Closed` in the spawn builds it hidden. The app opens and closes it, usually from the anchor's `Activate`: `insert(state.inverse())`.
- Where to spawn it: under the UI root (parentless it would be a second `UiRoot`); for an anchor inside a `Modal`, as a child of the modal or of something in it, or the modal takes the focus back; for an anchor inside a popover, as a child of that popover (one under the UI root still counts as part of it, by its anchor). Never inside the anchor, whose `Activate` a click in the popover would then fire.
- It never despawns itself, also when its anchor is despawned. An app that builds one per use despawns it on `PopoverClosed`.
- `Popover` is immutable: a new one moves it to another anchor or renames it and keeps the contents.
- It opens 4 px below the anchor, centered on it, or above it (`fit_vertically`), 10 px inside the window, at most as wide as the window less those margins. Placing it writes `Node::max_width` and `max_height`, so limit the width on the contents, not on the popover. It is placed after layout, so it shows one frame after opening, and follows the anchor and its own size.
- Contents higher than the room scroll, by the wheel, a finger's pan, Tab (`ScrollIntoView`) and the [scrolling keys](scroll_area.md#keyboard), from the popover itself or those a focused control in it leaves, with a popup scroll bar. Each opening starts at the top.
- It owns these fields of its `Node`, also when the app brings the `Node`: `flex_direction`, `padding`, `row_gap` and `overflow`. A value the app gave one at spawn is kept; every other field is the app's.

## Closing

- Each of these inserts `PopoverState::Closed` and triggers `PopoverClosed` once; an app that closes or despawns it gets no event.
- Escape on it or on anything in it, unless a widget inside uses the key first (an open combo, a text field). A held Escape does not close it.
- A press and release outside it and its anchor, unless the finger panned. A release in the frame it opened does not count, so any control can open it.
- The focus moving out of it and its contents, as by Tab, a press on something focusable, or going back to the anchor. A press on the anchor keeps it open, for the app's `Activate` to close.
- An area around the anchor scrolling. Scrolling inside the popover does not.
- The anchor being despawned or hidden (`Display::None` or `Visibility`), or the popover's parent being hidden.

## Focus

- Opening remembers `InputFocus` and moves it to the popover itself; Tab goes on into the contents. A [`Menu`](menu.md) in it takes the focus once the popover shows. The popover is a tab stop and draws no focus ring.
- Focus its contents lose to nothing, as a text field or a stepper editor does on Enter and Escape, does not close it: the popover takes the focus at the end of the frame (the innermost one, when nested), unless a stepper has given its button the focus back. A second Escape closes it.
- Closing gives the focus back if it is still in the popover or nowhere; it is cleared if where it was is hidden or gone. Focus that left stays where it went.
- Tab does not wrap inside: past the last control it leaves and closes.

## Look and accessibility

- A column with 8 px padding and row gap, on `card_surface` with a `border` edge; `Float` gives the radius and shadow.
- `GlobalZIndex` 950, above a modal (900) and below combo popups (1000) and tooltips (1150), raised on each opening to one more than the highest around the popover or its anchor: it draws above a `Float`, combo popup or popover it is in ([popups](../design/popups.md#a-popup-draws-above-the-float-around-its-widget)).
- A popover beside a node in a combo popup or popover counts as part of it, wherever it is spawned ([popups](../design/popups.md#a-popover-is-part-of-what-holds-its-anchor)).
- The popover is a `Role::Dialog` labeled by `name`; there is no default name.
- An anchor with an `AccessibilityNode` says `expanded` and `controls` the popover. With more than one popover on an anchor, the open one speaks.

- A [`ContextMenu`](context_menu.md) opens the popover around its menu at a point; until it closes, the node it was opened on stands in for the anchor.

## Tests

- `tests/headless/popover.rs`: the ways it closes, focus, accessibility, reinsertion, nesting and the scrolling keys.
- `WidgetsSetup::Popover` and `tests/ron/popover_*.ron`: pointer, finger, keyboard, a combo inside, a modal around, scrolling.
- `tests/scenarios/popover.rs`: `a_popover_stays_inside_the_window_beside_an_anchor_at_each_edge`, `an_open_popover_follows_its_anchor`.
