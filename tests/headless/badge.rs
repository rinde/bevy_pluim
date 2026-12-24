//! `badge` tests.

use crate::helpers::{access_of, headless_app, settle, spawn_toolbar, toolbar_buttons};
use bevy::a11y::AccessibilityNode;
use bevy::prelude::*;
use bevy_pluim::badge::{Badge, BadgeTone};
use bevy_pluim::icon_button::{IconButton, IconButtonSize};
use bevy_pluim::select::Selection;
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS, Theme, ThemeMode};
use bevy_pluim::toolbar::{Toolbar, ToolbarButton, ToolbarStyle};

fn badge_under(app: &App, host: Entity) -> Option<(Entity, String)> {
    let children = app.world().entity(host).get::<Children>()?;
    children.iter().find_map(|c| {
        let e = app.world().entity(c);
        (e.get::<Name>().is_some_and(|n| n.as_str() == "Badge"))
            .then(|| (c, e.get::<Text>().map_or_default(|t| t.0.clone())))
    })
}

#[test]
fn a_badge_on_an_icon_button_appears_updates_and_disappears() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Trains", IconButtonSize::Regular),
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    assert_eq!(badge_under(&app, button), None);

    app.world_mut().entity_mut(button).insert(Badge::count(4));
    settle(&mut app);
    let (badge, text) = badge_under(&app, button).unwrap();
    assert_eq!(text, "4");
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    let world = app.world();
    assert_eq!(
        world.get::<BackgroundColor>(badge).unwrap().0,
        colors.pill_background
    );
    assert_eq!(world.get::<TextColor>(badge).unwrap().0, colors.pill_text);
    let node = world.get::<Node>(badge).unwrap();
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.height, Val::Rem(0.8));
    assert_eq!(node.min_width, Val::Rem(0.8));
    assert_eq!(world.get::<Pickable>(badge).unwrap(), &Pickable::IGNORE);

    app.world_mut()
        .entity_mut(button)
        .insert(Badge::count(12).with_tone(BadgeTone::Warning));
    settle(&mut app);
    let (same, text) = badge_under(&app, button).unwrap();
    assert_eq!((same, text.as_str()), (badge, "12"));
    assert_eq!(
        app.world().get::<BackgroundColor>(badge).unwrap().0,
        colors.warning_text
    );

    app.world_mut().entity_mut(button).insert(Badge::new(""));
    settle(&mut app);
    assert_eq!(badge_under(&app, button), None);

    app.world_mut().entity_mut(button).insert(Badge::count(1));
    settle(&mut app);
    assert!(badge_under(&app, button).is_some());
    app.world_mut().entity_mut(button).remove::<Badge>();
    settle(&mut app);
    assert_eq!(badge_under(&app, button), None);
}

#[test]
fn a_badge_on_a_toolbar_item_shows_on_its_button_and_follows_the_item() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(
        &mut app,
        ToolbarStyle::Underlined,
        Selection::builder().one(),
    );
    let buttons = toolbar_buttons(&app, toolbar);
    let item = app.world().get::<ToolbarButton>(buttons[1]).unwrap().item();
    assert_eq!(badge_under(&app, buttons[1]), None);

    app.world_mut().entity_mut(item).insert(Badge::count(6));
    settle(&mut app);
    assert_eq!(badge_under(&app, buttons[1]).unwrap().1, "6");
    assert_eq!(badge_under(&app, buttons[0]), None);

    app.world_mut().entity_mut(item).insert(Badge::count(7));
    settle(&mut app);
    assert_eq!(badge_under(&app, buttons[1]).unwrap().1, "7");

    app.world_mut().entity_mut(item).remove::<Badge>();
    settle(&mut app);
    assert_eq!(badge_under(&app, buttons[1]), None);
}

#[test]
fn a_badge_on_a_toolbar_item_describes_its_button_for_accessibility() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(
        &mut app,
        ToolbarStyle::Underlined,
        Selection::builder().one(),
    );
    let buttons = toolbar_buttons(&app, toolbar);
    let item = app.world().get::<ToolbarButton>(buttons[1]).unwrap().item();
    let description = |app: &App, button: Entity| {
        app.world()
            .get::<AccessibilityNode>(button)
            .and_then(|node| node.description().map(str::to_owned))
    };
    assert_eq!(description(&app, buttons[1]), None);

    app.world_mut().entity_mut(item).insert(Badge::count(6));
    settle(&mut app);
    assert_eq!(description(&app, buttons[1]).as_deref(), Some("6"));
    assert_eq!(description(&app, buttons[0]), None);
    let (badge, _) = badge_under(&app, buttons[1]).unwrap();
    assert!(app.world().get::<AccessibilityNode>(badge).is_none());

    app.world_mut().entity_mut(item).insert(Badge::count(7));
    settle(&mut app);
    assert_eq!(description(&app, buttons[1]).as_deref(), Some("7"));

    app.world_mut().entity_mut(item).remove::<Badge>();
    settle(&mut app);
    assert_eq!(description(&app, buttons[1]), None);
}

#[test]
fn replacing_a_badge_on_a_toolbar_item_updates_its_button_without_a_second_pill() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(
        &mut app,
        ToolbarStyle::Underlined,
        Selection::builder().one(),
    );
    let button = toolbar_buttons(&app, toolbar)[1];
    let item = app.world().get::<ToolbarButton>(button).unwrap().item();
    let description = |app: &App| {
        app.world()
            .get::<AccessibilityNode>(button)
            .and_then(|node| node.description().map(str::to_owned))
    };
    let pills = |app: &App| {
        app.world().get::<Children>(button).map_or(0, |children| {
            children
                .iter()
                .filter(|c| {
                    app.world()
                        .get::<Name>(*c)
                        .is_some_and(|n| n.as_str() == "Badge")
                })
                .count()
        })
    };
    let colors = DEFAULT_LIGHT_THEME_COLORS;

    app.world_mut().entity_mut(item).insert(Badge::count(6));
    settle(&mut app);
    let (pill, text) = badge_under(&app, button).unwrap();
    assert_eq!(text, "6");
    assert_eq!(
        app.world().get::<BackgroundColor>(pill).unwrap().0,
        colors.pill_background
    );

    app.world_mut()
        .entity_mut(item)
        .insert(Badge::new("9+").with_tone(BadgeTone::Warning));
    settle(&mut app);
    let (same, text) = badge_under(&app, button).unwrap();
    assert_eq!((same, text.as_str()), (pill, "9+"));
    assert_eq!(pills(&app), 1);
    assert_eq!(
        app.world().get::<BackgroundColor>(pill).unwrap().0,
        colors.warning_text
    );
    assert_eq!(description(&app).as_deref(), Some("9+"));

    app.world_mut().entity_mut(item).insert(Badge::new(""));
    settle(&mut app);
    assert_eq!(pills(&app), 0);
    assert_eq!(description(&app), None);

    app.world_mut().entity_mut(item).insert(Badge::count(2));
    settle(&mut app);
    assert_eq!(pills(&app), 1);
    assert_eq!(badge_under(&app, button).unwrap().1, "2");
    assert_eq!(description(&app).as_deref(), Some("2"));
}

#[test]
fn a_badge_follows_its_item_to_the_buttons_made_when_the_toolbar_style_changes() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(
        &mut app,
        ToolbarStyle::Underlined,
        Selection::builder().one(),
    );
    let old_button = toolbar_buttons(&app, toolbar)[1];
    let item = app.world().get::<ToolbarButton>(old_button).unwrap().item();
    app.world_mut().entity_mut(item).insert(Badge::count(5));
    settle(&mut app);
    assert_eq!(badge_under(&app, old_button).unwrap().1, "5");

    app.world_mut()
        .entity_mut(toolbar)
        .insert(Toolbar::new(ToolbarStyle::Filled));
    settle(&mut app);
    let buttons = toolbar_buttons(&app, toolbar);
    let new_button = buttons
        .into_iter()
        .find(|b| app.world().get::<ToolbarButton>(*b).unwrap().item() == item)
        .unwrap();
    assert_eq!(badge_under(&app, new_button).unwrap().1, "5");
    let description = app
        .world()
        .get::<AccessibilityNode>(new_button)
        .and_then(|node| node.description().map(str::to_owned));
    assert_eq!(description.as_deref(), Some("5"));
}

#[test]
fn a_theme_change_recolors_a_badge_that_did_not_change() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Trains", IconButtonSize::Regular),
            Badge::count(3),
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    settle(&mut app);
    let (badge, _) = badge_under(&app, button).unwrap();
    assert_eq!(
        app.world().get::<BackgroundColor>(badge).unwrap().0,
        DEFAULT_LIGHT_THEME_COLORS.pill_background
    );
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(ThemeMode::Dark);
    settle(&mut app);
    assert_eq!(
        app.world().get::<BackgroundColor>(badge).unwrap().0,
        DEFAULT_DARK_THEME_COLORS.pill_background
    );
}

#[test]
fn replacing_a_badge_updates_text_tone_and_host_description_and_empty_text_clears_them() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Trains", IconButtonSize::Regular),
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    let description = |app: &App| access_of(app, button).3;

    app.world_mut().entity_mut(button).insert(Badge::count(4));
    settle(&mut app);
    assert_eq!(description(&app).as_deref(), Some("4"));
    let (overlay, _) = badge_under(&app, button).unwrap();

    app.world_mut()
        .entity_mut(button)
        .insert(Badge::new("9+").with_tone(BadgeTone::Warning));
    settle(&mut app);
    assert_eq!(description(&app).as_deref(), Some("9+"));
    assert_eq!(badge_under(&app, button).unwrap().0, overlay);
    assert_eq!(
        app.world().get::<BackgroundColor>(overlay).unwrap().0,
        DEFAULT_LIGHT_THEME_COLORS.warning_text
    );

    app.world_mut().entity_mut(button).insert(Badge::new(""));
    settle(&mut app);
    assert_eq!(badge_under(&app, button), None);
    assert_eq!(description(&app), None);

    app.world_mut().entity_mut(button).insert(Badge::count(2));
    settle(&mut app);
    assert_eq!(badge_under(&app, button).unwrap().1, "2");
    assert_eq!(description(&app).as_deref(), Some("2"));
}

#[test]
fn a_badge_on_a_host_without_an_accessibility_node_describes_it_once_the_node_appears() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let host = app
        .world_mut()
        .spawn((Node::default(), Badge::count(5), ChildOf(root)))
        .id();
    settle(&mut app);
    assert!(app.world().get::<AccessibilityNode>(host).is_none());
    assert_eq!(badge_under(&app, host).unwrap().1, "5");

    app.world_mut()
        .entity_mut(host)
        .insert(AccessibilityNode::from(accesskit::Node::new(
            accesskit::Role::Button,
        )));
    settle(&mut app);
    assert_eq!(access_of(&app, host).3.as_deref(), Some("5"));

    app.world_mut().entity_mut(host).insert(Badge::new(""));
    settle(&mut app);
    assert_eq!(access_of(&app, host).3, None);
}

fn set_description(app: &mut App, host: Entity, text: &str) {
    app.world_mut()
        .get_mut::<AccessibilityNode>(host)
        .unwrap()
        .set_description(text);
}

fn spawn_hinted_button(app: &mut App, hint: &str) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Trains", IconButtonSize::Regular),
            ChildOf(root),
        ))
        .id();
    settle(app);
    set_description(app, button, hint);
    settle(app);
    button
}

#[test]
fn a_badge_adds_its_text_to_the_description_the_app_set_and_gives_it_back() {
    let mut app = headless_app();
    let button = spawn_hinted_button(&mut app, "From the app");
    let description = |app: &App| access_of(app, button).3;

    for without in [None, Some(Badge::new(""))] {
        app.world_mut().entity_mut(button).insert(Badge::count(4));
        settle(&mut app);
        assert_eq!(description(&app).as_deref(), Some("From the app, 4"));
        app.world_mut().entity_mut(button).insert(Badge::count(5));
        settle(&mut app);
        assert_eq!(description(&app).as_deref(), Some("From the app, 5"));

        match without {
            Some(empty) => app.world_mut().entity_mut(button).insert(empty),
            None => app.world_mut().entity_mut(button).remove::<Badge>(),
        };
        settle(&mut app);
        assert_eq!(description(&app).as_deref(), Some("From the app"));
    }
}

#[test]
fn a_description_the_app_sets_or_clears_under_a_badge_is_the_one_that_stays() {
    let mut app = headless_app();
    let button = spawn_hinted_button(&mut app, "From the app");
    let description = |app: &App| access_of(app, button).3;
    app.world_mut().entity_mut(button).insert(Badge::count(5));
    settle(&mut app);

    set_description(&mut app, button, "New hint");
    settle(&mut app);
    assert_eq!(description(&app).as_deref(), Some("New hint, 5"));

    app.world_mut()
        .get_mut::<AccessibilityNode>(button)
        .unwrap()
        .clear_description();
    settle(&mut app);
    assert_eq!(description(&app).as_deref(), Some("5"));

    app.world_mut()
        .entity_mut(button)
        .insert(AccessibilityNode::from(accesskit::Node::new(
            accesskit::Role::Button,
        )));
    settle(&mut app);
    assert_eq!(description(&app).as_deref(), Some("5"));

    set_description(&mut app, button, "Last hint");
    settle(&mut app);
    app.world_mut().entity_mut(button).remove::<Badge>();
    settle(&mut app);
    assert_eq!(description(&app).as_deref(), Some("Last hint"));
}

#[test]
fn a_description_the_app_sets_as_the_badge_goes_stays() {
    let mut app = headless_app();
    let button = spawn_hinted_button(&mut app, "From the app");
    for without in [None, Some(Badge::new(""))] {
        app.world_mut().entity_mut(button).insert(Badge::count(4));
        settle(&mut app);
        set_description(&mut app, button, "Same frame");
        match without {
            Some(empty) => app.world_mut().entity_mut(button).insert(empty),
            None => app.world_mut().entity_mut(button).remove::<Badge>(),
        };
        settle(&mut app);
        assert_eq!(access_of(&app, button).3.as_deref(), Some("Same frame"));
    }
}

#[test]
fn an_empty_description_adds_no_separator_to_a_badge() {
    let mut app = headless_app();
    let button = spawn_hinted_button(&mut app, "");
    app.world_mut().entity_mut(button).insert(Badge::count(4));
    settle(&mut app);
    assert_eq!(access_of(&app, button).3.as_deref(), Some("4"));
    app.world_mut().entity_mut(button).remove::<Badge>();
    settle(&mut app);
    assert_eq!(access_of(&app, button).3, None);
}

#[test]
fn an_idle_frame_writes_no_combined_description() {
    let mut app = headless_app();
    let button = spawn_hinted_button(&mut app, "From the app");
    app.world_mut().entity_mut(button).insert(Badge::count(4));
    settle(&mut app);
    let written = |app: &App| {
        app.world()
            .entity(button)
            .get_ref::<AccessibilityNode>()
            .unwrap()
            .last_changed()
    };
    let before = written(&app);
    settle(&mut app);
    assert_eq!(written(&app), before);
    assert_eq!(
        access_of(&app, button).3.as_deref(),
        Some("From the app, 4")
    );
}
