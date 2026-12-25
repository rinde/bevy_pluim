//! `slider` tests.

use crate::helpers::{
    background, headless_app, is_hovered, lay_out, move_hover, pointer_location, real_input,
    wheel_app,
};
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::InputFocus;
use bevy::picking::events::{PointerEnter, PointerLeave, PointerOut, PointerOver, PointerRelease};
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::{
    SetSliderValue, SliderDragState, SliderRange, SliderStep, SliderValue, SliderValueChange,
    TrackClick, ValueChange,
};
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::UiRoot;
use bevy_pluim::slider::{Slider, SliderRefs};
use bevy_pluim::theme::{Theme, ThemeMode};

#[test]
fn a_slider_is_a_slider_node_with_its_value_bounds_and_step() {
    let mut app = headless_app();
    let world = app.world_mut();
    world.spawn((Camera2d, UiRoot));
    let stepped = world
        .spawn(
            Slider::new(2.0, 0.0, 10.0)
                .unwrap()
                .with_step(1.0)
                .unwrap()
                .with_format(|value| format!("{value:.0} km"))
                .with_name("Distance"),
        )
        .id();
    let continuous = world.spawn(Slider::new(25.0, 0.0, 100.0).unwrap()).id();
    app.update();
    app.update();

    let node = |app: &App, entity: Entity| -> AccessibilityNode {
        app.world()
            .entity(entity)
            .get::<AccessibilityNode>()
            .unwrap()
            .clone()
    };
    let stepped_node = node(&app, stepped);
    assert_eq!(stepped_node.role(), accesskit::Role::Slider);
    assert_eq!(stepped_node.numeric_value(), Some(2.0));
    assert_eq!(stepped_node.min_numeric_value(), Some(0.0));
    assert_eq!(stepped_node.max_numeric_value(), Some(10.0));
    assert_eq!(stepped_node.numeric_value_step(), Some(1.0));
    assert_eq!(stepped_node.value(), Some("2 km"));
    assert_eq!(stepped_node.label(), Some("Distance"));

    let continuous_node = node(&app, continuous);
    assert_eq!(continuous_node.role(), accesskit::Role::Slider);
    assert_eq!(continuous_node.numeric_value(), Some(25.0));
    assert_eq!(continuous_node.min_numeric_value(), Some(0.0));
    assert_eq!(continuous_node.max_numeric_value(), Some(100.0));
    assert_eq!(continuous_node.numeric_value_step(), Some(1.0));
    assert_eq!(continuous_node.value(), None);
    assert_eq!(continuous_node.label(), None);

    app.world_mut().trigger(SetSliderValue {
        entity: stepped,
        change: SliderValueChange::Absolute(7.0),
    });
    app.update();
    let stepped_node = node(&app, stepped);
    assert_eq!(stepped_node.numeric_value(), Some(7.0));
    assert_eq!(stepped_node.value(), Some("7 km"));

    app.world_mut()
        .entity_mut(stepped)
        .insert(Slider::new(7.0, 0.0, 10.0).unwrap().with_step(1.0).unwrap());
    app.update();
    assert_eq!(node(&app, stepped).value(), None);
}

#[test]
fn a_zero_range_slider_has_finite_data_and_keys_cannot_change_its_value() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    #[derive(Resource, Default)]
    struct Seen(Vec<f32>);

    let mut app = headless_app();
    app.init_resource::<Seen>();
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let world = app.world_mut();
    world.spawn((Camera2d, UiRoot));
    let slider = world
        .spawn(Slider::new(9.0, 3.0, 3.0).unwrap().with_step(1.0).unwrap())
        .observe(|change: On<ValueChange<f32>>, mut seen: ResMut<Seen>| {
            seen.0.push(change.value);
        })
        .id();
    app.update();
    app.update();
    app.world_mut()
        .insert_resource(InputFocus::from_entity(slider));
    for key in [
        (KeyCode::ArrowRight, Key::ArrowRight),
        (KeyCode::ArrowLeft, Key::ArrowLeft),
        (KeyCode::Home, Key::Home),
        (KeyCode::End, Key::End),
    ] {
        app.world_mut().write_message(KeyboardInput {
            key_code: key.0,
            logical_key: key.1,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        app.update();
    }

    let entity = app.world().entity(slider);
    assert!((entity.get::<SliderValue>().unwrap().0 - 3.0).abs() < f32::EPSILON);
    assert!(
        app.world()
            .get_resource::<Seen>()
            .unwrap()
            .0
            .iter()
            .all(|value| (*value - 3.0).abs() < f32::EPSILON),
        "no key may report a changed value"
    );
    let node = entity.get::<AccessibilityNode>().unwrap();
    for number in [
        node.numeric_value(),
        node.min_numeric_value(),
        node.max_numeric_value(),
        node.numeric_value_step(),
    ] {
        assert!(number.unwrap().is_finite());
    }
    assert_eq!(node.numeric_value(), Some(3.0));
    let refs = *entity.get::<SliderRefs>().unwrap();
    let left = app.world().entity(refs.thumb()).get::<Node>().unwrap().left;
    let width = app.world().entity(refs.fill()).get::<Node>().unwrap().width;
    for val in [left, width] {
        assert!(matches!(val, Val::Percent(percent) if percent.is_finite()));
    }
}

#[test]
fn a_slider_without_a_label_leaves_the_apps_right_margin_alone() {
    let mut app = headless_app();
    let world = app.world_mut();
    world.spawn((Camera2d, UiRoot));
    let margin = UiRect::all(Val::Px(8.0));
    let slider = world
        .spawn((
            Slider::new(0.0, 0.0, 1.0).unwrap(),
            Node {
                margin,
                ..default()
            },
        ))
        .id();
    app.update();
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .light_dark_toggle();
    app.update();
    let node = app.world().entity(slider).get::<Node>().unwrap();
    assert_eq!(node.margin, margin);
}

#[test]
fn a_slider_thumb_takes_the_themes_control_radius_and_keeps_it_while_used() {
    let mut app = headless_app();
    let world = app.world_mut();
    world.spawn((Camera2d, UiRoot));
    let slider = world.spawn(Slider::new(2.0, 0.0, 10.0).unwrap()).id();
    app.update();
    app.update();
    let thumb = app
        .world()
        .entity(slider)
        .get::<SliderRefs>()
        .unwrap()
        .thumb();
    let radius = |app: &App| {
        app.world()
            .entity(thumb)
            .get::<Node>()
            .unwrap()
            .border_radius
    };
    let control_radius = app.world().get_resource::<Theme>().unwrap().control_radius;
    assert_eq!(radius(&app), BorderRadius::all(control_radius));

    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .control_radius = Val::Px(3.0);
    app.update();
    assert_eq!(radius(&app), BorderRadius::all(Val::Px(3.0)));

    let own_radius = BorderRadius::all(Val::Px(9.0));
    app.world_mut()
        .entity_mut(thumb)
        .get_mut::<Node>()
        .unwrap()
        .border_radius = own_radius;
    app.world_mut().trigger(SetSliderValue {
        entity: slider,
        change: SliderValueChange::Absolute(7.0),
    });
    app.update();
    assert_eq!(
        app.world().entity(thumb).get::<Node>().unwrap().left,
        Val::Percent(70.0)
    );
    assert_eq!(radius(&app), own_radius);
}

fn settled_slider() -> (App, Entity, Entity, Entity) {
    let mut app = headless_app();
    let world = app.world_mut();
    world.spawn((Camera2d, UiRoot));
    let slider = world.spawn(Slider::new(2.0, 0.0, 10.0).unwrap()).id();
    app.update();
    app.update();
    let refs = *app.world().entity(slider).get::<SliderRefs>().unwrap();
    (app, slider, refs.thumb(), refs.fill())
}

#[test]
fn an_inserted_slider_value_is_brought_into_the_range_and_onto_a_step() {
    #[derive(Resource, Default)]
    struct Inserts(usize);

    let mut app = headless_app();
    app.init_resource::<Inserts>();
    app.add_observer(|_: On<Insert<SliderValue>>, mut inserts: ResMut<Inserts>| inserts.0 += 1);
    let world = app.world_mut();
    world.spawn((Camera2d, UiRoot));
    let slider = world
        .spawn(
            Slider::new(20.0, 10.0, 110.0)
                .unwrap()
                .with_step(5.0)
                .unwrap()
                .with_format(|value| format!("{value} km")),
        )
        .id();
    app.update();
    app.update();
    let refs = *app.world().get::<SliderRefs>(slider).unwrap();
    let text = app.world().get::<Children>(refs.label().unwrap()).unwrap()[0];

    for (inserted, expected, percent, reinserts) in [
        (150.0, 110.0, 100.0, 1),
        (-50.0, 10.0, 0.0, 1),
        (62.0, 60.0, 50.0, 1),
        (85.0, 85.0, 75.0, 0),
        (f32::NAN, 10.0, 0.0, 1),
        (f32::INFINITY, 10.0, 0.0, 1),
    ] {
        app.world_mut().get_resource_mut::<Inserts>().unwrap().0 = 0;
        app.world_mut()
            .entity_mut(slider)
            .insert(SliderValue(inserted));
        app.update();
        let world = app.world();
        assert_eq!(
            world.get::<SliderValue>(slider),
            Some(&SliderValue(expected)),
            "{inserted}"
        );
        assert_eq!(
            world.get_resource::<Inserts>().unwrap().0,
            1 + reinserts,
            "{inserted}"
        );
        assert_eq!(
            world.get::<Node>(refs.thumb()).unwrap().left,
            Val::Percent(percent),
            "{inserted}"
        );
        assert_eq!(
            world.get::<Node>(refs.fill()).unwrap().width,
            Val::Percent(percent),
            "{inserted}"
        );
        assert_eq!(world.get::<Text>(text).unwrap().0, format!("{expected} km"));
        assert_eq!(
            world
                .get::<AccessibilityNode>(slider)
                .unwrap()
                .numeric_value(),
            Some(f64::from(expected))
        );
    }
}

#[test]
fn an_inserted_slider_value_stays_where_the_step_reaches_the_f32_spacing() {
    #[derive(Resource, Default)]
    struct Inserts(usize);

    let mut app = headless_app();
    app.init_resource::<Inserts>();
    app.add_observer(|_: On<Insert<SliderValue>>, mut inserts: ResMut<Inserts>| inserts.0 += 1);
    let world = app.world_mut();
    world.spawn((Camera2d, UiRoot));
    let config = Slider::new(0.0, -1_352_857.1, 4.2e10)
        .unwrap()
        .with_step(0.25)
        .unwrap();
    let slider = world.spawn(config).id();
    app.update();
    app.update();

    app.world_mut().get_resource_mut::<Inserts>().unwrap().0 = 0;
    for _ in 0..2 {
        app.world_mut()
            .entity_mut(slider)
            .insert(SliderValue(4_080_000.0));
        app.update();
        assert_eq!(
            app.world().get::<SliderValue>(slider),
            Some(&SliderValue(4_080_000.0))
        );
    }
    assert_eq!(app.world().get_resource::<Inserts>().unwrap().0, 2);
}

fn value_slider() -> Slider {
    Slider::new(20.0, 10.0, 110.0)
        .unwrap()
        .with_step(5.0)
        .unwrap()
}

#[test]
fn the_configured_value_wins_over_a_slider_value_spawned_beside_the_slider() {
    let mut app = headless_app();
    app.world_mut().spawn((Camera2d, UiRoot));
    for spawned in [60.0, 62.0, 150.0, f32::NAN] {
        let slider = app
            .world_mut()
            .spawn((value_slider(), SliderValue(spawned)))
            .id();
        app.update();
        assert_eq!(
            app.world().get::<SliderValue>(slider),
            Some(&SliderValue(20.0)),
            "{spawned}"
        );
    }
}

#[test]
fn two_inserts_of_a_slider_value_in_one_batch_end_on_the_last() {
    let mut app = headless_app();
    app.world_mut().spawn((Camera2d, UiRoot));
    let slider = app.world_mut().spawn(value_slider()).id();
    app.update();
    for (first, second, expected) in [
        (150.0, 50.0, 50.0),
        (50.0, 150.0, 110.0),
        (150.0, 62.0, 60.0),
    ] {
        let world = app.world_mut();
        world.commands().queue(move |world: &mut World| {
            world.insert_batch([(slider, SliderValue(first)), (slider, SliderValue(second))]);
        });
        world.flush();
        app.update();
        assert_eq!(
            app.world().get::<SliderValue>(slider),
            Some(&SliderValue(expected)),
            "{first} then {second}"
        );
    }
}

#[test]
fn a_slider_released_away_from_the_control_goes_back_to_rest() {
    let (mut app, slider, thumb, _) = settled_slider();
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert_eq!(background(&app, thumb), colors.card_surface);

    app.world_mut().entity_mut(slider).insert(Pressed);
    app.update();
    assert_eq!(background(&app, thumb), colors.accent);

    // The pointer is not on the slider (`Hovered` is false) when the press ends.
    app.world_mut().entity_mut(slider).remove::<Pressed>();
    app.update();
    assert_eq!(background(&app, thumb), colors.card_surface);
}

#[test]
fn a_slider_follows_being_disabled_and_enabled_again() {
    let (mut app, slider, thumb, fill) = settled_slider();
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert_eq!(background(&app, fill), colors.slider_fill);

    app.world_mut()
        .entity_mut(slider)
        .insert(InteractionDisabled);
    app.update();
    assert_eq!(background(&app, fill), colors.text_disabled);
    assert_eq!(background(&app, thumb), colors.card_surface);

    app.world_mut()
        .entity_mut(slider)
        .remove::<InteractionDisabled>();
    app.update();
    assert_eq!(background(&app, fill), colors.slider_fill);
}

#[test]
fn a_slider_follows_a_drag_and_a_value_change() {
    let (mut app, slider, thumb, fill) = settled_slider();
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();

    app.world_mut()
        .entity_mut(slider)
        .get_mut::<SliderDragState>()
        .unwrap()
        .dragging = true;
    app.update();
    assert_eq!(background(&app, thumb), colors.accent);

    app.world_mut()
        .entity_mut(slider)
        .get_mut::<SliderDragState>()
        .unwrap()
        .dragging = false;
    app.world_mut().trigger(SetSliderValue {
        entity: slider,
        change: SliderValueChange::Absolute(5.0),
    });
    app.update();
    assert_eq!(background(&app, thumb), colors.card_surface);
    assert_eq!(
        app.world().entity(fill).get::<Node>().unwrap().width,
        Val::Percent(50.0)
    );
}

#[test]
fn a_slider_pressed_and_enabled_in_the_same_frame_ends_up_resting_and_enabled() {
    let (mut app, slider, thumb, fill) = settled_slider();
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    app.world_mut()
        .entity_mut(slider)
        .insert((Pressed, InteractionDisabled));
    app.update();
    app.world_mut()
        .entity_mut(slider)
        .remove::<(Pressed, InteractionDisabled)>();
    app.update();
    assert_eq!(background(&app, thumb), colors.card_surface);
    assert_eq!(background(&app, fill), colors.slider_fill);
}

#[test]
fn a_theme_change_restyles_a_pressed_slider_and_idle_frames_leave_it_alone() {
    let (mut app, slider, thumb, _) = settled_slider();
    app.world_mut().entity_mut(slider).insert(Pressed);
    app.update();

    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(ThemeMode::Dark);
    app.update();
    let dark = *app.world().get_resource::<Theme>().unwrap().colors();
    assert_eq!(background(&app, thumb), dark.accent);

    let own = Color::srgb(0.1, 0.2, 0.3);
    app.world_mut()
        .entity_mut(thumb)
        .get_mut::<BackgroundColor>()
        .unwrap()
        .0 = own;
    app.update();
    assert_eq!(background(&app, thumb), own);
}

#[test]
fn a_slider_gives_the_label_margin_back_when_inserted_again_without_a_format() {
    let mut app = headless_app();
    let world = app.world_mut();
    world.spawn((Camera2d, UiRoot));
    let slider = world
        .spawn(
            Slider::new(1.0, 0.0, 10.0)
                .unwrap()
                .with_format(|v| format!("{v}")),
        )
        .id();
    app.update();
    app.update();
    let margin = |app: &App| {
        app.world()
            .entity(slider)
            .get::<Node>()
            .unwrap()
            .margin
            .right
    };
    assert!(matches!(margin(&app), Val::Px(px) if px > 0.0));
    app.world_mut()
        .entity_mut(slider)
        .insert(Slider::new(1.0, 0.0, 10.0).unwrap());
    app.update();
    app.update();
    assert_eq!(margin(&app), Val::Px(0.0));
}

#[test]
fn reinserting_a_slider_updates_its_range_format_name_and_value() {
    let mut app = headless_app();
    app.world_mut().spawn((Camera2d, UiRoot));
    let slider = app
        .world_mut()
        .spawn(
            Slider::new(2.0, 0.0, 10.0)
                .unwrap()
                .with_step(1.0)
                .unwrap()
                .with_format(|value| format!("{value:.0} km"))
                .with_name("Distance"),
        )
        .id();
    app.update();
    app.update();
    let parts_before = app.world().get::<SliderRefs>(slider).unwrap().label();

    app.world_mut().entity_mut(slider).insert(
        Slider::new(50.0, 0.0, 100.0)
            .unwrap()
            .with_step(10.0)
            .unwrap()
            .with_format(|value| format!("{value:.0} %"))
            .with_name("Speed"),
    );
    app.update();
    app.update();

    let world = app.world();
    assert_eq!(world.get::<SliderValue>(slider), Some(&SliderValue(50.0)));
    assert_eq!(
        world.get::<SliderRange>(slider),
        Some(&SliderRange::new(0.0, 100.0))
    );
    assert_eq!(world.get::<SliderStep>(slider), Some(&SliderStep(10.0)));
    let node = world.get::<AccessibilityNode>(slider).unwrap();
    assert_eq!(node.label(), Some("Speed"));
    assert_eq!(node.value(), Some("50 %"));
    assert_eq!(node.max_numeric_value(), Some(100.0));
    let parts_after = world.get::<SliderRefs>(slider).unwrap().label();
    assert_ne!(parts_before, parts_after, "the parts are rebuilt");
    if let Some(old) = parts_before {
        assert!(world.get_entity(old).is_err(), "no stale label");
    }
}

#[test]
fn two_inserts_of_a_slider_in_one_command_batch_build_one_set_of_parts_and_the_last_wins() {
    let mut app = headless_app();
    let slider = app.world_mut().spawn(Node::default()).id();
    let app_child = app
        .world_mut()
        .spawn((Node::default(), ChildOf(slider)))
        .id();
    app.world_mut().commands().queue(move |world: &mut World| {
        // Both inserts happen before the hooks' own commands run.
        world.insert_batch([
            (slider, Slider::new(2.0, 0.0, 10.0).unwrap()),
            (
                slider,
                Slider::new(30.0, 0.0, 100.0)
                    .unwrap()
                    .with_format(|value| format!("{value:.0} km")),
            ),
        ]);
    });
    app.world_mut().flush();
    app.update();
    app.update();

    let refs = *app.world().get::<SliderRefs>(slider).unwrap();
    let children = app.world().get::<Children>(slider).unwrap();
    assert_eq!(children.len(), 5);
    assert!(children.contains(&app_child));
    let label = refs.label().unwrap();
    let text = app.world().get::<Children>(label).unwrap()[0];
    assert_eq!(app.world().get::<Text>(text).unwrap().0, "30 km");
    assert_eq!(app.world().get::<SliderValue>(slider).unwrap().0, 30.0);
}

#[derive(Resource, Default)]
struct Changes(Vec<(f32, bool)>);

/// A laid out slider at 0 of 10 that applies and records its value changes.
fn pointed_slider() -> (App, Entity, Entity) {
    let mut app = wheel_app();
    app.init_resource::<Changes>();
    let root = app.world_mut().spawn(Node::default()).id();
    let slider = app
        .world_mut()
        .spawn((Slider::new(0.0, 0.0, 10.0).unwrap(), ChildOf(root)))
        .observe(
            |change: On<ValueChange<f32>>, mut changes: ResMut<Changes>| {
                changes.0.push((change.value, change.is_final));
            },
        )
        .id();
    app.update();
    let thumb = app.world().get::<SliderRefs>(slider).unwrap().thumb();
    lay_out(&mut app, slider, Vec2::new(200.0, 20.0), Vec2::ZERO);
    (app, slider, thumb)
}

fn value_changes(app: &App) -> &[(f32, bool)] {
    &app.world().get_resource::<Changes>().unwrap().0
}

fn drag_with(app: &mut App, target: Entity, button: PointerButton, pointer: PointerId) {
    let start = Vec2::new(50.0, 0.0);
    let end = start + Vec2::new(30.0, 0.0);
    real_input(app, pointer, target, start, PointerAction::Press(button));
    let delta = end - start;
    real_input(app, pointer, target, end, PointerAction::Move { delta });
    real_input(app, pointer, target, end, PointerAction::Release(button));
}

#[test]
fn a_secondary_or_middle_press_or_drag_leaves_a_slider_alone() {
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        let (mut app, slider, thumb) = pointed_slider();
        for target in [slider, thumb] {
            drag_with(&mut app, target, button, PointerId::Mouse);
        }
        assert_eq!(value_changes(&app), [], "{button:?}");
        let entity = app.world().entity(slider);
        assert!(!entity.contains::<Pressed>());
        assert!(!entity.get::<SliderDragState>().unwrap().dragging);
        assert_eq!(
            entity
                .get::<bevy::ui_widgets::Slider>()
                .unwrap()
                .track_click,
            TrackClick::Snap
        );
    }
}

#[test]
fn a_primary_press_and_a_finger_still_drive_a_slider() {
    for pointer in [PointerId::Mouse, PointerId::Touch(1)] {
        let (mut app, slider, thumb) = pointed_slider();
        for target in [slider, thumb] {
            drag_with(&mut app, target, PointerButton::Primary, pointer);
        }
        assert!(value_changes(&app).iter().any(|&(_, is_final)| is_final));
        assert!(!app.world().entity(slider).contains::<Pressed>());
    }
}

#[test]
fn another_button_joining_a_primary_drag_ends_it() {
    let (mut app, slider, thumb) = pointed_slider();
    let at = |x| Vec2::new(x, 0.0);
    let primary = PointerAction::Press(PointerButton::Primary);
    let step = PointerAction::Move { delta: at(20.0) };
    real_input(&mut app, PointerId::Mouse, thumb, at(0.0), primary);
    real_input(&mut app, PointerId::Mouse, thumb, at(20.0), step);
    let secondary = PointerAction::Press(PointerButton::Secondary);
    real_input(&mut app, PointerId::Mouse, thumb, at(20.0), secondary);
    real_input(&mut app, PointerId::Mouse, thumb, at(40.0), step);
    let entity = app.world().entity(slider);
    assert!(!entity.get::<SliderDragState>().unwrap().dragging);
    assert!(!entity.contains::<Pressed>());
    assert_eq!(
        value_changes(&app).last().map(|change| change.1),
        Some(true)
    );
    let ended = value_changes(&app).len();
    real_input(&mut app, PointerId::Mouse, thumb, at(60.0), step);
    assert_eq!(value_changes(&app).len(), ended);
}

#[test]
fn another_button_held_on_a_slider_before_a_finger_took_it_leaves_the_drag_alone() {
    let at = |x| Vec2::new(x, 0.0);
    let step = PointerAction::Move { delta: at(20.0) };
    let finger = PointerId::Touch(1);
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        for (moved_first, on_track) in [(false, false), (false, true), (true, false), (true, true)]
        {
            let case = format!("{button:?}, moved first: {moved_first}, on track: {on_track}");
            let (mut app, slider, thumb) = pointed_slider();
            let target = if on_track { slider } else { thumb };
            let mouse = |app: &mut App, x, action| {
                real_input(app, PointerId::Mouse, target, at(x), action);
            };
            mouse(&mut app, 0.0, PointerAction::Press(button));
            if moved_first {
                mouse(&mut app, 20.0, step);
            }
            let press = PointerAction::Press(PointerButton::Primary);
            real_input(&mut app, finger, target, at(0.0), press);
            real_input(&mut app, finger, target, at(20.0), step);
            let held = value_changes(&app).to_vec();
            // A thumb press adds none.
            let pressed = app.world().entity(slider).contains::<Pressed>();

            mouse(&mut app, 60.0, step);
            mouse(&mut app, 60.0, PointerAction::Release(button));
            assert_eq!(value_changes(&app), held, "{case}");
            let entity = app.world().entity(slider);
            assert_eq!(entity.contains::<Pressed>(), pressed, "{case}");
            assert!(entity.get::<SliderDragState>().unwrap().dragging, "{case}");

            real_input(&mut app, finger, target, at(40.0), step);
            assert!(value_changes(&app).len() > held.len(), "{case}");
        }
    }
}

#[test]
fn a_tap_on_a_slider_leaves_a_button_held_before_it_rejecting_a_primary_press() {
    let at = |x| Vec2::new(x, 0.0);
    let press = PointerAction::Press(PointerButton::Primary);
    let release = PointerAction::Release(PointerButton::Primary);
    let finger = PointerId::Touch(1);
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        for moved_while_tapped in [false, true] {
            let case = format!("{button:?}, moved while tapped: {moved_while_tapped}");
            let (mut app, slider, thumb) = pointed_slider();
            let mouse = |app: &mut App, x, action| {
                real_input(app, PointerId::Mouse, thumb, at(x), action);
            };
            mouse(&mut app, 0.0, PointerAction::Press(button));
            real_input(&mut app, finger, thumb, at(0.0), press);
            if moved_while_tapped {
                mouse(&mut app, 20.0, PointerAction::Move { delta: at(20.0) });
            }
            real_input(&mut app, finger, thumb, at(0.0), release);
            let changes = value_changes(&app).to_vec();

            mouse(&mut app, 20.0, press);
            assert!(!app.world().entity(slider).contains::<Pressed>(), "{case}");
            mouse(&mut app, 40.0, PointerAction::Move { delta: at(20.0) });
            assert_eq!(value_changes(&app), changes, "{case}");
        }
    }
}

#[test]
fn a_primary_press_while_another_button_is_held_on_a_slider_does_nothing() {
    let (mut app, slider, _) = pointed_slider();
    let secondary = PointerAction::Press(PointerButton::Secondary);
    real_input(&mut app, PointerId::Mouse, slider, Vec2::ZERO, secondary);
    drag_with(&mut app, slider, PointerButton::Primary, PointerId::Mouse);
    assert_eq!(value_changes(&app), []);
}

#[test]
fn a_slider_disabled_while_held_lets_go_of_its_press() {
    let (mut app, slider, _) = pointed_slider();
    let press = PointerAction::Press(PointerButton::Primary);
    let release = PointerAction::Release(PointerButton::Primary);
    real_input(&mut app, PointerId::Mouse, slider, Vec2::ZERO, press);
    assert!(app.world().entity(slider).contains::<Pressed>());
    app.world_mut()
        .entity_mut(slider)
        .insert(InteractionDisabled);
    app.update();
    real_input(&mut app, PointerId::Mouse, slider, Vec2::ZERO, release);
    app.world_mut()
        .entity_mut(slider)
        .remove::<InteractionDisabled>();
    app.update();
    assert!(!app.world().entity(slider).contains::<Pressed>());
}

/// Every input a second pointer can send over `target`, ending in a lift or a cancel. The
/// hovered state of `slider` after each frame.
fn second_pointer(
    app: &mut App,
    pointer: PointerId,
    slider: Entity,
    target: Entity,
    cancel: bool,
) -> Vec<bool> {
    let press = PointerAction::Press(PointerButton::Primary);
    let step = |x| PointerAction::Move {
        delta: Vec2::new(x, 0.0),
    };
    let end = if cancel {
        PointerAction::Cancel
    } else {
        PointerAction::Release(PointerButton::Primary)
    };
    [
        (-60.0, step(0.0)),
        (-60.0, press),
        (-30.0, step(30.0)),
        (90.0, step(120.0)),
        (90.0, end),
    ]
    .map(|(x, action)| {
        real_input(app, pointer, target, Vec2::new(x, 0.0), action);
        is_hovered(app, slider)
    })
    .to_vec()
}

#[test]
fn a_second_pointer_changes_nothing_on_a_held_slider() {
    let press = PointerAction::Press(PointerButton::Primary);
    let release = PointerAction::Release(PointerButton::Primary);
    let step = |x| PointerAction::Move {
        delta: Vec2::new(x, 0.0),
    };
    let (finger, other_finger) = (PointerId::Touch(7), PointerId::Touch(8));
    let pairs = [
        (finger, other_finger),
        (finger, PointerId::Mouse),
        (PointerId::Mouse, other_finger),
    ];
    // Whether the holder is on the thumb or the track, and has moved yet.
    let holds = [(false, false), (false, true), (true, false), (true, true)];
    for ((holder, second), (first_on_thumb, dragging)) in pairs
        .into_iter()
        .flat_map(|pair| holds.map(|hold| (pair, hold)))
    {
        for second_on_thumb in [false, true] {
            for cancel in [false, true] {
                let case = format!(
                    "{holder:?} {first_on_thumb} {dragging}, \
                     {second:?} {second_on_thumb}, cancel: {cancel}"
                );
                let (mut app, slider, thumb) = pointed_slider();
                let first = if first_on_thumb { thumb } else { slider };
                let other = if second_on_thumb { thumb } else { slider };
                real_input(&mut app, holder, first, Vec2::new(0.0, 0.0), press);
                if dragging {
                    real_input(&mut app, holder, first, Vec2::new(20.0, 0.0), step(20.0));
                }
                let state = |app: &App| {
                    let entity = app.world().entity(slider);
                    (
                        entity.get::<SliderValue>().unwrap().0.to_bits(),
                        entity.contains::<Pressed>(),
                        entity.get::<SliderDragState>().unwrap().dragging,
                    )
                };
                let before = state(&app);
                let changes = value_changes(&app).len();

                let hovered = second_pointer(&mut app, second, slider, other, cancel);

                assert_eq!(state(&app), before, "{case}");
                assert_eq!(value_changes(&app).len(), changes, "{case}");
                if second == PointerId::Mouse {
                    // Picking has a canceled pointer on nothing.
                    assert_eq!(hovered, [true, true, true, true, !cancel], "{case}");
                }
                real_input(&mut app, holder, first, Vec2::new(60.0, 0.0), step(40.0));
                real_input(&mut app, holder, first, Vec2::new(60.0, 0.0), release);
                assert!(value_changes(&app).len() > changes, "{case}");
                assert_ne!(state(&app).0, before.0, "{case}");
                assert!(!state(&app).1 && !state(&app).2, "{case}");
            }
        }
    }
}

#[derive(Resource, Default)]
struct Hovers(Vec<&'static str>);

fn take_hovers(app: &mut App) -> Vec<&'static str> {
    std::mem::take(&mut app.world_mut().get_resource_mut::<Hovers>().unwrap().0)
}

#[test]
fn a_finger_has_a_picking_pointer_from_its_press_until_it_lifts_or_cancels() {
    let press = PointerAction::Press(PointerButton::Primary);
    let release = PointerAction::Release(PointerButton::Primary);
    let finger = PointerId::Touch(7);
    for (end, last) in [
        (release, &[][..]),
        (PointerAction::Cancel, &["out", "leave"][..]),
    ] {
        let (mut app, slider, _) = pointed_slider();
        app.init_resource::<Hovers>();
        app.world_mut()
            .entity_mut(slider)
            .observe(|_: On<PointerOver>, mut seen: ResMut<Hovers>| seen.0.push("over"))
            .observe(|_: On<PointerEnter>, mut seen: ResMut<Hovers>| seen.0.push("enter"))
            .observe(|_: On<PointerOut>, mut seen: ResMut<Hovers>| seen.0.push("out"))
            .observe(|_: On<PointerLeave>, mut seen: ResMut<Hovers>| seen.0.push("leave"));
        let pointers = |app: &mut App| {
            let world = app.world_mut();
            let mut query = world.query::<&PointerId>();
            query.iter(world).filter(|&&id| id == finger).count()
        };

        real_input(&mut app, finger, slider, Vec2::ZERO, press);
        assert_eq!(take_hovers(&mut app), ["enter", "over"], "{end:?}");
        assert_eq!(pointers(&mut app), 1, "{end:?}");

        real_input(&mut app, finger, slider, Vec2::ZERO, end);
        assert_eq!(take_hovers(&mut app), last, "{end:?}");
        assert_eq!(pointers(&mut app), 0, "{end:?}");
    }
}

#[test]
fn a_mouse_that_jumps_onto_a_held_slider_and_presses_is_over_it_a_frame_later() {
    let press = PointerAction::Press(PointerButton::Primary);
    let release = PointerAction::Release(PointerButton::Primary);
    let rest = PointerAction::Move { delta: Vec2::ZERO };
    // What the mouse does in the frames after its press, before it rests.
    for then in [&[][..], &[press][..], &[release][..]] {
        let (mut app, slider, _) = pointed_slider();
        app.init_resource::<Hovers>();
        app.world_mut()
            .entity_mut(slider)
            .observe(|_: On<PointerOver>, mut seen: ResMut<Hovers>| seen.0.push("over"))
            .observe(|_: On<PointerEnter>, mut seen: ResMut<Hovers>| seen.0.push("enter"))
            .observe(|_: On<PointerOut>, mut seen: ResMut<Hovers>| seen.0.push("out"))
            .observe(|_: On<PointerLeave>, mut seen: ResMut<Hovers>| seen.0.push("leave"));
        real_input(
            &mut app,
            PointerId::Touch(7),
            slider,
            Vec2::new(0.0, 0.0),
            press,
        );
        take_hovers(&mut app);

        let mouse = PointerId::Mouse;
        real_input(&mut app, mouse, slider, Vec2::new(20.0, 0.0), press);
        for &action in then {
            real_input(&mut app, mouse, slider, Vec2::new(20.0, 0.0), action);
        }
        assert!(take_hovers(&mut app).is_empty(), "{then:?}");
        real_input(&mut app, mouse, slider, Vec2::new(20.0, 0.0), rest);
        assert_eq!(take_hovers(&mut app), ["enter", "over"], "{then:?}");
        real_input(&mut app, mouse, slider, Vec2::new(20.0, 0.0), rest);
        assert!(take_hovers(&mut app).is_empty(), "{then:?}");
        move_hover(&mut app, PointerId::Mouse, &[]);
        app.update();
        assert_eq!(take_hovers(&mut app), ["out", "leave"], "{then:?}");
    }
}

#[test]
fn a_mouse_that_leaves_for_a_held_slider_keeps_their_ancestors_entered() {
    let press = PointerAction::Press(PointerButton::Primary);
    let release = PointerAction::Release(PointerButton::Primary);
    let rest = PointerAction::Move { delta: Vec2::ZERO };
    // What the mouse does in the frames after its press, before it rests.
    for then in [&[][..], &[press][..], &[release][..]] {
        let (mut app, slider, _) = pointed_slider();
        app.init_resource::<Hovers>();
        let root = app.world().get::<ChildOf>(slider).unwrap().parent();
        let beside = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
        app.world_mut()
            .entity_mut(root)
            .observe(move |enter: On<PointerEnter>, mut seen: ResMut<Hovers>| {
                if enter.original_event_target() == root {
                    seen.0.push("root enter");
                }
            })
            .observe(move |leave: On<PointerLeave>, mut seen: ResMut<Hovers>| {
                if leave.original_event_target() == root {
                    seen.0.push("root leave");
                }
            });
        app.world_mut()
            .entity_mut(beside)
            .observe(|_: On<PointerLeave>, mut seen: ResMut<Hovers>| seen.0.push("leave"))
            .observe(|_: On<PointerRelease>, mut seen: ResMut<Hovers>| seen.0.push("release"));
        app.world_mut()
            .entity_mut(slider)
            .observe(|_: On<PointerEnter>, mut seen: ResMut<Hovers>| seen.0.push("enter"));
        real_input(
            &mut app,
            PointerId::Touch(7),
            slider,
            Vec2::new(0.0, 0.0),
            press,
        );
        let mouse = PointerId::Mouse;
        real_input(&mut app, mouse, beside, Vec2::new(300.0, 0.0), rest);
        take_hovers(&mut app);

        real_input(&mut app, mouse, slider, Vec2::new(20.0, 0.0), press);
        for &action in then {
            real_input(&mut app, mouse, slider, Vec2::new(20.0, 0.0), action);
        }
        assert!(take_hovers(&mut app).is_empty(), "{then:?}");
        real_input(&mut app, mouse, slider, Vec2::new(20.0, 0.0), rest);
        let mut seen = take_hovers(&mut app);
        seen.sort_unstable();
        assert_eq!(seen, ["enter", "leave"], "{then:?}");
    }
}

#[test]
fn a_mouse_that_leaves_a_held_thumb_for_its_slider_with_a_press_stays_entered() {
    let press = PointerAction::Press(PointerButton::Primary);
    let rest = PointerAction::Move { delta: Vec2::ZERO };
    let (mut app, slider, thumb) = pointed_slider();
    app.init_resource::<Hovers>();
    app.world_mut().entity_mut(slider).observe(
        move |enter: On<PointerEnter>, mut seen: ResMut<Hovers>| {
            if enter.original_event_target() == slider {
                seen.0.push("enter");
            }
        },
    );
    app.world_mut()
        .entity_mut(thumb)
        .observe(|_: On<PointerLeave>, mut seen: ResMut<Hovers>| seen.0.push("leave"));
    real_input(
        &mut app,
        PointerId::Touch(7),
        slider,
        Vec2::new(0.0, 0.0),
        press,
    );
    real_input(
        &mut app,
        PointerId::Mouse,
        thumb,
        Vec2::new(20.0, 0.0),
        rest,
    );
    take_hovers(&mut app);

    real_input(
        &mut app,
        PointerId::Mouse,
        slider,
        Vec2::new(30.0, 0.0),
        press,
    );
    assert!(take_hovers(&mut app).is_empty());
    real_input(
        &mut app,
        PointerId::Mouse,
        slider,
        Vec2::new(30.0, 0.0),
        rest,
    );
    assert_eq!(take_hovers(&mut app), ["leave"]);
}

#[test]
fn a_mouse_that_jumps_onto_a_held_slider_with_a_press_and_release_releases_what_it_left() {
    let press = PointerAction::Press(PointerButton::Primary);
    let release = PointerAction::Release(PointerButton::Primary);
    let rest = PointerAction::Move { delta: Vec2::ZERO };
    let (mut app, slider, _) = pointed_slider();
    app.init_resource::<Hovers>();
    let beside = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .entity_mut(beside)
        .observe(|_: On<PointerRelease>, mut seen: ResMut<Hovers>| seen.0.push("release"));
    real_input(
        &mut app,
        PointerId::Touch(7),
        slider,
        Vec2::new(0.0, 0.0),
        press,
    );
    real_input(
        &mut app,
        PointerId::Mouse,
        beside,
        Vec2::new(300.0, 0.0),
        rest,
    );

    for action in [press, release] {
        let mut location = pointer_location();
        location.position = Vec2::new(20.0, 0.0);
        app.world_mut()
            .write_message(PointerInput::new(PointerId::Mouse, location, action));
    }
    move_hover(&mut app, PointerId::Mouse, &[slider]);
    app.update();
    assert_eq!(take_hovers(&mut app), ["release"]);
}

#[test]
fn a_finger_canceled_as_it_jumps_onto_a_held_slider_leaves_what_it_was_on() {
    let press = PointerAction::Press(PointerButton::Primary);
    let (mut app, slider, _) = pointed_slider();
    app.init_resource::<Hovers>();
    let beside = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .entity_mut(beside)
        .observe(|_: On<PointerOut>, mut seen: ResMut<Hovers>| seen.0.push("out"))
        .observe(|_: On<PointerLeave>, mut seen: ResMut<Hovers>| seen.0.push("leave"));
    real_input(
        &mut app,
        PointerId::Touch(7),
        slider,
        Vec2::new(0.0, 0.0),
        press,
    );
    real_input(
        &mut app,
        PointerId::Touch(8),
        beside,
        Vec2::new(300.0, 0.0),
        press,
    );
    take_hovers(&mut app);

    let cancel = PointerAction::Cancel;
    real_input(
        &mut app,
        PointerId::Touch(8),
        slider,
        Vec2::new(20.0, 0.0),
        cancel,
    );
    assert_eq!(take_hovers(&mut app), ["out", "leave"]);
}

#[test]
fn ancestors_stay_entered_when_what_a_mouse_left_for_a_held_slider_is_despawned() {
    let press = PointerAction::Press(PointerButton::Primary);
    let rest = PointerAction::Move { delta: Vec2::ZERO };
    let (mut app, slider, _) = pointed_slider();
    app.init_resource::<Hovers>();
    let root = app.world().get::<ChildOf>(slider).unwrap().parent();
    let beside = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
    app.world_mut().entity_mut(root).observe(
        move |enter: On<PointerEnter>, mut seen: ResMut<Hovers>| {
            if enter.original_event_target() == root {
                seen.0.push("enter");
            }
        },
    );
    real_input(
        &mut app,
        PointerId::Touch(7),
        slider,
        Vec2::new(0.0, 0.0),
        press,
    );
    real_input(
        &mut app,
        PointerId::Mouse,
        beside,
        Vec2::new(300.0, 0.0),
        rest,
    );
    take_hovers(&mut app);

    real_input(
        &mut app,
        PointerId::Mouse,
        slider,
        Vec2::new(20.0, 0.0),
        press,
    );
    app.world_mut().entity_mut(beside).despawn();
    real_input(
        &mut app,
        PointerId::Mouse,
        slider,
        Vec2::new(20.0, 0.0),
        rest,
    );
    assert!(take_hovers(&mut app).is_empty());
}

#[test]
fn a_mouse_that_only_crosses_a_held_slider_with_a_press_is_never_over_nor_out() {
    let (mut app, slider, _) = pointed_slider();
    app.init_resource::<Hovers>();
    app.world_mut()
        .entity_mut(slider)
        .observe(|_: On<PointerOver>, mut seen: ResMut<Hovers>| seen.0.push("over"))
        .observe(|_: On<PointerOut>, mut seen: ResMut<Hovers>| seen.0.push("out"));
    let press = PointerAction::Press(PointerButton::Primary);
    real_input(
        &mut app,
        PointerId::Touch(7),
        slider,
        Vec2::new(0.0, 0.0),
        press,
    );
    take_hovers(&mut app);

    real_input(
        &mut app,
        PointerId::Mouse,
        slider,
        Vec2::new(20.0, 0.0),
        press,
    );
    move_hover(&mut app, PointerId::Mouse, &[]);
    app.update();
    assert!(take_hovers(&mut app).is_empty());
}

#[test]
fn a_finger_drives_a_slider_once_the_finger_that_held_it_is_gone() {
    let press = PointerAction::Press(PointerButton::Primary);
    let release = PointerAction::Release(PointerButton::Primary);
    for end in [release, PointerAction::Cancel] {
        let (mut app, slider, _) = pointed_slider();
        let (first, second) = (PointerId::Touch(7), PointerId::Touch(8));
        real_input(&mut app, first, slider, Vec2::ZERO, press);
        real_input(&mut app, first, slider, Vec2::ZERO, end);
        let changes = value_changes(&app).len();
        real_input(&mut app, second, slider, Vec2::new(60.0, 0.0), press);
        assert!(value_changes(&app).len() > changes, "{end:?}");
        assert!(app.world().entity(slider).contains::<Pressed>(), "{end:?}");
    }
}
