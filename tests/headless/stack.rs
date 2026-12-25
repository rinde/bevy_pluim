//! `stack` tests.

use crate::helpers::{
    PanelA, PanelB, app_with_stack_child, headless_app, headless_app_with, item_entities_of,
    no_entity_with, node_display, single_entity_with, spawn_panel_a, spawn_panel_b, ui_root_count,
};
use bevy::MinimalPlugins;
use bevy::asset::AssetPlugin;
use bevy::camera::ClearColor;
use bevy::camera::visibility::VisibilityPlugin;
use bevy::input::InputPlugin;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::mesh::MeshPlugin;
use bevy::picking::DefaultPickingPlugins;
use bevy::prelude::*;
use bevy::window::WindowPlugin;
use bevy_pluim::WidgetsPlugin;
use bevy_pluim::panel::Panel;
use bevy_pluim::push_button::PushButton;
use bevy_pluim::select::{Item, ItemOf, ItemValues, Selection, SelectionValue};
use bevy_pluim::stack::{Stack, StackChildSpawner, StackItem};

fn spawn_panel_scene(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn_scene(
        &mut commands,
        bsn! {
            PanelA
            Children [ PanelB ]
        },
    );
}

#[test]
fn a_stack_child_can_be_spawned_from_a_scene() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(WindowPlugin {
        primary_window: None,
        ..default()
    });
    app.add_plugins(InputPlugin);
    app.add_plugins(DefaultPickingPlugins);
    app.add_plugins((AssetPlugin::default(), bevy::scene::ScenePlugin));
    app.init_resource::<ClearColor>();
    app.add_plugins(WidgetsPlugin);
    app.finish();
    app.cleanup();
    let create = app.world_mut().register_system(spawn_panel_scene);

    let selection_ref = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items([(Item::new("a"), StackItem::new(create))]),
        )
        .id();
    let root = app.world_mut().spawn(Node::default()).id();
    let stack = app
        .world_mut()
        .spawn((Node::default(), Stack { selection_ref }, ChildOf(root)))
        .id();

    for _ in 0..4 {
        app.update();
    }

    let panel = single_entity_with::<PanelA>(&mut app);
    let stack_children = app.world().entity(stack).get::<Children>().unwrap();
    assert!(stack_children.contains(&panel));
    assert_eq!(node_display(&app, panel), Display::Flex);
    let panel_b = single_entity_with::<PanelB>(&mut app);
    assert!(
        app.world()
            .entity(panel)
            .get::<Children>()
            .unwrap()
            .contains(&panel_b)
    );
    assert_eq!(ui_root_count(&mut app), 1);
}

fn spawn_real_panel(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn(&mut commands, Panel::new("Trains"));
}

#[test]
fn a_panel_spawned_through_a_stack_keeps_its_own_width() {
    let mut app =
        app_with_stack_child(|world| StackItem::new(world.register_system(spawn_real_panel)));
    let panel = single_entity_with::<Panel>(&mut app);
    let width = app.world().entity(panel).get::<Node>().unwrap().width;
    assert_eq!(width, Val::Px(bevy_pluim::panel::PANEL_WIDTH_PX));
}

#[test]
fn a_stack_child_without_a_node_of_its_own_gets_a_default_one() {
    let mut app =
        app_with_stack_child(|world| StackItem::new(world.register_system(spawn_panel_a)));
    let child = single_entity_with::<PanelA>(&mut app);
    assert_eq!(
        app.world().entity(child).get::<Node>().unwrap().width,
        Node::default().width
    );
}

#[test]
fn a_stack_shows_only_the_selected_child_and_switches_on_selection_change() {
    let mut app = headless_app();
    let create_a = app.world_mut().register_system(spawn_panel_a);
    let create_b = app.world_mut().register_system(spawn_panel_b);

    let selection_ref = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items([
            (Item::new("a"), StackItem::new(create_a)),
            (Item::new("b"), StackItem::new(create_b)),
        ]))
        .id();
    let items = app
        .world()
        .get::<ItemValues>(selection_ref)
        .unwrap()
        .iter()
        .collect::<Vec<_>>();
    let (item_a, item_b) = (items[0], items[1]);

    let root = app.world_mut().spawn(Node::default()).id();
    let stack = app
        .world_mut()
        .spawn((Node::default(), Stack { selection_ref }, ChildOf(root)))
        .id();

    app.update();
    app.update();

    let panel_a = single_entity_with::<PanelA>(&mut app);
    assert!(no_entity_with::<PanelB>(&mut app));
    assert!(
        app.world()
            .entity(stack)
            .get::<Children>()
            .unwrap()
            .contains(&panel_a)
    );
    assert_eq!(node_display(&app, panel_a), Display::Flex);

    app.world_mut()
        .entity_mut(selection_ref)
        .insert(Selection::Value(SelectionValue::One(item_b)));

    app.update();
    app.update();

    let panel_b = single_entity_with::<PanelB>(&mut app);
    assert_eq!(node_display(&app, panel_a), Display::None);
    assert_eq!(node_display(&app, panel_b), Display::Flex);

    app.world_mut()
        .entity_mut(selection_ref)
        .insert(Selection::Value(SelectionValue::One(item_a)));

    app.update();
    app.update();

    assert_eq!(node_display(&app, panel_a), Display::Flex);
    assert_eq!(node_display(&app, panel_b), Display::None);
}

fn count_entities_with<C: Component>(app: &mut App) -> usize {
    let world = app.world_mut();
    world.query_filtered::<(), With<C>>().iter(world).count()
}

fn select_one(app: &mut App, selection_ref: Entity, item: Entity) {
    app.world_mut()
        .entity_mut(selection_ref)
        .insert(Selection::Value(SelectionValue::One(item)));
    app.update();
    app.update();
}

#[test]
fn stack_item_accessors_tell_a_creator_from_a_reference() {
    let mut app = headless_app();
    let create = app.world_mut().register_system(spawn_panel_a);

    let direct = StackItem::new(create);
    assert_eq!(direct.creator(), Some(create));
    assert_eq!(direct.reference_id(), None);

    let reusable = StackItem::new_with_reference(7, create);
    assert_eq!(reusable.creator(), Some(create));
    assert_eq!(reusable.reference_id(), Some(7));

    let reference = StackItem::new_reference(7);
    assert_eq!(reference.creator(), None);
    assert_eq!(reference.reference_id(), Some(7));
}

#[test]
fn a_stack_reference_reuses_the_creator_and_the_child_of_its_item() {
    let mut app = headless_app();
    let create_a = app.world_mut().register_system(spawn_panel_a);
    let create_b = app.world_mut().register_system(spawn_panel_b);
    let selection_ref = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items([
            (Item::new("a"), StackItem::new_with_reference(0, create_a)),
            (Item::new("b"), StackItem::new(create_b)),
            (Item::new("a again"), StackItem::new_reference(0)),
        ]))
        .id();
    let items = item_entities_of(&app, selection_ref);
    let root = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .spawn((Node::default(), Stack { selection_ref }, ChildOf(root)));
    app.update();
    app.update();

    let panel_a = single_entity_with::<PanelA>(&mut app);
    select_one(&mut app, selection_ref, items[1]);
    let panel_b = single_entity_with::<PanelB>(&mut app);
    assert_eq!(node_display(&app, panel_a), Display::None);

    select_one(&mut app, selection_ref, items[2]);
    assert_eq!(count_entities_with::<PanelA>(&mut app), 1);
    assert_eq!(node_display(&app, panel_a), Display::Flex);
    assert_eq!(node_display(&app, panel_b), Display::None);

    select_one(&mut app, selection_ref, items[1]);
    select_one(&mut app, selection_ref, items[0]);
    assert_eq!(count_entities_with::<PanelA>(&mut app), 1);
    assert_eq!(node_display(&app, panel_a), Display::Flex);
}

#[test]
fn a_stack_reference_selected_first_creates_the_child_with_the_referenced_creator() {
    let mut app = headless_app();
    let create_a = app.world_mut().register_system(spawn_panel_a);
    let create_b = app.world_mut().register_system(spawn_panel_b);
    let selection_ref = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items([
            (Item::new("b"), StackItem::new(create_b)),
            (Item::new("a"), StackItem::new_with_reference(0, create_a)),
            (Item::new("a again"), StackItem::new_reference(0)),
        ]))
        .id();
    let items = item_entities_of(&app, selection_ref);
    let root = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .spawn((Node::default(), Stack { selection_ref }, ChildOf(root)));
    app.update();
    app.update();
    assert_eq!(count_entities_with::<PanelA>(&mut app), 0);

    select_one(&mut app, selection_ref, items[2]);
    let panel_a = single_entity_with::<PanelA>(&mut app);
    assert_eq!(node_display(&app, panel_a), Display::Flex);
    select_one(&mut app, selection_ref, items[1]);
    assert_eq!(count_entities_with::<PanelA>(&mut app), 1);
}

#[test]
fn a_stack_reference_without_a_matching_creator_hides_the_current_child() {
    let mut app = headless_app();
    let create_a = app.world_mut().register_system(spawn_panel_a);
    let selection_ref = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items([
            (Item::new("a"), StackItem::new(create_a)),
            (Item::new("orphan"), StackItem::new_reference(3)),
        ]))
        .id();
    let items = item_entities_of(&app, selection_ref);
    let root = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .spawn((Node::default(), Stack { selection_ref }, ChildOf(root)));
    app.update();
    app.update();
    let panel_a = single_entity_with::<PanelA>(&mut app);
    assert_eq!(node_display(&app, panel_a), Display::Flex);

    select_one(&mut app, selection_ref, items[1]);
    assert_eq!(node_display(&app, panel_a), Display::None, "no stale panel");

    select_one(&mut app, selection_ref, items[0]);
    assert_eq!(node_display(&app, panel_a), Display::Flex);
    assert_eq!(count_entities_with::<PanelA>(&mut app), 1);
}

#[test]
fn a_stack_over_a_pending_selection_shows_nothing_until_the_first_item_arrives() {
    let mut app = headless_app();
    let create_a = app.world_mut().register_system(spawn_panel_a);
    let selection_ref = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(Vec::<(Item<String>, StackItem)>::new()),
        )
        .id();
    let root = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .spawn((Node::default(), Stack { selection_ref }, ChildOf(root)));
    app.update();
    app.update();
    assert_eq!(count_entities_with::<PanelA>(&mut app), 0);

    app.world_mut().spawn((
        Item::new("a"),
        StackItem::new(create_a),
        ItemOf(selection_ref),
    ));
    app.update();
    app.update();
    app.update();
    let panel_a = single_entity_with::<PanelA>(&mut app);
    assert_eq!(node_display(&app, panel_a), Display::Flex);
}

#[test]
fn a_despawned_stack_does_not_react_to_its_selection_changing() {
    let mut app = headless_app();
    let create_a = app.world_mut().register_system(spawn_panel_a);
    let create_b = app.world_mut().register_system(spawn_panel_b);
    let selection_ref = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items([
            (Item::new("a"), StackItem::new(create_a)),
            (Item::new("b"), StackItem::new(create_b)),
        ]))
        .id();
    let items = app
        .world()
        .get::<ItemValues>(selection_ref)
        .unwrap()
        .iter()
        .collect::<Vec<_>>();
    let root = app.world_mut().spawn(Node::default()).id();
    let stack = app
        .world_mut()
        .spawn((Node::default(), Stack { selection_ref }, ChildOf(root)))
        .id();
    app.update();
    app.update();

    app.world_mut().entity_mut(stack).despawn();
    app.world_mut()
        .entity_mut(selection_ref)
        .insert(Selection::Value(SelectionValue::One(items[1])));
    app.update();
    app.update();

    assert!(no_entity_with::<PanelB>(&mut app));
}

#[test]
fn a_tab_stop_in_a_hidden_stack_panel_or_hidden_popup_is_not_reached_by_tab() {
    let mut app = headless_app();
    let index = |app: &App, e: Entity| app.world().entity(e).get::<TabIndex>().unwrap().0;

    let panel = app.world_mut().spawn(Node::default()).id();
    let in_panel = app
        .world_mut()
        .spawn((PushButton::from_label("in panel"), ChildOf(panel)))
        .id();
    let popup = app.world_mut().spawn(Node::default()).id();
    let in_popup = app
        .world_mut()
        .spawn((PushButton::from_label("in popup"), ChildOf(popup)))
        .id();
    app.update();
    app.update();
    assert_eq!(index(&app, in_panel), 0);
    assert_eq!(index(&app, in_popup), 0);

    app.world_mut()
        .entity_mut(panel)
        .get_mut::<Node>()
        .unwrap()
        .display = Display::None;
    app.world_mut().entity_mut(popup).insert(Visibility::Hidden);
    app.update();
    app.update();
    assert_eq!(index(&app, in_panel), -1);
    assert_eq!(index(&app, in_popup), -1);

    app.world_mut()
        .entity_mut(panel)
        .get_mut::<Node>()
        .unwrap()
        .display = Display::Flex;
    app.world_mut()
        .entity_mut(popup)
        .insert(Visibility::Inherited);
    app.update();
    app.update();
    assert_eq!(index(&app, in_panel), 0);
    assert_eq!(index(&app, in_popup), 0);
}

#[test]
fn a_scene_points_a_stack_at_a_selection_named_in_the_same_scene() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins((
        AssetPlugin::default(),
        bevy::scene::ScenePlugin,
        MeshPlugin,
        VisibilityPlugin,
    ));
    app.add_plugins(WindowPlugin {
        primary_window: None,
        ..default()
    });
    app.add_plugins((InputPlugin, DefaultPickingPlugins));
    app.init_resource::<ClearColor>();
    app.add_plugins(WidgetsPlugin);
    app.finish();
    app.cleanup();
    let create_a = app.world_mut().register_system(spawn_panel_a);
    let items = [(Item::new("a"), StackItem::new(create_a))];
    app.world_mut().commands().spawn_scene(bsn! {
        Node
        Children [
            #sel
            template(move |context| {
                context
                    .entity
                    .insert(Selection::builder().one().build_with_items(items.clone()));
                Ok(bevy::scene::EmptySceneEffect)
            })
            --
            Stack { selection_ref: #sel }
        ]
    });
    for _ in 0..4 {
        app.update();
    }
    single_entity_with::<PanelA>(&mut app);
}

fn stack_over(app: &mut App, selection_ref: Entity) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let stack = app
        .world_mut()
        .spawn((Node::default(), Stack { selection_ref }, ChildOf(root)))
        .id();
    for _ in 0..3 {
        app.update();
    }
    stack
}

#[test]
fn replacing_a_live_stacks_selection_ref_shows_the_new_selection_and_ignores_the_old() {
    let mut app = headless_app();
    let create_a = app.world_mut().register_system(spawn_panel_a);
    let create_b = app.world_mut().register_system(spawn_panel_b);
    let first = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items([(Item::new("a"), StackItem::new(create_a))]),
        )
        .id();
    let second = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items([(Item::new("b"), StackItem::new(create_b))]),
        )
        .id();
    let stack = stack_over(&mut app, first);
    let panel_a = single_entity_with::<PanelA>(&mut app);
    assert!(no_entity_with::<PanelB>(&mut app));

    app.world_mut().entity_mut(stack).insert(Stack {
        selection_ref: second,
    });
    for _ in 0..3 {
        app.update();
    }

    let panel_b = single_entity_with::<PanelB>(&mut app);
    assert_eq!(node_display(&app, panel_a), Display::None);
    assert_eq!(node_display(&app, panel_b), Display::Flex);

    let item_a = item_entities_of(&app, first)[0];
    app.world_mut()
        .entity_mut(first)
        .insert(Selection::Value(SelectionValue::ZeroOrOne(None)));
    select_one(&mut app, first, item_a);
    assert_eq!(node_display(&app, panel_a), Display::None);
    assert_eq!(node_display(&app, panel_b), Display::Flex);

    app.world_mut().entity_mut(stack).insert(Stack {
        selection_ref: first,
    });
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(node_display(&app, panel_a), Display::Flex);
    assert_eq!(node_display(&app, panel_b), Display::None);
    assert_eq!(count_entities_with::<PanelA>(&mut app), 1);
}

fn children_with<C: Component>(app: &mut App, stack: Entity) -> Vec<Entity> {
    let world = app.world_mut();
    let children = world
        .get::<Children>(stack)
        .map_or_default(|c| c.iter().collect::<Vec<_>>());
    children
        .into_iter()
        .filter(|c| world.entity(*c).contains::<C>())
        .collect()
}

#[test]
fn two_stacks_sharing_a_selection_each_get_a_child_of_their_own() {
    let mut app = headless_app();
    let create_a = app.world_mut().register_system(spawn_panel_a);
    let create_b = app.world_mut().register_system(spawn_panel_b);
    let selection_ref = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items([
            (Item::new("a"), StackItem::new_with_reference(0, create_a)),
            (Item::new("a again"), StackItem::new_reference(0)),
            (Item::new("b"), StackItem::new(create_b)),
        ]))
        .id();
    let items = item_entities_of(&app, selection_ref);
    let first = stack_over(&mut app, selection_ref);
    let second = stack_over(&mut app, selection_ref);

    let a_first = children_with::<PanelA>(&mut app, first);
    let a_second = children_with::<PanelA>(&mut app, second);
    assert_eq!((a_first.len(), a_second.len()), (1, 1));
    assert_ne!(a_first[0], a_second[0]);
    assert_eq!(node_display(&app, a_first[0]), Display::Flex);
    assert_eq!(node_display(&app, a_second[0]), Display::Flex);

    select_one(&mut app, selection_ref, items[2]);
    assert_eq!(count_entities_with::<PanelB>(&mut app), 2);
    assert_eq!(node_display(&app, a_first[0]), Display::None);
    assert_eq!(node_display(&app, a_second[0]), Display::None);

    select_one(&mut app, selection_ref, items[1]);
    assert_eq!(children_with::<PanelA>(&mut app, first), a_first);
    assert_eq!(children_with::<PanelA>(&mut app, second), a_second);
    assert_eq!(count_entities_with::<PanelA>(&mut app), 2);
    assert_eq!(node_display(&app, a_first[0]), Display::Flex);
    assert_eq!(node_display(&app, a_second[0]), Display::Flex);
}

#[test]
fn two_stacks_sharing_a_selection_each_build_their_own_scene_child() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(WindowPlugin {
        primary_window: None,
        ..default()
    });
    app.add_plugins(InputPlugin);
    app.add_plugins(DefaultPickingPlugins);
    app.add_plugins((AssetPlugin::default(), bevy::scene::ScenePlugin));
    app.init_resource::<ClearColor>();
    app.add_plugins(WidgetsPlugin);
    app.finish();
    app.cleanup();
    let create = app.world_mut().register_system(spawn_panel_scene);
    let create_b = app.world_mut().register_system(spawn_panel_b);
    let selection_ref = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items([
            (Item::new("scene"), StackItem::new(create)),
            (Item::new("b"), StackItem::new(create_b)),
        ]))
        .id();
    let items = item_entities_of(&app, selection_ref);
    let root = app.world_mut().spawn(Node::default()).id();
    let stacks = [(); 2].map(|()| {
        app.world_mut()
            .spawn((Node::default(), Stack { selection_ref }, ChildOf(root)))
            .id()
    });
    for _ in 0..4 {
        app.update();
    }
    for stack in stacks {
        assert_eq!(children_with::<PanelA>(&mut app, stack).len(), 1);
    }
    select_one(&mut app, selection_ref, items[1]);
    select_one(&mut app, selection_ref, items[0]);
    for stack in stacks {
        let roots = children_with::<PanelA>(&mut app, stack);
        assert_eq!(roots.len(), 1);
        assert_eq!(node_display(&app, roots[0]), Display::Flex);
    }
    assert_eq!(count_entities_with::<PanelA>(&mut app), 2);
}

#[test]
fn despawning_a_stack_leaves_the_other_one_and_a_recreated_stack_gets_new_children() {
    let mut app = headless_app();
    let create_a = app.world_mut().register_system(spawn_panel_a);
    let create_b = app.world_mut().register_system(spawn_panel_b);
    let selection_ref = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items([
            (Item::new("a"), StackItem::new(create_a)),
            (Item::new("b"), StackItem::new(create_b)),
        ]))
        .id();
    let items = item_entities_of(&app, selection_ref);
    let first = stack_over(&mut app, selection_ref);
    let second = stack_over(&mut app, selection_ref);
    let kept = children_with::<PanelA>(&mut app, second)[0];
    assert_eq!(count_entities_with::<PanelA>(&mut app), 2);

    app.world_mut().entity_mut(first).despawn();
    app.update();
    assert_eq!(count_entities_with::<PanelA>(&mut app), 1);
    select_one(&mut app, selection_ref, items[1]);
    select_one(&mut app, selection_ref, items[0]);
    assert_eq!(children_with::<PanelA>(&mut app, second), [kept]);
    assert_eq!(node_display(&app, kept), Display::Flex);

    let third = stack_over(&mut app, selection_ref);
    let fresh = children_with::<PanelA>(&mut app, third);
    assert_eq!(fresh.len(), 1);
    assert_ne!(fresh[0], kept);
    assert_eq!(count_entities_with::<PanelA>(&mut app), 2);
    select_one(&mut app, selection_ref, items[1]);
    assert_eq!(children_with::<PanelB>(&mut app, third).len(), 1);
    assert_eq!(children_with::<PanelB>(&mut app, second).len(), 1);
}

#[test]
fn a_stack_over_a_selection_ref_follows_the_selection_it_refers_to() {
    let mut app = headless_app();
    let create_a = app.world_mut().register_system(spawn_panel_a);
    let create_b = app.world_mut().register_system(spawn_panel_b);
    let source = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items([
            (Item::new("a"), StackItem::new(create_a)),
            (Item::new("b"), StackItem::new(create_b)),
        ]))
        .id();
    let reference = app.world_mut().spawn(Selection::reference(source)).id();
    let stack = stack_over(&mut app, reference);
    let panel_a = single_entity_with::<PanelA>(&mut app);
    assert!(no_entity_with::<PanelB>(&mut app));

    let items = item_entities_of(&app, source);
    select_one(&mut app, source, items[1]);
    for _ in 0..3 {
        app.update();
    }
    let panel_b = single_entity_with::<PanelB>(&mut app);
    assert_eq!(node_display(&app, panel_a), Display::None);
    assert_eq!(node_display(&app, panel_b), Display::Flex);

    app.world_mut().entity_mut(stack).despawn();
    select_one(&mut app, source, items[0]);
    for _ in 0..3 {
        app.update();
    }
}

#[test]
fn replacing_a_stacks_selection_ref_with_an_entity_without_a_selection_hides_the_children() {
    let mut app = headless_app();
    let create_a = app.world_mut().register_system(spawn_panel_a);
    let first = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items([(Item::new("a"), StackItem::new(create_a))]),
        )
        .id();
    let stack = stack_over(&mut app, first);
    let panel_a = single_entity_with::<PanelA>(&mut app);
    let nothing = app.world_mut().spawn_empty().id();

    app.world_mut().entity_mut(stack).insert(Stack {
        selection_ref: nothing,
    });
    for _ in 0..3 {
        app.update();
    }

    assert_eq!(node_display(&app, panel_a), Display::None);
}

fn spawn_grid_scene(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn_scene(
        &mut commands,
        bsn! {
            PanelA
            Node { display: Display::Grid }
        },
    );
}

fn spawn_nodeless_scene(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn_scene(&mut commands, bsn! { PanelB });
}

fn scene_app() -> App {
    headless_app_with(|app| {
        app.add_plugins(bevy::scene::ScenePlugin);
    })
}

/// A stack showing item `a`, one update old, so `a`'s scene is not applied yet.
fn stack_with_a_pending_scene(app: &mut App) -> (Entity, Vec<Entity>) {
    let grid = app.world_mut().register_system(spawn_grid_scene);
    let nodeless = app.world_mut().register_system(spawn_nodeless_scene);
    let selection_ref = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items([
            (Item::new("a"), StackItem::new(grid)),
            (Item::new("b"), StackItem::new(nodeless)),
        ]))
        .id();
    let items = item_entities_of(app, selection_ref);
    let root = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .spawn((Node::default(), Stack { selection_ref }, ChildOf(root)));
    app.update();
    assert!(
        no_entity_with::<PanelA>(app),
        "the scene is applied already"
    );
    (selection_ref, items)
}

#[test]
fn a_selection_change_before_the_scene_is_applied_shows_only_the_selected_child() {
    let mut app = scene_app();
    let (selection_ref, items) = stack_with_a_pending_scene(&mut app);

    app.world_mut()
        .entity_mut(selection_ref)
        .insert(Selection::Value(SelectionValue::One(items[1])));
    for _ in 0..4 {
        app.update();
    }

    let a = single_entity_with::<PanelA>(&mut app);
    let b = single_entity_with::<PanelB>(&mut app);
    assert_eq!(node_display(&app, a), Display::None);
    assert_eq!(node_display(&app, b), Display::Flex);

    select_one(&mut app, selection_ref, items[0]);

    assert_eq!(node_display(&app, a), Display::Grid);
    assert_eq!(node_display(&app, b), Display::None);
}

#[test]
fn switching_back_before_either_scene_is_applied_shows_the_selected_child() {
    let mut app = scene_app();
    let (selection_ref, items) = stack_with_a_pending_scene(&mut app);

    for item in [items[1], items[0]] {
        app.world_mut()
            .entity_mut(selection_ref)
            .insert(Selection::Value(SelectionValue::One(item)));
    }
    for _ in 0..4 {
        app.update();
    }

    let a = single_entity_with::<PanelA>(&mut app);
    let b = single_entity_with::<PanelB>(&mut app);
    assert_eq!(node_display(&app, a), Display::Grid);
    assert_eq!(node_display(&app, b), Display::None);

    select_one(&mut app, selection_ref, items[1]);

    assert_eq!(node_display(&app, a), Display::None);
    assert_eq!(node_display(&app, b), Display::Flex);
}

#[test]
fn a_selection_cleared_before_the_scene_is_applied_shows_no_child() {
    let mut app = scene_app();
    let (selection_ref, _) = stack_with_a_pending_scene(&mut app);

    app.world_mut()
        .entity_mut(selection_ref)
        .insert(Selection::Value(SelectionValue::ZeroOrOne(None)));
    for _ in 0..4 {
        app.update();
    }

    let a = single_entity_with::<PanelA>(&mut app);
    assert_eq!(node_display(&app, a), Display::None);
}
