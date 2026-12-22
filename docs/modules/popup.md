# `popup.rs`

Crate-private controller of the combo popups: open state, placement, button look, closing and open/close side effects.

Read this before changing `src/popup.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [popups](../design/popups.md).

## Details

Crate-private; `PopupPlugin` runs it for `Combo`, `FilterCombo` and `ColorPaletteCombo`. Each widget puts `PopupParts` on its root next to the state: its `PopupKind`, its `button`, the `popup` (the `Float` that shows and is placed), the `focus` target (a tab stop only while open) and the `list` (its scroll bar counts as part of the popup). A `Combo`'s `popup`, `focus` and `list` are one entity, a `FilterCombo`'s are its card, search input and list, a palette combo's are its float and, twice, its palette.

- **State:** `ComboState` (`Open` / `Closed`), re-exported as `combo::ComboState` (and as the alias `ColorPaletteComboState`), with `combo` as its reflected type path. Its `on_insert` hook shows or hides the popup, moves `InputFocus` into it or back to the button, and sets `expanded`. Widgets add their own observers of `Insert<ComboState>` for the rest.
- **Placement:** `follow_open_popups` (`PostUpdate`, before layout) places every open popup with `PopupPlacement`, on `float.rs`'s `keep_in_window_x` and `fit_vertically`: under the button, or above it. A palette popup is centered 3 px from its button and scrolls; a list popup is aligned to the button's left edge and scrolls; a filter popup is aligned too, at least as wide as its button, and leaves scrolling to its list. A `PopupPhase::Placing` popup is skipped: its widget places it after layout. `PopupPhase` (`Placing` / `Sleeping`) is what a lazily built popup still has to do.
- **Button look:** `button_look` (pure, unit tested: from whether the combo is open and the button hovered, pressed or disabled) applied by `style_buttons` in `Last`, writing only on a difference. A disabled palette button shows it with a `text_disabled` border.
- **Closing:** `close_on_outside_click` (neither the press nor the release on the button or popup, unless the finger panned), `close_on_ancestor_scroll`, and the observers a widget attaches to its focus target: `close_on_key` (Escape, which it stops there so a `Modal` around the combo stays open, and Enter / Space unless the selection allows many; `FilterCombo` handles its own keys, as Enter picks there) and `close_on_focus_lost` (only the filter combo closes when the focus moves to its button). `toggle_on_activate` goes on the button.
- **Pointers:** `primary_releases` reads `PointerInput` messages (no observer), and `PopupPointers` reads picking's `HoverMap`, with `PreviousHoverMap` as the fallback for a finger whose pointer is gone on the release frame, so mouse and touch share one path.
- **Accessibility:** `sync_combo_box` (`Role::ComboBox`, value, `controls`, no label), called by the `sync_accessibility` of `Combo` and `ColorPaletteCombo`. `ComboPartOf` names the combo of a button, and `ValueChanges` finds the combos (of all three kinds) whose selection or a selected item changed or went.
