//! `reveal` tests.

use crate::helpers::{background, click_with, headless_app, spawn_combo};
use bevy::input_focus::InputFocus;
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::combo::ComboState;
use bevy_pluim::reveal::{RevealControl, RevealGroup};

const REVEAL_BASE: Color = Color::srgba(0.2, 0.4, 0.6, 0.8);

fn reveal_frame(app: &mut App, millis: u64) {
    app.world_mut()
        .get_resource_mut::<Time>()
        .unwrap()
        .advance_by(std::time::Duration::from_millis(millis));
    app.world_mut().run_schedule(Update);
    app.world_mut().run_schedule(PostUpdate);
}

fn alpha(app: &App, entity: Entity) -> f32 {
    background(app, entity).alpha()
}

/// A group holding a control with one painted child; returns `(group, control, child)`.
fn spawn_reveal(app: &mut App) -> (Entity, Entity, Entity) {
    let group = app.world_mut().spawn(RevealGroup).id();
    let control = app
        .world_mut()
        .spawn((
            RevealControl,
            Node::default(),
            BackgroundColor(REVEAL_BASE),
            ChildOf(group),
        ))
        .id();
    let child = app
        .world_mut()
        .spawn((
            Node::default(),
            BackgroundColor(REVEAL_BASE),
            ChildOf(control),
        ))
        .id();
    reveal_frame(app, 16);
    (group, control, child)
}

fn pickable_of(app: &App, entity: Entity) -> Option<Pickable> {
    app.world().entity(entity).get::<Pickable>().copied()
}

#[test]
fn a_reveal_control_is_hidden_until_the_pointer_is_over_its_group() {
    let mut app = headless_app();
    let (group, control, child) = spawn_reveal(&mut app);
    reveal_frame(&mut app, 200);
    assert!(alpha(&app, control) < 1e-3 && alpha(&app, child) < 1e-3);

    app.world_mut().entity_mut(group).insert(Hovered(true));
    reveal_frame(&mut app, 60);
    let half = alpha(&app, child);
    assert!(
        half > 0.1 && half < REVEAL_BASE.alpha() - 0.1,
        "fading: {half}"
    );

    reveal_frame(&mut app, 200);
    assert_eq!(background(&app, control), REVEAL_BASE);
    assert_eq!(background(&app, child), REVEAL_BASE);

    app.world_mut().entity_mut(group).insert(Hovered(false));
    reveal_frame(&mut app, 200);
    assert!(alpha(&app, child) < 1e-3);
}

#[test]
fn a_reveal_control_fade_resumes_after_frames_with_no_time_delta() {
    let mut app = headless_app();
    let (group, control, child) = spawn_reveal(&mut app);
    reveal_frame(&mut app, 200);

    app.world_mut().entity_mut(group).insert(Hovered(true));
    for _ in 0..3 {
        reveal_frame(&mut app, 0);
    }
    assert!(alpha(&app, child) < 1e-3, "waits while no time passes");
    reveal_frame(&mut app, 200);
    assert_eq!(background(&app, control), REVEAL_BASE);
    assert_eq!(background(&app, child), REVEAL_BASE);

    app.world_mut().entity_mut(group).insert(Hovered(false));
    reveal_frame(&mut app, 60);
    let half = alpha(&app, child);
    for _ in 0..3 {
        reveal_frame(&mut app, 0);
    }
    assert!((alpha(&app, child) - half).abs() < 1e-3, "holds mid-fade");
    reveal_frame(&mut app, 200);
    assert!(alpha(&app, control) < 1e-3 && alpha(&app, child) < 1e-3);
}

#[test]
fn a_hidden_reveal_control_takes_no_hits_and_keeps_its_layout() {
    let mut app = headless_app();
    let (group, control, child) = spawn_reveal(&mut app);
    reveal_frame(&mut app, 200);
    for e in [control, child] {
        assert_eq!(pickable_of(&app, e), Some(Pickable::IGNORE));
        assert_eq!(app.world().get::<Node>(e), Some(&Node::default()));
    }

    app.world_mut().entity_mut(group).insert(Hovered(true));
    reveal_frame(&mut app, 200);
    for e in [control, child] {
        assert_eq!(pickable_of(&app, e), None, "the original is restored");
    }
}

#[test]
fn focus_inside_a_group_reveals_its_control_and_losing_it_hides_the_control_again() {
    let mut app = headless_app();
    let (_, control, child) = spawn_reveal(&mut app);
    reveal_frame(&mut app, 200);
    assert!(alpha(&app, child) < 1e-3);

    app.world_mut()
        .insert_resource(InputFocus::from_entity(child));
    reveal_frame(&mut app, 200);
    assert_eq!(background(&app, control), REVEAL_BASE);

    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .clear();
    reveal_frame(&mut app, 200);
    assert!(alpha(&app, control) < 1e-3);
}

#[test]
fn an_open_popup_keeps_its_reveal_control_shown() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let group = app.world_mut().spawn(RevealGroup).id();
    let control = app
        .world_mut()
        .spawn((
            RevealControl,
            Node::default(),
            BackgroundColor(REVEAL_BASE),
            ChildOf(group),
        ))
        .id();
    let (combo, _) = spawn_combo(&mut app);
    app.world_mut().entity_mut(combo).insert(ChildOf(control));
    reveal_frame(&mut app, 200);
    assert!(alpha(&app, control) < 1e-3);

    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    app.update();
    reveal_frame(&mut app, 200);
    assert_eq!(background(&app, control), REVEAL_BASE, "shown while open");

    app.world_mut().entity_mut(combo).insert(ComboState::Closed);
    app.update();
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .clear();
    reveal_frame(&mut app, 200);
    assert!(alpha(&app, control) < 1e-3, "hidden once closed");
}

#[test]
fn a_theme_change_while_a_reveal_control_is_hidden_keeps_it_hidden() {
    let mut app = headless_app();
    let (_, control, child) = spawn_reveal(&mut app);
    reveal_frame(&mut app, 200);
    app.world_mut()
        .entity_mut(child)
        .insert(BackgroundColor(Color::srgba(1.0, 0.0, 0.0, 0.5)));
    reveal_frame(&mut app, 16);
    assert!(alpha(&app, child) < 1e-3);
    assert!(alpha(&app, control) < 1e-3);
}

#[test]
fn a_tap_in_a_nested_reveal_group_shows_the_controls_of_the_outer_groups() {
    let mut app = headless_app();
    let (outer, outer_control, _) = spawn_reveal(&mut app);
    let (inner, inner_control, inner_child) = spawn_reveal(&mut app);
    app.world_mut().entity_mut(inner).insert(ChildOf(outer));
    let (_, other_control, _) = spawn_reveal(&mut app);
    reveal_frame(&mut app, 200);

    click_with(
        &mut app,
        inner_child,
        PointerButton::Primary,
        PointerId::Touch(1),
    );
    reveal_frame(&mut app, 200);
    assert_eq!(background(&app, inner_control), REVEAL_BASE);
    assert_eq!(background(&app, outer_control), REVEAL_BASE);
    assert!(alpha(&app, other_control) < 1e-3);
}
