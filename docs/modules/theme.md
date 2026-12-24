# `theme.rs`

`Theme`: the light and dark `ThemeColors`, fonts, rem type scale, radii and shadows, with the WCAG contrast guard.

Read this before changing `src/theme.rs`. When the module's behavior changes, update this file in the same PR.

## Colors and modes

- `Theme` resource: `ThemeColors` for light and dark, `ThemeMode`, radii, shadows, fonts and type scale.
- `DEFAULT_LIGHT_THEME_COLORS` / `DEFAULT_DARK_THEME_COLORS`; `Theme::with_colors(light, dark)` for an app's own pair; `set_mode`, `mode`, `light_dark_toggle`, `set_colors(mode, colors)` and `colors_of(mode)`.
- Read the set in use with `Theme::colors()`; the field is private so it cannot drift from the mode. Reflection still reaches `Theme.colors` for inspection (scenario files use it).
- A selected joined row is `selected_item` (`selected_hovered_item` while hovered), amber in both themes. A pressed button, checkbox or switch and a dragged scroll thumb are `pressed_background`, blue.
- Both default themes meet WCAG AA (4.5:1 text and ink, 3:1 `focus_ring`, `selection_ring`, `slider_fill` and `progress_fill` on `slider_track` and the icon of a pressed `IconButton`), except `text_disabled`, `text_tertiary` and decorative borders. `contrast_ratio` is shared with `list.rs`'s `note_ink`.
- Both use a dark `large_shadow` and `small_shadow`, so neither glows. The `SHADOW_*` constants set color only; widgets keep the offsets.
- `ThemeColors::backdrop` is the translucent layer a `Modal` dims what is behind it with.
- `Pill` and `Badge` share `pill_background` / `pill_text`.
- While `Theme::drives_clear_color` is on (the default), the theme writes `background_primary` to `ClearColor` on the first frame and at every change of the `Theme`; turning it on writes the current color. An app with its own background turns it off before the first frame.

## Fonts and sizes

- `body_font` and `display_font` default to Bevy's font; the app loads its own.
- `font_size_*` are logical pixels at Bevy's default rem size (20 px). Widgets use `Theme::font_size(px)`, giving `FontSize::Rem`, so text follows `RemSize`. Sizes tied to text stay in px unless a `[text 1.5x]` scenario shows clipping (only the badge is in rem).
- `control_radius` is for buttons, list items, steppers and scroll bars; `panel_radius` for `Card` and `Float`.

## Edge cases

- `font_size(px)` returns `FALLBACK_FONT_SIZE_PX` (15, in rem) for a non-finite, zero or negative size.

## Restyling

A `theme_*` system takes the one entity it was given, or all of them, through the crate-private `one_or_all`.

## Restyling text

A `TextFont` write makes Bevy lay the whole tree out again. So every `theme_*` system of a widget with text uses `set_if_neq` on the whole `TextFont`, or compares the fields it owns, and a color-only change writes none. `TextColor` writes are not covered. A new widget follows the same rule.

## Tests

- `the_default_themes_meet_wcag_aa_contrast` (lists every pair a widget draws), `restyling_text_widgets_*`, `restyling_a_toolbar_*`, `restyling_a_showing_tooltip_popup_*`, `a_theme_that_does_not_drive_the_clear_color_leaves_it_alone`, `turning_on_the_clear_color_drive_writes_the_current_color`; the default is covered by `tests/ron/theme_clear_color_follows_background.ron`.
