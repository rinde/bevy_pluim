//! `text_field` tests.

use crate::helpers::{focus_text_input, headless_app_with, input_text, press_text_key};
use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::ui_widgets::Button;
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::text_field::{TextField, TextFieldChange, TextFieldCommit, TextFieldRefs};

#[derive(Resource, Default)]
struct TextFieldLog {
    changes: Vec<String>,
    commits: Vec<String>,
    bubbled_keys: Vec<KeyCode>,
}

fn text_field_app(value: &str) -> (App, Entity, Entity, Entity) {
    let mut app = headless_app_with(|app| {
        app.add_plugins((bevy::text::TextPlugin, bevy::ui_widgets::TextInputPlugin));
    });
    app.init_resource::<TextFieldLog>();
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.world_mut().spawn(Camera2d);
    let root = app
        .world_mut()
        .spawn(Node::default())
        .observe(
            |key: On<bevy::input_focus::FocusedInput<bevy::input::keyboard::KeyboardInput>>,
             mut log: ResMut<TextFieldLog>| {
                log.bubbled_keys.push(key.event().input.key_code);
            },
        )
        .id();
    let field = app
        .world_mut()
        .spawn((TextField::new(value), ChildOf(root)))
        .observe(
            |change: On<TextFieldChange>, mut log: ResMut<TextFieldLog>| {
                log.changes.push(change.value.clone());
            },
        )
        .observe(
            |commit: On<TextFieldCommit>, mut log: ResMut<TextFieldLog>| {
                log.commits.push(commit.value.clone());
            },
        )
        .id();
    for _ in 0..3 {
        app.update();
    }
    let input = app
        .world()
        .entity(field)
        .get::<TextFieldRefs>()
        .unwrap()
        .input();
    (app, window, field, input)
}

#[test]
fn inserting_a_new_text_field_sets_the_text_without_a_change_event() {
    let (mut app, _, field, input) = text_field_app("alpha");
    assert_eq!(input_text(&app, input), "alpha");
    app.world_mut()
        .entity_mut(field)
        .insert(TextField::new("beta").with_placeholder("Name"));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(input_text(&app, input), "beta");
    let log = app.world().get_resource::<TextFieldLog>().unwrap();
    assert!(log.changes.is_empty(), "set by the app: {:?}", log.changes);
    assert!(log.commits.is_empty());
}

#[test]
fn enter_and_numpad_enter_commit_the_text_and_stop_there() {
    use bevy::input::keyboard::Key;
    for (key_code, key) in [
        (KeyCode::Enter, Key::Enter),
        (KeyCode::NumpadEnter, Key::Enter),
    ] {
        let (mut app, window, _, input) = text_field_app("alpha");
        focus_text_input(&mut app, input);
        press_text_key(&mut app, window, key_code, key);
        let log = app.world().get_resource::<TextFieldLog>().unwrap();
        assert_eq!(log.commits, vec!["alpha"], "{key_code:?} commits");
        assert!(log.bubbled_keys.is_empty(), "{key_code:?} stops");
        assert_eq!(
            app.world().get_resource::<InputFocus>().unwrap().get(),
            None
        );
    }
}

#[test]
fn tab_commits_the_text_even_when_it_did_not_change() {
    use bevy::input::keyboard::Key;
    let (mut app, window, field, input) = text_field_app("alpha");
    app.world_mut()
        .spawn((Node::default(), Button, TabIndex(1), ChildOf(field)));
    focus_text_input(&mut app, input);
    press_text_key(&mut app, window, KeyCode::Tab, Key::Tab);
    let log = app.world().get_resource::<TextFieldLog>().unwrap();
    assert_eq!(log.commits, vec!["alpha"]);
    assert!(log.changes.is_empty());
    assert_ne!(
        app.world().get_resource::<InputFocus>().unwrap().get(),
        Some(input)
    );
}

#[test]
fn escape_puts_the_text_back_without_a_commit_and_stops_like_enter() {
    use bevy::input::keyboard::Key;
    let (mut app, window, _, input) = text_field_app("alpha");
    focus_text_input(&mut app, input);
    app.world_mut()
        .entity_mut(input)
        .get_mut::<bevy::text::EditableText>()
        .unwrap()
        .queue_edit(bevy::text::TextEdit::Insert("!".into()));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(input_text(&app, input), "alpha!");
    assert_eq!(
        app.world().get_resource::<TextFieldLog>().unwrap().changes,
        vec!["alpha!"]
    );
    press_text_key(&mut app, window, KeyCode::Escape, Key::Escape);
    assert_eq!(input_text(&app, input), "alpha");
    let log = app.world().get_resource::<TextFieldLog>().unwrap();
    assert!(log.commits.is_empty(), "Escape does not commit");
    assert!(log.bubbled_keys.is_empty(), "Escape stops like Enter");
    assert_eq!(
        app.world().get_resource::<InputFocus>().unwrap().get(),
        None
    );
}
