//! `icon` tests.

use crate::helpers::{headless_app, toggle_theme};
use bevy::prelude::*;
use bevy_pluim::icon::{Icon, IconColor};
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS};

#[test]
fn an_icon_is_tinted_with_the_text_color_and_follows_a_theme_change() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let icon = app
        .world_mut()
        .spawn((Icon::bundle(Handle::default(), 18.0), ChildOf(root)))
        .id();
    let active = app
        .world_mut()
        .spawn((
            Icon::bundle_with_color(Handle::default(), 24.0, IconColor::AccentText),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();

    let tint = |app: &App, e: Entity| app.world().get::<ImageNode>(e).unwrap().color;
    assert_eq!(tint(&app, icon), DEFAULT_LIGHT_THEME_COLORS.text_primary);
    assert_eq!(tint(&app, active), DEFAULT_LIGHT_THEME_COLORS.accent_text);
    let node = app.world().get::<Node>(icon).unwrap();
    assert_eq!((node.width, node.height), (Val::Px(18.0), Val::Px(18.0)));

    toggle_theme(&mut app);
    app.update();

    assert_eq!(tint(&app, icon), DEFAULT_DARK_THEME_COLORS.text_primary);
    assert_eq!(tint(&app, active), DEFAULT_DARK_THEME_COLORS.accent_text);

    app.world_mut().entity_mut(icon).insert(Icon {
        color: IconColor::AccentSubtleText,
    });
    app.update();
    assert_eq!(
        tint(&app, icon),
        DEFAULT_DARK_THEME_COLORS.accent_subtle_text
    );
}
