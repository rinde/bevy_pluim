//! Scenario tests of the sliding selection indicator.

use bevy::ecs::system::RunSystemOnce;

use bevy::prelude::*;
use bevy::ui::{ComputedNode, Selected, UiGlobalTransform};
use bevy_pluim::light_dark_toggle::{LightDarkToggle, ThemePreference};

use crate::common::{spawn_camera_and_root, widgets_app};

fn indicator_visual_left(world: &World, indicator: Entity) -> f32 {
    let node = world.get::<Node>(indicator).unwrap();
    let transform = world.get::<UiTransform>(indicator).unwrap();
    let (Val::Px(left), Val::Px(width), Val::Px(shift)) =
        (node.left, node.width, transform.translation.x)
    else {
        return f32::NAN;
    };
    left + width / 2.0 + shift - width * transform.scale.x / 2.0
}

fn indicator_left_and_goal(app: &App, control: Entity, segment: Entity) -> (f32, f32) {
    use bevy_pluim::segmented_control::SegmentIndicator;
    let world = app.world();
    let indicator = world
        .entity(control)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|c| world.entity(*c).contains::<SegmentIndicator>())
        .unwrap();
    let left = indicator_visual_left(world, indicator);
    let edge = |e: Entity| {
        let node = world.get::<ComputedNode>(e).unwrap();
        (world.get::<UiGlobalTransform>(e).unwrap().translation.x - node.size().x / 2.0)
            * node.inverse_scale_factor()
    };
    (left, edge(segment) - edge(control))
}

#[test]
fn a_segmented_control_slides_its_indicator_to_a_newly_selected_segment() {
    use bevy_pluim::segmented_control::{Segment, SegmentedControl};
    use bevy_pluim::select::{Item, Selection, SelectionParam};

    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    let control = world
        .spawn((
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["Auto", "Manual", "Off"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    for _ in 0..5 {
        app.update();
    }
    let [first, _, last]: [Entity; 3] = app
        .world()
        .entity(control)
        .get::<Children>()
        .unwrap()
        .iter()
        .filter(|c| app.world().entity(*c).contains::<Segment>())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();

    let (left, goal) = indicator_left_and_goal(&app, control, first);
    assert!((left - goal).abs() < 0.6, "{left} vs {goal}");

    let (start, _) = indicator_left_and_goal(&app, control, first);
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            let item = selections
                .get_item_values(control)
                .unwrap()
                .1
                .iter()
                .nth(2)
                .unwrap();
            selections.update_selection(control, |s| s.set_selection([item]));
        })
        .unwrap();
    for _ in 0..3 {
        app.update();
    }
    let (left, goal) = indicator_left_and_goal(&app, control, last);
    assert!(
        left > start + 1.0 && left < goal - 1.0,
        "{start} {left} {goal}"
    );

    for _ in 0..60 {
        app.update();
    }
    let (left, goal) = indicator_left_and_goal(&app, control, last);
    assert!((left - goal).abs() < 0.6, "{left} vs {goal}");
}

#[test]
fn a_sliding_indicator_moves_by_transform_and_leaves_its_node_alone() {
    use bevy_pluim::segmented_control::{SegmentIndicator, SegmentedControl};
    use bevy_pluim::select::{Item, Selection, SelectionParam};

    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    let control = world
        .spawn((
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["Auto", "Manual", "Off"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    for _ in 0..5 {
        app.update();
    }
    let indicator = app
        .world()
        .entity(control)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|c| app.world().entity(*c).contains::<SegmentIndicator>())
        .unwrap();
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            let item = selections
                .get_item_values(control)
                .unwrap()
                .1
                .iter()
                .nth(2)
                .unwrap();
            selections.update_selection(control, |s| s.set_selection([item]));
        })
        .unwrap();
    for _ in 0..3 {
        app.update();
    }
    let node = |app: &App| app.world().get::<Node>(indicator).unwrap().clone();
    let shift = |app: &App| {
        let Val::Px(x) = app
            .world()
            .get::<UiTransform>(indicator)
            .unwrap()
            .translation
            .x
        else {
            return f32::NAN;
        };
        x
    };
    let (before, shift_before) = (node(&app), shift(&app));
    assert!(shift_before < -1.0, "{shift_before}");
    for _ in 0..3 {
        app.update();
        assert_eq!(node(&app), before);
    }
    assert!(shift(&app) > shift_before);
    for _ in 0..60 {
        app.update();
    }
    assert_eq!(shift(&app), 0.0);
}

#[test]
fn an_indicator_hidden_mid_slide_has_its_transform_back_at_rest() {
    use bevy_pluim::segmented_control::{SegmentIndicator, SegmentedControl};
    use bevy_pluim::select::{Item, Selection, SelectionParam};

    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    let control = world
        .spawn((
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["Auto", "Manual", "Off"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    for _ in 0..5 {
        app.update();
    }
    let indicator = app
        .world()
        .entity(control)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|c| app.world().entity(*c).contains::<SegmentIndicator>())
        .unwrap();
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            let item = selections
                .get_item_values(control)
                .unwrap()
                .1
                .iter()
                .nth(2)
                .unwrap();
            selections.update_selection(control, |s| s.set_selection([item]));
        })
        .unwrap();
    for _ in 0..3 {
        app.update();
    }
    let slid = app.world().get::<UiTransform>(indicator).unwrap();
    assert!(slid.translation != Val2::ZERO, "the indicator is sliding");

    let selected: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<Selected>>()
        .iter(app.world())
        .collect();
    for e in selected {
        app.world_mut().entity_mut(e).remove::<Selected>();
    }
    app.update();
    assert_eq!(
        app.world().get::<Node>(indicator).unwrap().display,
        Display::None
    );
    let transform = app.world().get::<UiTransform>(indicator).unwrap();
    assert_eq!(transform.translation, Val2::ZERO);
    assert_eq!(transform.scale, Vec2::ONE);
}

fn named_indicator_left_and_goal(
    app: &App,
    track: Entity,
    indicator: &str,
    item: Entity,
) -> (f32, f32) {
    let world = app.world();
    let indicator = world
        .entity(track)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|c| {
            world
                .get::<Name>(*c)
                .is_some_and(|n| n.as_str() == indicator)
        })
        .unwrap();
    let left = indicator_visual_left(world, indicator);
    let edge = |e: Entity| {
        let node = world.get::<ComputedNode>(e).unwrap();
        (world.get::<UiGlobalTransform>(e).unwrap().translation.x - node.size().x / 2.0)
            * node.inverse_scale_factor()
    };
    (left, edge(item) - edge(track))
}

fn assert_indicator_slides(
    app: &mut App,
    track: Entity,
    indicator: &str,
    first: Entity,
    last: Entity,
    change: impl FnOnce(&mut App),
) {
    let (left, goal) = named_indicator_left_and_goal(app, track, indicator, first);
    assert!((left - goal).abs() < 0.6, "{left} vs {goal}");

    let start = left;
    change(app);
    for _ in 0..3 {
        app.update();
    }
    let (left, goal) = named_indicator_left_and_goal(app, track, indicator, last);
    assert!(
        left > start + 1.0 && left < goal - 1.0,
        "{start} {left} {goal}"
    );

    for _ in 0..60 {
        app.update();
    }
    let (left, goal) = named_indicator_left_and_goal(app, track, indicator, last);
    assert!((left - goal).abs() < 0.6, "{left} vs {goal}");
}

#[test]
fn a_tab_bar_slides_its_indicator_to_a_newly_selected_tab() {
    use bevy_pluim::select::{Item, Selection, SelectionParam};
    use bevy_pluim::tab_bar::{TabBar, TabBarTab};

    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    let bar = world
        .spawn((
            TabBar,
            Selection::builder()
                .one()
                .build_with_items(["General", "Audio", "Input"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    for _ in 0..5 {
        app.update();
    }
    let [first, _, last]: [Entity; 3] = app
        .world()
        .entity(bar)
        .get::<Children>()
        .unwrap()
        .iter()
        .filter(|c| app.world().entity(*c).contains::<TabBarTab>())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();

    assert_indicator_slides(&mut app, bar, "TabIndicator", first, last, |app| {
        app.world_mut()
            .run_system_once(move |mut selections: SelectionParam| {
                let item = selections
                    .get_item_values(bar)
                    .unwrap()
                    .1
                    .iter()
                    .nth(2)
                    .unwrap();
                selections.update_selection(bar, |s| s.set_selection([item]));
            })
            .unwrap();
    });
}

#[test]
fn a_light_dark_toggle_slides_its_indicator_to_a_newly_chosen_option() {
    use bevy_pluim::light_dark_toggle::LightDarkOption;

    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    world.insert_resource(ThemePreference::Light);
    let toggle = world.spawn((LightDarkToggle, ChildOf(root))).id();
    for _ in 0..5 {
        app.update();
    }
    let [first, _, last]: [Entity; 3] = app
        .world()
        .entity(toggle)
        .get::<Children>()
        .unwrap()
        .iter()
        .filter(|c| app.world().entity(*c).contains::<LightDarkOption>())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();

    assert_indicator_slides(&mut app, toggle, "OptionIndicator", first, last, |app| {
        app.world_mut().insert_resource(ThemePreference::Dark);
    });
}
