//! `progress_bar` tests.

use std::time::Duration;

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{UiTransform, Val2};
use bevy_pluim::progress_bar::{Progress, ProgressBar, ProgressBarRefs};
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS};

use crate::helpers::{headless_app, settle, toggle_theme};

fn app_with_bar(progress: Progress) -> (App, Entity) {
    let mut app = headless_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    let root = app.world_mut().spawn(Node::default()).id();
    let bar = app
        .world_mut()
        .spawn((ProgressBar::new("Loading map"), progress, ChildOf(root)))
        .id();
    settle(&mut app);
    (app, bar)
}

fn fill_of(app: &App, bar: Entity) -> Entity {
    app.world().get::<ProgressBarRefs>(bar).unwrap().fill()
}

fn fill_width(app: &App, bar: Entity) -> Val {
    app.world().get::<Node>(fill_of(app, bar)).unwrap().width
}

fn translation(app: &App, bar: Entity) -> Val2 {
    app.world()
        .get::<UiTransform>(fill_of(app, bar))
        .unwrap()
        .translation
}

fn set(app: &mut App, bar: Entity, progress: Progress) {
    *app.world_mut().get_mut::<Progress>(bar).unwrap() = progress;
    app.update();
}

fn access(app: &App, bar: Entity) -> (Role, Option<String>, Option<f64>) {
    let node = app.world().get::<AccessibilityNode>(bar).unwrap();
    (
        node.role(),
        node.label().map(str::to_owned),
        node.numeric_value(),
    )
}

#[test]
fn a_progress_bar_without_a_value_starts_empty() {
    let mut app = headless_app();
    let bar = app.world_mut().spawn(ProgressBar::new("Loading map")).id();
    settle(&mut app);
    assert_eq!(fill_width(&app, bar), Val::Percent(0.0));
    assert_eq!(access(&app, bar).2, Some(0.0));
    assert!(app.world().get::<TabIndex>(bar).is_none());
}

#[test]
fn a_progress_bar_fills_as_far_as_its_value_within_its_limits() {
    let (mut app, bar) = app_with_bar(Progress::Done(0.25));
    assert_eq!(fill_width(&app, bar), Val::Percent(25.0));
    for (value, shown) in [
        (0.5, 0.5),
        (-1.0, 0.0),
        (2.0, 1.0),
        (f32::INFINITY, 1.0),
        (f32::NAN, 0.0),
        (f32::NEG_INFINITY, 0.0),
    ] {
        set(&mut app, bar, Progress::Done(value));
        assert_eq!(
            fill_width(&app, bar),
            Val::Percent(shown * 100.0),
            "{value}"
        );
        assert_eq!(access(&app, bar).2, Some(f64::from(shown)), "{value}");
    }
}

#[test]
fn a_progress_bar_is_a_progress_indicator_with_its_name_and_value() {
    let (mut app, bar) = app_with_bar(Progress::Done(0.5));
    assert_eq!(
        access(&app, bar),
        (
            Role::ProgressIndicator,
            Some("Loading map".into()),
            Some(0.5)
        )
    );
    set(&mut app, bar, Progress::Unknown);
    assert_eq!(access(&app, bar).2, None);
    app.world_mut()
        .entity_mut(bar)
        .insert(ProgressBar::new("Generating map"));
    app.update();
    assert_eq!(
        access(&app, bar),
        (Role::ProgressIndicator, Some("Generating map".into()), None)
    );
}

#[test]
fn a_piece_moves_while_the_length_is_unknown_and_rests_once_it_is_known() {
    let (mut app, bar) = app_with_bar(Progress::Unknown);
    assert_eq!(fill_width(&app, bar), Val::Percent(30.0));
    let mut seen = Vec::new();
    for _ in 0..25 {
        app.update();
        let offset = match translation(&app, bar).x {
            Val::Percent(offset) => offset,
            // Out of range, so that it fails the check below.
            _ => -1.0,
        };
        // The piece covers 30% of the track, so 233% of itself is the other end.
        assert!((0.0..=233.4).contains(&offset), "{offset}");
        seen.push(offset);
    }
    assert!(seen.iter().any(|&o| o < 20.0), "{seen:?}");
    assert!(seen.iter().any(|&o| o > 213.0), "{seen:?}");

    set(&mut app, bar, Progress::Done(0.5));
    app.update();
    assert_eq!(translation(&app, bar), Val2::default());
    assert_eq!(fill_width(&app, bar), Val::Percent(50.0));
}

#[derive(Resource, Default)]
struct NodeWrites(usize);

fn count_node_writes(changed: Query<(), Changed<Node>>, mut writes: ResMut<NodeWrites>) {
    writes.0 += changed.iter().count();
}

#[test]
fn an_idle_progress_bar_marks_no_node_changed() {
    for progress in [Progress::Done(0.5), Progress::Unknown] {
        let (mut app, bar) = app_with_bar(progress);
        app.init_resource::<NodeWrites>();
        app.add_systems(Last, count_node_writes);
        app.update();
        app.world_mut().get_resource_mut::<NodeWrites>().unwrap().0 = 0;
        for _ in 0..3 {
            // Writing the same value again must not reach the node either.
            set(&mut app, bar, progress);
        }
        assert_eq!(
            app.world().get_resource::<NodeWrites>().unwrap().0,
            0,
            "{progress:?}"
        );
    }
}

#[test]
fn a_progress_bar_follows_the_theme() {
    let (mut app, bar) = app_with_bar(Progress::Done(0.5));
    let colors = |app: &App| {
        let color = |entity| app.world().get::<BackgroundColor>(entity).unwrap().0;
        (color(bar), color(fill_of(app, bar)))
    };
    let light = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(colors(&app), (light.slider_track, light.progress_fill));
    toggle_theme(&mut app);
    app.update();
    let dark = DEFAULT_DARK_THEME_COLORS;
    assert_eq!(colors(&app), (dark.slider_track, dark.progress_fill));
}

#[test]
fn two_inserts_of_a_progress_bar_in_one_command_batch_build_one_fill() {
    let mut app = headless_app();
    let bar = app.world_mut().spawn_empty().id();
    app.world_mut()
        .commands()
        .insert_batch([(bar, ProgressBar::new("a")), (bar, ProgressBar::new("b"))]);
    settle(&mut app);
    assert_eq!(app.world().get::<Children>(bar).unwrap().len(), 1);
    assert_eq!(access(&app, bar).1, Some("b".into()));
}

#[test]
fn a_progress_bar_keeps_the_size_of_the_apps_node() {
    let mut app = headless_app();
    let own = app.world_mut().spawn(ProgressBar::new("a")).id();
    let sized = app
        .world_mut()
        .spawn((
            ProgressBar::new("b"),
            Node {
                width: percent(100.0),
                ..default()
            },
        ))
        .id();
    settle(&mut app);
    let node = |entity| app.world().get::<Node>(entity).unwrap();
    assert_eq!((node(own).width, node(own).height), (px(200.0), px(6.0)));
    assert_eq!(
        (node(sized).width, node(sized).height),
        (percent(100.0), px(6.0))
    );
}
