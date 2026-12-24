//! `ConfirmDialog`: a `Modal` that asks a question with two answers.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;

use crate::icon_button::Tone;
use crate::label::Label;
use crate::modal::{InitialFocus, Modal, ModalClosed, ModalRefs, ModalState};
use crate::panel::{Panel, PanelRefs};
use crate::push_button::PushButton;

/// The gap between the two buttons, and between them when they wrap.
const BUTTON_GAP_PX: f32 = 8.0;

/// Registers the observers of [`ConfirmDialog`].
#[derive(Copy, Clone, Debug)]
pub struct ConfirmDialogPlugin;

impl Plugin for ConfirmDialogPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(answer_no_on_close);
    }
}

/// A [`Modal`] with a title, a text and two buttons, which asks before an action is taken.
///
/// Spawn it as a child of the app's UI root; it is open at once, or hidden with
/// [`ModalState::Closed`] in the spawn. Each answer closes it and triggers
/// [`ConfirmAnswered`] once: the confirm button says yes; the cancel button and Escape say no.
/// The focus starts on the confirm button. For a [`dangerous`](Self::dangerous) action it starts
/// on the cancel button, and the confirm button has [`Tone::Danger`]. It never despawns itself.
///
/// Immutable: insert a new value to change it.
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::confirm_dialog::ConfirmDialog;
///
/// fn edit(mut dialogs: Query<&mut ConfirmDialog>) {}
/// ```
#[derive(Component, Clone, Debug, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert)]
#[require(Name::new("ConfirmDialog"))]
pub struct ConfirmDialog {
    /// What is asked, such as "Delete 3 trains?".
    pub title: String,
    /// What the action does.
    pub text: String,
    /// The label of the button that says yes.
    pub confirm_label: String,
    /// The label of the button that says no.
    pub cancel_label: String,
    /// Whether the action is dangerous.
    pub dangerous: bool,
}

impl ConfirmDialog {
    /// A question whose action is not dangerous.
    pub fn new(
        title: impl Into<String>,
        text: impl Into<String>,
        confirm_label: impl Into<String>,
        cancel_label: impl Into<String>,
    ) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            confirm_label: confirm_label.into(),
            cancel_label: cancel_label.into(),
            dangerous: false,
        }
    }

    /// This question, about a dangerous action.
    #[must_use]
    pub const fn dangerous(mut self) -> Self {
        self.dangerous = true;
        self
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        // Test for existing parts inside the command: two inserts before a flush build them once.
        world
            .commands()
            .run_system_cached_with(build_dialog, context.entity);
    }
}

/// The entities of a [`ConfirmDialog`].
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::confirm_dialog::ConfirmDialogRefs;
///
/// fn edit(mut refs: Query<&mut ConfirmDialogRefs>) {}
/// ```
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct ConfirmDialogRefs {
    text: Entity,
    buttons: Entity,
    cancel: Entity,
    confirm: Entity,
}

impl ConfirmDialogRefs {
    /// The text [`Label`].
    #[must_use]
    pub const fn text(&self) -> Entity {
        self.text
    }

    /// The cancel [`PushButton`].
    #[must_use]
    pub const fn cancel(&self) -> Entity {
        self.cancel
    }

    /// The confirm [`PushButton`].
    #[must_use]
    pub const fn confirm(&self) -> Entity {
        self.confirm
    }
}

/// Triggered on a [`ConfirmDialog`] when the user has answered and it has closed.
///
/// Nothing is triggered when the app closes or despawns the dialog.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct ConfirmAnswered {
    /// The dialog.
    pub entity: Entity,
    /// Whether the user chose the confirm button.
    pub confirmed: bool,
}

fn build_dialog(
    dialog: In<Entity>,
    dialogs: Query<(&ConfirmDialog, Option<&ConfirmDialogRefs>)>,
    mut commands: Commands,
) {
    let dialog = dialog.0;
    let Ok((config, refs)) = dialogs.get(dialog) else {
        return;
    };
    let refs = refs.copied().unwrap_or_else(|| {
        let mut button = |confirmed| {
            commands
                .spawn_empty()
                .observe(move |_: On<Activate>, mut commands: Commands| {
                    commands.run_system_cached_with(answer, (dialog, confirmed));
                })
                .id()
        };
        let (cancel, confirm) = (button(false), button(true));
        ConfirmDialogRefs {
            text: commands.spawn_empty().id(),
            buttons: commands.spawn_empty().id(),
            cancel,
            confirm,
        }
    });
    let focus = if config.dangerous {
        refs.cancel
    } else {
        refs.confirm
    };
    // In one insert, so the opening modal finds where to put the focus.
    commands.entity(dialog).insert((
        refs,
        InitialFocus(focus),
        Modal::new(Panel::new(config.title.clone())),
    ));
    commands.run_system_cached_with(fill_dialog, dialog);
}

/// Puts the text and the buttons into the modal's panel.
fn fill_dialog(
    dialog: In<Entity>,
    dialogs: Query<(&ConfirmDialog, &ConfirmDialogRefs, &ModalRefs)>,
    panels: Query<&PanelRefs>,
    built: Query<(), With<ChildOf>>,
    mut accessible: Query<&mut AccessibilityNode>,
    mut commands: Commands,
) {
    let Ok((config, refs, modal)) = dialogs.get(dialog.0) else {
        return;
    };
    let Ok(panel) = panels.get(modal.panel()) else {
        return;
    };
    if !built.contains(refs.text) {
        commands.entity(refs.text).insert((
            Node {
                margin: UiRect::axes(Val::Px(18.0), Val::Px(12.0)),
                ..default()
            },
            ChildOf(panel.body()),
        ));
        commands.entity(refs.buttons).insert((
            Name::new("ConfirmDialogButtons"),
            Node {
                justify_content: JustifyContent::FlexEnd,
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(BUTTON_GAP_PX),
                row_gap: Val::Px(BUTTON_GAP_PX),
                ..default()
            },
            ChildOf(panel.footer()),
        ));
        for button in [refs.cancel, refs.confirm] {
            commands.entity(button).insert(ChildOf(refs.buttons));
        }
    }
    commands
        .entity(refs.text)
        .insert(Label::regular(config.text.clone()));
    let tone = if config.dangerous {
        Tone::Danger
    } else {
        Tone::Neutral
    };
    for (button, label, tone) in [
        (refs.cancel, &config.cancel_label, Tone::Neutral),
        (refs.confirm, &config.confirm_label, tone),
    ] {
        commands
            .entity(button)
            .insert(PushButton::from_label(label.clone()).with_tone(tone));
    }
    if let Ok(mut node) = accessible.get_mut(modal.panel()) {
        node.set_role(Role::AlertDialog);
        node.set_description(config.text.clone());
    }
}

/// Closes an open dialog for the user, and tells the app.
fn answer(answer: In<(Entity, bool)>, states: Query<&ModalState>, mut commands: Commands) {
    let (entity, confirmed) = answer.0;
    if states.get(entity) == Ok(&ModalState::Open) {
        commands.entity(entity).insert(ModalState::Closed);
        commands.trigger(ConfirmAnswered { entity, confirmed });
    }
}

/// Escape closes the modal by itself; that is a no.
fn answer_no_on_close(
    closed: On<ModalClosed>,
    dialogs: Query<(), With<ConfirmDialog>>,
    mut commands: Commands,
) {
    let entity = closed.entity;
    if dialogs.contains(entity) {
        commands.trigger(ConfirmAnswered {
            entity,
            confirmed: false,
        });
    }
}
