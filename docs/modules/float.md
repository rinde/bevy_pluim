# `float.rs`

`Float`: the viewport-placed popup layer, and the helpers that keep popups inside the window.

Read this before changing `src/float.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [popups](../design/popups.md).

## Behavior

- `Float` requires Bevy's `FixedNode`: it stays a child of its widget but is placed by `left` / `top` in the viewport (logical pixels) and takes no layout, clipping or transform from ancestors, so a surrounding `ScrollArea` does not clip it.
- A theme restyle rounds a `Float` by `panel_radius`, except one that is also a `List`, whose corners the list sets.
- `GlobalZIndex(1000)` and large shadow. It is the popup layer of `Combo`, `FilterCombo`, `ColorPaletteCombo`, `Popover`, `Tooltip` and `Callout`; a `Popover` sets its own `GlobalZIndex`.
- A combo popup, a popover and a tooltip popup take `z_above` (crate-private) as they open: their own `GlobalZIndex` (1000, 950, 1150), or one more than the highest around them (for a popover also around its anchor), so they draw above an app's `Float` that holds the widget.
- Placement math (crate-private): the combos and `Popover` ([`popup.rs`](popup.md)) use `keep_in_window_x` and `fit_vertically`, `Tooltip` `keep_in_window_x` and `below_or_above` (never capped), [`Callout`](callout.md) and a popover opened by a [context menu](context_menu.md) `fit_at_point` (`offset` below and right of a point, flipping left or above at the edges; no offset for the menu).
- `UiViewport::ui_point` (crate-private) turns a pointer position, in logical pixels of the render target, into the UI coordinates of a node (camera viewport and UI scale); it is unchanged where the camera is unknown.
- `fit_vertically` returns `top` and `max_height`, with a 10 px `WINDOW_MARGIN`: below the button, or above when it would run off the bottom.

## Edge cases

- A popup that fits on neither side goes where there is more room, is capped to it (never below `MIN_POPUP_HEIGHT`, 100 px, except in a shorter window) and scrolls with the wheel.
- The cap is always the chosen side's room, so the next frame's measured height picks the same side.
- Keys in a capped list do not scroll it: `scroll_into_view` skips a `FixedNode`.

## Tests

- `tests/scenarios/float.rs`: combo and tooltip popups inside an app's `Float`.
- Unit tests in `float.rs`; `combo_taller_than_window_stays_inside_window.ron`, `combo_in_scroll_area_popup_is_not_clipped.ron`, `color_palette_combo_in_scroll_area_popup_is_not_clipped.ron`.
