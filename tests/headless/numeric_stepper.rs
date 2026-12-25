//! `numeric_stepper` tests.

use crate::helpers::{
    FakeHover, accessibility_node_of, activate, click_and_release, focus_text_input, give_width,
    headless_app, headless_app_with, is_hovered, label_of, pointer_location, press, press_and_drag,
    press_text_key, real_input, scrub_stepper_app, single_entity_with, tick, tools,
    write_fake_hover,
};
use bevy::a11y::AccessibilityNode;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::{FocusedInput, InputFocus};
use bevy::picking::backend::HitData;
use bevy::picking::cursor::OverrideCursor;
use bevy::picking::events::{Pointer, PointerDrag, PointerPress};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Activate;
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::color_palette::ColorPalette;
use bevy_pluim::color_push_button::ColorPushButton;
use bevy_pluim::combo::Combo;
use bevy_pluim::filter_chips::{Chip, FilterChips};
use bevy_pluim::icon_button::{IconButton, IconButtonSize};
use bevy_pluim::light_dark_toggle::LightDarkToggle;
use bevy_pluim::link::Link;
use bevy_pluim::list::List;
use bevy_pluim::numeric_stepper::{NumericStepper, Value, ValueRef};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::reveal::{RevealControl, RevealGroup};
use bevy_pluim::segmented_control::SegmentedControl;
use bevy_pluim::select::{Item, Selection};
use bevy_pluim::slider::Slider;
use bevy_pluim::tab_bar::TabBar;
use bevy_pluim::text_field::{TextField, TextFieldCommit, TextFieldRefs};
use bevy_pluim::theme::Theme;
use bevy_pluim::toolbar::{Toolbar, ToolbarStyle};

fn spawn_stepper(app: &mut App, initial: u8) -> (Entity, Entity, Entity) {
    let root = app.world_mut().spawn(Node::default()).id();
    let stepper = app
        .world_mut()
        .spawn((
            NumericStepper::default(),
            Value::new_u8(initial, 0, 3, 1).unwrap(),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    let children = app.world().entity(stepper).get::<Children>().unwrap();
    (stepper, children[1], children[3])
}

fn stepper_value(app: &App, stepper: Entity) -> u8 {
    app.world()
        .entity(stepper)
        .get::<Value>()
        .unwrap()
        .as_u8()
        .unwrap()
}

fn is_disabled(app: &App, button: Entity) -> bool {
    app.world().entity(button).contains::<InteractionDisabled>()
}

#[test]
fn activating_the_buttons_of_a_numeric_stepper_steps_its_value() {
    let mut app = headless_app();
    let (stepper, decrease, increase) = spawn_stepper(&mut app, 1);

    activate(&mut app, increase);
    assert_eq!(stepper_value(&app, stepper), 2);
    activate(&mut app, decrease);
    activate(&mut app, decrease);
    assert_eq!(stepper_value(&app, stepper), 0);
}

#[derive(Resource, Default)]
struct StepperChanges(Vec<u8>);

fn count_stepper_changes(app: &mut App) {
    app.init_resource::<StepperChanges>();
    app.add_observer(
        |change: On<bevy_pluim::numeric_stepper::ValueChange>, mut seen: ResMut<StepperChanges>| {
            seen.0.push(change.value.as_u8().unwrap());
        },
    );
}

#[test]
fn a_value_change_is_sent_for_a_step_only_not_for_spawning_or_setting_the_value() {
    let mut app = headless_app();
    count_stepper_changes(&mut app);
    let (stepper, _, increase) = spawn_stepper(&mut app, 1);
    assert!(
        app.world()
            .get_resource::<StepperChanges>()
            .unwrap()
            .0
            .is_empty()
    );

    app.world_mut()
        .entity_mut(stepper)
        .insert(Value::new_u8(3, 0, 3, 1).unwrap());
    app.update();
    app.update();
    assert!(
        app.world()
            .get_resource::<StepperChanges>()
            .unwrap()
            .0
            .is_empty()
    );

    app.world_mut()
        .entity_mut(stepper)
        .insert(Value::new_u8(1, 0, 3, 1).unwrap());
    app.update();
    activate(&mut app, increase);
    assert_eq!(
        app.world().get_resource::<StepperChanges>().unwrap().0,
        vec![2]
    );
}

#[test]
fn a_stepper_without_a_value_or_with_a_value_ref_to_none_is_not_built_and_gets_no_default() {
    let mut app = headless_app();
    let bare = app.world_mut().spawn(NumericStepper::default()).id();
    let target = app.world_mut().spawn_empty().id();
    let dangling = app
        .world_mut()
        .spawn((NumericStepper::default(), ValueRef(target)))
        .id();
    app.update();
    app.update();
    for stepper in [bare, dangling] {
        assert!(app.world().entity(stepper).get::<Value>().is_none());
        assert!(app.world().entity(stepper).get::<Children>().is_none());
    }
}

fn level_text(value: &Value) -> String {
    match value.as_u8() {
        Some(0) => "Ground".to_string(),
        Some(level) => format!("+{level}"),
        None => String::new(),
    }
}

#[test]
fn a_numeric_stepper_shows_its_custom_format_and_updates_it_on_a_change() {
    let mut app = headless_app();
    let stepper = app
        .world_mut()
        .spawn((
            NumericStepper {
                format: level_text,
                decrease_name: "Lower the level".into(),
                increase_name: "Raise the level".into(),
                ..default()
            },
            Value::new_u8(0, 0, 14, 7).unwrap(),
        ))
        .id();
    app.update();
    app.update();
    let children: Vec<Entity> = app
        .world()
        .entity(stepper)
        .get::<Children>()
        .unwrap()
        .iter()
        .collect();
    let text = |app: &App| app.world().get::<Text>(children[2]).unwrap().0.clone();
    assert_eq!(text(&app), "Ground");
    assert_eq!(
        app.world().get::<IconButton>(children[1]).unwrap().name,
        "Lower the level"
    );
    assert_eq!(
        app.world().get::<IconButton>(children[3]).unwrap().name,
        "Raise the level"
    );

    activate(&mut app, children[3]);
    assert_eq!(text(&app), "+7");
    activate(&mut app, children[3]);
    assert_eq!(text(&app), "+14");
    assert!(is_disabled(&app, children[3]));
    activate(&mut app, children[1]);
    activate(&mut app, children[1]);
    assert_eq!(text(&app), "Ground");
    assert!(is_disabled(&app, children[1]));
}

fn stepper_label(app: &App, stepper: Entity) -> String {
    let children: Vec<Entity> = app
        .world()
        .entity(stepper)
        .get::<Children>()
        .unwrap()
        .iter()
        .collect();
    app.world().get::<Text>(children[2]).unwrap().0.clone()
}

fn stepper_spin_text(app: &App, stepper: Entity) -> Option<String> {
    app.world()
        .get::<AccessibilityNode>(stepper)
        .unwrap()
        .value()
        .map(ToString::to_string)
}

#[test]
fn an_external_value_change_updates_only_the_steppers_that_show_that_value() {
    let mut app = headless_app();
    let shared = app
        .world_mut()
        .spawn(Value::new_u8(1, 0, 9, 1).unwrap())
        .id();
    let mirror_a = app
        .world_mut()
        .spawn((NumericStepper::default(), ValueRef(shared)))
        .id();
    let mirror_b = app
        .world_mut()
        .spawn((NumericStepper::default(), ValueRef(shared)))
        .id();
    let (other, _, _) = spawn_stepper(&mut app, 3);
    app.update();
    app.update();
    assert_eq!(stepper_label(&app, mirror_a), "1");
    assert_eq!(stepper_label(&app, other), "3");

    app.world_mut()
        .entity_mut(shared)
        .get_mut::<Value>()
        .unwrap()
        .increment();
    app.update();
    app.update();
    for mirror in [mirror_a, mirror_b] {
        assert_eq!(stepper_label(&app, mirror), "2");
        assert_eq!(stepper_spin_text(&app, mirror).as_deref(), Some("2"));
    }
    assert_eq!(stepper_label(&app, other), "3");
}

#[test]
fn a_self_held_stepper_follows_an_external_change_of_its_own_value() {
    let mut app = headless_app();
    let (stepper, decrease, increase) = spawn_stepper(&mut app, 0);
    app.update();
    app.update();
    assert!(is_disabled(&app, decrease));
    app.world_mut()
        .entity_mut(stepper)
        .get_mut::<Value>()
        .unwrap()
        .increment();
    app.update();
    app.update();
    assert_eq!(stepper_label(&app, stepper), "1");
    assert_eq!(stepper_spin_text(&app, stepper).as_deref(), Some("1"));
    assert!(!is_disabled(&app, decrease));
    assert!(!is_disabled(&app, increase));
}

#[test]
fn the_buttons_and_fill_of_every_mirror_follow_a_shared_value_to_its_limits() {
    let mut app = headless_app();
    let shared = app
        .world_mut()
        .spawn(Value::new_u8(0, 0, 2, 1).unwrap())
        .id();
    let mirrors: Vec<Entity> = (0..3)
        .map(|_| {
            app.world_mut()
                .spawn((NumericStepper::default(), ValueRef(shared)))
                .id()
        })
        .collect();
    app.update();
    app.update();
    let parts = |app: &App, mirror: Entity| -> Vec<Entity> {
        app.world()
            .get::<Children>(mirror)
            .unwrap()
            .iter()
            .collect()
    };
    let fill_width = |app: &App, mirror: Entity| {
        let track = parts(app, mirror)[0];
        let fill = app.world().get::<Children>(track).unwrap()[0];
        app.world().get::<Node>(fill).unwrap().width
    };
    for mirror in &mirrors {
        assert!(is_disabled(&app, parts(&app, *mirror)[1]));
        assert!(!is_disabled(&app, parts(&app, *mirror)[3]));
        assert_eq!(fill_width(&app, *mirror), Val::Percent(0.0));
    }
    for _ in 0..2 {
        app.world_mut()
            .entity_mut(shared)
            .get_mut::<Value>()
            .unwrap()
            .increment();
    }
    app.update();
    app.update();
    for mirror in &mirrors {
        assert!(!is_disabled(&app, parts(&app, *mirror)[1]));
        assert!(is_disabled(&app, parts(&app, *mirror)[3]));
        assert_eq!(fill_width(&app, *mirror), Val::Percent(100.0));
        assert_eq!(stepper_label(&app, *mirror), "2");
    }
}

#[test]
fn a_stepper_pointed_at_another_value_stops_following_the_old_one() {
    let mut app = headless_app();
    let first = app
        .world_mut()
        .spawn(Value::new_u8(1, 0, 9, 1).unwrap())
        .id();
    let second = app
        .world_mut()
        .spawn(Value::new_u8(7, 0, 9, 1).unwrap())
        .id();
    let mirror = app
        .world_mut()
        .spawn((NumericStepper::default(), ValueRef(first)))
        .id();
    app.update();
    app.update();
    app.world_mut()
        .entity_mut(mirror)
        .insert((NumericStepper::default(), ValueRef(second)));
    app.world_mut()
        .entity_mut(second)
        .get_mut::<Value>()
        .unwrap()
        .increment();
    app.update();
    app.update();
    assert_eq!(stepper_label(&app, mirror), "8");
    app.world_mut()
        .entity_mut(first)
        .get_mut::<Value>()
        .unwrap()
        .increment();
    app.update();
    app.update();
    assert_eq!(stepper_label(&app, mirror), "8");
}

#[test]
fn one_arrow_key_steps_a_reinserted_numeric_stepper_once() {
    let mut app = headless_app();
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let (stepper, _, _) = spawn_stepper(&mut app, 0);
    app.world_mut()
        .entity_mut(stepper)
        .insert(NumericStepper::default());
    app.update();
    app.update();
    app.world_mut()
        .insert_resource(InputFocus::from_entity(stepper));

    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::ArrowUp,
        logical_key: Key::ArrowUp,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window,
    });
    app.update();
    app.update();

    assert_eq!(stepper_value(&app, stepper), 1);
}

fn child_names(app: &App, entity: Entity) -> Vec<String> {
    app.world()
        .entity(entity)
        .get::<Children>()
        .map_or_default(|children| {
            children
                .iter()
                .map(|child| {
                    app.world()
                        .entity(child)
                        .get::<Name>()
                        .map_or_default(ToString::to_string)
                })
                .collect()
        })
}

#[test]
fn inserting_a_numeric_stepper_keeps_app_children_at_first_and_every_later_insert() {
    let mut app = headless_app();
    let stepper = app
        .world_mut()
        .spawn(Value::new_u8(1, 0, 3, 1).unwrap())
        .id();
    let mine = app
        .world_mut()
        .spawn((Name::new("Mine"), ChildOf(stepper)))
        .id();
    app.world_mut()
        .entity_mut(stepper)
        .insert(NumericStepper::default());
    app.update();
    app.update();
    let first = child_names(&app, stepper);
    assert_eq!(first.len(), 5);
    assert!(first.contains(&"Mine".to_owned()));

    for _ in 0..3 {
        app.world_mut()
            .entity_mut(stepper)
            .insert(NumericStepper::default());
    }
    let late = app
        .world_mut()
        .spawn((Name::new("Late"), ChildOf(stepper)))
        .id();
    app.update();
    app.update();
    app.world_mut()
        .entity_mut(stepper)
        .insert(NumericStepper::default());
    app.update();
    app.update();

    let names = child_names(&app, stepper);
    assert_eq!(names.len(), 6, "{names:?}");
    for kept in ["Mine", "Late"] {
        assert_eq!(names.iter().filter(|n| *n == kept).count(), 1);
    }
    for part in ["ScrubTrack", "Decrease", "Value", "Increase"] {
        assert_eq!(names.iter().filter(|n| *n == part).count(), 1, "{part}");
    }
    assert!(app.world().get_entity(mine).is_ok());
    assert!(app.world().get_entity(late).is_ok());
    assert_eq!(app.world().get::<ChildOf>(mine).map(|c| c.0), Some(stepper));
}

#[test]
fn a_numeric_stepper_button_at_its_bound_is_disabled_until_the_value_moves() {
    let mut app = headless_app();
    let (stepper, decrease, increase) = spawn_stepper(&mut app, 0);

    assert!(is_disabled(&app, decrease), "at the minimum");
    assert!(!is_disabled(&app, increase));

    activate(&mut app, increase);
    assert!(!is_disabled(&app, decrease));
    activate(&mut app, increase);
    activate(&mut app, increase);
    assert_eq!(stepper_value(&app, stepper), 3);
    assert!(is_disabled(&app, increase), "at the maximum");
    assert!(!is_disabled(&app, decrease));

    press(&mut app, increase);
    click_and_release(&mut app, increase);
    assert_eq!(
        stepper_value(&app, stepper),
        3,
        "a disabled button does not step"
    );

    activate(&mut app, decrease);
    assert!(!is_disabled(&app, increase));
}

#[test]
fn a_numeric_stepper_shows_a_resize_cursor_and_a_text_cursor_on_its_value() {
    use bevy::picking::cursor::EntityCursor;
    use bevy::window::SystemCursorIcon;

    let mut app = headless_app();
    let (stepper, _, _) = spawn_stepper(&mut app, 1);
    let label = app.world().entity(stepper).get::<Children>().unwrap()[2];

    let cursor =
        |app: &App, entity: Entity| app.world().entity(entity).get::<EntityCursor>().cloned();
    assert_eq!(
        cursor(&app, stepper),
        Some(EntityCursor::System(SystemCursorIcon::ColResize)),
        "a drag anywhere on the stepper scrubs it"
    );
    assert_eq!(
        cursor(&app, label),
        Some(EntityCursor::System(SystemCursorIcon::Text)),
        "a click on the value opens the editor"
    );

    click_and_release(&mut app, label);
    app.update();
    let editor = single_entity_with::<TextField>(&mut app);
    assert_eq!(
        cursor(&app, editor),
        Some(EntityCursor::System(SystemCursorIcon::Text)),
        "the open editor is a text field"
    );
}

#[test]
fn a_numeric_stepper_is_a_spin_button_with_numeric_bounds_and_step() {
    let mut app = headless_app();
    let (stepper, _, increase) = spawn_stepper(&mut app, 1);

    let node = app
        .world()
        .entity(stepper)
        .get::<AccessibilityNode>()
        .unwrap();
    assert_eq!(node.role(), accesskit::Role::SpinButton);
    assert_eq!(node.numeric_value(), Some(1.0));
    assert_eq!(node.min_numeric_value(), Some(0.0));
    assert_eq!(node.max_numeric_value(), Some(3.0));
    assert_eq!(node.numeric_value_step(), Some(1.0));
    assert_eq!(node.value(), Some("1"));
    assert_eq!(node.label(), None);

    activate(&mut app, increase);
    let node = app
        .world()
        .entity(stepper)
        .get::<AccessibilityNode>()
        .unwrap();
    assert_eq!(node.numeric_value(), Some(2.0));
    assert_eq!(node.value(), Some("2"));
}

fn spawn_stepper_of(app: &mut App, value: Value) -> (Entity, Entity, Entity) {
    let stepper = app
        .world_mut()
        .spawn((NumericStepper::default(), value))
        .id();
    app.update();
    app.update();
    let children = app.world().entity(stepper).get::<Children>().unwrap();
    (stepper, children[1], children[3])
}

#[test]
fn a_stepper_with_equal_bounds_disables_both_buttons_and_reports_its_numbers() {
    let mut app = headless_app();
    let (stepper, decrease, increase) =
        spawn_stepper_of(&mut app, Value::new_u8(5, 5, 5, 1).unwrap());

    assert!(is_disabled(&app, decrease));
    assert!(is_disabled(&app, increase));
    let node = app
        .world()
        .entity(stepper)
        .get::<AccessibilityNode>()
        .unwrap();
    assert_eq!(node.numeric_value(), Some(5.0));
    assert_eq!(node.min_numeric_value(), Some(5.0));
    assert_eq!(node.max_numeric_value(), Some(5.0));
    assert_eq!(node.numeric_value_step(), Some(1.0));
    assert_eq!(node.value(), Some("5"));
}

#[test]
fn a_stepper_with_a_step_larger_than_its_range_disables_both_buttons() {
    let mut app = headless_app();
    let (stepper, decrease, increase) =
        spawn_stepper_of(&mut app, Value::new_u16(2, 0, 3, 10).unwrap());

    assert!(is_disabled(&app, decrease));
    assert!(is_disabled(&app, increase));
    let node = app
        .world()
        .entity(stepper)
        .get::<AccessibilityNode>()
        .unwrap();
    assert_eq!(node.numeric_value(), Some(2.0));
    assert_eq!(node.min_numeric_value(), Some(0.0));
    assert_eq!(node.max_numeric_value(), Some(3.0));
    assert_eq!(node.numeric_value_step(), Some(10.0));

    let (_, decrease, increase) =
        spawn_stepper_of(&mut app, Value::new_f32(0.5, 0.0, 1.0, 2.0).unwrap());
    assert!(is_disabled(&app, decrease));
    assert!(is_disabled(&app, increase));
}

#[test]
fn mirrors_of_a_shared_stepper_value_follow_it_and_disable_at_its_limits() {
    let mut app = headless_app();
    let (shared, _, _) = spawn_stepper_of(&mut app, Value::new_u8(1, 0, 2, 1).unwrap());
    let mirror = app
        .world_mut()
        .spawn((NumericStepper::default(), ValueRef(shared)))
        .id();
    app.update();
    app.update();
    let children = app.world().entity(mirror).get::<Children>().unwrap();
    let (decrease, increase) = (children[1], children[3]);

    activate(&mut app, increase);
    assert_eq!(stepper_value(&app, shared), 2);
    assert!(is_disabled(&app, increase));
    assert!(!is_disabled(&app, decrease));
    let node = app
        .world()
        .entity(mirror)
        .get::<AccessibilityNode>()
        .unwrap();
    assert_eq!(node.numeric_value(), Some(2.0));
    assert_eq!(node.max_numeric_value(), Some(2.0));
    assert_eq!(node.value(), Some("2"));
}

fn scrub_editor_input(app: &App, stepper: Entity) -> Option<Entity> {
    app.world()
        .entity(stepper)
        .get::<Children>()?
        .iter()
        .find_map(|kid| {
            app.world()
                .entity(kid)
                .get::<TextFieldRefs>()
                .map(TextFieldRefs::input)
        })
}

fn open_scrub_editor_and_type(app: &mut App, stepper: Entity, label: Entity, text: &str) -> Entity {
    click_and_release(app, label);
    for _ in 0..3 {
        app.update();
    }
    let input = scrub_editor_input(app, stepper);
    assert!(input.is_some(), "a click on the value opens the editor");
    let input = input.unwrap();
    focus_text_input(app, input);
    app.world_mut()
        .entity_mut(input)
        .get_mut::<bevy::text::EditableText>()
        .unwrap()
        .queue_edit(bevy::text::TextEdit::Insert(text.into()));
    for _ in 0..3 {
        app.update();
    }
    input
}

#[test]
fn escape_in_the_number_editor_closes_it_and_keeps_the_value() {
    use bevy::input::keyboard::Key;
    let (mut app, window, stepper, label) = scrub_stepper_app(3);
    open_scrub_editor_and_type(&mut app, stepper, label, "7");
    press_text_key(&mut app, window, KeyCode::Escape, Key::Escape);
    app.update();
    assert_eq!(stepper_value(&app, stepper), 3);
    assert!(scrub_editor_input(&app, stepper).is_none());
    assert_ne!(
        app.world().entity(label).get::<Node>().unwrap().display,
        Display::None,
        "the value shows again"
    );
}

#[test]
fn enter_in_the_number_editor_sets_the_typed_number_and_closes_it() {
    use bevy::input::keyboard::Key;
    let (mut app, window, stepper, label) = scrub_stepper_app(3);
    open_scrub_editor_and_type(&mut app, stepper, label, "7");
    press_text_key(&mut app, window, KeyCode::Enter, Key::Enter);
    app.update();
    assert_eq!(stepper_value(&app, stepper), 7);
    assert!(scrub_editor_input(&app, stepper).is_none());
}

#[test]
fn text_that_is_not_a_number_changes_nothing_and_closes_the_editor() {
    use bevy::input::keyboard::Key;
    let (mut app, window, stepper, label) = scrub_stepper_app(3);
    open_scrub_editor_and_type(&mut app, stepper, label, "abc");
    press_text_key(&mut app, window, KeyCode::Enter, Key::Enter);
    app.update();
    assert_eq!(stepper_value(&app, stepper), 3);
    assert!(scrub_editor_input(&app, stepper).is_none());
}

fn fill_percent(app: &App, stepper: Entity) -> f32 {
    let track = app.world().entity(stepper).get::<Children>().unwrap()[0];
    let fill = app
        .world()
        .entity(track)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|kid| {
            app.world()
                .entity(*kid)
                .get::<Name>()
                .is_some_and(|name| name.as_str() == "ScrubFill")
        })
        .unwrap();
    match app.world().entity(fill).get::<Node>().unwrap().width {
        Val::Percent(percent) => percent,
        _ => f32::NAN,
    }
}

#[test]
fn a_primary_drag_scrubs_but_a_right_button_drag_does_not() {
    let (mut app, _, stepper, label) = scrub_stepper_app(0);
    give_width(&mut app, stepper);
    press_and_drag(&mut app, label, PointerButton::Secondary, 100.0);
    assert_eq!(stepper_value(&app, stepper), 0);
    press_and_drag(&mut app, label, PointerButton::Primary, 100.0);
    assert_eq!(stepper_value(&app, stepper), 9);
}

const OTHERS: [PointerButton; 2] = [PointerButton::Secondary, PointerButton::Middle];
const PRIMARY: PointerButton = PointerButton::Primary;

/// A stepper driven through picking, so that it records which buttons are held.
fn picked_stepper_app() -> (App, Entity, Entity) {
    let mut app = headless_app_with(|app| {
        app.add_plugins((bevy::text::TextPlugin, bevy::ui_widgets::TextInputPlugin))
            .init_resource::<FakeHover>()
            .add_systems(
                PreUpdate,
                write_fake_hover
                    .after(bevy::picking::hover::generate_hovermap)
                    .before(bevy::picking::hover::update_interactions),
            );
    });
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.world_mut().spawn(Camera2d);
    let root = app.world_mut().spawn(Node::default()).id();
    let value = Value::new_u8(0, 0, 9, 1).unwrap();
    let stepper = app
        .world_mut()
        .spawn((NumericStepper::default(), value, ChildOf(root)))
        .id();
    app.update();
    app.update();
    give_width(&mut app, stepper);
    let label = app.world().get::<Children>(stepper).unwrap()[2];
    assert!(app.world().entity(label).contains::<Text>());
    (app, stepper, label)
}

/// Presses or releases `button`, keeping the mouse input that `end_scrub` reads in step.
fn button_at(app: &mut App, target: Entity, button: PointerButton, down: bool, x: f32) {
    if button == PRIMARY {
        let mut buttons = app
            .world_mut()
            .get_resource_mut::<ButtonInput<MouseButton>>()
            .unwrap();
        if down {
            buttons.press(MouseButton::Left);
        } else {
            buttons.release(MouseButton::Left);
        }
    }
    let action = if down {
        PointerAction::Press(button)
    } else {
        PointerAction::Release(button)
    };
    real_input(app, PointerId::Mouse, target, Vec2::new(x, 0.0), action);
}

fn move_to(app: &mut App, target: Entity, x: f32, dx: f32) {
    let delta = Vec2::new(dx, 0.0);
    let action = PointerAction::Move { delta };
    real_input(app, PointerId::Mouse, target, Vec2::new(x, 0.0), action);
}

fn assert_a_click_opens_the_editor(app: &mut App, stepper: Entity, label: Entity) {
    button_at(app, label, PRIMARY, true, 0.0);
    button_at(app, label, PRIMARY, false, 0.0);
    app.update();
    assert!(scrub_editor_input(app, stepper).is_some());
}

#[test]
fn a_primary_press_while_another_button_is_held_on_a_stepper_does_nothing() {
    for other in OTHERS {
        for on_a_button in [false, true] {
            for other_lifts_first in [false, true] {
                let (mut app, stepper, label) = picked_stepper_app();
                let held = if on_a_button {
                    app.world().get::<Children>(stepper).unwrap()[1]
                } else {
                    label
                };
                button_at(&mut app, held, other, true, 0.0);
                button_at(&mut app, label, PRIMARY, true, 0.0);
                move_to(&mut app, label, 100.0, 100.0);
                assert_eq!(stepper_value(&app, stepper), 0);
                move_to(&mut app, label, 0.0, -100.0);
                if other_lifts_first {
                    button_at(&mut app, held, other, false, 0.0);
                }
                button_at(&mut app, label, PRIMARY, false, 0.0);
                app.update();
                assert!(scrub_editor_input(&app, stepper).is_none());
                if !other_lifts_first {
                    button_at(&mut app, held, other, false, 0.0);
                }
                assert_a_click_opens_the_editor(&mut app, stepper, label);
            }
        }
    }
}

#[test]
fn another_button_joining_a_press_on_a_stepper_opens_no_editor() {
    for other in OTHERS {
        let (mut app, stepper, label) = picked_stepper_app();
        button_at(&mut app, label, PRIMARY, true, 0.0);
        button_at(&mut app, label, other, true, 0.0);
        button_at(&mut app, label, other, false, 0.0);
        button_at(&mut app, label, PRIMARY, false, 0.0);
        app.update();
        assert!(scrub_editor_input(&app, stepper).is_none());
        assert_a_click_opens_the_editor(&mut app, stepper, label);
    }
}

#[test]
fn another_button_joining_a_scrub_ends_it() {
    for other in OTHERS {
        let (mut app, stepper, label) = picked_stepper_app();
        button_at(&mut app, label, PRIMARY, true, 0.0);
        move_to(&mut app, label, 50.0, 50.0);
        let scrubbed = stepper_value(&app, stepper);
        assert!(scrubbed > 0);
        button_at(&mut app, label, other, true, 50.0);
        move_to(&mut app, label, 100.0, 50.0);
        button_at(&mut app, label, other, false, 100.0);
        move_to(&mut app, label, 0.0, -100.0);
        assert_eq!(stepper_value(&app, stepper), scrubbed);
        let cursor = app.world().get_resource::<OverrideCursor>();
        assert!(cursor.is_none_or(|cursor| cursor.0.is_none()));
        button_at(&mut app, label, PRIMARY, false, 0.0);
        app.update();
        assert!(scrub_editor_input(&app, stepper).is_none());
    }
}

#[test]
fn scrubbing_a_mirror_stepper_changes_the_shared_value() {
    let (mut app, _, shared, _) = scrub_stepper_app(0);
    let mirror = app
        .world_mut()
        .spawn((NumericStepper::default(), ValueRef(shared)))
        .id();
    app.update();
    app.update();
    give_width(&mut app, mirror);
    press_and_drag(&mut app, mirror, PointerButton::Primary, 100.0);
    assert_eq!(stepper_value(&app, shared), 9);
    assert!(app.world().entity(mirror).get::<Value>().is_none());
}

fn assert_one_number(app: &App, stepper: Entity, other: Entity, own: u8) {
    assert_eq!(stepper_value(app, stepper), own);
    assert_eq!(
        stepper_value(app, other),
        5,
        "the other value is left alone"
    );
    assert_eq!(stepper_label(app, stepper), own.to_string());
    assert_eq!(stepper_spin_text(app, stepper), Some(own.to_string()));
}

#[test]
fn a_value_ref_replaced_on_a_built_stepper_moves_every_input_and_the_display() {
    use bevy::input::keyboard::Key;
    for was_held in [false, true] {
        let (mut app, window, _, _) = scrub_stepper_app(0);
        let old = app
            .world_mut()
            .spawn(Value::new_u8(1, 0, 9, 1).unwrap())
            .id();
        let new = app
            .world_mut()
            .spawn(Value::new_u8(9, 0, 9, 1).unwrap())
            .id();
        let root = app.world_mut().spawn(Node::default()).id();
        let stepper = app.world_mut().spawn(ChildOf(root)).id();
        if was_held {
            app.world_mut().entity_mut(stepper).insert((
                NumericStepper::default(),
                Value::new_u8(1, 0, 9, 1).unwrap(),
            ));
        } else {
            app.world_mut()
                .entity_mut(stepper)
                .insert((NumericStepper::default(), ValueRef(old)));
        }
        for _ in 0..3 {
            app.update();
        }
        let children = app.world().entity(stepper).get::<Children>().unwrap();
        let (decrease, label, increase) = (children[1], children[2], children[3]);

        app.world_mut()
            .entity_mut(stepper)
            .remove::<Value>()
            .insert(ValueRef(new));
        app.update();
        app.update();
        assert_eq!(stepper_label(&app, stepper), "9");
        assert_eq!(stepper_spin_text(&app, stepper).as_deref(), Some("9"));
        assert_eq!(fill_percent(&app, stepper), 100.0);
        assert!(is_disabled(&app, increase));
        assert!(!is_disabled(&app, decrease));

        activate(&mut app, decrease);
        assert_eq!(stepper_value(&app, new), 8);
        assert_eq!(stepper_label(&app, stepper), "8");
        activate(&mut app, increase);
        assert_eq!(stepper_value(&app, new), 9);

        app.world_mut()
            .insert_resource(InputFocus::from_entity(stepper));
        press_text_key(&mut app, window, KeyCode::ArrowDown, Key::ArrowDown);
        app.update();
        assert_eq!(stepper_value(&app, new), 8);

        give_width(&mut app, stepper);
        press_and_drag(&mut app, label, PointerButton::Primary, -100.0);
        app.update();
        assert_eq!(stepper_value(&app, new), 0);
        app.world_mut()
            .get_resource_mut::<ButtonInput<MouseButton>>()
            .unwrap()
            .release_all();
        app.update();

        open_scrub_editor_and_type(&mut app, stepper, label, "7");
        press_text_key(&mut app, window, KeyCode::Enter, Key::Enter);
        app.update();
        app.update();
        assert_eq!(stepper_value(&app, new), 7);
        assert_eq!(stepper_label(&app, stepper), "7");
        if !was_held {
            assert_eq!(stepper_value(&app, old), 1);
        }
    }
}

#[test]
fn a_stepper_whose_target_was_despawned_moves_to_the_next_value() {
    for (insert_value, update_between) in [(false, false), (false, true), (true, true)] {
        let mut app = headless_app();
        let old = app
            .world_mut()
            .spawn(Value::new_u8(1, 0, 9, 1).unwrap())
            .id();
        let stepper = app
            .world_mut()
            .spawn((NumericStepper::default(), ValueRef(old)))
            .id();
        app.update();
        app.update();
        let increase = app.world().entity(stepper).get::<Children>().unwrap()[3];

        app.world_mut().despawn(old);
        if update_between {
            app.update();
        }
        let value = Value::new_u8(5, 0, 9, 1).unwrap();
        let target = if insert_value {
            app.world_mut().entity_mut(stepper).insert(value);
            stepper
        } else {
            let new = app.world_mut().spawn(value).id();
            app.world_mut().entity_mut(stepper).insert(ValueRef(new));
            new
        };
        app.update();
        app.update();
        assert_eq!(stepper_label(&app, stepper), "5");

        activate(&mut app, increase);
        assert_eq!(stepper_value(&app, target), 6);
        assert_eq!(stepper_label(&app, stepper), "6");
        assert_eq!(stepper_spin_text(&app, stepper).as_deref(), Some("6"));
    }
}

#[test]
fn replacing_a_value_ref_drops_an_open_number_editor() {
    let (mut app, _, _, _) = scrub_stepper_app(0);
    let old = app
        .world_mut()
        .spawn(Value::new_u8(1, 0, 9, 1).unwrap())
        .id();
    let new = app
        .world_mut()
        .spawn(Value::new_u8(5, 0, 9, 1).unwrap())
        .id();
    let root = app.world_mut().spawn(Node::default()).id();
    let stepper = app
        .world_mut()
        .spawn((NumericStepper::default(), ValueRef(old), ChildOf(root)))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let label = app.world().entity(stepper).get::<Children>().unwrap()[2];
    open_scrub_editor_and_type(&mut app, stepper, label, "7");

    app.world_mut().entity_mut(stepper).insert(ValueRef(new));
    for _ in 0..3 {
        app.update();
    }
    assert!(scrub_editor_input(&app, stepper).is_none());
    assert_eq!(stepper_value(&app, old), 1);
    assert_eq!(stepper_value(&app, new), 5);
    assert_eq!(stepper_label(&app, stepper), "5");
    assert_ne!(
        app.world().entity(label).get::<Node>().unwrap().display,
        Display::None
    );
}

#[test]
fn a_stepper_with_its_own_value_and_a_value_ref_changes_only_its_own_value() {
    use bevy::input::keyboard::Key;
    let (mut app, window, _, _) = scrub_stepper_app(0);
    let other = app
        .world_mut()
        .spawn(Value::new_u8(5, 0, 9, 1).unwrap())
        .id();
    let root = app.world_mut().spawn(Node::default()).id();
    let stepper = app
        .world_mut()
        .spawn((
            NumericStepper::default(),
            Value::new_u8(1, 0, 9, 1).unwrap(),
            ValueRef(other),
            ChildOf(root),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    assert!(app.world().entity(stepper).get::<ValueRef>().is_none());
    let children = app.world().entity(stepper).get::<Children>().unwrap();
    let (label, increase) = (children[2], children[3]);

    activate(&mut app, increase);
    assert_one_number(&app, stepper, other, 2);

    app.world_mut()
        .insert_resource(InputFocus::from_entity(stepper));
    press_text_key(&mut app, window, KeyCode::ArrowUp, Key::ArrowUp);
    app.update();
    assert_one_number(&app, stepper, other, 3);

    give_width(&mut app, stepper);
    press_and_drag(&mut app, label, PointerButton::Primary, 100.0);
    app.update();
    assert_one_number(&app, stepper, other, 9);
    app.world_mut()
        .get_resource_mut::<ButtonInput<MouseButton>>()
        .unwrap()
        .release_all();
    app.update();

    open_scrub_editor_and_type(&mut app, stepper, label, "7");
    press_text_key(&mut app, window, KeyCode::Enter, Key::Enter);
    app.update();
    app.update();
    assert_one_number(&app, stepper, other, 7);
}

#[test]
fn a_value_or_value_ref_inserted_later_leaves_the_stepper_on_its_own_value() {
    let mut app = headless_app();
    let other = app
        .world_mut()
        .spawn(Value::new_u8(5, 0, 9, 1).unwrap())
        .id();
    let (held, _, held_increase) = spawn_stepper(&mut app, 1);
    let mirror = app
        .world_mut()
        .spawn((NumericStepper::default(), ValueRef(other)))
        .id();
    app.update();

    app.world_mut().entity_mut(held).insert(ValueRef(other));
    app.world_mut()
        .entity_mut(mirror)
        .insert(Value::new_u8(2, 0, 9, 1).unwrap());
    app.update();
    app.update();

    for stepper in [held, mirror] {
        assert!(app.world().entity(stepper).get::<ValueRef>().is_none());
    }
    assert_one_number(&app, held, other, 1);
    assert_one_number(&app, mirror, other, 2);
    assert_eq!(
        app.world().entity(held).get::<Children>().unwrap()[3],
        held_increase,
        "parts that already show the own value are kept"
    );

    activate(&mut app, held_increase);
    assert_one_number(&app, held, other, 2);
    let increase = app.world().entity(mirror).get::<Children>().unwrap()[3];
    activate(&mut app, increase);
    assert_one_number(&app, mirror, other, 3);
}

#[test]
fn the_scrub_fill_follows_the_value() {
    let (mut app, _, stepper, _) = scrub_stepper_app(0);
    assert!(fill_percent(&app, stepper).abs() < 0.01);
    *app.world_mut()
        .entity_mut(stepper)
        .get_mut::<Value>()
        .unwrap() = Value::new_u8(9, 0, 9, 1).unwrap();
    app.update();
    app.update();
    assert!((fill_percent(&app, stepper) - 100.0).abs() < 0.01);
    *app.world_mut()
        .entity_mut(stepper)
        .get_mut::<Value>()
        .unwrap() = Value::new_u8(3, 0, 6, 1).unwrap();
    app.update();
    app.update();
    assert!((fill_percent(&app, stepper) - 50.0).abs() < 0.01);
}

#[test]
fn a_drag_does_not_swallow_the_next_activate_once_all_pointers_are_up() {
    let (mut app, _, stepper, _) = scrub_stepper_app(0);
    give_width(&mut app, stepper);
    let increase = app.world().entity(stepper).get::<Children>().unwrap()[3];
    press_and_drag(&mut app, increase, PointerButton::Primary, 10.0);
    app.update();
    let before = stepper_value(&app, stepper);
    activate(&mut app, increase);
    assert_eq!(stepper_value(&app, stepper), before + 1);
}

#[test]
fn a_typed_number_above_the_maximum_is_clamped() {
    use bevy::input::keyboard::Key;
    let (mut app, window, stepper, label) = scrub_stepper_app(3);
    open_scrub_editor_and_type(&mut app, stepper, label, "99");
    press_text_key(&mut app, window, KeyCode::Enter, Key::Enter);
    app.update();
    assert_eq!(stepper_value(&app, stepper), 9);
}

#[test]
fn reinserting_a_numeric_stepper_updates_every_setting_without_duplicating_its_parts() {
    let mut app = headless_app();
    let (stepper, old_decrease, _) = spawn_stepper(&mut app, 0);
    let icon = Handle::<Image>::default();

    app.world_mut().entity_mut(stepper).insert(NumericStepper {
        format: level_text,
        decrease_icon: icon.clone(),
        increase_icon: icon.clone(),
        decrease_name: "Lower".into(),
        increase_name: "Raise".into(),
        label_min_width: 90.0,
        name: Some("Level".into()),
    });
    app.update();
    app.update();

    let children: Vec<Entity> = app
        .world()
        .entity(stepper)
        .get::<Children>()
        .unwrap()
        .iter()
        .collect();
    assert_eq!(children.len(), 4, "no duplicate buttons or label");
    assert!(
        app.world().get_entity(old_decrease).is_err(),
        "the old buttons are gone"
    );
    assert_eq!(
        app.world().get::<IconButton>(children[1]).unwrap().name,
        "Lower"
    );
    assert_eq!(
        app.world().get::<IconButton>(children[3]).unwrap().name,
        "Raise"
    );
    assert_eq!(
        app.world().get::<IconButton>(children[1]).unwrap().icon,
        icon
    );
    assert_eq!(
        app.world().get::<IconButton>(children[3]).unwrap().icon,
        icon
    );
    assert_eq!(app.world().get::<Text>(children[2]).unwrap().0, "Ground");
    assert_eq!(
        app.world().get::<Node>(children[2]).unwrap().min_width,
        Val::Px(90.0)
    );
    let node = app
        .world()
        .entity(stepper)
        .get::<AccessibilityNode>()
        .unwrap();
    assert_eq!(node.label(), Some("Level"));
    assert_eq!(node.value(), Some("Ground"));

    activate(&mut app, children[3]);
    assert_eq!(stepper_value(&app, stepper), 1);
    assert_eq!(app.world().get::<Text>(children[2]).unwrap().0, "+1");
    assert!(!is_disabled(&app, children[1]));
    activate(&mut app, children[1]);
    assert_eq!(stepper_value(&app, stepper), 0);
}

#[test]
fn reinserting_a_mirror_numeric_stepper_keeps_its_value_ref() {
    let mut app = headless_app();
    let (shared, _, _) = spawn_stepper_of(&mut app, Value::new_u8(1, 0, 3, 1).unwrap());
    let mirror = app
        .world_mut()
        .spawn((NumericStepper::default(), ValueRef(shared)))
        .id();
    app.update();
    app.update();
    let old_parts: Vec<Entity> = app
        .world()
        .entity(mirror)
        .get::<Children>()
        .unwrap()
        .iter()
        .collect();

    app.world_mut().entity_mut(mirror).insert(NumericStepper {
        format: level_text,
        increase_name: "Raise".into(),
        ..default()
    });
    app.update();
    app.update();

    for old in old_parts {
        assert!(app.world().get_entity(old).is_err(), "no orphaned part");
    }
    assert_eq!(
        app.world().get::<ValueRef>(mirror).map(|v| v.0),
        Some(shared)
    );
    let children: Vec<Entity> = app
        .world()
        .entity(mirror)
        .get::<Children>()
        .unwrap()
        .iter()
        .collect();
    assert_eq!(children.len(), 4);
    assert_eq!(app.world().get::<Text>(children[2]).unwrap().0, "+1");
    activate(&mut app, children[3]);
    assert_eq!(stepper_value(&app, shared), 2);
    assert_eq!(app.world().get::<Text>(children[2]).unwrap().0, "+2");
}

#[test]
fn the_buttons_of_a_stepper_keep_the_default_cursor_and_a_drag_holds_the_resize_cursor() {
    use bevy::picking::cursor::{EntityCursor, OverrideCursor};
    use bevy::window::SystemCursorIcon;

    let (mut app, _, stepper, label) = scrub_stepper_app(0);
    give_width(&mut app, stepper);
    let kids: Vec<Entity> = app
        .world()
        .entity(stepper)
        .get::<Children>()
        .unwrap()
        .iter()
        .collect();
    for button in [kids[1], kids[3]] {
        assert_eq!(
            app.world().entity(button).get::<EntityCursor>(),
            Some(&EntityCursor::default()),
            "hovering a button does not change the cursor"
        );
    }
    assert_eq!(
        app.world().get_resource::<OverrideCursor>().unwrap().0,
        None
    );
    app.world_mut()
        .get_resource_mut::<ButtonInput<MouseButton>>()
        .unwrap()
        .press(MouseButton::Left);
    press_and_drag(&mut app, label, PointerButton::Primary, 50.0);
    assert_eq!(
        app.world().get_resource::<OverrideCursor>().unwrap().0,
        Some(EntityCursor::System(SystemCursorIcon::ColResize)),
        "a drag shows the resize cursor wherever the pointer is"
    );
    app.world_mut()
        .get_resource_mut::<ButtonInput<MouseButton>>()
        .unwrap()
        .release(MouseButton::Left);
    app.update();
    app.update();
    assert_eq!(
        app.world().get_resource::<OverrideCursor>().unwrap().0,
        None,
        "the cursor is released with the drag"
    );
}

#[test]
fn the_scrub_track_runs_between_the_buttons_and_the_width_of_a_stepper_can_be_set() {
    let mut app = headless_app();
    let (stepper, _, _) = spawn_stepper(&mut app, 1);
    let children = app.world().entity(stepper).get::<Children>().unwrap();
    let (track, label) = (children[0], children[2]);
    let node = app.world().entity(track).get::<Node>().unwrap();
    assert_eq!((node.left, node.right), (Val::Px(30.0), Val::Px(30.0)));
    assert!(
        (app.world().entity(label).get::<Node>().unwrap().flex_grow - 1.0).abs() < f32::EPSILON
    );

    app.world_mut()
        .entity_mut(stepper)
        .get_mut::<Node>()
        .unwrap()
        .width = Val::Px(300.0);
    app.update();
    assert_eq!(
        app.world().entity(stepper).get::<Node>().unwrap().width,
        Val::Px(300.0),
        "the widget leaves the app's width alone"
    );
}

#[test]
fn reinserting_a_numeric_stepper_while_its_number_editor_is_open_keeps_app_children_and_leaves_no_stale_editor()
 {
    let mut app = headless_app_with(|app| {
        app.add_plugins((bevy::text::TextPlugin, bevy::ui_widgets::TextInputPlugin));
    });
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.world_mut().spawn(Camera2d);
    let root = app.world_mut().spawn(Node::default()).id();
    let stepper = app
        .world_mut()
        .spawn((
            NumericStepper::default(),
            Value::new_u8(1, 0, 3, 1).unwrap(),
            ChildOf(root),
        ))
        .id();
    let mine = app
        .world_mut()
        .spawn((Name::new("Mine"), ChildOf(stepper)))
        .id();
    app.update();
    app.update();
    let key = |app: &mut App, code: KeyCode, logical: Key| {
        app.world_mut().write_message(KeyboardInput {
            key_code: code,
            logical_key: logical,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        app.update();
    };

    app.world_mut()
        .insert_resource(InputFocus::from_entity(stepper));
    key(&mut app, KeyCode::F2, Key::F2);
    let editors = |app: &mut App| -> Vec<Entity> {
        let mut query = app.world_mut().query::<(Entity, &TextFieldRefs)>();
        query.iter(app.world()).map(|(entity, _)| entity).collect()
    };
    let opened = editors(&mut app);
    assert_eq!(opened.len(), 1, "F2 opens one editor");
    let input = app
        .world()
        .entity(opened[0])
        .get::<TextFieldRefs>()
        .unwrap()
        .input();
    assert_eq!(
        app.world()
            .get_resource::<InputFocus>()
            .and_then(InputFocus::get),
        Some(input)
    );

    app.world_mut()
        .entity_mut(stepper)
        .insert(NumericStepper::default());
    app.update();
    app.update();
    app.update();

    assert!(app.world().get_entity(mine).is_ok(), "the app child stays");
    assert!(
        editors(&mut app).is_empty(),
        "no editor of the stepper is left"
    );
    assert!(
        app.world().get_entity(opened[0]).is_err(),
        "the old editor is despawned"
    );
    let labels: Vec<Entity> = app
        .world()
        .entity(stepper)
        .get::<Children>()
        .unwrap()
        .iter()
        .filter(|child| {
            app.world()
                .entity(*child)
                .get::<Name>()
                .is_some_and(|name| name.as_str() == "Value")
        })
        .collect();
    assert_eq!(labels.len(), 1, "exactly one value label");
    assert_eq!(
        app.world().entity(labels[0]).get::<Node>().unwrap().display,
        Display::Flex,
        "the label shows"
    );
    if let Some(focused) = app
        .world()
        .get_resource::<InputFocus>()
        .and_then(InputFocus::get)
    {
        assert!(
            app.world().get_entity(focused).is_ok(),
            "focus is not on a despawned entity"
        );
    }

    app.world_mut()
        .insert_resource(InputFocus::from_entity(stepper));
    key(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    assert_eq!(stepper_value(&app, stepper), 2);
    key(&mut app, KeyCode::F2, Key::F2);
    assert_eq!(editors(&mut app).len(), 1);
}

#[test]
fn two_inserts_of_a_numeric_stepper_in_one_command_batch_build_one_set_of_parts_and_the_last_wins()
{
    let mut app = headless_app();
    let stepper = app
        .world_mut()
        .spawn(Value::new_u8(1, 0, 3, 1).unwrap())
        .id();
    let app_child = app
        .world_mut()
        .spawn((Node::default(), ChildOf(stepper)))
        .id();
    app.world_mut().commands().queue(move |world: &mut World| {
        // Both inserts happen before the hooks' own commands run.
        world.insert_batch(["First", "Second"].map(|name| {
            let widget = NumericStepper {
                decrease_name: name.into(),
                name: Some(name.into()),
                ..default()
            };
            (stepper, widget)
        }));
    });
    app.world_mut().flush();
    app.update();
    app.update();

    let children = app.world().get::<Children>(stepper).unwrap();
    assert_eq!(children.len(), 5);
    assert!(children.contains(&app_child));
    let names = child_names(&app, stepper);
    assert_eq!(names.iter().filter(|n| *n == "Second").count(), 1);
    assert!(!names.contains(&"First".to_owned()), "{names:?}");
    let node = app.world().get::<AccessibilityNode>(stepper).unwrap();
    assert_eq!(node.label(), Some("Second"));
}

fn disable(app: &mut App, entity: Entity) {
    app.world_mut()
        .entity_mut(entity)
        .insert(InteractionDisabled);
    app.update();
    app.update();
}

fn enable(app: &mut App, entity: Entity) {
    app.world_mut()
        .entity_mut(entity)
        .remove::<InteractionDisabled>();
    app.update();
    app.update();
}

#[test]
fn a_disabled_stepper_does_not_step_from_its_buttons() {
    let mut app = headless_app();
    count_stepper_changes(&mut app);
    let (stepper, decrease, increase) = spawn_stepper(&mut app, 1);
    disable(&mut app, stepper);

    assert!(is_disabled(&app, decrease) && is_disabled(&app, increase));
    activate(&mut app, increase);
    activate(&mut app, decrease);
    assert_eq!(stepper_value(&app, stepper), 1);
    assert!(
        app.world()
            .get_resource::<StepperChanges>()
            .unwrap()
            .0
            .is_empty()
    );
}

#[test]
fn an_activate_in_the_frame_a_stepper_is_disabled_does_not_step() {
    let mut app = headless_app();
    let (stepper, _, increase) = spawn_stepper(&mut app, 1);
    app.world_mut()
        .entity_mut(stepper)
        .insert(InteractionDisabled);
    app.world_mut().trigger(Activate { entity: increase });
    assert_eq!(stepper_value(&app, stepper), 1);
}

#[test]
fn enabling_a_stepper_restores_its_buttons_according_to_the_bounds() {
    let mut app = headless_app();
    let (stepper, decrease, increase) = spawn_stepper(&mut app, 0);
    disable(&mut app, stepper);
    app.world_mut()
        .entity_mut(stepper)
        .insert(Value::new_u8(3, 0, 3, 1).unwrap());
    app.update();
    app.update();
    assert!(is_disabled(&app, decrease) && is_disabled(&app, increase));
    assert_eq!(stepper_label(&app, stepper), "3");

    enable(&mut app, stepper);
    assert!(!is_disabled(&app, decrease));
    assert!(is_disabled(&app, increase));
}

#[test]
fn a_stepper_spawned_or_reinserted_disabled_has_disabled_buttons() {
    let mut app = headless_app();
    let stepper = app
        .world_mut()
        .spawn((
            NumericStepper::default(),
            Value::new_u8(1, 0, 3, 1).unwrap(),
            InteractionDisabled,
        ))
        .id();
    app.update();
    app.update();
    for reinsert in [false, true] {
        if reinsert {
            app.world_mut()
                .entity_mut(stepper)
                .insert(NumericStepper::default());
            app.update();
            app.update();
        }
        let children = app.world().entity(stepper).get::<Children>().unwrap();
        assert!(is_disabled(&app, children[1]) && is_disabled(&app, children[3]));
        assert!(accessibility_node_of(&app, stepper).is_disabled());
    }
}

#[test]
fn a_disabled_stepper_ignores_the_arrow_keys_and_f2() {
    let (mut app, window, stepper, _) = scrub_stepper_app(3);
    disable(&mut app, stepper);
    app.world_mut()
        .insert_resource(InputFocus::from_entity(stepper));
    for key in [
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
        KeyCode::F2,
    ] {
        app.world_mut().write_message(KeyboardInput {
            key_code: key,
            logical_key: Key::F2,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        app.update();
        assert_eq!(stepper_value(&app, stepper), 3, "{key:?}");
    }
    assert!(scrub_editor_input(&app, stepper).is_none());
}

#[test]
fn a_disabled_stepper_cannot_be_scrubbed_or_typed_into() {
    let (mut app, _, stepper, label) = scrub_stepper_app(3);
    give_width(&mut app, stepper);
    disable(&mut app, stepper);

    press_and_drag(&mut app, label, PointerButton::Primary, 100.0);
    assert_eq!(stepper_value(&app, stepper), 3);
    click_and_release(&mut app, label);
    app.update();
    app.update();
    assert!(scrub_editor_input(&app, stepper).is_none());
}

#[test]
fn disabling_a_stepper_during_a_scrub_ends_it() {
    use bevy::picking::cursor::OverrideCursor;

    let (mut app, _, stepper, label) = scrub_stepper_app(0);
    give_width(&mut app, stepper);
    app.world_mut()
        .get_resource_mut::<ButtonInput<MouseButton>>()
        .unwrap()
        .press(MouseButton::Left);
    press_and_drag(&mut app, label, PointerButton::Primary, 50.0);
    let scrubbed = stepper_value(&app, stepper);
    assert_ne!(scrubbed, 0);

    disable(&mut app, stepper);
    assert_eq!(
        app.world().get_resource::<OverrideCursor>().unwrap().0,
        None
    );
    for dx in [100.0, -100.0] {
        app.world_mut().trigger(PointerDrag {
            entity: label,
            pointer: Pointer::new(PointerId::Mouse, pointer_location()),
            button: PointerButton::Primary,
            distance: Vec2::new(dx, 0.0),
            delta: Vec2::new(dx, 0.0),
        });
        app.update();
        assert_eq!(stepper_value(&app, stepper), scrubbed);
    }
}

#[test]
fn disabling_a_stepper_closes_its_number_editor_and_drops_the_typed_number() {
    let (mut app, _, stepper, label) = scrub_stepper_app(3);
    open_scrub_editor_and_type(&mut app, stepper, label, "7");

    disable(&mut app, stepper);
    app.update();
    assert_eq!(stepper_value(&app, stepper), 3);
    assert!(scrub_editor_input(&app, stepper).is_none());
    assert_ne!(
        app.world().entity(label).get::<Node>().unwrap().display,
        Display::None
    );
}

#[test]
fn a_commit_in_the_frame_a_stepper_is_disabled_does_not_change_the_value() {
    let (mut app, _, stepper, label) = scrub_stepper_app(3);
    open_scrub_editor_and_type(&mut app, stepper, label, "7");
    let editor = app
        .world_mut()
        .query_filtered::<Entity, With<TextFieldRefs>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .entity_mut(stepper)
        .insert(InteractionDisabled);
    app.world_mut().trigger(TextFieldCommit {
        entity: editor,
        value: "7".into(),
    });
    assert_eq!(stepper_value(&app, stepper), 3);
}

#[test]
fn a_disabled_stepper_is_dimmed_marked_in_accessibility_and_keeps_the_default_cursor() {
    use bevy::picking::cursor::EntityCursor;
    use bevy::window::SystemCursorIcon;

    let (mut app, _, stepper, label) = scrub_stepper_app(3);
    let track = app.world().entity(stepper).get::<Children>().unwrap()[0];
    let fill = app.world().entity(track).get::<Children>().unwrap()[0];
    let looks = |app: &App| {
        (
            app.world().entity(label).get::<TextColor>().unwrap().0,
            app.world().entity(fill).get::<BackgroundColor>().unwrap().0,
        )
    };
    let dimmed = |app: &App| {
        let colors = app.world().get_resource::<Theme>().unwrap().colors();
        let (text, fill) = looks(app);
        assert_eq!(text, colors.text_disabled);
        assert_eq!(fill.with_alpha(1.0), colors.text_disabled.with_alpha(1.0));
    };
    let cursors = |app: &App| {
        [stepper, label].map(|entity| app.world().entity(entity).get::<EntityCursor>().cloned())
    };
    let enabled_looks = looks(&app);
    let enabled_cursors = cursors(&app);
    assert_eq!(
        enabled_cursors,
        [SystemCursorIcon::ColResize, SystemCursorIcon::Text]
            .map(|icon| Some(EntityCursor::System(icon)))
    );
    assert!(!accessibility_node_of(&app, stepper).is_disabled());

    disable(&mut app, stepper);
    dimmed(&app);
    assert!(accessibility_node_of(&app, stepper).is_disabled());
    assert_eq!(
        cursors(&app),
        [EntityCursor::default(), EntityCursor::default()].map(Some)
    );

    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_changed();
    app.update();
    dimmed(&app);

    enable(&mut app, stepper);
    assert_eq!(looks(&app), enabled_looks);
    assert_eq!(cursors(&app), enabled_cursors);
    assert!(!accessibility_node_of(&app, stepper).is_disabled());
}

/// The colors of every node, to compare looks.
fn looks(app: &mut App) -> Vec<(Entity, String)> {
    let world = app.world_mut();
    let mut query = world.query::<(
        Entity,
        Option<&BackgroundColor>,
        Option<&BorderColor>,
        Option<&TextColor>,
        Option<&ImageNode>,
    )>();
    let mut looks = query
        .iter(world)
        .map(|(entity, background, border, text, image)| {
            let image = image.map(|image| image.color);
            (
                entity,
                format!("{background:?} {border:?} {text:?} {image:?}"),
            )
        })
        .collect::<Vec<_>>();
    looks.sort_unstable_by_key(|(entity, _)| *entity);
    looks
}

/// Puts the pointer on every node that asks for it and returns the nodes that look different.
fn hover_everything(app: &mut App) -> Vec<Entity> {
    let before = looks(app);
    let world = app.world_mut();
    let hoverables = world
        .query_filtered::<Entity, With<Hovered>>()
        .iter(world)
        .collect::<Vec<_>>();
    for entity in hoverables {
        world.entity_mut(entity).insert(Hovered(true));
    }
    // A theme change also restyles the widgets that do not watch `Hovered`.
    world.get_resource_mut::<Theme>().unwrap().set_changed();
    tick(app);
    app.world_mut().run_schedule(PostUpdate);
    app.world_mut().run_schedule(Last);
    let after = looks(app);
    before
        .into_iter()
        .filter(|(entity, look)| {
            after
                .iter()
                .any(|(other, now)| other == entity && now != look)
        })
        .map(|(entity, _)| entity)
        .collect()
}

#[test]
fn nothing_looks_hovered_while_a_numeric_stepper_is_scrubbed() {
    let (mut app, _, stepper, label) = scrub_stepper_app(0);
    give_width(&mut app, stepper);
    let strings = || {
        Selection::builder()
            .one()
            .build_with_items(["a", "b"].map(Item::new))
    };
    let world = app.world_mut();
    let root = world.spawn(Node::default()).id();
    let group = world.spawn((RevealGroup, ChildOf(root))).id();
    world.spawn((
        RevealControl,
        Node::default(),
        BackgroundColor(Color::WHITE),
        ChildOf(group),
    ));
    let widgets = [
        ("push button", world.spawn(PushButton::from_label("a")).id()),
        (
            "icon button",
            world
                .spawn(IconButton::new(
                    Handle::default(),
                    "a",
                    IconButtonSize::Regular,
                ))
                .id(),
        ),
        ("link", world.spawn(Link::new("a")).id()),
        (
            "color button",
            world.spawn(ColorPushButton::new(Color::BLACK)).id(),
        ),
        (
            "slider",
            world.spawn(Slider::new(1.0, 0.0, 2.0).unwrap()).id(),
        ),
        ("combo", world.spawn((Combo, strings())).id()),
        (
            "segmented control",
            world.spawn((SegmentedControl, strings())).id(),
        ),
        ("tab bar", world.spawn((TabBar, strings())).id()),
        ("list", world.spawn((List, strings())).id()),
        ("light-dark toggle", world.spawn(LightDarkToggle).id()),
        (
            "filter chips",
            world
                .spawn((
                    FilterChips,
                    Selection::builder()
                        .one()
                        .build_with_items(["a", "b"].map(|label| Item {
                            data: Chip::new(label),
                        })),
                ))
                .id(),
        ),
        (
            "toolbar",
            world
                .spawn((
                    Toolbar::new(ToolbarStyle::default()),
                    Selection::builder()
                        .one()
                        .build_with_items(tools().map(|data| Item { data })),
                ))
                .id(),
        ),
        (
            "color palette",
            world
                .spawn((
                    ColorPalette,
                    Selection::builder()
                        .one()
                        .build_with_items([Color::WHITE, Color::BLACK].map(|data| Item { data })),
                ))
                .id(),
        ),
    ];
    for (_, widget) in widgets {
        app.world_mut().entity_mut(widget).insert(ChildOf(root));
    }
    for _ in 0..3 {
        app.update();
    }
    // The button stays down, or `end_scrub` ends the drag in the first frame.
    app.world_mut()
        .get_resource_mut::<ButtonInput<MouseButton>>()
        .unwrap()
        .press(MouseButton::Left);
    press_and_drag(&mut app, label, PointerButton::Primary, 20.0);
    app.update();

    assert_eq!(hover_everything(&mut app), Vec::<Entity>::new());

    app.world_mut()
        .get_resource_mut::<ButtonInput<MouseButton>>()
        .unwrap()
        .release(MouseButton::Left);
    for _ in 0..3 {
        app.update();
    }
    let changed = hover_everything(&mut app);
    let within = |mut entity: Entity, ancestor: Entity| loop {
        if entity == ancestor {
            break true;
        }
        match app.world().entity(entity).get::<ChildOf>() {
            Some(child_of) => entity = child_of.parent(),
            None => break false,
        }
    };
    for (name, widget) in widgets.into_iter().chain([("reveal group", group)]) {
        assert!(
            changed.iter().any(|&entity| within(entity, widget)),
            "the {name} has no hover look to suppress"
        );
    }
}

#[test]
fn a_reveal_group_hovered_before_a_scrub_stays_revealed() {
    let (mut app, _, stepper, label) = scrub_stepper_app(0);
    give_width(&mut app, stepper);
    let group = app.world_mut().spawn(RevealGroup).id();
    let control = app
        .world_mut()
        .spawn((
            RevealControl,
            Node::default(),
            BackgroundColor(Color::WHITE),
            ChildOf(group),
        ))
        .id();
    app.update();
    let alpha = |app: &App| {
        app.world()
            .entity(control)
            .get::<BackgroundColor>()
            .unwrap()
            .0
            .alpha()
    };
    app.world_mut().entity_mut(group).insert(Hovered(true));
    tick(&mut app);
    app.world_mut().run_schedule(PostUpdate);
    assert!(alpha(&app) > 0.0);

    // No `app.update`, which would put `Hovered` back to false.
    app.world_mut().trigger(PointerPress {
        entity: label,
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        count: 1,
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.world_mut().trigger(PointerDrag {
        entity: label,
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        button: PointerButton::Primary,
        distance: Vec2::new(20.0, 0.0),
        delta: Vec2::new(20.0, 0.0),
    });
    app.world_mut().flush();
    tick(&mut app);
    app.world_mut().run_schedule(PostUpdate);
    assert!(alpha(&app) > 0.0, "the scrub hid a revealed control");
}

#[test]
fn disabling_a_scrubbed_stepper_shows_hover_under_the_mouse() {
    let (mut app, _, stepper, label) = scrub_stepper_app(0);
    app.init_resource::<FakeHover>().add_systems(
        PreUpdate,
        write_fake_hover
            .after(bevy::picking::hover::generate_hovermap)
            .before(bevy::picking::hover::update_interactions),
    );
    let button = app
        .world_mut()
        .spawn(PushButton::from_label("Under the mouse"))
        .id();
    app.update();
    let background = |app: &App| app.world().get::<BackgroundColor>(button).unwrap().0;
    let resting = background(&app);
    give_width(&mut app, stepper);
    app.world_mut()
        .get_resource_mut::<ButtonInput<MouseButton>>()
        .unwrap()
        .press(MouseButton::Left);
    press_and_drag(&mut app, label, PointerButton::Primary, 100.0);
    app.world_mut().get_resource_mut::<FakeHover>().unwrap().0 = vec![(PointerId::Mouse, button)];
    app.update();
    assert!(is_hovered(&app, button));
    assert_eq!(background(&app), resting, "the scrub keeps it at rest");

    app.world_mut()
        .entity_mut(stepper)
        .insert(InteractionDisabled);
    app.update();
    let hovered = app
        .world()
        .get_resource::<Theme>()
        .unwrap()
        .colors()
        .hovered_item;
    assert_eq!(background(&app), hovered);
}

#[test]
fn an_idle_frame_with_a_resting_mouse_restores_no_hover() {
    let (mut app, _, _, _) = scrub_stepper_app(0);
    app.init_resource::<FakeHover>().add_systems(
        PreUpdate,
        write_fake_hover
            .after(bevy::picking::hover::generate_hovermap)
            .before(bevy::picking::hover::update_interactions),
    );
    let button = app
        .world_mut()
        .spawn(PushButton::from_label("Under the mouse"))
        .id();
    app.world_mut().get_resource_mut::<FakeHover>().unwrap().0 = vec![(PointerId::Mouse, button)];
    app.update();
    app.update();
    assert!(is_hovered(&app, button));
    // A restored `Over` would repaint the hover color over this.
    let painted = BackgroundColor(Color::BLACK);
    app.world_mut().entity_mut(button).insert(painted);
    let hovered_at = |app: &App| {
        app.world()
            .entity(button)
            .get_ref::<Hovered>()
            .unwrap()
            .last_changed()
    };
    let before = hovered_at(&app);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(app.world().get::<BackgroundColor>(button), Some(&painted));
    assert_eq!(hovered_at(&app), before);
}

#[derive(Resource, Default)]
struct KeyChanges(Vec<String>);

/// Presses `key` with a stepper button focused; returns the value and the changes it sent.
fn press_on_button(app: &mut App, window: Entity, button: Entity, key: KeyCode) -> Vec<String> {
    app.world_mut()
        .insert_resource(InputFocus::from_entity(button));
    app.world_mut().insert_resource(KeyChanges::default());
    press_text_key(app, window, key, Key::Home);
    app.world_mut().remove_resource::<KeyChanges>().unwrap().0
}

fn stepper_with(value: Value) -> (App, Entity, Entity, Entity) {
    let (mut app, window, _, _) = scrub_stepper_app(0);
    app.add_observer(
        |change: On<bevy_pluim::numeric_stepper::ValueChange>, seen: Option<ResMut<KeyChanges>>| {
            if let Some(mut seen) = seen {
                seen.0.push(change.value.to_string());
            }
        },
    );
    let (stepper, decrease, _) = spawn_stepper_of(&mut app, value);
    (app, window, stepper, decrease)
}

/// Presses each key in turn: the label then, and the one change sent if the value moved.
fn assert_keys(value: Value, presses: &[(KeyCode, &str, bool)]) {
    let (mut app, window, stepper, button) = stepper_with(value);
    for &(key, shown, moves) in presses {
        let sent = press_on_button(&mut app, window, button, key);
        assert_eq!(stepper_label(&app, stepper), shown, "{key:?}");
        let expected: &[&str] = if moves { &[shown] } else { &[] };
        assert_eq!(sent, expected, "{key:?}");
    }
}

#[test]
fn home_end_and_page_keys_move_an_integer_stepper_within_its_bounds() {
    use KeyCode::{End, Home, PageDown, PageUp};

    assert_keys(
        Value::new_u8(7, 3, 250, 2).unwrap(),
        &[
            (PageUp, "27", true),
            (PageDown, "7", true),
            (PageDown, "3", true),
            (PageDown, "3", false),
            (Home, "3", false),
            (End, "250", true),
            (End, "250", false),
            (PageUp, "250", false),
            (PageDown, "230", true),
            (PageUp, "250", true),
            (Home, "3", true),
        ],
    );
}

#[test]
fn home_end_and_page_keys_move_a_float_stepper_that_is_off_its_steps() {
    use KeyCode::{End, Home, PageDown, PageUp};

    // 2.2 is between the steps of 0.5: a page keeps the offset.
    assert_keys(
        Value::new_f32(2.2, 0.0, 12.0, 0.5).unwrap(),
        &[
            (PageUp, "7.2", true),
            (PageUp, "12.0", true),
            (PageUp, "12.0", false),
            (End, "12.0", false),
            (PageDown, "7.0", true),
            (PageDown, "2.0", true),
            (PageDown, "0.0", true),
            (PageDown, "0.0", false),
            (Home, "0.0", false),
            (End, "12.0", true),
            (Home, "0.0", true),
        ],
    );
}

#[test]
fn a_disabled_stepper_ignores_home_end_and_the_page_keys() {
    let (mut app, window, stepper, button) = stepper_with(Value::new_u8(50, 0, 100, 1).unwrap());
    disable(&mut app, stepper);
    for key in [
        KeyCode::Home,
        KeyCode::End,
        KeyCode::PageUp,
        KeyCode::PageDown,
    ] {
        let sent = press_on_button(&mut app, window, button, key);
        assert!(sent.is_empty(), "{key:?}");
        assert_eq!(stepper_label(&app, stepper), "50", "{key:?}");
    }
}

#[test]
fn home_end_and_the_page_keys_in_the_number_editor_leave_the_value() {
    let (mut app, window, stepper, button) = stepper_with(Value::new_u8(50, 0, 100, 1).unwrap());
    press_on_button(&mut app, window, button, KeyCode::F2);
    assert!(scrub_editor_input(&app, stepper).is_some());
    for key in [
        KeyCode::Home,
        KeyCode::End,
        KeyCode::PageUp,
        KeyCode::PageDown,
    ] {
        press_text_key(&mut app, window, key, Key::Home);
        assert!(scrub_editor_input(&app, stepper).is_some(), "{key:?}");
        assert_eq!(stepper_value(&app, stepper), 50, "{key:?}");
    }
}

#[derive(Resource, Default)]
struct KeysPastStepper(Vec<KeyCode>);

#[test]
fn home_end_and_the_page_keys_do_not_leave_the_stepper() {
    let (mut app, window, stepper, button) = stepper_with(Value::new_u8(50, 0, 100, 1).unwrap());
    app.init_resource::<KeysPastStepper>();
    // A stepper without a parent bubbles on to the window.
    app.world_mut().entity_mut(window).observe(
        |input: On<FocusedInput<KeyboardInput>>, mut seen: ResMut<KeysPastStepper>| {
            seen.0.push(input.input.key_code);
        },
    );
    let keys = [
        KeyCode::Home,
        KeyCode::End,
        KeyCode::PageUp,
        KeyCode::PageDown,
    ];
    app.world_mut()
        .insert_resource(InputFocus::from_entity(button));
    let send = |app: &mut App, key_code, state, repeat| {
        app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key: Key::Home,
            state,
            text: None,
            repeat,
            window,
        });
        app.update();
        app.update();
    };
    let send_all = |app: &mut App| {
        for key in keys {
            send(app, key, ButtonState::Pressed, false);
            send(app, key, ButtonState::Pressed, true);
            send(app, key, ButtonState::Released, false);
        }
    };

    // In the middle of the range, then at each bound, then disabled.
    send_all(&mut app);
    send(&mut app, KeyCode::End, ButtonState::Pressed, false);
    assert_eq!(stepper_value(&app, stepper), 100);
    send_all(&mut app);
    send(&mut app, KeyCode::Home, ButtonState::Pressed, false);
    assert_eq!(stepper_value(&app, stepper), 0);
    send_all(&mut app);
    disable(&mut app, stepper);
    app.world_mut()
        .insert_resource(InputFocus::from_entity(button));
    send_all(&mut app);
    assert!(
        app.world()
            .get_resource::<KeysPastStepper>()
            .unwrap()
            .0
            .is_empty()
    );

    send(&mut app, KeyCode::KeyA, ButtonState::Pressed, false);
    assert_eq!(
        app.world().get_resource::<KeysPastStepper>().unwrap().0,
        [KeyCode::KeyA]
    );
}

#[test]
fn the_number_editor_of_a_stepper_takes_its_name_and_follows_a_change() {
    let mut app = headless_app();
    let (stepper, _, _) = spawn_stepper(&mut app, 1);
    for (name, wanted) in [
        (None, "Value"),
        (Some("Snelheid"), "Snelheid"),
        (Some("Vitesse"), "Vitesse"),
        (None, "Value"),
    ] {
        app.world_mut().entity_mut(stepper).insert(NumericStepper {
            name: name.map(Into::into),
            ..default()
        });
        for _ in 0..3 {
            app.update();
        }
        assert!(
            scrub_editor_input(&app, stepper).is_none(),
            "a new stepper drops the open editor"
        );
        let label = app.world().get::<Children>(stepper).unwrap()[2];
        let input = open_scrub_editor_and_type(&mut app, stepper, label, "");
        assert_eq!(label_of(&app, input), Some(wanted));
    }
}
