# `glyph_images.rs`

Crate-private per-app cache of the images the library draws (check, chevron, minus, plus, sun, computer, moon, spinner ring, toast icons, cross).

Read this before changing `src/glyph_images.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `GlyphImages`, a per-app resource (added by `WidgetsPlugin`), caches one `Handle<Image>` per `GlyphKey` (`Check`, `Chevron`, `Minus`, `Plus`, `Sun`, `Computer`, `Moon`, `Spinner`, `ToastInfo`, `ToastWarning`, `ToastProblem`, `Cross`), so many widgets share twelve images.
- `Combo`, `FilterCombo`, a `NumericStepper` with default icons, `LightDarkToggle`, `Spinner` and a toned or dismissible `Toast` get theirs from `shared(world, key, generate)`.
- The chevron, minus, plus, sun, computer, moon and cross are 32 x 32 pixels (from `from_distance`, smooth edges, linear sampler) and shown 16 px wide: exact at a scale factor of 2, the average of four pixels at 1. The check mark (32 px, shown 12), the toast icons (32 px, shown 16) and the spinner ring (mip levels, see [spinner.md](spinner.md)) draw their own.
- The cache holds strong handles. A custom stepper icon is never touched.

## Edge cases

- Without `Assets<Image>` it returns `Handle::default()` and caches nothing, so a widget made before the assets exist needs inserting again.
- An image the app removed from `Assets<Image>` is generated again.

## Tests

- `many_widgets_share_one_image_per_generated_glyph`, `a_custom_stepper_icon_is_kept_and_only_the_default_one_is_shared`, `an_app_without_image_assets_gets_default_handles_and_the_images_once_assets_exist`, `separate_apps_do_not_share_glyph_images`, `an_image_the_app_removed_is_generated_again`, `the_built_in_icons_are_drawn_at_twice_the_size_they_are_shown`, and in the module `a_glyph_has_smooth_edges_at_twice_its_size`.
