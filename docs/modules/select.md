# `select.rs`

The selection model: `Selection`, `SelectionValue`, items (`Item<T>`, `ItemOf`, `ItemsRef`), `ItemsChanged`, and the shared helpers that reconcile views with items.

Read this before changing `src/select.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [lists and selection](../design/lists-and-selection.md).

## Which items a selection holds

A selection holds only items of its source. When the items change (`ItemsChanged`), `repair_selections` visits the selections over that source (its own and those in its `ItemSelections`), once per change:

- A selected entity that is not among the items is dropped: despawned, moved with `ItemOf`, or never in it. Moving a selected item loses that selection.
- A `One` or `OneOrMore` left empty, pending included, takes the first item that is not an `ItemHeader(true)`. With headers only or no items it is pending until a later change brings an option.
- A header is never picked automatically. An item that becomes a header while selected stays selected, and flipping `ItemHeader` is no item change. An app can still select a header.

The initial pick and a replaced `ItemsRef` follow the same rules (`first_selectable`).

## Picks by the user

`SelectionPicked` is triggered by the crate-private `SelectionParam::pick`, which the widgets use
for a pick by pointer, finger or key; the public `update_selection` sends nothing. See
[the user's picks](../design/lists-and-selection.md#the-users-picks). Tests:
`tests/headless/selection_picked.rs`.

## Dangling references

A `Selection::Ref` resolves one hop. A missing target, itself or another `Ref` resolves to nothing, and lookups are silent. `report_dangling_refs` (`PostUpdate`) logs the `error!` once when such a reference is inserted and once when one that resolved stops doing so (target despawned, its `Selection` removed or made a `Ref`); again only after a new insert or after it resolved in between. It does nothing in a frame without a changed or removed `Selection`. The count is per reference: a `Combo` over a shared selection also has its popup list's `Ref`.

## Behavior

- `Selection` is `Value` or `Ref`; `SelectionValue` is `One`, `ZeroOrOne`, `OneOrMore` or `ZeroOrMore`. Methods that change it return `None` when refused or a no-op. `Selection::builder()` builds one.
- Items: `Item<T>` with `ItemOf` / `ItemValues`, or `ItemsRef` to share another entity's items. `SelectionParam` and `ItemParam` are the system params.
- A change through `SelectionParam` (`update_selection`, `update_selection_single`) is a command, but the same parameter remembers it until that command is applied, also over several runs of its system or observer. `get`, `get_with_ref`, `iter` and `single` return it and later updates build on it, also for a widget that shares the selection through `Selection::Ref`. Each call's return value still says whether that call changed something. Another system, or a second `SelectionParam` in the same system, sees the old value until the command is applied, so two observers that update one selection before a flush do not build on each other. A system that also changes a `Selection` with `Commands` directly does not update what the parameter remembers.
- Ownership: `Item<T>::data` is app-owned, edit it in place. `ItemOf` is Bevy's relationship input: insert it again to move an item. `ItemValues` has no mutable access. `ItemsRef` is immutable: replace it.
- A replaced `ItemsRef` (`refresh_selection_items`, from `Discard<ItemsRef>`; `Add<ItemsRef>` for a new one) drops foreign items, repairs `One` / `OneOrMore` as above and reinserts the selection, and the selections referring to it, so widgets look the source up anew.
- Order is significant for `OneOrMore` / `ZeroOrMore`: `iter()` is selection order, `trim_to_length` keeps the first, and `set_selection` with the same items in another order replaces the selection (the way to reorder; `BreadCrumbs` follows). Only the same items in the same order give `None`.

## Pending selections

`One(Entity::PLACEHOLDER)` and an empty `OneOrMore` (`is_pending`) have no selected items: `iter()` yields nothing, `len()` is 0, `single()` and `last()` are `None`, `is_selected(PLACEHOLDER)` is false. So widgets need no checks. It keeps its cardinality, is repaired through `ItemsChanged` without polling, and the update methods never make an initialized selection pending again.

## For widgets

- `StructureChanges::<Widget, T>::affected()` names the widgets to look at this frame, so one source's change does not make every widget compare items. Used by `List`, `ColorPalette`, `SegmentedControl`, `TabBar`, `FilterChips`, `Gallery`, `Toolbar`.
  - Named: a changed widget; a changed or removed `Selection` or `ItemValues`, `Item<T>` or `ItemOf` change on its root selection (one `Ref` hop) or items entity; an `Item<T>` removed from an item of its source; a replaced `ItemsRef`; a dangling `Selection::Ref` after any `Selection` was removed.
  - `T` is `NoData` for views that ignore item data, so their idle frames scan no items.
- `Item<T>` has a summary tick. `ChangedItems<T>` yields the items added or edited since the system last ran and skips each unchanged table, so an idle frame looks at no item. Never filter on `Changed<Item<T>>` or `Added<Item<T>>`, which walk every item. An edit still makes each reader walk the edited item's table.
- `ChangedRows<C>` is the same for any component with a summary tick (`ItemNote`, `ItemIcon`, `ColorName`, `Badge`); `ChangedItems` is built on it. Read these through it, not with a `Changed` or `Added` filter in a system that runs every frame.
- `Selection::is_changed` / `SelectionParam::is_changed` are the one test of whether a widget's own or referenced selection changed.
- `SelectionParam::get_items` gives a source's items, empty for a source with no `ItemValues` (`get_item_values` is `None`); `sources_of` gives a widget's selection and items entities, `None` if `ItemsRef` points at a gone entity.
- `ItemsChanged { items }` is one `Arc<[Entity]>` snapshot shared by all observers. `items_change` also triggers it, empty, for a live entity that loses its last item; not for a despawned source.
- Reconcile instead of rebuilding: `plan_views(existing, wanted)` gives a `ViewPlan` (reusable entity per slot, and stale ones; the first view per key is kept), used by `FilterChips`, `Toolbar`, `Gallery`. `items_in_order` puts views in item order with other children kept, used by `TabBar`, `SegmentedControl` and `order_item_views` (`List`, `ColorPalette`). `order_views` returns the new child order or `None`, used by `FilterChips`, `Toolbar` and `order_item_views`.

## Edge cases

- A source that is empty, replaced with an empty one, or despawned clears the views and the active row; its first item, or a new resolving `Selection`, brings them back. A despawned source takes the `ItemsRef` holders with it, leaving a `Selection::Ref` dangling.
- A `Selection` without any item source, and one with both `ItemsRef` and `ItemValues`, log an `error!`.

## Tests and benchmarks

- Unit tests of `SelectionValue` in `select.rs`.
- Several updates before a flush: `two_updates_in_one_run_*`, `an_observer_that_runs_again_before_a_flush_*`, `queued_selections_*`, `a_selection_param_says_its_name_when_debugged` in `tests/headless/select.rs`.
- Change detection: `a_change_to_one_chips_source_leaves_independent_chips_alone`, `chips_sharing_a_selection_or_items_are_all_rebuilt_by_a_change_to_the_source`, `replacing_the_items_ref_moves_the_chips_to_the_new_source_and_removals_are_seen`, `a_pending_selection_is_repaired_when_its_items_arrive_and_the_chips_follow`, `replacing_items_ref_refreshes_the_selection_and_the_widget`, `switching_to_a_source_without_items_clears_the_views_and_follows_its_first_item`.
- Snapshots: `every_observer_of_one_change_shares_one_snapshot_of_the_items`, `a_snapshot_is_not_changed_by_a_later_mutation_of_the_items`.
- Per widget: `a_list_over_items_that_are_gone_shows_nothing_and_recovers` and its siblings, `*_is_cleared_when_the_source_behind_its_selection_is_despawned`, `bread_crumbs_follow_a_reordered_selection_and_trim_from_the_new_order`.
- Workloads `items-shared-adding`, `filter-chips-one-changing`.
