# Popups

How combo popups and popovers take focus, open and close, and where popups are placed.

When the behavior described here changes, update this file in the same PR.

## A combo's popup takes the keyboard focus while it is open

Opening a `Combo` or a
`ColorPaletteCombo` (the hook of `ComboState`, the one open/closed state of all combos) sets
`InputFocus` to the popup's list (the palette, for the palette combo) with
`FocusCause::Navigated`, so the `ListBox` arrows and Enter / Space work on it; closing
it, however it was closed, moves the focus back to the button if it was still on the
list. The observers sit on that list or the popup around it, not on the combo, because a palette
combo's popup is a child of its root: `FocusedInput<KeyboardInput>` closes the combo on Escape, and
on a first press of Enter / Space (not a key repeat) for a selection of one item at most (the `ListBox` picks the active
row, or leaves a selected one, and the popup is done; a selection of many stays open),
and `FocusLost` closes it when the focus leaves the list (Tab away, Shift+Tab to
the combo's own button, a click on something else; a palette combo's `ColorPaletteDefault` entry is part of the popup, so moving
between it and the palette is not leaving). A press on the button or
in the popup can also take the focus off the list, but that is not leaving: a press held on the
button, or the pointer (any pointer, a finger too, in the hover map: `PopupPointers::over`) being
on the popup while the focus is cleared or moved into the popup, makes the observer ignore it. It
puts the focus back on the list when a click in the popup cleared it, and when a press on the
button cleared it or took it to the button: a press that slides off toggles nothing, and Escape
must still reach the open popup. A press in the popup can also give the focus to a focusable
ancestor, such as a list row around the combo; that keeps it open only while `InputFocusVisible`
is false, as a press leaves it, since Tab can wrap to the same ancestor. A focus moved anywhere
else, as by Tab, closes the popup wherever the pointer rests. A focusable control of the app's own
in an item view is part of the popup: Tab from the list or search box reaches it, moving between
it and anything else in the popup keeps the popup open and moving out closes it (each combo
observes `FocusLost` on its popup, which every focus loss inside bubbles to). On a close by losing
the focus the focus goes back to the button only if nothing took it; any other close takes it back
to the button from anything in the popup.
`ComboState` stays the one source of truth. The
`combo_keyboard_*`, `color_palette_combo_keyboard_*` and `*_from_a_row_control_closes` files
cover it.

An Escape that closes a popup stops there (`popup::close_on_key`, `popup::close_on_escape` and
the `FilterCombo` search box), so it does not also close a `Modal` around the combo.

## Combo buttons open on `Activate` and say whether the popup is open

The
`ComboButton` and the `ColorPushButton` of a `ColorPaletteCombo` are `Button`s;
the combo toggles its `ComboState` on their
`Activate`, so on release and on Enter / Space for a focused button, and a
press alone opens nothing. The button's colors follow its state, not pointer
events: one function (`popup::button_look`) highlights it while the popup is
open or the button is `Hovered` or `Pressed`, and rests it when it is
`InteractionDisabled`; it is applied in `Last`, so a theme change or another
restyle never leaves a stale look. The outside-click systems read the primary-button presses and releases of `PointerInput`
(a mouse click or a tap) and the hover map of the pointer concerned
(`PopupPointers`), not `Activate` or `Hovered`, which follows the mouse only. A popup closes
only if the press and the release were both outside it and its button, so a drag that starts
in a popup (selecting text in a search box, a scroll thumb) and ends outside leaves it open,
and a click on the button never closes what the same click opens. The whole popup counts as
inside, its scroll bar too, so a click on a header row or its padding leaves it open. A popup
closes on a pick by itself, not through the outside click, for a selection of one item at
most (`One`, `ZeroOrOne`), whether or not the pick changed the selection (the selected item
of a `One` combo, a deselecting click of a `ZeroOrOne` one): a `Combo` and a `FilterCombo`
on the `ValueChange` or `ReselectListRow` of their list, a palette combo through a global
observer of `MouseEvent`s on a `MouseKind::Click` (a press and a release on the same
swatch) on a swatch of its `ColorPalette`. A selection of many keeps the popup open, on a
click and on Enter / Space (`color_palette_combo_many_stays_open.ron`). The
state is also `expanded` on the button's `AccessibilityNode`, set
where `ComboState` is inserted (its hook); the button is a
`Role::ComboBox` whose value is the selection and which `controls` the popup's list
(palette), set by each combo's `sync_accessibility` in `AccessibilitySync`. Scenarios
check `ComboState`, and `App(Accessible(..))` reads the node's role, value
and `Expanded` / `Collapsed`; `controls` is checked headless. The popup is still the
home-made `Float`, not `bevy_ui_widgets`' `MenuButton` / popover: that would
change positioning, z-index and outside-click behavior, so it is a ticket of
its own if wanted.

## A list popup is at least as wide as its button

The popup of a `Combo` and a `FilterCombo` takes the button's width as its `min_width`, so short
options do not leave a narrow strip under a wide button and each row takes the pointer over the
whole width; a longer option still widens it. `place` sets it on every placement, so it follows a
button that changes while open, a frame later. The window clamp counts that width before layout has
applied it, so a popup at the right edge does not leave the window in the frame its button widens.
A palette popup keeps the width of its swatches, and a `Popover` the width of its contents.

## An ancestor scrolling closes a combo's popup; a resize does not

`Combo`, `FilterCombo` and `ColorPaletteCombo` share one policy. When the `ScrollPosition` of
an ancestor of the combo changes, the popup closes (`popup.rs`'s `close_on_ancestor_scroll`, run after
the wheel and fling systems). Scrolling inside the popup does not: the popup is a descendant.
A node's `ScrollPosition` on the frame it is added is no scroll. On anything else that moves the button, such as a window resize, the popup stays open and is
placed again under the button before the next layout (`popup.rs`'s `follow_open_popups`). Scenarios: `panel_scroll_closes_combo.ron`,
`filter_combo_scroll_closes.ron` and `color_palette_combo_scroll_closes.ron`.

## A `Popover` shares the combos' controller

A [`Popover`](../modules/popover.md) is a popup whose contents and opening belong to the app. It
puts the same crate-private `PopupParts` as a combo on itself (its `button` is the anchor; its
`popup`, `focus` and `list` are the popover), so placement, the outside press, ancestor scroll,
hiding, Escape and focus loss are the systems above, reading `ComboState` or `PopoverState`.
Where it differs:

- "Its own" focus is the popover and everything in it, not one list, so a combo, a text field or
  another popover inside does not close it. A combo popup inside is a descendant; a popover
  opened from a popover also counts as inside it when its anchor is
  ([below](#a-popover-is-part-of-what-holds-its-anchor)).
- Focus lost to nothing is not leaving, since a text field and a stepper editor clear it on Enter
  and Escape: `refocus_popovers` (`Last`, after the stepper has restored its own button) gives it
  to the innermost such popover. A press outside is still closed by `close_on_outside_click`.
- Closing returns the focus to where it was, not to the anchor, as a `Modal` does (the two share
  `FocusReturn`), and a focus that moved elsewhere stays there.
- It also closes when its anchor is despawned.
- A release in the frame it opened is not an outside press, since the control that opens it
  need not be the anchor.
- A combo popup inside has the higher `GlobalZIndex` (`z_above`, below).

## A popover is part of what holds its anchor

A popover spawned under the UI root for a node in a combo popup or popover, as a context menu on
a row is, is no descendant of it. `popup.rs`'s `Beside` keeps the node it last opened beside, and
`PopupPointers` follows it as well as `ChildOf`: a press in the popover is no press outside the
popup, and the focus moving into it is not leaving. `Beside` stays after closing, since a press
on a menu entry closes the popover before the outside press is read. Tab out of such a popover
closes it and each combo popup and popover holding its anchor that the focus did not move into.

## A `Menu` is contents of a popover

A [`Menu`](../modules/menu.md) is not a popup of its own: opening, placement, scrolling and closing
are the popover's. The popover takes the focus when it opens; `sync_state` marks it `JustOpened`,
and once it shows, `focus_opened_menus` moves the focus on to the menu's first enabled entry. Only
then, so that Shift+Tab can still reach the popover and leave it. It waits for the popover to show,
since a roving group moves the focus off a hidden item.

## A context menu is a popover opened at a point

A [`ContextMenu`](../modules/context_menu.md) opens the popover around its menu with `AtPoint` on
it: `PopupPlacement::place` then puts it at the point with `fit_at_point`, not beside an anchor.
While open, its `PopupParts::button` is the node with the `ContextMenu`, so scrolling around that
node, hiding it and despawning it close the menu, but a press on it counts as outside (it is no
button that toggles) and the anchor's accessibility node is left alone. Closing restores the
popover's own anchor.

## A popup draws above the `Float` around its widget

Bevy stacks every node with a `GlobalZIndex` by that value alone: nesting does not order equal
ones, so a popup of 1000 inside an app's `Float` of 1000 could draw under it. A combo popup and
a popover, as they open, and a tooltip popup, as it spawns, take their own z (1000, 950, 1150) or
one more than the highest `GlobalZIndex` among their ancestors (`float.rs`'s `z_above`), for a
popover also among its anchor and the anchor's ancestors. A z the app changes while the popup is
open counts from the next opening.

## Hiding a combo closes its popup

A popup is a `FixedNode`, which lays out against the viewport and so ignores the
`Display::None` of its parents, and its `Visibility::Visible` overrides a hidden ancestor.
So `popup.rs`'s `close_hidden_popups` closes an open combo that is hidden itself or through
any ancestor (a `Stack` page, a closed `Modal`, any panel), taking its candidates from
`HiddenDirty` instead of looking at every combo. The focus is cleared if it was in the popup,
since the button it would return to is hidden too; inside a `Modal` that is still open it
then goes to the dialog. Showing the panel again opens nothing. A combo opened from code while
it is already hidden is in no later change, so the system also checks the ones waiting to be
placed, and closes a hidden one before it shows.

## Popups are placed against the UI target of their widget, not the primary window (#669)

`float.rs`'s crate-private `UiViewport::size_of(node)` returns the logical size of the render
target the node is drawn to: Bevy's `ComputedUiRenderTargetInfo` (the camera's viewport in
physical pixels over its scale factor, `UiScale` included), so a camera with a restricted
viewport, a second window or an image target clamps against its own space. UI coordinates are
viewport-local, so no offset is added. Unusable data (no camera, an empty viewport, a scale that
is not positive and finite) falls back to the primary window's size (`target_size`), and with
neither the popup is left where it is. `Combo`, `FilterCombo`, `ColorPaletteCombo`, `Tooltip`
and `VirtualList`'s fallback height (no scroll area around it) all use it
(`a_combo_list_stays_inside_the_ui_target_of_its_button_and_falls_back_to_the_window`,
`a_tooltip_popup_stays_inside_a_restricted_viewport_not_the_primary_window`; the headless app has
no camera, so the tests set the target data by reflection).

## A `Float` stays in its window (investigation #506, not built)

Putting a popup in a
window of its own, so it can leave the application window, was looked at against Bevy 0.20
and not implemented. What the Bevy source says: a UI tree is drawn by the camera of its
root. `propagate_ui_target_cameras` (`bevy_ui` `update.rs`) reads `UiTargetCamera` (else the
`IsDefaultUiCamera` camera, else the highest-order camera of the primary window) from root
nodes only, and propagates the result, `ComputedUiTargetCamera` and the scale factor and
size in `ComputedUiRenderTargetInfo`, to every descendant; `UiTargetCamera` on a non-root
node "will have no effect". `FixedNode` only makes a node lay out against its camera's
viewport rather than its parent, it keeps the parent's camera. So a `Float` that is a
child of its widget (what every popup is today) is always in the widget's window, and a
popup in another window needs its own `Window`, a `Camera2d` with
`RenderTarget::Window(WindowRef::Entity(..))` and a root `Node` with that camera as
`UiTargetCamera`, a node that has no parent. `UiRoot` already leaves such a root alone
(a `UiTargetCamera` in the bundle means no `UiRoot`, as the tester's cursor overlay shows).
What that breaks, and why it is a design of its own rather than a change to `Float`:
- the popup is no longer a descendant of its widget, so the hover-map test (the outside-click
  systems of `Combo` and `ColorPaletteCombo` rely on "the popup is a descendant"),
  visibility inheritance, the
  `Within(..)` reach of the scenarios, the closing of the popup with its widget and event
  bubbling from the popup to the combo would all need an explicit link and cleanup;
- the popup window takes the OS focus from the application window, so `InputFocus`, the
  `FocusLost` that closes a combo and the keyboard hand-over of "A combo's popup takes the
  keyboard focus" change meaning; a tooltip must never take focus at all;
- every placement system (the combos' `popup.rs`, `Tooltip`,
  `VirtualList`'s window height, `float.rs`'s `keep_in_window_x` / `fit_vertically`) reads
  the UI target's logical size (`UiViewport`, see above), which a popup window would have to replace;
  a popup window needs screen coordinates (`Window::position` plus the widget's offset,
  the scale factor of whichever monitor it is on) and a reflow of the window when the popup
  resizes;
- Wayland does not let a client place a toplevel window, so the feature cannot be
  uniform across platforms, and web/mobile targets have one window only; the in-window
  `Float` must stay as the fallback;
- the headless tester has no real windows, so the scenario files, which pass at scale
  factors 1 and 2, `[text 1.5x]` and under shuffled schedules, could not cover it without
  extra support in the tester.
If wanted, a first step is an opt-in `PopupWindow` mode on `Tooltip` and `Combo`, with the
in-window `Float` as default and fallback; it is tracked as a follow-up ticket, not here.
