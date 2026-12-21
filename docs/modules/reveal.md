# `reveal.rs`

`RevealGroup` and `RevealControl`: controls that fade in while the pointer, a tap or focus is inside their group, keep their layout space and take no hits while hidden.

Read this before changing `src/reveal.rs`. When the module's behavior changes, update this file in the same PR.

## Details

- A `RevealGroup` node holds `RevealControl` nodes anywhere below it; the nearest group above a control decides, so groups can nest. Any widget can sit inside a control (`NumericStepper`, `IconButton`, a `ColorPaletteCombo` button).
- A control is shown while the group is hovered (the control included, through `Hovered`), was tapped by a finger, or the `InputFocus` entity is the group or one of its descendants; otherwise it is hidden. An open combo popup is a descendant of its combo and takes the focus, so it keeps the control shown until it closes.
- Hiding keeps the layout: nothing but color alpha changes, so nothing jumps and nothing has to float out of a scroll area. The fade takes `REVEAL_FADE_SECS` (120 ms).
- Bevy UI has no group opacity, so the fade scales the alpha of every `BackgroundColor`, `BorderColor`, `TextColor`, `ImageNode` and `BoxShadow` color in the control's subtree. A color another system writes meanwhile (a theme change) becomes the new base, and full opacity gives the exact original back.
- While hidden, every node of the subtree gets `Pickable::IGNORE` (the original `Pickable`, or its absence, comes back on reveal), so the control takes no pointer hits. It is not `Visibility::Hidden`: a hidden node leaves the tab order, and a hidden control must stay keyboard-reachable; receiving focus reveals it.
- A control added or moved takes the state of its group at once, without a fade.
- Touch: a finger never hovers, so a tap anywhere in a group (the spot of a hidden control included, which the group or its parent takes) reveals its controls, and the next tap activates one. They stay shown until a tap outside the group (which shows the group tapped instead) or a mouse press anywhere. A tap in a nested group shows the outer ones too. A pan, a slide-off or a canceled touch is no tap, so scrolling a strip neither reveals nor hides.

## Tests

`tests/headless.rs` (`a_reveal_control_*`, `a_hidden_reveal_control_*`, `focus_inside_a_group_*`, `an_open_popup_keeps_its_reveal_control_shown`, `a_theme_change_while_a_reveal_control_*`), `tests/ron/reveal_touch.ron` (the `Reveal` screen), `tests/reflection.rs`, unit tests in `src/reveal.rs`. The overview's "Reveal" page shows it over cars in a scroll area.
