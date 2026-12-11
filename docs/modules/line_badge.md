# `line_badge.rs`

`LineBadge`: short text on a circle or pill in a color the application gives.

Read this before changing `src/line_badge.rs`. When the module's behavior changes, update this file in the same PR.

## Details

`LineBadge::new(text, color)` with `with_size(LineBadgeSize)` and `with_label(..)`: the badge of a train line, such as `L3`, `IC12` or `7` (up to five characters; the text is shown as given, bold, centered, never wrapped). Up to `LINE_BADGE_MAX_CIRCLE_CHARS` (2) characters, counted with `chars()`, it is a circle (`width` = `height`); longer text makes a pill of the same height (`width` auto, `min_width` = height, side padding of 0.4 of the height), so the text keeps its size and is not clipped. `is_circle()` says which. Heights are `Val::Rem` and the text is a rem `FontSize`, so the badge follows `RemSize`: `Regular` (default, for list rows) is 2 rem high with 14 px text at the default rem size, `Small` (inline) 1.5 rem with 10 px text.

The ink always fits: the circle holds at most two characters, and from three on the badge is a pill that grows with the text (side padding 0.4 of the height), so no text is shrunk and the size of the text is the same in every badge. The test `a_line_badge_keeps_the_ink_of_its_text_inside_the_circle_or_pill_with_a_margin` checks the corners of the laid-out glyph ink against the stadium of the badge, with a margin of 0.05 of the height, for `1`, `L1`, `L10`, `AB9`, `AB99` and wide capitals, at both sizes.

The line box of a font has room below the baseline for descenders, so digits and capitals centered by the box sit too high. `center_line_badge_ink` (`Update`, on `Changed<TextLayoutInfo>`) reads where the laid-out glyph ink is and sets the vertical padding to `block height - 2 * ink middle` (top, or its negative on the bottom), which centers the ink, not the box. Nothing is tuned per font, so a different `body_font` is centered too; until the first layout the padding is zero.

The fill is the `color` field and does not follow the theme. The text color is white or near-black (Tailwind gray-950), whichever has the higher WCAG contrast ratio with the fill (`LineBadge::text_color_for`, built on `theme::readable_ink`), so the badge reads in both themes. A `Theme` change restyles only the font (`theme_line_badges` writes only on a difference).

For a screen reader it is a `Role::Image` labeled with `label`, or with the text when there is none. Display only and pointer-transparent. Immutable: insert a new `LineBadge` to change text, color, size or label.

Tests: `a_line_badge_is_a_circle_up_to_two_characters_*`, `a_line_badge_text_is_white_or_near_black_*` and `a_line_badge_is_an_image_labeled_*` in `tests/headless.rs`, unit tests in the module, `a_line_badge_centers_the_glyphs_*` and `a_line_badge_keeps_the_ink_*` in `tests/scenarios.rs` (measure the laid-out glyph ink against the badge), and the `LineBadges` screen with `line_badge_is_a_circle_*.ron`.
