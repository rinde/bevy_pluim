//! `breadcrumbs` tests.

use crate::helpers::{
    PanelA, PanelB, headless_app, node_display, single_entity_with, spawn_panel_a, spawn_panel_b,
};
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Activate;
use bevy_pluim::breadcrumbs::BreadCrumbs;
use bevy_pluim::link::Link;
use bevy_pluim::select::{Item, ItemValues, Selection, SelectionParam, SelectionValue};
use bevy_pluim::stack::{Stack, StackItem};

#[test]
fn a_bread_crumb_trail_marks_the_last_crumb_current_when_an_item_without_text_is_skipped() {
    let mut app = headless_app();
    let selection = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one_or_more()
                .build_with_items([(Item::new("a"),), (Item::new("b"),)]),
        )
        .id();
    let no_text = app
        .world_mut()
        .spawn(Item::<Color> { data: Color::WHITE })
        .id();
    let items = app
        .world()
        .get::<ItemValues>(selection)
        .unwrap()
        .iter()
        .collect::<Vec<_>>();

    let root = app.world_mut().spawn(Node::default()).id();
    app.world_mut().spawn((
        Node::default(),
        BreadCrumbs,
        Selection::reference(selection),
        ChildOf(root),
    ));
    app.update();

    app.world_mut()
        .entity_mut(selection)
        .insert(Selection::Value(SelectionValue::OneOrMore(
            smallvec::smallvec![items[0], items[1], no_text],
        )));
    app.update();
    app.update();

    let world = app.world_mut();
    let mut links = world.query::<(&Link, Has<InteractionDisabled>)>();
    let states = links
        .iter(world)
        .map(|(_, disabled)| disabled)
        .collect::<Vec<_>>();
    assert_eq!(states.len(), 2);
    assert_eq!(
        states.iter().filter(|disabled| **disabled).count(),
        1,
        "exactly the last crumb is current"
    );
}

#[test]
fn bread_crumbs_follow_a_reordered_selection_and_trim_from_the_new_order() {
    let mut app = headless_app();
    let selection = app
        .world_mut()
        .spawn(Selection::builder().one_or_more().build_with_items([
            (Item::new("a"),),
            (Item::new("b"),),
            (Item::new("c"),),
        ]))
        .id();
    let items = app
        .world()
        .get::<ItemValues>(selection)
        .unwrap()
        .iter()
        .collect::<Vec<_>>();
    let root = app.world_mut().spawn(Node::default()).id();
    let crumbs = app
        .world_mut()
        .spawn((
            Node::default(),
            BreadCrumbs,
            Selection::reference(selection),
            ChildOf(root),
        ))
        .id();
    app.update();

    let (a, b, c) = (items[0], items[1], items[2]);
    let set = |app: &mut App, order: Vec<Entity>| {
        app.world_mut()
            .run_system_once(move |mut selections: SelectionParam| {
                selections.update_selection(selection, |s| s.set_selection(order.clone()))
            })
            .unwrap()
    };
    assert!(set(&mut app, vec![a, b, c]));
    app.update();
    app.update();
    assert_eq!(crumb_texts(&app, crumbs), ["a", "b", "c"]);

    assert!(set(&mut app, vec![c, a, b]));
    app.update();
    app.update();
    assert_eq!(crumb_texts(&app, crumbs), ["c", "a", "b"]);
    assert!(!set(&mut app, vec![c, a, b]));

    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(selection, |s| s.trim_to_length(2))
        })
        .unwrap();
    app.update();
    app.update();
    assert_eq!(crumb_texts(&app, crumbs), ["c", "a"]);
}

#[test]
fn bread_crumbs_are_built_when_added_after_their_selection() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let selection = app
        .world_mut()
        .spawn((
            Node::default(),
            Selection::builder()
                .one_or_more()
                .build_with_items([(Item::new("a"),), (Item::new("b"),)]),
            ChildOf(root),
        ))
        .id();
    let referring = app
        .world_mut()
        .spawn((
            Node::default(),
            Selection::reference(selection),
            ChildOf(root),
        ))
        .id();
    let items = app
        .world()
        .get::<ItemValues>(selection)
        .unwrap()
        .iter()
        .collect::<Vec<_>>();
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(selection, |s| s.set_selection(items.clone()))
        })
        .unwrap();
    app.update();
    app.update();

    for owner in [selection, referring] {
        app.world_mut().entity_mut(owner).insert(BreadCrumbs);
    }
    app.update();
    for owner in [selection, referring] {
        assert_eq!(crumb_texts(&app, owner), ["a", "b"]);
    }

    let item = app
        .world()
        .get::<ItemValues>(selection)
        .unwrap()
        .iter()
        .next()
        .unwrap();
    app.world_mut()
        .entity_mut(selection)
        .remove::<BreadCrumbs>();
    app.world_mut().get_mut::<Item<String>>(item).unwrap().data = "z".into();
    app.update();
    app.world_mut().entity_mut(selection).insert(BreadCrumbs);
    app.update();
    assert_eq!(crumb_texts(&app, selection), ["z", "b"]);
}

#[test]
fn bread_crumbs_follow_item_text_changes_and_trim_to_the_current_position() {
    let mut app = headless_app();
    let selection = app
        .world_mut()
        .spawn(Selection::builder().one_or_more().build_with_items([
            (Item::new("a"),),
            (Item::new("b"),),
            (Item::new("c"),),
        ]))
        .id();
    let items = app
        .world()
        .get::<ItemValues>(selection)
        .unwrap()
        .iter()
        .collect::<Vec<_>>();
    let (a, b, c) = (items[0], items[1], items[2]);
    let root = app.world_mut().spawn(Node::default()).id();
    let crumbs = app
        .world_mut()
        .spawn((
            Node::default(),
            BreadCrumbs,
            Selection::reference(selection),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(selection, |s| s.set_selection(vec![a, b, c]))
        })
        .unwrap();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(crumb_texts(&app, crumbs), ["a", "b", "c"]);

    app.world_mut().get_mut::<Item<String>>(b).unwrap().data = "B".into();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(crumb_texts(&app, crumbs), ["a", "B", "c"]);

    app.world_mut().entity_mut(b).remove::<Item<String>>();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(crumb_texts(&app, crumbs), ["a", "c"]);

    app.world_mut().entity_mut(b).insert(Item::new("again"));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(crumb_texts(&app, crumbs), ["a", "again", "c"]);

    let world = app.world_mut();
    let mut links = world.query::<(Entity, &Link, Has<InteractionDisabled>)>();
    let found = links
        .iter(world)
        .map(|(e, _, d)| (e, d))
        .collect::<Vec<_>>();
    assert_eq!(found.iter().filter(|(_, d)| *d).count(), 1);
    let again = found
        .iter()
        .map(|(e, _)| *e)
        .find(|e| {
            world
                .get::<Children>(*e)
                .into_iter()
                .flatten()
                .any(|c| world.get::<Text>(*c).is_some_and(|t| t.0 == "again"))
        })
        .unwrap();
    app.world_mut().trigger(Activate { entity: again });
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(crumb_texts(&app, crumbs), ["a", "again"]);
    let sel = app
        .world_mut()
        .run_system_once(move |selections: SelectionParam| {
            selections
                .get(selection)
                .map(|s| s.iter().collect::<Vec<_>>())
        })
        .unwrap()
        .unwrap();
    assert_eq!(sel, [a, b]);
}

fn crumb_texts(app: &App, crumbs: Entity) -> Vec<String> {
    fn collect(world: &World, entity: Entity, out: &mut Vec<String>) {
        if let Some(text) = world.get::<Text>(entity)
            && text.0 != " > "
        {
            out.push(text.0.clone());
        }
        for child in world.get::<Children>(entity).into_iter().flatten() {
            collect(world, *child, out);
        }
    }
    let mut out = Vec::new();
    collect(app.world(), crumbs, &mut out);
    out
}

#[test]
fn a_selection_ref_shared_by_bread_crumbs_and_a_stack_stays_in_sync() {
    let mut app = headless_app();
    let create_a = app.world_mut().register_system(spawn_panel_a);
    let create_b = app.world_mut().register_system(spawn_panel_b);

    let selection_ref = app
        .world_mut()
        .spawn(Selection::builder().one_or_more().build_with_items([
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
    let bread_crumbs = app
        .world_mut()
        .spawn((
            Node::default(),
            BreadCrumbs,
            Selection::reference(selection_ref),
            ChildOf(root),
        ))
        .id();
    let stack = app
        .world_mut()
        .spawn((Node::default(), Stack { selection_ref }, ChildOf(root)))
        .id();

    app.update();
    app.update();

    assert_eq!(
        app.world()
            .entity(bread_crumbs)
            .get::<Children>()
            .unwrap()
            .len(),
        1
    );
    let panel_a = single_entity_with::<PanelA>(&mut app);
    assert_eq!(node_display(&app, panel_a), Display::Flex);

    app.world_mut()
        .entity_mut(selection_ref)
        .insert(Selection::Value(SelectionValue::OneOrMore(
            smallvec::smallvec![item_a, item_b],
        )));

    app.update();
    app.update();

    assert_eq!(
        app.world()
            .entity(bread_crumbs)
            .get::<Children>()
            .unwrap()
            .len(),
        2
    );
    let panel_b = single_entity_with::<PanelB>(&mut app);
    assert_eq!(node_display(&app, panel_a), Display::None);
    assert_eq!(node_display(&app, panel_b), Display::Flex);

    app.world_mut()
        .entity_mut(selection_ref)
        .insert(Selection::Value(SelectionValue::OneOrMore(
            smallvec::smallvec![item_a],
        )));

    app.update();
    app.update();

    assert_eq!(
        app.world()
            .entity(bread_crumbs)
            .get::<Children>()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(node_display(&app, panel_a), Display::Flex);
    assert_eq!(node_display(&app, panel_b), Display::None);

    let _ = stack;
}
