//! Counts what the library logs.
//!
//! A test binary of its own, its tests run one at a time: a thread waiting on Bevy's shared task
//! pool may run another app's systems, and so capture another test's logs. Every test here takes
//! [`alone`] first, and a test that captures logs belongs here.

#![expect(clippy::unwrap_used, reason = "tests may abort loudly")]

mod common;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bevy::ecs::schedule::ScheduleLabel;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input_focus::InputFocus;
use bevy::log::LogPlugin;
use bevy::log::tracing::{self, Level, field::Visit};
use bevy::log::tracing_subscriber::{self, layer::SubscriberExt};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_pluim::combo::Combo;
use bevy_pluim::numeric_stepper::{NumericStepper, ValueRef};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::select::{Item, Selection, SelectionValue};
use bevy_pluim::text_field::TextField;
use bevy_pluim::theme::Theme;
use bevy_pluim::theme_editor::ThemeEditor;
use bevy_pluim::toast::Toast;
use bevy_pluim::virtual_list::{RowHeight, VirtualList};
use common::{spawn_camera_and_root, widgets_app};

static ALONE: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs `run` and returns the messages logged at `level` meanwhile.
fn logged(app: &mut App, level: Level, run: impl FnOnce(&mut App)) -> Vec<String> {
    #[derive(Default)]
    struct Message(String);
    impl Visit for Message {
        fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
            if field.name() == "message" {
                self.0 = format!("{value:?}");
            }
        }
    }
    struct Messages(Level, Arc<Mutex<Vec<String>>>);
    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Messages {
        fn on_event(
            &self,
            event: &tracing::Event<'_>,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            if *event.metadata().level() == self.0
                && let Ok(mut seen) = self.1.lock()
            {
                let mut message = Message::default();
                event.record(&mut message);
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
    let subscriber = tracing_subscriber::registry().with(Messages(level, seen.clone()));
    tracing::subscriber::with_default(subscriber, || run(app));
    seen.lock().unwrap().clone()
}

fn selection_ref_errors(app: &mut App, run: impl FnOnce(&mut App)) -> Vec<String> {
    let mut errors = logged(app, Level::ERROR, run);
    errors.retain(|e| e.starts_with("Selection::Ref"));
    errors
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

#[test]
fn a_text_field_value_that_breaks_a_limit_is_logged() {
    let _alone = alone();
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let limited = |value: &str| {
        TextField::new(value)
            .with_max_characters(3)
            .with_filter(|c| c.is_ascii_digit())
    };
    let field = app.world_mut().spawn(ChildOf(root)).id();
    for (value, count) in [("123", 0), ("1234", 1), ("1a", 1), ("abcd", 2)] {
        let errors = logged(&mut app, Level::ERROR, |app| {
            app.world_mut().entity_mut(field).insert(limited(value));
            update_many(app);
        });
        assert_eq!(errors.len(), count, "{value}: {errors:#?}");
    }
}

#[test]
fn a_toast_with_no_parent_is_logged_and_despawned() {
    let _alone = alone();
    let mut app = widgets_app();
    let toast = app.world_mut().spawn(Toast::new("Orphan")).id();
    let errors = logged(&mut app, Level::ERROR, update_many);
    assert!(
        app.world().get_entity(toast).is_err(),
        "a parentless toast stayed"
    );
    assert_eq!(errors.len(), 1, "{errors:#?}");
}

#[test]
fn a_stepper_with_a_value_ref_to_a_missing_entity_logs_an_error_and_is_not_built() {
    let _alone = alone();
    let mut despawned_app = widgets_app();
    let despawned = despawned_app.world_mut().spawn_empty().id();
    despawned_app.world_mut().despawn(despawned);
    // Bevy's own relationship hook fails a command on a never-spawned target.
    let mut placeholder_app = widgets_app();
    placeholder_app.set_error_handler(bevy::ecs::error::ignore);
    for (mut app, target) in [
        (despawned_app, despawned),
        (placeholder_app, Entity::PLACEHOLDER),
    ] {
        for ref_first in [false, true] {
            let mut stepper = Entity::PLACEHOLDER;
            let mut errors = logged(&mut app, Level::ERROR, |app| {
                let world = app.world_mut();
                stepper = if ref_first {
                    world
                        .spawn((ValueRef(target), NumericStepper::default()))
                        .id()
                } else {
                    world
                        .spawn((NumericStepper::default(), ValueRef(target)))
                        .id()
                };
                update_many(app);
            });
            assert!(app.world().entity(stepper).get::<Children>().is_none());
            // The earlier pass's stepper is a root too.
            errors.retain(|e| !e.starts_with("Only one root node"));
            assert_eq!(errors.len(), 1, "one error should be logged: {errors:#?}");
            // Bevy removes a despawned target's `ValueRef` before the build only when it comes first.
            let expected = if ref_first && target != Entity::PLACEHOLDER {
                "no ValueRef to a live entity".to_string()
            } else {
                format!("points to {target} through ValueRef")
            };
            assert!(errors.iter().all(|e| e.contains(&expected)), "{errors:#?}");
        }
    }
}

/// Spawns a `ThemeEditor` over a theme changed by `edit`, and returns the warnings it logs.
fn theme_editor_warnings(edit: impl FnOnce(&mut Theme)) -> (App, Vec<String>) {
    let mut app = widgets_app();
    edit(&mut app.world_mut().get_resource_mut::<Theme>().unwrap());
    app.world_mut().spawn((ThemeEditor, Node::default()));
    let warnings = logged(&mut app, Level::WARN, update_many);
    (app, warnings)
}

#[test]
fn a_theme_number_that_is_nan_is_warned_about_once_by_name() {
    let _alone = alone();
    let (_, warnings) = theme_editor_warnings(|theme| {
        theme.font_size_body = f32::NAN;
        theme.panel_radius = Val::Px(f32::INFINITY);
    });
    for name in ["font_size_body", "panel_radius"] {
        assert_eq!(
            warnings.iter().filter(|w| w.contains(name)).count(),
            1,
            "{name}: {warnings:?}"
        );
    }
}

#[test]
fn a_theme_number_that_is_not_in_pixels_is_warned_about_once() {
    let _alone = alone();
    let (mut app, warnings) = theme_editor_warnings(|theme| {
        theme.border_thickness = Val::Percent(50.0);
        theme.item_padding.left = Val::Auto;
    });
    for name in ["border_thickness", "item_padding.left"] {
        assert_eq!(
            warnings.iter().filter(|w| w.contains(name)).count(),
            1,
            "{name}: {warnings:?}"
        );
    }
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .panel_radius = Val::Px(12.0);
    let again = logged(&mut app, Level::WARN, update_many);
    assert!(again.is_empty(), "{again:?}");
}

fn ui_root_errors(app: &mut App, run: impl FnOnce(&mut App)) -> Vec<String> {
    let mut errors = logged(app, Level::ERROR, run);
    errors.retain(|e| e.starts_with("Only one root node"));
    errors
}

#[test]
fn an_app_without_ui_at_startup_logs_nothing_then_or_when_its_root_appears() {
    let _alone = alone();
    let mut app = widgets_app();
    let errors = logged(&mut app, Level::ERROR, |app| {
        update_many(app);
        spawn_camera_and_root(app.world_mut());
        update_many(app);
    });
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn two_ui_roots_at_startup_are_reported_once() {
    let _alone = alone();
    let mut app = widgets_app();
    let errors = ui_root_errors(&mut app, |app| {
        spawn_camera_and_root(app.world_mut());
        app.world_mut().spawn(Node::default());
        update_many(app);
    });
    assert_eq!(errors.len(), 1, "{errors:#?}");
}

#[test]
fn a_second_ui_root_that_appears_later_is_reported_once() {
    let _alone = alone();
    let mut app = widgets_app();
    spawn_camera_and_root(app.world_mut());
    let errors = ui_root_errors(&mut app, update_many);
    assert!(errors.is_empty(), "{errors:#?}");

    let errors = ui_root_errors(&mut app, |app| {
        app.world_mut().spawn(Node::default());
        update_many(app);
    });
    assert_eq!(errors.len(), 1, "{errors:#?}");
}

#[test]
fn a_node_attached_in_the_frame_it_was_spawned_is_not_reported_as_a_root() {
    let _alone = alone();
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    app.update();
    let errors = ui_root_errors(&mut app, |app| {
        #[derive(Component)]
        struct Loose;
        app.add_systems(
            PreUpdate,
            |mut commands: Commands, mut done: Local<bool>| {
                if !std::mem::replace(&mut *done, true) {
                    commands.spawn((Node::default(), Loose));
                }
            },
        );
        app.add_systems(
            PostUpdate,
            move |mut commands: Commands, loose: Query<Entity, (With<Loose>, Without<ChildOf>)>| {
                for node in &loose {
                    commands.entity(node).insert(ChildOf(root));
                }
            },
        );
        update_many(app);
    });
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn a_detached_node_is_reported_as_a_second_ui_root_once() {
    let _alone = alone();
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let node = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
    let errors = ui_root_errors(&mut app, update_many);
    assert!(errors.is_empty(), "{errors:#?}");

    let errors = ui_root_errors(&mut app, |app| {
        app.world_mut().entity_mut(node).remove::<ChildOf>();
        update_many(app);
    });
    assert_eq!(errors.len(), 1, "{errors:#?}");
}

#[test]
fn a_root_that_lost_its_node_is_not_counted_when_another_appears() {
    let _alone = alone();
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    app.update();
    let errors = ui_root_errors(&mut app, |app| {
        app.world_mut().entity_mut(root).remove::<Node>();
        app.world_mut().spawn(Node::default());
        update_many(app);
    });
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn a_node_reattached_in_the_frame_it_was_detached_is_not_reported() {
    let _alone = alone();
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let node = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
    app.update();
    let errors = ui_root_errors(&mut app, |app| {
        app.world_mut().entity_mut(node).remove::<ChildOf>();
        app.world_mut().entity_mut(node).insert(ChildOf(root));
        update_many(app);
    });
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn a_root_node_aimed_at_another_camera_is_not_reported() {
    let _alone = alone();
    let mut app = widgets_app();
    spawn_camera_and_root(app.world_mut());
    let errors = ui_root_errors(&mut app, |app| {
        update_many(app);
        let camera = app.world_mut().spawn(Camera2d).id();
        app.world_mut()
            .spawn((Node::default(), UiTargetCamera(camera)));
        update_many(app);
    });
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn the_first_tab_of_an_app_with_a_window_focuses_a_widget_and_logs_no_warning() {
    let _alone = alone();
    // Bevy warns through `log`, which reaches the capture only through this plugin's bridge.
    App::new().add_plugins(LogPlugin::default());
    let mut app = widgets_app();
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .unwrap();
    let root = spawn_camera_and_root(app.world_mut());
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("a"), ChildOf(root)))
        .id();
    let warnings = logged(&mut app, Level::WARN, |app| {
        update_many(app);
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Tab,
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        update_many(app);
    });
    let focus = app.world().get_resource::<InputFocus>().unwrap().get();
    assert_eq!(focus, Some(button));
    assert!(
        !warnings.iter().any(|w| w.contains("Tab navigation")),
        "{warnings:#?}"
    );
}
