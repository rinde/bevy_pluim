# `badge.rs`

`Badge`: a count or warning pill in the corner of a button.

Read this before changing `src/badge.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Badge { text, tone }` (`BadgeTone::Neutral` or `Warning`; `Badge::count(n)`): a pill 16 px high (min width 16, 4 px side padding, 10 px semibold text) in the top-right corner of its host.
- Height, min width and radius are `Val::Rem`, so the pill grows with its text when `RemSize` grows; in pixels it would clip the count.
- The host is an `IconButton` or an `Item<Tool>` of a `Toolbar`; `mirror_item_badges` copies an item's badge onto its button. The overlay is an absolute, pointer-ignoring child.
- Colors: `Neutral` is `pill_background` / `pill_text`; `Warning` is `warning_text` as fill with `warning_background` text.
- Immutable: insert a new `Badge` to change it. The host's `BadgeRef` is the widget's own read-only record of the badge node (`entity()`).
- Accessibility: the badge node is not in the tree. Its text is the `description` of the host's `AccessibilityNode`, and takes the place of a `Tooltip`'s.
- A theme change writes the label's `TextFont` only when it differs.

## Edge cases

- Removing the badge, or giving it empty text, hides the overlay and clears the description the badge set; any other stays. A nonempty text brings it back.
- Change-driven: `mirror_item_badges` and `sync_badges` look only at hosts whose `Badge` changed or was removed, new nodes, changed `AccessibilityNode`s (Bevy rewrites them) and the buttons of a changed or new `Item<Tool>` or `ToolbarButton`. A `Theme` change looks at all; a quiet frame does nothing.

## Tests and benchmarks

- `a_badge_follows_its_item_to_the_buttons_made_when_the_toolbar_style_changes`, `a_theme_change_recolors_a_badge_that_did_not_change`, `restyling_text_widgets_*`.
- Workloads `badges-idle` and `badges-changing`.
