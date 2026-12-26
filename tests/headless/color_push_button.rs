//! `color_push_button` tests.

use crate::helpers::{
    Activations, background, click_and_release, headless_app, hover, hover_and_toggle_theme, label,
    pointer_over_or_out, press, wheel_app,
};
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Activate;
use bevy_pluim::color_push_button::{ColorPushButton, ColorSquareRef};
use bevy_pluim::push_button::NoDefaultHover;
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, Theme};

#[test]
fn a_disabled_color_push_button_shows_the_disabled_border_and_does_not_activate() {
    let mut app = headless_app();
    app.init_resource::<Activations>();
    let button = app
        .world_mut()
        .spawn(ColorPushButton::new(Color::BLACK))
        .id();
    app.world_mut()
        .entity_mut(button)
        .observe(|_: On<Activate>, mut n: ResMut<Activations>| n.0 += 1);
    app.update();
    app.update();
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    let border = |app: &App| app.world().entity(button).get::<BorderColor>().unwrap().top;
    assert_eq!(border(&app), colors.border);

    app.world_mut()
        .entity_mut(button)
        .insert(InteractionDisabled);
    app.update();
    app.update();
    assert_eq!(border(&app), colors.text_disabled);
    press(&mut app, button);
    click_and_release(&mut app, button);
    assert_eq!(app.world().get_resource::<Activations>().unwrap().0, 0);

    app.world_mut()
        .entity_mut(button)
        .remove::<InteractionDisabled>();
    app.update();
    app.update();
    assert_eq!(border(&app), colors.border);
    press(&mut app, button);
    click_and_release(&mut app, button);
    assert_eq!(app.world().get_resource::<Activations>().unwrap().0, 1);
}

fn square_colors(app: &App, button: Entity) -> (Color, Color) {
    let square = app.world().get::<ColorSquareRef>(button).unwrap().entity();
    let square = app.world().entity(square);
    (
        square.get::<BackgroundColor>().unwrap().0,
        square.get::<BorderColor>().unwrap().top,
    )
}

fn spawn_color_button(app: &mut App, color: Color) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((ColorPushButton::new(color), ChildOf(root)))
        .id();
    app.update();
    button
}

#[test]
fn a_new_color_updates_the_square_the_border_and_the_name_of_a_color_push_button() {
    use bevy::color::palettes::tailwind::{AMBER_100, RED_900};
    let (dark, light): (Color, Color) = (RED_900.into(), AMBER_100.into());
    let mut app = headless_app();
    let button = spawn_color_button(&mut app, dark);
    let square = app.world().get::<ColorSquareRef>(button).unwrap().entity();
    assert_eq!(square_colors(&app, button), (dark, dark.lighter(0.1)));
    assert_eq!(label(&app, button), Some("red-900"));

    app.world_mut()
        .entity_mut(button)
        .insert(ColorPushButton::new(light));
    app.update();

    assert_eq!(square_colors(&app, button), (light, light.darker(0.1)));
    assert_eq!(label(&app, button), Some("amber-100"));
    assert_eq!(
        app.world().get::<ColorSquareRef>(button).unwrap().entity(),
        square,
        "the square is kept"
    );
}

#[test]
fn two_inserts_of_a_color_push_button_in_one_command_batch_build_one_square() {
    let mut app = headless_app();
    let button = app.world_mut().spawn(Node::default()).id();
    app.world_mut().commands().insert_batch([
        (button, ColorPushButton::new(Color::BLACK)),
        (button, ColorPushButton::new(Color::WHITE)),
    ]);
    app.world_mut().flush();
    app.update();

    assert_eq!(app.world().get::<Children>(button).unwrap().len(), 1);
    assert_eq!(square_colors(&app, button).0, Color::WHITE);
    assert_eq!(label(&app, button), Some("#ffffff"));
}

#[test]
fn a_color_push_button_is_colored_while_hovered_and_pressed() {
    let mut app = wheel_app();
    let button = spawn_color_button(&mut app, Color::BLACK);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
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
fn changing_the_theme_under_a_hovered_color_push_button_keeps_it_hovered() {
    let mut app = headless_app();
    let button = spawn_color_button(&mut app, Color::BLACK);

    hover_and_toggle_theme(&mut app, button);

    assert_eq!(
        background(&app, button),
        DEFAULT_DARK_THEME_COLORS.hovered_item
    );
}

#[test]
fn a_color_push_button_without_default_hover_stays_at_rest() {
    let mut app = headless_app();
    let button = spawn_color_button(&mut app, Color::BLACK);
    app.world_mut().entity_mut(button).insert(NoDefaultHover);
    app.update();
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();

    pointer_over_or_out(&mut app, button, true);
    press(&mut app, button);

    assert_eq!(background(&app, button), colors.background_primary);
}
