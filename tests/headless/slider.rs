//! `slider` tests.

use crate::helpers::{background, headless_app};
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::{
    SetSliderValue, SliderRange, SliderStep, SliderValue, SliderValueChange, ValueChange,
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
fn an_inserted_slider_value_is_reinserted_once_even_where_snapping_cycles() {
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
    let once = config.snap(4_080_000.0);
    assert_ne!(config.snap(once), once, "the case no longer cycles");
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
            Some(&SliderValue(once))
        );
    }
    assert_eq!(app.world().get_resource::<Inserts>().unwrap().0, 4);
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
        .get_mut::<bevy::ui_widgets::SliderDragState>()
        .unwrap()
        .dragging = true;
    app.update();
    assert_eq!(background(&app, thumb), colors.accent);

    app.world_mut()
        .entity_mut(slider)
        .get_mut::<bevy::ui_widgets::SliderDragState>()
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
