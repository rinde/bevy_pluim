//! `divider` tests.

use crate::helpers::{background, headless_app, toggle_theme};
use bevy::prelude::*;
use bevy_pluim::divider::Divider;
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS};

#[test]
fn a_divider_has_the_divider_color_and_follows_a_theme_change() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let horizontal = app
        .world_mut()
        .spawn((Divider::horizontal(), ChildOf(root)))
        .id();
    let vertical = app
        .world_mut()
        .spawn((Divider::vertical(), ChildOf(root)))
        .id();
    app.update();
    app.update();

    for divider in [horizontal, vertical] {
        assert_eq!(
            background(&app, divider),
            DEFAULT_LIGHT_THEME_COLORS.divider
        );
    }
    let node = app.world().get::<Node>(horizontal).unwrap();
    assert_eq!((node.height, node.width), (Val::Px(1.0), Val::Auto));
    let node = app.world().get::<Node>(vertical).unwrap();
    assert_eq!((node.width, node.height), (Val::Px(1.0), Val::Auto));

    toggle_theme(&mut app);
    app.update();

    for divider in [horizontal, vertical] {
        assert_eq!(background(&app, divider), DEFAULT_DARK_THEME_COLORS.divider);
    }
}
