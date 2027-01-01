//! `plugin` tests.

use crate::helpers::{headless_app, press_key_on, spawn_toolbar, three_chips, ui_root_count};
use bevy::MinimalPlugins;
use bevy::camera::ClearColor;
use bevy::ecs::schedule::{LogLevel, ScheduleBuildSettings, ScheduleLabel};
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
fn no_schedule_of_the_widgets_has_a_redundant_hierarchy_edge() {
    let mut app = headless_app();
    for label in [
        First.intern(),
        PreUpdate.intern(),
        Update.intern(),
        PostUpdate.intern(),
        Last.intern(),
    ] {
        let built = app.world_mut().schedule_scope(label, |world, schedule| {
            schedule.set_build_settings(ScheduleBuildSettings {
                hierarchy_detection: LogLevel::Error,
                ..default()
            });
            schedule.initialize(world).map(|_| ())
        });
        assert!(built.is_ok(), "{label:?}: {built:?}");
    }
}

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

#[test]
fn a_detached_node_is_a_ui_root_until_it_is_parented_again() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let node = app.world_mut().spawn((Node::default(), ChildOf(root))).id();

    app.world_mut().entity_mut(node).remove::<ChildOf>();

    let detached = app.world().entity(node);
    assert!(detached.contains::<UiRoot>());
    assert!(detached.contains::<TabGroup>());
    assert_eq!(detached.get::<Name>().unwrap().as_str(), "UiRoot");

    app.world_mut().entity_mut(node).insert(ChildOf(root));

    let attached = app.world().entity(node);
    assert!(!attached.contains::<UiRoot>());
    assert!(!attached.contains::<TabGroup>());
    assert!(!attached.contains::<Name>());
}

#[test]
fn a_detached_node_keeps_its_own_name_and_tab_group() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let node = app
        .world_mut()
        .spawn((
            Node::default(),
            Name::new("dialog"),
            TabGroup::new(3),
            ChildOf(root),
        ))
        .id();

    for attach in [false, true] {
        let mut entity = app.world_mut().entity_mut(node);
        if attach {
            entity.insert(ChildOf(root));
        } else {
            entity.remove::<ChildOf>();
        }
        let entity = app.world().entity(node);
        assert_eq!(entity.contains::<UiRoot>(), !attach);
        assert_eq!(entity.get::<Name>().unwrap().as_str(), "dialog");
        assert_eq!(entity.get::<TabGroup>().unwrap().order, 3);
    }
}

#[test]
fn a_root_that_loses_its_node_is_not_a_ui_root_until_it_has_one_again() {
    let mut app = headless_app();
    let entity = app.world_mut().spawn(Node::default()).id();

    app.world_mut().entity_mut(entity).remove::<Node>();

    let without = app.world().entity(entity);
    assert!(!without.contains::<UiRoot>());
    assert!(!without.contains::<TabGroup>());
    assert!(!without.contains::<Name>());

    app.world_mut().entity_mut(entity).insert(Node::default());

    assert!(app.world().entity(entity).contains::<UiRoot>());
}

#[test]
fn a_root_that_loses_its_node_keeps_its_own_name_and_tab_group() {
    let mut app = headless_app();
    let entity = app
        .world_mut()
        .spawn((Node::default(), Name::new("dialog"), TabGroup::new(3)))
        .id();

    app.world_mut().entity_mut(entity).remove::<Node>();

    let entity = app.world().entity(entity);
    assert!(!entity.contains::<UiRoot>());
    assert_eq!(entity.get::<Name>().unwrap().as_str(), "dialog");
    assert_eq!(entity.get::<TabGroup>().unwrap().order, 3);
}

#[test]
fn a_detached_node_aimed_at_another_camera_is_not_a_ui_root() {
    let mut app = headless_app();
    let camera = app.world_mut().spawn_empty().id();
    let root = app.world_mut().spawn(Node::default()).id();
    let node = app
        .world_mut()
        .spawn((Node::default(), UiTargetCamera(camera), ChildOf(root)))
        .id();

    app.world_mut().entity_mut(node).remove::<ChildOf>();

    assert!(!app.world().entity(node).contains::<UiRoot>());
}

#[test]
fn despawning_a_tree_marks_nothing_as_a_ui_root() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let child = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
    app.world_mut().spawn((Node::default(), ChildOf(child)));

    app.world_mut().despawn(root);
    app.update();

    assert_eq!(ui_root_count(&mut app), 0);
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

/// Where the eight presses of Tab from `a`, the first control, end up, for a tab group of the
/// app holding `b1` and `b2`, `wrapped` in a plain node or directly under the root.
fn tab_past_an_app_group(wrapped: bool) -> (Vec<Entity>, [Entity; 4]) {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let a = tab_stop(&mut app, root);
    let parent = if wrapped {
        app.world_mut().spawn((Node::default(), ChildOf(root))).id()
    } else {
        root
    };
    let group = app
        .world_mut()
        .spawn((Node::default(), TabGroup::new(0), ChildOf(parent)))
        .id();
    let b1 = tab_stop(&mut app, group);
    let b2 = tab_stop(&mut app, group);
    let c = tab_stop(&mut app, root);
    app.update();
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(a, FocusCause::Navigated);
    app.update();

    let mut visited = Vec::new();
    for shift in [false, true] {
        if shift {
            press_key_on(&mut app, KeyCode::ShiftLeft);
        }
        for _ in 0..8 {
            press_key_on(&mut app, KeyCode::Tab);
            visited.push(
                app.world()
                    .get_resource::<InputFocus>()
                    .unwrap()
                    .get()
                    .unwrap(),
            );
        }
    }
    (visited, [a, b1, b2, c])
}

#[test]
fn tab_and_shift_tab_visit_every_control_past_a_wrapped_tab_group_of_the_app() {
    let (visited, controls) = tab_past_an_app_group(true);

    // The two groups share an order, so only the rounds are fixed, not which comes first.
    for eight in visited.chunks(8) {
        assert_eq!(eight[..4], eight[4..]);
        for control in controls {
            assert!(eight[..4].contains(&control), "{eight:?}");
        }
    }
}

// Fails once Bevy lists such a group once: then drop the limit from the docs.
#[test]
fn a_tab_group_of_the_app_directly_under_the_root_traps_tab() {
    let (visited, controls) = tab_past_an_app_group(false);

    // Which control is left out depends on entity ids, so any resource added by a plugin moves it.
    assert!(
        controls
            .iter()
            .any(|control| !visited[..8].contains(control)),
        "{visited:?}"
    );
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
