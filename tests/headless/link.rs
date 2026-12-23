//! `link` tests.

use crate::helpers::{
    accessibility_changed_at, accessibility_node_of, accessible_label, background, headless_app,
    hover_and_toggle_theme, pointer_location, press, reset_accessibility_node, text_of,
    toggle_theme,
};
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerOver, PointerPress};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Button;
use bevy_pluim::icon_button::ToggleState;
use bevy_pluim::link::Link;
use bevy_pluim::push_button::PushButton;
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS, Theme, ThemeMode};

#[test]
fn a_press_on_a_link_restyles_it() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let link = app
        .world_mut()
        .spawn((Link::new("link"), ChildOf(root)))
        .id();
    app.update();
    app.update();

    let before = *app.world().entity(link).get::<BackgroundColor>().unwrap();
    app.world_mut().trigger(PointerPress {
        entity: link,
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        count: 1,
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.update();

    let after = *app.world().entity(link).get::<BackgroundColor>().unwrap();
    let expected = app
        .world()
        .get_resource::<Theme>()
        .unwrap()
        .colors()
        .background_secondary;
    assert_ne!(before.0, expected);
    assert_eq!(after.0, expected);
}

fn spawn_link(app: &mut App, disabled: bool) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let link = app
        .world_mut()
        .spawn((Link::new("link"), ChildOf(root)))
        .id();
    if disabled {
        app.world_mut().entity_mut(link).insert(InteractionDisabled);
    }
    app.update();
    app.update();
    link
}

fn link_text_color(app: &App, link: Entity) -> Color {
    let text = app.world().entity(link).get::<Children>().unwrap()[0];
    app.world().entity(text).get::<TextColor>().unwrap().0
}

#[test]
fn changing_the_theme_under_a_hovered_link_keeps_it_hovered() {
    let mut app = headless_app();
    let link = spawn_link(&mut app, false);

    hover_and_toggle_theme(&mut app, link);

    let dark = DEFAULT_DARK_THEME_COLORS;
    assert_eq!(background(&app, link), dark.background_secondary);
    assert_eq!(link_text_color(&app, link), dark.link);
}

#[test]
fn changing_the_theme_under_a_pressed_link_keeps_it_pressed() {
    let mut app = headless_app();
    let link = spawn_link(&mut app, false);
    press(&mut app, link);

    hover_and_toggle_theme(&mut app, link);

    let dark = DEFAULT_DARK_THEME_COLORS;
    assert_eq!(background(&app, link), dark.background_secondary);
    assert_eq!(link_text_color(&app, link), dark.link_selected);
}

#[test]
fn changing_the_theme_under_a_link_the_pointer_is_not_on_leaves_it_at_rest() {
    let mut app = headless_app();
    let link = spawn_link(&mut app, false);

    toggle_theme(&mut app);
    app.update();

    let dark = DEFAULT_DARK_THEME_COLORS;
    assert_eq!(background(&app, link), dark.background_primary);
    assert_eq!(link_text_color(&app, link), dark.link);
}

#[test]
fn a_disabled_link_the_pointer_is_on_stays_at_rest_in_a_new_theme() {
    let mut app = headless_app();
    let link = spawn_link(&mut app, true);

    hover_and_toggle_theme(&mut app, link);

    let dark = DEFAULT_DARK_THEME_COLORS;
    assert_eq!(background(&app, link), dark.background_primary);
    assert_eq!(link_text_color(&app, link), dark.text_primary);
}

fn link_label_color(app: &App, link: Entity) -> Color {
    let children = app.world().entity(link).get::<Children>().unwrap();
    children
        .iter()
        .find_map(|child| {
            let entity = app.world().entity(child);
            (entity.contains::<Text>() && entity.get::<Text>().unwrap().0 == "link")
                .then(|| entity.get::<TextColor>().unwrap().0)
        })
        .unwrap()
}

#[test]
fn a_link_with_an_app_child_before_its_text_still_themes_hovers_and_disables() {
    let mut app = headless_app();
    let link = spawn_link(&mut app, false);
    let extra = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .entity_mut(link)
        .insert_children(0, &[extra]);
    app.update();
    assert_eq!(
        app.world().entity(link).get::<Children>().unwrap()[0],
        extra
    );

    app.world_mut().trigger(PointerOver {
        entity: link,
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.update();
    assert_eq!(
        background(&app, link),
        DEFAULT_LIGHT_THEME_COLORS.background_secondary
    );

    app.world_mut().trigger(PointerPress {
        entity: link,
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        count: 1,
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.update();
    assert_eq!(
        link_label_color(&app, link),
        DEFAULT_LIGHT_THEME_COLORS.link_selected
    );

    app.world_mut().entity_mut(link).insert(InteractionDisabled);
    app.update();
    assert_eq!(
        link_label_color(&app, link),
        DEFAULT_LIGHT_THEME_COLORS.text_primary
    );

    app.world_mut()
        .entity_mut(link)
        .remove::<InteractionDisabled>();
    app.update();
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(ThemeMode::Dark);
    app.update();
    assert_ne!(
        link_label_color(&app, link),
        DEFAULT_LIGHT_THEME_COLORS.link_selected
    );
    assert!(app.world().get_entity(extra).is_ok());
    assert_eq!(app.world().entity(link).get::<Children>().unwrap().len(), 2);
}

#[test]
fn a_disabled_link_keeps_its_button_and_is_interaction_disabled() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let link = app
        .world_mut()
        .spawn((Link::new("link"), ChildOf(root)))
        .id();
    app.update();
    app.update();
    assert!(app.world().entity(link).contains::<Button>());
    assert!(!app.world().entity(link).contains::<InteractionDisabled>());

    app.world_mut().entity_mut(link).insert(InteractionDisabled);
    app.update();
    assert!(app.world().entity(link).contains::<Button>());
    assert!(app.world().entity(link).contains::<InteractionDisabled>());

    app.world_mut()
        .entity_mut(link)
        .remove::<InteractionDisabled>();
    app.update();
    assert!(app.world().entity(link).contains::<Button>());
    assert!(!app.world().entity(link).contains::<InteractionDisabled>());
}

#[test]
fn a_disabled_link_ignores_the_pointer_and_shows_the_text_color() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let link = app
        .world_mut()
        .spawn((Link::new("link"), InteractionDisabled, ChildOf(root)))
        .id();
    app.update();
    app.update();

    let background = |app: &App| app.world().entity(link).get::<BackgroundColor>().unwrap().0;
    let before = background(&app);
    app.world_mut().trigger(PointerPress {
        entity: link,
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        count: 1,
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.update();

    assert_eq!(background(&app), before);
    let text = app.world().entity(link).get::<Children>().unwrap()[0];
    assert_eq!(
        app.world().entity(text).get::<TextColor>().unwrap().0,
        app.world()
            .get_resource::<Theme>()
            .unwrap()
            .colors()
            .text_primary
    );
}

#[test]
fn inserting_and_removing_the_marker_on_a_live_link_restyles_it_under_the_pointer() {
    let mut app = headless_app();
    let link = spawn_link(&mut app, false);
    app.world_mut().entity_mut(link).insert(Hovered(true));
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();

    app.world_mut().entity_mut(link).insert(InteractionDisabled);
    app.world_mut().run_schedule(Update);
    assert_eq!(background(&app, link), colors.background_primary);
    assert_eq!(link_text_color(&app, link), colors.text_primary);

    app.world_mut()
        .entity_mut(link)
        .remove::<InteractionDisabled>();
    app.world_mut().run_schedule(Update);
    assert_eq!(background(&app, link), colors.background_secondary);
    assert_eq!(link_text_color(&app, link), colors.link);
}

#[test]
fn a_link_enabled_again_reacts_to_the_pointer_again() {
    let mut app = headless_app();
    let link = spawn_link(&mut app, true);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    press(&mut app, link);
    assert_eq!(background(&app, link), colors.background_primary);

    app.world_mut()
        .entity_mut(link)
        .remove::<InteractionDisabled>();
    app.update();
    assert_eq!(background(&app, link), colors.background_primary);
    assert_eq!(link_text_color(&app, link), colors.link);

    press(&mut app, link);
    assert_eq!(background(&app, link), colors.background_secondary);
    assert_eq!(link_text_color(&app, link), colors.link_selected);
}

#[test]
fn inserting_a_link_again_changes_its_text_in_place_and_keeps_its_label_in_step() {
    let mut app = headless_app();
    let link = spawn_link(&mut app, false);
    let text = app.world().entity(link).get::<Children>().unwrap()[0];
    assert_eq!(text_of(&app, text), "link");

    app.world_mut().entity_mut(link).insert(Link::new("other"));
    app.update();
    app.update();

    let children = app.world().entity(link).get::<Children>().unwrap();
    assert_eq!(children.len(), 1, "no second text");
    assert_eq!(children[0], text, "the text is kept");
    assert_eq!(text_of(&app, text), "other");
    assert_eq!(accessible_label(&app, link).as_deref(), Some("other"));
}

#[test]
fn a_link_and_buttons_restore_their_accessibility_nodes_after_a_reset_and_idle_frames_write_nothing()
 {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let link = app
        .world_mut()
        .spawn((Link::new("Docs"), ChildOf(root)))
        .id();
    let push = app
        .world_mut()
        .spawn((
            PushButton::from_label("Go"),
            ToggleState(true),
            ChildOf(root),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let ticks = [
        accessibility_changed_at(&app, link),
        accessibility_changed_at(&app, push),
    ];
    app.update();
    app.update();
    assert_eq!(accessibility_changed_at(&app, link), ticks[0], "link idle");
    assert_eq!(
        accessibility_changed_at(&app, push),
        ticks[1],
        "button idle"
    );

    reset_accessibility_node(&mut app, link);
    reset_accessibility_node(&mut app, push);
    app.update();
    let node = accessibility_node_of(&app, link);
    assert_eq!(node.role(), accesskit::Role::Link);
    assert_eq!(node.label(), Some("Docs"));
    let node = accessibility_node_of(&app, push);
    assert_eq!(node.label(), Some("Go"));
    assert_eq!(node.toggled(), Some(accesskit::Toggled::True));

    app.world_mut().entity_mut(push).remove::<ToggleState>();
    app.update();
    assert_eq!(accessibility_node_of(&app, push).toggled(), None);
}
