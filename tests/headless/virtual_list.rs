//! `virtual_list` tests.

use crate::helpers::{
    Drawn, NodeWrites, background, children_of, click_with, despawns_the_source_of_a_widget,
    drawn_texts, headless_app, hover, item_entities_of, label, node_writes,
    points_a_live_selection_at_items_that_are_gone, press_key_on, record_node_writes,
    selected_items, settle_frames, spawn_drawn, spawn_item_source, toggle_theme, wheel_app,
};
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::InputFocus;
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::{ComputedNode, FixedNode, InteractionDisabled, Selected, UiGlobalTransform};
use bevy::ui_widgets::ActiveDescendant;
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::list::{ItemViewCreator, ItemViewSpawner};
use bevy_pluim::select::{
    Item, ItemOf, ItemsRef, Selection, SelectionBuilder, SelectionBuilderWithValue,
    SelectionPicked, SelectionValue,
};
use bevy_pluim::theme::Theme;
use bevy_pluim::virtual_list::{RowHeight, VirtualList, VirtualListHeaders, VirtualListRow};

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

#[derive(Resource, Default)]
struct Picks(usize);

/// A focusable list of `count` rows with headers at `headers`, in an area three rows high.
/// Without a UI plugin, the area and the list are laid out by hand.
fn headed_list(
    list: VirtualList,
    headers: &[usize],
    count: usize,
) -> (App, Entity, Entity, Vec<Entity>) {
    let mut app = wheel_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.init_resource::<Picks>();
    app.add_observer(|_: On<SelectionPicked>, mut picks: ResMut<Picks>| picks.0 += 1);
    let root = app.world_mut().spawn(Node::default()).id();
    let area = app
        .world_mut()
        .spawn((
            Node {
                width: Val::Px(200.0),
                height: Val::Px(84.0),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                ..default()
            },
            ComputedNode {
                size: Vec2::new(200.0, 84.0),
                content_size: Vec2::new(200.0, 2000.0),
                inverse_scale_factor: 1.0,
                ..default()
            },
            UiGlobalTransform::default(),
            ChildOf(root),
        ))
        .id();
    let list = app
        .world_mut()
        .spawn((
            list,
            VirtualListHeaders::new(RowHeight::new(28.0).unwrap(), headers.iter().copied()),
            Selection::builder()
                .zero_or_more()
                .build_with_items(Vec::<Item<String>>::new()),
            UiGlobalTransform::from_translation(Vec2::new(0.0, -42.0)),
            ChildOf(area),
        ))
        .id();
    let items: Vec<Entity> = (0..count)
        .map(|index| {
            app.world_mut()
                .spawn((Item::new(format!("Row {index}")), ItemOf(list)))
                .id()
        })
        .collect();
    settle_frames(&mut app);
    (app, area, list, items)
}

fn plain_list() -> VirtualList {
    VirtualList::new(RowHeight::new(28.0).unwrap())
}

fn focus(app: &mut App, list: Entity) {
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(list, bevy::input_focus::FocusCause::Navigated);
    settle_frames(app);
}

/// The index of the row the list names as its active descendant.
fn active_index(app: &App, list: Entity) -> Option<usize> {
    let row = app.world().get::<ActiveDescendant>(list)?.0?;
    Some(app.world().get::<VirtualListRow>(row)?.shown?.index)
}

fn select_in_code(app: &mut App, list: Entity, items: &[Entity]) {
    app.world_mut()
        .entity_mut(list)
        .insert(Selection::Value(SelectionValue::ZeroOrMore(
            items.iter().copied().collect(),
        )));
    settle_frames(app);
}

#[test]
fn a_click_or_tap_on_a_virtual_list_header_row_picks_nothing_and_moves_no_active_row() {
    let (mut app, _, list, items) = headed_list(plain_list(), &[0], 4);
    focus(&mut app, list);
    press_key_on(&mut app, KeyCode::ArrowDown);
    select_in_code(&mut app, list, &items[1..2]);
    let header = virtual_row_of(&mut app, items[0]);
    for pointer in [PointerId::Mouse, PointerId::Touch(0)] {
        click_with(&mut app, header, PointerButton::Primary, pointer);
        settle_frames(&mut app);
        assert_eq!(selected_items(&app, list), items[1..2], "{pointer:?}");
        assert_eq!(active_index(&app, list), Some(2), "{pointer:?}");
        assert_eq!(app.world().get_resource::<Picks>().unwrap().0, 0);
    }
}

#[test]
fn the_keys_of_a_virtual_list_never_make_a_header_row_active() {
    // Headers at the start, two neighbors in the middle and at the end; a page is three rows.
    let (mut app, _, list, _) = headed_list(plain_list(), &[0, 4, 5, 9], 10);
    focus(&mut app, list);
    assert_eq!(active_index(&app, list), Some(1));
    for (key, index) in [
        (KeyCode::ArrowDown, 2),
        (KeyCode::ArrowRight, 3),
        (KeyCode::ArrowDown, 6),
        (KeyCode::ArrowDown, 7),
        (KeyCode::ArrowDown, 8),
        (KeyCode::ArrowDown, 1),
        (KeyCode::ArrowUp, 8),
        (KeyCode::ArrowLeft, 7),
        (KeyCode::ArrowUp, 6),
        (KeyCode::ArrowUp, 3),
        (KeyCode::Home, 1),
        (KeyCode::End, 8),
        (KeyCode::Home, 1),
        // Onto a header, on to the next item row.
        (KeyCode::PageDown, 6),
        // Onto the last header, with no item row below.
        (KeyCode::PageDown, 8),
        (KeyCode::PageUp, 3),
        // Onto the first header, with no item row above.
        (KeyCode::PageUp, 1),
    ] {
        press_key_on(&mut app, key);
        settle_frames(&mut app);
        assert_eq!(active_index(&app, list), Some(index), "after {key:?}");
    }
}

#[test]
fn enter_and_space_never_toggle_a_virtual_list_header_and_only_headers_have_no_active_row() {
    for key in [KeyCode::Enter, KeyCode::Space] {
        let (mut app, _, list, items) = headed_list(plain_list(), &[0], 3);
        select_in_code(&mut app, list, &items[0..1]);
        focus(&mut app, list);
        press_key_on(&mut app, key);
        assert_eq!(selected_items(&app, list), items[0..2], "{key:?}");
        press_key_on(&mut app, key);
        assert_eq!(selected_items(&app, list), items[0..1], "{key:?} again");
    }

    let (mut app, _, list, _) = headed_list(plain_list(), &[0, 1, 2], 3);
    focus(&mut app, list);
    for key in [
        KeyCode::ArrowDown,
        KeyCode::ArrowUp,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::PageDown,
        KeyCode::PageUp,
        KeyCode::Enter,
        KeyCode::Space,
    ] {
        press_key_on(&mut app, key);
        settle_frames(&mut app);
        assert_eq!(active_index(&app, list), None, "after {key:?}");
        assert!(selected_items(&app, list).is_empty(), "after {key:?}");
    }
}

#[test]
fn focusing_a_virtual_list_makes_its_first_selected_or_first_item_row_active() {
    for (selected, index) in [(&[][..], 1), (&[0][..], 1), (&[0, 3][..], 3)] {
        let (mut app, _, list, items) = headed_list(plain_list(), &[0, 2], 5);
        let selected: Vec<Entity> = selected.iter().map(|&index| items[index]).collect();
        select_in_code(&mut app, list, &selected);
        focus(&mut app, list);
        assert_eq!(active_index(&app, list), Some(index), "{selected:?}");
    }
}

#[test]
fn a_virtual_list_header_row_never_looks_selected_or_hovered() {
    for (list_kind, separated) in [
        (plain_list(), false),
        (
            VirtualList::separated(RowHeight::new(28.0).unwrap()).unwrap(),
            true,
        ),
    ] {
        let (mut app, area, list, items) = headed_list(list_kind, &[9], 40);
        let colors = *app.world().get_resource::<Theme>().unwrap().colors();
        let rest = if separated {
            Color::NONE
        } else {
            colors.background_primary
        };
        let border = if separated {
            Color::NONE
        } else {
            colors.border
        };
        // The pooled row of item 1 is the one that shows row 9 after the scroll.
        select_in_code(&mut app, list, &[items[1], items[9]]);
        let row = virtual_row_of(&mut app, items[1]);
        hover(&mut app, &[(PointerId::Mouse, row)]);
        settle_frames(&mut app);
        assert!(app.world().get::<Selected>(row).is_some());
        assert_ne!(background(&app, row), rest);

        app.world_mut()
            .entity_mut(area)
            .insert(ScrollPosition(Vec2::new(0.0, 9.0 * 28.0)));
        settle_frames(&mut app);
        assert_eq!(virtual_row_of(&mut app, items[9]), row, "handed over");
        assert!(app.world().get::<Hovered>(row).unwrap().get());
        assert!(app.world().get::<Selected>(row).is_none());
        assert_eq!(background(&app, row), rest, "separated: {separated}");
        assert_eq!(
            *app.world().get::<BorderColor>(row).unwrap(),
            BorderColor::all(border)
        );
    }
}

#[test]
fn the_keys_of_a_virtual_list_in_a_popup_scroll_nothing_outside_the_popup() {
    for popup_scrolls in [false, true] {
        let (mut app, area, list, _) = headed_list(plain_list(), &[], 40);
        let popup = app
            .world_mut()
            .spawn((
                Node {
                    overflow: if popup_scrolls {
                        Overflow::scroll_y()
                    } else {
                        Overflow::visible()
                    },
                    ..default()
                },
                FixedNode,
                ComputedNode {
                    size: Vec2::new(200.0, 84.0),
                    content_size: Vec2::new(200.0, 2000.0),
                    inverse_scale_factor: 1.0,
                    ..default()
                },
                UiGlobalTransform::default(),
                ChildOf(area),
            ))
            .id();
        app.world_mut().entity_mut(list).insert(ChildOf(popup));
        focus(&mut app, list);
        let scroll_of = |app: &App, entity| app.world().get::<ScrollPosition>(entity).unwrap().y;
        for key in [
            KeyCode::End,
            KeyCode::ArrowUp,
            KeyCode::PageUp,
            KeyCode::Tab,
        ] {
            press_key_on(&mut app, key);
            settle_frames(&mut app);
            assert!(scroll_of(&app, area).abs() < f32::EPSILON, "after {key:?}");
        }
        assert_eq!(
            scroll_of(&app, popup) > 0.0,
            popup_scrolls,
            "only a popup that scrolls moves"
        );
    }
}

#[test]
fn headers_inserted_over_the_active_virtual_list_row_move_it_to_an_item_row() {
    let (mut app, _, list, items) = headed_list(plain_list(), &[], 3);
    focus(&mut app, list);
    let insert = |app: &mut App, headers: &[usize]| {
        app.world_mut()
            .entity_mut(list)
            .insert(VirtualListHeaders::new(
                RowHeight::new(28.0).unwrap(),
                headers.iter().copied(),
            ));
        settle_frames(app);
    };
    insert(&mut app, &[0]);
    assert_eq!(active_index(&app, list), Some(1), "the next item row");
    press_key_on(&mut app, KeyCode::End);
    insert(&mut app, &[2]);
    assert_eq!(active_index(&app, list), Some(1), "else the previous one");
    press_key_on(&mut app, KeyCode::Enter);
    assert_eq!(selected_items(&app, list), items[1..2]);
    insert(&mut app, &[0, 1, 2]);
    assert_eq!(active_index(&app, list), None);
}

#[derive(Resource, Default)]
struct TextWrites(Vec<Entity>);

#[expect(clippy::type_complexity, reason = "a filter over three components")]
fn record_text_writes(
    texts: Query<Entity, Or<(Changed<Text>, Changed<TextFont>, Changed<TextColor>)>>,
    mut writes: ResMut<TextWrites>,
) {
    writes.0.extend(&texts);
}

/// The ink and size of the text the default row `row` draws.
fn row_text_look(app: &App, row: Entity) -> (Color, FontSize) {
    let label = children_of(app, row)
        .into_iter()
        .find(|child| app.world().get::<Text>(*child).is_some())
        .unwrap();
    (
        app.world().get::<TextColor>(label).unwrap().0,
        app.world().get::<TextFont>(label).unwrap().font_size,
    )
}

fn header_and_item_looks(app: &App) -> [(Color, FontSize); 2] {
    let theme = app.world().get_resource::<Theme>().unwrap();
    [
        (
            theme.colors().text_secondary,
            Theme::font_size(theme.font_size_caption),
        ),
        (
            theme.colors().text_primary,
            Theme::font_size(theme.font_size_secondary),
        ),
    ]
}

#[test]
fn a_default_virtual_list_header_row_draws_its_label_as_a_list_header_does() {
    for list_kind in [
        plain_list(),
        VirtualList::separated(RowHeight::new(28.0).unwrap()).unwrap(),
    ] {
        let (mut app, area, list, items) = headed_list(list_kind, &[0, 9], 40);
        app.init_resource::<NodeWrites>()
            .init_resource::<TextWrites>()
            .add_systems(Last, (record_node_writes, record_text_writes));
        let [header, item] = header_and_item_looks(&app);
        let row = virtual_row_of(&mut app, items[0]);
        let other = virtual_row_of(&mut app, items[1]);
        assert_eq!(row_text_look(&app, row), header);
        assert_eq!(row_text_look(&app, other), item);

        // The pooled rows of items 0 and 1 are handed on: one header to an item, one item to a
        // header.
        let pool = children_of(&app, list)
            .into_iter()
            .filter(|child| app.world().get::<VirtualListRow>(*child).is_some())
            .count();
        let scroll = |app: &mut App, rows: usize| {
            app.world_mut()
                .entity_mut(area)
                .insert(ScrollPosition(Vec2::new(0.0, rows as f32 * 28.0)));
            settle_frames(app);
        };
        scroll(&mut app, pool + 2);
        assert_eq!(virtual_row_of(&mut app, items[pool]), row, "handed over");
        assert_eq!(row_text_look(&app, row), item);
        scroll(&mut app, 9);
        let header_row = virtual_row_of(&mut app, items[9]);
        assert_eq!(row_text_look(&app, header_row), header);

        toggle_theme(&mut app);
        settle_frames(&mut app);
        let [header, item] = header_and_item_looks(&app);
        assert_eq!(
            row_text_look(&app, header_row),
            header,
            "after a theme change"
        );
        scroll(&mut app, 0);
        assert_eq!(row_text_look(&app, row), header, "back to a header");
        assert_eq!(row_text_look(&app, other), item);

        for restyle in [false, true] {
            app.update();
            app.world_mut()
                .get_resource_mut::<TextWrites>()
                .unwrap()
                .0
                .clear();
            let nodes = node_writes(&mut app, |app| {
                if restyle {
                    app.world_mut()
                        .get_resource_mut::<Theme>()
                        .unwrap()
                        .set_changed();
                }
                settle_frames(app);
            });
            assert!(nodes.is_empty(), "restyle {restyle}: {nodes:?}");
            let texts = &app.world().get_resource::<TextWrites>().unwrap().0;
            assert!(texts.is_empty(), "restyle {restyle}: {texts:?}");
        }

        app.world_mut()
            .entity_mut(list)
            .remove::<VirtualListHeaders>();
        settle_frames(&mut app);
        assert_eq!(row_text_look(&app, row), item, "headers removed");
    }
}

#[test]
fn a_virtual_list_leaves_the_text_of_a_header_an_app_creator_drew() {
    fn create(spawner: In<ItemViewSpawner>, mut commands: Commands) {
        commands.spawn((Text::new("own"), ChildOf(spawner.view)));
    }
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let creator = app.world_mut().register_system(create);
    let list = app
        .world_mut()
        .spawn((
            plain_list(),
            VirtualListHeaders::new(RowHeight::new(28.0).unwrap(), [0]),
            ItemViewCreator::new(creator),
            Selection::builder()
                .zero_or_more()
                .build_with_items([Item::new("a".to_string())]),
            ChildOf(root),
        ))
        .id();
    settle_frames(&mut app);
    let item = item_entities_of(&app, list)[0];
    let row = virtual_row_of(&mut app, item);
    let drawn = |app: &App| row_text_look(app, row);
    let before = drawn(&app);
    toggle_theme(&mut app);
    settle_frames(&mut app);
    assert_eq!(drawn(&app), before);
}

#[test]
fn a_key_leaves_the_scroll_position_of_a_virtual_list_row_that_spans_the_view() {
    let tall = VirtualList::new(RowHeight::new(200.0).unwrap());
    let (mut app, area, list, _) = headed_list(tall, &[], 3);
    focus(&mut app, list);
    app.world_mut()
        .entity_mut(area)
        .insert(ScrollPosition(Vec2::new(0.0, 50.0)));
    settle_frames(&mut app);
    press_key_on(&mut app, KeyCode::Home);
    settle_frames(&mut app);
    assert_eq!(active_index(&app, list), Some(0));
    let scroll = app.world().get::<ScrollPosition>(area).unwrap().0;
    assert_eq!(scroll, Vec2::new(0.0, 50.0));
}

#[test]
fn keys_put_the_nearest_edge_of_a_virtual_list_row_taller_than_the_view_at_that_edge() {
    let tall = VirtualList::new(RowHeight::new(200.0).unwrap());
    let (mut app, area, list, _) = headed_list(tall, &[], 3);
    focus(&mut app, list);
    // Rows are 200 px in an 84 px view, and each ring reaches 3 px past its row.
    for (key, index, expected) in [
        (KeyCode::ArrowDown, 1, 197.0),
        (KeyCode::ArrowDown, 2, 397.0),
        (KeyCode::ArrowUp, 1, 400.0 + 3.0 - 84.0),
    ] {
        press_key_on(&mut app, key);
        settle_frames(&mut app);
        assert_eq!(active_index(&app, list), Some(index));
        let scroll = app.world().get::<ScrollPosition>(area).unwrap().0;
        assert_eq!(scroll, Vec2::new(0.0, expected), "row {index}");
    }
}
