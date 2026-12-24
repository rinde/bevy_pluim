//! `focus` tests.

use crate::helpers::{headless_app, spawn_push_button};
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{ActiveDescendant, ListItem};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::theme::Theme;

fn has_focus_ring(app: &App, entity: Entity) -> bool {
    app.world().entity(entity).contains::<Outline>()
}

#[test]
fn the_focused_tab_stop_gets_a_focus_ring_and_an_unfocused_one_does_not() {
    let mut app = headless_app();
    let focused = spawn_push_button(&mut app);
    let other = app.world_mut().spawn(PushButton::from_label("Other")).id();
    app.update();
    app.world_mut()
        .insert_resource(InputFocus::from_entity(focused));
    app.world_mut().insert_resource(InputFocusVisible(true));
    app.update();
    app.update();

    let ring = app.world().entity(focused).get::<Outline>().unwrap();
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert_eq!(ring.color, colors.focus_ring);
    assert_eq!(ring.width, Val::Px(2.0));
    assert_eq!(ring.offset, Val::Px(1.0));
    assert!(!has_focus_ring(&app, other));

    app.world_mut().insert_resource(InputFocusVisible(false));
    app.update();
    app.update();
    assert!(!has_focus_ring(&app, focused));
    app.world_mut().insert_resource(InputFocusVisible(true));
    app.update();
    app.update();
    assert!(has_focus_ring(&app, focused));

    app.world_mut()
        .insert_resource(InputFocus::from_entity(other));
    app.update();
    app.update();
    assert!(!has_focus_ring(&app, focused));
    assert!(has_focus_ring(&app, other));
}

#[test]
fn the_focus_ring_keeps_an_outline_the_app_set_and_gives_it_back() {
    let mut app = headless_app();
    let own = Outline::new(Val::Px(5.0), Val::Px(3.0), Color::WHITE);
    let with_outline = spawn_push_button(&mut app);
    app.world_mut().entity_mut(with_outline).insert(own);
    let without = app.world_mut().spawn(PushButton::from_label("Other")).id();
    app.update();
    app.world_mut()
        .insert_resource(InputFocus::from_entity(with_outline));
    app.world_mut().insert_resource(InputFocusVisible(true));
    app.update();
    app.update();
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    let ring = app.world().entity(with_outline).get::<Outline>().unwrap();
    assert_eq!(ring.color, colors.focus_ring);

    app.world_mut()
        .insert_resource(InputFocus::from_entity(without));
    app.update();
    app.update();
    assert_eq!(
        app.world().entity(with_outline).get::<Outline>(),
        Some(&own)
    );
    assert!(has_focus_ring(&app, without));

    app.world_mut().insert_resource(InputFocusVisible(false));
    app.update();
    app.update();
    assert!(!has_focus_ring(&app, without));
    assert_eq!(
        app.world().entity(with_outline).get::<Outline>(),
        Some(&own)
    );
}

#[test]
fn the_focus_ring_keeps_an_outline_on_a_lists_active_row() {
    let mut app = headless_app();
    let own = Outline::new(Val::Px(5.0), Val::Px(3.0), Color::WHITE);
    let row = app.world_mut().spawn((Node::default(), ListItem, own)).id();
    let plain = app.world_mut().spawn((Node::default(), ListItem)).id();
    let list = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .entity_mut(list)
        .insert(ActiveDescendant(Some(row)));
    app.update();
    app.world_mut()
        .insert_resource(InputFocus::from_entity(list));
    app.world_mut().insert_resource(InputFocusVisible(true));
    app.update();
    app.update();
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert_eq!(
        app.world().entity(row).get::<Outline>().unwrap().color,
        colors.focus_ring
    );

    app.world_mut()
        .entity_mut(list)
        .insert(ActiveDescendant(Some(plain)));
    app.update();
    app.update();
    assert_eq!(app.world().entity(row).get::<Outline>(), Some(&own));
    assert!(has_focus_ring(&app, plain));

    app.world_mut().insert_resource(InputFocusVisible(false));
    app.update();
    app.update();
    assert!(!has_focus_ring(&app, plain));
    assert_eq!(app.world().entity(row).get::<Outline>(), Some(&own));
}

#[test]
fn a_tab_stop_is_reached_by_tab_only_while_it_is_enabled() {
    let mut app = headless_app();
    let button = spawn_push_button(&mut app);
    let index = |app: &App| app.world().get::<TabIndex>(button).map(|index| index.0);
    assert_eq!(index(&app), Some(0));
    app.world_mut()
        .entity_mut(button)
        .insert(InteractionDisabled);
    app.update();
    assert_eq!(index(&app), None);
    app.world_mut()
        .entity_mut(button)
        .remove::<InteractionDisabled>();
    app.update();
    assert_eq!(index(&app), Some(0));
}

#[test]
fn a_widget_under_a_display_none_grandparent_is_hidden_then_shown_again_and_follows_a_move() {
    let mut app = headless_app();
    let index = |app: &App, e: Entity| app.world().entity(e).get::<TabIndex>().unwrap().0;
    let hidden = |app: &App, e: Entity| {
        app.world()
            .entity(e)
            .get::<AccessibilityNode>()
            .unwrap()
            .is_hidden()
    };
    let set_display = |app: &mut App, e: Entity, display: Display| {
        app.world_mut()
            .entity_mut(e)
            .get_mut::<Node>()
            .unwrap()
            .display = display;
        app.update();
        app.update();
    };

    let outer = app.world_mut().spawn(Node::default()).id();
    let inner = app
        .world_mut()
        .spawn((Node::default(), ChildOf(outer)))
        .id();
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("deep"), ChildOf(inner)))
        .id();
    let other = app.world_mut().spawn(Node::default()).id();
    app.update();
    app.update();
    assert_eq!(index(&app, button), 0);
    assert!(!hidden(&app, button));

    set_display(&mut app, outer, Display::None);
    assert_eq!(index(&app, button), -1);
    assert!(hidden(&app, button));

    set_display(&mut app, outer, Display::Flex);
    assert_eq!(index(&app, button), 0);
    assert!(!hidden(&app, button));

    set_display(&mut app, other, Display::None);
    app.world_mut().entity_mut(inner).insert(ChildOf(other));
    app.update();
    app.update();
    assert_eq!(index(&app, button), -1);
    assert!(hidden(&app, button));
    app.world_mut().entity_mut(inner).insert(ChildOf(outer));
    app.update();
    app.update();
    assert_eq!(index(&app, button), 0);
    assert!(!hidden(&app, button));
}

#[test]
fn overlapping_display_flips_and_a_reparent_in_one_frame_reach_every_consumer_of_a_deep_tree() {
    let mut app = headless_app();
    let index = |app: &App, e: Entity| app.world().entity(e).get::<TabIndex>().unwrap().0;
    let hidden = |app: &App, e: Entity| {
        app.world()
            .entity(e)
            .get::<AccessibilityNode>()
            .unwrap()
            .is_hidden()
    };
    let display = |app: &mut App, e: Entity, display: Display| {
        app.world_mut()
            .entity_mut(e)
            .get_mut::<Node>()
            .unwrap()
            .display = display;
    };

    let mut chain = Vec::new();
    let mut parent = app.world_mut().spawn(Node::default()).id();
    for _ in 0..20 {
        chain.push(parent);
        parent = app
            .world_mut()
            .spawn((Node::default(), ChildOf(parent)))
            .id();
    }
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("deep"), ChildOf(parent)))
        .id();
    let spare = app.world_mut().spawn(Node::default()).id();
    app.update();
    app.update();
    assert_eq!(index(&app, button), 0);

    display(&mut app, chain[2], Display::None);
    display(&mut app, chain[10], Display::None);
    app.update();
    app.update();
    assert_eq!(index(&app, button), -1);
    assert!(hidden(&app, button));

    display(&mut app, chain[2], Display::Flex);
    app.update();
    app.update();
    assert_eq!(index(&app, button), -1);
    assert!(hidden(&app, button));

    display(&mut app, chain[10], Display::Flex);
    app.world_mut().entity_mut(chain[0]).insert(ChildOf(spare));
    app.update();
    app.update();
    assert_eq!(index(&app, button), 0);
    assert!(!hidden(&app, button));

    display(&mut app, spare, Display::None);
    app.update();
    app.update();
    assert_eq!(index(&app, button), -1);
    app.world_mut().entity_mut(spare).despawn();
    app.update();
    app.update();
    assert!(app.world().get_entity(button).is_err());
}
