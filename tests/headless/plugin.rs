//! `plugin` tests.

use crate::helpers::{headless_app, press_key_on, spawn_toolbar, three_chips, ui_root_count};
use bevy::MinimalPlugins;
use bevy::camera::ClearColor;
use bevy::input::InputPlugin;
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::DefaultPickingPlugins;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowPlugin};
use bevy_pluim::UiRoot;
use bevy_pluim::WidgetsPlugin;
use bevy_pluim::filter_chips::FilterChips;
use bevy_pluim::gallery::{Gallery, GalleryCard};
use bevy_pluim::select::{Item, Selection};
use bevy_pluim::toolbar::ToolbarStyle;

#[test]
fn add_ui_root_inserts_ui_root_on_the_single_root_node() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();

    app.update();

    assert!(app.world().entity(root).contains::<UiRoot>());
}

#[test]
fn a_node_parented_after_its_node_was_added_is_not_a_ui_root() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let child = app.world_mut().spawn(Node::default()).id();
    assert!(app.world().entity(child).contains::<UiRoot>());

    app.world_mut().entity_mut(child).insert(ChildOf(root));
    app.update();

    assert!(!app.world().entity(child).contains::<UiRoot>());
    assert!(app.world().entity(root).contains::<UiRoot>());
    let roots = app
        .world_mut()
        .query_filtered::<(), With<UiRoot>>()
        .iter(app.world())
        .count();
    assert_eq!(roots, 1);
}

#[derive(Debug, Copy, Clone)]
enum Attach {
    AddChild,
    InsertChildOf,
}

fn tab_stop(app: &mut App, parent: Entity) -> Entity {
    app.world_mut()
        .spawn((Node::default(), TabIndex(0), ChildOf(parent)))
        .id()
}

#[test]
fn tab_and_shift_tab_visit_every_control_of_a_group_attached_after_it_was_spawned() {
    for attach in [Attach::AddChild, Attach::InsertChildOf] {
        let mut app = headless_app();
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let root = app.world_mut().spawn(Node::default()).id();
        let a = tab_stop(&mut app, root);
        let group = app.world_mut().spawn(Node::default()).id();
        let b1 = tab_stop(&mut app, group);
        let b2 = tab_stop(&mut app, group);
        match attach {
            Attach::AddChild => {
                app.world_mut().entity_mut(root).add_child(group);
            }
            Attach::InsertChildOf => {
                app.world_mut().entity_mut(group).insert(ChildOf(root));
            }
        }
        let c = tab_stop(&mut app, root);
        app.update();
        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(a, FocusCause::Navigated);
        app.update();

        let visit = |app: &mut App| {
            let mut visited = Vec::new();
            for _ in 0..8 {
                press_key_on(app, KeyCode::Tab);
                visited.push(
                    app.world()
                        .get_resource::<InputFocus>()
                        .unwrap()
                        .get()
                        .unwrap(),
                );
            }
            visited
        };
        assert_eq!(visit(&mut app), [b1, b2, c, a, b1, b2, c, a], "{attach:?}");
        press_key_on(&mut app, KeyCode::ShiftLeft);
        assert_eq!(visit(&mut app), [c, b2, b1, a, c, b2, b1, a], "{attach:?}");
    }
}

#[test]
fn a_parented_node_loses_the_name_and_tab_group_that_came_with_ui_root() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let child = app.world_mut().spawn(Node::default()).id();

    app.world_mut().entity_mut(root).add_child(child);

    let child = app.world().entity(child);
    assert!(!child.contains::<Name>());
    assert!(!child.contains::<TabGroup>());
    assert!(app.world().entity(root).contains::<TabGroup>());
}

#[test]
fn a_parented_node_keeps_the_name_and_tab_group_of_the_app() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let spawned_with = app
        .world_mut()
        .spawn((Node::default(), Name::new("menu"), TabGroup::new(0)))
        .id();
    let inserted_later = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .entity_mut(inserted_later)
        .insert((Name::new("dialog"), TabGroup::new(3)));

    app.world_mut()
        .entity_mut(root)
        .add_children(&[spawned_with, inserted_later]);

    for (node, name, order) in [(spawned_with, "menu", 0), (inserted_later, "dialog", 3)] {
        let node = app.world().entity(node);
        assert!(!node.contains::<UiRoot>());
        assert_eq!(node.get::<Name>().unwrap().as_str(), name);
        assert_eq!(node.get::<TabGroup>().unwrap().order, order);
    }
}

#[test]
fn a_root_node_aimed_at_another_camera_is_not_the_ui_root() {
    let mut app = headless_app();
    let camera = app.world_mut().spawn_empty().id();
    let foreign_root = app
        .world_mut()
        .spawn((Node::default(), UiTargetCamera(camera)))
        .id();
    let root = app.world_mut().spawn(Node::default()).id();

    app.update();

    assert!(!app.world().entity(foreign_root).contains::<UiRoot>());
    assert!(app.world().entity(root).contains::<UiRoot>());
}

#[test]
fn two_app_root_nodes_are_reported_instead_of_panicking() {
    let mut app = headless_app();
    let first = app.world_mut().spawn(Node::default()).id();
    let second = app.world_mut().spawn(Node::default()).id();

    app.update();

    assert!(app.world().entity(first).contains::<UiRoot>());
    assert!(app.world().entity(second).contains::<UiRoot>());
}

#[test]
fn widgets_plugin_and_ui_widgets_plugins_work_in_either_order() {
    for widgets_first in [true, false] {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(WindowPlugin {
            primary_window: None,
            ..default()
        });
        app.add_plugins(InputPlugin);
        app.add_plugins(DefaultPickingPlugins);
        app.init_resource::<ClearColor>();
        if widgets_first {
            app.add_plugins(WidgetsPlugin);
            app.add_plugins(bevy::ui_widgets::UiWidgetsPlugins);
        } else {
            app.add_plugins(bevy::ui_widgets::UiWidgetsPlugins);
            app.add_plugins(WidgetsPlugin);
        }
        // Building and finishing the app is the test: a duplicate plugin panics.
        app.finish();
        app.cleanup();
    }
}

#[test]
fn a_toolbar_in_either_style_leaves_exactly_one_ui_root() {
    for style in [ToolbarStyle::Filled, ToolbarStyle::Underlined] {
        let mut app = headless_app();
        spawn_toolbar(&mut app, style, Selection::builder().one());
        assert_eq!(ui_root_count(&mut app), 1, "{style:?}");
    }
}

#[test]
fn filter_chips_and_a_gallery_leave_exactly_one_ui_root() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let chips_selection = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(three_chips().map(|data| Item { data })),
        )
        .id();
    app.world_mut().spawn((
        FilterChips,
        Selection::reference(chips_selection),
        ChildOf(root),
    ));
    let cards_selection = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["a", "b"].map(|label| Item {
                    data: GalleryCard::new(Handle::default(), label, "G"),
                })),
        )
        .id();
    app.world_mut().spawn((
        Gallery,
        Selection::reference(cards_selection),
        ChildOf(root),
    ));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(ui_root_count(&mut app), 1);
}
