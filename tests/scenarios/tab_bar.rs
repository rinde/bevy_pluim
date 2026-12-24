//! Scenario tests of `TabBar`.

use bevy::a11y::AccessibilityNode;
use bevy::input::ButtonState;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::ui::auto_directional_navigation::AutoDirectionalNavigation;
use bevy::ui::{InteractionDisabled, Selected};
use bevy::ui_widgets::Tab;
use bevy::window::PrimaryWindow;
use bevy_pluim::push_button::PushButton;
use bevy_pluim::select::{Item, Selection, SelectionValue};
use bevy_pluim::tab_bar::{TabBar, TabBarTab};

use crate::common::{spawn_camera_and_root, widgets_app};
use crate::{directional_navigation_app, focus_of, named, navigate_with_arrow_keys, send_key};

fn tab_bar_beside_a_button(app: &mut App) -> [Entity; 2] {
    app.add_observer(|added: On<Add<Tab>>, mut commands: Commands| {
        commands
            .entity(added.entity)
            .insert(AutoDirectionalNavigation::default());
    });
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn(Node {
            column_gap: px(20),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Name::new("nav tab bar"),
                TabBar,
                Selection::builder()
                    .one()
                    .build_with_items(["A", "B"].map(Item::new)),
            ));
            row.spawn((Name::new("Beside"), PushButton::from_label("Beside")));
        });
    });
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .entity_mut(window)
        .observe(navigate_with_arrow_keys);
    app.update();
    app.update();
    let bar = named(app, "nav tab bar");
    app.world()
        .entity(bar)
        .get::<Children>()
        .unwrap()
        .iter()
        .filter(|c| app.world().entity(*c).contains::<TabBarTab>())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

#[test]
fn a_held_arrow_key_does_not_move_the_focus_out_of_a_tab_bar() {
    let mut app = directional_navigation_app();
    let [a, b] = tab_bar_beside_a_button(&mut app);
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(b, FocusCause::Navigated);
    app.update();

    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Pressed, false);
    assert_eq!(focus_of(&app), Some(a), "the first press wraps round");
    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Pressed, true);
    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Pressed, true);
    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Released, false);

    assert_eq!(focus_of(&app), Some(a));
}

#[test]
fn a_disabled_selected_tab_stays_selected() {
    let mut app = widgets_app();
    let [a, b] = tab_bar_beside_a_button(&mut app);
    let bar = named(&mut app, "nav tab bar");
    let indicator = app
        .world()
        .entity(bar)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|c| !app.world().entity(*c).contains::<TabBarTab>())
        .unwrap();
    // Marked, announced as selected and backed by the indicator.
    let looks_selected = |app: &App, tab: Entity| {
        let world = app.world();
        let node = world.get::<AccessibilityNode>(tab).unwrap();
        world.entity(tab).contains::<Selected>()
            && node.is_selected() == Some(true)
            && world.get::<Node>(indicator).unwrap().display != Display::None
    };

    app.world_mut().entity_mut(a).insert(InteractionDisabled);
    app.update();
    app.update();
    assert!(looks_selected(&app, a));

    // A focus change makes the tab list derive its marks again.
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(b, FocusCause::Navigated);
    app.update();
    app.update();
    assert!(looks_selected(&app, a));
    assert!(!app.world().entity(b).contains::<Selected>());

    // A selection that moves to and from the disabled tab moves the mark with it.
    for tab in [b, a] {
        let item = app.world().get::<TabBarTab>(tab).unwrap().item();
        app.world_mut()
            .entity_mut(bar)
            .insert(Selection::Value(SelectionValue::One(item)));
        app.update();
        app.update();
        let other = if tab == a { b } else { a };
        assert!(looks_selected(&app, tab));
        assert!(!app.world().entity(other).contains::<Selected>());
    }
}
