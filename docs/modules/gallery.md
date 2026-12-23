# `gallery.rs`

`Gallery`: picture cards, in titled groups or a flat grid, that pick one item or act.

Read this before changing `src/gallery.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [keyboard focus and navigation](../design/keyboard-focus.md), [lists and selection](../design/lists-and-selection.md).

## Behavior

- Picture cards over a `One` `Selection` (own or `Selection::Ref`) of `Item<GalleryCard>` (`GalleryCard { image, label, group, .. }`).
- Neighbors with the same `group` form a group: an overline `Label` over a row of 104 x 92 px `GalleryCardView`s (6 px gap), with a vertical `Divider` between groups.
- A card is a `Button` that picks on `Activate` (`toggle_selected`). The gallery is one tab stop with arrow keys through the cards as shown (a `RovingGroup`).
- Look: `card_surface`, 1 px `border`, control radius, a 72 x 30 `Icon` image over a wrapping 12 px semibold label. Hover is `hovered_item`; picked is a 2 px `selection_ring` border on `hovered_selected_item`.
- The gallery does not shrink: put it in a horizontal `ScrollArea` to scroll it.
- Editing a `GalleryCard` updates in place. Changing items or groups rebuilds dividers, headings and rows but re-parents the cards that stay, keeping entity, focus and hover.
- `InteractionDisabled` goes on the widget: it is passed on to every card, also one added later, so no click, tap or key picks and there is no tab stop. A gallery that acts then triggers no `GalleryActivated`. An entry can also be disabled by itself, and stays so ([disabled widgets](../design/keyboard-focus.md#disabled-widgets)).
- Touch: a tap picks, a finger that slides off picks nothing, no hover look stays, and the roving stop follows the tap.
- Accessibility: `Role::RadioGroup`; each card a `Role::RadioButton` labeled with its item's label, toggled while picked.
- It owns these fields of its `Node`, also when the app brings the `Node`: `align_items`, `column_gap` and `flex_shrink`. A value the app gave one at spawn is kept; every other field is the app's.
- Look when disabled (see [disabled](disabled.md#look)): a disabled card has `text_disabled` label, second line and image, its picture layers at 40% opacity, and no hover look; the picked card keeps its ring and fill.
- A card the user picks or lets go triggers [`SelectionPicked`](../design/lists-and-selection.md#the-users-picks); an acting gallery triggers only `GalleryActivated`.

## Layers, detail, grid and acting cards

- `with_layers`: each `GalleryLayer { image, tint }` (first at the bottom) fills the picture box in its own colors, or multiplied by `tint`. Layers replace the themed `image`; they live in `GalleryCardRefs::layers()`.
- `with_detail`: a secondary `Label` under the label (`GalleryCardRefs::detail()`), hidden without one.
- `GalleryLayout::Grid` (optional immutable component; `Grouped` without it): no headings or dividers, one `GalleryCards` CSS grid (`repeat(auto-fill, minmax(196px, 1fr))`, 8 px gaps), cards at column width with a 64 px picture box. The gallery needs a width, such as 100%.
- `GalleryActs` (optional immutable marker): activating a card triggers `GalleryActivated { entity, item }` and leaves the selection alone; no card looks picked; a hovered card has a 2 px `accent` ring; arrows only move the focus; roles are `Role::Group` and `Role::Button` without toggled.
- Changing layout or `GalleryActs` at run time updates the cards in place; the tab-in card of the group updates at its next change.
- Filtering is the owner's: change the items.

## Edge cases

- The gallery owns only what it spawns (`GalleryOwned`). App children of the gallery are kept: those present before the first build stay before the gallery's own, and a rebuild appends its groups after children added later.
- `sync_cards` looks only at the widgets `StructureChanges::affected` names.
- `update_cards` visits only a card that is new or whose `Hovered` changed, the cards of a gallery whose items, selection, `GalleryLayout` or `GalleryActs` changed, and every card on a `Theme` change. It writes a `Node` or `TextFont` only on a difference: a field borrowed from `Mut<Node>` marks it changed, so compare first.

## Tests and benchmarks

- `a_structural_change_to_a_gallery_keeps_the_cards_of_the_items_that_stay`, `a_gallery_keeps_children_of_the_app_through_the_first_build_and_rebuilds`, `a_resting_gallery_marks_no_node_changed`, `a_gallery_card_is_redrawn_for_its_own_changes_and_idle_frames_do_not_visit_it`, `a_card_with_layers_*`, `a_grid_gallery_*`, `activating_a_card_of_a_gallery_that_acts_*`, `a_gallery_clears_and_refills_as_its_source_is_replaced_emptied_and_restored`.
- `gallery_touch.ron`. The overview's Gallery page shows each variant.
- Workloads `gallery-editing`, `galleries-idle`.
