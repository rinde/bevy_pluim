# Pointer, touch and buttons

How pointer input reaches the widgets: the UI root, `MouseEvent`, touch, `Hovered` and the shared button.

When the behavior described here changes, update this file in the same PR.

## `UiRoot`

An observer on `OnAdd, Node` inserts `UiRoot` on a node
without a parent and without a `UiTargetCamera`, so root nodes aimed at
another camera (a second window's UI, an overlay) are not the app's and are
left alone. The camera is read when the `Node` is added, so a
`UiTargetCamera` inserted later is not seen: spawn it in the same bundle. An
observer of `Insert, ChildOf` removes `UiRoot` again from a node parented
after its `Node` was added (a scene writes `ChildOf` last). An observer of
`Remove, ChildOf` marks a node that is detached later, since Bevy draws it as
a root, so the marker follows the hierarchy both ways. It queues the check
until the `ChildOf` is gone, which also skips a node that is being despawned;
a detached node's camera is read then. An observer of `Remove, Node` drops
`UiRoot` from an entity that lives on without its `Node`, the same way; one that
gets a `Node` again is marked again. The `Name` "UiRoot" and the `TabGroup` that came with the
marker go with it: a tab group directly inside the root's would make Bevy list
its controls twice and leave others out of Tab navigation. A `Name` or
`TabGroup` the app put on the node stays (so `remove_with_requires` is not
used), with one limit: exactly `Name::new("UiRoot")` or `TabGroup::new(0)`,
inserted after the node became a root, cannot be told apart from what
`UiRoot` brought and is removed too. A non-modal group of the app directly
under the root is
[not supported](keyboard-focus.md#tab-groups-of-the-app). An app should spawn
one root, at startup or later; none is not an error.
In `Last` of a frame in which a `UiRoot` was added, a system logs an `error!`
(it does not panic) if there is more than one, so a node attached in the frame
it became a root (spawned or detached) does not count. An app that detaches a
node to hide it gets that error; hide it in place instead (`Display::None`). Two
roots both get `UiRoot`, so a widget must not take `Single<.., With<UiRoot>>`;
a popup is a `Float` child of its widget instead, which needs no root at all.
The tester's cursor overlay spawns its roots with a `UiTargetCamera`, so they
get no `UiRoot` (`the_cursor_overlays_roots_get_no_ui_root` in
`tests/scenarios/plugin.rs`).

## Mouse events

Global observers (registered by `WidgetsPlugin`, not on
`UiRoot`) watch Bevy's flat pointer events `PointerOver`, `PointerPress`,
`PointerRelease`, `PointerClick`, `PointerDrag`, `PointerDragEnd`, `PointerOut` and `PointerCancel` (one generic
observer over the `PointerEvent` trait) and re-trigger each as a `MouseEvent`
on the original target, on the first hop of the event only. `MouseEvent` is
crate-private: it is how widgets inside this crate react to the pointer. They
are global because Bevy's `Button` calls `propagate(false)` on `PointerPress`,
`PointerRelease`, `PointerClick`, `PointerDragEnd` and `PointerCancel`: an
observer on `UiRoot` would never see those for a button. `PointerOver`,
`PointerDrag` and `PointerOut` are not stopped. `MouseKind` says what the pointer did:
`Over`, `Pressed(button)`, `Released(button)`, `Click(button)`, `Drag { button, distance }` and `DragEnd(button)`, plus `Out` and `Cancel(cause)`. A widget with `Pressed` keeps its pressed look for an `Over` unless every pointer pressing it has slid off (`Holders::shows_press`; the scroll thumb, held through its drag, always keeps it), and for an `Out` while another pointer presses it and is still on it (`MouseEvent::pressed_while`). Once the holder has slid off, an `Out` paints the rest look, since its lift may send the widget no event. A custom list row has parts that send their own `Out`, so for a finger's `Over` and `Out` it looks instead for a pointer still holding it (`Holders::any`). `Drag`'s `distance` is from where the press began (logical pixels), which the `NumericStepper` scrubs by.
`Click` is a press and a release on the same node, which `Released` cannot
say (it also ends a press that began elsewhere), and `Drag` is a move with a
button held, which widgets ignore but the `NumericStepper` (the scroll thumb's drag is the
`bevy_ui_widgets` `Scrollbar`'s). `DragEnd` ends a drag, also for a release off the node, which
sends it no `Released`; only item views act on it ([held rows](#held-rows-and-swatches)). The popups' outside-click handlers
read `PointerInput` releases and the hover map, not a `MouseEvent`, so a `Button` cannot
starve them, and a tap works as a click (#796).

Widgets observe `MouseEvent`, not the raw pointer events. The only other observers of those in
the library are guards that hold back a Bevy headless observer, so add no others:
`primary_press.rs` (other buttons, below), `list.rs` (nested, secondary, middle and panned
clicks), `tab_bar.rs` (panned clicks) and `focus.rs` (which pointer's press an `AcquireFocus`
comes from).

## Touch (#793, #795)

Every widget works with a finger. A pan on a scroll area or list scrolls it and picks nothing;
lifted while moving it flings, and a touch that stops a fling is no tap
([scrolling](scrolling.md)). A slider and a stepper scrub follow the first finger only. A popup
closes on a tap outside, and a tap on it does not reach what lies beneath. Each interactive
gallery group needs a touch scenario ([testing](../testing.md#writing-a-scenario)).

A finger is a `PointerId::Touch` pointer and sends every
`MouseKind` a mouse does, as `PointerButton::Primary`, and `MouseEvent::touch()`
says from the pointer that it was a finger. `MouseKind::Cancel` ends a press like a
release away from the node: no `Click`, no `Activate`. `CancelCause::System` is
picking's `PointerCancel` (sent to every hovered node, nothing follows it), or the library's for a press
whose end reached no node ([`primary_press.rs`](../modules/primary_press.md));
`CancelCause::Widget` is sent by `end_press` in `lib.rs` when a touch pan or a
long press takes a press over, with the finger still down. A finger does not
hover: **the hover look asks `MouseEvent::hovered()`**
(false for a touch `Over`, and for `Out` and `Cancel`), `pressed()` is true for a
primary `Pressed`, and the shared look functions (`background_for`, `item_background`,
`popup.rs`'s `button_look` for the combos, and the link, thumb and swatch handlers) use
them, never a per-widget `touch` test. A finger's event must not take away the hover look of a
mouse on the same node, so a pointer handler that paints from the event asks
`MouseEvent::hovered_over`, which for a finger reads the node's `Hovered` through `HoverLock`. What a finger *does* differently (a `Tooltip`'s
long press, a `RevealGroup`'s tap, a touch pan, a context menu's long press) reads
`touch()`. So a finger down shows the pressed look, and after
a lift, slide off or cancel no hover look of its own stays. Picking's `Hovered` follows
`PointerId::Mouse` only, so a system that reads it never sees a finger. A tap
activates once, a disabled button ignores it and a finger that slides off before
lifting activates nothing (`push_button_touch_*.ron` (looks, disabled, slide-off, cancel, toggle, compact, no default hover), `icon_button_touch_tap.ron`, `icon_button_touch_looks.ron`,
`breadcrumbs_touch_tap_trims.ron`, `breadcrumbs_touch_slide_off_and_disabled.ron`, `breadcrumbs_touch_looks.ron`, `panel_touch_close.ron`, `panel_touch_slide_off.ron`, `link_touch.ron`, `color_push_button_touch.ron`; the list widgets' `list_touch_*.ron`, `virtual_list_touch_*.ron` and `color_palette_touch_taps_pick.ron` (a tap picks as a click does, a custom row reads `Hovered`, which a finger never sets); the popups' (#796): `combo_touch_*.ron`, `filter_combo_touch_*.ron` and `color_palette_combo_touch_*.ron` (a tap opens, a second tap closes, a tap on an option picks, a tap outside closes, a tap on the popup does not reach what is beneath); the `TouchTaps` resource counts the `Activate`s of `compact button` and `no hover button` (end of the `Buttons` screen) and of `ButtonNames`' link and color button, and the `IconButtons` screen ends with a `disabled toggle button`; the other widgets' touch
work is the rest of epic #793).

**Long press on a `Tooltip` (#802).** A finger held `TOOLTIP_DELAY_SECS` on a `Tooltip` node without moving past `DRAG_THRESHOLD` (the shared `crate::DRAG_THRESHOLD`) shows the popup (above the node when it fits). When it shows, the finger is claimed (`TouchPans::claim`, as for a context menu below) and the press is canceled on every node under it and their ancestors (`end_press`: `Pressed` removed, a `Cancel(CancelCause::Widget)` for the look), also outside the tooltip node. The popup takes no input, so a `Slider`, `NumericStepper` or scroll bar that is the `Tooltip` node, lies inside it or contains it keeps its drag, value and own `Pressed`; one only seen through another node gives up the finger (`DragTaken`). The lift fires no `Activate` or `MouseKind::Click` and the widget picks nothing, also a `List` row or a `TabBar` tab, and its drag scrolls nothing; a short tap is unchanged. Every `Activate` widget (`IconButton`, `Toolbar`, `SegmentedControl`, an app's button) is covered without code of its own; a widget that picks on `MouseKind::Released` would not be. The - and + of a `NumericStepper` are the exception (`NoLongPress`): they repeat while held. See [`tooltip.rs`](../modules/tooltip.md).

**Context menus.** A node with a [`ContextMenu`](../modules/context_menu.md) opens its menu on a
secondary click, a `MouseKind::Click(PointerButton::Secondary)` on it or inside it, and on a
finger held there for `TOOLTIP_DELAY_SECS` without moving past `DRAG_THRESHOLD`. The observer
reads `MouseEvent`, which is sent on the node under the pointer before any `PointerClick` is
stopped on the way up, so a `List` row is heard while `keep_other_buttons_from_picking` still
keeps the click from the `ListBox`. When the long press opens, the finger is claimed
(`TouchPans::claim`), which cancels the press on every node under it, up to the root, so it counts as panned: its
lift picks, activates and closes nothing, and its drag scrolls nothing. A menu takes over, so
every slider, stepper and scroll bar under the finger, also one that is, is in or is around the
node, gets a `DragTaken` and goes back to its value from before the press. Bevy's `ListBox` and
tab list pick on `PointerClick` itself, so `List` rows and `TabBar` tabs each stop that click for
a finger that panned or was claimed. A pan therefore opens no
menu, and neither does a touch that stops a fling. A `Tooltip` under the same finger stays away:
the menu wins. `MouseEvent` carries the pointer's position, which `UiViewport::ui_point` turns
into the UI coordinates the menu is placed at.

**Drag controls (#799).** `MouseEvent.pointer` says which pointer (the mouse or one finger) sent an event. A `NumericStepper` scrubs with the pointer that went down first (`Scrub.pointer`); a second finger's press and drag are ignored, so it neither starts another scrub nor moves or ends the first. `end_scrub` reads `Touches`, so a lift or a cancel of the last finger releases `HoverLock` and the cursor. The headless `Slider` ignores `PointerCancel`, so the library's `end_canceled_presses` clears its `Pressed` and drag state when `Touches` reports a canceled finger. It takes any pointer too, so the pointer that went down on a `Slider` holds it, as one holds a [button or item view](#held-rows-and-swatches): `set_aside_other_pointers` ([`primary_press.rs`](../modules/primary_press.md)) takes that widget out of the hover maps for other pointers' button events and `put_hits_back` restores them after `pointer_events`, as popups and toasts still read where those pointers are. A scroll thumb is held the same way by the pointer that went down on it. Scenarios: `slider_touch_*.ron`, `numeric_stepper_touch_*.ron` (scrub, tap, second finger, releases hover lock), `scroll_area_touch_thumb_*.ron`. The scenario tester's `TouchCancel` despawns the pointer (an `Out`), it sends no `PointerCancel`.

### Held rows and swatches

A list row or color swatch (an `ItemView`) has Bevy's `Pressed` while held, as a button does, so
a mouse that arrives on one held by a finger (`Over`) keeps the pressed look, or paints the hover look
once the finger has slid off. `track_hold` in
`lib.rs` inserts it on an accepted primary press and removes it on a primary `Released` or
`DragEnd` (a release off the view) or a `Cancel`. A press that ends with none of these reaching
the view is let go by [`primary_press.rs`](../modules/primary_press.md). `end_press` and a
disabled row drop it like any other `Pressed`, and disabling a list or palette drops it from its
held views. A restyle (theme, selection, item color or `InteractionDisabled`) reads it and keeps
the pressed look, unless the view or its list is disabled or the holder has slid off. Losing
`Pressed` restyles the view again ([`button.rs`](../modules/button.md)), as it does a button.

A button, checkbox, switch, row or swatch that is held takes no other pointer's press, release or
cancel (#1459, #1469), as Bevy's `Button` and `Checkbox` would otherwise drop `Pressed` on any release
([`primary_press.rs`](../modules/primary_press.md)).

## "Is the pointer on it?" is picking's `Hovered`

A look never calls `Hovered::get` itself: it asks `HoverLock::hovered`, so that
nothing highlights during a `NumericStepper` scrub, and what the mouse rests on
highlights again when it ends ([`lib.rs`](../modules/lib.md)).

A system that asks where
the pointer is now, outside a `MouseEvent`, reads `bevy::picking::hover::Hovered`
(required by the component it asks about): true while the mouse pointer is on
the entity or on any of its descendants, as picking's `HoverMap` says. The
`selection_change` of
`list.rs` and `color_palette.rs` on each `ItemView`, to keep the hover color of
the item under the pointer. Bevy's `RelativeCursorPosition` is not used: it is
only computed for cameras that render to a window, so UI drawn to an image (the
recorder, any render-to-texture UI) never had the pointer on it (#100).
`Hovered` follows the hover map, not the geometry: a node is only hovered when
nothing above it that blocks the pointer (`should_block_lower`) is in the way,
so an item under an open popup is not. A node with `should_block_lower: false`
(a combo's button, an `ItemView`) is hovered and lets what is below be hovered
too; a `Pickable::IGNORE` node (an item's label) is never in the hover map, so
only the node it lies on counts. It follows `PointerId::Mouse` only, not touch; the combo popups read the hover map of the pointer that released instead (`popup::PopupPointers`). It is updated in `PreUpdate`,
so an `Update` system sees this frame's pointer.

## Buttons are `bevy::ui_widgets::Button`

Every button
(`PushButton`, `ColorPushButton`, `Link`, `IconButton` and the rest) is a
headless `bevy_ui_widgets` button, and nothing uses the deprecated `bevy::ui`
`Button` or `Interaction`. The scroll thumb is no button: a `bevy_ui_widgets`
`ScrollbarThumb` without a `Node` of ours, sized and placed by its `Scrollbar`,
that requires `Pickable::default()` so it blocks the pointer and gets the
`MouseEvent`s of its hover color.

A press that ends where no `Release` or `Cancel` reaches it (the pointer slid or was scrolled off)
loses its `Pressed` all the same, and is repainted ([`primary_press.rs`](../modules/primary_press.md)).

A restyle of a held button, checkbox, switch, combo button, menu entry, row or swatch shows it at
rest once every pointer pressing it has slid off (`Holders::shows_press`,
[`primary_press.rs`](../modules/primary_press.md)), and a mouse arriving on a button, menu entry, row
or swatch then only hovers it. A `Pressed` that no pointer is pressing still shows.

A button: `Pressed` while held, `Activate`
on release over the button and on Enter / Space for a focused one, never while
`InteractionDisabled`. A widget disabled while held loses its `Pressed`, and a button
enabled again before the lift fires no `Activate`
([`disabled.rs`](../modules/disabled.md)). **Only a primary button or a finger** presses or activates one.
`WidgetsPlugin` adds `ButtonPlugin` (and `CheckboxPlugin`, `ListBoxPlugin`, `ScrollbarPlugin`, `SliderPlugin` and `TabPlugin`) in
its `Plugin::finish`, unless the app has it by then (`DefaultPlugins` and the
tester's `HeadlessPlugins` add all of `UiWidgetsPlugins`; adding twice panics),
so the order of `WidgetsPlugin` and `UiWidgetsPlugins` does not matter; an app
driven by hand with `App::update` must call `App::finish` first. A
`ColorPushButton` with `InteractionDisabled` has its border in `text_disabled`
and ignores hover; enabled, its background under the pointer and while
pressed is a `PushButton`'s. **`Activate` and `MouseEvent`:**
"the button was used" is `Activate`, so an action observes `Activate` on the
button itself: it does not bubble (`bevy_ui_widgets`' `Activate` has no
`propagate`, `an_activate_does_not_bubble_to_an_observer_on_an_ancestor`), so an
observer on an ancestor never hears it; how the button *looks* under the
pointer (hover and press colors) is `MouseEvent`. Never do both for one
thing. A disabled `PushButton` (insert
`InteractionDisabled`) shows its text in `ThemeColors::text_disabled` and
ignores hover. A `Link` is disabled the same way: insert `InteractionDisabled`
to disable it and remove it to enable it again (there is no `LinkState`); it
keeps its `Button` and `Role::Link`, shows plain text in `text_primary`, ignores
hover and press, and it restyles when the marker is added or removed, also under
the pointer (`restyle_on` in [`button.rs`](../modules/button.md), which every
button uses).
The crumbs of `BreadCrumbs` observe `Activate`; the current crumb is a
`Link` with `InteractionDisabled`.

**Secondary and middle buttons.** Bevy's headless `Button`, `Checkbox`, `Slider` and `Scrollbar` take any
pointer button, so [`primary_press.rs`](../modules/primary_press.md) holds the others back, on
every one of the app: a secondary or middle press leaves no `Pressed`, fires no `Activate` (with
or without `ActivateOnPress`), moves no slider and pages or drags no scroll bar. The same goes
for a primary press on a widget while another button is held on it, and another button that
starts to drag during a primary drag ends that drag. A button whose press another button ends looks
released, and a primary press while another button is held does not look pressed, on a scroll
thumb too. A list row and a scroll thumb stay held: another button's press or release leaves their
pressed look. A secondary or middle button already down on a slider or scroll thumb when another
pointer takes it moves and ends nothing of that pointer's drag. The `NumericStepper`'s
[scrub handler](../modules/numeric_stepper.md#scrubbing) follows the same rule, and there the
other button's press alone ends a primary scrub.
