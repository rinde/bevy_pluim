# `breadcrumbs.rs`

`BreadCrumbs`: a trail of `Link`s for a `OneOrMore` selection; a click trims the selection.

Read this before changing `src/breadcrumbs.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [lists and selection](../design/lists-and-selection.md), [pointer, touch and buttons](../design/pointer-and-buttons.md).

## Behavior

- A trail of `Link`s for a `OneOrMore` selection, own or `Selection::Ref`; clicking a crumb trims the selection to that crumb's position. `BreadCrumb` marks a crumb.
- The last crumb is the current one, a `Link` with `InteractionDisabled`; a crumb that stops being last is built again without it.
- The trail is built whichever of `BreadCrumbs` and the `Selection` is inserted first, and adding `BreadCrumbs` again rebuilds it in full.
- A changed selection keeps the leading crumbs that still match. Adding, editing or removing the `Item<String>` of a selected item rebuilds the trail in full, so labels and click positions stay current.
- A crumb that trims the trail triggers [`SelectionPicked`](../design/lists-and-selection.md#the-users-picks).

## Edge cases

- A selected item without an `Item<String>` gets no crumb.

## Tests

- `bread_crumbs_are_built_when_added_after_their_selection`, `bread_crumbs_follow_item_text_changes_and_trim_to_the_current_position`.
