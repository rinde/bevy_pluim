# `callout.rs`

`Callout`: a short text pinned to a point on the screen, such as one that follows the cursor.

Read this before changing `src/callout.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [popups](../design/popups.md).

## Details

`Callout { spans, offset }` (immutable; `Callout::new(text)`, `from_spans`, `with_offset`) is a `Float` that the app spawns as a child of the UI root, with the mutable `CalloutAt(Vec2)` (logical pixels from the window's top left, `Window::cursor_position` for a cursor follower) that it writes every frame the point moves. Unlike `Tooltip` it belongs to no node: no hover, no delay (it shows from the frame after its first layout, hidden until then), `Pickable::IGNORE`. Look: `card_surface`, `border`, small font and 8 x 4 padding like the tooltip popup, the shadow and radius of `Float`; text wraps at 320 px (less in a narrower window). The text is the `TextSpan` children of the node, one per `CalloutSpan { text, tone }`; `CalloutTone` is `Primary`, `Secondary`, `Info` or `Error`, mapped to `text_primary`, `text_secondary`, `info_text` and `warning_text` (all four are on the `card_surface` contrast guard in `theme.rs`). Inserting a new `Callout` replaces the spans (the queued command, not the hook, does it, so two inserts in one flush leave one set).

It is drawn above everything: `GlobalZIndex(i32::MAX)`, over the `Float` 1000 of popups and the 1100 of toasts.

**Placement.** `place_callouts` runs every frame over the callouts only and writes `left`, `top`, `max_width` and `max_height` only when they differ. It calls the crate-private `fit_at_point` of `float.rs`, which sits the callout `offset` (16 px, 16 px) below and right of the point, flips it to the left of the point when it would run off the right edge, then passes `left` through `keep_in_window_x` and the vertical position through `fit_vertically` (the point as a zero-height button, so it goes above when below runs off, and is capped and clipped, `overflow.y` clip, when it fits neither side). The result is `WINDOW_MARGIN` (10 px) inside the window on all four sides; a point outside the window counts as the nearest edge point. The window is the node's UI target, as for `Tooltip` (`UiViewport`). Tests: `float.rs` unit tests `a_popup_at_a_point_*`, scenario `callout_follows_its_point_and_stays_inside_the_window.ron` on the `Callout` screen.
