# `popup.rs`

Crate-private controller of the combo popups and the popover: open state, placement, button look, closing and open/close side effects.

Read this before changing `src/popup.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [popups](../design/popups.md).

## Behavior

`PopupPlugin` runs it for `Combo`, `FilterCombo`, `ColorPaletteCombo` and [`Popover`](popover.md). The notes below are about the combos where they name `ComboState` or a button's look; a popover has `PopoverState` and is closed through `popover::dismiss`. `FocusReturn`, where the focus goes on closing, is shared by popovers and modals. Each puts `PopupParts` on its root: `PopupKind`, `button`, `popup` (the placed `Float`), `focus` (a tab stop only while open), `footer` (an optional second focusable control, the palette combo's default entry; focus moving between it and `focus` keeps the popup open) and `list` (its scroll bar counts as part of the popup). For a `Combo` the last three are one entity; for a `FilterCombo` they are card, search input and list; for a palette combo they are the float and, twice, the palette.

- **State:** `ComboState` (`Open` / `Closed`), also `combo::ComboState` and `ColorPaletteComboState`. Its `on_insert` hook shows or hides the popup, moves `InputFocus` in or back to the button and sets `expanded`. Widgets observe `Insert<ComboState>` for the rest.
- **Placement:** `follow_open_popups` (`PostUpdate`, before layout), on `float.rs`'s `keep_in_window_x` and `fit_vertically`, under or above the button. A popover with `AtPoint` (a [context menu](context_menu.md)) is put at that point by `fit_at_point` instead; its `button` is then the node it was opened on, until closing restores the anchor and removes `AtPoint`. A palette popup is centered, 3 px from the button, at most 250 px high, and scrolls; a list popup is left-aligned, at least as wide as the button, and scrolls; a filter popup is the same but leaves scrolling to its list.
- **Side:** chosen from the popup's whole height, not the one the last `max_height` left: the laid-out height plus what is scrolled out of sight: for a list, how far its last shown row, borders included, runs past it (not `content_size`, which omits the borders and counts the scroll bar); for a palette, how much the swatches exceed their `ScrollContents`, the whole being at most 250 px. So a popup capped in a small window moves above its button once it fits there, open or reopened.
- **Lazy popups:** a `Combo` and a `ColorPaletteCombo` build their rows or swatches only while open (`FilterCombo` keeps its rows). Opening wakes them (`list::wake`, `color_palette::wake`), hides the popup and sets `PopupPhase::Placing`; `follow_open_popups` skips it. `place_opened_popups` (`PostUpdate`, after layout and visibility propagation, so the old layout is never drawn) places it, scrolls a list popup to its active row (else its first selected one) and shows it, so it appears one frame after the click. A list popup is then `Revealing`: `reveal_placed_popups` scrolls it once more before the next layout, for a key pressed while the list was not yet capped. Closing sets `PopupPhase::Sleeping`, and `sleep_closed_popups` despawns the views in `Last`, after the `ListBox` has handled the pick that closed it. Sleeping a list also clears its `ActiveDescendant`.
- **Button look:** `button_look` (pure; open, hovered, pressed, disabled), applied by `style_buttons` in `Last`, writing only on a difference. A disabled palette button also has a `text_disabled` border.
- **Disabled:** an app puts `InteractionDisabled` on the combo. `sync_disabled` passes it on to the button (so no click, tap or key opens it, it is no tab stop, and it has the disabled look), drops its `Pressed` and closes an open popup. The private `DisabledByCombo` marks what the combo put there, so enabling removes only that and an app's own on the button stays.
- **Accessibility:** `sync_combo_box` (`Role::ComboBox`, value, `controls`, label), for the button of all three combos. The crate-private `ComboPartOf` names the combo of its button, and `ValueChanges` finds the combos (of all three kinds) whose selection or a selected item changed or went.
- **Names:** an app names a combo with Bevy's `AccessibleLabel` on the combo entity, not on its button, where the library clears it. `ComboNames` finds the named, renamed and unnamed combos. `AccessibleLabel` requires an `AccessibilityNode` on the combo, which would read the name twice, so `remove_root_nodes` (`PostUpdate`, before `UiSystems::PostLayout`, so Bevy never places the button relative to it) removes that node while its role is `Unknown`; a node the app gave a role stays.

## Closing

- `close_on_outside_click`: neither press nor release on the button or popup, unless the finger panned or a long press claimed it. With `AtPoint` the `button` does not count.
- `close_on_ancestor_scroll`.
- `close_hidden_popups` (`PostUpdate`, over `focus.rs`'s `HiddenDirty`, before the focus events so that `close_on_focus_lost` sees fresh visibility): an open combo that was just hidden, by `Display::None` or `Visibility::Hidden` on itself or an ancestor, closes. A focus in its popup is cleared, not sent to the hidden button. `hide_at_once` hides the popup in the same frame, as visibility has already propagated. It does not reopen when shown again. A combo opened while already hidden is not caught. A popover is checked by its anchor and parent, on opening too, and also closes when its anchor is gone.
- `close_on_key` on the focus target: Escape, which it stops there so a `Modal` around the combo stays open, and Enter / Space unless the selection allows many. `FilterCombo` handles its own keys, since Enter picks there.
- `close_on_focus_lost` on the focus target (and footer): closes when focus leaves the popup, to its own button too (Shift+Tab), but not on a press held on the button or a click in the popup. A press on the button that takes the focus from the popup gives it back, so Escape still closes a popup that a press slid off (none of this for the `button` of an `AtPoint` popover). A resting pointer does not hold it open: with the pointer over the popup, it stays open only if the focus is cleared or moves into the popup, or a press (`InputFocusVisible` false) gives it to one of its ancestors. A hidden combo only closes; the focus is not moved. A popover does not close on focus lost to nothing: `refocus_popovers` (`Last`) focuses it.
- `toggle_on_activate` on the button.

## Edge cases

- `primary_releases` reads `PointerInput` messages (no observer). `PopupPointers` reads picking's `HoverMap`, with `PreviousHoverMap` for a finger whose pointer is gone on the release frame, so mouse and touch share one path.

## Tests

- Unit tests in `src/popup.rs`; `*combo_popup*wide*` and `*width_of_its_button*` in `tests/scenarios/combo.rs` (popup width); `disabling_a_combo_*`, `a_disabled_combo_*` and `an_interaction_disabled_*` in `tests/headless/combo.rs`; the combo tests and scenarios ([combo](combo.md), [filter_combo](filter_combo.md), [color_palette_combo](color_palette_combo.md)); the `*capped*` tests in `tests/scenarios/` (`combo.rs`, `filter_combo.rs`, `color_palette_combo.rs`); `combo_keyboard_tab_wraps_to_an_ancestor_closes.ron`.
