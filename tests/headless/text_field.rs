//! `text_field` tests.

use crate::helpers::{focus_text_input, headless_app_with, input_text, press_text_key};
use accesskit::{Invalid, Role};
use bevy::a11y::AccessibilityNode;
use bevy::clipboard::{Clipboard, ClipboardRead};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::text::{EditableText, TextEdit};
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Button;
use bevy::window::{Ime, PrimaryWindow, Window};
use bevy_pluim::text_field::{
    TextField, TextFieldChange, TextFieldCommit, TextFieldError, TextFieldRefs,
};
use bevy_pluim::theme::Theme;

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
            |key: On<bevy::input_focus::FocusedInput<KeyboardInput>>,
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
    let (mut app, window, _, input) = text_field_app("alpha");
    focus_text_input(&mut app, input);
    app.world_mut()
        .entity_mut(input)
        .get_mut::<EditableText>()
        .unwrap()
        .queue_edit(TextEdit::Insert("!".into()));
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

fn input_is_unfocusable(app: &App, input: Entity) -> bool {
    let input = app.world().entity(input);
    input.contains::<InteractionDisabled>()
        && !input.contains::<TabIndex>()
        && input.get::<bevy::text::TextReadWriteMode>()
            == Some(&bevy::text::TextReadWriteMode::Static)
}

fn text_field_colors(app: &App, field: Entity) -> (Color, Color, Color) {
    let world = app.world();
    let refs = *world.get::<TextFieldRefs>(field).unwrap();
    (
        world.get::<TextColor>(refs.input()).unwrap().0,
        world.get::<TextColor>(refs.placeholder()).unwrap().0,
        world.get::<ImageNode>(refs.icon().unwrap()).unwrap().color,
    )
}

fn type_and_compose(app: &mut App, window: Entity) {
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::KeyX,
        logical_key: Key::Character("x".into()),
        state: ButtonState::Pressed,
        text: Some("x".into()),
        repeat: false,
        window,
    });
    app.world_mut().write_message(Ime::Commit {
        window,
        value: "y".into(),
    });
    for _ in 0..3 {
        app.update();
    }
}

#[test]
fn a_disabled_text_field_blocks_editing_and_dims_until_it_is_enabled() {
    let (mut app, window, field, input) = text_field_app("alpha");
    let icon = Handle::<Image>::default();
    app.world_mut()
        .entity_mut(field)
        .insert(TextField::new("alpha").with_icon(icon));
    app.update();
    let enabled_colors = text_field_colors(&app, field);

    app.world_mut()
        .entity_mut(field)
        .insert(InteractionDisabled);
    app.update();
    app.update();
    let theme = app.world().get_resource::<Theme>().unwrap();
    let dimmed = theme.colors().text_disabled;
    assert!(input_is_unfocusable(&app, input));
    assert_eq!(text_field_colors(&app, field), (dimmed, dimmed, dimmed));
    focus_text_input(&mut app, input);
    type_and_compose(&mut app, window);
    assert_eq!(input_text(&app, input), "alpha");

    app.world_mut()
        .entity_mut(field)
        .remove::<InteractionDisabled>();
    app.update();
    app.update();
    assert_eq!(text_field_colors(&app, field), enabled_colors);
    let entity = app.world().entity(input);
    assert!(!entity.contains::<InteractionDisabled>());
    assert_eq!(entity.get::<TabIndex>().unwrap().0, 0);
    focus_text_input(&mut app, input);
    type_and_compose(&mut app, window);
    let text = input_text(&app, input);
    assert!(text.contains('x') && text.contains('y'), "{text}");
}

#[test]
fn a_text_field_disabled_while_focused_lets_go_without_a_commit() {
    let (mut app, window, field, input) = text_field_app("alpha");
    focus_text_input(&mut app, input);
    type_and_compose(&mut app, window);
    let typed = input_text(&app, input);
    app.world_mut()
        .entity_mut(field)
        .insert(InteractionDisabled);
    for _ in 0..3 {
        app.update();
    }
    assert_ne!(
        app.world().get_resource::<InputFocus>().unwrap().get(),
        Some(input)
    );
    assert_eq!(input_text(&app, input), typed);
    assert!(
        app.world()
            .get_resource::<TextFieldLog>()
            .unwrap()
            .commits
            .is_empty()
    );
}

#[test]
fn a_text_field_disabled_when_spawned_is_disabled() {
    let (mut app, window, _, _) = text_field_app("alpha");
    let field = app
        .world_mut()
        .spawn((InteractionDisabled, TextField::new("beta")))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
    assert!(input_is_unfocusable(&app, input));
    let dimmed = app
        .world()
        .get_resource::<Theme>()
        .unwrap()
        .colors()
        .text_disabled;
    assert_eq!(app.world().get::<TextColor>(input).unwrap().0, dimmed);
    focus_text_input(&mut app, input);
    type_and_compose(&mut app, window);
    assert_eq!(input_text(&app, input), "beta");
}

#[test]
fn enabling_a_text_field_that_was_never_disabled_leaves_its_input_alone() {
    let (mut app, _, field, input) = text_field_app("alpha");
    app.world_mut()
        .entity_mut(input)
        .insert(bevy::text::TextReadWriteMode::ReadOnly);
    app.world_mut()
        .entity_mut(field)
        .insert(TextField::new("beta"));
    app.update();
    assert_eq!(
        app.world().get::<bevy::text::TextReadWriteMode>(input),
        Some(&bevy::text::TextReadWriteMode::ReadOnly)
    );
}

fn error_message(app: &App, field: Entity) -> Option<Entity> {
    app.world().get::<TextFieldRefs>(field).unwrap().error()
}

fn shown_error(app: &App, field: Entity) -> Option<String> {
    let message = error_message(app, field)?;
    Some(app.world().get::<Text>(message).unwrap().0.clone())
}

fn invalid_and_description(app: &App, input: Entity) -> (Option<Invalid>, Option<String>) {
    let node = app.world().get::<AccessibilityNode>(input).unwrap();
    (node.invalid(), node.description().map(str::to_owned))
}

fn update_thrice(app: &mut App) {
    for _ in 0..3 {
        app.update();
    }
}

fn type_text(app: &mut App, window: Entity, text: &str) {
    for c in text.chars() {
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyA,
            logical_key: Key::Character(c.to_string().into()),
            state: ButtonState::Pressed,
            text: Some(c.to_string().into()),
            repeat: false,
            window,
        });
        app.update();
    }
    app.update();
}

fn paste(app: &mut App, input: Entity, text: &str) {
    app.world_mut()
        .get_resource_mut::<Clipboard>()
        .unwrap()
        .set_text(text)
        .unwrap();
    app.world_mut()
        .get_mut::<EditableText>(input)
        .unwrap()
        .queue_edit(TextEdit::Paste);
    for _ in 0..3 {
        app.update();
    }
}

#[test]
fn a_text_field_error_is_shown_changed_and_removed_without_touching_text_caret_or_focus() {
    let (mut app, window, field, input) = text_field_app("alpha");
    focus_text_input(&mut app, input);
    press_text_key(&mut app, window, KeyCode::ArrowLeft, Key::ArrowLeft);
    let caret = |app: &App| {
        let editable = app.world().get::<EditableText>(input).unwrap();
        format!("{:?}", editable.editor.raw_selection())
    };
    let before = caret(&app);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();

    for message in [Some("Enter a name"), Some("Enter another name"), None] {
        match message {
            Some(message) => {
                app.world_mut()
                    .entity_mut(field)
                    .insert(TextFieldError::new(message));
            }
            None => {
                app.world_mut().entity_mut(field).remove::<TextFieldError>();
            }
        }
        update_thrice(&mut app);

        assert_eq!(shown_error(&app, field).as_deref(), message);
        assert_eq!(
            invalid_and_description(&app, input),
            (message.map(|_| Invalid::True), message.map(str::to_owned))
        );
        let border = app.world().get::<BorderColor>(field).unwrap();
        let wanted = if message.is_some() {
            colors.warning_border
        } else {
            colors.border
        };
        assert_eq!(*border, BorderColor::all(wanted));
        assert_eq!(input_text(&app, input), "alpha");
        assert_eq!(caret(&app), before);
        assert_eq!(
            app.world().get_resource::<InputFocus>().unwrap().get(),
            Some(input)
        );
    }
    let log = app.world().get_resource::<TextFieldLog>().unwrap();
    assert!(log.changes.is_empty() && log.commits.is_empty());
}

#[test]
fn a_text_field_error_takes_one_message_and_gives_back_the_margin_of_the_app() {
    let (mut app, _, field, _) = text_field_app("");
    app.world_mut()
        .get_mut::<Node>(field)
        .unwrap()
        .margin
        .bottom = Val::Px(7.0);
    for message in ["One", "Two"] {
        app.world_mut()
            .entity_mut(field)
            .insert(TextFieldError::new(message));
        update_thrice(&mut app);
    }
    let messages = app
        .world()
        .get::<Children>(field)
        .unwrap()
        .iter()
        .filter(|&child| {
            app.world().get::<Name>(child).map(Name::as_str) == Some("TextFieldErrorMessage")
        })
        .count();
    assert_eq!(messages, 1);
    let message = error_message(&app, field).unwrap();

    app.world_mut().entity_mut(field).remove::<TextFieldError>();
    update_thrice(&mut app);
    assert!(app.world().get_entity(message).is_err());
    assert_eq!(
        app.world().get::<Node>(field).unwrap().margin.bottom,
        Val::Px(7.0)
    );
}

#[test]
fn a_text_field_error_inserted_with_its_field_is_shown_in_either_order() {
    let (mut app, _, _, _) = text_field_app("");
    let fields = [
        app.world_mut()
            .spawn((TextField::new(""), TextFieldError::new("Wrong")))
            .id(),
        app.world_mut()
            .spawn((TextFieldError::new("Wrong"), TextField::new("")))
            .id(),
    ];
    let before_the_field = app.world_mut().spawn(TextFieldError::new("Wrong")).id();
    app.world_mut()
        .entity_mut(before_the_field)
        .insert(TextField::new(""));
    update_thrice(&mut app);
    for field in fields.into_iter().chain([before_the_field]) {
        assert_eq!(shown_error(&app, field).as_deref(), Some("Wrong"));
        let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
        assert_eq!(
            invalid_and_description(&app, input),
            (Some(Invalid::True), Some("Wrong".to_owned()))
        );
    }
}

#[test]
fn a_text_field_error_stays_through_a_new_text_field_and_despawns_with_the_field() {
    let (mut app, _, field, _) = text_field_app("alpha");
    app.world_mut()
        .entity_mut(field)
        .insert(TextFieldError::new("Wrong"));
    update_thrice(&mut app);
    let message = error_message(&app, field).unwrap();
    app.world_mut()
        .entity_mut(field)
        .insert(TextField::new("beta"));
    update_thrice(&mut app);
    assert_eq!(error_message(&app, field), Some(message));

    app.world_mut().entity_mut(field).despawn();
    update_thrice(&mut app);
    assert!(app.world().get_entity(message).is_err());
}

#[test]
fn a_text_field_without_an_error_leaves_the_invalid_mark_of_the_app() {
    let (mut app, _, _, input) = text_field_app("alpha");
    let mut node = app.world_mut().get_mut::<AccessibilityNode>(input).unwrap();
    node.set_invalid(Invalid::Spelling);
    node.set_description("Check the spelling");
    update_thrice(&mut app);
    assert_eq!(
        invalid_and_description(&app, input),
        (
            Some(Invalid::Spelling),
            Some("Check the spelling".to_owned())
        )
    );
}

fn changes(app: &App) -> &[String] {
    &app.world().get_resource::<TextFieldLog>().unwrap().changes
}

fn replace_field(app: &mut App, field: Entity, value: TextField) {
    app.world_mut().entity_mut(field).insert(value);
    for _ in 0..3 {
        app.update();
    }
}

fn limited(value: &str) -> TextField {
    TextField::new(value)
        .with_max_characters(3)
        .with_filter(|c| c.is_ascii_digit())
}

#[test]
fn typing_respects_the_limits_of_a_text_field() {
    let (mut app, window, field, input) = text_field_app("");
    replace_field(&mut app, field, limited(""));
    focus_text_input(&mut app, input);
    type_text(&mut app, window, "1a234");
    assert_eq!(input_text(&app, input), "123");
    assert_eq!(changes(&app), ["1", "12", "123"]);
}

#[test]
fn pasting_respects_the_limits_of_a_text_field() {
    let (mut app, _, field, input) = text_field_app("");
    replace_field(&mut app, field, limited(""));
    focus_text_input(&mut app, input);
    for refused in ["1234", "1a"] {
        paste(&mut app, input, refused);
        assert_eq!(input_text(&app, input), "", "{refused}");
        assert!(changes(&app).is_empty(), "{refused}: {:?}", changes(&app));
    }
    paste(&mut app, input, "123");
    assert_eq!(input_text(&app, input), "123");
    assert_eq!(changes(&app), ["123"]);
}

#[test]
fn a_paste_into_a_field_of_one_line_turns_line_breaks_into_spaces() {
    for (pasted, shown) in [
        ("one\ntwo", "one two"),
        ("one\r\ntwo\rthree", "one two three"),
        ("one\n\ntwo", "one  two"),
        ("one\u{2028}two\u{2029}three", "one two three"),
        ("\r\none\r\n", "one"),
    ] {
        let (mut app, window, _, input) = text_field_app("");
        focus_text_input(&mut app, input);
        app.world_mut()
            .get_resource_mut::<Clipboard>()
            .unwrap()
            .set_text(pasted)
            .unwrap();
        press_with_held(
            &mut app,
            window,
            (KeyCode::ControlLeft, Key::Control),
            KeyCode::KeyV,
            Key::Character("v".into()),
        );
        assert_eq!(input_text(&app, input), shown, "{pasted:?}");
        assert_eq!(changes(&app), [shown], "{pasted:?}");
        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .clear();
        app.update();
        assert_eq!(log(&app).commits, [shown], "{pasted:?}");
    }
}

#[test]
fn a_paste_into_a_field_of_one_line_is_joined_before_the_limits_are_checked() {
    let (mut app, _, field, input) = text_field_app("");
    replace_field(&mut app, field, limited(""));
    focus_text_input(&mut app, input);
    paste(&mut app, input, "123\n");
    assert_eq!(input_text(&app, input), "123");
}

#[test]
fn a_paste_into_a_field_of_one_line_that_arrives_later_is_joined() {
    let (mut app, _, _, input) = text_field_app("");
    focus_text_input(&mut app, input);
    // As the web leaves a read that Bevy has yet to insert.
    app.world_mut()
        .get_mut::<EditableText>(input)
        .unwrap()
        .pending_paste = Some(ClipboardRead::Ready(Ok("one\ntwo".into())));
    app.update();
    assert_eq!(input_text(&app, input), "one two");
}

#[test]
fn a_value_that_breaks_a_limit_is_shown_as_it_is_and_escape_restores_it() {
    let (mut app, window, field, input) = text_field_app("");
    replace_field(&mut app, field, limited("abcde"));
    assert_eq!(input_text(&app, input), "abcde");
    assert!(changes(&app).is_empty());
    focus_text_input(&mut app, input);
    type_text(&mut app, window, "1");
    assert_eq!(input_text(&app, input), "abcde", "no room to insert");

    press_text_key(&mut app, window, KeyCode::Escape, Key::Escape);
    replace_field(&mut app, field, limited("ab"));
    focus_text_input(&mut app, input);
    type_text(&mut app, window, "1");
    assert_eq!(input_text(&app, input), "ab1");
    press_text_key(&mut app, window, KeyCode::Escape, Key::Escape);
    assert_eq!(input_text(&app, input), "ab");
}

#[test]
fn a_new_text_field_changes_and_takes_off_the_limits() {
    let (mut app, window, field, input) = text_field_app("");
    replace_field(&mut app, field, limited(""));
    focus_text_input(&mut app, input);
    type_text(&mut app, window, "1234a");
    assert_eq!(input_text(&app, input), "123");

    let wider = TextField::new("123")
        .with_max_characters(4)
        .with_filter(char::is_alphanumeric);
    replace_field(&mut app, field, wider);
    type_text(&mut app, window, "-ab");
    assert_eq!(input_text(&app, input), "123a");

    replace_field(&mut app, field, TextField::new("123a"));
    type_text(&mut app, window, "-b");
    assert_eq!(input_text(&app, input), "123a-b");
}

fn press_with_held(
    app: &mut App,
    window: Entity,
    held: (KeyCode, Key),
    key_code: KeyCode,
    key: Key,
) {
    press_text_key(app, window, held.0, held.1.clone());
    press_text_key(app, window, key_code, key);
    app.world_mut().write_message(KeyboardInput {
        key_code: held.0,
        logical_key: held.1,
        state: ButtonState::Released,
        text: None,
        repeat: false,
        window,
    });
    app.update();
}

/// A focused four-line field holding `value`.
fn multi_line_app(value: &str) -> (App, Entity, Entity, Entity) {
    let (mut app, window, field, input) = text_field_app(value);
    app.world_mut()
        .entity_mut(field)
        .insert(TextField::new(value).with_lines(4));
    for _ in 0..3 {
        app.update();
    }
    focus_text_input(&mut app, input);
    (app, window, field, input)
}

fn type_char(app: &mut App, window: Entity, character: &str) {
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::KeyX,
        logical_key: Key::Character(character.into()),
        state: ButtonState::Pressed,
        text: Some(character.into()),
        repeat: false,
        window,
    });
    for _ in 0..3 {
        app.update();
    }
}

fn log(app: &App) -> &TextFieldLog {
    app.world().get_resource::<TextFieldLog>().unwrap()
}

fn focused(app: &App) -> Option<Entity> {
    app.world().get_resource::<InputFocus>().unwrap().get()
}

#[test]
fn enter_with_or_without_shift_starts_a_line_in_a_field_of_several_lines() {
    for (key_code, shift) in [
        (KeyCode::Enter, false),
        (KeyCode::NumpadEnter, false),
        (KeyCode::Enter, true),
    ] {
        let (mut app, window, _, input) = multi_line_app("alpha");
        if shift {
            let held = (KeyCode::ShiftLeft, Key::Shift);
            press_with_held(&mut app, window, held, key_code, Key::Enter);
        } else {
            press_text_key(&mut app, window, key_code, Key::Enter);
        }
        type_char(&mut app, window, "b");
        assert_eq!(input_text(&app, input), "alpha\nb", "{key_code:?} {shift}");
        assert_eq!(log(&app).changes, ["alpha\n", "alpha\nb"]);
        assert!(log(&app).commits.is_empty());
        assert_eq!(focused(&app), Some(input));
    }
}

#[test]
fn control_or_command_enter_commits_a_field_of_several_lines_and_stops_there() {
    for held in [
        (KeyCode::ControlLeft, Key::Control),
        (KeyCode::SuperLeft, Key::Super),
    ] {
        let (mut app, window, _, input) = multi_line_app("alpha\nbeta");
        press_with_held(&mut app, window, held, KeyCode::Enter, Key::Enter);
        assert_eq!(input_text(&app, input), "alpha\nbeta");
        assert_eq!(log(&app).commits, ["alpha\nbeta"]);
        assert!(!log(&app).bubbled_keys.contains(&KeyCode::Enter));
        assert_eq!(focused(&app), None);
    }
}

#[test]
fn pasted_line_breaks_are_kept_and_committed_on_leaving() {
    let (mut app, window, _, input) = multi_line_app("");
    app.world_mut()
        .get_resource_mut::<Clipboard>()
        .unwrap()
        .set_text("one\ntwo\nthree")
        .unwrap();
    let held = (KeyCode::ControlLeft, Key::Control);
    press_with_held(
        &mut app,
        window,
        held,
        KeyCode::KeyV,
        Key::Character("v".into()),
    );
    assert_eq!(input_text(&app, input), "one\ntwo\nthree");
    assert_eq!(log(&app).changes, ["one\ntwo\nthree"]);
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .clear();
    app.update();
    assert_eq!(log(&app).commits, ["one\ntwo\nthree"]);
}

#[test]
fn escape_restores_the_lines_of_a_text_field_without_a_commit() {
    let (mut app, window, _, input) = multi_line_app("alpha\nbeta");
    press_text_key(&mut app, window, KeyCode::Enter, Key::Enter);
    type_char(&mut app, window, "x");
    assert_eq!(input_text(&app, input), "alpha\nbeta\nx");
    press_text_key(&mut app, window, KeyCode::Escape, Key::Escape);
    assert_eq!(input_text(&app, input), "alpha\nbeta");
    assert!(log(&app).commits.is_empty());
    assert_eq!(focused(&app), None);
}

#[test]
fn a_disabled_text_field_of_several_lines_takes_no_new_line() {
    let (mut app, window, field, input) = multi_line_app("alpha");
    app.world_mut()
        .entity_mut(field)
        .insert(InteractionDisabled);
    app.update();
    focus_text_input(&mut app, input);
    press_text_key(&mut app, window, KeyCode::Enter, Key::Enter);
    let held = (KeyCode::ShiftLeft, Key::Shift);
    press_with_held(&mut app, window, held, KeyCode::Enter, Key::Enter);
    assert_eq!(input_text(&app, input), "alpha");
}

#[test]
fn the_lines_of_a_text_field_set_its_role_and_its_input() {
    let (mut app, _, field, input) = text_field_app("alpha");
    let role = |app: &App| app.world().get::<AccessibilityNode>(input).unwrap().role();
    let shown = |app: &App| {
        let editable = app.world().get::<EditableText>(input).unwrap();
        (editable.allow_newlines, editable.visible_lines)
    };
    assert_eq!(role(&app), Role::TextInput);
    assert_eq!(shown(&app), (false, Some(1.0)));
    for (lines, expected, allows) in [
        (4, Role::MultilineTextInput, true),
        (0, Role::TextInput, false),
    ] {
        app.world_mut()
            .entity_mut(field)
            .insert(TextField::new("alpha").with_lines(lines));
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(role(&app), expected);
        assert_eq!(shown(&app), (allows, Some(lines.max(1) as f32)));
    }
}
