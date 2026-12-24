//! `light_dark_toggle` tests.

use crate::helpers::{
    NodeWrites, headless_app, headless_app_with, label_of, record_node_writes,
    reset_accessibility_node, settle,
};
use bevy::a11y::AccessibilityNode;
use bevy::prelude::*;
use bevy::ui::Selected;
use bevy::ui_widgets::Activate;
use bevy::window::{PrimaryWindow, Window, WindowTheme, WindowThemeChanged};
use bevy_pluim::light_dark_toggle::{
    LightDarkLabels, LightDarkOption, LightDarkToggle, SystemTheme, ThemePreference,
};
use bevy_pluim::theme::{Theme, ThemeMode};

fn light_dark_option(app: &mut App, preference: ThemePreference) -> Entity {
    let world = app.world_mut();
    world
        .query::<(Entity, &LightDarkOption)>()
        .iter(world)
        .find(|(_, option)| option.preference == preference)
        .map(|(entity, _)| entity)
        .unwrap()
}

fn system_theme_changes(app: &mut App, theme: WindowTheme) {
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .write_message(WindowThemeChanged { window, theme });
    app.update();
    app.update();
}

#[test]
fn a_light_dark_toggle_has_a_light_a_system_and_a_dark_option() {
    let mut app = headless_app();
    let toggle = app.world_mut().spawn(LightDarkToggle).id();
    app.update();
    app.update();
    let world = app.world_mut();
    let mut options = world
        .query::<(&LightDarkOption, &ChildOf)>()
        .iter(world)
        .map(|(option, parent)| (option.preference, parent.parent()))
        .collect::<Vec<_>>();
    options.sort_by_key(|(preference, _)| *preference as u8);
    assert_eq!(
        options,
        vec![
            (ThemePreference::Light, toggle),
            (ThemePreference::System, toggle),
            (ThemePreference::Dark, toggle),
        ]
    );
    assert_eq!(
        *app.world().get_resource::<ThemePreference>().unwrap(),
        ThemePreference::System,
        "the toggle follows the system by default"
    );
}

#[test]
fn activating_a_light_dark_option_sets_the_preference_and_the_theme_mode() {
    let mut app = headless_app();
    app.world_mut().spawn(LightDarkToggle);
    app.update();
    let dark = light_dark_option(&mut app, ThemePreference::Dark);
    app.world_mut().trigger(Activate { entity: dark });
    app.update();
    app.update();
    assert_eq!(
        *app.world().get_resource::<ThemePreference>().unwrap(),
        ThemePreference::Dark
    );
    assert_eq!(
        app.world().get_resource::<Theme>().unwrap().mode(),
        ThemeMode::Dark
    );
    assert!(app.world().entity(dark).contains::<Selected>());
    let light = light_dark_option(&mut app, ThemePreference::Light);
    app.world_mut().trigger(Activate { entity: light });
    app.update();
    app.update();
    assert_eq!(
        app.world().get_resource::<Theme>().unwrap().mode(),
        ThemeMode::Light
    );
    assert!(!app.world().entity(dark).contains::<Selected>());
    assert!(app.world().entity(light).contains::<Selected>());
}

#[test]
fn a_system_preference_follows_the_system_theme_as_it_changes() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.world_mut().spawn(LightDarkToggle);
    app.update();
    system_theme_changes(&mut app, WindowTheme::Dark);
    assert_eq!(
        app.world().get_resource::<SystemTheme>().unwrap().0,
        Some(ThemeMode::Dark)
    );
    assert_eq!(
        app.world().get_resource::<Theme>().unwrap().mode(),
        ThemeMode::Dark
    );
    system_theme_changes(&mut app, WindowTheme::Light);
    assert_eq!(
        app.world().get_resource::<Theme>().unwrap().mode(),
        ThemeMode::Light
    );
}

fn theme_message(app: &mut App, window: Entity, theme: WindowTheme) {
    app.world_mut()
        .write_message(WindowThemeChanged { window, theme });
    app.update();
    app.update();
}

fn system_theme_of(app: &App) -> Option<ThemeMode> {
    app.world().get_resource::<SystemTheme>().unwrap().0
}

#[test]
fn theme_messages_of_a_secondary_window_do_not_change_the_system_theme() {
    let mut app = headless_app();
    let primary = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let secondary = app
        .world_mut()
        .spawn(Window {
            window_theme: Some(WindowTheme::Dark),
            ..default()
        })
        .id();
    app.world_mut().spawn(LightDarkToggle);
    app.update();
    theme_message(&mut app, secondary, WindowTheme::Dark);
    assert_eq!(system_theme_of(&app), None);
    assert_eq!(
        app.world().get_resource::<Theme>().unwrap().mode(),
        ThemeMode::Light
    );
    theme_message(&mut app, primary, WindowTheme::Dark);
    assert_eq!(system_theme_of(&app), Some(ThemeMode::Dark));
    theme_message(&mut app, secondary, WindowTheme::Light);
    assert_eq!(system_theme_of(&app), Some(ThemeMode::Dark));
    assert_eq!(
        app.world().get_resource::<Theme>().unwrap().mode(),
        ThemeMode::Dark
    );
}

#[test]
fn a_fixed_preference_ignores_theme_messages_of_every_window() {
    let mut app = headless_app();
    let primary = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let secondary = app.world_mut().spawn(Window::default()).id();
    app.world_mut().spawn(LightDarkToggle);
    app.update();
    let dark = light_dark_option(&mut app, ThemePreference::Dark);
    app.world_mut().trigger(Activate { entity: dark });
    app.update();
    theme_message(&mut app, secondary, WindowTheme::Light);
    theme_message(&mut app, primary, WindowTheme::Light);
    assert_eq!(
        app.world().get_resource::<Theme>().unwrap().mode(),
        ThemeMode::Dark
    );
    assert_eq!(system_theme_of(&app), Some(ThemeMode::Light));
}

#[test]
fn theme_messages_are_ignored_without_a_primary_window_and_a_replacement_is_followed() {
    let mut app = headless_app();
    let first = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.world_mut().spawn(LightDarkToggle);
    app.update();
    theme_message(&mut app, first, WindowTheme::Dark);
    assert_eq!(system_theme_of(&app), Some(ThemeMode::Dark));
    app.world_mut().entity_mut(first).despawn();
    app.update();
    theme_message(&mut app, first, WindowTheme::Light);
    assert_eq!(system_theme_of(&app), Some(ThemeMode::Dark), "no primary");
    let second = app.world_mut().spawn(Window::default()).id();
    theme_message(&mut app, second, WindowTheme::Light);
    assert_eq!(system_theme_of(&app), Some(ThemeMode::Dark), "not primary");
    app.world_mut().entity_mut(second).insert(PrimaryWindow);
    app.update();
    theme_message(&mut app, first, WindowTheme::Dark);
    assert_eq!(system_theme_of(&app), Some(ThemeMode::Dark), "old window");
    theme_message(&mut app, second, WindowTheme::Light);
    assert_eq!(system_theme_of(&app), Some(ThemeMode::Light));
}

#[test]
fn a_replacement_primary_window_with_a_preset_theme_is_not_taken_for_the_system_theme() {
    let mut app = headless_app();
    let first = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.world_mut().spawn(LightDarkToggle);
    app.update();
    app.world_mut().entity_mut(first).despawn();
    app.update();
    let second = app
        .world_mut()
        .spawn((
            Window {
                window_theme: Some(WindowTheme::Dark),
                ..default()
            },
            PrimaryWindow,
        ))
        .id();
    app.update();
    app.update();
    assert_eq!(system_theme_of(&app), None, "the preset theme is ours");
    theme_message(&mut app, second, WindowTheme::Light);
    assert_eq!(system_theme_of(&app), Some(ThemeMode::Light));
}

#[test]
fn a_replacement_primary_window_given_the_fixed_theme_before_it_is_read_is_not_taken_for_the_system_theme()
 {
    let mut app = headless_app();
    let first = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.world_mut().spawn(LightDarkToggle);
    app.update();
    let dark = light_dark_option(&mut app, ThemePreference::Dark);
    app.world_mut().trigger(Activate { entity: dark });
    app.update();
    app.world_mut().entity_mut(first).despawn();
    app.update();
    app.world_mut().run_schedule(PreUpdate);
    let second = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.world_mut().run_schedule(Update);
    assert_eq!(
        app.world().get::<Window>(second).unwrap().window_theme,
        Some(WindowTheme::Dark)
    );
    app.update();
    app.update();
    assert_eq!(
        system_theme_of(&app),
        None,
        "our own write is not the system"
    );
    theme_message(&mut app, second, WindowTheme::Light);
    assert_eq!(system_theme_of(&app), Some(ThemeMode::Light));
}

#[test]
fn a_window_created_with_a_fixed_theme_is_not_taken_for_the_system_theme() {
    let mut app = headless_app();
    app.world_mut().spawn((
        Window {
            window_theme: Some(WindowTheme::Dark),
            ..default()
        },
        PrimaryWindow,
    ));
    app.world_mut().spawn(LightDarkToggle);
    app.update();
    app.update();
    assert_eq!(
        app.world().get_resource::<SystemTheme>().unwrap().0,
        None,
        "the window's fixed theme says nothing about the system"
    );
    assert_eq!(
        app.world().get_resource::<Theme>().unwrap().mode(),
        ThemeMode::Light,
        "an unknown system theme means light"
    );
    system_theme_changes(&mut app, WindowTheme::Dark);
    assert_eq!(
        app.world().get_resource::<SystemTheme>().unwrap().0,
        Some(ThemeMode::Dark)
    );
}

#[test]
fn a_window_with_a_fixed_theme_that_exists_before_the_plugin_is_not_taken_for_the_system_theme() {
    let mut app = headless_app_with(|app| {
        app.world_mut().spawn((
            Window {
                window_theme: Some(WindowTheme::Dark),
                ..default()
            },
            PrimaryWindow,
        ));
    });
    app.world_mut().spawn(LightDarkToggle);
    app.update();
    app.update();
    assert_eq!(app.world().get_resource::<SystemTheme>().unwrap().0, None);
    system_theme_changes(&mut app, WindowTheme::Dark);
    assert_eq!(
        app.world().get_resource::<SystemTheme>().unwrap().0,
        Some(ThemeMode::Dark)
    );
}

#[test]
fn a_fixed_preference_ignores_the_system_theme_and_system_goes_back_to_it() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.world_mut().spawn(LightDarkToggle);
    app.update();
    let light = light_dark_option(&mut app, ThemePreference::Light);
    app.world_mut().trigger(Activate { entity: light });
    app.update();
    system_theme_changes(&mut app, WindowTheme::Dark);
    assert_eq!(
        app.world().get_resource::<SystemTheme>().unwrap().0,
        Some(ThemeMode::Dark),
        "the system theme is still tracked"
    );
    assert_eq!(
        app.world().get_resource::<Theme>().unwrap().mode(),
        ThemeMode::Light
    );
    let system = light_dark_option(&mut app, ThemePreference::System);
    app.world_mut().trigger(Activate { entity: system });
    app.update();
    app.update();
    assert_eq!(
        app.world().get_resource::<Theme>().unwrap().mode(),
        ThemeMode::Dark
    );
}

#[test]
fn the_primary_window_theme_follows_the_preference() {
    let mut app = headless_app();
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.world_mut().spawn(LightDarkToggle);
    app.update();
    app.update();
    let window_theme = |app: &App| app.world().get::<Window>(window).unwrap().window_theme;
    assert_eq!(
        window_theme(&app),
        None,
        "System leaves the window to the system"
    );
    for (preference, expected) in [
        (ThemePreference::Dark, Some(WindowTheme::Dark)),
        (ThemePreference::Light, Some(WindowTheme::Light)),
        (ThemePreference::System, None),
    ] {
        let option = light_dark_option(&mut app, preference);
        app.world_mut().trigger(Activate { entity: option });
        app.update();
        app.update();
        assert_eq!(window_theme(&app), expected, "{preference:?}");
    }
}

#[test]
fn a_light_dark_toggle_is_a_radio_group_whose_toggle_follows_the_preference() {
    let mut app = headless_app();
    let toggle = app.world_mut().spawn(LightDarkToggle).id();
    app.update();
    app.update();
    assert_eq!(
        app.world().get::<AccessibilityNode>(toggle).unwrap().role(),
        accesskit::Role::RadioGroup
    );
    let dark = light_dark_option(&mut app, ThemePreference::Dark);
    app.world_mut().trigger(Activate { entity: dark });
    app.update();
    app.update();
    for (preference, label, toggled) in [
        (ThemePreference::Light, "Light", false),
        (ThemePreference::System, "System", false),
        (ThemePreference::Dark, "Dark", true),
    ] {
        let option = light_dark_option(&mut app, preference);
        let node = app.world().get::<AccessibilityNode>(option).unwrap();
        assert_eq!(node.role(), accesskit::Role::RadioButton);
        assert_eq!(node.label(), Some(label));
        assert_eq!(node.toggled(), Some(accesskit::Toggled::from(toggled)));
    }
}

#[test]
fn restyling_a_light_dark_toggle_without_a_visible_change_does_not_write_any_node() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    app.world_mut().spawn((LightDarkToggle, ChildOf(root)));
    settle(&mut app);
    app.init_resource::<NodeWrites>();
    app.add_systems(Last, record_node_writes);
    settle(&mut app);
    app.world_mut()
        .get_resource_mut::<NodeWrites>()
        .unwrap()
        .0
        .clear();

    app.world_mut().insert_resource(ThemePreference::System);
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_changed();
    settle(&mut app);
    let writes = &app.world().get_resource::<NodeWrites>().unwrap().0;
    assert!(writes.is_empty(), "nodes written again: {writes:?}");
}

/// The text of each option, on screen and for a screen reader, and the name of the toggle.
fn check_labels(app: &mut App, toggle: Entity, [light, system, dark, name]: [&str; 4]) {
    assert_eq!(label_of(app, toggle), Some(name));
    for (preference, wanted) in [
        (ThemePreference::Light, light),
        (ThemePreference::System, system),
        (ThemePreference::Dark, dark),
    ] {
        let option = light_dark_option(app, preference);
        assert_eq!(label_of(app, option), Some(wanted));
        let shown: Vec<&str> = app
            .world()
            .get::<Children>(option)
            .unwrap()
            .iter()
            .filter_map(|child| app.world().get::<Text>(child))
            .map(|text| text.0.as_str())
            .collect();
        assert_eq!(shown, [wanted]);
    }
}

#[test]
fn a_light_dark_toggle_shows_the_apps_labels_and_follows_their_change_and_removal() {
    let labels = |[light, system, dark, name]: [&str; 4]| LightDarkLabels {
        light: light.into(),
        system: system.into(),
        dark: dark.into(),
        name: name.into(),
    };
    let english = ["Light", "System", "Dark", "Theme"];
    let dutch = ["Licht", "Systeem", "Donker", "Thema"];
    let french = ["Clair", "Système", "Sombre", "Thème"];
    let mut app = headless_app();
    let toggle = app.world_mut().spawn((LightDarkToggle, labels(dutch))).id();
    settle(&mut app);
    check_labels(&mut app, toggle, dutch);

    app.world_mut().entity_mut(toggle).insert(labels(french));
    settle(&mut app);
    check_labels(&mut app, toggle, french);

    // Bevy resets a node's label in layout; the sync puts the app's back.
    for preference in [ThemePreference::Light, ThemePreference::Dark] {
        let option = light_dark_option(&mut app, preference);
        reset_accessibility_node(&mut app, option);
    }
    reset_accessibility_node(&mut app, toggle);
    settle(&mut app);
    check_labels(&mut app, toggle, french);

    app.world_mut()
        .entity_mut(toggle)
        .remove::<LightDarkLabels>();
    settle(&mut app);
    check_labels(&mut app, toggle, english);

    app.world_mut().entity_mut(toggle).insert(labels(dutch));
    settle(&mut app);
    check_labels(&mut app, toggle, dutch);
    app.world_mut().entity_mut(toggle).despawn();
    settle(&mut app);
}
