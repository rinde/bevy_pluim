//! `confirm_dialog` tests.

use crate::helpers::{accessibility_node_of, activate, headless_app, press_key_on, settle};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_pluim::confirm_dialog::{ConfirmAnswered, ConfirmDialog, ConfirmDialogRefs};
use bevy_pluim::icon_button::Tone;
use bevy_pluim::modal::{ModalRefs, ModalState};
use bevy_pluim::panel::PanelRefs;
use bevy_pluim::push_button::PushButton;

#[derive(Resource, Default)]
struct Answers(Vec<(Entity, bool)>);

fn app() -> (App, Entity, Entity) {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.init_resource::<Answers>();
    app.add_observer(
        |answered: On<ConfirmAnswered>, mut answers: ResMut<Answers>| {
            answers.0.push((answered.entity, answered.confirmed));
        },
    );
    let root = app.world_mut().spawn(Node::default()).id();
    let opener = app
        .world_mut()
        .spawn((PushButton::from_label("Open"), ChildOf(root)))
        .id();
    settle(&mut app);
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(opener, FocusCause::Navigated);
    (app, root, opener)
}

fn question() -> ConfirmDialog {
    ConfirmDialog::new(
        "Delete 3 trains?",
        "This cannot be undone.",
        "Delete",
        "Keep",
    )
}

fn open(app: &mut App, root: Entity, dialog: ConfirmDialog) -> (Entity, ConfirmDialogRefs) {
    let dialog = app.world_mut().spawn((dialog, ChildOf(root))).id();
    settle(app);
    (
        dialog,
        *app.world().get::<ConfirmDialogRefs>(dialog).unwrap(),
    )
}

fn focus_of(app: &App) -> Option<Entity> {
    app.world().get_resource::<InputFocus>().unwrap().get()
}

fn answers(app: &App) -> &[(Entity, bool)] {
    &app.world().get_resource::<Answers>().unwrap().0
}

fn state(app: &App, dialog: Entity) -> Option<&ModalState> {
    app.world().get::<ModalState>(dialog)
}

#[test]
fn each_button_and_escape_answer_once_close_and_return_the_focus() {
    let (mut app, root, opener) = app();
    let (dialog, refs) = open(&mut app, root, question());
    for (button, confirmed) in [
        (Some(refs.confirm()), true),
        (Some(refs.cancel()), false),
        (None, false),
    ] {
        app.world_mut().entity_mut(dialog).insert(ModalState::Open);
        settle(&mut app);
        app.world_mut()
            .get_resource_mut::<Answers>()
            .unwrap()
            .0
            .clear();
        match button {
            Some(button) => activate(&mut app, button),
            None => press_key_on(&mut app, KeyCode::Escape),
        }
        settle(&mut app);

        assert_eq!(answers(&app), [(dialog, confirmed)]);
        assert_eq!(state(&app, dialog), Some(&ModalState::Closed));
        assert_eq!(focus_of(&app), Some(opener));
    }
}

#[test]
fn two_answers_in_one_frame_count_once() {
    let (mut app, root, _) = app();
    let (dialog, refs) = open(&mut app, root, question());

    for button in [refs.confirm(), refs.cancel(), refs.confirm()] {
        app.world_mut()
            .commands()
            .trigger(bevy::ui_widgets::Activate { entity: button });
    }
    settle(&mut app);

    assert_eq!(answers(&app), [(dialog, true)]);
}

#[test]
fn a_dialog_the_app_closes_or_despawns_answers_nothing() {
    let (mut app, root, opener) = app();
    let (dialog, refs) = open(&mut app, root, question());

    app.world_mut()
        .entity_mut(dialog)
        .insert(ModalState::Closed);
    settle(&mut app);
    activate(&mut app, refs.confirm());
    settle(&mut app);
    app.world_mut().entity_mut(dialog).despawn();
    settle(&mut app);

    assert!(answers(&app).is_empty());
    assert_eq!(focus_of(&app), Some(opener));
}

#[test]
fn the_focus_starts_on_confirm_or_on_cancel_for_a_dangerous_action_and_enter_takes_it() {
    for (dialog, confirmed) in [(question(), true), (question().dangerous(), false)] {
        let (mut app, root, _) = app();
        let (dialog, refs) = open(&mut app, root, dialog);
        let expected = if confirmed {
            refs.confirm()
        } else {
            refs.cancel()
        };
        assert_eq!(focus_of(&app), Some(expected));

        press_key_on(&mut app, KeyCode::Enter);
        settle(&mut app);
        assert_eq!(answers(&app), [(dialog, confirmed)]);
    }
}

#[test]
fn only_the_confirm_button_of_a_dangerous_action_has_the_danger_tone() {
    let (mut app, root, _) = app();
    let (dialog, refs) = open(&mut app, root, question().dangerous());
    let button = |app: &App, e: Entity| app.world().get::<PushButton>(e).cloned();
    let delete = PushButton::from_label(question().confirm_label);
    let cancel = PushButton::from_label(question().cancel_label);
    assert_eq!(
        button(&app, refs.confirm()),
        Some(delete.clone().with_tone(Tone::Danger))
    );
    assert_eq!(button(&app, refs.cancel()), Some(cancel));

    app.world_mut().entity_mut(dialog).insert(question());
    settle(&mut app);
    assert_eq!(button(&app, refs.confirm()), Some(delete));
}

#[test]
fn the_top_of_two_dialogs_answers_first_and_the_focus_goes_back_down() {
    let (mut app, root, opener) = app();
    let (first, first_refs) = open(&mut app, root, question());
    let (second, second_refs) = open(&mut app, root, question().dangerous());
    assert_eq!(focus_of(&app), Some(second_refs.cancel()));

    press_key_on(&mut app, KeyCode::Escape);
    settle(&mut app);
    assert_eq!(answers(&app), [(second, false)]);
    assert_eq!(state(&app, first), Some(&ModalState::Open));
    assert_eq!(focus_of(&app), Some(first_refs.confirm()));

    press_key_on(&mut app, KeyCode::Enter);
    settle(&mut app);
    assert_eq!(answers(&app), [(second, false), (first, true)]);
    assert_eq!(focus_of(&app), Some(opener));
}

#[test]
fn a_focus_cleared_from_outside_returns_to_the_starting_button() {
    let (mut app, root, _) = app();
    let (_, refs) = open(&mut app, root, question().dangerous());

    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .clear();
    settle(&mut app);

    assert_eq!(focus_of(&app), Some(refs.cancel()));
}

#[test]
fn it_is_an_alert_dialog_named_by_its_title_and_described_by_its_text() {
    let (mut app, root, _) = app();
    let (dialog, _) = open(&mut app, root, question());
    let panel = app.world().get::<ModalRefs>(dialog).unwrap().panel();
    let title = app.world().get::<PanelRefs>(panel).unwrap().title();
    let node = accessibility_node_of(&app, panel);

    assert_eq!(node.role(), accesskit::Role::AlertDialog);
    assert!(node.is_modal());
    assert_eq!(node.labelled_by(), [accesskit::NodeId(title.to_bits())]);
    assert_eq!(node.description(), Some("This cannot be undone."));
    assert_eq!(
        app.world().get::<Text>(title).unwrap().0,
        "Delete 3 trains?"
    );
}

#[test]
fn inserting_it_again_changes_it_in_place() {
    let (mut app, root, _) = app();
    let (dialog, refs) = open(&mut app, root, question());
    let panel = app.world().get::<ModalRefs>(dialog).unwrap().panel();
    let footer = app.world().get::<PanelRefs>(panel).unwrap().footer();

    app.world_mut()
        .entity_mut(dialog)
        .insert(ConfirmDialog::new(
            "Remove the line?",
            "Its trains stay.",
            "Remove",
            "Back",
        ));
    settle(&mut app);

    assert_eq!(app.world().get::<ConfirmDialogRefs>(dialog), Some(&refs));
    assert_eq!(
        app.world().get::<Text>(refs.text()).unwrap().0,
        "Its trains stay."
    );
    assert_eq!(
        accessibility_node_of(&app, refs.confirm()).label(),
        Some("Remove")
    );
    assert_eq!(
        accessibility_node_of(&app, panel).description(),
        Some("Its trains stay.")
    );
    assert_eq!(app.world().get::<Children>(footer).unwrap().len(), 1);
}

#[test]
fn two_inserts_in_one_command_batch_build_one_set_of_parts() {
    let (mut app, root, _) = app();
    let dialog = app.world_mut().spawn(ChildOf(root)).id();
    app.world_mut()
        .commands()
        .insert_batch([(dialog, question()), (dialog, question())]);
    settle(&mut app);

    let panel = app.world().get::<ModalRefs>(dialog).unwrap().panel();
    let parts = app.world().get::<PanelRefs>(panel).unwrap();
    assert_eq!(
        app.world().get::<Children>(parts.footer()).unwrap().len(),
        1
    );
    assert_eq!(app.world().get::<Children>(parts.body()).unwrap().len(), 1);
}
