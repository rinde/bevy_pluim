# `stack.rs`

`Stack`: shows the one `StackItem` child that matches a selection, building children lazily.

Read this before changing `src/stack.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [lists and selection](../design/lists-and-selection.md).

## Behavior

- `Stack { selection_ref }` shows the one `StackItem` child for the selected item (the last of `selection`).
- A `StackItem` is a creator (`StackItem::new`, or `new_with_reference` with an id) or a reference to a creator by id (`new_reference`); read with `creator()` and `reference_id()`.
- Children are created lazily by the registered creator system (`StackChildCreator`), which gets a `StackChildSpawner` (`parent`, `creator_item`); `spawn` takes a bundle, `spawn_scene` a scene whose root is the child. Deselected children are hidden, not despawned.
- A child without a `Node` gets a default one (for a scene, once `Ready`), so a `Panel`'s width is kept.
- A scene child has no `Node` until its scene is applied; one deselected before that is marked (`HideWhenReady`) and hidden once `Ready`.
- A stack follows its selection, or, when that is a `Selection::Ref`, the one referred to (one hop).
- `Stack` is immutable: inserting a new one shows the new selection's child, keeps the former source's children hidden, and stops following the former source.

## Edge cases

- The children are cached per stack (`StackChildren`, keyed by creator item), so two stacks sharing a selection each build their own, and a despawned stack takes its cache along.
- A pending selection, or a selection entity without a selection, shows nothing.
- A reference to an id no item has logs an `error!` and hides the current child.

## Tests

- `two_stacks_sharing_a_selection_each_get_a_child_of_their_own`, `two_stacks_sharing_a_selection_each_build_their_own_scene_child`, `despawning_a_stack_leaves_the_other_one_and_a_recreated_stack_gets_new_children`, `a_stack_over_a_selection_ref_follows_the_selection_it_refers_to`, `replacing_a_live_stacks_selection_ref_shows_the_new_selection_and_ignores_the_old`, `a_selection_change_before_the_scene_is_applied_shows_only_the_selected_child`, `switching_back_before_either_scene_is_applied_shows_the_selected_child`, `a_selection_cleared_before_the_scene_is_applied_shows_no_child`.
