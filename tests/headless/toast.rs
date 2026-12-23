//! `toast` tests.

use crate::helpers::{access_of, count_toasts, headless_app, settle};
use bevy::prelude::*;
use bevy_pluim::card::Card;
use bevy_pluim::toast::Toast;

#[test]
fn reinserting_a_toast_on_a_live_entity_restarts_its_timer() {
    use bevy::time::TimeUpdateStrategy;
    use bevy_pluim::toast::Toast;
    use std::time::Duration;

    let mut app = headless_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        250,
    )));
    let root = app.world_mut().spawn(Node::default()).id();
    let toast = app
        .world_mut()
        .spawn((Toast::new("Saved").with_duration(2.0), ChildOf(root)))
        .id();
    for _ in 0..7 {
        app.update();
    }
    // About 1.5 s of the 2 s have passed (a frame is 0.25 s, the virtual clock's largest step); re-inserting restarts the clock.
    app.world_mut()
        .entity_mut(toast)
        .insert(Toast::new("Saved").with_duration(2.0));
    for _ in 0..6 {
        app.update();
    }
    assert!(
        app.world().get_entity(toast).is_ok(),
        "the toast went after its first timer"
    );
    for _ in 0..4 {
        app.update();
    }
    assert!(
        app.world().get_entity(toast).is_err(),
        "the toast outlived its restarted timer"
    );
}

#[test]
fn toasts_with_unusual_durations_do_not_panic_and_the_zero_ones_go_after_a_tick() {
    use bevy_pluim::toast::Toast;

    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let mut spawn = |text: &str, duration: f32| {
        app.world_mut()
            .spawn((Toast::new(text).with_duration(duration), ChildOf(root)))
            .id()
    };
    let long: Vec<Entity> = [("inf", f32::INFINITY), ("max", f32::MAX)]
        .into_iter()
        .map(|(text, duration)| spawn(text, duration))
        .collect();
    let short: Vec<Entity> = [("nan", f32::NAN), ("negative", -1.0), ("zero", 0.0)]
        .into_iter()
        .map(|(text, duration)| spawn(text, duration))
        .collect();
    for _ in 0..5 {
        app.update();
    }
    for toast in short {
        assert!(
            app.world().get_entity(toast).is_err(),
            "a zero toast stayed"
        );
    }
    for toast in long {
        assert!(app.world().get_entity(toast).is_ok(), "a capped toast went");
    }
    let again = app
        .world_mut()
        .spawn((Toast::new("again"), ChildOf(root)))
        .id();
    app.update();
    app.world_mut()
        .entity_mut(again)
        .insert(Toast::new("again").with_duration(f32::INFINITY));
    app.update();
    app.update();
}

#[test]
fn a_toast_with_no_parent_is_logged_and_despawned() {
    use bevy::log::tracing::{self, Level};
    use bevy::log::tracing_subscriber::{self, layer::SubscriberExt};
    use bevy_pluim::toast::Toast;
    use std::sync::{Arc, Mutex};

    struct Errors(Arc<Mutex<usize>>);
    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Errors {
        fn on_event(
            &self,
            event: &tracing::Event<'_>,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            if *event.metadata().level() == Level::ERROR
                && let Ok(mut count) = self.0.lock()
            {
                *count += 1;
            }
        }
    }

    let count = Arc::new(Mutex::new(0));
    let subscriber = tracing_subscriber::registry().with(Errors(count.clone()));
    let mut app = headless_app();
    // The subscriber is thread-local, so the systems must run on this thread.
    app.edit_schedule(Update, |schedule| {
        schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
    });
    let toast = app.world_mut().spawn(Toast::new("Orphan")).id();
    tracing::subscriber::with_default(subscriber, || {
        for _ in 0..3 {
            app.update();
        }
    });
    assert!(
        app.world().get_entity(toast).is_err(),
        "a parentless toast stayed"
    );
    assert_eq!(*count.lock().unwrap(), 1, "one error should be logged");
}

#[test]
fn two_roots_each_get_their_own_toast_stack() {
    use bevy_pluim::toast::{Toast, ToastStack};

    let mut app = headless_app();
    let first = app.world_mut().spawn(Node::default()).id();
    let second = app.world_mut().spawn(Node::default()).id();
    let a = app
        .world_mut()
        .spawn((Toast::new("Saved"), ChildOf(first)))
        .id();
    app.update();
    let b = app
        .world_mut()
        .spawn((Toast::new("Saved"), ChildOf(second)))
        .id();
    app.update();
    app.update();
    let parent_of = |app: &App, entity: Entity| {
        let stack = app.world().get::<ChildOf>(entity)?.parent();
        let root = app.world().get::<ChildOf>(stack)?.parent();
        app.world().get::<ToastStack>(stack)?;
        Some(root)
    };
    assert_eq!(parent_of(&app, a), Some(first));
    assert_eq!(parent_of(&app, b), Some(second));
}

#[test]
fn same_frame_duplicate_toasts_restart_the_kept_one_with_the_latest_duration() {
    use bevy::time::TimeUpdateStrategy;
    use bevy_pluim::toast::Toast;
    use std::time::Duration;

    let mut app = headless_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        250,
    )));
    let first_root = app.world_mut().spawn(Node::default()).id();
    let second_root = app.world_mut().spawn(Node::default()).id();
    let spawn = |app: &mut App, root: Entity, duration: f32| {
        app.world_mut()
            .spawn((Toast::new("Saved").with_duration(duration), ChildOf(root)))
            .id()
    };
    let kept = spawn(&mut app, first_root, 0.5);
    let dup_a = spawn(&mut app, first_root, 1.0);
    let dup_b = spawn(&mut app, first_root, 3.0);
    let other = spawn(&mut app, second_root, 0.5);
    app.update();
    app.update();
    assert!(
        app.world().get_entity(kept).is_ok(),
        "the first was dropped"
    );
    assert!(app.world().get_entity(dup_a).is_err(), "a duplicate stayed");
    assert!(app.world().get_entity(dup_b).is_err(), "a duplicate stayed");
    assert!(
        app.world().get_entity(other).is_ok(),
        "another parent's toast was dropped"
    );
    for _ in 0..7 {
        app.update();
    }
    assert!(
        app.world().get_entity(kept).is_ok(),
        "the kept toast did not take the latest duration"
    );
    assert!(
        app.world().get_entity(other).is_err(),
        "the other parent's toast took a duration of another parent's"
    );
    for _ in 0..8 {
        app.update();
    }
    assert!(
        app.world().get_entity(kept).is_err(),
        "the kept toast stayed"
    );
}

fn toast_app() -> (App, Entity) {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    (app, root)
}

fn toast_stacks(app: &mut App) -> Vec<Entity> {
    use bevy_pluim::toast::ToastStack;

    let world = app.world_mut();
    world
        .query_filtered::<Entity, With<ToastStack>>()
        .iter(world)
        .collect()
}

#[test]
fn the_toast_stack_sits_at_the_placement_bottom_and_follows_a_change_of_it() {
    use bevy_pluim::toast::{Toast, ToastPlacement};

    let (mut app, root) = toast_app();
    assert_eq!(
        app.world().get_resource::<ToastPlacement>().unwrap().bottom,
        Val::Px(24.0),
        "24 px by default"
    );
    app.world_mut().spawn((Toast::new("Saved"), ChildOf(root)));
    for _ in 0..3 {
        app.update();
    }
    let stack = toast_stacks(&mut app)[0];
    let bottom = |app: &App| app.world().get::<Node>(stack).unwrap().bottom;
    assert_eq!(bottom(&app), Val::Px(24.0));

    app.world_mut()
        .get_resource_mut::<ToastPlacement>()
        .unwrap()
        .bottom = Val::Px(90.0);
    app.update();
    assert_eq!(bottom(&app), Val::Px(90.0), "the existing stack moved");

    let other = app.world_mut().spawn(Node::default()).id();
    app.world_mut().spawn((Toast::new("Other"), ChildOf(other)));
    for _ in 0..3 {
        app.update();
    }
    let later = toast_stacks(&mut app)
        .into_iter()
        .find(|s| *s != stack)
        .unwrap();
    assert_eq!(
        app.world().get::<Node>(later).unwrap().bottom,
        Val::Px(90.0)
    );
}

#[test]
fn a_stack_made_after_idle_frames_gets_a_placement_set_before_it_and_left_unchanged() {
    use bevy_pluim::toast::{Toast, ToastPlacement};

    let (mut app, root) = toast_app();
    app.world_mut()
        .get_resource_mut::<ToastPlacement>()
        .unwrap()
        .bottom = Val::Px(70.0);
    for _ in 0..5 {
        app.update();
    }
    assert!(
        toast_stacks(&mut app).is_empty(),
        "idle frames made a stack"
    );
    app.world_mut().spawn((Toast::new("Late"), ChildOf(root)));
    for _ in 0..3 {
        app.update();
    }
    let stacks = toast_stacks(&mut app);
    assert_eq!(stacks.len(), 1);
    assert_eq!(
        app.world().get::<Node>(stacks[0]).unwrap().bottom,
        Val::Px(70.0),
        "a late stack missed the placement that did not change after it"
    );
}

#[test]
fn bursts_of_toasts_under_many_parents_keep_one_stack_each_across_idle_frames() {
    use bevy_pluim::toast::Toast;

    let (mut app, _) = toast_app();
    let parents: Vec<Entity> = (0..20)
        .map(|_| app.world_mut().spawn(Node::default()).id())
        .collect();
    let burst = |app: &mut App, text: &str| -> Vec<Entity> {
        parents
            .iter()
            .flat_map(|parent| {
                [0, 1].map(|_| {
                    app.world_mut()
                        .spawn((Toast::new(text).with_duration(1000.0), ChildOf(*parent)))
                        .id()
                })
            })
            .collect()
    };
    let first = burst(&mut app, "A");
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(toast_stacks(&mut app).len(), 20, "one stack per parent");
    let alive = |app: &App, toasts: &[Entity]| {
        toasts
            .iter()
            .filter(|toast| app.world().get_entity(**toast).is_ok())
            .count()
    };
    assert_eq!(alive(&app, &first), 20, "duplicates are dropped per parent");
    for _ in 0..10 {
        app.update();
    }
    let again = burst(&mut app, "A");
    let other = burst(&mut app, "B");
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        alive(&app, &again),
        0,
        "text still showing restarts, not stacks"
    );
    assert_eq!(alive(&app, &other), 20);
    let stacks = toast_stacks(&mut app);
    assert_eq!(stacks.len(), 20, "the stacks were reused, none made again");
    for stack in stacks {
        let toasts = app.world().get::<Children>(stack).unwrap().len();
        assert_eq!(toasts, 2, "A and B in every stack");
    }
}

#[test]
fn reinserting_a_shown_toast_after_idle_frames_updates_it_in_its_stack() {
    use bevy_pluim::toast::Toast;

    let (mut app, root) = toast_app();
    let toast = app
        .world_mut()
        .spawn((Toast::new("Before").with_duration(1000.0), ChildOf(root)))
        .id();
    for _ in 0..10 {
        app.update();
    }
    let stack = app.world().get::<ChildOf>(toast).unwrap().parent();
    app.world_mut()
        .entity_mut(toast)
        .insert(Toast::new("After").with_duration(1000.0));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(app.world().get::<Text>(toast).unwrap().0, "After");
    assert_eq!(app.world().get::<ChildOf>(toast).unwrap().parent(), stack);
    assert_eq!(toast_stacks(&mut app), vec![stack], "no second stack");
}

#[test]
fn a_toast_after_the_first_has_gone_reuses_the_stack_that_stayed_when_empty() {
    use bevy_pluim::toast::Toast;

    let (mut app, root) = toast_app();
    let first = app
        .world_mut()
        .spawn((Toast::new("One").with_duration(0.0), ChildOf(root)))
        .id();
    for _ in 0..4 {
        app.update();
    }
    assert!(
        app.world().get_entity(first).is_err(),
        "the first toast went"
    );
    let stacks = toast_stacks(&mut app);
    assert_eq!(stacks.len(), 1, "the empty stack stays");
    assert!(
        app.world()
            .get::<Children>(stacks[0])
            .is_none_or(RelationshipTarget::is_empty)
    );

    let second = app
        .world_mut()
        .spawn((Toast::new("Two"), ChildOf(root)))
        .id();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(toast_stacks(&mut app), stacks, "no second stack was made");
    assert_eq!(
        app.world().get::<ChildOf>(second).unwrap().parent(),
        stacks[0]
    );
}

#[test]
fn two_toasts_with_one_text_raised_in_the_same_frame_keep_one_entity() {
    use bevy_pluim::toast::Toast;

    let (mut app, root) = toast_app();
    let a = app
        .world_mut()
        .spawn((Toast::new("Saved"), ChildOf(root)))
        .id();
    let b = app
        .world_mut()
        .spawn((Toast::new("Saved"), ChildOf(root)))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let alive = [a, b]
        .into_iter()
        .filter(|e| app.world().get_entity(*e).is_ok())
        .count();
    assert_eq!(alive, 1, "the later duplicate is despawned");
    let world = app.world_mut();
    assert_eq!(world.query::<&Toast>().iter(world).count(), 1);
}

#[test]
fn the_toast_stack_is_absolute_above_everything_and_ignores_the_pointer() {
    use bevy_pluim::toast::Toast;

    let (mut app, root) = toast_app();
    let toast = app
        .world_mut()
        .spawn((Toast::new("Saved"), ChildOf(root)))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let stack = toast_stacks(&mut app)[0];
    assert_eq!(app.world().get::<GlobalZIndex>(stack).unwrap().0, 1100);
    assert_eq!(
        app.world().get::<Node>(stack).unwrap().position_type,
        PositionType::Absolute
    );
    assert_eq!(app.world().get::<Pickable>(stack), Some(&Pickable::IGNORE));
    assert_eq!(app.world().get::<Pickable>(toast), Some(&Pickable::IGNORE));
}

#[test]
fn replacing_a_toast_updates_its_text_and_label_and_keeps_one_entity_in_its_place() {
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    let mut app = headless_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        250,
    )));
    let root = app.world_mut().spawn(Node::default()).id();
    let first = app
        .world_mut()
        .spawn((Toast::new("One").with_duration(2.0), ChildOf(root)))
        .id();
    app.update();
    let second = app
        .world_mut()
        .spawn((Toast::new("Two").with_duration(60.0), ChildOf(root)))
        .id();
    settle(&mut app);
    let stack = app.world().get::<ChildOf>(first).unwrap().parent();
    let order =
        |app: &App| -> Vec<Entity> { app.world().get::<Children>(stack).unwrap().iter().collect() };
    assert_eq!(order(&app), [first, second]);
    for _ in 0..4 {
        app.update();
    }

    app.world_mut()
        .entity_mut(first)
        .insert(Toast::new("Uno").with_duration(2.0));
    app.update();
    assert_eq!(app.world().get::<Text>(first).unwrap().0, "Uno");
    assert_eq!(access_of(&app, first).1.as_deref(), Some("Uno"));
    assert_eq!(order(&app), [first, second]);
    assert_eq!(count_toasts(&mut app), 2);
    for _ in 0..6 {
        app.update();
    }
    assert!(app.world().get_entity(first).is_ok(), "timer not restarted");
    for _ in 0..4 {
        app.update();
    }
    assert!(app.world().get_entity(first).is_err());
    assert!(app.world().get_entity(second).is_ok());

    app.world_mut()
        .entity_mut(second)
        .insert(Toast::new("").with_duration(1.0));
    app.update();
    assert_eq!(app.world().get::<Text>(second).unwrap().0, "");
    assert!(app.world().get::<Card>(second).is_some());
    assert_eq!(access_of(&app, second).1.as_deref(), Some(""));
    app.world_mut()
        .entity_mut(second)
        .insert(Toast::new("Back").with_duration(1.0));
    app.update();
    assert_eq!(app.world().get::<Text>(second).unwrap().0, "Back");
    for _ in 0..6 {
        app.update();
    }
    assert!(app.world().get_entity(second).is_err());
}
