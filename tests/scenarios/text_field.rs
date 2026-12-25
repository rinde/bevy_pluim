//! Scenario tests of `TextField`.

use std::time::Duration;

use bevy::text::{EditableText, TextEdit};
use bevy::time::TimeUpdateStrategy;
use bevy::ui_widgets::ScrollbarThumb;

use bevy::a11y::AccessibilityNode;
use bevy::camera::NormalizedRenderTarget;
use bevy::clipboard::Clipboard;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::pointer::{
    Location, PointerAction, PointerButton, PointerId, PointerInput, PointerLocation,
};
use bevy::prelude::*;
use bevy::ui::{CalculatedClip, ComputedNode, InteractionDisabled, UiGlobalTransform};
use bevy::window::{Ime, PrimaryWindow};
use bevy_pluim::scroll_area::{ScrollArea, ScrollContents};
use bevy_pluim::text_field::{
    DEFAULT_MAX_WIDTH_PX, DEFAULT_MIN_WIDTH_PX, TextField, TextFieldChange, TextFieldCommit,
    TextFieldError, TextFieldRefs,
};
use bevy_pluim::theme::Theme;
use bevy_stagecraft::{DEFAULT_WINDOW_SIZE, Scenario, Step, Target};

use crate::common::{spawn_camera_and_root, widgets_app};
use crate::{logical_width, settle};

fn text_field_width(field: TextField, parent_width: Val, stretch: bool) -> f32 {
    let mut app = widgets_app();
    app.world_mut().spawn(Camera2d);
    let parent = app
        .world_mut()
        .spawn(Node {
            width: parent_width,
            flex_direction: FlexDirection::Column,
            align_items: if stretch {
                AlignItems::Stretch
            } else {
                AlignItems::FlexStart
            },
            ..default()
        })
        .id();
    let field = app.world_mut().spawn((field, ChildOf(parent))).id();
    for _ in 0..6 {
        app.update();
    }
    logical_width(&app, field)
}

fn assert_width(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1.0,
        "width {actual}, expected {expected}"
    );
}

#[test]
fn a_text_field_with_a_minimum_above_its_maximum_is_as_wide_as_the_minimum() {
    let default_max = TextField::new("").with_min_width(px(400));
    assert_width(text_field_width(default_max, Val::Auto, false), 400.0);

    let min_first = TextField::new("")
        .with_min_width(px(400))
        .with_max_width(px(320));
    assert_width(text_field_width(min_first, Val::Auto, false), 400.0);

    let max_first = TextField::new("")
        .with_max_width(px(320))
        .with_min_width(px(400));
    assert_width(text_field_width(max_first, Val::Auto, false), 400.0);

    let stretched = TextField::new("")
        .with_max_width(px(320))
        .with_min_width(px(400));
    assert_eq!(stretched.min_width, px(400));
    assert_eq!(stretched.max_width, px(320));
    assert_width(text_field_width(stretched, px(1000), true), 400.0);
}

#[test]
fn a_text_field_from_a_scene_keeps_its_default_widths() {
    let mut app = App::new();
    app.add_plugins(bevy_stagecraft::HeadlessPlugins::default());
    app.init_resource::<ClearColor>();
    app.add_plugins((bevy::scene::ScenePlugin, bevy_pluim::WidgetsPlugin));
    app.finish();
    app.cleanup();
    app.world_mut().spawn(Camera2d);
    let [hugging, stretching] = [AlignItems::FlexStart, AlignItems::Stretch].map(|align_items| {
        let parent = app
            .world_mut()
            .spawn(Node {
                width: px(1000),
                flex_direction: FlexDirection::Column,
                align_items,
                ..default()
            })
            .id();
        let mut field = app.world_mut().spawn(ChildOf(parent));
        field
            .apply_scene(bsn! { TextField { value: "Amsterdam Centraal" } })
            .unwrap();
        field.id()
    });
    settle(&mut app);

    for (field, width) in [
        (hugging, DEFAULT_MIN_WIDTH_PX),
        (stretching, DEFAULT_MAX_WIDTH_PX),
    ] {
        let component = app.world().get::<TextField>(field).unwrap();
        assert_eq!(component.min_width, px(DEFAULT_MIN_WIDTH_PX));
        assert_eq!(component.max_width, px(DEFAULT_MAX_WIDTH_PX));
        assert_width(logical_width(&app, field), width);
    }
}

#[test]
fn a_text_field_from_a_scene_takes_limits() {
    let mut app = App::new();
    app.add_plugins(bevy_stagecraft::HeadlessPlugins::default());
    app.init_resource::<ClearColor>();
    app.add_plugins((bevy::scene::ScenePlugin, bevy_pluim::WidgetsPlugin));
    app.finish();
    app.cleanup();
    let mut field = app.world_mut().spawn_empty();
    field
        .apply_scene(bsn! {
            TextField {
                max_characters: {Some(6)},
                filter: {Some::<fn(char) -> bool>(|c| c.is_ascii_digit())},
            }
        })
        .unwrap();
    let field = field.id();
    settle(&mut app);

    let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
    let editable = app.world().get::<EditableText>(input).unwrap();
    assert_eq!(editable.max_characters, Some(6));
    assert!(
        app.world()
            .get::<bevy::text::EditableTextFilter>(input)
            .is_some()
    );
}

#[test]
fn a_text_field_value_over_its_maximum_takes_deletions_and_replacements_that_fit() {
    let mut app = widgets_app();
    app.world_mut().spawn(Camera2d);
    let field = app
        .world_mut()
        .spawn(TextField::new("12345").with_max_characters(3))
        .id();
    settle(&mut app);
    let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
    let edit = |app: &mut App, edits: &[TextEdit]| {
        let mut editable = app.world_mut().get_mut::<EditableText>(input).unwrap();
        for edit in edits {
            editable.queue_edit(edit.clone());
        }
        app.update();
        let editable = app.world().get::<EditableText>(input).unwrap();
        editable.value().to_string()
    };
    let nine = || TextEdit::Insert("9".into());

    let deleted = edit(&mut app, &[TextEdit::TextEnd(false), TextEdit::Backspace]);
    assert_eq!(deleted, "1234");
    assert_eq!(edit(&mut app, &[nine()]), "1234");
    assert_eq!(edit(&mut app, &[TextEdit::Left(true), nine()]), "1234");
    assert_eq!(edit(&mut app, &[TextEdit::Left(true), nine()]), "129");
}

#[test]
fn a_long_text_field_error_wraps_within_the_field_and_has_room_below_it() {
    let mut app = widgets_app();
    app.world_mut().spawn(Camera2d);
    let parent = app
        .world_mut()
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..default()
        })
        .id();
    let field = app
        .world_mut()
        .spawn((
            TextField::new(""),
            TextFieldError::new("Wrong"),
            ChildOf(parent),
        ))
        .id();
    let below = app
        .world_mut()
        .spawn((
            Node {
                height: px(10),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let rect = |app: &App, entity: Entity| {
        let node = app.world().get::<ComputedNode>(entity).unwrap();
        let center = app.world().get::<UiGlobalTransform>(entity).unwrap();
        Rect::from_center_size(center.translation, node.size())
    };
    let shown = |app: &mut App| {
        settle(app);
        let message = app.world().get::<TextFieldRefs>(field).unwrap().error();
        let [field, message, below] =
            [field, message.unwrap(), below].map(|entity| rect(app, entity));
        assert!(
            message.min.x >= field.min.x && message.max.x <= field.max.x,
            "{message:?} is not within {field:?}"
        );
        assert!(message.min.y > field.max.y, "{message:?} covers {field:?}");
        assert!(below.min.y >= message.max.y - 0.5, "{below:?}, {message:?}");
        message.height()
    };

    let one_line = shown(&mut app);
    app.world_mut()
        .entity_mut(field)
        .insert(TextFieldError::new(
            "Enter a name of at least three letters, so that this station can be told apart \
             from all the other stations along the line",
        ));
    let wrapped = shown(&mut app);
    assert!(wrapped > 2.0 * one_line, "{wrapped} against {one_line}");

    app.world_mut()
        .entity_mut(field)
        .insert(TextFieldError::new(""));
    settle(&mut app);
    let margin = app.world().get::<Node>(field).unwrap().margin.bottom;
    assert_eq!(margin, px(4), "the room of the long message stayed");
}

#[test]
fn text_field_percentage_bounds_are_relative_to_the_parent() {
    let max = TextField::new("")
        .with_min_width(percent(30))
        .with_max_width(percent(60));
    assert_width(text_field_width(max, px(1000), true), 600.0);

    let min = TextField::new("")
        .with_min_width(percent(50))
        .with_max_width(Val::Auto);
    assert_width(text_field_width(min, px(400), false), 200.0);
}

#[test]
fn text_field_auto_bounds_do_not_constrain_the_width() {
    let auto = || {
        TextField::new("")
            .with_min_width(Val::Auto)
            .with_max_width(Val::Auto)
    };
    assert_width(text_field_width(auto(), px(700), true), 700.0);
    let narrow = text_field_width(auto(), Val::Auto, false);
    assert!(narrow < 160.0, "no default minimum: {narrow}");
}

#[test]
fn a_text_field_viewport_bound_follows_the_window() {
    let (window_width, _) = DEFAULT_WINDOW_SIZE;
    let expected = window_width as f32 / 2.0;
    let min = TextField::new("")
        .with_min_width(vw(50))
        .with_max_width(Val::Auto);
    assert_width(text_field_width(min, Val::Auto, false), expected);
}

#[test]
fn replacing_a_text_field_changes_its_widths_without_respawning_or_a_change_event() {
    #[derive(Resource, Default)]
    struct Changes(usize);

    let mut app = widgets_app();
    app.init_resource::<Changes>();
    app.world_mut().spawn(Camera2d);
    let parent = app
        .world_mut()
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..default()
        })
        .id();
    let field = app
        .world_mut()
        .spawn((TextField::new("Alpha"), ChildOf(parent)))
        .observe(|_: On<TextFieldChange>, mut changes: ResMut<Changes>| changes.0 += 1)
        .id();
    for _ in 0..6 {
        app.update();
    }
    let refs = *app.world().get::<TextFieldRefs>(field).unwrap();
    let children: Vec<Entity> = app.world().get::<Children>(field).unwrap().iter().collect();
    let before = logical_width(&app, field);
    assert_width(before, 160.0);

    app.world_mut()
        .entity_mut(field)
        .insert(TextField::new("Alpha").with_min_width(px(400)));
    for _ in 0..6 {
        app.update();
    }

    assert_width(logical_width(&app, field), 400.0);
    assert_eq!(
        app.world().get::<TextFieldRefs>(field).unwrap().input(),
        refs.input()
    );
    let after: Vec<Entity> = app.world().get::<Children>(field).unwrap().iter().collect();
    assert_eq!(after, children, "the parts are not respawned");
    assert_eq!(app.world().get_resource::<Changes>().unwrap().0, 0);
}

#[test]
fn reinserting_a_text_field_updates_value_placeholder_name_and_widths_without_events() {
    #[derive(Resource, Default)]
    struct Events(usize);

    let mut app = widgets_app();
    app.init_resource::<Events>();
    app.world_mut().spawn(Camera2d);
    let parent = app
        .world_mut()
        .spawn(Node {
            align_items: AlignItems::FlexStart,
            ..default()
        })
        .id();
    let field = app
        .world_mut()
        .spawn((
            TextField::new("Alpha")
                .with_placeholder("Old")
                .with_name("Old name"),
            ChildOf(parent),
        ))
        .observe(|_: On<TextFieldChange>, mut events: ResMut<Events>| events.0 += 1)
        .observe(|_: On<TextFieldCommit>, mut events: ResMut<Events>| events.0 += 1)
        .id();
    for _ in 0..6 {
        app.update();
    }
    let refs = *app.world().get::<TextFieldRefs>(field).unwrap();

    app.world_mut().entity_mut(field).insert(
        TextField::new("")
            .with_placeholder("New")
            .with_name("New name")
            .with_min_width(px(300)),
    );
    for _ in 0..6 {
        app.update();
    }

    let world = app.world();
    assert_eq!(
        world.get::<TextFieldRefs>(field).unwrap().input(),
        refs.input()
    );
    assert_eq!(
        world
            .get::<EditableText>(refs.input())
            .unwrap()
            .value()
            .to_string(),
        ""
    );
    assert_eq!(world.get::<Text>(refs.placeholder()).unwrap().0, "New");
    assert_eq!(
        world.get::<Node>(refs.placeholder()).unwrap().display,
        Display::Flex
    );
    assert_eq!(world.get::<Node>(field).unwrap().min_width, px(300));
    let node = world.get::<AccessibilityNode>(refs.input()).unwrap();
    assert_eq!(node.label(), Some("New name"));
    assert_eq!(
        world.get_resource::<Events>().unwrap().0,
        0,
        "no change or commit"
    );
}

fn left_edge(app: &App, entity: Entity) -> f32 {
    let world = app.world();
    let node = world.get::<ComputedNode>(entity).unwrap();
    (world
        .get::<UiGlobalTransform>(entity)
        .unwrap()
        .translation
        .x
        - node.size().x / 2.0)
        * node.inverse_scale_factor()
}

fn spawn_icon_field(app: &mut App, field: TextField) -> Entity {
    app.world_mut().spawn(Camera2d);
    let parent = app
        .world_mut()
        .spawn(Node {
            align_items: AlignItems::FlexStart,
            ..default()
        })
        .id();
    let field = app.world_mut().spawn((field, ChildOf(parent))).id();
    for _ in 0..6 {
        app.update();
    }
    field
}

#[test]
fn a_text_field_icon_sits_at_the_left_edge_and_the_text_and_placeholder_start_after_it() {
    let image: Handle<Image> = bevy::asset::uuid_handle!("3e9f4051-6273-4d84-8eb5-a0b6fc718b29");
    let mut app = widgets_app();
    let field = spawn_icon_field(&mut app, TextField::new("").with_placeholder("Filter"));
    let refs = *app.world().get::<TextFieldRefs>(field).unwrap();
    assert_eq!(refs.icon(), None);
    let plain_input = left_edge(&app, refs.input());
    let plain_placeholder = left_edge(&app, refs.placeholder());

    app.world_mut().entity_mut(field).insert(
        TextField::new("")
            .with_placeholder("Filter")
            .with_icon(image.clone()),
    );
    for _ in 0..6 {
        app.update();
    }
    let world = app.world();
    let refs = *world.get::<TextFieldRefs>(field).unwrap();
    let icon = refs.icon().unwrap();
    assert_eq!(world.get::<ImageNode>(icon).unwrap().image, image);
    assert!(world.get::<AccessibilityNode>(icon).is_none());
    assert_eq!(
        world.get::<Children>(field).unwrap().first(),
        Some(&icon),
        "the icon comes first"
    );
    let theme = world.get_resource::<Theme>().unwrap();
    assert_eq!(
        world.get::<ImageNode>(icon).unwrap().color,
        theme.colors().text_secondary
    );

    let field_left = left_edge(&app, field);
    let icon_node = world.get::<ComputedNode>(icon).unwrap();
    let icon_right = icon_node
        .size()
        .x
        .mul_add(icon_node.inverse_scale_factor(), left_edge(&app, icon));
    assert!(
        (left_edge(&app, icon) - field_left - 11.0).abs() < 1.0,
        "inside the left edge"
    );
    assert!(left_edge(&app, refs.input()) >= icon_right - 0.5);
    assert!(left_edge(&app, refs.placeholder()) >= icon_right - 0.5);
    assert!(left_edge(&app, refs.input()) > plain_input);
    assert!(left_edge(&app, refs.placeholder()) > plain_placeholder);

    let field_node = world.get::<ComputedNode>(field).unwrap();
    let field_center = world.get::<UiGlobalTransform>(field).unwrap().translation.y;
    let icon_center = world.get::<UiGlobalTransform>(icon).unwrap().translation.y;
    assert!((field_center - icon_center).abs() * field_node.inverse_scale_factor() < 1.0);

    app.world_mut()
        .entity_mut(field)
        .insert(TextField::new("").with_placeholder("Filter"));
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(
        app.world().get::<TextFieldRefs>(field).unwrap().icon(),
        None
    );
    assert!(app.world().get_entity(icon).is_err());
    assert!((left_edge(&app, refs.input()) - plain_input).abs() < 0.5);
}

#[test]
fn clicking_the_icon_of_a_text_field_focuses_its_input() {
    use bevy::picking::backend::HitData;
    use bevy::picking::pointer::{Location, PointerButton, PointerId};

    let image: Handle<Image> = bevy::asset::uuid_handle!("3e9f4051-6273-4d84-8eb5-a0b6fc718b29");
    let mut app = widgets_app();
    let field = spawn_icon_field(&mut app, TextField::new("").with_icon(image));
    let refs = *app.world().get::<TextFieldRefs>(field).unwrap();
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .clear();

    app.world_mut().trigger(PointerPress {
        entity: refs.icon().unwrap(),
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1,
                    height: 1,
                },
                position: Vec2::ZERO,
            },
        ),
        count: 1,
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.update();
    assert_eq!(
        app.world().get_resource::<InputFocus>().unwrap().get(),
        Some(refs.input())
    );
}

// The headless tests have no fonts, so nothing can be selected there.
#[test]
fn a_paste_into_a_field_of_one_line_reads_what_the_edits_before_it_copied() {
    let mut app = widgets_app();
    let field = spawn_icon_field(&mut app, TextField::new("ab"));
    let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
    app.world_mut()
        .get_resource_mut::<Clipboard>()
        .unwrap()
        .set_text("old")
        .unwrap();
    let mut editable = app.world_mut().get_mut::<EditableText>(input).unwrap();
    for edit in [
        TextEdit::SelectAll,
        TextEdit::Copy,
        TextEdit::TextEnd(false),
        TextEdit::Paste,
        TextEdit::Paste,
        TextEdit::Insert("!".into()),
    ] {
        editable.queue_edit(edit);
    }
    app.update();
    let editable = app.world().get::<EditableText>(input).unwrap();
    assert_eq!(editable.value().to_string(), "ababab!");
}

#[derive(Resource, Default)]
struct NotesCommits(Vec<String>);

fn ten_lines() -> String {
    (1..=10)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A 120 pixel high scroll area holding a three-line field with ten lines of text, one with a
/// single line, and a filler that lets the area scroll.
fn notes_app() -> App {
    let mut app = widgets_app();
    // A fling and a finger's speed go by the clock.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        16,
    )));
    app.init_resource::<NotesCommits>();
    let root = spawn_camera_and_root(app.world_mut());
    let frame = app
        .world_mut()
        .spawn((
            Node {
                width: px(360),
                height: px(180),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    app.world_mut().spawn((
        ScrollArea::bundle(
            |parent| {
                let mut column = parent.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    ..default()
                });
                column.with_children(|contents| {
                    contents
                        .spawn((
                            TextField::new(ten_lines()).with_lines(3),
                            Name::new("notes"),
                            Node {
                                flex_shrink: 0.0,
                                ..default()
                            },
                        ))
                        .observe(
                            |commit: On<TextFieldCommit>, mut commits: ResMut<NotesCommits>| {
                                commits.0.push(commit.value.clone());
                            },
                        );
                    contents.spawn((
                        TextField::new("short").with_lines(3),
                        Name::new("short"),
                        Node {
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ));
                    contents.spawn(Node {
                        height: px(300),
                        flex_shrink: 0.0,
                        ..default()
                    });
                });
            },
            true,
            false,
        ),
        ChildOf(frame),
    ));
    for _ in 0..6 {
        app.update();
    }
    app
}

fn run_notes(app: &mut App, steps: impl IntoIterator<Item = Step>) {
    let report = Scenario::new("a multi-line text field")
        .steps(steps)
        .run_in(app);
    assert!(report.passed(), "{:#?}", report.failures());
}

fn entity_named(app: &mut App, name: &str) -> Entity {
    let world = app.world_mut();
    world
        .query::<(Entity, &Name)>()
        .iter(world)
        .find(|(_, found)| found.as_str() == name)
        .unwrap()
        .0
}

/// The input of the field named `name`.
fn notes_input(app: &mut App, name: &str) -> Entity {
    let field = entity_named(app, name);
    app.world().get::<TextFieldRefs>(field).unwrap().input()
}

fn text_offset(app: &mut App, name: &str) -> f32 {
    let input = notes_input(app, name);
    app.world()
        .get::<EditableText>(input)
        .unwrap()
        .viewport
        .offset
        .y
}

fn area_offset(app: &mut App) -> f32 {
    let world = app.world_mut();
    world
        .query_filtered::<&ScrollPosition, With<ScrollContents>>()
        .single(world)
        .unwrap()
        .y
}

/// Presses `key` with its logical key, which a tapped key has none of but the editor reads.
fn press_named_key(app: &mut App, key_code: KeyCode, logical_key: Key, state: ButtonState) {
    let world = app.world_mut();
    let window = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
        .unwrap();
    world.write_message(KeyboardInput {
        key_code,
        logical_key,
        state,
        text: None,
        repeat: false,
        window,
    });
    for _ in 0..3 {
        app.update();
    }
}

fn line_height(app: &mut App) -> f32 {
    let input = notes_input(app, "notes");
    app.world()
        .get::<EditableText>(input)
        .unwrap()
        .viewport
        .size
        .y
        / 3.0
}

#[test]
fn a_text_field_of_three_lines_is_three_lines_high_and_one_with_a_short_text_does_not_scroll() {
    let mut app = notes_app();
    let single = spawn_icon_field(&mut app, TextField::new("one"));
    let single = app.world().get::<TextFieldRefs>(single).unwrap().input();
    let notes = notes_input(&mut app, "notes");
    let height = |app: &App, input| {
        app.world()
            .get::<ComputedNode>(input)
            .unwrap()
            .content_box()
            .height()
    };
    let one = height(&app, single);
    assert!(
        one.mul_add(-3.0, height(&app, notes)).abs() <= 2.0,
        "{} for {one}",
        height(&app, notes)
    );

    run_notes(
        &mut app,
        [
            Step::move_to(Target::name("short")),
            Step::wheel(0.0, -40.0),
            Step::wait(2),
        ],
    );
    assert_eq!(text_offset(&mut app, "short"), 0.0);
    assert!(
        area_offset(&mut app) > 0.0,
        "a text that fits leaves the wheel"
    );
}

#[test]
fn the_wheel_over_a_text_field_scrolls_its_text_and_not_the_area_around_it() {
    for scale in [1.0, 2.0] {
        wheel_over_notes(scale);
    }
}

fn wheel_over_notes(scale: f32) {
    let mut app = notes_app();
    app.insert_resource(UiScale(scale));
    for _ in 0..6 {
        app.update();
    }
    run_notes(
        &mut app,
        [
            Step::move_to(Target::name("notes")),
            Step::wheel(0.0, 1000.0),
            Step::wait(2),
        ],
    );
    assert_eq!(text_offset(&mut app, "notes"), 0.0, "stops at the start");
    assert_eq!(area_offset(&mut app), 0.0);

    run_notes(&mut app, [Step::wheel(0.0, -20.0), Step::wait(2)]);
    assert_eq!(text_offset(&mut app, "notes"), 20.0 * scale);

    run_notes(&mut app, [Step::wheel(0.0, -1000.0), Step::wait(2)]);
    let end = text_offset(&mut app, "notes");
    let line = line_height(&mut app);
    assert!(
        7.0f32.mul_add(line, -end).abs() < line / 2.0,
        "ten lines less three, not {end} at {line} a line"
    );
    run_notes(&mut app, [Step::wheel(0.0, -40.0), Step::wait(2)]);
    assert_eq!(text_offset(&mut app, "notes"), end);
    assert_eq!(area_offset(&mut app), 0.0, "nothing passes on at the limit");
}

#[test]
fn a_finger_scrolls_the_text_of_a_field_without_selecting_or_panning_the_area() {
    let mut app = notes_app();
    run_notes(
        &mut app,
        [
            Step::move_to(Target::name("notes")),
            Step::wheel(0.0, 1000.0),
            Step::wait(2),
        ],
    );
    let notes = entity_named(&mut app, "notes");
    let center = app
        .world()
        .get::<UiGlobalTransform>(notes)
        .unwrap()
        .translation;
    run_notes(
        &mut app,
        [
            Step::touch_down(Target::screen(center)),
            Step::wait(2),
            Step::touch_move(Target::screen(center - Vec2::new(0.0, 60.0))),
            Step::wait(12),
            Step::touch_up(),
            Step::wait(3),
        ],
    );
    let scrolled = text_offset(&mut app, "notes");
    assert!((scrolled - 60.0).abs() <= 1.0, "{scrolled}");
    assert_eq!(area_offset(&mut app), 0.0);
    let input = notes_input(&mut app, "notes");
    let selected = app
        .world()
        .get::<EditableText>(input)
        .unwrap()
        .editor
        .selected_text()
        .map(str::to_owned);
    assert_eq!(selected, None);
}

#[test]
fn a_finger_on_a_field_whose_text_fits_pans_the_area_around_it() {
    let mut app = notes_app();
    let short = entity_named(&mut app, "short");
    let center = app
        .world()
        .get::<UiGlobalTransform>(short)
        .unwrap()
        .translation;
    run_notes(
        &mut app,
        [
            Step::touch_drag(
                Target::screen(center),
                Target::screen(center - Vec2::new(0.0, 40.0)),
                6,
            ),
            Step::wait(3),
        ],
    );
    assert!(area_offset(&mut app) > 0.0);
    assert_eq!(text_offset(&mut app, "short"), 0.0);
}

#[test]
fn the_caret_keys_move_and_scroll_a_text_field_of_several_lines() {
    let mut app = notes_app();
    let notes = notes_input(&mut app, "notes");
    let line = line_height(&mut app);
    let caret = move |app: &App| {
        app.world()
            .get::<EditableText>(notes)
            .unwrap()
            .editor
            .raw_selection()
            .focus()
            .index()
    };
    // Lines 1 to 9 are 7 bytes with their line break.
    run_notes(
        &mut app,
        [
            Step::move_to(Target::name("notes")),
            Step::wheel(0.0, 1000.0),
            Step::wait(2),
        ],
    );
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(notes, FocusCause::Navigated);
    let press = |app: &mut App, key_code, key| {
        press_named_key(app, key_code, key, ButtonState::Pressed);
    };
    press_named_key(
        &mut app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Pressed,
    );
    press(&mut app, KeyCode::Home, Key::Home);
    press_named_key(
        &mut app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Released,
    );
    assert_eq!(caret(&app), 0);
    assert_eq!(text_offset(&mut app, "notes"), 0.0);

    press(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(caret(&app), 7);
    press(&mut app, KeyCode::PageDown, Key::PageDown);
    assert_eq!(caret(&app), 28, "three lines down");
    assert!(text_offset(&mut app, "notes") >= line);
    press(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    assert_eq!(caret(&app), 21);
    press(&mut app, KeyCode::PageUp, Key::PageUp);
    assert_eq!(caret(&app), 0);
    assert_eq!(text_offset(&mut app, "notes"), 0.0);
    assert_eq!(area_offset(&mut app), 0.0);
    assert!(
        app.world()
            .get_resource::<NotesCommits>()
            .unwrap()
            .0
            .is_empty()
    );
}

#[test]
fn a_long_line_wraps_in_a_text_field_of_several_lines_only() {
    let text = "a long line of words ".repeat(8);
    let mut app = notes_app();
    let single = spawn_icon_field(&mut app, TextField::new(text.clone()));
    let multi = spawn_icon_field(&mut app, TextField::new(text).with_lines(3));
    let lines = |app: &App, field| {
        let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
        app.world()
            .get::<EditableText>(input)
            .unwrap()
            .editor
            .try_layout()
            .unwrap()
            .len()
    };
    assert_eq!(lines(&app, single), 1);
    assert!(lines(&app, multi) > 1);
}

/// Drags a finger on the notes field and lifts or cancels it in the frame of its last move, past
/// the end of the text it scrolls, and returns what is selected.
fn swipe_and_lift(from_the_end: bool, end: PointerAction) -> Option<String> {
    let mut app = notes_app();
    let wheel = if from_the_end { -1000.0 } else { 1000.0 };
    run_notes(
        &mut app,
        [
            Step::move_to(Target::name("notes")),
            Step::wheel(0.0, wheel),
            Step::wait(2),
        ],
    );
    let notes = entity_named(&mut app, "notes");
    let center = app
        .world()
        .get::<UiGlobalTransform>(notes)
        .unwrap()
        .translation;
    let step = Vec2::new(0.0, if from_the_end { -25.0 } else { 25.0 });
    run_notes(
        &mut app,
        [
            Step::touch_down(Target::screen(center)),
            Step::wait(2),
            Step::touch_move(Target::screen(center + step)),
            Step::wait(2),
        ],
    );
    let world = app.world_mut();
    let (id, location) = world
        .query::<(&PointerId, &PointerLocation)>()
        .iter(world)
        .find_map(|(id, pointer)| {
            matches!(id, PointerId::Touch(_)).then(|| (*id, pointer.location.clone()))
        })
        .unwrap();
    let location = location.unwrap();
    let last = Location {
        position: center + step * 2.0,
        ..location.clone()
    };
    world.write_message(PointerInput::new(
        id,
        last.clone(),
        PointerAction::Move {
            delta: last.position - location.position,
        },
    ));
    world.write_message(PointerInput::new(id, last, end));
    for _ in 0..3 {
        app.update();
    }
    let input = notes_input(&mut app, "notes");
    app.world()
        .get::<EditableText>(input)
        .unwrap()
        .editor
        .selected_text()
        .map(str::to_owned)
}

#[test]
fn a_finger_that_lifts_in_the_frame_of_its_last_move_selects_nothing() {
    for from_the_end in [false, true] {
        for end in [
            PointerAction::Release(PointerButton::Primary),
            PointerAction::Cancel,
        ] {
            assert_eq!(
                swipe_and_lift(from_the_end, end),
                None,
                "from the end: {from_the_end}, {end:?}"
            );
        }
    }
}

#[test]
fn a_long_placeholder_and_the_icon_keep_to_the_lines_of_a_text_field() {
    let image: Handle<Image> = bevy::asset::uuid_handle!("3e9f4051-6273-4d84-8eb5-a0b6fc718b29");
    let mut app = widgets_app();
    let field = spawn_icon_field(
        &mut app,
        TextField::new("")
            .with_placeholder("a long placeholder ".repeat(12))
            .with_icon(image)
            .with_lines(3),
    );
    let world = app.world();
    let refs = *world.get::<TextFieldRefs>(field).unwrap();
    // The top and bottom of a node's content box, or of the whole node.
    let edges = |entity, content: bool| {
        let node = world.get::<ComputedNode>(entity).unwrap();
        let center = world
            .get::<UiGlobalTransform>(entity)
            .unwrap()
            .translation
            .y;
        let rect = if content {
            node.content_box()
        } else {
            node.border_box()
        };
        (center + rect.min.y, center + rect.max.y)
    };
    let (lines_top, lines_bottom) = edges(refs.input(), true);
    assert!(
        edges(refs.placeholder(), false).1 > lines_bottom,
        "the placeholder is longer than the field"
    );
    let frame = world.get::<ChildOf>(refs.placeholder()).unwrap().parent();
    let (top, bottom) = edges(frame, false);
    assert!((top - lines_top).abs() <= 1.0, "{top} {lines_top}");
    assert!(
        (bottom - lines_bottom).abs() <= 1.0,
        "{bottom} {lines_bottom}"
    );
    let clip = world.get::<CalculatedClip>(refs.placeholder());
    assert!(
        matches!(clip, Some(CalculatedClip::Rects(clips)) if clips
            .iter()
            .any(|clip| (clip.rect.height() - (bottom - top)).abs() <= 1.0)),
        "cut off at the frame: {clip:?}"
    );
    let icon = edges(refs.icon().unwrap(), false);
    assert!((icon.0 - lines_top).abs() <= 1.0, "{icon:?} {lines_top}");
}

/// A focused field of `field` with all of its text selected, and its window.
fn selected_field(field: TextField) -> (App, Entity, Entity) {
    let mut app = widgets_app();
    app.world_mut().spawn(Camera2d);
    app.init_resource::<Changes>();
    let field = app
        .world_mut()
        .spawn(field)
        .observe(
            |change: On<TextFieldChange>, mut changes: ResMut<Changes>| {
                changes.0.push(change.value.clone());
            },
        )
        .id();
    settle(&mut app);
    let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(input, FocusCause::Navigated);
    app.update();
    app.world_mut()
        .get_mut::<EditableText>(input)
        .unwrap()
        .queue_edit(TextEdit::SelectAll);
    app.update();
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .unwrap();
    (app, input, window)
}

#[derive(Resource, Default)]
struct Changes(Vec<String>);

fn changes(app: &App) -> &[String] {
    &app.world().get_resource::<Changes>().unwrap().0
}

fn preedit(app: &mut App, window: Entity, value: &str) {
    app.world_mut().write_message(Ime::Preedit {
        window,
        value: value.into(),
        cursor: (!value.is_empty()).then_some((value.len(), value.len())),
    });
}

/// What winit sends for a commit: the empty preedit, then the text.
fn commit(app: &mut App, window: Entity, value: &str) {
    preedit(app, window, "");
    app.world_mut().write_message(Ime::Commit {
        window,
        value: value.into(),
    });
    app.update();
}

fn value_and_selection(app: &App, input: Entity) -> (String, Option<String>) {
    let editable = app.world().get::<EditableText>(input).unwrap();
    (
        editable.value().to_string(),
        editable.editor.selected_text().map(ToOwned::to_owned),
    )
}

fn digits(value: &str) -> TextField {
    TextField::new(value)
        .with_max_characters(3)
        .with_filter(|c| c.is_ascii_digit())
}

#[test]
fn an_ime_commit_a_limit_refuses_puts_the_selected_text_back() {
    for refused in ["x", "4567"] {
        let (mut app, input, window) = selected_field(digits("123"));
        preedit(&mut app, window, "nihon");
        app.update();
        assert_eq!(value_and_selection(&app, input).0, "");

        commit(&mut app, window, refused);

        assert_eq!(
            value_and_selection(&app, input),
            ("123".into(), Some("123".into()))
        );
        assert_eq!(changes(&app), ["", "123"]);
    }
}

#[test]
fn an_ime_composition_refused_within_one_frame_leaves_the_text_alone() {
    let (mut app, input, window) = selected_field(digits("123"));
    preedit(&mut app, window, "nihon");
    commit(&mut app, window, "x");

    assert_eq!(
        value_and_selection(&app, input),
        ("123".into(), Some("123".into()))
    );
    assert!(changes(&app).is_empty());
}

/// Wayland sends a commit and the next preedit in one batch.
#[test]
fn an_ime_commit_refused_with_the_next_preedit_in_its_batch_keeps_the_selection() {
    let (mut app, input, window) = selected_field(digits("123"));
    preedit(&mut app, window, "nihon");
    app.update();
    preedit(&mut app, window, "");
    app.world_mut().write_message(Ime::Commit {
        window,
        value: "x".into(),
    });
    preedit(&mut app, window, "go");
    app.update();

    commit(&mut app, window, "y");

    assert_eq!(
        value_and_selection(&app, input),
        ("123".into(), Some("123".into()))
    );
    assert_eq!(changes(&app), ["", "123"]);
}

#[test]
fn an_ime_commit_over_a_selection_counts_the_maximum_without_it() {
    for composes in [false, true] {
        let (mut app, input, window) = selected_field(digits("123"));
        if composes {
            preedit(&mut app, window, "nihon");
            app.update();
        }

        commit(&mut app, window, "456");

        assert_eq!(value_and_selection(&app, input), ("456".into(), None));
    }
}

#[test]
fn an_ime_commit_refused_after_a_canceled_composition_restores_nothing() {
    let (mut app, input, window) = selected_field(digits("123"));
    preedit(&mut app, window, "nihon");
    app.update();
    preedit(&mut app, window, "");
    app.update();
    app.update();

    commit(&mut app, window, "x");

    assert_eq!(value_and_selection(&app, input), (String::new(), None));
}

#[test]
fn a_canceled_ime_composition_leaves_the_selection_removed_until_escape() {
    let (mut app, input, window) = selected_field(TextField::new("123"));
    preedit(&mut app, window, "nihon");
    app.update();

    preedit(&mut app, window, "");
    app.update();

    assert_eq!(value_and_selection(&app, input), (String::new(), None));
    assert_eq!(changes(&app), [""]);

    press_named_key(&mut app, KeyCode::Escape, Key::Escape, ButtonState::Pressed);
    app.update();

    assert_eq!(value_and_selection(&app, input).0, "123");
    assert_eq!(changes(&app), ["", "123"]);
}

#[test]
fn an_ime_commit_of_a_control_character_ends_the_composition_like_a_cancel() {
    for key in ["\u{1b}", "\u{8}", "\r", "\t", "\u{7f}"] {
        let (mut app, input, window) = selected_field(TextField::new("123"));
        preedit(&mut app, window, "nihon");
        app.update();

        commit(&mut app, window, key);

        assert_eq!(value_and_selection(&app, input), (String::new(), None));
        assert_eq!(changes(&app), [""]);
    }
}

#[test]
fn an_ime_commit_of_a_control_character_keeps_a_selection_it_never_composed_over() {
    let (mut app, input, window) = selected_field(TextField::new("123"));

    commit(&mut app, window, "\u{1b}");

    assert_eq!(
        value_and_selection(&app, input),
        ("123".into(), Some("123".into()))
    );
    assert!(changes(&app).is_empty());
}

#[test]
fn an_ime_commit_of_a_line_break_is_inserted() {
    let (mut app, input, window) = selected_field(TextField::new("123").with_lines(3));

    commit(&mut app, window, "\n");

    assert_eq!(value_and_selection(&app, input), ("\n".into(), None));
}

/// The window position of the middle of `entity`.
fn center_of(app: &App, entity: Entity) -> Vec2 {
    app.world()
        .get::<UiGlobalTransform>(entity)
        .unwrap()
        .translation
}

/// The notes field, scrolled to the start of its text, and its middle.
fn notes_at_the_start() -> (App, Vec2) {
    let mut app = notes_app();
    run_notes(
        &mut app,
        [
            Step::move_to(Target::name("notes")),
            Step::wheel(0.0, 1000.0),
            Step::wait(2),
        ],
    );
    let notes = entity_named(&mut app, "notes");
    let center = center_of(&app, notes);
    (app, center)
}

fn caret_of(app: &mut App, name: &str) -> usize {
    let input = notes_input(app, name);
    app.world()
        .get::<EditableText>(input)
        .unwrap()
        .editor
        .raw_selection()
        .focus()
        .index()
}

fn focused(app: &App) -> Option<Entity> {
    app.world().get_resource::<InputFocus>().unwrap().get()
}

fn scroll_bar_of(app: &mut App, name: &str) -> Option<Entity> {
    let field = entity_named(app, name);
    app.world()
        .get::<TextFieldRefs>(field)
        .unwrap()
        .scroll_bar()
}

fn thumb_of(app: &mut App, name: &str) -> Entity {
    let bar = scroll_bar_of(app, name).unwrap();
    let children = app.world().get::<Children>(bar).unwrap();
    children
        .iter()
        .find(|child| app.world().get::<ScrollbarThumb>(*child).is_some())
        .unwrap()
}

/// A finger's tap at `at`.
fn tap_at(at: Vec2) -> [Step; 4] {
    [
        Step::touch_down(Target::screen(at)),
        Step::wait(2),
        Step::touch_up(),
        Step::wait(3),
    ]
}

/// Lifts the finger a scenario left down, where it is: the next scenario does not know of it.
fn lift_finger(app: &mut App) {
    let world = app.world_mut();
    let (id, location) = world
        .query::<(&PointerId, &PointerLocation)>()
        .iter(world)
        .find_map(|(id, pointer)| {
            matches!(id, PointerId::Touch(_)).then(|| (*id, pointer.location.clone()))
        })
        .unwrap();
    world.write_message(PointerInput::new(
        id,
        location.unwrap(),
        PointerAction::Release(PointerButton::Primary),
    ));
    for _ in 0..10 {
        app.update();
    }
}

/// A fast swipe up from `from`, lifted while moving.
fn swipe_up(from: Vec2) -> [Step; 2] {
    [
        Step::touch_drag(
            Target::screen(from),
            Target::screen(from - Vec2::new(0.0, 30.0)),
            3,
        ),
        Step::wait(1),
    ]
}

#[test]
fn the_scroll_bar_of_a_text_field_shows_only_while_its_text_is_longer() {
    let mut app = notes_app();
    let shown = |app: &mut App, name| {
        let bar = scroll_bar_of(app, name).unwrap();
        *app.world().get::<InheritedVisibility>(bar).unwrap()
    };
    assert!(shown(&mut app, "notes").get());
    assert!(!shown(&mut app, "short").get());

    let notes = entity_named(&mut app, "notes");
    let bar = scroll_bar_of(&mut app, "notes").unwrap();
    app.world_mut()
        .entity_mut(notes)
        .insert(TextField::new("one line"));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(scroll_bar_of(&mut app, "notes"), None);
    assert!(app.world().get_entity(bar).is_err());
}

#[test]
fn the_scroll_bar_of_a_text_field_follows_the_text_and_scrolls_it() {
    let (mut app, _) = notes_at_the_start();
    let thumb = thumb_of(&mut app, "notes");
    let top = center_of(&app, thumb);
    run_notes(&mut app, [Step::wheel(0.0, -40.0), Step::wait(3)]);
    let moved = center_of(&app, thumb);
    assert!(moved.y > top.y, "{moved} {top}");

    let focus = focused(&app);
    run_notes(
        &mut app,
        [
            Step::drag(
                Target::screen(moved),
                Target::screen(moved + Vec2::new(0.0, 500.0)),
                5,
            ),
            Step::wait(3),
        ],
    );
    let line = line_height(&mut app);
    let end = text_offset(&mut app, "notes");
    assert!(7.0f32.mul_add(line, -end).abs() < line / 2.0, "{end}");
    assert_eq!(area_offset(&mut app), 0.0);
    assert_eq!(focused(&app), focus, "the bar leaves the focus");

    // A click on the track above the thumb pages up.
    let bar = scroll_bar_of(&mut app, "notes").unwrap();
    let track = center_of(&app, bar);
    let height = app.world().get::<ComputedNode>(bar).unwrap().size().y;
    run_notes(
        &mut app,
        [
            Step::move_to(Target::screen(track - Vec2::new(0.0, height / 2.0 - 2.0))),
            Step::click(),
            Step::wait(3),
        ],
    );
    let paged = text_offset(&mut app, "notes");
    assert!(
        3.0f32.mul_add(-line, end - paged).abs() <= 1.0,
        "{end} {paged}"
    );
    assert_eq!(focused(&app), focus);
}

#[test]
fn a_finger_drags_the_thumb_of_a_text_field() {
    let (mut app, _) = notes_at_the_start();
    let thumb = thumb_of(&mut app, "notes");
    let from = center_of(&app, thumb);
    let before = focused(&app);
    run_notes(
        &mut app,
        [
            Step::touch_drag(
                Target::screen(from),
                Target::screen(from + Vec2::new(0.0, 500.0)),
                5,
            ),
            Step::wait(3),
        ],
    );
    assert!(text_offset(&mut app, "notes") > 0.0);
    assert_eq!(area_offset(&mut app), 0.0);
    assert_eq!(focused(&app), before);
}

#[test]
fn a_swipe_over_a_text_field_flings_its_text_to_a_stop() {
    let (mut app, center) = notes_at_the_start();
    run_notes(&mut app, swipe_up(center));
    let lifted = text_offset(&mut app, "notes");
    for _ in 0..600 {
        app.update();
    }
    let rested = text_offset(&mut app, "notes");
    let line = line_height(&mut app);
    assert!(rested > lifted + 10.0, "{lifted} {rested}");
    assert!(rested <= 7.0f32.mul_add(line, line / 2.0), "{rested}");
    app.update();
    assert_eq!(text_offset(&mut app, "notes"), rested);
    assert_eq!(area_offset(&mut app), 0.0);
}

#[test]
fn a_touch_stops_the_fling_of_a_text_field_and_is_no_tap() {
    let (mut app, center) = notes_at_the_start();
    let before = focused(&app);
    run_notes(&mut app, swipe_up(center));
    run_notes(
        &mut app,
        [Step::touch_down(Target::screen(center)), Step::wait(2)],
    );
    let caught = text_offset(&mut app, "notes");
    lift_finger(&mut app);
    assert_eq!(text_offset(&mut app, "notes"), caught);
    assert_eq!(focused(&app), before);
}

#[test]
fn the_wheel_stops_the_fling_of_a_text_field() {
    let (mut app, center) = notes_at_the_start();
    run_notes(&mut app, swipe_up(center));
    run_notes(
        &mut app,
        [
            Step::move_to(Target::name("notes")),
            Step::wheel(0.0, 10.0),
            Step::wait(1),
        ],
    );
    let wheeled = text_offset(&mut app, "notes");
    run_notes(&mut app, [Step::wait(10)]);
    assert_eq!(text_offset(&mut app, "notes"), wheeled);
}

#[test]
fn a_finger_that_pans_a_text_field_neither_focuses_it_nor_moves_the_caret() {
    let (mut app, center) = notes_at_the_start();
    let other = notes_input(&mut app, "short");
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(other, FocusCause::Navigated);
    app.update();
    let caret = caret_of(&mut app, "notes");

    run_notes(&mut app, swipe_up(center));
    run_notes(&mut app, [Step::wait(10)]);

    assert_eq!(focused(&app), Some(other));
    assert_eq!(caret_of(&mut app, "notes"), caret);
    assert!(
        app.world()
            .get_resource::<NotesCommits>()
            .unwrap()
            .0
            .is_empty()
    );
    assert!(text_offset(&mut app, "notes") > 0.0);
}

#[test]
fn a_finger_that_taps_a_text_field_focuses_it_and_places_the_caret_on_the_lift() {
    let (mut app, center) = notes_at_the_start();
    let input = notes_input(&mut app, "notes");
    let caret = caret_of(&mut app, "notes");
    let before = focused(&app);
    run_notes(
        &mut app,
        [Step::touch_down(Target::screen(center)), Step::wait(3)],
    );
    assert_eq!(focused(&app), before, "not before the lift");
    assert_eq!(caret_of(&mut app, "notes"), caret);
    lift_finger(&mut app);
    assert_eq!(focused(&app), Some(input));
    let placed = caret_of(&mut app, "notes");
    assert_ne!(placed, caret);
    assert!(app.world().get::<TabIndex>(input).is_some());

    // Once focused, a pan still leaves the caret and a tap still moves it.
    run_notes(&mut app, swipe_up(center));
    run_notes(&mut app, [Step::wait(200)]);
    assert_eq!(caret_of(&mut app, "notes"), placed);
    assert_eq!(focused(&app), Some(input));
    run_notes(&mut app, tap_at(center));
    assert_ne!(caret_of(&mut app, "notes"), placed);
}

#[test]
fn a_text_field_disabled_under_a_resting_finger_is_not_focused_by_the_lift() {
    let (mut app, center) = notes_at_the_start();
    let input = notes_input(&mut app, "notes");
    let caret = caret_of(&mut app, "notes");
    let before = focused(&app);
    run_notes(
        &mut app,
        [Step::touch_down(Target::screen(center)), Step::wait(3)],
    );
    let notes = entity_named(&mut app, "notes");
    app.world_mut()
        .entity_mut(notes)
        .insert(InteractionDisabled);
    app.update();
    lift_finger(&mut app);
    assert_eq!(focused(&app), before);
    assert_eq!(caret_of(&mut app, "notes"), caret);
    assert!(app.world().get::<TabIndex>(input).is_none());
}

#[test]
fn a_finger_that_taps_a_text_field_twice_selects_a_word() {
    let (mut app, center) = notes_at_the_start();
    // On the first word of a line; past its end there is no word to select.
    let notes = entity_named(&mut app, "notes");
    let width = app.world().get::<ComputedNode>(notes).unwrap().size().x;
    let word = center - Vec2::new(width / 2.0 - 25.0, 0.0);
    run_notes(&mut app, tap_at(word).into_iter().chain(tap_at(word)));
    let input = notes_input(&mut app, "notes");
    let selected = app
        .world()
        .get::<EditableText>(input)
        .unwrap()
        .editor
        .selected_text()
        .map(str::to_owned);
    assert!(selected.is_some_and(|word| !word.is_empty()));
}

/// The notes app with `field` as its second field, and that field's middle.
fn notes_with_short(field: TextField) -> (App, Vec2) {
    let (mut app, _) = notes_at_the_start();
    let short = entity_named(&mut app, "short");
    app.world_mut().entity_mut(short).insert(field);
    for _ in 0..3 {
        app.update();
    }
    let center = center_of(&app, short);
    (app, center)
}

fn selected_text(app: &App, input: Entity) -> Option<String> {
    app.world()
        .get::<EditableText>(input)
        .unwrap()
        .editor
        .selected_text()
        .map(str::to_owned)
}

#[test]
fn a_finger_that_pans_the_area_from_a_field_that_fits_neither_focuses_it_nor_commits() {
    for lines in [1, 3] {
        let (mut app, center) = notes_with_short(TextField::new("short").with_lines(lines));
        let notes = notes_input(&mut app, "notes");
        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(notes, FocusCause::Navigated);
        app.update();
        let caret = caret_of(&mut app, "short");

        run_notes(&mut app, swipe_up(center));
        run_notes(&mut app, [Step::wait(200)]);

        assert!(area_offset(&mut app) > 0.0, "{lines} lines");
        assert_eq!(focused(&app), Some(notes), "{lines} lines");
        assert_eq!(caret_of(&mut app, "short"), caret, "{lines} lines");
        assert!(
            app.world()
                .get_resource::<NotesCommits>()
                .unwrap()
                .0
                .is_empty()
        );
    }
}

#[test]
fn a_finger_that_drags_a_focused_field_in_a_scroll_area_selects_nothing() {
    let (mut app, center) = notes_with_short(TextField::new("Amsterdam"));
    let input = notes_input(&mut app, "short");
    run_notes(&mut app, tap_at(center));
    assert_eq!(focused(&app), Some(input));
    let caret = caret_of(&mut app, "short");

    run_notes(
        &mut app,
        [
            Step::touch_drag(
                Target::screen(center),
                Target::screen(center - Vec2::new(150.0, 30.0)),
                6,
            ),
            Step::wait(3),
        ],
    );

    assert!(area_offset(&mut app) > 0.0);
    assert_eq!(caret_of(&mut app, "short"), caret);
    assert_eq!(selected_text(&app, input), None);
}

/// A scroll area that scrolls, holding the field "inner" in an area of its own that fits, and
/// the field "other" outside both.
fn nested_app(field: TextField) -> App {
    let mut app = widgets_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        16,
    )));
    let root = spawn_camera_and_root(app.world_mut());
    let frame = app
        .world_mut()
        .spawn((
            Node {
                width: px(360),
                height: px(300),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    app.world_mut().spawn((
        ScrollArea::bundle(
            |parent| {
                parent
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        ..default()
                    })
                    .with_children(|contents| {
                        let filler = |height| Node {
                            height: px(height),
                            flex_shrink: 0.0,
                            ..default()
                        };
                        contents.spawn(filler(150));
                        contents
                            .spawn(Node {
                                height: px(100),
                                flex_shrink: 0.0,
                                flex_direction: FlexDirection::Column,
                                ..default()
                            })
                            .with_children(|inner| {
                                inner.spawn(ScrollArea::bundle(
                                    |parent| {
                                        parent.spawn((field, Name::new("inner")));
                                    },
                                    true,
                                    false,
                                ));
                            });
                        contents.spawn((Name::new("below"), filler(40)));
                        contents.spawn(filler(1000));
                    });
            },
            true,
            false,
        ),
        ChildOf(frame),
    ));
    app.world_mut()
        .spawn((TextField::new("other"), Name::new("other"), ChildOf(root)));
    for _ in 0..6 {
        app.update();
    }
    app
}

fn focus_on(app: &mut App, input: Entity) {
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(input, FocusCause::Navigated);
    app.update();
}

/// Flings the outer area of [`nested_app`] from below the inner one.
fn fling_outer(app: &mut App) {
    let below = entity_named(app, "below");
    let from = center_of(app, below);
    run_notes(app, swipe_up(from));
}

#[test]
fn a_touch_that_stops_an_outer_fling_neither_focuses_nor_places_the_caret_in_a_field_that_fits() {
    for lines in [1, 3] {
        let mut app = nested_app(TextField::new("short").with_lines(lines));
        let other = notes_input(&mut app, "other");
        let inner = notes_input(&mut app, "inner");
        let caret = caret_of(&mut app, "inner");

        fling_outer(&mut app);
        focus_on(&mut app, other);
        let field = entity_named(&mut app, "inner");
        let center = center_of(&app, field);
        run_notes(
            &mut app,
            [Step::touch_down(Target::screen(center)), Step::wait(3)],
        );
        lift_finger(&mut app);

        assert_eq!(focused(&app), Some(other), "{lines} lines");
        assert_eq!(caret_of(&mut app, "inner"), caret, "{lines} lines");

        // With the fling stopped, a tap is a tap again.
        let field = entity_named(&mut app, "inner");
        let center = center_of(&app, field);
        run_notes(&mut app, tap_at(center));
        assert_eq!(focused(&app), Some(inner), "{lines} lines");
    }
}

#[test]
fn a_finger_that_stops_an_outer_fling_on_a_focused_field_selects_nothing() {
    let mut app = nested_app(TextField::new("Amsterdam Centraal"));
    let inner = notes_input(&mut app, "inner");
    let caret = caret_of(&mut app, "inner");

    fling_outer(&mut app);
    focus_on(&mut app, inner);
    let field = entity_named(&mut app, "inner");
    let center = center_of(&app, field);
    run_notes(
        &mut app,
        [
            Step::touch_drag(
                Target::screen(center),
                Target::screen(center - Vec2::new(150.0, 0.0)),
                6,
            ),
            Step::wait(3),
        ],
    );

    assert_eq!(caret_of(&mut app, "inner"), caret);
    assert_eq!(selected_text(&app, inner), None);
}

const LONG_VALUE: &str = "Amsterdam Centraal Amsterdam Centraal Amsterdam Centraal";

/// The notes app with a focused long field of one line, its input and its middle.
fn focused_long_field() -> (App, Entity, Vec2) {
    let (mut app, center) = notes_with_short(TextField::new(LONG_VALUE));
    let input = notes_input(&mut app, "short");
    run_notes(&mut app, tap_at(center));
    assert_eq!(focused(&app), Some(input));
    assert_eq!(sideways_offset(&mut app), 0.0);
    (app, input, center)
}

fn sideways_offset(app: &mut App) -> f32 {
    let input = notes_input(app, "short");
    app.world()
        .get::<EditableText>(input)
        .unwrap()
        .viewport
        .offset
        .x
}

/// Drags a finger from `from` by `by`, resting before the lift so nothing flings.
fn drag_and_rest(from: Vec2, by: Vec2) -> [Step; 5] {
    [
        Step::touch_down(Target::screen(from)),
        Step::wait(2),
        Step::touch_move(Target::screen(from + by)),
        Step::wait(12),
        Step::touch_up(),
    ]
}

#[test]
fn a_finger_scrolls_a_focused_long_field_of_one_line_sideways() {
    let (mut app, input, center) = focused_long_field();
    let caret = caret_of(&mut app, "short");

    run_notes(&mut app, drag_and_rest(center, Vec2::new(-60.0, 20.0)));
    run_notes(&mut app, [Step::wait(3)]);
    let scrolled = sideways_offset(&mut app);
    assert!((scrolled - 60.0).abs() <= 1.0, "{scrolled}");
    assert_eq!(area_offset(&mut app), 0.0);
    assert_eq!(caret_of(&mut app, "short"), caret);
    assert_eq!(selected_text(&app, input), None);

    run_notes(&mut app, drag_and_rest(center, Vec2::new(150.0, 0.0)));
    run_notes(&mut app, [Step::wait(3)]);
    assert_eq!(sideways_offset(&mut app), 0.0, "it stops at the start");
}

#[test]
fn a_mostly_vertical_drag_on_a_focused_long_field_pans_the_area() {
    let (mut app, input, center) = focused_long_field();

    run_notes(&mut app, drag_and_rest(center, Vec2::new(-30.0, -60.0)));
    run_notes(&mut app, [Step::wait(3)]);

    assert!(area_offset(&mut app) > 0.0);
    assert_eq!(sideways_offset(&mut app), 0.0);
    assert_eq!(selected_text(&app, input), None);
}

#[test]
fn a_sideways_drag_leaves_a_long_field_without_the_focus_as_it_was() {
    let (mut app, center) = notes_with_short(TextField::new(LONG_VALUE));
    let before = focused(&app);

    run_notes(&mut app, drag_and_rest(center, Vec2::new(-60.0, 0.0)));
    run_notes(&mut app, [Step::wait(3)]);

    assert_eq!(sideways_offset(&mut app), 0.0);
    assert_eq!(focused(&app), before);
}

#[test]
fn a_swipe_flings_the_text_of_a_field_of_one_line_and_a_touch_stops_it() {
    let (mut app, input, center) = focused_long_field();
    let caret = caret_of(&mut app, "short");
    run_notes(
        &mut app,
        [
            Step::touch_down(Target::screen(center)),
            Step::touch_move(Target::screen(center - Vec2::new(20.0, 0.0))),
            Step::touch_move(Target::screen(center - Vec2::new(40.0, 0.0))),
            Step::touch_up(),
        ],
    );
    let lifted = sideways_offset(&mut app);
    run_notes(&mut app, [Step::wait(5)]);
    let flung = sideways_offset(&mut app);
    assert!(flung > lifted, "{lifted} {flung}");

    run_notes(
        &mut app,
        [Step::touch_down(Target::screen(center)), Step::wait(2)],
    );
    let caught = sideways_offset(&mut app);
    lift_finger(&mut app);
    run_notes(&mut app, [Step::wait(5)]);
    assert_eq!(sideways_offset(&mut app), caught);
    assert_eq!(caret_of(&mut app, "short"), caret);
    assert_eq!(focused(&app), Some(input));
    assert_eq!(area_offset(&mut app), 0.0);
}

#[test]
fn the_wheel_over_a_flinging_field_of_one_line_scrolls_the_area_and_not_the_fling() {
    let (mut app, _, center) = focused_long_field();
    run_notes(
        &mut app,
        [
            Step::touch_down(Target::screen(center)),
            Step::touch_move(Target::screen(center - Vec2::new(20.0, 0.0))),
            Step::touch_move(Target::screen(center - Vec2::new(40.0, 0.0))),
            Step::touch_up(),
            Step::move_to(Target::screen(center)),
            Step::wheel(0.0, -10.0),
            Step::wait(1),
        ],
    );
    let wheeled = sideways_offset(&mut app);
    assert!(area_offset(&mut app) > 0.0);
    run_notes(&mut app, [Step::wait(5)]);
    assert!(sideways_offset(&mut app) > wheeled);
}

#[test]
fn a_focused_long_field_in_a_sideways_row_keeps_sideways_drags_and_gives_up_vertical_ones() {
    let (mut app, input, _) = focused_long_field();
    let short = entity_named(&mut app, "short");
    let column = app.world().get::<ChildOf>(short).unwrap().parent();
    let row = app
        .world_mut()
        .spawn(Node {
            width: px(120),
            overflow: Overflow::scroll_x(),
            flex_shrink: 0.0,
            ..default()
        })
        .id();
    app.world_mut().entity_mut(column).insert_child(1, row);
    app.world_mut().entity_mut(short).insert(ChildOf(row));
    for _ in 0..3 {
        app.update();
    }
    // In the part of the field that the row shows.
    let width = app.world().get::<ComputedNode>(short).unwrap().size().x;
    let center = center_of(&app, short) - Vec2::new(width / 2.0 - 60.0, 0.0);
    assert_eq!(focused(&app), Some(input));
    let row_offset = |app: &App| app.world().get::<ScrollPosition>(row).unwrap().0.x;

    run_notes(&mut app, drag_and_rest(center, Vec2::new(-40.0, 0.0)));
    run_notes(&mut app, [Step::wait(3)]);
    let scrolled = sideways_offset(&mut app);
    assert!(scrolled > 0.0);
    assert_eq!(row_offset(&app), 0.0);
    assert_eq!(area_offset(&mut app), 0.0);

    run_notes(&mut app, drag_and_rest(center, Vec2::new(0.0, -50.0)));
    run_notes(&mut app, [Step::wait(3)]);
    assert!(area_offset(&mut app) > 0.0);
    assert_eq!(row_offset(&app), 0.0);
    assert_eq!(sideways_offset(&mut app), scrolled);
}

#[test]
fn a_finger_that_taps_a_field_of_one_line_in_a_scroll_area_focuses_it_on_the_lift() {
    let (mut app, center) = notes_with_short(TextField::new("short"));
    let input = notes_input(&mut app, "short");
    let before = focused(&app);
    run_notes(
        &mut app,
        [Step::touch_down(Target::screen(center)), Step::wait(3)],
    );
    assert_eq!(focused(&app), before, "not before the lift");
    lift_finger(&mut app);
    assert_eq!(focused(&app), Some(input));
    assert!(app.world().get::<TabIndex>(input).is_some());
}

#[test]
fn a_finger_that_pans_the_area_around_a_sideways_row_from_its_field_does_not_focus_it() {
    let (mut app, _) = notes_with_short(TextField::new("short"));
    let short = entity_named(&mut app, "short");
    let column = app.world().get::<ChildOf>(short).unwrap().parent();
    let row = app
        .world_mut()
        .spawn(Node {
            overflow: Overflow::scroll_x(),
            flex_shrink: 0.0,
            ..default()
        })
        .id();
    app.world_mut().entity_mut(column).insert_child(1, row);
    app.world_mut().entity_mut(short).insert(ChildOf(row));
    for _ in 0..3 {
        app.update();
    }
    let center = center_of(&app, short);
    let before = focused(&app);

    run_notes(&mut app, swipe_up(center));
    run_notes(&mut app, [Step::wait(200)]);

    assert!(area_offset(&mut app) > 0.0);
    assert_eq!(focused(&app), before);
}

#[test]
fn a_finger_drag_selects_in_a_field_with_nothing_to_pan() {
    // Outside any area, and in an area whose contents fit.
    for in_area in [false, true] {
        let (mut app, _) = notes_with_short(TextField::new("Amsterdam Centraal"));
        let (input, center) = if in_area {
            let world = app.world_mut();
            let filler = world
                .query::<(Entity, &Node)>()
                .iter(world)
                .find(|(_, node)| node.height == px(300))
                .unwrap()
                .0;
            world.despawn(filler);
            let notes = entity_named(&mut app, "notes");
            app.world_mut().despawn(notes);
            for _ in 0..3 {
                app.update();
            }
            let short = entity_named(&mut app, "short");
            let center = center_of(&app, short);
            (notes_input(&mut app, "short"), center)
        } else {
            // Below the frame that holds the area.
            let root = app
                .world_mut()
                .spawn(Node {
                    position_type: PositionType::Absolute,
                    top: px(400),
                    ..default()
                })
                .id();
            let field = app
                .world_mut()
                .spawn((TextField::new("Amsterdam Centraal"), ChildOf(root)))
                .id();
            for _ in 0..6 {
                app.update();
            }
            let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
            (input, center_of(&app, field))
        };

        run_notes(
            &mut app,
            [
                Step::touch_drag(
                    Target::screen(center),
                    Target::screen(center - Vec2::new(150.0, 0.0)),
                    6,
                ),
                Step::wait(3),
            ],
        );

        assert_eq!(focused(&app), Some(input), "in an area: {in_area}");
        assert!(
            selected_text(&app, input).is_some_and(|text| !text.is_empty()),
            "in an area: {in_area}"
        );
    }
}

#[test]
fn a_mouse_press_still_focuses_a_text_field_at_once() {
    let (mut app, center) = notes_at_the_start();
    let input = notes_input(&mut app, "notes");
    run_notes(
        &mut app,
        [
            Step::move_to(Target::screen(center)),
            Step::press(),
            Step::wait(2),
        ],
    );
    assert_eq!(focused(&app), Some(input));
}

/// How far the text of the input of `field` is scrolled, and where its caret is.
fn view_and_caret(app: &App, field: Entity) -> (Vec2, usize) {
    let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
    let editable = app.world().get::<EditableText>(input).unwrap();
    (
        editable.viewport.offset,
        editable.editor.raw_selection().focus().index(),
    )
}

#[test]
fn a_long_text_field_value_shows_its_start_until_the_field_takes_the_focus() {
    let long = "Amsterdam Centraal ".repeat(6);
    for lines in [1, 3] {
        let value = if lines == 1 {
            long.clone()
        } else {
            ten_lines()
        };
        let mut app = notes_app();
        let field = spawn_icon_field(&mut app, TextField::new(value.clone()).with_lines(lines));
        assert_eq!(view_and_caret(&app, field), (Vec2::ZERO, value.len()));

        let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(input, FocusCause::Navigated);
        settle(&mut app);
        let (offset, caret) = view_and_caret(&app, field);
        assert_eq!(caret, value.len());
        let scrolled = if lines == 1 { offset.x } else { offset.y };
        assert!(scrolled > 0.0, "{lines} lines: {offset}");
    }
}

#[test]
fn a_long_text_field_value_inserted_again_shows_its_start_unless_the_field_has_the_focus() {
    let mut app = notes_app();
    let field = spawn_icon_field(&mut app, TextField::new(""));
    let insert = |app: &mut App, value: &str| {
        app.world_mut()
            .entity_mut(field)
            .insert(TextField::new(value.repeat(6)));
        settle(app);
        view_and_caret(app, field).0.x
    };
    assert_eq!(insert(&mut app, "Amsterdam Centraal "), 0.0);

    let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(input, FocusCause::Navigated);
    settle(&mut app);
    assert!(insert(&mut app, "Rotterdam Centraal ") > 0.0);
}

#[test]
fn a_press_on_a_long_text_field_value_places_the_caret_in_the_start_that_shows() {
    let mut app = notes_app();
    let field = spawn_icon_field(&mut app, TextField::new("Amsterdam Centraal ".repeat(6)));
    app.world_mut()
        .entity_mut(field)
        .insert(Name::new("station"));
    let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
    let center = center_of(&app, input);
    let left = center - Vec2::new(logical_width(&app, input) / 4.0, 0.0);
    run_notes(
        &mut app,
        [
            Step::move_to(Target::screen(left)),
            Step::click(),
            Step::wait(2),
        ],
    );

    assert_eq!(focused(&app), Some(input));
    let (offset, caret) = view_and_caret(&app, field);
    assert_eq!(offset.x, 0.0);
    assert!(caret > 0 && caret < "Amsterdam Centraal ".len(), "{caret}");
}
