# `callout.rs`

`Callout`: a short text pinned to a point on the screen, such as one that follows the cursor.

Read this before changing `src/callout.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [popups](../design/popups.md).

## Behavior

- `Callout { spans, offset }` (immutable; `Callout::new(text)`, `from_spans`, `with_offset`) is a `Float` the app spawns as a child of the UI root.
- `CalloutAt(Vec2)` (mutable; logical pixels from the window's top left, such as `Window::cursor_position`) is the point; the app writes it whenever the point moves.
- Unlike `Tooltip` it belongs to no node: no hover, no delay. It is hidden until its first layout and takes no pointer input (`Pickable::IGNORE`).
- Look: `card_surface`, `border`, small font and 8 x 4 padding like the tooltip popup, the shadow and radius of `Float`. Text wraps at 320 px, less in a narrower window.
- The text is one `TextSpan` child per `CalloutSpan { text, tone }`. `CalloutTone` is `Primary`, `Secondary`, `Info` or `Error` (`text_primary`, `text_secondary`, `info_text`, `warning_text`; all on the `card_surface` contrast guard in `theme.rs`).
- A new `Callout` replaces the spans. The queued command does it, not the hook, so two inserts in one flush leave one set.
- It is above everything: `GlobalZIndex(i32::MAX)`, over popups (1000) and toasts (1100).
- It owns these fields of its `Node`, also when the app brings the `Node`: `padding`, `overflow` and, from the theme, `border`. A value the app gave one at spawn is kept; every other field is the app's.

## Placement

- `place_callouts` runs every frame over callouts only and writes `left`, `top`, `max_width` and `max_height` only when they differ.
- It uses `float.rs`'s `fit_at_point`: `offset` (16, 16 px by default) below and right of the point, flipped left at the right edge, then `keep_in_window_x` and `fit_vertically` with the point as a zero-height button. So it goes above when below runs off, and is capped and clipped (`overflow.y`) when it fits neither side.
- The height it fits is that of the whole text (`TextLayoutInfo`, plus padding and border), not the laid-out one a previous `max_height` capped, so a callout moves to the other side once it fits there.
- The result is `WINDOW_MARGIN` (10 px) inside the window on all sides; a point outside the window counts as the nearest edge point. The window is the node's UI target (`UiViewport`).

## Tests

- Unit tests `a_popup_at_a_point_*` in `float.rs`, scenario `callout_follows_its_point_and_stays_inside_the_window.ron` (`Callout` screen), `a_capped_callout_moves_above_once_it_fits_there` in `tests/scenarios/callout.rs`.
