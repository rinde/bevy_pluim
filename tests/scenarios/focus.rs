//! Scenario tests of keyboard focus and arrow keys.

use bevy::a11y::AccessibilityNode;
use bevy::input::ButtonState;
use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Activate;
use bevy_pluim::filter_chips::{Chip, FilterChips};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::segmented_control::SegmentedControl;
use bevy_pluim::select::{Item, ItemOf, ItemValues, Selection, SelectionValue};
use bevy_pluim::tab_bar::TabBar;
use bevy_stagecraft::{Check, Scenario, Step, Target, WidgetRole};

use crate::common::spawn_camera_and_root;
use crate::widgets_check::WidgetsCheck;
use crate::{
    change, composite_app, directional_navigation_app, directional_navigation_screen, focus_of,
    focus_on, item_buttons, items_of, named, play, press, selected_texts, send_key, settle,
    tab_stops,
};

fn tab_to(taps: usize, disable_other: bool, expected: &str) -> Scenario {
    let button = |label: &str| Target::role(WidgetRole::Button, label);
    let mut steps = vec![Step::wait(2)];
    steps.extend((0..taps).map(|_| Step::tap(KeyCode::Tab)));
    steps.push(Step::check(Check::app(WidgetsCheck::Focused {
        of: button(expected),
    })));
    Scenario::new("Tab moves the focus through the buttons in spawn order")
        .setup(move |world| {
            let root = spawn_camera_and_root(world);
            world.entity_mut(root).with_children(|root| {
                root.spawn(PushButton::from_label("Add"));
                let mut other = root.spawn(PushButton::from_label("Other"));
                if disable_other {
                    other.insert(InteractionDisabled);
                }
                root.spawn(PushButton::from_label("Last"));
            });
        })
        .steps(steps)
}

#[test]
fn tab_focuses_the_first_button_then_the_next_in_spawn_order() {
    for (taps, expected) in [(1, "Add"), (2, "Other"), (3, "Last"), (4, "Add")] {
        let report = play(&tab_to(taps, false, expected));
        assert!(report.passed(), "{taps} taps: {:#?}", report.failures());
    }
}

#[test]
fn tab_skips_a_disabled_button() {
    let report = play(&tab_to(2, true, "Last"));
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn a_scenario_expecting_the_wrong_focus_fails() {
    let report = play(&tab_to(2, false, "Last"));
    assert!(!report.passed());
}

#[test]
fn tab_skips_a_tab_bar_in_a_hidden_stack_panel() {
    let button = |label: &str| Target::role(WidgetRole::Button, label);
    let scenario = Scenario::new("Tab skips a tab bar in a hidden panel")
        .setup(|world| {
            let root = spawn_camera_and_root(world);
            world.entity_mut(root).with_children(|root| {
                root.spawn(PushButton::from_label("Before"));
                root.spawn(Node {
                    display: Display::None,
                    ..default()
                })
                .with_children(|panel| {
                    panel.spawn((
                        TabBar,
                        Selection::builder()
                            .one()
                            .build_with_items(["A", "B"].map(Item::new)),
                    ));
                });
                root.spawn(PushButton::from_label("After"));
            });
        })
        .steps([
            Step::wait(2),
            Step::tap(KeyCode::Tab),
            focused(button("Before")),
            Step::tap(KeyCode::Tab),
            focused(button("After")),
        ]);
    let report = play(&scenario);
    assert!(report.passed(), "{:#?}", report.failures());
}

fn nav_row(label: &str) -> Target {
    Target::within(
        Target::name("nav list"),
        Target::role(WidgetRole::ListItem, label),
    )
}

fn increase_button() -> Target {
    Target::within(Target::name("nav stepper"), Target::name("Increase"))
}

fn focused(of: Target) -> Step {
    Step::check(Check::app(WidgetsCheck::Focused { of }))
}

#[test]
fn an_arrow_key_moves_the_focus_between_buttons_and_the_ring_follows() {
    let button = |label: &str| Target::role(WidgetRole::Button, label);
    let scenario = Scenario::new("an arrow key moves the focus between buttons")
        .setup(directional_navigation_screen)
        .steps([
            Step::wait(2),
            Step::tap(KeyCode::Tab),
            focused(button("Left")),
            Step::tap(KeyCode::ArrowRight),
            focused(button("Right")),
            Step::wait(1),
            Step::check(Check::component::<Outline>(button("Right"), ".width").eq(px(2))),
            Step::tap(KeyCode::ArrowLeft),
            focused(button("Left")),
        ]);
    let report = scenario.run_in(&mut directional_navigation_app());
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn a_focused_list_keeps_the_arrow_keys_from_directional_navigation() {
    let list = || Target::name("nav list");
    let scenario = Scenario::new("a focused list keeps the arrow keys")
        .setup(directional_navigation_screen)
        .steps([
            Step::wait(2),
            Step::tap(KeyCode::Tab),
            Step::tap(KeyCode::Tab),
            Step::tap(KeyCode::Tab),
            focused(list()),
            Step::tap(KeyCode::ArrowDown),
            focused(list()),
            Step::check(Check::app(WidgetsCheck::Active {
                of: list(),
                is: nav_row("B"),
            })),
            Step::tap(KeyCode::ArrowUp),
            Step::tap(KeyCode::ArrowUp),
            focused(list()),
            Step::check(Check::app(WidgetsCheck::Active {
                of: list(),
                is: nav_row("C"),
            })),
        ]);
    let report = scenario.run_in(&mut directional_navigation_app());
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn a_focused_stepper_button_keeps_the_arrow_keys_from_directional_navigation() {
    let scenario = Scenario::new("a focused stepper button keeps the arrow keys")
        .setup(directional_navigation_screen)
        .steps([
            Step::wait(2),
            Step::tap(KeyCode::Tab),
            Step::tap(KeyCode::Tab),
            Step::tap(KeyCode::Tab),
            Step::tap(KeyCode::Tab),
            Step::tap(KeyCode::Tab),
            focused(increase_button()),
            Step::tap(KeyCode::ArrowUp),
            Step::check(Check::shows("11")),
            focused(increase_button()),
            Step::tap(KeyCode::ArrowDown),
            Step::tap(KeyCode::ArrowDown),
            Step::check(Check::shows("9")),
            focused(increase_button()),
        ]);
    let report = scenario.run_in(&mut directional_navigation_app());
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn each_composite_widget_is_one_tab_stop_at_its_selected_item_or_its_first_tool() {
    let mut app = composite_app();
    for (name, selected_at) in [("seg", 0), ("chips", 0), ("gallery", 0), ("bar", 0)] {
        let owner = named(&mut app, name);
        let buttons = item_buttons(&app, owner);
        assert_eq!(buttons.len(), 3, "{name}");
        assert_eq!(tab_stops(&app, owner), vec![buttons[selected_at]], "{name}");
    }
    let seg = named(&mut app, "seg");
    let buttons = item_buttons(&app, seg);
    press_on(&mut app, buttons[2]);
    assert_eq!(tab_stops(&app, seg), vec![buttons[2]]);
}

fn press_on(app: &mut App, entity: Entity) {
    focus_on(app, entity);
    app.world_mut().trigger(Activate { entity });
    settle(app);
}

#[test]
fn the_arrows_of_a_group_with_several_selected_items_move_the_focus_only() {
    let mut app = directional_navigation_app();
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("multi"),
            FilterChips,
            Selection::builder()
                .zero_or_more()
                .build_with_items(["X", "Y", "Z"].map(|label| Item {
                    data: Chip::new(label),
                })),
        ));
    });
    settle(&mut app);
    let multi = named(&mut app, "multi");
    let buttons = item_buttons(&app, multi);
    focus_on(&mut app, buttons[0]);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(focus_of(&app), Some(buttons[1]));
    press(&mut app, KeyCode::ArrowLeft);
    press(&mut app, KeyCode::ArrowLeft);
    assert_eq!(focus_of(&app), Some(buttons[2]));
    assert!(selected_texts(&app, multi).is_empty(), "no pick by moving");
    press(&mut app, KeyCode::Space);
    assert_eq!(selected_texts(&app, multi), ["Z"], "Space still toggles");
}

#[test]
fn a_held_arrow_never_leaves_a_composite_widget_but_a_toolbars_up_and_down_reach_the_app() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let bar = named(&mut app, "bar");
    let between = named(&mut app, "Between");
    let after = named(&mut app, "After");
    let seg_buttons = item_buttons(&app, seg);
    let bar_buttons = item_buttons(&app, bar);

    focus_on(&mut app, seg_buttons[2]);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Pressed, false);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Pressed, true);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Pressed, true);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Released, false);
    assert!(seg_buttons.contains(&focus_of(&app).unwrap()));
    assert_ne!(focus_of(&app), Some(between));

    focus_on(&mut app, bar_buttons[2]);
    for key in [
        KeyCode::ArrowRight,
        KeyCode::ArrowLeft,
        KeyCode::Home,
        KeyCode::End,
    ] {
        send_key(&mut app, key, ButtonState::Pressed, false);
        send_key(&mut app, key, ButtonState::Pressed, true);
        send_key(&mut app, key, ButtonState::Released, false);
        assert!(bar_buttons.contains(&focus_of(&app).unwrap()), "{key:?}");
    }
    assert_eq!(selected_texts(&app, bar), ["Select"]);

    focus_on(&mut app, bar_buttons[2]);
    press(&mut app, KeyCode::ArrowDown);
    assert_eq!(focus_of(&app), Some(after));
    press(&mut app, KeyCode::ArrowUp);
    assert!(bar_buttons.contains(&focus_of(&app).unwrap()));
}

#[test]
fn disabled_and_hidden_items_are_skipped_and_a_group_without_an_eligible_item_has_no_stop() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let [a, b, c] = item_buttons(&app, seg).try_into().unwrap();
    app.world_mut().entity_mut(b).insert(InteractionDisabled);
    settle(&mut app);
    assert_eq!(tab_stops(&app, seg), vec![a]);
    focus_on(&mut app, a);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(focus_of(&app), Some(c), "the disabled segment is skipped");
    press(&mut app, KeyCode::ArrowLeft);
    assert_eq!(focus_of(&app), Some(a));

    app.world_mut().entity_mut(a).insert(InteractionDisabled);
    settle(&mut app);
    assert_eq!(
        tab_stops(&app, seg),
        vec![c],
        "A went, so the stop moved on"
    );
    app.world_mut().entity_mut(c).insert(InteractionDisabled);
    settle(&mut app);
    assert!(tab_stops(&app, seg).is_empty(), "nothing eligible, no stop");

    let bar = named(&mut app, "bar");
    assert_eq!(tab_stops(&app, bar).len(), 1);
    app.world_mut()
        .entity_mut(bar)
        .get_mut::<Node>()
        .unwrap()
        .display = Display::None;
    settle(&mut app);
    assert!(
        tab_stops(&app, bar).is_empty(),
        "a hidden toolbar has no stop"
    );
    app.world_mut()
        .entity_mut(bar)
        .get_mut::<Node>()
        .unwrap()
        .display = Display::Flex;
    settle(&mut app);
    assert_eq!(
        tab_stops(&app, bar).len(),
        1,
        "and has one again when shown"
    );
}

#[test]
fn an_empty_composite_widget_contributes_no_stop_and_one_with_items_added_later_does() {
    let mut app = directional_navigation_app();
    let root = spawn_camera_and_root(app.world_mut());
    let items = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(Vec::<Item<String>>::new()),
        )
        .id();
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("empty"),
            SegmentedControl,
            Selection::reference(items),
        ));
    });
    settle(&mut app);
    let empty = named(&mut app, "empty");
    assert!(item_buttons(&app, empty).is_empty());
    assert!(tab_stops(&app, empty).is_empty());

    app.world_mut().spawn((Item::new("A"), ItemOf(items)));
    app.world_mut().spawn((Item::new("B"), ItemOf(items)));
    settle(&mut app);
    let buttons = item_buttons(&app, empty);
    assert_eq!(buttons.len(), 2);
    assert_eq!(tab_stops(&app, empty), vec![buttons[0]]);
}

#[test]
fn focus_on_a_removed_item_moves_to_the_next_then_the_previous_and_is_cleared_when_none_is_left() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let items = items_of(&app, seg);
    let buttons = item_buttons(&app, seg);
    focus_on(&mut app, buttons[1]);
    app.world_mut().entity_mut(items[1]).despawn();
    settle(&mut app);
    let after_first = item_buttons(&app, seg);
    assert_eq!(after_first.len(), 2);
    assert_eq!(
        focus_of(&app),
        Some(after_first[1]),
        "the next one takes the focus"
    );
    assert_eq!(tab_stops(&app, seg), vec![after_first[1]]);

    app.world_mut().entity_mut(items[2]).despawn();
    settle(&mut app);
    let after_second = item_buttons(&app, seg);
    assert_eq!(after_second.len(), 1);
    assert_eq!(focus_of(&app), Some(after_second[0]));

    app.world_mut()
        .entity_mut(after_second[0])
        .insert(InteractionDisabled);
    settle(&mut app);
    assert_eq!(focus_of(&app), None);
    assert!(tab_stops(&app, seg).is_empty());
}

#[test]
fn removing_an_item_or_changing_a_selection_does_not_take_the_focus_from_another_widget() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let between = named(&mut app, "Between");
    let items = items_of(&app, seg);
    let buttons = item_buttons(&app, seg);
    focus_on(&mut app, buttons[1]);
    focus_on(&mut app, between);

    app.world_mut().entity_mut(items[1]).despawn();
    settle(&mut app);
    assert_eq!(focus_of(&app), Some(between));

    let remaining = item_buttons(&app, seg);
    app.world_mut()
        .entity_mut(seg)
        .insert(Selection::Value(SelectionValue::One(items[2])));
    settle(&mut app);
    assert_eq!(focus_of(&app), Some(between));
    assert_eq!(
        tab_stops(&app, seg),
        vec![remaining[1]],
        "the stop follows the selection"
    );
}

#[test]
fn shared_selections_keep_one_stop_per_control_at_the_shared_selected_item() {
    let mut app = directional_navigation_app();
    let root = spawn_camera_and_root(app.world_mut());
    let shared = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["Dark", "Light"].map(Item::new)),
        )
        .id();
    app.world_mut().entity_mut(root).with_children(|root| {
        for name in ["one", "two"] {
            root.spawn((
                Name::new(name),
                SegmentedControl,
                Selection::reference(shared),
            ));
        }
    });
    settle(&mut app);
    let one = named(&mut app, "one");
    let two = named(&mut app, "two");
    let one_buttons = item_buttons(&app, one);
    let two_buttons = item_buttons(&app, two);
    assert_eq!(tab_stops(&app, one), vec![one_buttons[0]]);
    assert_eq!(tab_stops(&app, two), vec![two_buttons[0]]);

    focus_on(&mut app, one_buttons[0]);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(selected_texts(&app, shared), ["Light"]);
    assert_eq!(tab_stops(&app, one), vec![one_buttons[1]]);
    assert_eq!(
        tab_stops(&app, two),
        vec![two_buttons[1]],
        "the other control follows"
    );
    assert_eq!(focus_of(&app), Some(one_buttons[1]));
}

fn plant_sentinel(app: &mut App, owner: Entity) -> Vec<Entity> {
    let buttons = item_buttons(app, owner);
    for button in &buttons {
        app.world_mut().entity_mut(*button).insert(TabIndex(7));
    }
    buttons
}

fn is_untouched(app: &App, buttons: &[Entity]) -> bool {
    buttons
        .iter()
        .all(|button| app.world().get::<TabIndex>(*button) == Some(&TabIndex(7)))
}

#[test]
fn a_selection_or_focus_change_looks_only_at_the_groups_it_concerns() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let chips = named(&mut app, "chips");
    let bar = named(&mut app, "bar");
    let seg_buttons = item_buttons(&app, seg);
    let chips_planted = plant_sentinel(&mut app, chips);
    let bar_planted = plant_sentinel(&mut app, bar);

    let [_, b, _] = items_of(&app, seg);
    change(&mut app, seg, move |s| s.set_selection([b]));
    settle(&mut app);
    assert_eq!(tab_stops(&app, seg), vec![seg_buttons[1]]);
    assert!(is_untouched(&app, &chips_planted));
    assert!(is_untouched(&app, &bar_planted));

    focus_on(&mut app, seg_buttons[2]);
    assert_eq!(tab_stops(&app, seg), vec![seg_buttons[2]]);
    assert!(is_untouched(&app, &chips_planted));
    assert!(is_untouched(&app, &bar_planted));
    focus_on(&mut app, chips_planted[1]);
    assert_eq!(
        tab_stops(&app, chips),
        vec![chips_planted[1]],
        "the group that got the focus follows it"
    );
    assert!(is_untouched(&app, &bar_planted));
    focus_on(&mut app, seg_buttons[0]);
    assert_eq!(tab_stops(&app, seg), vec![seg_buttons[0]]);
    assert_eq!(
        tab_stops(&app, chips),
        vec![chips_planted[0]],
        "the group that lost the focus goes back to its entry item"
    );
    assert!(is_untouched(&app, &bar_planted));
}

#[test]
fn a_shared_selection_change_looks_at_every_group_that_reads_it_and_no_other() {
    let mut app = directional_navigation_app();
    let root = spawn_camera_and_root(app.world_mut());
    let shared = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["Dark", "Light"].map(Item::new)),
        )
        .id();
    app.world_mut().entity_mut(root).with_children(|root| {
        for name in ["one", "two"] {
            root.spawn((
                Name::new(name),
                SegmentedControl,
                Selection::reference(shared),
            ));
        }
        root.spawn((
            Name::new("other"),
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["X", "Y"].map(Item::new)),
        ));
    });
    settle(&mut app);
    let one = named(&mut app, "one");
    let two = named(&mut app, "two");
    let other = named(&mut app, "other");
    let one_planted = plant_sentinel(&mut app, one);
    let two_planted = plant_sentinel(&mut app, two);
    let other_planted = plant_sentinel(&mut app, other);

    let [_, light] = items_of_two(&app, shared);
    change(&mut app, shared, move |s| s.set_selection([light]));
    settle(&mut app);
    assert_eq!(tab_stops(&app, one), vec![one_planted[1]]);
    assert_eq!(tab_stops(&app, two), vec![two_planted[1]]);
    assert!(is_untouched(&app, &other_planted));
}

#[test]
fn an_arrow_that_lands_on_the_selected_item_keeps_it_selected() {
    // A toggle would clear a `ZeroOrOne` selection, so the wrap must land on the picked item.
    let mut app = directional_navigation_app();
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("one"),
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["A", "B", "C"].map(Item::new)),
        ));
        root.spawn((
            Name::new("optional"),
            FilterChips,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["X", "Y"].map(|label| Item {
                    data: Chip::new(label),
                })),
        ));
        root.spawn((
            Name::new("single"),
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["Only"].map(Item::new)),
        ));
    });
    settle(&mut app);
    let one = named(&mut app, "one");
    let optional = named(&mut app, "optional");
    let single = named(&mut app, "single");

    let one_buttons = item_buttons(&app, one);
    for button in &one_buttons[1..] {
        app.world_mut()
            .entity_mut(*button)
            .insert(InteractionDisabled);
    }
    settle(&mut app);
    focus_on(&mut app, one_buttons[0]);
    for key in [
        KeyCode::ArrowRight,
        KeyCode::ArrowLeft,
        KeyCode::Home,
        KeyCode::End,
    ] {
        press(&mut app, key);
        assert_eq!(selected_texts(&app, one), ["A"], "{key:?}");
        assert_eq!(focus_of(&app), Some(one_buttons[0]), "{key:?}");
    }

    let chips = item_buttons(&app, optional);
    let items = items_of_two(&app, optional);
    app.world_mut()
        .entity_mut(optional)
        .insert(Selection::Value(SelectionValue::ZeroOrOne(Some(items[0]))));
    app.world_mut()
        .entity_mut(chips[1])
        .insert(InteractionDisabled);
    settle(&mut app);
    focus_on(&mut app, chips[0]);
    for key in [KeyCode::ArrowRight, KeyCode::ArrowLeft, KeyCode::End] {
        press(&mut app, key);
        assert_eq!(selected_texts(&app, optional), ["X"], "{key:?}");
    }

    let only = item_buttons(&app, single);
    focus_on(&mut app, only[0]);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(selected_texts(&app, single), ["Only"]);
    assert_eq!(focus_of(&app), Some(only[0]));
}

fn items_of_two(app: &App, selection: Entity) -> [Entity; 2] {
    let items: Vec<Entity> = app
        .world()
        .get::<ItemValues>(selection)
        .unwrap()
        .iter()
        .collect();
    items.try_into().unwrap()
}

fn labels_of(app: &App, buttons: &[Entity]) -> Vec<String> {
    buttons
        .iter()
        .map(|button| {
            app.world()
                .get::<AccessibilityNode>(*button)
                .and_then(|node| node.label().map(str::to_owned))
                .unwrap_or_default()
        })
        .collect()
}

#[test]
fn after_a_reorder_the_one_stop_stays_valid_and_the_arrows_follow_the_new_order() {
    let mut app = composite_app();
    for (name, expected_after) in [
        ("seg", ["C", "A", "B"]),
        ("chips", ["Z", "X", "Y"]),
        ("bar", ["Bulldoze", "Select", "Build"]),
    ] {
        let owner = named(&mut app, name);
        let before = item_buttons(&app, owner);
        let last_item = items_of(&app, owner)[2];
        app.world_mut()
            .entity_mut(owner)
            .insert_related::<ItemOf>(0, &[last_item]);
        settle(&mut app);

        let buttons = item_buttons(&app, owner);
        assert_eq!(buttons.len(), 3, "{name}");
        let labels = labels_of(&app, &buttons);
        let trimmed: Vec<&str> = labels.iter().map(|l| l.trim()).collect();
        assert_eq!(
            trimmed, expected_after,
            "{name}: the buttons follow the items"
        );
        assert_eq!(tab_stops(&app, owner).len(), 1, "{name}: one stop");

        focus_on(&mut app, buttons[0]);
        press(&mut app, KeyCode::ArrowRight);
        assert_eq!(focus_of(&app), Some(buttons[1]), "{name}: right");
        press(&mut app, KeyCode::End);
        assert_eq!(focus_of(&app), Some(buttons[2]), "{name}: End");
        press(&mut app, KeyCode::ArrowRight);
        assert_eq!(focus_of(&app), Some(buttons[0]), "{name}: wrap");
        press(&mut app, KeyCode::ArrowLeft);
        assert_eq!(focus_of(&app), Some(buttons[2]), "{name}: left wraps back");
        press(&mut app, KeyCode::Home);
        assert_eq!(focus_of(&app), Some(buttons[0]), "{name}: Home");
        assert_eq!(tab_stops(&app, owner).len(), 1, "{name}: still one stop");
        let _ = before;
    }
}

#[test]
fn a_focus_cleared_elsewhere_in_the_frame_an_item_goes_is_not_put_back() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let items = items_of(&app, seg);
    let buttons = item_buttons(&app, seg);
    focus_on(&mut app, buttons[1]);

    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .clear();
    app.world_mut().entity_mut(items[1]).despawn();
    settle(&mut app);

    assert_eq!(focus_of(&app), None, "nobody asked for the focus back");
    assert_eq!(
        tab_stops(&app, seg).len(),
        1,
        "the control still has its stop"
    );
}

#[test]
fn keys_pressed_with_the_focus_outside_a_composite_widget_are_not_taken_by_it() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let between = named(&mut app, "Between");
    focus_on(&mut app, between);
    for key in [
        KeyCode::Home,
        KeyCode::End,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
    ] {
        press(&mut app, key);
    }
    assert_eq!(selected_texts(&app, seg), ["A"], "no segment was picked");
}
