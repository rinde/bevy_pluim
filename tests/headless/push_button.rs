//! `push_button` tests.

use crate::helpers::{
    Activations, accessible_label, background, click_and_release, headless_app, hover,
    hover_and_toggle_theme, is_hovered, pointer_over_or_out, press, spawn_push_button, text_of,
    toggle_theme, wheel_app,
};
use bevy::a11y::AccessibilityNode;
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::Activate;
use bevy_pluim::icon_button::{ToggleState, Tone};
use bevy_pluim::push_button::{
    ButtonSize, IconPlacement, NoDefaultHover, PushButton, PushButtonRefs,
};
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS, Theme};

#[test]
fn activating_a_toggle_push_button_flips_its_state_restyles_it_and_sets_its_toggled_state() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let toggle = app
        .world_mut()
        .spawn((
            PushButton::from_label("Grid"),
            ToggleState(false),
            ChildOf(root),
        ))
        .id();
    let plain = app
        .world_mut()
        .spawn((PushButton::from_label("Plain"), ChildOf(root)))
        .id();
    app.update();
    app.update();

    let colors = DEFAULT_LIGHT_THEME_COLORS;
    let state = |app: &App, e: Entity| app.world().get::<ToggleState>(e).copied();
    let label_color = |app: &App, e: Entity| {
        let label = app.world().get::<PushButtonRefs>(e).unwrap().label();
        app.world().get::<TextColor>(label).unwrap().0
    };
    let toggled = |app: &App, e: Entity| app.world().get::<AccessibilityNode>(e).unwrap().toggled();
    assert_eq!(background(&app, toggle), colors.background_primary);
    assert_eq!(label_color(&app, toggle), colors.text_primary);
    assert_eq!(toggled(&app, toggle), Some(accesskit::Toggled::False));
    assert_eq!(toggled(&app, plain), None);

    app.world_mut().trigger(Activate { entity: toggle });
    app.update();
    app.update();
    assert_eq!(state(&app, toggle), Some(ToggleState(true)));
    assert_eq!(background(&app, toggle), colors.accent_subtle);
    assert_eq!(label_color(&app, toggle), colors.accent_subtle_text);
    assert_eq!(toggled(&app, toggle), Some(accesskit::Toggled::True));

    app.world_mut().trigger(Activate { entity: toggle });
    app.update();
    app.update();
    assert_eq!(state(&app, toggle), Some(ToggleState(false)));
    assert_eq!(background(&app, toggle), colors.background_primary);
    assert_eq!(toggled(&app, toggle), Some(accesskit::Toggled::False));

    app.world_mut().trigger(Activate { entity: plain });
    app.update();
    app.update();
    assert_eq!(state(&app, plain), None);
    assert_eq!(background(&app, plain), colors.background_primary);
}

#[test]
fn removing_the_toggle_state_of_a_push_button_gives_it_the_look_of_one_never_toggled() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = PushButton::new("Grid", "#");
    let toggled = app
        .world_mut()
        .spawn((button.clone(), ToggleState(true), ChildOf(root)))
        .id();
    let never = app.world_mut().spawn((button, ChildOf(root))).id();
    app.update();
    app.update();
    let look = |app: &App, e: Entity| {
        let world = app.world();
        let refs = world.get::<PushButtonRefs>(e).unwrap();
        let color = |e: Entity| world.get::<TextColor>(e).unwrap().0;
        (
            background(app, e),
            color(refs.label()),
            color(refs.icon().unwrap()),
            world.get::<AccessibilityNode>(e).unwrap().toggled(),
        )
    };
    assert_ne!(look(&app, toggled), look(&app, never));

    app.world_mut().entity_mut(toggled).remove::<ToggleState>();
    app.update();
    app.update();
    assert_eq!(look(&app, toggled), look(&app, never));

    toggle_theme(&mut app);
    assert_eq!(look(&app, toggled), look(&app, never));
}

/// `Activate` is a single-hop entity event: an observer on a button hears it, one on an ancestor
/// of the button does not. An action therefore observes `Activate` on the button itself.
#[test]
fn an_activate_does_not_bubble_to_an_observer_on_an_ancestor() {
    let mut app = headless_app();
    app.init_resource::<Activations>();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("Go"), ChildOf(root)))
        .id();
    app.world_mut()
        .entity_mut(root)
        .observe(|_: On<Activate>, mut n: ResMut<Activations>| n.0 += 100);
    app.world_mut()
        .entity_mut(button)
        .observe(|_: On<Activate>, mut n: ResMut<Activations>| n.0 += 1);
    app.update();
    app.update();

    app.world_mut().trigger(Activate { entity: button });
    app.update();

    assert_eq!(
        app.world().get_resource::<Activations>().unwrap().0,
        1,
        "only the button's own observer hears Activate"
    );
}

#[test]
fn a_held_push_button_is_pressed_and_colored_through_the_root() {
    let mut app = wheel_app();
    let button = spawn_push_button(&mut app);

    hover(&mut app, &[(PointerId::Mouse, button)]);
    press(&mut app, button);

    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert!(app.world().entity(button).contains::<Pressed>());
    assert_eq!(
        background(&app, button),
        colors.pressed_background,
        "Bevy's Button stops Press from bubbling, yet the color must still follow it"
    );

    click_and_release(&mut app, button);

    assert!(!app.world().entity(button).contains::<Pressed>());
    assert_eq!(
        background(&app, button),
        colors.hovered_item,
        "the pointer is still on a button that was let go, which is no selection"
    );
}

#[test]
fn changing_the_theme_under_a_hovered_push_button_keeps_it_hovered() {
    let mut app = headless_app();
    let button = spawn_push_button(&mut app);

    hover_and_toggle_theme(&mut app, button);

    assert_eq!(
        background(&app, button),
        DEFAULT_DARK_THEME_COLORS.hovered_item
    );
}

#[test]
fn changing_the_theme_under_a_pressed_push_button_keeps_it_pressed() {
    let mut app = headless_app();
    let button = spawn_push_button(&mut app);
    press(&mut app, button);

    hover_and_toggle_theme(&mut app, button);

    assert_eq!(
        background(&app, button),
        DEFAULT_DARK_THEME_COLORS.pressed_background
    );
}

#[test]
fn changing_the_theme_under_a_push_button_the_pointer_is_not_on_leaves_it_at_rest() {
    let mut app = headless_app();
    let button = spawn_push_button(&mut app);

    toggle_theme(&mut app);
    app.update();

    assert_eq!(
        background(&app, button),
        DEFAULT_DARK_THEME_COLORS.background_primary
    );
}

#[test]
fn a_disabled_push_button_the_pointer_is_on_stays_at_rest_in_a_new_theme() {
    let mut app = headless_app();
    let button = spawn_push_button(&mut app);
    app.world_mut()
        .entity_mut(button)
        .insert(InteractionDisabled);
    app.update();

    hover_and_toggle_theme(&mut app, button);

    assert_eq!(
        background(&app, button),
        DEFAULT_DARK_THEME_COLORS.background_primary
    );
}

#[test]
fn releasing_a_push_button_activates_it_once() {
    let mut app = headless_app();
    let button = spawn_push_button(&mut app);

    press(&mut app, button);
    assert_eq!(app.world().get_resource::<Activations>().unwrap().0, 0);
    click_and_release(&mut app, button);

    assert_eq!(app.world().get_resource::<Activations>().unwrap().0, 1);
}

#[test]
fn a_disabled_push_button_is_dimmed_and_does_not_activate() {
    let mut app = headless_app();
    let button = spawn_push_button(&mut app);
    app.world_mut()
        .entity_mut(button)
        .insert(InteractionDisabled);
    app.update();
    app.update();

    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    let label = app
        .world()
        .entity(button)
        .get::<PushButtonRefs>()
        .unwrap()
        .label();
    let label_color = |app: &App| app.world().entity(label).get::<TextColor>().unwrap().0;
    assert_eq!(label_color(&app), colors.text_disabled);

    press(&mut app, button);
    click_and_release(&mut app, button);
    assert!(!app.world().entity(button).contains::<Pressed>());
    assert_eq!(app.world().get_resource::<Activations>().unwrap().0, 0);
    assert_eq!(background(&app, button), colors.background_primary);

    app.world_mut()
        .entity_mut(button)
        .remove::<InteractionDisabled>();
    app.update();
    app.update();
    assert_eq!(label_color(&app), colors.text_primary);
}

#[test]
fn a_push_button_puts_its_icon_where_its_icon_placement_says() {
    let mut app = headless_app();
    let button = app.world_mut().spawn(PushButton::new("Label", ">")).id();
    app.update();
    app.update();
    let direction = |app: &App| {
        app.world()
            .entity(button)
            .get::<Node>()
            .unwrap()
            .flex_direction
    };
    assert_eq!(direction(&app), FlexDirection::Row);
    for (placement, expected) in [
        (IconPlacement::Left, FlexDirection::RowReverse),
        (IconPlacement::Top, FlexDirection::ColumnReverse),
        (IconPlacement::Bottom, FlexDirection::Column),
        (IconPlacement::Right, FlexDirection::Row),
    ] {
        app.world_mut().entity_mut(button).insert(placement);
        app.update();
        app.update();
        assert_eq!(direction(&app), expected);
    }
}

#[test]
fn a_compact_push_button_is_small_and_keeps_it_after_a_theme_change() {
    let mut app = headless_app();
    let button = spawn_push_button(&mut app);
    app.world_mut()
        .entity_mut(button)
        .insert(ButtonSize::Compact);
    app.update();
    app.update();

    let label = app
        .world()
        .entity(button)
        .get::<PushButtonRefs>()
        .unwrap()
        .label();
    let check = |app: &App| {
        let theme = app.world().get_resource::<Theme>().unwrap();
        let node = app.world().entity(button).get::<Node>().unwrap();
        assert_eq!(node.padding, theme.compact_button_padding);
        assert_eq!(node.height, Val::Px(28.0));
        assert_eq!(node.border_radius, BorderRadius::all(Val::Px(6.0)));
        assert!(
            app.world()
                .entity(button)
                .get::<BoxShadow>()
                .unwrap()
                .0
                .is_empty()
        );
        let font = app.world().entity(label).get::<TextFont>().unwrap();
        assert_eq!(font.font_size, FontSize::Rem(0.6));
        assert_eq!(font.weight, FontWeight::SEMIBOLD);
    };
    check(&app);

    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .light_dark_toggle();
    app.update();
    app.update();
    check(&app);

    app.world_mut()
        .entity_mut(button)
        .insert(ButtonSize::Regular);
    app.update();
    app.update();
    let theme = app.world().get_resource::<Theme>().unwrap();
    let node = app.world().entity(button).get::<Node>().unwrap();
    assert_eq!(node.padding, theme.item_padding);
    assert_eq!(node.height, Val::Auto);
    assert!(
        !app.world()
            .entity(button)
            .get::<BoxShadow>()
            .unwrap()
            .0
            .is_empty()
    );
}

#[test]
fn a_push_button_with_no_default_hover_rests_at_the_primary_background() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let owned = app
        .world_mut()
        .spawn((
            PushButton::from_label("Owned"),
            NoDefaultHover,
            ChildOf(root),
        ))
        .id();
    let plain = app
        .world_mut()
        .spawn((PushButton::from_label("Plain"), ChildOf(root)))
        .id();
    app.update();
    app.update();
    let light = DEFAULT_LIGHT_THEME_COLORS;
    let dark = DEFAULT_DARK_THEME_COLORS;

    pointer_over_or_out(&mut app, owned, true);
    pointer_over_or_out(&mut app, plain, true);
    assert_eq!(background(&app, owned), light.background_primary);
    assert_eq!(background(&app, plain), light.hovered_item);

    press(&mut app, owned);
    press(&mut app, plain);
    assert!(app.world().entity(owned).contains::<Pressed>());
    assert_eq!(background(&app, owned), light.background_primary);
    assert_eq!(background(&app, plain), light.pressed_background);

    app.world_mut().entity_mut(plain).insert(Hovered(true));
    hover_and_toggle_theme(&mut app, owned);
    assert_eq!(background(&app, owned), dark.background_primary);
    assert_eq!(background(&app, plain), dark.pressed_background);
}

#[test]
fn inserting_a_push_button_again_changes_its_text_in_place_and_keeps_its_label_in_step() {
    let mut app = headless_app();
    let button = spawn_push_button(&mut app);
    let refs = *app.world().entity(button).get::<PushButtonRefs>().unwrap();

    app.world_mut()
        .entity_mut(button)
        .insert(PushButton::from_label("Stop"));
    app.update();
    app.update();

    let after = *app.world().entity(button).get::<PushButtonRefs>().unwrap();
    assert_eq!(after, refs, "no respawn, refs kept");
    assert_eq!(text_of(&app, after.label()), "Stop");
    assert_eq!(accessible_label(&app, button).as_deref(), Some("Stop"));
    assert_eq!(
        app.world().entity(button).get::<Children>().unwrap().len(),
        1,
        "no second label"
    );

    app.world_mut().trigger(Activate { entity: button });
    app.update();
    assert_eq!(app.world().get_resource::<Activations>().unwrap().0, 1);
}

#[test]
fn a_push_button_inserted_several_times_keeps_one_label_and_one_observer() {
    let mut app = headless_app();
    let button = spawn_push_button(&mut app);
    let refs = *app.world().entity(button).get::<PushButtonRefs>().unwrap();

    for text in ["One", "Two", "Three"] {
        app.world_mut()
            .entity_mut(button)
            .insert(PushButton::from_label(text));
        app.update();
        app.update();
    }

    let after = *app.world().entity(button).get::<PushButtonRefs>().unwrap();
    assert_eq!(after, refs);
    assert_eq!(text_of(&app, after.label()), "Three");
    assert_eq!(
        app.world().entity(button).get::<Children>().unwrap().len(),
        1
    );
    app.world_mut().trigger(Activate { entity: button });
    app.update();
    assert_eq!(app.world().get_resource::<Activations>().unwrap().0, 1);
}

#[test]
fn a_push_button_gains_and_loses_its_icon_when_inserted_again() {
    let mut app = headless_app();
    let button = spawn_push_button(&mut app);
    let label_id = app
        .world()
        .entity(button)
        .get::<PushButtonRefs>()
        .unwrap()
        .label();

    app.world_mut()
        .entity_mut(button)
        .insert(PushButton::new("Go", "+"));
    app.update();
    app.update();

    let refs = *app.world().entity(button).get::<PushButtonRefs>().unwrap();
    assert_eq!(refs.label(), label_id);
    let icon = refs.icon().unwrap();
    assert_eq!(text_of(&app, icon), "+");
    assert_eq!(accessible_label(&app, button).as_deref(), Some("Go"));
    assert!(
        app.world().entity(icon).get::<TextFont>().is_some(),
        "the new icon is themed"
    );

    app.world_mut()
        .entity_mut(button)
        .insert(PushButton::new("Go", "-"));
    app.update();
    app.update();
    let refs = *app.world().entity(button).get::<PushButtonRefs>().unwrap();
    assert_eq!(refs.icon(), Some(icon));
    assert_eq!(text_of(&app, icon), "-");

    app.world_mut()
        .entity_mut(button)
        .insert(PushButton::from_label("Go"));
    app.update();
    app.update();
    let refs = *app.world().entity(button).get::<PushButtonRefs>().unwrap();
    assert_eq!(refs.icon(), None);
    assert!(app.world().get_entity(icon).is_err(), "the icon is gone");
    assert_eq!(
        app.world().entity(button).get::<Children>().unwrap().len(),
        1
    );
}

#[test]
fn no_default_hover_inserted_after_spawn_stops_the_hover_colors() {
    let mut app = headless_app();
    let button = spawn_push_button(&mut app);
    app.world_mut().entity_mut(button).insert(NoDefaultHover);
    app.update();

    press(&mut app, button);

    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert_eq!(background(&app, button), colors.background_primary);
}

#[test]
fn no_default_hover_removed_after_spawn_brings_the_hover_colors_back() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("Go"), NoDefaultHover, ChildOf(root)))
        .id();
    app.update();
    app.update();
    app.world_mut()
        .entity_mut(button)
        .remove::<NoDefaultHover>();
    app.update();

    press(&mut app, button);

    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert_eq!(background(&app, button), colors.pressed_background);
}

#[test]
fn a_toned_push_button_keeps_its_tone_through_hover_press_and_a_new_theme() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((
            PushButton::from_label("Delete").with_tone(Tone::Danger),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    let look = |app: &App| {
        let world = app.world();
        let label = world.get::<PushButtonRefs>(button).unwrap().label();
        (
            background(app, button),
            world.get::<TextColor>(label).unwrap().0,
            world.get::<BorderColor>(button).unwrap().top,
        )
    };

    let c = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(
        look(&app),
        (c.background_primary, c.warning_text, c.warning_border)
    );

    hover_and_toggle_theme(&mut app, button);
    assert!(is_hovered(&app, button));
    let c = DEFAULT_DARK_THEME_COLORS;
    assert_eq!(
        look(&app),
        (c.hovered_item, c.warning_text, c.warning_border)
    );

    press(&mut app, button);
    assert_eq!(
        look(&app),
        (c.pressed_background, c.text_primary, c.warning_border)
    );

    app.world_mut()
        .entity_mut(button)
        .remove::<Pressed>()
        .insert((ToggleState(true), InteractionDisabled));
    app.update();
    assert_eq!(
        look(&app),
        (c.background_primary, c.text_disabled, c.border)
    );

    app.world_mut()
        .entity_mut(button)
        .remove::<InteractionDisabled>();
    app.update();
    assert_eq!(look(&app), (c.danger, c.danger_text, c.danger));

    app.world_mut()
        .entity_mut(button)
        .remove::<ToggleState>()
        .insert(PushButton::from_label("Delete"));
    app.update();
    app.update();
    assert_eq!(look(&app).1, c.text_primary);
    assert_eq!(look(&app).2, c.border);
}
