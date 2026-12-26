# `menu.rs`

`Menu`: a list of actions in a popover, one entry per `Item<MenuEntry>`.

Read this before changing `src/menu.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [popups](../design/popups.md#a-menu-is-contents-of-a-popover), [keyboard focus](../design/keyboard-focus.md#composite-widgets-are-one-tab-stop-with-arrow-keys), [lists and selection](../design/lists-and-selection.md).

## Behavior

- A `Menu` is a child of a [`Popover`](popover.md) anchored to any button of the app, which the app opens and closes:

  ```rust,ignore
  commands.spawn((
      Popover::new(more).with_name("Line 1"),
      PopoverState::Closed,
      ChildOf(ui_root),
      children![(Menu, Selection::builder().zero_or_one().build_with_items(entries))],
  ));
  ```

- A [`ContextMenu`](context_menu.md) opens a menu on a secondary click, a long press or the menu key instead.
- The items come from its `Selection` (own or `Selection::Ref`, of any kind), as in the other widgets. The menu never changes it and draws nothing as selected.
- `MenuEntry { label, icon, shortcut, tone, disabled, group }`. A `Divider` separates neighboring entries of different `group`. The shortcut is text only; the app binds the keys.
- `Activate` on an entry (click, tap, Enter, Space) closes the popover, then triggers `MenuActivated { entity, item }` on the menu, then `PopoverClosed`. So the focus is back where it was when the app acts, and an app that despawns the popover on `PopoverClosed` still hears the choice.
- Opening the popover focuses the first enabled entry, each time, and scrolls it into view.
- Up and down move between the enabled entries and wrap, Home and End go to the ends (`RovingGroup::menu`). One tab stop: Tab leaves the popover, which closes it. Escape is the popover's.
- A menu higher than the window scrolls in its popover, and the entry that the keys move to is scrolled into view.
- A disabled entry (`MenuEntry::disabled`, `InteractionDisabled` on the entry, or on the whole `Menu`) is skipped by the keys and cannot be chosen.
- Touch: a tap chooses; a pan scrolls and chooses nothing.
- It owns these fields of its `Node`, also when the app brings the `Node`: `row_gap`, `min_width` and `flex_shrink`. It is always a column. A value the app gave one at spawn is kept; every other field is the app's.

## Look and accessibility

- A column at least 180 px wide: icon, label, shortcut (`text_secondary`). If any entry has an icon, the others keep its room.
- Hovered or pressed: `hovered_item`. A pointer that arrives on a held entry leaves it pressed, as does another pointer leaving it while the holder is on it; once the holder has slid off, it looks at rest, also after a restyle, and an arriving pointer only hovers it. `Tone::Danger` and `Tone::Warning` write label and icon in `warning_text` (`danger_hover_text` has too little contrast on `hovered_item`); `Warning` hovers on `warning_background`. Disabled: `text_disabled`, no hover look.
- `Role::Menu`, named after its popover unless it has an `AccessibleLabel`. Entries are `Role::MenuItem` with the label, the disabled state and the keyboard shortcut.

## Edge cases

- Changed items or groups reconcile entries and dividers by key (`plan_views`): kept entries keep their entity and focus. An edited `MenuEntry` updates in place.
- A `Menu` outside a popover still triggers `MenuActivated`.
- Submenus, check marks, type-ahead and menu bars are not built.

## Tests

- `tests/headless/menu.rs`: roles, choosing, disabled entries, edits, theme.
- `WidgetsSetup::Menu` and `tests/ron/menu_*.ron`: pointer, keyboard, finger (`menu_touch.ron`), a tall menu.
