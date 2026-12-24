# `toolbar.rs`

`Toolbar`: a row of tool buttons over `Item<Tool>`, filled or underlined.

Read this before changing `src/toolbar.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [keyboard focus and navigation](../design/keyboard-focus.md), [lists and selection](../design/lists-and-selection.md).

## Behavior

- `Toolbar { style }` over a `Selection` (own or `Selection::Ref`) of `Item<Tool>` (`Tool { icon, label, group, key_hint, tone }`): a row of `ToolbarButton`s with a `Divider` between tools of different `group`.
- One tab stop; left, right, Home and End move the focus only (`RovingGroup`).
- `Activate` picks with `toggle_selected`: a `One` toolbar keeps its tool, a `ZeroOrOne` clears on the active one.
- `ToolbarStyle::Filled`: 66 x 60 px, label under a 22 px icon, active filled with `accent`. `Underlined`: 44 px icon-only, active `accent_subtle` with a bar, and a `Tooltip` with the label.
- Tones: `Danger` turns icon and label `danger_hover_text` when hovered and fills the active button with `danger`; `Warning` shows `WarningText` on `warning_background` when hovered or active.
- `ToolbarLabels::{Shown (default), Hidden}` (immutable) hides the labels of a `Filled` toolbar (56 x 52 px), without respawning.
- `Tool::with_key_hint("1")` draws a small hint in the top-right corner; the app binds the key.
- `ToolbarButtonRefs` is a read-only record: `icon()`, `hint()`, `style()`, and `label()` (`Filled` only) or `bar()` (`Underlined` only).
- `InteractionDisabled` goes on the widget: it is passed on to every button, also one added later, so no click, tap or key picks and there is no tab stop. An entry can also be disabled by itself, and stays so ([disabled widgets](../design/keyboard-focus.md#disabled-widgets)).
- Touch: a tap picks, a finger that slides off picks nothing, no hover look stays, and the roving stop follows the tap.
- Accessibility: `Role::Toolbar` of `Role::Button`s labeled with the tool's label, `toggled` while active.
- It owns these fields of its `Node`, also when the app brings the `Node`: `align_items` and `column_gap`. A value the app gave one at spawn is kept; every other field is the app's.
- Look when disabled (see [disabled](disabled.md#look)): a disabled button has its icon, label and key hint in `text_disabled` and no hover look; the active one keeps its background and bar.
- A tool the user picks or lets go triggers [`SelectionPicked`](../design/lists-and-selection.md#the-users-picks).

## Edge cases

- Changed items or groups reconcile buttons and dividers by key (`plan_views`): kept buttons keep entity and focus. A changed `Tool` updates in place. A style change respawns the buttons.
- `sync_buttons` looks only at affected widgets; `update_buttons` and `sync_tooltips` visit the buttons every frame.
- The widget removes only tooltips it added (`OwnedTooltip`). An app tooltip with exactly the tool's label cannot be told apart.

## Tests and benchmarks

- `a_structural_change_to_a_toolbar_keeps_its_buttons_and_regroups_the_dividers`, `a_toolbar_does_not_look_at_its_buttons_in_a_frame_without_a_change`, `toolbar_buttons_always_have_the_children_of_their_toolbars_style`, `a_toolbar_clears_and_refills_as_its_source_is_replaced_emptied_and_restored`.
- `toolbar_touch.ron`.
- Workloads `toolbar-editing`, `item-extras-idle`, `item-bare-idle`.
