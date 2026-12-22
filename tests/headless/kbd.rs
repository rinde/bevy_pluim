//! `kbd` tests.

use crate::helpers::{headless_app, toggle_theme};
use bevy::prelude::*;
use bevy_pluim::kbd::Kbd;
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS};

#[test]
fn a_kbd_shows_its_key_with_a_border_and_follows_a_theme_change() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let kbd = app.world_mut().spawn((Kbd::new("Esc"), ChildOf(root))).id();
    app.update();
    app.update();

    let state = |app: &App| {
        let e = app.world().entity(kbd);
        (
            e.get::<Text>().unwrap().0.clone(),
            e.get::<BorderColor>().unwrap().top,
            e.get::<TextColor>().unwrap().0,
        )
    };
    assert_eq!(
        state(&app),
        (
            "Esc".to_string(),
            DEFAULT_LIGHT_THEME_COLORS.border,
            DEFAULT_LIGHT_THEME_COLORS.text_secondary
        )
    );

    toggle_theme(&mut app);
    app.update();

    assert_eq!(
        state(&app),
        (
            "Esc".to_string(),
            DEFAULT_DARK_THEME_COLORS.border,
            DEFAULT_DARK_THEME_COLORS.text_secondary
        )
    );
}
