# `tailwind.rs`

The 242 Tailwind colors and `color_name`, for color pickers and accessible names.

Read this before changing `src/tailwind.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `COLORS`: all 242 Tailwind colors as `TailwindColor { class, variant, color }`, ordered by class slate to rose, shades 50 to 950 (so `Nth(60, ..)` is red-500).
- `color_name(color)`: the Tailwind name, else hex. It is the accessible name of color buttons and of swatches whose item has no `ColorName`, and what `WidgetsCheck::Selected` uses for those.
- The theme uses `bevy::color::palettes::tailwind` directly, not this module.

## Edge cases

- `zinc-50` and `neutral-50` are the same color; `color_name` says `zinc-50`.

## Tests

- Unit tests in the module.
