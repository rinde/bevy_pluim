# `line_badge.rs`

`LineBadge`: short text on a circle or pill in a color the application gives.

Read this before changing `src/line_badge.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `LineBadge::new(text, color)`, `with_size(LineBadgeSize)`, `with_label(..)`: a train line badge such as `L3`, `IC12` or `7`, up to five characters. The text is shown as given, bold, centered, never wrapped.
- Up to `LINE_BADGE_MAX_CIRCLE_CHARS` (2) `chars()` it is a circle; longer text makes a pill of the same height (`min_width` = height, side padding 0.4 of the height). The text size never shrinks. `is_circle()` says which.
- `Regular` (default, list rows) is 32 px (1.6 rem) high with 14 px text; `Small` (inline) 24 px (1.2 rem) with 10 px text, at Bevy's default rem size. Height and text are rem, so they follow `RemSize`.
- The fill is `color` and does not follow the theme. The text is white or near-black (gray-950), whichever contrasts more (`text_color_for`, on `theme::readable_ink`). A theme change restyles only the font, on a difference.
- Accessibility: `Role::Image` labeled with `label`, else the text.
- Display only, pointer-transparent, immutable.
- It owns these fields of its `Node`, also when the app brings the `Node`: `justify_content`, `align_items` and `flex_shrink`. A value the app gave one at spawn is kept; every other field is the app's.

## Centering the ink

- Bevy draws glyphs from the top left of the content box, and the line box leaves room for descenders, so centering the box puts digits and capitals too high.
- `center_line_badge_ink` (`Update`, on a changed `TextLayoutInfo` or `ComputedNode`) pads the top, and for a circle also the left, so the laid-out ink is centered. Layout is in physical pixels and `Val::Px` is logical, so it multiplies by `inverse_scale_factor`.
- The text is left justified, so glyph positions do not depend on the box width. Nothing is tuned per font. Padding is zero until the first layout.
- Tests must measure the ink from the content box, where the renderer draws it, not assume the text block is centered.

## Tests

- `a_line_badge_is_a_circle_up_to_two_characters_*`, `a_line_badge_text_is_white_or_near_black_*`, `a_line_badge_is_an_image_labeled_*` in `tests/headless/line_badge.rs`.
- `a_line_badge_centers_the_glyphs_*`, `a_line_badge_centers_its_ink_at_every_scale_factor`, `a_line_badge_with_a_light_fill_*`, `a_line_badge_keeps_the_ink_*` in `tests/scenarios/line_badge.rs`.
- Unit tests in the module; the `LineBadges` screen with `line_badge_is_a_circle_*.ron`.
