//! Scrolling a [`TextField`]'s text (the scroll bar and wheel of several lines, a finger), and a
//! finger's drag over a field that scrolls something.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the parent module re-exports these to the rest of the crate"
)]

use bevy::ecs::system::SystemParam;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::PickingSystems;
use bevy::picking::events::{PointerDrag, PointerState, pointer_events};
use bevy::picking::hover::{HoverMap, update_interactions};
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::text::{
    EditableText, EditableTextSystems, TextEdit, TextLayoutInfo, apply_text_edits,
    scrollable_text_layout_width,
};
use bevy::ui::{InteractionDisabled, UiSystems};

use super::{TextField, TextFieldInput, TextFieldRefs};
use crate::scroll_area::{PansAround, overlay_scroll_bar, scroll_stand_in};
use crate::{MouseEvent, MouseKind};

pub(super) fn build(app: &mut App) {
    app.add_observer(tap_held_press)
        .add_systems(
            PostUpdate,
            (
                keep_finger_drags_from_selecting
                    .in_set(EditableTextSystems)
                    .before(apply_text_edits)
                    .run_if(resource_exists::<PointerState>)
                    .run_if(resource_exists::<Messages<PointerDrag>>),
                sync_scroll_bars.after(UiSystems::PostLayout),
            ),
        )
        .add_systems(
            PreUpdate,
            (
                hold_finger_presses
                    .after(update_interactions)
                    .before(pointer_events)
                    .run_if(resource_exists::<Messages<PointerInput>>),
                (release_held_presses, finish_taps)
                    .chain()
                    .after(pointer_events)
                    .run_if(any_with_component::<HeldPress>),
            )
                .in_set(PickingSystems::Hover),
        );
}

/// The scroll bar of the field `field`, a child of it, with the node it scrolls.
pub(super) fn scroll_bar(field: Entity) -> impl Bundle {
    // Bevy's `Scrollbar` scrolls a `ScrollPosition`, which the text does not have: this stands in.
    let stand_in = scroll_stand_in("TextFieldScrollProxy", move |target| {
        (
            overlay_scroll_bar(target),
            TextScrollBar {
                field,
                target,
                shown: 0.0,
            },
        )
    });
    (
        Name::new("TextFieldScrollBar"),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(0.0),
            top: Val::Px(0.0),
            bottom: Val::Px(0.0),
            ..default()
        },
        stand_in,
        ChildOf(field),
    )
}

/// The scroll bar of a field, with the stand-in it scrolls.
#[derive(Component, Debug)]
struct TextScrollBar {
    field: Entity,
    target: Entity,
    /// The stand-in's position when it and the text last agreed.
    shown: f32,
}

/// Carries the text's scroll position to the bar's stand-in, or the bar's to the text.
fn sync_scroll_bars(
    mut bars: Query<(&mut TextScrollBar, &mut Visibility)>,
    mut targets: Query<(&mut ScrollPosition, &mut ComputedNode), Without<EditableText>>,
    fields: Query<&TextFieldRefs>,
    mut inputs: Query<(&mut EditableText, &TextLayoutInfo, &ComputedNode)>,
) {
    for (mut bar, mut visibility) in &mut bars {
        let Ok(refs) = fields.get(bar.field) else {
            continue;
        };
        let (Ok((mut editable, layout, node)), Ok((mut position, mut computed))) =
            (inputs.get_mut(refs.input), targets.get_mut(bar.target))
        else {
            continue;
        };
        let max = max_offset(&editable, layout);
        let scale = node.inverse_scale_factor();
        let size = editable.viewport.size;
        let content = Vec2::new(size.x, size.y + max);
        if computed.size != size
            || computed.content_size != content
            || computed.inverse_scale_factor.to_bits() != scale.to_bits()
        {
            computed.size = size;
            computed.content_size = content;
            computed.inverse_scale_factor = scale;
        }
        if position.y.to_bits() != bar.shown.to_bits() {
            let offset = (position.y / scale).clamp(0.0, max);
            if offset.to_bits() != editable.viewport.offset.y.to_bits() {
                editable.viewport.offset.y = offset;
            }
        }
        let shown = editable.viewport.offset.y * scale;
        if position.y.to_bits() != shown.to_bits() {
            position.y = shown;
        }
        if bar.shown.to_bits() != shown.to_bits() {
            bar.shown = shown;
        }
        visibility.set_if_neq(if max > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// A finger's press on a field whose drag scrolls its text or an area around it, or that stops
/// a fling, kept from focusing the field and placing the caret until it lifts as a tap.
#[derive(Component, Debug)]
pub(super) struct HeldPress {
    pointer: PointerId,
    /// The press is still being delivered.
    pressing: bool,
    tapped: bool,
    tab_index: i32,
    /// What Bevy would have done to the caret on the press.
    edits: Vec<TextEdit>,
}

impl HeldPress {
    pub(super) const fn pressing(&self) -> bool {
        self.pressing
    }
}

// Bevy focuses and places the caret on the press: take the `TabIndex` away while it is sent.
fn hold_finger_presses(
    mut inputs: MessageReader<PointerInput>,
    hover_map: Option<Res<HoverMap>>,
    parents: Query<&ChildOf>,
    fields: Query<&TextFieldRefs, Without<InteractionDisabled>>,
    tab_indices: Query<&TabIndex>,
    texts: TextScroller,
    around: PansAround,
    held: Query<(Entity, &HeldPress)>,
    mut commands: Commands,
) {
    for input in inputs.read() {
        if !matches!(input.pointer_id, PointerId::Touch(_))
            || !matches!(input.action, PointerAction::Press(PointerButton::Primary))
        {
            continue;
        }
        // A press that did not end in a tap must not make a later one of this pointer do so.
        for (field, _) in held.iter().filter(|(_, h)| h.pointer == input.pointer_id) {
            commands.entity(field).remove::<HeldPress>();
        }
        let Some(hits) = hover_map
            .as_ref()
            .and_then(|map| map.get(&input.pointer_id))
        else {
            continue;
        };
        for &hit in hits.keys() {
            let mut on_bar = None;
            for entity in std::iter::once(hit).chain(parents.iter_ancestors(hit)) {
                let Ok(refs) = fields.get(entity) else {
                    on_bar = on_bar.or(Some(entity));
                    continue;
                };
                let through_bar = std::iter::once(hit)
                    .chain(parents.iter_ancestors(hit))
                    .any(|part| Some(part) == refs.scroll_bar);
                let holds =
                    texts.overflows(entity) || around.scrolls(entity) || around.flinging(entity);
                if through_bar || !holds {
                    break;
                }
                let Ok(&TabIndex(tab_index)) = tab_indices.get(refs.input) else {
                    break;
                };
                commands.entity(refs.input).remove::<TabIndex>();
                commands.entity(entity).insert(HeldPress {
                    pointer: input.pointer_id,
                    pressing: true,
                    tapped: false,
                    tab_index,
                    edits: Vec::new(),
                });
                break;
            }
        }
    }
}

// A click lands on the field (its border), or on its input or icon.
fn tap_held_press(t: On<MouseEvent>, parents: Query<&ChildOf>, mut held: Query<&mut HeldPress>) {
    if matches!(t.kind, MouseKind::Click(PointerButton::Primary))
        && let Some(field) = std::iter::once(t.entity)
            .chain(parents.get(t.entity).map(ChildOf::parent).ok())
            .find(|&entity| held.contains(entity))
        && let Ok(mut held) = held.get_mut(field)
        && held.pointer == t.pointer
    {
        held.tapped = true;
    }
}

/// Gives the input its `TabIndex` back and sets the press's caret edits aside.
fn release_held_presses(
    mut held: Query<(&mut HeldPress, &TextFieldRefs, Has<InteractionDisabled>)>,
    mut inputs: Query<&mut EditableText>,
    mut commands: Commands,
) {
    for (mut held, refs, disabled) in &mut held {
        if !held.pressing {
            continue;
        }
        held.pressing = false;
        if !disabled {
            commands.entity(refs.input).insert(TabIndex(held.tab_index));
        }
        let Ok(mut editable) = inputs.get_mut(refs.input) else {
            continue;
        };
        let places_caret = |edit: &TextEdit| {
            matches!(
                edit,
                TextEdit::MoveToPoint(_)
                    | TextEdit::ShiftClickExtension(_)
                    | TextEdit::SelectWordAtPoint(_)
                    | TextEdit::SelectAll
            )
        };
        held.edits = editable
            .pending_edits
            .iter()
            .filter(|edit| places_caret(edit))
            .cloned()
            .collect();
        if !held.edits.is_empty() {
            editable.pending_edits.retain(|edit| !places_caret(edit));
        }
    }
}

/// Does on the lift of a tap what the press held back.
fn finish_taps(
    mut held: Query<(
        Entity,
        &mut HeldPress,
        &TextFieldRefs,
        Has<InteractionDisabled>,
    )>,
    mut inputs: Query<&mut EditableText>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    for (field, mut held, refs, disabled) in &mut held {
        if !held.tapped {
            continue;
        }
        // Disabled while the finger rested on it.
        if disabled {
            commands.entity(field).remove::<HeldPress>();
            continue;
        }
        if focus.get() != Some(refs.input) {
            focus.set(refs.input, FocusCause::Navigated);
        }
        if let Ok(mut editable) = inputs.get_mut(refs.input) {
            for edit in held.edits.drain(..) {
                editable.queue_edit(edit);
            }
        }
        commands.entity(field).remove::<HeldPress>();
    }
}

/// Scrolls the text of a field: down where it has several lines, sideways where it has one.
#[derive(SystemParam)]
pub(crate) struct TextScroller<'w, 's> {
    fields: Query<'w, 's, (&'static TextField, &'static TextFieldRefs)>,
    inputs: Query<
        'w,
        's,
        (
            &'static mut EditableText,
            &'static TextLayoutInfo,
            &'static ComputedNode,
        ),
    >,
    focus: Option<Res<'w, InputFocus>>,
}

impl TextScroller<'_, '_> {
    /// Whether `field` is a multi-line field with a text to scroll.
    pub(crate) fn overflows(&self, field: Entity) -> bool {
        self.fields.get(field).is_ok_and(|(text_field, refs)| {
            text_field.multiline()
                && self
                    .inputs
                    .get(refs.input)
                    .is_ok_and(|(editable, layout, _)| max_offset(editable, layout) > 0.0)
        })
    }

    /// Whether `field` is a focused field of one line with a text longer than it shows.
    pub(crate) fn overflows_sideways(&self, field: Entity) -> bool {
        self.fields.get(field).is_ok_and(|(text_field, refs)| {
            !text_field.multiline()
                && self
                    .focus
                    .as_ref()
                    .is_some_and(|focus| focus.get() == Some(refs.input))
                && self
                    .inputs
                    .get(refs.input)
                    .is_ok_and(|(editable, layout, _)| {
                        layout.size.x - editable.viewport.size.x >= 1.0
                    })
        })
    }

    /// The axis the text of `field` scrolls along; `None` when it is no field.
    pub(crate) fn axis(&self, field: Entity) -> Option<Vec2> {
        let (text_field, _) = self.fields.get(field).ok()?;
        Some(if text_field.multiline() {
            Vec2::Y
        } else {
            Vec2::X
        })
    }

    /// Scrolls the text of `field` by `distance` logical pixels along its [`axis`](Self::axis),
    /// as far as the text goes.
    pub(crate) fn scroll(&mut self, field: Entity, distance: Vec2) {
        let Ok((text_field, refs)) = self.fields.get(field) else {
            return;
        };
        let Ok((mut editable, layout, node)) = self.inputs.get_mut(refs.input) else {
            return;
        };
        let scale = node.inverse_scale_factor();
        let offset = editable.viewport.offset;
        let mut moved = offset;
        if text_field.multiline() {
            let max = max_offset(&editable, layout);
            moved.y = (offset.y + distance.y / scale).clamp(0.0, max);
        } else {
            let max = max_sideways_offset(&editable, layout);
            moved.x = (offset.x + distance.x / scale).clamp(0.0, max);
        }
        if moved != offset {
            editable.viewport.offset = moved;
        }
    }

    /// How far the text of `field` is scrolled along its [`axis`](Self::axis), in logical pixels.
    pub(crate) fn offset(&self, field: Entity) -> Option<Vec2> {
        let axis = self.axis(field)?;
        let (_, refs) = self.fields.get(field).ok()?;
        let (editable, _, node) = self.inputs.get(refs.input).ok()?;
        Some(editable.viewport.offset * axis * node.inverse_scale_factor())
    }
}

/// [`max_offset`] for the text of one line, with room for a caret at its end.
fn max_sideways_offset(editable: &EditableText, layout: &TextLayoutInfo) -> f32 {
    let view = editable.viewport.size.x;
    let caret = layout.cursor.map(|(_, rect)| rect);
    let width = scrollable_text_layout_width(LineBreak::NoWrap, layout.size.x, view, caret);
    (width - view).max(0.0)
}

/// How far the text can scroll, in physical pixels; less than one is rounding.
fn max_offset(editable: &EditableText, layout: &TextLayoutInfo) -> f32 {
    let overflow = layout.size.y - editable.viewport.size.y;
    if overflow < 1.0 { 0.0 } else { overflow }
}

/// A finger that drags to scroll a text or an area must not select, as Bevy's drag would.
pub(super) fn keep_finger_drags_from_selecting(
    pointers: Res<PointerState>,
    mut drags: MessageReader<PointerDrag>,
    mut inputs: Query<(&TextFieldInput, &mut EditableText, &TextLayoutInfo)>,
    fields: Query<&TextField>,
    held_presses: Query<&HeldPress>,
    around: PansAround,
) {
    let finger = |pointer, button| {
        matches!(pointer, PointerId::Touch(_)) && button == PointerButton::Primary
    };
    // A lift or cancel empties `dragging` in the frame that may still hold the last move's edit.
    let moved = drags
        .read()
        .filter(|drag| finger(drag.pointer.id, drag.button))
        .map(|drag| (drag.pointer.id, drag.entity));
    // A finger at rest past an edge still autoscrolls.
    let held = pointers
        .pointer_buttons
        .iter()
        .filter(|&(&(pointer, button), _)| finger(pointer, button))
        .flat_map(|(&(pointer, _), state)| {
            state
                .dragging
                .keys()
                .map(move |&dragged| (pointer, dragged))
        });
    for (pointer, dragged) in moved.chain(held) {
        let Ok((input, mut editable, layout)) = inputs.get_mut(dragged) else {
            continue;
        };
        let overflows = fields.get(input.field).is_ok_and(TextField::multiline)
            && max_offset(&editable, layout) > 0.0;
        // A press that stopped a fling stays held, with nothing left flinging or to scroll.
        let held_press = held_presses
            .get(input.field)
            .is_ok_and(|press| press.pointer == pointer);
        if !overflows && !held_press && !around.scrolls(input.field) {
            continue;
        }
        let selects = |edit: &TextEdit| {
            matches!(
                edit,
                TextEdit::ExtendSelectionToPoint(_) | TextEdit::ScrollBy(_)
            )
        };
        if editable.pending_edits.iter().any(selects) {
            editable.pending_edits.retain(|edit| !selects(edit));
        }
    }
}
