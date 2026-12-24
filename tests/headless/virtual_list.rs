//! `virtual_list` tests.

use crate::helpers::{
    Drawn, children_of, click_with, despawns_the_source_of_a_widget, drawn_texts, headless_app,
    label, points_a_live_selection_at_items_that_are_gone, press_key_on, selected_items,
    settle_frames, spawn_drawn, spawn_item_source,
};
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::InputFocus;
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::ActiveDescendant;
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::select::{
    Item, ItemOf, ItemsRef, Selection, SelectionBuilder, SelectionBuilderWithValue,
};
use bevy_pluim::virtual_list::{RowHeight, VirtualList, VirtualListRow};

#[test]
fn a_virtual_list_is_cleared_when_the_source_behind_its_selection_is_despawned() {
    despawns_the_source_of_a_widget(
        "virtual list",
        |app, selection| {
            app.world_mut().spawn((Window::default(), PrimaryWindow));
            let root = app.world_mut().spawn(Node::default()).id();
            let list = app
                .world_mut()
                .spawn((
                    VirtualList::new(RowHeight::new(28.0).unwrap()),
                    Selection::reference(selection),
                    ChildOf(root),
                ))
                .id();
            settle_frames(app);
            list
        },
        ["p", "q", "r"].map(String::from),
        |app, list| {
            children_of(app, list)
                .into_iter()
                .filter_map(|child| app.world().get::<VirtualListRow>(child))
                .filter(|row| row.shown.is_some())
                .count()
        },
    );
}

fn focused_virtual_list(
    selection: impl FnOnce(SelectionBuilder) -> SelectionBuilderWithValue,
) -> (App, Entity, Vec<Entity>) {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let list = app
        .world_mut()
        .spawn((
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            selection(Selection::builder()).build_with_items(Vec::<Item<String>>::new()),
            ChildOf(root),
        ))
        .id();
    let items: Vec<Entity> = (1..=3)
        .map(|index| {
            app.world_mut()
                .spawn((Item::new(format!("Row {index}")), ItemOf(list)))
                .id()
        })
        .collect();
    for _ in 0..3 {
        app.update();
    }
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(list, bevy::input_focus::FocusCause::Navigated);
    app.update();
    (app, list, items)
}

#[test]
fn enter_or_space_on_a_selected_virtual_list_row_deselects_it_as_far_as_the_selection_allows() {
    for key in [KeyCode::Enter, KeyCode::Space] {
        let (mut app, list, items) = focused_virtual_list(SelectionBuilder::zero_or_one);
        press_key_on(&mut app, key);
        assert_eq!(
            selected_items(&app, list),
            vec![items[0]],
            "{key:?} selects"
        );
        press_key_on(&mut app, key);
        assert_eq!(
            selected_items(&app, list),
            Vec::<Entity>::new(),
            "{key:?} again"
        );

        let (mut app, list, items) = focused_virtual_list(SelectionBuilder::zero_or_more);
        press_key_on(&mut app, key);
        press_key_on(&mut app, KeyCode::ArrowDown);
        press_key_on(&mut app, key);
        assert_eq!(selected_items(&app, list), vec![items[0], items[1]]);
        press_key_on(&mut app, key);
        assert_eq!(
            selected_items(&app, list),
            vec![items[0]],
            "only the active row goes"
        );

        let (mut app, list, items) = focused_virtual_list(SelectionBuilder::one);
        press_key_on(&mut app, key);
        press_key_on(&mut app, key);
        assert_eq!(
            selected_items(&app, list),
            vec![items[0]],
            "a `One` keeps its item"
        );
    }
}

fn virtual_row_of(app: &mut App, item: Entity) -> Entity {
    let mut rows = app.world_mut().query::<(Entity, &VirtualListRow)>();
    rows.iter(app.world())
        .find(|(_, row)| row.shown.is_some_and(|shown| shown.item == item))
        .map(|(row, _)| row)
        .unwrap()
}

#[test]
fn only_a_primary_click_or_touch_picks_a_virtual_list_row() {
    let (mut app, list, items) = focused_virtual_list(SelectionBuilder::zero_or_more);
    let row = virtual_row_of(&mut app, items[1]);
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        click_with(&mut app, row, button, PointerId::Mouse);
        assert!(
            selected_items(&app, list).is_empty(),
            "{button:?} picks nothing"
        );
    }
    click_with(&mut app, row, PointerButton::Primary, PointerId::Touch(1));
    assert_eq!(selected_items(&app, list), vec![items[1]], "a touch picks");
    click_with(&mut app, row, PointerButton::Secondary, PointerId::Mouse);
    assert_eq!(selected_items(&app, list), vec![items[1]], "no deselect");
    click_with(&mut app, row, PointerButton::Primary, PointerId::Mouse);
    assert!(
        selected_items(&app, list).is_empty(),
        "a primary click toggles"
    );
}

#[test]
fn a_virtual_list_over_a_source_without_items_has_no_active_row_and_no_items_for_a_screen_reader() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let a = spawn_item_source(&mut app, &["a", "b"]);
    let b = app.world_mut().spawn_empty().id();
    let list = spawn_drawn(
        &mut app,
        Drawn::VirtualList,
        a,
        SelectionBuilder::zero_or_more,
    );
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(list, bevy::input_focus::FocusCause::Navigated);
    settle_frames(&mut app);
    press_key_on(&mut app, KeyCode::ArrowDown);
    assert!(
        app.world()
            .get::<ActiveDescendant>(list)
            .unwrap()
            .0
            .is_some()
    );

    app.world_mut().entity_mut(list).insert(ItemsRef(b));
    settle_frames(&mut app);
    assert_eq!(app.world().get::<ActiveDescendant>(list).unwrap().0, None);
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(list)
            .unwrap()
            .size_of_set(),
        Some(0)
    );
    let mut rows = app.world_mut().query::<&VirtualListRow>();
    assert!(rows.iter(app.world()).all(|row| row.shown.is_none()));

    app.world_mut().spawn((Item::new("x"), ItemOf(b)));
    settle_frames(&mut app);
    assert_eq!(drawn_texts(&mut app, Drawn::VirtualList, list), ["x"]);
    assert_eq!(app.world().get::<ActiveDescendant>(list).unwrap().0, None);
}

#[test]
fn a_virtual_list_over_items_that_are_gone_shows_nothing_and_recovers() {
    points_a_live_selection_at_items_that_are_gone(
        "virtual list",
        |app, selection| {
            app.world_mut().spawn((Window::default(), PrimaryWindow));
            let root = app.world_mut().spawn(Node::default()).id();
            let list = app
                .world_mut()
                .spawn((
                    VirtualList::new(RowHeight::new(28.0).unwrap()),
                    Selection::reference(selection),
                    ChildOf(root),
                ))
                .id();
            settle_frames(app);
            list
        },
        ["p", "q", "r", "s"].map(String::from),
        |app, list| {
            children_of(app, list)
                .into_iter()
                .filter_map(|child| app.world().get::<VirtualListRow>(child))
                .filter(|row| row.shown.is_some())
                .count()
        },
    );
}

#[test]
fn a_disabled_virtual_list_changes_no_selection_until_it_is_enabled_again() {
    let (mut app, list, items) = focused_virtual_list(SelectionBuilder::zero_or_more);
    let rows = [items[0], items[1]].map(|item| virtual_row_of(&mut app, item));
    click_with(&mut app, rows[0], PointerButton::Primary, PointerId::Mouse);
    app.world_mut().entity_mut(list).insert(InteractionDisabled);
    app.update();

    // The first row is selected, so a click on it would deselect it.
    for row in rows {
        for pointer in [PointerId::Mouse, PointerId::Touch(1)] {
            click_with(&mut app, row, PointerButton::Primary, pointer);
            assert_eq!(selected_items(&app, list), [items[0]], "{pointer:?}");
        }
    }
    for key in [
        KeyCode::Home,
        KeyCode::Enter,
        KeyCode::Space,
        KeyCode::ArrowDown,
        KeyCode::Enter,
        KeyCode::Space,
    ] {
        press_key_on(&mut app, key);
        assert_eq!(selected_items(&app, list), [items[0]], "{key:?}");
    }

    app.world_mut()
        .entity_mut(list)
        .remove::<InteractionDisabled>();
    app.update();
    click_with(&mut app, rows[1], PointerButton::Primary, PointerId::Mouse);
    assert_eq!(selected_items(&app, list), [items[0], items[1]]);
    press_key_on(&mut app, KeyCode::End);
    press_key_on(&mut app, KeyCode::Enter);
    assert_eq!(selected_items(&app, list), items);
}

#[test]
fn the_active_virtual_list_row_is_named_by_its_item() {
    let (mut app, list, _) = focused_virtual_list(SelectionBuilder::zero_or_more);
    for (key, name) in [(KeyCode::ArrowDown, "Row 2"), (KeyCode::End, "Row 3")] {
        press_key_on(&mut app, key);
        let row = app.world().get::<ActiveDescendant>(list).unwrap().0;
        assert_eq!(label(&app, row.unwrap()), Some(name));
    }
}

/// The text the default row in place `index` draws.
fn row_text(app: &mut App, index: usize) -> String {
    let mut rows = app.world_mut().query::<(Entity, &VirtualListRow)>();
    let row = rows
        .iter(app.world())
        .find(|(_, row)| row.shown.is_some_and(|shown| shown.index == index))
        .map(|(row, _)| row)
        .unwrap();
    children_of(app, row)
        .into_iter()
        .find_map(|child| app.world().get::<Text>(child))
        .unwrap()
        .0
        .clone()
}

#[test]
fn a_default_virtual_list_row_draws_no_text_for_an_item_without_a_string() {
    let (mut app, list, items) = focused_virtual_list(SelectionBuilder::zero_or_more);

    app.world_mut()
        .entity_mut(items[0])
        .remove::<Item<String>>();
    app.update();
    assert_eq!(row_text(&mut app, 0), "", "the string is removed");

    app.world_mut()
        .entity_mut(items[0])
        .insert(Item::new("back".to_string()));
    app.update();
    assert_eq!(
        row_text(&mut app, 0),
        "back",
        "the string is inserted again"
    );

    let other = app.world_mut().spawn_empty().id();
    app.world_mut().spawn(ItemOf(other));
    app.world_mut().entity_mut(list).insert(ItemsRef(other));
    app.update();
    assert_eq!(row_text(&mut app, 0), "", "the row is handed on");
}
