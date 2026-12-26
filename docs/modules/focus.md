# `focus.rs`

Crate-private keyboard focus: tab stops, roving groups, the focus ring, hidden-state tracking and the accessibility sync helpers.

Read this before changing `src/focus.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [keyboard focus and navigation](../design/keyboard-focus.md).

## Behavior

`FocusPlugin` is added by `WidgetsPlugin`. Design: [keyboard focus](../design/keyboard-focus.md).

- `clear_window_focus` (`PostStartup`, after Bevy's `set_initial_focus`) clears a focus that rests on the primary window, which is in no tab group, so the first Tab logs no warning. Any other focus set at startup stays.
- `TabStop` marker (requires `TabIndex`) and `sync_tab_index`; `SyncTabStops` is the set it and `sync_roving_groups` run in.
- `RovingItem` / `RovingGroup` (the `Vertical` keys are the menu's) and `sync_roving_groups` for [composite widgets](../design/keyboard-focus.md#composite-widgets-are-one-tab-stop-with-arrow-keys).
- A disabled `TabStop` or `RovingItem` has no `TabIndex`, and `AcquireFocus` stops at those, a disabled `RovingGroup` and a disabled `KeepsDisabledPress`, so a press on a disabled widget [leaves the focus](../design/keyboard-focus.md#a-press-leaves-the-focus-where-it-was).
- A press that reaches both a node and something inside it (a combo's button lets it through to the combo) does not let the outer node's `AcquireFocus` bubble on, so it cannot clear the focus or give it to a modal's panel. Only the hits of the pressing pointer count, and an `AcquireFocus` the app triggers itself is left alone.
  - Limitation: an outer node with a `TabIndex` of its own is still focused by Bevy's `acquire_focus_tab_index`, which observes the same entity and cannot be stopped from here, so it races the inner request. Give only one of the two a `TabIndex`.
- The focus ring: `draw_focus_ring`, in the set `DrawFocusRing` (`PostUpdate`, before layout). It touches only the entity that should have the ring and the one that had it.
- `scroll_to_tabbed_focus` (`PostUpdate`, after layout and the focus events): in a frame with a Tab press, triggers `ScrollIntoView` on the entity the ring goes to, leaving a `VirtualList` to `virtual_list.rs` ([scrolling](../design/scrolling.md#a-scroll-area-scrolls-what-the-keys-focus-into-view)).
- `AccessibilitySync` (`PostUpdate`, after `UiSystems::PostLayout`, where Bevy's `button_changed` sets `Role::Button`, and before `AccessibilitySystems::Update`): widgets set roles, toggled states and labels here so Bevy does not undo them. Helpers `sync_role`, `sync_toggled`, `sync_label`, `sync_value`, `clear_label`, `sync_controls`, `sync_labeled_by` write only on a difference; `node_id` maps an entity to its `accesskit::NodeId`.
- `FocusNodeOf` (a relationship, with `FocusNode` on the widget) marks the part that takes the focus in place of the widget: the button of the three combos, the input of a `TextField`. A [`Tooltip`](tooltip.md) on the widget describes it.
- Group labels: a container without its own title (`Card`, a toolbar or radio group) has none; `SettingRow` is labeled with its title; `Panel` is `labeled_by` its title `Label`. An app can insert Bevy's `AccessibleLabel`.

## Hidden-state tracking

`collect_hidden_changes` (`PostUpdate`, after visibility propagation) writes `HiddenDirty`, read by `sync_tab_index`, `sync_accessibility_hidden`, `sync_roving_groups` and `tab_bar.rs`'s `sync_tab_index` (each adds its own extras).

- It holds entities whose `InheritedVisibility` or parent changed, whose `Display::None` flipped, or that lost a `Node` or parent, each with its whole subtree, walked once.
- `is_hidden` is called only for those; no system walks all candidates per frame.

## Accessibility sync looks at what changed

The convention: [`sync_accessibility` systems look at what changed](../conventions.md#sync_accessibility-systems-look-at-what-changed).

## Tests and benchmarks

- `the_first_tab_of_an_app_with_a_window_focuses_a_widget_and_logs_no_warning` (`tests/logs.rs`), `a_focus_the_app_set_at_startup_is_kept`.
- `a_press_leaves_the_focus_to_what_the_same_pointer_hit_inside_the_node`, `a_press_is_not_held_back_by_another_pointer_resting_inside_the_node`, `a_focus_request_the_app_triggers_is_not_held_back_by_a_resting_pointer`.
- `overlapping_display_flips_and_a_reparent_in_one_frame_reach_every_consumer_of_a_deep_tree`, `filter_chips_leave_their_accessibility_nodes_alone_on_idle_frames_and_for_other_chips`.
- Workloads `deep-trees-*`, `roving-groups-*`, `segmented-controls-idle`, `galleries-idle`; numbers in [benchmarks](../benchmarks.md).
