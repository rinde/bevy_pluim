//! `toast` tests.

use crate::helpers::{
    access_of, accessible_label, activate, children_of, count_toasts, headless_app,
    headless_app_with, hover, press_key_on, settle, text_of, wheel_app,
};
use accesskit::{Live, Role};
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::{FocusCause, InputFocus, InputFocusVisible};
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::text::{LineBreak, TextLayout};
use bevy::time::TimeUpdateStrategy;
use bevy::ui_widgets::Activate;
use bevy::window::PrimaryWindow;
use bevy_pluim::card::Card;
use bevy_pluim::icon::{Icon, IconColor};
use bevy_pluim::modal::{Modal, ModalRefs, ModalState};
use bevy_pluim::panel::{Panel, PanelRefs};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::theme::{Theme, ThemeMode};
use bevy_pluim::toast::{Toast, ToastAction, ToastLimit, ToastRefs, ToastTone};
use std::time::Duration;

#[derive(Component)]
struct Marked;

fn refs_of(app: &App, toast: Entity) -> ToastRefs {
    *app.world().get::<ToastRefs>(toast).unwrap()
}

fn message(app: &App, toast: Entity) -> String {
    app.world()
        .get::<Text>(refs_of(app, toast).text())
        .unwrap()
        .0
        .clone()
}

fn message_layout(app: &App, toast: Entity) -> (Justify, LineBreak) {
    let layout = app
        .world()
        .get::<TextLayout>(refs_of(app, toast).text())
        .unwrap();
    (layout.justify, layout.linebreak)
}

#[test]
fn a_text_layout_on_a_toast_reaches_its_message() {
    let (mut app, root) = toast_app();
    let layout = TextLayout::new(Justify::Center, LineBreak::AnyCharacter);
    let toast = app
        .world_mut()
        .spawn((Toast::new("Saved"), layout, ChildOf(root)))
        .id();
    app.update();
    assert_eq!(
        message_layout(&app, toast),
        (Justify::Center, LineBreak::AnyCharacter)
    );

    app.world_mut()
        .entity_mut(toast)
        .insert(TextLayout::justify(Justify::Right));
    app.update();
    assert_eq!(message_layout(&app, toast).0, Justify::Right);

    app.world_mut()
        .entity_mut(toast)
        .insert(Toast::new("Saved again"));
    app.update();
    assert_eq!(message_layout(&app, toast).0, Justify::Right);

    app.world_mut().entity_mut(toast).remove::<TextLayout>();
    app.update();
    assert_eq!(
        message_layout(&app, toast),
        (TextLayout::default().justify, LineBreak::WordOrCharacter)
    );
}

#[test]
fn a_toast_without_a_text_layout_leaves_the_one_on_its_message() {
    let (mut app, root) = toast_app();
    let toast = app
        .world_mut()
        .spawn((Toast::new("Saved"), ChildOf(root)))
        .id();
    app.update();
    let text = refs_of(&app, toast).text();
    app.world_mut()
        .entity_mut(text)
        .insert(TextLayout::justify(Justify::Center));
    app.world_mut()
        .entity_mut(toast)
        .insert(Toast::new("Saved again"));
    app.update();
    assert_eq!(message_layout(&app, toast).0, Justify::Center);
}

#[test]
fn reinserting_a_toast_on_a_live_entity_restarts_its_timer() {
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
    use bevy_pluim::toast::ToastPlacement;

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
    use bevy_pluim::toast::ToastPlacement;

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
    assert_eq!(message(&app, toast), "After");
    assert_eq!(app.world().get::<ChildOf>(toast).unwrap().parent(), stack);
    assert_eq!(toast_stacks(&mut app), vec![stack], "no second stack");
}

#[test]
fn a_toast_after_the_first_has_gone_reuses_the_stack_that_stayed_when_empty() {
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
    assert_eq!(message(&app, first), "Uno");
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
    assert_eq!(message(&app, second), "");
    assert!(app.world().get::<Card>(second).is_some());
    assert_eq!(access_of(&app, second).1.as_deref(), Some(""));
    app.world_mut()
        .entity_mut(second)
        .insert(Toast::new("Back").with_duration(1.0));
    app.update();
    assert_eq!(message(&app, second), "Back");
    for _ in 0..6 {
        app.update();
    }
    assert!(app.world().get_entity(second).is_err());
}

/// An app with a frame of 0.25 s and a UI root.
fn timed_toast_app() -> (App, Entity) {
    let (mut app, root) = toast_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        250,
    )));
    (app, root)
}

fn burst(app: &mut App, parent: Entity, count: usize, duration: f32) -> Vec<Entity> {
    (0..count)
        .map(|index| {
            app.world_mut()
                .spawn((
                    Toast::new(format!("{index}")).with_duration(duration),
                    ChildOf(parent),
                ))
                .id()
        })
        .collect()
}

/// Which of `toasts` are alive and show, by index.
fn showing(app: &App, toasts: &[Entity]) -> Vec<usize> {
    toasts
        .iter()
        .enumerate()
        .filter(|(_, toast)| {
            app.world()
                .get::<Node>(**toast)
                .is_some_and(|node| node.display != Display::None)
        })
        .map(|(index, _)| index)
        .collect()
}

fn hidden_from_access(app: &App, toast: Entity) -> bool {
    app.world()
        .get::<AccessibilityNode>(toast)
        .unwrap()
        .is_hidden()
}

#[test]
fn a_burst_shows_five_toasts_and_the_others_take_their_turn_in_order() {
    let (mut app, root) = timed_toast_app();
    let toasts = burst(&mut app, root, 30, 1000.0);
    // Some of the burst in another archetype, so that query order is not spawn order.
    for &toast in toasts.iter().step_by(3) {
        app.world_mut().entity_mut(toast).insert(Marked);
    }
    app.update();
    assert_eq!(showing(&app, &toasts), [0, 1, 2, 3, 4]);
    assert!(!hidden_from_access(&app, toasts[4]));
    assert!(
        hidden_from_access(&app, toasts[5]),
        "a waiting toast is announced"
    );
    let stack = toast_stacks(&mut app)[0];
    let children: Vec<Entity> = app.world().get::<Children>(stack).unwrap().iter().collect();
    assert_eq!(children, toasts);

    app.world_mut().despawn(toasts[2]);
    settle(&mut app);
    assert_eq!(showing(&app, &toasts), [0, 1, 3, 4, 5]);
    assert!(!hidden_from_access(&app, toasts[5]));

    app.world_mut().despawn(toasts[6]);
    app.world_mut().despawn(toasts[0]);
    app.world_mut().despawn(toasts[1]);
    settle(&mut app);
    assert_eq!(
        showing(&app, &toasts),
        [3, 4, 5, 7, 8],
        "a despawned waiting toast is skipped"
    );
}

#[test]
fn a_waiting_toasts_time_starts_when_it_shows() {
    let (mut app, root) = timed_toast_app();
    let toasts = burst(&mut app, root, 11, 1.0);
    let alive = |app: &App| {
        toasts
            .iter()
            .filter(|toast| app.world().get_entity(**toast).is_ok())
            .count()
    };
    app.update();
    assert_eq!(showing(&app, &toasts), [0, 1, 2, 3, 4]);
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(alive(&app), 6, "the first five went after their second");
    app.update();
    assert_eq!(showing(&app, &toasts), [5, 6, 7, 8, 9]);
    for _ in 0..2 {
        app.update();
    }
    assert_eq!(alive(&app), 6, "the second five have their whole second");
    for _ in 0..2 {
        app.update();
    }
    assert_eq!(showing(&app, &toasts), [10]);
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(alive(&app), 0);
}

#[test]
fn each_stack_has_its_own_places_and_its_own_line() {
    let (mut app, first) = timed_toast_app();
    let second = app.world_mut().spawn(Node::default()).id();
    let a = burst(&mut app, first, 7, 1000.0);
    let b = burst(&mut app, second, 6, 1000.0);
    app.update();
    assert_eq!(showing(&app, &a), [0, 1, 2, 3, 4]);
    assert_eq!(showing(&app, &b), [0, 1, 2, 3, 4]);
    app.world_mut().despawn(b[0]);
    settle(&mut app);
    assert_eq!(showing(&app, &a), [0, 1, 2, 3, 4]);
    assert_eq!(showing(&app, &b), [1, 2, 3, 4, 5]);
}

#[test]
fn a_toast_with_the_text_of_a_waiting_one_gives_it_its_duration() {
    let (mut app, root) = timed_toast_app();
    let toasts = burst(&mut app, root, 7, 1000.0);
    app.update();
    let mut again = |text: &str| {
        app.world_mut()
            .spawn((Toast::new(text).with_duration(0.5), ChildOf(root)))
            .id()
    };
    let waiting = again("6");
    let shown = again("0");
    app.update();
    assert!(app.world().get_entity(waiting).is_err());
    assert!(app.world().get_entity(shown).is_err());
    assert_eq!(count_toasts(&mut app), 7);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        showing(&app, &toasts),
        [1, 2, 3, 4, 5],
        "the showing one took the new duration, and the next in line its place"
    );
    app.world_mut().despawn(toasts[1]);
    app.update();
    assert_eq!(showing(&app, &toasts), [2, 3, 4, 5, 6]);
    for _ in 0..3 {
        app.update();
    }
    assert!(
        app.world().get_entity(toasts[6]).is_err(),
        "the waiting one took the new duration"
    );
}

#[test]
fn a_change_of_the_toast_limit_shows_waiting_toasts_and_takes_none_away() {
    let (mut app, root) = timed_toast_app();
    app.world_mut().insert_resource::<ToastLimit>(ToastLimit(2));
    let toasts = burst(&mut app, root, 6, 1000.0);
    app.update();
    assert_eq!(showing(&app, &toasts), [0, 1]);
    app.world_mut().insert_resource(ToastLimit(4));
    app.update();
    assert_eq!(showing(&app, &toasts), [0, 1, 2, 3]);
    app.world_mut().insert_resource(ToastLimit(1));
    app.update();
    assert_eq!(showing(&app, &toasts), [0, 1, 2, 3]);
    for &toast in &toasts[..3] {
        app.world_mut().despawn(toast);
        app.update();
    }
    assert_eq!(showing(&app, &toasts), [3]);
}

#[test]
fn a_toast_that_waited_gets_its_own_display_back() {
    let (mut app, root) = toast_app();
    app.world_mut().insert_resource(ToastLimit(0));
    let toast = app
        .world_mut()
        .spawn((
            Toast::new("Saved"),
            Node {
                display: Display::Grid,
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    let display = |app: &App| app.world().get::<Node>(toast).unwrap().display;
    assert_eq!(display(&app), Display::None);
    app.world_mut().insert_resource(ToastLimit(1));
    app.update();
    assert_eq!(display(&app), Display::Grid);
}

const TONES: [ToastTone; 4] = [
    ToastTone::Neutral,
    ToastTone::Info,
    ToastTone::Warning,
    ToastTone::Problem,
];

fn spawn_toned(app: &mut App, root: Entity, tone: ToastTone) -> Entity {
    let toast = app
        .world_mut()
        .spawn((
            Toast::new("Saved").with_duration(1000.0).with_tone(tone),
            ChildOf(root),
        ))
        .id();
    settle(app);
    toast
}

fn assert_look(app: &App, toast: Entity, tone: ToastTone) {
    let theme = app.world().get_resource::<Theme>().unwrap();
    let colors = theme.colors();
    let (border, icon) = match tone {
        ToastTone::Neutral => (colors.border, None),
        ToastTone::Info => (colors.info_text, Some(IconColor::InfoText)),
        ToastTone::Warning => (colors.wait_text, Some(IconColor::WaitText)),
        ToastTone::Problem => (colors.warning_text, Some(IconColor::WarningText)),
    };
    assert_eq!(
        app.world().get::<BorderColor>(toast),
        Some(&BorderColor::all(border)),
        "{tone:?}"
    );
    let refs = refs_of(app, toast);
    assert_eq!(
        app.world().get::<TextColor>(refs.text()),
        Some(&TextColor(colors.text_primary))
    );
    let children: Vec<Entity> = app.world().get::<Children>(toast).unwrap().to_vec();
    let expected: Vec<Entity> = refs.icon().into_iter().chain([refs.text()]).collect();
    assert_eq!(children, expected, "{tone:?}: the icon, then the text");
    assert_eq!(refs.icon().is_some(), icon.is_some(), "{tone:?}");
    if let (Some(entity), Some(role)) = (refs.icon(), icon) {
        assert_eq!(app.world().get::<Icon>(entity).unwrap().color, role);
        assert_eq!(
            app.world().get::<ImageNode>(entity).unwrap().color,
            role.color(colors),
            "{tone:?}"
        );
    }
}

fn icon_image(app: &App, toast: Entity) -> Handle<Image> {
    let icon = refs_of(app, toast).icon().unwrap();
    app.world().get::<ImageNode>(icon).unwrap().image.clone()
}

#[test]
fn a_toast_is_neutral_unless_given_a_tone() {
    assert_eq!(Toast::new("Saved").tone, ToastTone::Neutral);
}

#[test]
fn each_toast_tone_has_its_look_and_follows_a_change_of_the_theme() {
    let (mut app, root) = toast_app();
    let toasts: Vec<(Entity, ToastTone)> = TONES
        .map(|tone| (spawn_toned(&mut app, root, tone), tone))
        .into();
    for &(toast, tone) in &toasts {
        assert_look(&app, toast, tone);
    }
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(ThemeMode::Dark);
    settle(&mut app);
    for &(toast, tone) in &toasts {
        assert_look(&app, toast, tone);
    }
}

#[test]
fn each_toned_toast_has_an_icon_of_its_own_shape() {
    let mut app = headless_app_with(|app| {
        app.init_asset::<Image>();
    });
    let root = app.world_mut().spawn(Node::default()).id();
    let images = [ToastTone::Info, ToastTone::Warning, ToastTone::Problem].map(|tone| {
        let toast = spawn_toned(&mut app, root, tone);
        let handle = icon_image(&app, toast);
        let images = app.world().get_resource::<Assets<Image>>().unwrap();
        images.get(&handle).unwrap().data.clone().unwrap()
    });
    assert_ne!(images[0], images[1]);
    assert_ne!(images[0], images[2]);
    assert_ne!(images[1], images[2]);
}

#[test]
fn reinserting_a_toast_with_another_tone_changes_its_look_and_announcement() {
    let (mut app, root) = toast_app();
    let toast = spawn_toned(&mut app, root, ToastTone::Neutral);
    let text = refs_of(&app, toast).text();
    for tone in [
        ToastTone::Info,
        ToastTone::Problem,
        ToastTone::Neutral,
        ToastTone::Warning,
    ] {
        app.world_mut()
            .entity_mut(toast)
            .insert(Toast::new("Saved").with_duration(1000.0).with_tone(tone));
        settle(&mut app);
        assert_look(&app, toast, tone);
        assert_eq!(refs_of(&app, toast).text(), text, "the text stays");
    }
    assert_eq!(access_of(&app, toast).0, Role::Alert);
}

#[test]
fn a_warning_and_a_problem_toast_are_alerts_and_the_others_polite_statuses() {
    let (mut app, root) = toast_app();
    for (tone, role, live) in [
        (ToastTone::Neutral, Role::Status, Live::Polite),
        (ToastTone::Info, Role::Status, Live::Polite),
        (ToastTone::Warning, Role::Alert, Live::Assertive),
        (ToastTone::Problem, Role::Alert, Live::Assertive),
    ] {
        let toast = spawn_toned(&mut app, root, tone);
        let node = app.world().get::<AccessibilityNode>(toast).unwrap();
        assert_eq!(node.role(), role, "{tone:?}");
        assert_eq!(node.live(), Some(live), "{tone:?}");
        assert_eq!(node.label(), Some("Saved"));
    }
}

#[test]
fn toasts_with_one_text_and_other_tones_are_two_toasts() {
    let (mut app, root) = toast_app();
    let spawn = |app: &mut App, tone| {
        app.world_mut()
            .spawn((Toast::new("Saved").with_tone(tone), ChildOf(root)))
            .id()
    };
    // In one frame, then against toasts that already show.
    let info = spawn(&mut app, ToastTone::Info);
    let problem = spawn(&mut app, ToastTone::Problem);
    settle(&mut app);
    let neutral = spawn(&mut app, ToastTone::Neutral);
    let again = spawn(&mut app, ToastTone::Info);
    settle(&mut app);
    for toast in [info, problem, neutral] {
        assert!(app.world().get_entity(toast).is_ok());
    }
    assert!(app.world().get_entity(again).is_err());
    assert_eq!(count_toasts(&mut app), 3);
}

#[test]
fn a_toast_brought_with_its_own_node_still_keeps_its_icon_apart_from_its_text() {
    let (mut app, root) = toast_app();
    let toast = app
        .world_mut()
        .spawn((Node::default(), Toast::new("Saved"), ChildOf(root)))
        .id();
    settle(&mut app);
    let node = app.world().get::<Node>(toast).unwrap();
    assert_eq!(node.display, Display::Grid);
    assert_eq!(node.column_gap, Val::Px(8.0));
    assert_eq!(node.align_items, AlignItems::Center);
}

#[test]
fn a_waiting_toast_takes_only_a_toast_of_its_own_tone() {
    let (mut app, root) = toast_app();
    app.world_mut().insert_resource(ToastLimit(0));
    let spawn = |app: &mut App, tone| {
        let toast = app
            .world_mut()
            .spawn((Toast::new("Saved").with_tone(tone), ChildOf(root)))
            .id();
        settle(app);
        toast
    };
    spawn(&mut app, ToastTone::Info);
    let same = spawn(&mut app, ToastTone::Info);
    let other = spawn(&mut app, ToastTone::Problem);
    assert!(app.world().get_entity(same).is_err());
    assert!(app.world().get_entity(other).is_ok());
    assert_eq!(count_toasts(&mut app), 2);
}

fn answer_app() -> (App, Entity) {
    let mut app = wheel_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        250,
    )));
    app.init_resource::<Answers>();
    let root = app.world_mut().spawn(Node::default()).id();
    (app, root)
}

/// The toasts whose action was taken, in order.
#[derive(Resource, Default)]
struct Answers(Vec<Entity>);

fn raise(app: &mut App, root: Entity, toast: Toast) -> Entity {
    let toast = app
        .world_mut()
        .spawn((toast, ChildOf(root)))
        .observe(|action: On<ToastAction>, mut answers: ResMut<Answers>| {
            answers.0.push(action.entity);
        })
        .id();
    settle(app);
    toast
}

fn alive(app: &App, entity: Entity) -> bool {
    app.world().get_entity(entity).is_ok()
}

fn frames(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn focus_on(app: &mut App, entity: Entity) {
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(entity, FocusCause::Navigated);
    app.update();
}

fn focused(app: &App) -> Option<Entity> {
    app.world().get_resource::<InputFocus>().unwrap().get()
}

fn app_button(app: &mut App, root: Entity) -> Entity {
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("Delete"), ChildOf(root)))
        .id();
    settle(app);
    button
}

#[test]
fn a_toast_without_an_action_or_close_button_has_only_its_text_and_takes_no_pointer() {
    let (mut app, root) = answer_app();
    let toast = raise(&mut app, root, Toast::new("Saved"));
    let parts = refs_of(&app, toast);
    assert_eq!((parts.action(), parts.close()), (None, None));
    assert_eq!(text_of(&app, parts.text()), "Saved");
    assert_eq!(children_of(&app, toast), [parts.text()]);
    assert_eq!(app.world().get::<Pickable>(toast), Some(&Pickable::IGNORE));
}

#[test]
fn the_action_sends_one_event_on_its_toast_and_closes_only_that_one() {
    let (mut app, root) = answer_app();
    let undo = || Toast::new("Train deleted").with_action("Undo");
    let first = raise(&mut app, root, undo());
    let second = raise(&mut app, root, undo());
    assert!(
        alive(&app, first) && alive(&app, second),
        "toasts with an action do not merge"
    );
    let button = refs_of(&app, second).action().unwrap();
    activate(&mut app, button);
    settle(&mut app);
    assert_eq!(app.world().get_resource::<Answers>().unwrap().0, [second]);
    assert!(alive(&app, first) && !alive(&app, second));
}

#[test]
fn two_activations_before_the_toast_is_gone_send_one_event() {
    let (mut app, root) = answer_app();
    let toast = raise(&mut app, root, Toast::new("Gone").with_action("Undo"));
    let button = refs_of(&app, toast).action().unwrap();
    app.world_mut().trigger(Activate { entity: button });
    app.world_mut().trigger(Activate { entity: button });
    settle(&mut app);
    assert_eq!(app.world().get_resource::<Answers>().unwrap().0, [toast]);
}

#[test]
fn the_close_button_closes_without_an_action_and_is_named_by_the_app() {
    let (mut app, root) = answer_app();
    let plain = raise(&mut app, root, Toast::new("One").dismissible());
    let named = raise(
        &mut app,
        root,
        Toast::new("Two")
            .with_action("Undo")
            .dismissible()
            .with_close_name("Sluiten"),
    );
    let close = refs_of(&app, plain).close().unwrap();
    assert_eq!(accessible_label(&app, close).as_deref(), Some("Close"));
    let other = refs_of(&app, named).close().unwrap();
    assert_eq!(accessible_label(&app, other).as_deref(), Some("Sluiten"));
    assert_eq!(
        children_of(&app, named),
        [
            refs_of(&app, named).text(),
            refs_of(&app, named).action().unwrap(),
            other
        ]
    );
    activate(&mut app, other);
    settle(&mut app);
    assert!(!alive(&app, named) && alive(&app, plain));
    assert!(app.world().get_resource::<Answers>().unwrap().0.is_empty());
}

#[test]
fn dismissible_toasts_with_one_text_merge_but_not_with_a_plain_one() {
    let (mut app, root) = answer_app();
    let plain = raise(&mut app, root, Toast::new("Saved"));
    let first = raise(&mut app, root, Toast::new("Saved").dismissible());
    let second = raise(&mut app, root, Toast::new("Saved").dismissible());
    assert!(alive(&app, plain) && alive(&app, first) && !alive(&app, second));
}

#[test]
fn inserting_a_toast_again_adds_and_removes_its_buttons() {
    let (mut app, root) = answer_app();
    let toast = raise(&mut app, root, Toast::new("Saved"));
    let label = refs_of(&app, toast).text();
    app.world_mut()
        .entity_mut(toast)
        .insert(Toast::new("Deleted").with_action("Undo").dismissible());
    settle(&mut app);
    let parts = refs_of(&app, toast);
    let (action, close) = (parts.action().unwrap(), parts.close().unwrap());
    assert_eq!(children_of(&app, toast), [label, action, close]);
    assert_eq!(text_of(&app, label), "Deleted");
    assert!(app.world().get::<Pickable>(toast).unwrap().is_hoverable);

    app.world_mut()
        .entity_mut(toast)
        .insert(Toast::new("Deleted"));
    settle(&mut app);
    assert_eq!(children_of(&app, toast), [label]);
    assert!(!alive(&app, action) && !alive(&app, close));
    assert_eq!(app.world().get::<Pickable>(toast), Some(&Pickable::IGNORE));
}

#[test]
fn two_inserts_of_a_toast_in_one_command_batch_build_one_set_of_parts() {
    let (mut app, root) = answer_app();
    let toast = app.world_mut().spawn(ChildOf(root)).id();
    let config = Toast::new("Gone").with_action("Undo").dismissible();
    app.world_mut()
        .commands()
        .insert_batch([(toast, config.clone()), (toast, config)]);
    settle(&mut app);
    assert_eq!(children_of(&app, toast).len(), 3);
}

#[test]
fn the_time_stops_while_a_pointer_is_on_a_toast_with_a_button() {
    for part in 0..3 {
        let (mut app, root) = answer_app();
        let toast = raise(
            &mut app,
            root,
            Toast::new("Gone")
                .with_action("Undo")
                .dismissible()
                .with_duration(1.0),
        );
        let parts = refs_of(&app, toast);
        let on = [toast, parts.text(), parts.action().unwrap()][part];
        let pointer = if part == 1 {
            PointerId::Touch(1)
        } else {
            PointerId::Mouse
        };
        hover(&mut app, &[(pointer, on)]);
        frames(&mut app, 20);
        assert!(alive(&app, toast), "gone under the pointer ({part})");
        hover(&mut app, &[]);
        frames(&mut app, 6);
        assert!(!alive(&app, toast), "the time did not start again ({part})");
    }
}

#[test]
fn a_plain_toast_goes_on_time_whatever_the_pointer_is_on() {
    let (mut app, root) = answer_app();
    let toast = raise(&mut app, root, Toast::new("Saved").with_duration(1.0));
    hover(&mut app, &[(PointerId::Mouse, toast)]);
    frames(&mut app, 6);
    assert!(!alive(&app, toast));
}

#[test]
fn the_time_stops_while_the_focus_is_in_a_toast() {
    let (mut app, root) = answer_app();
    let outside = app_button(&mut app, root);
    let toast = raise(
        &mut app,
        root,
        Toast::new("Gone").with_action("Undo").with_duration(1.0),
    );
    let action = refs_of(&app, toast).action().unwrap();
    focus_on(&mut app, action);
    frames(&mut app, 20);
    assert!(alive(&app, toast), "gone with the focus in it");
    focus_on(&mut app, outside);
    frames(&mut app, 6);
    assert!(!alive(&app, toast));
    assert_eq!(focused(&app), Some(outside), "the focus had left already");
}

#[test]
fn tab_reaches_the_buttons_and_goes_on_and_a_closed_toast_gives_the_focus_back() {
    // Tab navigation observes the window that exists at startup.
    let mut app = headless_app_with(|app| {
        app.world_mut().spawn((Window::default(), PrimaryWindow));
    });
    app.init_resource::<Answers>();
    let root = app.world_mut().spawn(Node::default()).id();
    let opener = app_button(&mut app, root);
    let toast = raise(
        &mut app,
        root,
        Toast::new("Gone").with_action("Undo").dismissible(),
    );
    let parts = refs_of(&app, toast);
    focus_on(&mut app, opener);
    let mut order = Vec::new();
    for _ in 0..3 {
        press_key_on(&mut app, KeyCode::Tab);
        app.update();
        order.push(focused(&app).unwrap());
    }
    assert_eq!(
        order,
        [parts.action().unwrap(), parts.close().unwrap(), opener]
    );
    press_key_on(&mut app, KeyCode::Tab);
    app.update();
    press_key_on(&mut app, KeyCode::Enter);
    settle(&mut app);
    assert!(!alive(&app, toast));
    assert_eq!(app.world().get_resource::<Answers>().unwrap().0, [toast]);
    assert_eq!(focused(&app), Some(opener));
}

#[test]
fn closing_one_of_two_toasts_leaves_the_focus_in_the_other_and_the_last_gives_it_back() {
    let (mut app, root) = answer_app();
    let opener = app_button(&mut app, root);
    let first = raise(&mut app, root, Toast::new("A").with_action("Undo"));
    let second = raise(&mut app, root, Toast::new("B").with_action("Undo"));
    let in_first = refs_of(&app, first).action().unwrap();
    let in_second = refs_of(&app, second).action().unwrap();
    focus_on(&mut app, opener);
    focus_on(&mut app, in_first);
    focus_on(&mut app, in_second);
    activate(&mut app, in_first);
    settle(&mut app);
    assert!(!alive(&app, first) && alive(&app, second));
    assert_eq!(focused(&app), Some(in_second));
    activate(&mut app, in_second);
    settle(&mut app);
    assert_eq!(focused(&app), Some(opener));
}

#[test]
fn a_focus_that_arrives_and_activates_in_one_frame_still_goes_back() {
    let (mut app, root) = answer_app();
    let opener = app_button(&mut app, root);
    let toast = raise(&mut app, root, Toast::new("Gone").dismissible());
    let close = refs_of(&app, toast).close().unwrap();
    focus_on(&mut app, opener);
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(close, FocusCause::Pressed);
    activate(&mut app, close);
    settle(&mut app);
    assert!(!alive(&app, toast));
    assert_eq!(focused(&app), Some(opener));
}

#[test]
fn a_focus_cleared_after_leaving_a_toast_stays_cleared_when_it_goes() {
    let (mut app, root) = answer_app();
    let opener = app_button(&mut app, root);
    let toast = raise(
        &mut app,
        root,
        Toast::new("Gone").with_action("Undo").with_duration(1.0),
    );
    let action = refs_of(&app, toast).action().unwrap();
    focus_on(&mut app, opener);
    focus_on(&mut app, action);
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .clear();
    frames(&mut app, 8);
    assert!(!alive(&app, toast));
    assert_eq!(focused(&app), None);
}

#[test]
fn a_focused_button_that_a_new_toast_takes_away_gives_the_focus_back() {
    let (mut app, root) = answer_app();
    let opener = app_button(&mut app, root);
    let toast = raise(&mut app, root, Toast::new("Gone").with_action("Undo"));
    let action = refs_of(&app, toast).action().unwrap();
    focus_on(&mut app, opener);
    focus_on(&mut app, action);
    app.world_mut()
        .entity_mut(toast)
        .insert(Toast::new("Restored"));
    settle(&mut app);
    assert_eq!(focused(&app), Some(opener));
}

#[test]
fn a_toned_toast_keeps_icon_text_action_and_close_in_order_as_parts_come_and_go() {
    let (mut app, root) = answer_app();
    let toast = raise(&mut app, root, Toast::new("Gone").with_action("Undo"));
    for (tone, action, close) in [
        (ToastTone::Warning, true, true),
        (ToastTone::Neutral, true, true),
        (ToastTone::Problem, false, true),
        (ToastTone::Info, true, true),
        (ToastTone::Info, true, false),
    ] {
        let mut config = Toast::new("Gone").with_tone(tone);
        if action {
            config = config.with_action("Undo");
        }
        if close {
            config = config.dismissible();
        }
        app.world_mut().entity_mut(toast).insert(config);
        settle(&mut app);
        let parts = refs_of(&app, toast);
        assert_eq!(parts.icon().is_some(), tone != ToastTone::Neutral);
        assert_eq!(parts.action().is_some(), action);
        assert_eq!(parts.close().is_some(), close);
        let expected: Vec<Entity> = [
            parts.icon(),
            Some(parts.text()),
            parts.action(),
            parts.close(),
        ]
        .into_iter()
        .flatten()
        .collect();
        assert_eq!(children_of(&app, toast), expected, "{tone:?}");
    }
    assert_eq!(access_of(&app, toast).0, Role::Status);
}

#[test]
fn an_answerable_warning_toast_is_still_an_alert() {
    let (mut app, root) = answer_app();
    let toast = raise(
        &mut app,
        root,
        Toast::new("Full")
            .with_tone(ToastTone::Warning)
            .with_action("Undo")
            .dismissible(),
    );
    assert_eq!(access_of(&app, toast).0, Role::Alert);
    let other = raise(&mut app, root, Toast::new("Full").dismissible());
    assert!(alive(&app, toast) && alive(&app, other));
}

#[test]
fn toasts_with_an_action_over_the_limit_wait_without_focus_or_time_and_show_in_turn() {
    let mut app = headless_app_with(|app| {
        app.world_mut().spawn((Window::default(), PrimaryWindow));
    });
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        250,
    )));
    app.insert_resource(ToastLimit(1));
    app.init_resource::<Answers>();
    let root = app.world_mut().spawn(Node::default()).id();
    let opener = app_button(&mut app, root);
    let undo = || {
        Toast::new("Train deleted")
            .with_action("Undo")
            .with_duration(10.0)
    };
    let first = raise(&mut app, root, undo());
    let second = raise(&mut app, root, undo());
    assert_eq!(showing(&app, &[first, second]), [0]);
    let action = |app: &App, toast| refs_of(app, toast).action().unwrap();

    focus_on(&mut app, opener);
    for wanted in [action(&app, first), opener] {
        press_key_on(&mut app, KeyCode::Tab);
        app.update();
        assert_eq!(focused(&app), Some(wanted), "a waiting button was reached");
    }

    for _ in 0..40 {
        if !alive(&app, first) {
            break;
        }
        app.update();
    }
    assert!(!alive(&app, first));
    app.update();
    assert_eq!(showing(&app, &[second]), [0]);
    frames(&mut app, 30);
    assert!(alive(&app, second), "its time ran while it waited");
    press_key_on(&mut app, KeyCode::Tab);
    app.update();
    assert_eq!(focused(&app), Some(action(&app, second)));
    press_key_on(&mut app, KeyCode::Enter);
    settle(&mut app);
    assert_eq!(app.world().get_resource::<Answers>().unwrap().0, [second]);
    assert_eq!(focused(&app), Some(opener));
}

/// A modal over an app button, with `stops` buttons of its own.
struct Dialog {
    app: App,
    root: Entity,
    behind: Entity,
    modal: Entity,
    panel: Entity,
    stops: Vec<Entity>,
}

fn open_modal(app: &mut App, root: Entity, stops: usize) -> (Entity, Entity, Vec<Entity>) {
    let modal = app
        .world_mut()
        .spawn((Modal::new(Panel::new("Trains")), ChildOf(root)))
        .id();
    settle(app);
    let panel = app.world().get::<ModalRefs>(modal).unwrap().panel();
    let body = app.world().get::<PanelRefs>(panel).unwrap().body();
    let stops = (0..stops)
        .map(|_| {
            app.world_mut()
                .spawn((PushButton::from_label("Stop"), ChildOf(body)))
                .id()
        })
        .collect();
    settle(app);
    (modal, panel, stops)
}

/// The app with a button behind the modal, which has the focus when the modal opens.
fn dialog(stops: usize) -> Dialog {
    let mut app = headless_app_with(|app| {
        app.world_mut().spawn((Window::default(), PrimaryWindow));
    });
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        250,
    )));
    app.init_resource::<Answers>();
    let root = app.world_mut().spawn(Node::default()).id();
    let behind = app_button(&mut app, root);
    focus_on(&mut app, behind);
    let (modal, panel, stops) = open_modal(&mut app, root, stops);
    Dialog {
        app,
        root,
        behind,
        modal,
        panel,
        stops,
    }
}

fn answerable(dialog: &mut Dialog) -> (Entity, Entity, Entity) {
    let toast = raise(
        &mut dialog.app,
        dialog.root,
        Toast::new("Gone")
            .with_action("Undo")
            .dismissible()
            .with_duration(60.0),
    );
    let parts = refs_of(&dialog.app, toast);
    (toast, parts.action().unwrap(), parts.close().unwrap())
}

fn tabs(app: &mut App, count: usize) -> Vec<Entity> {
    (0..count)
        .map(|_| {
            press_key_on(app, KeyCode::Tab);
            focused(app).unwrap()
        })
        .collect()
}

fn back_tabs(app: &mut App, count: usize) -> Vec<Entity> {
    let shift = |app: &mut App, down: bool| {
        let mut keys = app
            .world_mut()
            .get_resource_mut::<ButtonInput<KeyCode>>()
            .unwrap();
        if down {
            keys.press(KeyCode::ShiftLeft);
        } else {
            keys.release(KeyCode::ShiftLeft);
        }
    };
    shift(app, true);
    let order = tabs(app, count);
    shift(app, false);
    order
}

#[test]
fn tab_in_a_modal_goes_through_the_dialog_and_then_the_toast_and_back() {
    let mut d = dialog(2);
    let (_, action, close) = answerable(&mut d);
    let (first, second) = (d.stops[0], d.stops[1]);
    assert_eq!(focused(&d.app), Some(d.panel), "a new toast took the focus");
    assert_eq!(
        tabs(&mut d.app, 6),
        [first, second, action, close, first, second]
    );
    assert!(d.app.world().get_resource::<InputFocusVisible>().unwrap().0);
    assert_eq!(
        back_tabs(&mut d.app, 5),
        [first, close, action, second, first]
    );
}

#[test]
fn tab_in_a_modal_visits_the_showing_toasts_oldest_first() {
    let mut d = dialog(1);
    d.app.insert_resource(ToastLimit(3));
    let stop = d.stops[0];
    let raise_one = |d: &mut Dialog, toast| raise(&mut d.app, d.root, toast);
    let long = |text| Toast::new(text).with_duration(60.0);
    let first = raise_one(&mut d, long("A").with_action("Undo"));
    raise_one(&mut d, long("Plain"));
    let second = raise_one(&mut d, long("B").dismissible());
    let waiting = raise_one(&mut d, long("C").with_action("Undo"));
    assert_eq!(showing(&d.app, &[first, second, waiting]), [0, 1]);
    let action = refs_of(&d.app, first).action().unwrap();
    let close = refs_of(&d.app, second).close().unwrap();
    assert_eq!(tabs(&mut d.app, 4), [stop, action, close, stop]);
}

#[test]
fn tab_and_shift_tab_from_the_panel_of_a_modal_reach_the_dialog_and_the_last_toast() {
    let mut d = dialog(2);
    let (_, _, close) = answerable(&mut d);
    assert_eq!(tabs(&mut d.app, 1), [d.stops[0]]);
    focus_on(&mut d.app, d.panel);
    assert_eq!(back_tabs(&mut d.app, 1), [close]);
}

#[test]
fn tab_in_a_modal_without_a_stop_goes_from_the_panel_to_the_toast_and_back() {
    let mut d = dialog(0);
    let (_, action, close) = answerable(&mut d);
    assert_eq!(tabs(&mut d.app, 4), [action, close, d.panel, action]);
    focus_on(&mut d.app, d.panel);
    assert_eq!(back_tabs(&mut d.app, 3), [close, action, d.panel]);
}

#[test]
fn tab_in_stacked_modals_reaches_only_the_top_one_and_the_toast() {
    let mut d = dialog(2);
    let (_, _, top) = open_modal(&mut d.app, d.root, 1);
    let (_, action, close) = answerable(&mut d);
    assert_eq!(tabs(&mut d.app, 4), [top[0], action, close, top[0]]);
}

#[test]
fn a_focus_on_a_toast_stays_beside_a_modal_and_one_behind_it_returns() {
    let mut d = dialog(1);
    let (_, action, close) = answerable(&mut d);
    for button in [action, close] {
        focus_on(&mut d.app, button);
        frames(&mut d.app, 2);
        assert_eq!(focused(&d.app), Some(button));
    }
    focus_on(&mut d.app, d.behind);
    d.app.update();
    assert_eq!(focused(&d.app), Some(d.panel));
}

#[test]
fn a_toast_taken_with_the_keyboard_in_a_modal_gives_the_focus_back_to_the_dialog() {
    for close_button in [false, true] {
        let mut d = dialog(2);
        let (toast, action, close) = answerable(&mut d);
        focus_on(&mut d.app, d.stops[1]);
        let order = tabs(&mut d.app, if close_button { 2 } else { 1 });
        assert_eq!(
            order.last(),
            Some(if close_button { &close } else { &action })
        );
        press_key_on(&mut d.app, KeyCode::Enter);
        settle(&mut d.app);
        assert!(!alive(&d.app, toast));
        let answers = &d.app.world().get_resource::<Answers>().unwrap().0;
        assert_eq!(answers.len(), usize::from(!close_button));
        assert_eq!(
            d.app.world().get::<ModalState>(d.modal),
            Some(&ModalState::Open)
        );
        assert_eq!(focused(&d.app), Some(d.stops[1]));
    }
}

#[test]
fn a_toast_goes_to_the_panel_when_the_stop_it_came_from_is_gone() {
    let mut d = dialog(2);
    let (_, action, _) = answerable(&mut d);
    focus_on(&mut d.app, d.stops[1]);
    focus_on(&mut d.app, action);
    d.app.world_mut().entity_mut(d.stops[1]).despawn();
    activate(&mut d.app, action);
    settle(&mut d.app);
    assert_eq!(focused(&d.app), Some(d.panel));
}

#[test]
fn closing_a_modal_with_the_focus_in_a_toast_returns_to_the_opener_when_it_goes() {
    for despawn in [false, true] {
        let mut d = dialog(1);
        let (toast, action, _) = answerable(&mut d);
        focus_on(&mut d.app, d.stops[0]);
        focus_on(&mut d.app, action);
        if despawn {
            d.app.world_mut().entity_mut(d.modal).despawn();
        } else {
            d.app
                .world_mut()
                .entity_mut(d.modal)
                .insert(ModalState::Closed);
        }
        settle(&mut d.app);
        assert_eq!(focused(&d.app), Some(action), "despawn: {despawn}");
        activate(&mut d.app, action);
        settle(&mut d.app);
        assert!(!alive(&d.app, toast));
        assert_eq!(focused(&d.app), Some(d.behind), "despawn: {despawn}");
    }
}

fn close_modal(d: &mut Dialog, modal: Entity) {
    d.app
        .world_mut()
        .entity_mut(modal)
        .insert(ModalState::Closed);
    settle(&mut d.app);
}

/// The app with the focus on a toast's action, come from the button behind, and then in a modal
/// opened from there.
fn modal_from_a_toast() -> (Dialog, Entity, Entity, Entity) {
    let mut d = dialog(1);
    let opened = d.modal;
    close_modal(&mut d, opened);
    let (toast, action, _) = answerable(&mut d);
    focus_on(&mut d.app, d.behind);
    focus_on(&mut d.app, action);
    let (modal, _, stops) = open_modal(&mut d.app, d.root, 1);
    d.modal = modal;
    d.stops = stops;
    (d, modal, toast, action)
}

#[test]
fn a_toast_keeps_its_way_back_past_a_modal_opened_from_it() {
    for tab_back in [false, true] {
        let (mut d, modal, toast, action) = modal_from_a_toast();
        if tab_back {
            let close = refs_of(&d.app, toast).close().unwrap();
            let stop = d.stops[0];
            assert_eq!(
                tabs(&mut d.app, 6),
                [stop, action, close, stop, action, close]
            );
        }
        close_modal(&mut d, modal);
        focus_on(&mut d.app, action);
        activate(&mut d.app, action);
        settle(&mut d.app);
        assert_eq!(focused(&d.app), Some(d.behind), "tab back: {tab_back}");
    }
}

#[test]
fn a_toast_keeps_its_way_back_past_modals_stacked_from_it() {
    let (mut d, lower, _, action) = modal_from_a_toast();
    focus_on(&mut d.app, d.stops[0]);
    let (upper, _, top) = open_modal(&mut d.app, d.root, 1);
    focus_on(&mut d.app, top[0]);
    assert_eq!(tabs(&mut d.app, 1), [action]);
    close_modal(&mut d, upper);
    close_modal(&mut d, lower);
    activate(&mut d.app, action);
    settle(&mut d.app);
    assert_eq!(focused(&d.app), Some(d.behind));
}

#[test]
fn a_toast_that_goes_in_a_modal_opened_from_it_passes_on_its_way_back() {
    for tab_back in [false, true] {
        let (mut d, modal, toast, action) = modal_from_a_toast();
        if tab_back {
            assert_eq!(tabs(&mut d.app, 2), [d.stops[0], action]);
            activate(&mut d.app, action);
        } else {
            d.app.world_mut().entity_mut(toast).despawn();
        }
        settle(&mut d.app);
        assert!(!alive(&d.app, toast));
        close_modal(&mut d, modal);
        assert_eq!(focused(&d.app), Some(d.behind), "tab back: {tab_back}");
    }
}

#[test]
fn a_modal_opened_from_a_button_that_a_new_toast_takes_away_returns_where_the_toast_led() {
    for tab_back in [false, true] {
        for keep_close in [false, true] {
            let (mut d, modal, toast, action) = modal_from_a_toast();
            if tab_back {
                assert_eq!(tabs(&mut d.app, 2), [d.stops[0], action]);
            }
            let new = Toast::new("Restored").with_duration(60.0);
            let new = if keep_close { new.dismissible() } else { new };
            d.app.world_mut().entity_mut(toast).insert(new);
            settle(&mut d.app);
            assert!(!alive(&d.app, action));
            close_modal(&mut d, modal);
            assert_eq!(
                focused(&d.app),
                Some(d.behind),
                "tab back: {tab_back}, keep close: {keep_close}"
            );
        }
    }
}

#[test]
fn a_modal_returns_where_the_toast_led_when_its_button_goes_with_the_focused_one() {
    let mut d = dialog(1);
    let opened = d.modal;
    close_modal(&mut d, opened);
    let (toast, action, close) = answerable(&mut d);
    focus_on(&mut d.app, d.behind);
    focus_on(&mut d.app, close);
    let (modal, _, stops) = open_modal(&mut d.app, d.root, 1);
    assert_eq!(tabs(&mut d.app, 2), [stops[0], action]);
    d.app
        .world_mut()
        .entity_mut(toast)
        .insert(Toast::new("Restored"));
    settle(&mut d.app);
    close_modal(&mut d, modal);
    assert_eq!(focused(&d.app), Some(d.behind));
}

#[test]
fn a_way_back_kept_from_before_a_modal_passes_a_removed_button_of_another_toast() {
    for despawn in [true, false] {
        let mut d = dialog(0);
        let opened = d.modal;
        close_modal(&mut d, opened);
        let (first, first_action, _) = answerable(&mut d);
        let (second, second_action, _) = answerable(&mut d);
        focus_on(&mut d.app, d.behind);
        focus_on(&mut d.app, second_action);
        // Leaves the first toast leading to the second one's button.
        let (lower, _, stops) = open_modal(&mut d.app, d.root, 1);
        focus_on(&mut d.app, stops[0]);
        focus_on(&mut d.app, first_action);
        close_modal(&mut d, lower);
        // Keeps that way while the first toast leads into a modal opened from it.
        let (upper, _, stops) = open_modal(&mut d.app, d.root, 1);
        focus_on(&mut d.app, stops[0]);
        focus_on(&mut d.app, first_action);
        if despawn {
            d.app.world_mut().entity_mut(second).despawn();
        } else {
            let new = Toast::new("Restored").with_duration(60.0);
            d.app.world_mut().entity_mut(second).insert(new);
        }
        settle(&mut d.app);
        assert!(!alive(&d.app, second_action));
        close_modal(&mut d, upper);
        focus_on(&mut d.app, first_action);
        activate(&mut d.app, first_action);
        settle(&mut d.app);
        assert!(!alive(&d.app, first));
        assert_eq!(focused(&d.app), Some(d.behind), "despawn: {despawn}");
    }
}

/// Two toasts, the first leading to the second one's action, the second one left leading to a
/// button behind.
fn toast_leading_to_another() -> (Dialog, (Entity, Entity), (Entity, Entity, Entity)) {
    let mut d = dialog(0);
    let opened = d.modal;
    close_modal(&mut d, opened);
    let (first, first_action, _) = answerable(&mut d);
    let second = answerable(&mut d);
    focus_on(&mut d.app, d.behind);
    focus_on(&mut d.app, second.1);
    let (modal, _, stops) = open_modal(&mut d.app, d.root, 1);
    focus_on(&mut d.app, stops[0]);
    focus_on(&mut d.app, first_action);
    close_modal(&mut d, modal);
    (d, (first, first_action), second)
}

#[test]
fn toasts_whose_ways_back_would_name_each_other_still_lead_behind_them() {
    for despawn in [false, true] {
        let (mut d, (first, first_action), (second, second_action, _)) = toast_leading_to_another();
        let (modal, _, stops) = open_modal(&mut d.app, d.root, 1);
        focus_on(&mut d.app, stops[0]);
        focus_on(&mut d.app, second_action);
        close_modal(&mut d, modal);
        if despawn {
            d.app.world_mut().entity_mut(second).despawn();
            settle(&mut d.app);
        }
        focus_on(&mut d.app, first_action);
        activate(&mut d.app, first_action);
        settle(&mut d.app);
        assert!(!alive(&d.app, first));
        if !despawn {
            assert_eq!(focused(&d.app), Some(second_action));
            activate(&mut d.app, second_action);
            settle(&mut d.app);
        }
        assert_eq!(focused(&d.app), Some(d.behind), "despawn: {despawn}");
    }
}

#[test]
fn a_toast_that_goes_in_a_modal_of_a_toast_leading_to_it_passes_on_its_way_back() {
    for despawn in [false, true] {
        let (mut d, (first, first_action), (second, _, second_close)) = toast_leading_to_another();
        let (modal, _, stops) = open_modal(&mut d.app, d.root, 1);
        focus_on(&mut d.app, stops[0]);
        focus_on(&mut d.app, first_action);
        focus_on(&mut d.app, stops[0]);
        focus_on(&mut d.app, second_close);
        if despawn {
            d.app.world_mut().entity_mut(second).despawn();
        } else {
            activate(&mut d.app, second_close);
        }
        settle(&mut d.app);
        assert!(!alive(&d.app, second));
        close_modal(&mut d, modal);
        focus_on(&mut d.app, first_action);
        activate(&mut d.app, first_action);
        settle(&mut d.app);
        assert!(!alive(&d.app, first));
        assert_eq!(focused(&d.app), Some(d.behind), "despawn: {despawn}");
    }
}

#[test]
fn ways_back_through_stacked_modals_of_two_toasts_do_not_name_each_other() {
    let mut d = dialog(0);
    let opened = d.modal;
    close_modal(&mut d, opened);
    let (first, first_action, _) = answerable(&mut d);
    let (second, second_action, _) = answerable(&mut d);
    focus_on(&mut d.app, d.behind);
    focus_on(&mut d.app, second_action);
    let (lower, _, stops) = open_modal(&mut d.app, d.root, 1);
    focus_on(&mut d.app, stops[0]);
    focus_on(&mut d.app, first_action);
    // Opened from the first toast while it still leads into the lower modal.
    let (upper, _, stops) = open_modal(&mut d.app, d.root, 1);
    focus_on(&mut d.app, stops[0]);
    focus_on(&mut d.app, second_action);
    close_modal(&mut d, upper);
    close_modal(&mut d, lower);
    for (toast, action) in [(first, first_action), (second, second_action)] {
        focus_on(&mut d.app, action);
        activate(&mut d.app, action);
        settle(&mut d.app);
        assert!(!alive(&d.app, toast));
        assert_eq!(focused(&d.app), Some(d.behind));
    }
}

#[test]
fn a_modal_opened_by_a_toast_action_returns_the_focus_to_where_the_toast_led() {
    let mut d = dialog(1);
    let opened = d.modal;
    close_modal(&mut d, opened);
    let (toast, action, _) = answerable(&mut d);
    let root = d.root;
    d.app.world_mut().entity_mut(toast).observe(
        move |_: On<ToastAction>, mut commands: Commands| {
            commands.spawn((Modal::new(Panel::new("Undone")), ChildOf(root)));
        },
    );
    focus_on(&mut d.app, d.behind);
    focus_on(&mut d.app, action);
    activate(&mut d.app, action);
    settle(&mut d.app);
    assert!(!alive(&d.app, toast));
    press_key_on(&mut d.app, KeyCode::Escape);
    settle(&mut d.app);
    assert_eq!(focused(&d.app), Some(d.behind));
}

#[test]
fn a_modal_closed_by_the_toast_action_returns_the_focus_to_the_opener() {
    for despawn in [false, true] {
        let mut d = dialog(1);
        let (toast, action, _) = answerable(&mut d);
        let modal = d.modal;
        d.app.world_mut().entity_mut(toast).observe(
            move |_: On<ToastAction>, mut commands: Commands| {
                if despawn {
                    commands.entity(modal).despawn();
                } else {
                    commands.entity(modal).insert(ModalState::Closed);
                }
            },
        );
        assert_eq!(tabs(&mut d.app, 2), [d.stops[0], action]);
        press_key_on(&mut d.app, KeyCode::Enter);
        settle(&mut d.app);
        assert!(!alive(&d.app, toast));
        assert_eq!(focused(&d.app), Some(d.behind), "despawn: {despawn}");
    }
}

#[test]
fn escape_on_a_toast_leaves_the_modal_open() {
    let mut d = dialog(1);
    let (_, action, _) = answerable(&mut d);
    focus_on(&mut d.app, action);
    press_key_on(&mut d.app, KeyCode::Escape);
    settle(&mut d.app);
    assert_eq!(
        d.app.world().get::<ModalState>(d.modal),
        Some(&ModalState::Open)
    );
    assert_eq!(focused(&d.app), Some(action));
}

#[test]
fn the_time_stops_while_the_focus_is_in_a_toast_beside_a_modal() {
    let mut d = dialog(1);
    let (toast, action, _) = answerable(&mut d);
    focus_on(&mut d.app, action);
    frames(&mut d.app, 250);
    assert!(alive(&d.app, toast), "gone with the focus in it");
    focus_on(&mut d.app, d.stops[0]);
    frames(&mut d.app, 250);
    assert!(!alive(&d.app, toast));
}

#[test]
fn a_toast_inside_a_modal_is_listed_once() {
    let mut d = dialog(0);
    let body = d.app.world().get::<PanelRefs>(d.panel).unwrap().body();
    let toast = Toast::new("In").with_action("Undo").with_duration(60.0);
    let inside = raise(&mut d.app, body, toast);
    let action = refs_of(&d.app, inside).action().unwrap();
    assert_eq!(tabs(&mut d.app, 2), [action, action]);
}

#[test]
fn closing_a_modal_returns_to_the_opener_also_when_the_stop_behind_the_toast_is_gone() {
    for despawn in [false, true] {
        let mut d = dialog(2);
        let (toast, action, _) = answerable(&mut d);
        focus_on(&mut d.app, d.stops[1]);
        focus_on(&mut d.app, action);
        d.app.world_mut().entity_mut(d.stops[1]).despawn();
        settle(&mut d.app);
        if despawn {
            d.app.world_mut().entity_mut(d.modal).despawn();
        } else {
            d.app
                .world_mut()
                .entity_mut(d.modal)
                .insert(ModalState::Closed);
        }
        settle(&mut d.app);
        activate(&mut d.app, action);
        settle(&mut d.app);
        assert!(!alive(&d.app, toast));
        assert_eq!(focused(&d.app), Some(d.behind), "despawn: {despawn}");
    }
}

#[test]
fn a_toast_action_that_drops_its_stop_and_closes_the_modal_returns_to_the_opener() {
    let mut d = dialog(2);
    let (toast, action, _) = answerable(&mut d);
    let (modal, stop) = (d.modal, d.stops[1]);
    d.app.world_mut().entity_mut(toast).observe(
        move |_: On<ToastAction>, mut commands: Commands| {
            commands.entity(stop).despawn();
            commands.entity(modal).insert(ModalState::Closed);
        },
    );
    focus_on(&mut d.app, stop);
    assert_eq!(tabs(&mut d.app, 1), [action]);
    press_key_on(&mut d.app, KeyCode::Enter);
    settle(&mut d.app);
    assert!(!alive(&d.app, toast));
    assert_eq!(focused(&d.app), Some(d.behind));
}
