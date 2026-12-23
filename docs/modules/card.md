# `card.rs`

`Card`: themed background, border, radius and shadow; the smallest theming example.

Read this before changing `src/card.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Card`: themed background, border, `panel_radius` and large shadow on a node.
- The border color of a card that is a `Toast` is left to `toast.rs`, whose tone colors it.
- Accessibility: a `Role::Group` without a label.

## Edge cases

- A `ScrollArea` at its bottom edge needs `ClearOfCorners` to stay clear of the rounded corners ([scroll area](scroll_area.md)).

## Tests

- `themed_card_accessible_group.ron`.
