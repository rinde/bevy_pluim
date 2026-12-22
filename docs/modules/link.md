# `link.rs`

`Link`: clickable text, a button with `Role::Link`.

Read this before changing `src/link.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [pointer, touch and buttons](../design/pointer-and-buttons.md).

## Behavior

- `Link::new(label)`: clickable text, a `Button` with `Role::Link` and a tab stop that triggers `Activate`. Insert a `Link` again to change the label.
- `InteractionDisabled` is its one disabled state: plain `text_primary`, ignores the pointer, skipped by Tab.

## Edge cases

- Hover and theme find the label by its private `LinkText` marker, not by position, so app children are kept and do not break restyling.

## Tests

- `a_link_with_an_app_child_before_its_text_still_themes_hovers_and_disables`, `link_disabled_is_skipped_by_tab.ron`.
