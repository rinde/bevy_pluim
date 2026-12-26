//! `icon_button` tests.

use crate::helpers::{
    Activations, background, border_top, click_and_release, headless_app, hover,
    hover_and_toggle_theme, is_hovered, pointer_over_or_out, press, release, toggle_theme,
    wheel_app,
};
use bevy::a11y::AccessibilityNode;
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::Activate;
use bevy_pluim::icon::Icon;
use bevy_pluim::icon_button::{IconButton, IconButtonRefs, IconButtonSize, ToggleState, Tone};
use bevy_pluim::push_button::{PushButton, PushButtonRefs};
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS, Theme, ThemeMode};
use bevy_pluim::tooltip::Tooltip;

#[test]
fn an_icon_button_spawns_a_sized_icon_and_follows_its_image_and_name() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let regular = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Pause", IconButtonSize::Regular),
            ChildOf(root),
        ))
        .id();
    let small = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Close", IconButtonSize::Small),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();

    let icon_of = |app: &App, e: Entity| app.world().get::<IconButtonRefs>(e).unwrap().icon();
    let side = |app: &App, e: Entity| {
        let node = app.world().get::<Node>(e).unwrap();
        (node.width, node.height)
    };
    for (button, button_px, icon_px) in [(regular, 44.0, 22.0), (small, 30.0, 16.0)] {
        assert_eq!(side(&app, button), (Val::Px(button_px), Val::Px(button_px)));
        let icon = icon_of(&app, button);
        assert_eq!(side(&app, icon), (Val::Px(icon_px), Val::Px(icon_px)));
        assert_eq!(app.world().get::<ChildOf>(icon).unwrap().parent(), button);
    }
    assert_eq!(
        background(&app, regular),
        DEFAULT_LIGHT_THEME_COLORS.background_primary
    );
    let tint = |app: &App, e: Entity| app.world().get::<ImageNode>(icon_of(app, e)).unwrap().color;
    assert_eq!(tint(&app, regular), DEFAULT_LIGHT_THEME_COLORS.text_primary);
    assert_eq!(tint(&app, small), DEFAULT_LIGHT_THEME_COLORS.text_secondary);
    let label = |app: &App, e: Entity| {
        app.world()
            .get::<AccessibilityNode>(e)
            .unwrap()
            .label()
            .map(str::to_owned)
    };
    assert_eq!(label(&app, regular).as_deref(), Some("Pause"));

    let play: Handle<Image> = bevy::asset::uuid_handle!("0b6c1d2e-3f40-4a51-8b62-7c83d94ea5f6");
    app.world_mut().entity_mut(regular).insert(IconButton::new(
        play.clone(),
        "Play",
        IconButtonSize::Regular,
    ));
    app.update();
    app.update();

    let icon = icon_of(&app, regular);
    assert_eq!(app.world().get::<ImageNode>(icon).unwrap().image, play);
    assert_eq!(label(&app, regular).as_deref(), Some("Play"));
    assert_eq!(app.world().get::<Children>(regular).unwrap().len(), 1);
}

#[test]
fn activating_a_toggle_icon_button_flips_its_state_and_restyles_it() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let toggle = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Pause", IconButtonSize::Regular),
            ToggleState(false),
            ChildOf(root),
        ))
        .id();
    let plain = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Close", IconButtonSize::Regular),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();

    let colors = DEFAULT_LIGHT_THEME_COLORS;
    let tint = |app: &App, e: Entity| {
        let icon = app.world().get::<IconButtonRefs>(e).unwrap().icon();
        app.world().get::<ImageNode>(icon).unwrap().color
    };
    let state = |app: &App, e: Entity| app.world().get::<ToggleState>(e).copied();
    let bar_display = |app: &App, e: Entity| {
        let children = app.world().get::<Children>(e).unwrap();
        let bar = children[1];
        app.world().get::<Node>(bar).unwrap().display
    };
    assert_eq!(background(&app, toggle), colors.background_primary);
    assert_eq!(bar_display(&app, toggle), Display::None);

    app.world_mut().trigger(Activate { entity: toggle });
    app.update();
    app.update();
    assert_eq!(state(&app, toggle), Some(ToggleState(true)));
    assert_eq!(background(&app, toggle), colors.accent_subtle);
    assert_eq!(tint(&app, toggle), colors.accent_subtle_text);
    assert_eq!(bar_display(&app, toggle), Display::Flex);
    let bar = app.world().get::<Children>(toggle).unwrap()[1];
    assert_eq!(
        app.world().get::<BackgroundColor>(bar).unwrap().0,
        colors.accent_subtle_bar
    );

    app.world_mut().trigger(Activate { entity: toggle });
    app.update();
    app.update();
    assert_eq!(state(&app, toggle), Some(ToggleState(false)));
    assert_eq!(background(&app, toggle), colors.background_primary);
    assert_eq!(bar_display(&app, toggle), Display::None);

    app.world_mut().entity_mut(toggle).insert(ToggleState(true));
    app.update();
    app.update();
    assert_eq!(background(&app, toggle), colors.accent_subtle);

    app.world_mut().trigger(Activate { entity: plain });
    app.update();
    app.update();
    assert_eq!(state(&app, plain), None);
    assert_eq!(app.world().get::<Children>(plain).unwrap().len(), 1);
}

#[test]
fn a_pressed_toggle_that_is_on_looks_pressed_on_both_buttons() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let push = app
        .world_mut()
        .spawn((
            PushButton::from_label("Pin"),
            ToggleState(true),
            ChildOf(root),
        ))
        .id();
    let icon = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Pause", IconButtonSize::Regular),
            ToggleState(true),
            ChildOf(root),
        ))
        .id();
    app.update();

    let colors = DEFAULT_LIGHT_THEME_COLORS;
    let background = |app: &App, e: Entity| app.world().get::<BackgroundColor>(e).unwrap().0;
    for button in [push, icon] {
        assert_eq!(background(&app, button), colors.accent_subtle);
        // Inserting the state again restyles the button, which then reads `Pressed`.
        app.world_mut()
            .entity_mut(button)
            .insert((Pressed, ToggleState(true)));
    }
    app.update();
    let label = app.world().get::<PushButtonRefs>(push).unwrap().label();
    for button in [push, icon] {
        assert_eq!(background(&app, button), colors.pressed_background);
    }
    assert_eq!(
        app.world().get::<TextColor>(label).unwrap().0,
        colors.text_primary
    );
    assert_eq!(icon_tint(&app, icon), colors.text_primary);
}

#[test]
fn holding_a_toggle_that_is_on_changes_its_ink_until_it_is_let_go() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let push = app
        .world_mut()
        .spawn((
            PushButton::new("Pin", "*"),
            ToggleState(true),
            ChildOf(root),
        ))
        .id();
    let icon = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Pause", IconButtonSize::Regular),
            ToggleState(true),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    let refs = *app.world().get::<PushButtonRefs>(push).unwrap();
    let inks = |app: &App| {
        let text = |e: Entity| app.world().get::<TextColor>(e).unwrap().0;
        [
            text(refs.label()),
            text(refs.icon().unwrap()),
            icon_tint(app, icon),
        ]
    };

    for button in [push, icon] {
        press(&mut app, button);
    }
    app.update();
    assert_eq!(inks(&app), [colors.text_primary; 3]);

    for button in [push, icon] {
        release(&mut app, button);
    }
    app.update();
    assert_eq!(inks(&app), [colors.accent_subtle_text; 3]);
}

#[test]
fn a_hovered_toggle_that_is_on_looks_hovered_on_both_buttons() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let push = app
        .world_mut()
        .spawn((
            PushButton::from_label("Pin"),
            ToggleState(true),
            ChildOf(root),
        ))
        .id();
    let icon = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Pause", IconButtonSize::Regular),
            ToggleState(true),
            ChildOf(root),
        ))
        .id();
    app.update();

    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        app.world_mut()
            .get_resource_mut::<Theme>()
            .unwrap()
            .set_mode(mode);
        app.update();
        let colors = *app.world().get_resource::<Theme>().unwrap().colors();
        assert_ne!(colors.accent_subtle_hovered, colors.accent_subtle);
        for button in [push, icon] {
            pointer_over_or_out(&mut app, button, true);
            assert_eq!(background(&app, button), colors.accent_subtle_hovered);
            pointer_over_or_out(&mut app, button, false);
            assert_eq!(background(&app, button), colors.accent_subtle);
            // Inserting the state again restyles the button, which then reads `Hovered`.
            app.world_mut()
                .entity_mut(button)
                .insert((Hovered(true), ToggleState(true)));
            app.world_mut().run_schedule(Update);
            assert!(is_hovered(&app, button));
            assert_eq!(background(&app, button), colors.accent_subtle_hovered);
            app.world_mut().entity_mut(button).insert(Hovered(false));
        }
    }
}

#[test]
fn removing_the_toggle_state_of_an_icon_button_gives_it_the_look_of_one_never_toggled() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let pairs = [Tone::Neutral, Tone::Warning, Tone::Danger].map(|tone| {
        let button =
            IconButton::new(Handle::default(), "Pause", IconButtonSize::Regular).with_tone(tone);
        let world = app.world_mut();
        let toggled = world
            .spawn((button.clone(), ToggleState(true), ChildOf(root)))
            .id();
        let never = world.spawn((button, ChildOf(root))).id();
        (toggled, never)
    });
    app.update();
    app.update();
    let look = |app: &App, e: Entity| {
        let world = app.world();
        let icon = world.get::<IconButtonRefs>(e).unwrap().icon();
        let shown_bars = world
            .get::<Children>(e)
            .unwrap()
            .iter()
            .filter(|child| *child != icon)
            .filter(|child| world.get::<Node>(*child).unwrap().display != Display::None)
            .count();
        (
            background(app, e),
            *world.get::<BorderColor>(e).unwrap(),
            world.get::<BoxShadow>(e).unwrap().clone(),
            world.get::<Node>(e).unwrap().clone(),
            world.get::<ImageNode>(icon).unwrap().color,
            world.get::<AccessibilityNode>(e).unwrap().toggled(),
            shown_bars,
        )
    };

    for (toggled, never) in pairs {
        assert_ne!(look(&app, toggled), look(&app, never));
        app.world_mut().entity_mut(toggled).remove::<ToggleState>();
    }
    app.update();
    app.update();
    for (toggled, never) in pairs {
        assert_eq!(look(&app, toggled), look(&app, never));
    }

    toggle_theme(&mut app);
    for (toggled, never) in pairs {
        assert_eq!(look(&app, toggled), look(&app, never));
    }

    let (neutral, _) = pairs[0];
    app.world_mut()
        .entity_mut(neutral)
        .insert(ToggleState(true));
    app.update();
    app.update();
    assert_eq!(look(&app, neutral).6, 1);
    assert_eq!(app.world().get::<Children>(neutral).unwrap().len(), 2);
}

#[test]
fn an_icon_button_shows_the_hover_color_under_the_pointer_and_the_press_color_when_held() {
    let mut app = wheel_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Pause", IconButtonSize::Regular),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(background(&app, button), colors.background_primary);

    hover(&mut app, &[(PointerId::Mouse, button)]);
    pointer_over_or_out(&mut app, button, true);
    assert_eq!(background(&app, button), colors.hovered_item);

    press(&mut app, button);
    assert_eq!(background(&app, button), colors.pressed_background);

    click_and_release(&mut app, button);
    assert_eq!(background(&app, button), colors.hovered_item);

    hover(&mut app, &[]);
    pointer_over_or_out(&mut app, button, false);
    assert_eq!(background(&app, button), colors.background_primary);
}

#[test]
fn a_small_icon_button_turns_its_icon_from_secondary_to_primary_text_on_hover() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Close", IconButtonSize::Small),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(icon_tint(&app, button), colors.text_secondary);

    pointer_over_or_out(&mut app, button, true);
    app.update();
    assert_eq!(icon_tint(&app, button), colors.text_primary);

    pointer_over_or_out(&mut app, button, false);
    app.update();
    assert_eq!(icon_tint(&app, button), colors.text_secondary);
}

fn spawn_toned_icon_button(app: &mut App, tone: Tone, size: IconButtonSize) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Tone", size).with_tone(tone),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    button
}

fn icon_tint(app: &App, button: Entity) -> Color {
    let icon = app.world().get::<IconButtonRefs>(button).unwrap().icon();
    app.world().get::<ImageNode>(icon).unwrap().color
}

#[test]
fn a_warning_icon_button_has_the_warning_colors_at_rest_hovered_and_on() {
    let mut app = headless_app();
    let button = spawn_toned_icon_button(&mut app, Tone::Warning, IconButtonSize::Large);
    let light = DEFAULT_LIGHT_THEME_COLORS;

    let node = app.world().get::<Node>(button).unwrap();
    assert_eq!((node.width, node.height), (Val::Px(54.0), Val::Px(54.0)));
    assert_eq!(node.border, UiRect::all(Val::Px(1.0)));
    assert_eq!(background(&app, button), light.warning_background);
    assert_eq!(border_top(&app, button), light.warning_border);
    assert_eq!(icon_tint(&app, button), light.warning_text);
    assert_eq!(
        app.world().get::<BoxShadow>(button).unwrap().0[0].color,
        light.large_shadow
    );

    let dark = DEFAULT_DARK_THEME_COLORS;
    hover_and_toggle_theme(&mut app, button);
    assert!(is_hovered(&app, button));
    let brighter = dark.warning_background.mix(&dark.warning_border, 0.25);
    assert_eq!(background(&app, button), brighter);
    assert_ne!(brighter, dark.warning_background);
    assert_eq!(border_top(&app, button), dark.warning_border);
    assert_eq!(icon_tint(&app, button), dark.warning_text);

    app.world_mut().entity_mut(button).insert(ToggleState(true));
    app.update();
    app.update();
    let bar = app.world().get::<Children>(button).unwrap()[1];
    let bar_node = app.world().get::<Node>(bar).unwrap();
    assert_eq!(bar_node.display, Display::Flex);
    assert_eq!(bar_node.height, Val::Px(3.0));
    assert_eq!(
        app.world().get::<BackgroundColor>(bar).unwrap().0,
        dark.warning_border
    );
}

#[test]
fn a_danger_icon_button_turns_danger_when_hovered_and_filled_when_on() {
    let mut app = headless_app();
    let button = spawn_toned_icon_button(&mut app, Tone::Danger, IconButtonSize::Regular);
    let light = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(background(&app, button), light.background_primary);
    assert_eq!(icon_tint(&app, button), light.text_primary);
    assert_eq!(
        app.world().get::<Node>(button).unwrap().border,
        UiRect::ZERO
    );

    let dark = DEFAULT_DARK_THEME_COLORS;
    hover_and_toggle_theme(&mut app, button);
    assert!(is_hovered(&app, button));
    assert_eq!(background(&app, button), dark.hovered_item);
    assert_eq!(icon_tint(&app, button), dark.danger_hover_text);

    app.world_mut().entity_mut(button).insert(ToggleState(true));
    app.update();
    app.update();
    assert_eq!(background(&app, button), dark.danger);
    assert_eq!(icon_tint(&app, button), dark.danger_text);
}

#[test]
fn a_neutral_icon_button_keeps_its_ordinary_colors() {
    let mut app = headless_app();
    let button = spawn_toned_icon_button(&mut app, Tone::Neutral, IconButtonSize::Regular);
    let light = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(background(&app, button), light.background_primary);
    assert_eq!(icon_tint(&app, button), light.text_primary);

    app.world_mut().entity_mut(button).insert(ToggleState(true));
    app.update();
    app.update();
    assert_eq!(background(&app, button), light.accent_subtle);
}

fn spawn_counting_icon_button(app: &mut App, tone: Tone, toggle: Option<bool>) -> Entity {
    app.init_resource::<Activations>();
    let root = app.world_mut().spawn(Node::default()).id();
    let mut entity = app.world_mut().spawn((
        IconButton::new(Handle::default(), "Go", IconButtonSize::Regular).with_tone(tone),
        ChildOf(root),
    ));
    if let Some(on) = toggle {
        entity.insert(ToggleState(on));
    }
    let button = entity
        .observe(|_: On<Activate>, mut activations: ResMut<Activations>| activations.0 += 1)
        .id();
    app.update();
    app.update();
    button
}

#[test]
fn a_disabled_icon_button_rests_dimmed_ignores_the_pointer_and_does_not_toggle() {
    let mut app = headless_app();
    let button = spawn_counting_icon_button(&mut app, Tone::Neutral, Some(false));
    let light = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(icon_tint(&app, button), light.text_primary);

    app.world_mut()
        .entity_mut(button)
        .insert(InteractionDisabled);
    app.update();
    app.update();
    assert_eq!(background(&app, button), light.background_primary);
    assert_eq!(icon_tint(&app, button), light.text_disabled);

    pointer_over_or_out(&mut app, button, true);
    assert_eq!(background(&app, button), light.background_primary);
    assert_eq!(icon_tint(&app, button), light.text_disabled);
    press(&mut app, button);
    assert!(!app.world().entity(button).contains::<Pressed>());
    assert_eq!(background(&app, button), light.background_primary);
    click_and_release(&mut app, button);
    assert_eq!(background(&app, button), light.background_primary);

    app.world_mut().trigger(Activate { entity: button });
    app.update();
    assert_eq!(
        app.world().get::<ToggleState>(button),
        Some(&ToggleState(false))
    );

    app.world_mut()
        .entity_mut(button)
        .remove::<InteractionDisabled>();
    app.update();
    app.update();
    assert_eq!(icon_tint(&app, button), light.text_primary);
    app.world_mut().trigger(Activate { entity: button });
    app.update();
    assert_eq!(
        app.world().get::<ToggleState>(button),
        Some(&ToggleState(true))
    );
    assert_eq!(background(&app, button), light.accent_subtle);
}

#[test]
fn a_disabled_warning_icon_button_that_is_on_has_no_bar_and_no_border() {
    let mut app = headless_app();
    let button = spawn_counting_icon_button(&mut app, Tone::Warning, Some(true));
    let light = DEFAULT_LIGHT_THEME_COLORS;
    let bar = app.world().get::<Children>(button).unwrap()[1];
    assert_eq!(app.world().get::<Node>(bar).unwrap().display, Display::Flex);
    assert_eq!(border_top(&app, button), light.warning_border);

    app.world_mut()
        .entity_mut(button)
        .insert(InteractionDisabled);
    app.update();
    app.update();
    assert_eq!(background(&app, button), light.background_primary);
    assert_eq!(border_top(&app, button), Color::NONE);
    assert_eq!(
        app.world().get::<Node>(button).unwrap().border,
        UiRect::ZERO
    );
    assert_eq!(icon_tint(&app, button), light.text_disabled);
    assert_eq!(app.world().get::<Node>(bar).unwrap().display, Display::None);

    app.world_mut()
        .entity_mut(button)
        .remove::<InteractionDisabled>();
    app.update();
    app.update();
    assert_eq!(app.world().get::<Node>(bar).unwrap().display, Display::Flex);
    assert_eq!(border_top(&app, button), light.warning_border);
    assert_eq!(icon_tint(&app, button), light.warning_text);
}

#[test]
fn two_inserts_of_an_icon_button_in_one_command_batch_build_one_icon_and_one_set_of_observers() {
    let mut app = headless_app();
    let button = app.world_mut().spawn(ToggleState(false)).id();
    let app_child = app
        .world_mut()
        .spawn((Node::default(), ChildOf(button)))
        .id();
    app.world_mut().commands().queue(move |world: &mut World| {
        // Both inserts happen before the hooks' own commands run.
        world.insert_batch([
            (
                button,
                IconButton::new(Handle::default(), "First", IconButtonSize::Regular),
            ),
            (
                button,
                IconButton::new(Handle::default(), "Second", IconButtonSize::Large),
            ),
        ]);
    });
    app.world_mut().flush();
    app.update();
    app.update();

    let children = app.world().get::<Children>(button).unwrap();
    let icons = children
        .iter()
        .filter(|child| app.world().get::<Icon>(*child).is_some())
        .count();
    assert_eq!(icons, 1, "one icon");
    assert!(children.contains(&app_child));
    assert_eq!(app.world().get::<Tooltip>(button).unwrap().text, "Second");
    app.world_mut().trigger(Activate { entity: button });
    app.update();
    assert!(
        app.world().get::<ToggleState>(button).unwrap().0,
        "one toggle observer flips the state once"
    );
}
