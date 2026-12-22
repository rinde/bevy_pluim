//! Counts the `error!`s logged for a `Selection::Ref` that does not resolve.
//!
//! A test binary of its own, its tests run one at a time: a thread waiting on Bevy's shared task
//! pool may run another app's systems, and so capture another test's errors.

#![expect(clippy::unwrap_used, reason = "tests may abort loudly")]

mod common;

use std::sync::{Mutex, MutexGuard, PoisonError};

use bevy::prelude::*;
use bevy_pluim::combo::Combo;
use bevy_pluim::select::{Item, Selection, SelectionValue};
use bevy_pluim::virtual_list::{RowHeight, VirtualList};
use common::{spawn_camera_and_root, widgets_app};

static ALONE: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs `run` and returns the `Selection::Ref` errors logged meanwhile.
fn selection_ref_errors(app: &mut App, run: impl FnOnce(&mut App)) -> Vec<String> {
    use bevy::ecs::schedule::ScheduleLabel;
    use bevy::log::tracing::{self, Level, field::Visit};
    use bevy::log::tracing_subscriber::{self, layer::SubscriberExt};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Message(String);
    impl Visit for Message {
        fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
            if field.name() == "message" {
                self.0 = format!("{value:?}");
            }
        }
    }
    struct Errors(Arc<Mutex<Vec<String>>>);
    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Errors {
        fn on_event(
            &self,
            event: &tracing::Event<'_>,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            let mut message = Message::default();
            event.record(&mut message);
            if *event.metadata().level() == Level::ERROR
                && message.0.starts_with("Selection::Ref")
                && let Ok(mut seen) = self.0.lock()
            {
                seen.push(message.0);
            }
        }
    }

    // The subscriber is thread-local, so the systems must run on this thread.
    for label in [
        First.intern(),
        PreUpdate.intern(),
        Update.intern(),
        PostUpdate.intern(),
        Last.intern(),
    ] {
        app.edit_schedule(label, |schedule| {
            schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
        });
    }
    let seen = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::registry().with(Errors(seen.clone()));
    tracing::subscriber::with_default(subscriber, || run(app));
    seen.lock().unwrap().clone()
}

fn update_many(app: &mut App) {
    for _ in 0..10 {
        app.update();
    }
}

#[test]
fn a_dangling_selection_ref_is_reported_once_on_insert_however_often_it_is_looked_up() {
    let _alone = alone();
    let mut app = widgets_app();
    let errors = selection_ref_errors(&mut app, |app| {
        let target = app.world_mut().spawn_empty().id();
        let root = spawn_camera_and_root(app.world_mut());
        app.world_mut().spawn((
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            Selection::reference(target),
            ChildOf(root),
        ));
        app.world_mut()
            .spawn((Combo, Selection::reference(target), ChildOf(root)));
        update_many(app);
    });
    assert_eq!(errors.len(), 2, "one per widget: {errors:#?}");
}

#[test]
fn a_selection_ref_is_reported_once_when_its_target_goes_away_and_again_only_after_it_resolved() {
    let _alone = alone();
    let mut app = widgets_app();
    let value = || {
        Selection::builder()
            .zero_or_one()
            .build_with_items([Item::new("a")])
    };
    let target = app.world_mut().spawn_empty().id();
    app.world_mut().entity_mut(target).insert(value());
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().spawn((
        VirtualList::new(RowHeight::new(28.0).unwrap()),
        Selection::reference(target),
        ChildOf(root),
    ));
    app.world_mut()
        .spawn((Combo, Selection::reference(target), ChildOf(root)));
    let errors = selection_ref_errors(&mut app, update_many);
    assert!(errors.is_empty(), "{errors:#?}");

    let errors = selection_ref_errors(&mut app, |app| {
        app.world_mut().entity_mut(target).remove::<Selection>();
        update_many(app);
    });
    // The two widgets and the combo's popup list, which refers to the same target.
    assert_eq!(errors.len(), 3, "{errors:#?}");
    let distinct: std::collections::HashSet<&String> = errors.iter().collect();
    assert_eq!(distinct.len(), 3, "{errors:#?}");

    // Still dangling: the target changing what it lacks says nothing new.
    let errors = selection_ref_errors(&mut app, |app| {
        app.world_mut().despawn(target);
        update_many(app);
    });
    assert!(errors.is_empty(), "{errors:#?}");

    let target = app.world_mut().spawn_empty().id();
    let reference = app.world_mut().spawn(Selection::reference(target)).id();
    let errors = selection_ref_errors(&mut app, update_many);
    assert_eq!(errors.len(), 1, "{errors:#?}");
    let errors = selection_ref_errors(&mut app, |app| {
        app.world_mut().entity_mut(target).insert(value());
        update_many(app);
        app.world_mut().despawn(target);
        update_many(app);
    });
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert!(
        errors.iter().all(|e| e.contains(&reference.to_string())),
        "{errors:#?}"
    );
}

#[test]
fn a_missing_target_a_self_reference_and_a_chain_are_each_reported_once() {
    let _alone = alone();
    let mut app = widgets_app();
    let errors = selection_ref_errors(&mut app, |app| {
        let missing = app.world_mut().spawn_empty().id();
        app.world_mut().spawn(Selection::reference(missing));
        let itself = app.world_mut().spawn_empty().id();
        app.world_mut()
            .entity_mut(itself)
            .insert(Selection::reference(itself));
        let holder = app
            .world_mut()
            .spawn(Selection::Value(SelectionValue::ZeroOrOne(None)))
            .id();
        let middle = app.world_mut().spawn(Selection::reference(holder)).id();
        app.world_mut().spawn(Selection::reference(middle));
        update_many(app);
    });
    for reason in [
        "missing or without a Selection",
        "itself",
        "chains are not followed",
    ] {
        let count = errors.iter().filter(|e| e.contains(reason)).count();
        assert_eq!(count, 1, "{reason}: {errors:#?}");
    }
    assert_eq!(errors.len(), 3, "{errors:#?}");
}

#[test]
fn a_selection_ref_whose_target_gets_its_selection_in_the_same_frame_is_not_reported() {
    let _alone = alone();
    let mut app = widgets_app();
    let errors = selection_ref_errors(&mut app, |app| {
        let target = app.world_mut().spawn_empty().id();
        app.world_mut().spawn(Selection::reference(target));
        app.world_mut()
            .entity_mut(target)
            .insert(Selection::Value(SelectionValue::ZeroOrOne(None)));
        update_many(app);
    });
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn a_selection_ref_is_reported_when_its_target_becomes_a_reference() {
    let _alone = alone();
    let mut app = widgets_app();
    let value = Selection::Value(SelectionValue::ZeroOrOne(None));
    let holder = app.world_mut().spawn(value.clone()).id();
    let target = app.world_mut().spawn(value).id();
    app.world_mut().spawn(Selection::reference(target));
    app.update();
    let errors = selection_ref_errors(&mut app, |app| {
        app.world_mut()
            .entity_mut(target)
            .insert(Selection::reference(holder));
        update_many(app);
    });
    assert_eq!(errors.len(), 1, "{errors:#?}");
}
