//! `toast` tests.

use crate::helpers::{access_of, count_toasts, headless_app, headless_app_with, settle};
use accesskit::{Live, Role};
use bevy::a11y::AccessibilityNode;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_pluim::card::Card;
use bevy_pluim::icon::{Icon, IconColor};
use bevy_pluim::theme::{Theme, ThemeMode};
use bevy_pluim::toast::{Toast, ToastLimit, ToastRefs, ToastTone};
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
    assert_eq!(message(&app, toast), "After");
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
