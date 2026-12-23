//! The text field that replaces a stepper's value label while a number is typed.

use bevy::input_focus::{FocusCause, FocusLost, InputFocus};
use bevy::picking::cursor::EntityCursor;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::window::SystemCursorIcon;

use super::parse::parse_number;
use super::{
    DEFAULT_LABEL_MIN_WIDTH_PX, DisabledSteppers, NumericStepper, NumericStepperLabel, Value,
    ValueChange, ValueRef, value_entity,
};
use crate::text_field::{TextField, TextFieldCommit, TextFieldRefs};

/// The accessible name of the editor of a stepper without a `name`.
const DEFAULT_EDITOR_NAME: &str = "Value";

#[derive(Component, Clone, Copy, Debug)]
pub(super) struct ScrubEditor {
    pub(super) stepper: Entity,
    restore_focus: Option<Entity>,
}
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct EditorDone;

pub(super) fn open_editor(
    stepper: Entity,
    label: Entity,
    restore_focus: Option<Entity>,
    value_entity: Entity,
    children: &Query<&Children>,
    values: &Query<&mut Value>,
    steppers: &Query<&NumericStepper>,
    nodes: &mut Query<&mut Node>,
    commands: &mut Commands,
) {
    let Ok(value) = values.get(value_entity) else {
        return;
    };
    let Some(index) = children
        .get(stepper)
        .ok()
        .and_then(|kids| kids.iter().position(|kid| kid == label))
    else {
        return;
    };
    let Ok(mut label_node) = nodes.get_mut(label) else {
        return;
    };
    let name = steppers
        .get(stepper)
        .ok()
        .and_then(|config| config.name.as_deref())
        .unwrap_or(DEFAULT_EDITOR_NAME);
    let width = match label_node.min_width {
        Val::Px(px) => Val::Px(px),
        _ => Val::Px(DEFAULT_LABEL_MIN_WIDTH_PX),
    };
    label_node.display = Display::None;
    let editor = commands
        .spawn((
            TextField::new("")
                .with_placeholder(value.edit_text())
                .with_name(name)
                .with_min_width(width)
                .with_max_width(width),
            ScrubEditor {
                stepper,
                restore_focus,
            },
            EntityCursor::System(SystemCursorIcon::Text),
        ))
        .id();
    commands.entity(stepper).insert_children(index, &[editor]);
}

pub(super) fn on_editor_commit(
    trigger: On<TextFieldCommit>,
    editors: Query<&ScrubEditor>,
    value_refs: Query<&ValueRef>,
    mut values: Query<&mut Value>,
    disabled: DisabledSteppers,
    mut commands: Commands,
) {
    let Ok(editor) = editors.get(trigger.event().entity) else {
        return;
    };
    if disabled.contains(editor.stepper) {
        return;
    }
    let Some(number) = parse_number(&trigger.event().value) else {
        return;
    };
    let value_entity = value_entity(
        editor.stepper,
        values.contains(editor.stepper),
        value_refs.get(editor.stepper).ok(),
    );
    let Ok(mut value) = values.get_mut(value_entity) else {
        return;
    };
    let mut typed = *value;
    if typed.set_number(number, false) {
        *value = typed;
        commands.trigger(ValueChange {
            entity: value_entity,
            value: typed,
        });
    }
}

/// Closed in `Last`, after the commit that comes with the same focus loss.
pub(super) fn on_editor_focus_lost(
    trigger: On<FocusLost>,
    editors: Query<(Entity, &TextFieldRefs), With<ScrubEditor>>,
    mut commands: Commands,
) {
    for (editor, refs) in &editors {
        if refs.input() == trigger.event_target() {
            commands.entity(editor).insert(EditorDone);
        }
    }
}

pub(super) fn focus_new_editors(
    new: Query<&TextFieldRefs, (Added<TextFieldRefs>, With<ScrubEditor>)>,
    mut focus: ResMut<InputFocus>,
) {
    for refs in &new {
        focus.set(refs.input(), FocusCause::Navigated);
    }
}

pub(super) fn finish_editors(
    done: Query<(Entity, &ScrubEditor), With<EditorDone>>,
    mut labels: Query<(&NumericStepperLabel, &mut Node)>,
    buttons: Query<(), (With<bevy::ui_widgets::Button>, Without<InteractionDisabled>)>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    for (editor, scrub_editor) in &done {
        commands.entity(editor).despawn();
        if let Some(back) = scrub_editor.restore_focus
            && focus.get().is_none()
            && buttons.contains(back)
        {
            focus.set(back, FocusCause::Navigated);
        }
        for (label, mut node) in &mut labels {
            if label.0 == scrub_editor.stepper {
                node.display = Display::DEFAULT;
            }
        }
    }
}
