# Scrolling

Scroll areas: focus-ring room, natural content size, the wheel, a finger's pan and scroll-into-view.
The keys are in [`scroll_area.md`](../modules/scroll_area.md#keyboard).

When the behavior described here changes, update this file in the same PR.

## A scroll area leaves room for a focus ring

`ScrollContents` has 3 px of
padding on every side (`FOCUS_RING_REACH`: `focus.rs`'s `FOCUS_RING_WIDTH` of 2 px
plus `FOCUS_RING_OFFSET` of 1 px, which `draw_focus_ring`, `scroll_area.rs` and
`virtual_list.rs` all use), because the area clips at its padding box and the ring of a row at
the edge would be cut off (#293). `scroll_into_view` counts the same 3 px as
part of the entity, so a row scrolled into view shows its ring. The maximum
scroll of every area is 6 px more than the contents' overflow alone.

## Scroll area contents keep their natural size

`ScrollContents` uses
`align_items: FlexStart` instead of stretching its children. Taffy 0.10
(Bevy 0.19) reported no overflow for a grid whose items overflow it, so a
`List` or palette stretched to the area's height left nothing to scroll;
taffy 0.14 (Bevy 0.20) was tried (#265): with `Stretch` the content still
scrolls, but `list_wheel_scrolls` and
`scroll_area_keyboard_scrolls_item_into_view` (both scale factors) fail, the
maximum scroll 2 px short (296, not 298), so the workaround stays. For the
same reason, don't give scroll contents `height: 100%`. The
`scroll_area_*.ron` scenarios guard this on taffy 0.10: put `Stretch` back
and the wheel and thumb scenarios failed there.

## A scroll area's scroll position is kept in range

The wheel handler
(`update_scroll_position` in `scroll_area.rs`) moves only an axis whose
`Node::overflow` is `Scroll` and leaves `ScrollPosition` inside `[0, max]`
per axis, `max` being how far the contents overflow the node inside its borders,
in logical pixels (0 when they fit; `max_scroll`, also used by pans,
scroll-into-view and lists); a node that does not scroll along an axis is not moved along it,
except that a node that scrolls horizontally but not vertically takes an event
with no horizontal delta (`dx == 0`) as a horizontal scroll by its vertical
delta. **Modifiers:** Shift or Ctrl with the wheel scrolls sideways, by swapping
the event's two deltas first. Shift swaps only an event with no horizontal delta,
because macOS turns a Shift+wheel sideways itself and a second swap would undo
it; Ctrl always swaps. **Nothing to scroll:** an
area whose `max` is 0 on every axis it scrolls is no scroll area to the wheel or a
finger, which go on to the area around it (a `FixedNode` still ends the search).
**Nested areas:** the wheel
goes to the entities in picking's hover map and from each up its ancestors to the
first area with something to scroll. A `ScrollContents` blocks the pointer for
what is below it, so over a nested area that overflows only that one scrolls,
also when it is at its limit (nothing is passed on). The outer area scrolls where
the pointer is on it beside the inner one (`scroll_area_wheel_nested_horizontal_in_vertical.ron`, the
`outer scroll area` of the `ScrollAreas` screen).
A scenario reads `ScrollPosition.0.y`, the value that was set (logical
pixels). `ComputedNode.scroll_position.y` is what the layout shows, floored,
in physical pixels and one layout pass behind, so it doubles at a scale
factor of 2 and scenario files do not read it. A thumb drag and a click on
the track are the `bevy_ui_widgets` `Scrollbar`'s, which clamps to the same
range; a click on the track beside the thumb pages by one visible length
towards the click (`scroll_area_track_click_pages.ron`). The wheel stays
ours rather than `bevy_ui_widgets`' `ScrollArea`:
picking sends a `PointerScroll` to every hovered entity and each bubbles up to
the area, and an `ItemView`, its `List` and the `ScrollContents` are all
hovered (`should_block_lower: false`), so one turn would scroll two or three
times; it also has no Shift or Ctrl axis swap. A line turn (a mouse wheel) moves by
Bevy's `MouseScrollPixelsPerLine` resource, as Bevy's own area does (100 px by
default, also used when the resource is missing), so an app changes it for all
scrolling in one place. A pixel turn (a touchpad) moves by the pixels it
reports.

A one-finger pan (`pan_with_finger`, #800) moves the same `ScrollPosition` through
the same `scroll_by`, so it is clamped to `[0, max]` per scrolling axis alike and writes
only a position that moves. Each node under the finger names its nearest ancestor with
something to scroll (found on the press, a `FixedNode` ending the search), the pan never goes past a limit, and
does not start on a `Slider`, `NumericStepper` or `ScrollBar` (they require the `OwnsTouchDrag` marker). One press reaches every node under the
finger, each with its own event and in no fixed order, so the events of a frame are merged: a
node that scrolls nothing (a popup card) names no area, the area of the front-most hit (camera
order, then depth) wins, or the innermost one nested in it. A sideways-only area takes a mostly
vertical drag as horizontal, as for the wheel, except a row with a vertical area around it that
has something to scroll: there, unlike the wheel, the finger's travel as the drag becomes a pan
gives it to the row (horizontal travel only) or to that area until the lift, fling included, as
for a carousel in a list on iOS (not checked on a device). One of those controls among them
vetoes the pan only when it is inside that area or in front of it (a slider or stepper in a
flinging area does not, see below): a slider seen through a
non-blocking list or overlay (`should_block_lower: false`) does not keep the list from scrolling.
Picking still sends that control the finger, so once the drag becomes a pan, or the touch stops a
fling, the pan takes the press from it (`DragTaken`): a slider and a stepper drop their drag and go
back to the value they had at the press, with a `ValueChange` (the slider's final), unless another
finger holds them or the slider is disabled. A scroll bar drops its thumb drag and puts its
target back where it was at the press, along its own axis; while another finger holds its thumb, its track takes no press at all.
A context menu's long press sends `DragTaken` to every slider, stepper and scroll bar under the
finger, a tooltip's only to those that are not, not in and not around its node. A taken drag
stays taken until the lift: Bevy starts a drag at the finger's first movement, which can come after the
`DragTaken`, so `primary_press.rs` ends that drag at once. Until then they behave as ever, so a tap reaches them, and a slider's track press jumps and a
scroll bar's pages before a pan undoes it. A press that moves more than
`DRAG_THRESHOLD` becomes a pan and ends there: the buttons under the finger, inside the area or not, lose `Pressed`, a
`Cancel` restores their look, and `TouchPans` makes the producer in `lib.rs` drop the
`MouseKind::Click` that would follow and the combos ignore its lift, so nothing it started on
is activated, picked or closed. A `ListBox` picks on Bevy's `PointerClick`, which still follows
a pan whose content moved with the finger, so `list.rs` stops that click at the row
(`list_touch_pan_picks_nothing.ron`, `combo_touch_slow_pan_picks_nothing.ron`,
`filter_combo_touch_slow_pan_picks_nothing.ron`).

A pan that lifts while moving flings (#801), wherever it lifts (the lift is read from
`PointerInput`, so one that sends no `MouseKind::Released` flings too): the velocity of the
last 100 ms per axis, if at least 100 px a second, becomes a crate-private `Fling` on the area,
and `step_flings` decays it by 0.998 per millisecond of elapsed time (exact integration, so the
distance does not depend on the frame rate) until it is under 30 px a second, clamping per axis
through `scroll_by`. A new
touch, a wheel turn, a scroll-bar drag or any other change of the `ScrollPosition` stops it; a
touch stops only the flings of the area its press resolves to and of the areas around that one,
and is then not a tap. A slider or
stepper in such an area is caught the same way, as on iOS, and gets a `DragTaken`; a scroll bar
keeps its drag and stops the flings around what it scrolls. A step that moves the position closes an open combo in the
area, like the wheel; one that does not writes nothing. Non-goal: no rubber band or bounce past
the limits, the fling stops at `[0, max]`.

The text of a `TextField` of several lines that has more than it shows scrolls like a nested
area, by the wheel, a finger and its fling, and has a scroll bar of its own, though the text
has no `ScrollPosition` ([`text_field.md`](../modules/text_field.md#several-lines)). A focused
field of one line with more text than it shows takes a mostly sideways pan the same way, and
leaves a mostly vertical one to the area around it
([`text_field.md`](../modules/text_field.md#a-finger-on-a-field-in-a-scroll-area)).

Bevy's text input acts on the press, so a `TextField` whose finger drag would scroll an area, or
with a flinging area around it (`PansAround`), holds the press until it lifts as a tap
([`text_field.md`](../modules/text_field.md#a-finger-on-a-field-in-a-scroll-area)).

## A scroll area scrolls what the keys focus into view

`scroll_into_view` in
`scroll_area.rs` observes `bevy_ui_widgets::ScrollIntoView`, which a `ListBox`
triggers when the arrow keys, Home or End move its active descendant, a roving
group when they move its focus, and `focus.rs`'s `scroll_to_tabbed_focus` when
Tab or Shift+Tab moves the focus: it names the entity that carries the focus
ring (a list's active row, a text field's box, else the focused one), and
nothing for a list with no active row. A `VirtualList`'s active row may be
pooled by no row, so `virtual_list.rs`'s `scroll_to_tabbed_row` scrolls to it
by index instead, as for its arrow keys. Both run after the layout and, for a
`ListBox`, the focus events of the frame with the Tab press, so a list already
has its active row; a pointer press or other focus change scrolls nothing. It takes
every `ScrollContents` above the entity, innermost first, and moves its `ScrollPosition`
by the least that shows the entity, per axis only where the contents scroll and within
`[0, max]`; an axis on which the entity already spans the whole view (to within a physical pixel, as layout rounds) stays where it is. An entity longer than the view moves to its nearest edge, as CSS `scrollIntoView` does with `nearest`: coming from before the view its end meets the view's end, coming from after it its start meets the view's start, whether it is partly or wholly outside. Each area further out shows what the one inside it shows of the entity, where
that one's scroll leaves it. A `VirtualList` sends its active row the same way, as a
rectangle (`ScrollRectIntoView`), after scrolling the nearest vertical area itself to where
the row will be; that area is never one around the `FixedNode` the list is in. An
entity outside any scroll area is left alone, and so is one in a
`FixedNode` (a combo's popup) inside one, since scrolling the area would not
show it; a `FixedNode` that itself scrolls (a `Combo` or `ColorPaletteCombo` popup
capped to the window height) has its own `ScrollPosition` moved, and the areas inside it,
never the ones around it (`combo_taller_than_window_keyboard_scrolls_the_list.ron`; a `Popover` is one too). A
target that is itself a `FixedNode` scrolls nothing. It reads the
entity's laid-out position, so it is one layout pass behind like the wheel's
`ComputedNode`. The wheel is untouched, and so is the `Scrollbar`, which
follows the `ScrollPosition` it sets
(`scroll_area_keyboard_scrolls_item_into_view.ron`,
`scroll_area_tab_scrolls_the_focus_into_view.ron`,
`scroll_area_tab_scrolls_the_active_row_into_view.ron`,
`virtual_list_tab_scrolls_to_the_selected_row.ron`).
