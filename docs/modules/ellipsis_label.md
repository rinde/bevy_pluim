# `ellipsis_label.rs`

`EllipsisLabel`: a `Label` on one line that ends in an ellipsis where it does not fit.

Read this before changing `src/ellipsis_label.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `EllipsisLabel::new(Label::regular("..."))`, styled as that [`Label`](label.md) variant and restyled with the theme. Immutable: insert a new value to change it.
- Text that fits is shown unchanged; otherwise the longest prefix of whole clusters (trailing spaces trimmed) that leaves room for "…", followed by "…". With no room for any, only "…", clipped.
- Where neither the label's font nor a fallback has "…" (Bevy's default font stops at U+007E), ".." takes its place.
- Line breaks show as spaces.
- It asks for the whole text's width and height. Its `flex_shrink` is very high, so in a row it gives up its width, down to nothing, before its siblings do. `max_width` is 100%, so a column that does not stretch it does not overflow.
- A container between the label and the node that limits the width needs `min_width: Val::ZERO`, as for any flex item.
- With an app's own `Node`, `flex_shrink`, `min_width`, `max_width` and `overflow.x` are set if left at their defaults.
- `EllipsisLabel::text` and the accessibility value (`Role::Label`) are always the whole text. It shows no tooltip of its own; an app adds `Tooltip` to the same entity.

## How it works

- Three `Text` children: `EllipsisLabelFull` (hidden, in flow: gives the size and is measured), `EllipsisLabelDots` (hidden "…..", measured: a missing glyph in the "…" picks "..") and `EllipsisLabelShown`. None has an accessibility node.
- `cut_ellipsis_labels` runs after `UiSystems::PostLayout`, only for a label whose `ComputedNode` or measured text changed, and cuts by the cluster advances of the full text's layout. The new text is laid out in the next frame, so a change shows one frame late.

## Tests

- `an_ellipsis_*` in `tests/scenarios/label.rs`; the cut itself in the module's unit tests.
- `tests/fonts/ellipsis.ttf` stands for an app's font with "…": blank glyphs for U+0020 to U+007E and U+2026.
