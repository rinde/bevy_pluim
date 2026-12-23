//! `switch` tests.

use crate::helpers::headless_app;
use bevy::a11y::AccessibilityNode;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{Checked, UiTransform, Val2};
use bevy_pluim::switch::{Switch, SwitchRefs};
use std::time::Duration;

/// How far the thumb of a switch that is on sits from where its `Node` puts it.
const ON: f32 = 16.0;

fn app() -> App {
    let mut app = headless_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        16,
    )));
    app
}

fn spawn(app: &mut App, switch: impl Bundle) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let switch = app.world_mut().spawn((switch, ChildOf(root))).id();
    app.update();
    app.update();
    switch
}

fn refs(app: &App, switch: Entity) -> SwitchRefs {
    *app.world().get::<SwitchRefs>(switch).unwrap()
}

fn thumb_x(app: &App, switch: Entity) -> f32 {
    let thumb = refs(app, switch).thumb();
    {
        let at = app.world().get::<UiTransform>(thumb).unwrap().translation.x;
        match at {
            Val::Px(px) => Some(px),
            _ => None,
        }
        .unwrap()
    }
}

#[test]
fn a_switch_spawned_on_shows_its_thumb_at_the_on_end_at_once() {
    let mut app = app();
    let switch = spawn(&mut app, (Switch::new("Show signals"), Checked));
    assert!((thumb_x(&app, switch) - ON).abs() < f32::EPSILON);
}

#[test]
fn a_thumb_that_is_not_laid_out_goes_to_its_goal_at_once() {
    let mut app = app();
    let switch = spawn(&mut app, Switch::new("Show signals"));
    app.world_mut().entity_mut(switch).insert(Checked);
    app.update();
    assert!((thumb_x(&app, switch) - ON).abs() < f32::EPSILON);

    app.world_mut().entity_mut(switch).remove::<Checked>();
    app.update();
    let thumb = refs(&app, switch).thumb();
    let at = app.world().get::<UiTransform>(thumb).unwrap().translation;
    assert_eq!(at, Val2::px(0.0, 0.0));
}

#[test]
fn inserting_a_switch_again_renames_it_and_keeps_its_state_and_parts() {
    let mut app = app();
    let switch = spawn(&mut app, (Switch::new("Show signals"), Checked));
    let before = refs(&app, switch);

    app.world_mut()
        .entity_mut(switch)
        .insert(Switch::new("Show warnings"));
    app.update();

    assert_eq!(refs(&app, switch), before);
    assert!(app.world().entity(switch).contains::<Checked>());
    let node = app.world().get::<AccessibilityNode>(switch).unwrap();
    assert_eq!(node.label(), Some("Show warnings"));
    assert_eq!(node.role(), accesskit::Role::Switch);
    assert_eq!(app.world().get::<Children>(switch).unwrap().len(), 1);
}

#[test]
fn two_inserts_of_a_switch_in_one_command_batch_build_one_set_of_parts() {
    let mut app = app();
    let root = app.world_mut().spawn(Node::default()).id();
    let switch = app.world_mut().spawn(ChildOf(root)).id();

    app.world_mut()
        .commands()
        .insert_batch([(switch, Switch::new("a")), (switch, Switch::new("b"))]);
    app.update();

    assert_eq!(app.world().get::<Children>(switch).unwrap().len(), 1);
}
