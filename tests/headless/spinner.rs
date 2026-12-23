//! `spinner` tests.

use std::time::Duration;

use crate::helpers::{headless_app_with, toggle_theme};
use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::UiTransform;
use bevy_pluim::icon::IconColor;
use bevy_pluim::spinner::Spinner;
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS};

fn spinner_app() -> App {
    let mut app = headless_app_with(|app| {
        app.init_resource::<Assets<Image>>();
    });
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    app
}

fn spawn(app: &mut App, bundle: impl Bundle) -> (Entity, Entity) {
    let root = app.world_mut().spawn(Node::default()).id();
    let spinner = app.world_mut().spawn((bundle, ChildOf(root))).id();
    (root, spinner)
}

fn settle(app: &mut App) {
    for _ in 0..3 {
        app.update();
    }
}

fn rotation(app: &App, spinner: Entity) -> Rot2 {
    app.world().get::<UiTransform>(spinner).unwrap().rotation
}

fn turns(app: &mut App, spinner: Entity) -> bool {
    let before = rotation(app, spinner);
    app.update();
    rotation(app, spinner) != before
}

fn assert_progress_indicator(app: &App, spinner: Entity, name: &str) {
    let node = app.world().get::<AccessibilityNode>(spinner).unwrap();
    assert_eq!(node.role(), Role::ProgressIndicator);
    assert_eq!(node.label(), Some(name));
    assert_eq!(node.value(), None);
    assert_eq!(node.numeric_value(), None);
}

#[test]
fn a_spinner_has_its_size_and_color_and_follows_a_theme_change() {
    let mut app = spinner_app();
    let (_, plain) = spawn(&mut app, Spinner::new("Loading"));
    let (_, accent) = spawn(
        &mut app,
        Spinner::new("Saving")
            .with_size(32.0)
            .with_color(IconColor::AccentSubtleText),
    );
    settle(&mut app);

    let node = app.world().get::<Node>(plain).unwrap();
    assert_eq!((node.width, node.height), (Val::Px(16.0), Val::Px(16.0)));
    let node = app.world().get::<Node>(accent).unwrap();
    assert_eq!((node.width, node.height), (Val::Px(32.0), Val::Px(32.0)));
    let color = |app: &App, e| app.world().get::<ImageNode>(e).unwrap().color;
    assert_eq!(color(&app, plain), DEFAULT_LIGHT_THEME_COLORS.text_primary);
    assert_eq!(
        color(&app, accent),
        DEFAULT_LIGHT_THEME_COLORS.accent_subtle_text
    );

    toggle_theme(&mut app);
    settle(&mut app);

    assert_eq!(color(&app, plain), DEFAULT_DARK_THEME_COLORS.text_primary);
    assert_eq!(
        color(&app, accent),
        DEFAULT_DARK_THEME_COLORS.accent_subtle_text
    );
    assert_progress_indicator(&app, plain, "Loading");
    assert_progress_indicator(&app, accent, "Saving");
}

#[test]
fn a_replaced_spinner_takes_the_new_configuration() {
    let mut app = spinner_app();
    let (_, spinner) = spawn(&mut app, Spinner::new("Loading"));
    settle(&mut app);

    app.world_mut().entity_mut(spinner).insert(
        Spinner::new("Saving")
            .with_size(24.0)
            .with_color(IconColor::DangerText),
    );
    settle(&mut app);

    let node = app.world().get::<Node>(spinner).unwrap();
    assert_eq!((node.width, node.height), (Val::Px(24.0), Val::Px(24.0)));
    assert_eq!(
        app.world().get::<ImageNode>(spinner).unwrap().color,
        DEFAULT_LIGHT_THEME_COLORS.danger_text
    );
    assert_progress_indicator(&app, spinner, "Saving");
}

#[test]
fn a_spinner_is_a_progress_indicator_again_after_it_is_reset() {
    let mut app = spinner_app();
    let (_, spinner) = spawn(&mut app, Spinner::new("Loading"));
    settle(&mut app);

    let mut node = app
        .world_mut()
        .get_mut::<AccessibilityNode>(spinner)
        .unwrap();
    node.set_role(Role::Image);
    node.clear_label();
    app.update();

    assert_progress_indicator(&app, spinner, "Loading");
}

#[test]
fn a_spinner_keeps_the_rest_of_an_apps_node() {
    let mut app = spinner_app();
    let (_, spinner) = spawn(
        &mut app,
        (
            Spinner::new("Loading"),
            Node {
                margin: UiRect::all(Val::Px(4.0)),
                ..default()
            },
        ),
    );
    settle(&mut app);

    let node = app.world().get::<Node>(spinner).unwrap();
    assert_eq!((node.width, node.height), (Val::Px(16.0), Val::Px(16.0)));
    assert_eq!(node.flex_shrink, 0.0);
    assert_eq!(node.margin, UiRect::all(Val::Px(4.0)));
}

#[test]
fn a_spinner_takes_no_input() {
    let mut app = spinner_app();
    let (_, spinner) = spawn(&mut app, Spinner::new("Loading"));
    settle(&mut app);

    assert_eq!(
        app.world().get::<Pickable>(spinner),
        Some(&Pickable::IGNORE)
    );
    assert!(app.world().get::<TabIndex>(spinner).is_none());
}

#[derive(Resource, Default)]
struct WrittenNodes(usize);

fn count_written_nodes(nodes: Query<(), Changed<Node>>, mut written: ResMut<WrittenNodes>) {
    written.0 += nodes.iter().count();
}

#[test]
fn a_turning_spinner_marks_no_node_changed() {
    let mut app = spinner_app();
    app.init_resource::<WrittenNodes>();
    app.add_systems(Last, count_written_nodes);
    let (_, spinner) = spawn(&mut app, Spinner::new("Loading"));
    settle(&mut app);
    app.world_mut()
        .get_resource_mut::<WrittenNodes>()
        .unwrap()
        .0 = 0;

    for _ in 0..5 {
        assert!(turns(&mut app, spinner));
    }

    assert_eq!(app.world().get_resource::<WrittenNodes>().unwrap().0, 0);
}

#[test]
fn a_hidden_spinner_does_not_turn_until_it_is_shown_again() {
    let mut app = spinner_app();
    let (root, spinner) = spawn(&mut app, Spinner::new("Loading"));
    settle(&mut app);

    app.world_mut().entity_mut(root).insert(Visibility::Hidden);
    settle(&mut app);
    assert!(!turns(&mut app, spinner));

    app.world_mut()
        .entity_mut(root)
        .insert(Visibility::Inherited);
    settle(&mut app);
    assert!(turns(&mut app, spinner));

    app.world_mut().get_mut::<Node>(root).unwrap().display = Display::None;
    settle(&mut app);
    assert!(!turns(&mut app, spinner));

    app.world_mut().get_mut::<Node>(root).unwrap().display = Display::Flex;
    settle(&mut app);
    assert!(turns(&mut app, spinner));
}

#[test]
fn a_spinner_spawned_hidden_or_moved_under_a_hidden_node_does_not_turn() {
    let mut app = spinner_app();
    let hidden = app
        .world_mut()
        .spawn(Node {
            display: Display::None,
            ..default()
        })
        .id();
    settle(&mut app);
    let spawned_hidden = app
        .world_mut()
        .spawn((Spinner::new("Loading"), ChildOf(hidden)))
        .id();
    let (_, moved) = spawn(&mut app, Spinner::new("Loading"));
    settle(&mut app);
    assert!(!turns(&mut app, spawned_hidden));
    assert!(turns(&mut app, moved));

    app.world_mut().entity_mut(moved).insert(ChildOf(hidden));
    settle(&mut app);
    assert!(!turns(&mut app, moved));
}

#[test]
fn spinners_share_one_ring_image_with_a_gap_and_mip_levels() {
    let mut app = spinner_app();
    let (_, first) = spawn(&mut app, Spinner::new("Loading"));
    let (_, second) = spawn(&mut app, Spinner::new("Saving").with_size(64.0));
    settle(&mut app);

    let handle = |e| app.world().get::<ImageNode>(e).unwrap().image.clone();
    assert_eq!(handle(first), handle(second));
    let images = app.world().get_resource::<Assets<Image>>().unwrap();
    let image = images.get(&handle(first)).unwrap();
    // Twice the 64 logical pixels of a large spinner, for a scale factor of 2.
    assert_eq!((image.width(), image.height()), (128, 128));
    assert_eq!(image.texture_descriptor.mip_level_count, 5);
    let data = image.data.as_ref().unwrap();
    assert_eq!(
        data.len(),
        (128 * 128 + 64 * 64 + 32 * 32 + 16 * 16 + 8 * 8) * 4
    );
    let alpha = |x: usize, y: usize| data[(y * 128 + x) * 4 + 3];
    assert_eq!(alpha(8, 64), 255, "the ring at 9 o'clock");
    assert_eq!(alpha(64, 119), 255, "the ring at 6 o'clock");
    assert_eq!(alpha(103, 24), 0, "the gap");
    assert_eq!(alpha(64, 64), 0, "the middle");
}
