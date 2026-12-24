//! Scenario tests of `VirtualList`.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::input::ButtonState;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::ui::Selected;
use bevy_pluim::list::{ItemViewCreator, ItemViewSpawner};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::scroll_area::{ScrollArea, ScrollContents};
use bevy_pluim::select::{Item, ItemOf, ItemValues, Selection};
use bevy_pluim::theme::{Theme, ThemeMode};
use bevy_pluim::virtual_list::{
    MIN_ROW_HEIGHT, RowHeight, RowHeightError, ShownItem, VirtualList, VirtualListHeaders,
    VirtualListRow,
};
use bevy_stagecraft::{AppSetup, Check, Scenario, Step, Target};

use crate::common::{spawn_camera_and_root, widgets_app};
use crate::widgets_check::WidgetsCheck;
use crate::widgets_setup::WidgetsSetup;
use crate::{active_row, change, items_of, play, send_key};

fn virtual_list_and_contents(app: &mut App) -> (Entity, Entity) {
    let world = app.world_mut();
    let list = world
        .query_filtered::<Entity, With<VirtualList>>()
        .single(world)
        .unwrap();
    let contents = world
        .query_filtered::<Entity, With<ScrollContents>>()
        .single(world)
        .unwrap();
    (list, contents)
}

fn rows_and_entities(app: &mut App) -> (usize, usize) {
    let world = app.world_mut();
    let rows = world.query::<&VirtualListRow>().iter(world).count();
    let entities = world.query::<Entity>().iter(world).count();
    (rows, entities)
}

fn shown_rows(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut rows: Vec<(usize, String)> = world
        .query::<(&VirtualListRow, &Node, &Children)>()
        .iter(world)
        .filter(|(_, node, _)| node.display != Display::None)
        .filter_map(|(row, _, children)| {
            let text = children.iter().find_map(|child| world.get::<Text>(child))?;
            Some((row.shown?.index, text.0.clone()))
        })
        .collect();
    rows.sort_unstable();
    rows.into_iter().map(|(_, text)| text).collect()
}

#[test]
fn a_virtual_list_of_ten_thousand_rows_keeps_its_entities_bounded_at_any_scroll_position() {
    let mut app = widgets_app();
    WidgetsSetup::VirtualList.build(app.world_mut()).unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (list, contents) = virtual_list_and_contents(&mut app);
    let (rows, entities) = rows_and_entities(&mut app);
    assert_eq!(rows, 13);
    assert_eq!(
        shown_rows(&mut app).first().map(String::as_str),
        Some("Row 1")
    );

    for scroll in [1_000.0, 140_000.0, 279_000.0, 50_000.0, 1_000_000.0] {
        app.world_mut()
            .entity_mut(contents)
            .insert(ScrollPosition(Vec2::new(0.0, scroll)));
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(rows_and_entities(&mut app), (rows, entities), "at {scroll}");
    }
    let shown = shown_rows(&mut app);
    assert_eq!(shown.last().map(String::as_str), Some("Row 10000"));
    assert_eq!(shown.len(), rows);

    let items = list;
    app.world_mut()
        .spawn((Item::new("Row 10001"), ItemOf(items)));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(rows_and_entities(&mut app), (rows, entities + 1));
    assert_eq!(
        app.world().get::<ItemValues>(items).map(ItemValues::len),
        Some(10_001)
    );
}

fn shown_row_positions(app: &mut App) -> Vec<(usize, Option<usize>, Option<usize>)> {
    let world = app.world_mut();
    let mut rows: Vec<_> = world
        .query::<(&VirtualListRow, &Node, &AccessibilityNode)>()
        .iter(world)
        .filter(|(_, node, _)| node.display != Display::None)
        .filter_map(|(row, _, node)| {
            Some((row.shown?.index, node.position_in_set(), node.size_of_set()))
        })
        .collect();
    rows.sort_unstable();
    rows
}

#[test]
fn a_virtual_list_tells_a_screen_reader_where_each_row_is_among_all_its_items() {
    // A screen reader reads a pooled row as item 5,001 of 10,000, not one of 13 rows.
    let mut app = widgets_app();
    WidgetsSetup::VirtualList.build(app.world_mut()).unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (list, contents) = virtual_list_and_contents(&mut app);
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(list)
            .and_then(|node| node.size_of_set()),
        Some(10_000)
    );
    let first = shown_row_positions(&mut app);
    assert_eq!(first.first(), Some(&(0, Some(1), Some(10_000))));

    app.world_mut()
        .entity_mut(contents)
        .insert(ScrollPosition(Vec2::new(0.0, 5_000.0 * 28.0)));
    for _ in 0..3 {
        app.update();
    }
    let shown = shown_row_positions(&mut app);
    assert_eq!(shown.len(), 13);
    assert!(shown.iter().any(|(index, ..)| *index == 5_000));
    for (index, position, size) in shown {
        assert_eq!(
            (position, size),
            (Some(index + 1), Some(10_000)),
            "row of item {index}"
        );
    }
}

#[test]
fn a_separated_virtual_list_scrolled_by_gapped_rows_shows_the_rows_in_view_with_their_positions() {
    let mut app = widgets_app();
    WidgetsSetup::SeparatedVirtualList
        .build(app.world_mut())
        .unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (_, contents) = virtual_list_and_contents(&mut app);
    app.world_mut()
        .entity_mut(contents)
        .insert(ScrollPosition(Vec2::new(
            0.0,
            5_000.0f32.mul_add(46.0, 6.0),
        )));
    for _ in 0..3 {
        app.update();
    }
    let shown = shown_row_positions(&mut app);
    assert_eq!(shown.len(), 10);
    assert_eq!(shown.first().map(|(index, ..)| *index), Some(4_997));
    for (index, position, size) in shown {
        assert_eq!(
            (position, size),
            (Some(index + 1), Some(10_000)),
            "row of item {index}"
        );
    }
}

#[test]
fn a_grouped_virtual_list_gives_header_rows_and_item_rows_their_own_heights_at_any_scroll_position()
{
    let mut app = widgets_app();
    WidgetsSetup::GroupedVirtualList
        .build(app.world_mut())
        .unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (list, contents) = virtual_list_and_contents(&mut app);
    let group = 49.0f32.mul_add(28.0, 40.0);
    for (scroll, first) in [
        (0.0, 0),
        (group.mul_add(3.0, 10.0), 150),
        (group * 199.0, 9_950),
    ] {
        app.world_mut()
            .entity_mut(contents)
            .insert(ScrollPosition(Vec2::new(0.0, scroll)));
        for _ in 0..3 {
            app.update();
        }
        let world = app.world_mut();
        let height = world.get::<Node>(list).unwrap().height;
        assert_eq!(height, Val::Px(200.0 * group));
        let mut shown = 0;
        for (row, node) in world.query::<(&VirtualListRow, &Node)>().iter(world) {
            let Some(ShownItem { index, .. }) = row.shown else {
                continue;
            };
            shown += 1;
            let header = index % 50 == 0;
            assert_eq!(node.height, Val::Px(if header { 40.0 } else { 28.0 }));
            let groups = (index / 50) as f32;
            let within = (index % 50) as f32;
            let top = groups.mul_add(
                group,
                if header {
                    0.0
                } else {
                    (within - 1.0).mul_add(28.0, 40.0)
                },
            );
            assert_eq!(node.top, Val::Px(top), "row {index}");
            assert!(
                index + 20 >= first && index <= first + 20,
                "row {index} near {first}"
            );
        }
        assert!(shown >= 8);
    }
}

#[test]
fn a_virtual_list_row_that_shows_no_item_has_no_position_among_the_items() {
    // Most pool rows show nothing and must not read as item 9,999 of 3.
    let mut app = widgets_app();
    WidgetsSetup::VirtualList.build(app.world_mut()).unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (list, contents) = virtual_list_and_contents(&mut app);
    app.world_mut()
        .entity_mut(contents)
        .insert(ScrollPosition(Vec2::new(0.0, 1_000_000.0)));
    for _ in 0..3 {
        app.update();
    }
    let world = app.world_mut();
    let items: Vec<Entity> = world
        .query::<(Entity, &ItemOf)>()
        .iter(world)
        .filter(|(_, item_of)| item_of.0 == list)
        .map(|(item, _)| item)
        .collect();
    assert_eq!(items.len(), 10_000);
    for &item in items.iter().skip(3) {
        world.despawn(item);
    }
    for _ in 0..3 {
        app.update();
    }

    let world = app.world_mut();
    let rows: Vec<_> = world
        .query::<(&VirtualListRow, &AccessibilityNode)>()
        .iter(world)
        .map(|(row, node)| {
            (
                row.shown.map(|shown| shown.index),
                node.position_in_set(),
                node.size_of_set(),
            )
        })
        .collect();
    assert_eq!(rows.len(), 13);
    let empty = rows.iter().filter(|(index, ..)| index.is_none()).count();
    assert_eq!(empty, 10, "rows showing no item: {rows:?}");
    for (index, position, size) in rows {
        match index {
            Some(index) => assert_eq!((position, size), (Some(index + 1), Some(3)), "{index}"),
            None => assert_eq!((position, size), (None, None), "a row showing no item"),
        }
    }
}

/// Each row's item text (`None` when it shows no item) and accessible label.
fn row_names(app: &mut App) -> Vec<(Option<String>, Option<String>)> {
    let world = app.world_mut();
    let mut rows = world.query::<(&VirtualListRow, &AccessibilityNode)>();
    rows.iter(world)
        .map(|(row, node)| {
            let item = row.shown.and_then(|shown| {
                let item = world.get::<Item<String>>(shown.item)?;
                Some(item.data.clone())
            });
            (item, node.label().map(str::to_string))
        })
        .collect()
}

fn row_ticks(app: &mut App) -> Vec<bevy::ecs::change_detection::Tick> {
    let world = app.world_mut();
    let mut rows = world.query_filtered::<Ref<AccessibilityNode>, With<VirtualListRow>>();
    rows.iter(world).map(|node| node.last_changed()).collect()
}

#[test]
fn virtual_list_rows_are_named_by_their_item_through_scrolling_and_edits() {
    let mut app = widgets_app();
    WidgetsSetup::VirtualList.build(app.world_mut()).unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (_, contents) = virtual_list_and_contents(&mut app);
    for offset in [0.0, 1.0, 7.0, 5_000.0, 9_990.0, 3.0] {
        app.world_mut()
            .entity_mut(contents)
            .insert(ScrollPosition(Vec2::new(0.0, offset * 28.0)));
        // One frame: a row never keeps the name of the item it showed before.
        app.update();
        let names = row_names(&mut app);
        assert!(names.iter().any(|(item, _)| item.is_some()));
        for (item, name) in names {
            assert_eq!(name, item, "scrolled to {offset}");
        }
    }

    let shown = app
        .world_mut()
        .query::<&VirtualListRow>()
        .iter(app.world())
        .find_map(|row| row.shown)
        .unwrap();
    app.world_mut()
        .get_mut::<Item<String>>(shown.item)
        .unwrap()
        .data = "Renamed".into();
    app.update();
    let renamed = (Some("Renamed".into()), Some("Renamed".into()));
    assert!(row_names(&mut app).contains(&renamed));

    app.update();
    let before = row_ticks(&mut app);
    app.update();
    app.update();
    assert_eq!(row_ticks(&mut app), before, "an idle frame writes no node");

    let items: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<ItemOf>>()
        .iter(app.world())
        .collect();
    for item in items.into_iter().skip(3) {
        app.world_mut().despawn(item);
    }
    for _ in 0..3 {
        app.update();
    }
    for (item, name) in row_names(&mut app) {
        assert_eq!(name, item, "after the items went");
    }
}

/// The role, position and set size of each pooled row that shows an item, by the item's index.
fn row_places(app: &mut App) -> Vec<(usize, Role, Option<usize>, Option<usize>)> {
    let world = app.world_mut();
    let mut rows = world.query::<(&VirtualListRow, &AccessibilityNode)>();
    rows.iter(world)
        .filter_map(|(row, node)| {
            let index = row.shown?.index;
            Some((
                index,
                node.role(),
                node.position_in_set(),
                node.size_of_set(),
            ))
        })
        .collect()
}

#[test]
fn a_virtual_list_header_row_is_a_heading_that_no_position_counts() {
    let mut app = widgets_app();
    WidgetsSetup::GroupedVirtualList
        .build(app.world_mut())
        .unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (list, contents) = virtual_list_and_contents(&mut app);
    let count = app.world().get::<ItemValues>(list).unwrap().len();
    // A header at every 50th index.
    let headers = count.div_ceil(50);
    let size = |app: &App| {
        app.world()
            .get::<AccessibilityNode>(list)
            .unwrap()
            .size_of_set()
    };
    assert_eq!(size(&app), Some(count - headers));

    // The same pooled rows are handed from headers to items and back.
    for offset in [0.0, 40.0, 68.0, 96.0, 1_412.0, 5_000.0 * 28.0, 0.0] {
        app.world_mut()
            .entity_mut(contents)
            .insert(ScrollPosition(Vec2::new(0.0, offset)));
        app.update();
        let places = row_places(&mut app);
        assert!(!places.is_empty());
        for (index, role, position, set) in places {
            let wanted = if index % 50 == 0 {
                (Role::Heading, None, None)
            } else {
                let position = index + 1 - (index / 50 + 1);
                (Role::ListItem, Some(position), Some(count - headers))
            };
            assert_eq!((role, position, set), wanted, "row {index} at {offset}");
        }
    }

    app.update();
    let before = row_ticks(&mut app);
    app.update();
    assert_eq!(row_ticks(&mut app), before, "an idle frame writes no node");

    app.world_mut()
        .entity_mut(list)
        .remove::<VirtualListHeaders>();
    app.update();
    assert_eq!(size(&app), Some(count));
    for (index, role, position, set) in row_places(&mut app) {
        assert_eq!(
            (role, position, set),
            (Role::ListItem, Some(index + 1), Some(count)),
            "row {index} without headers"
        );
    }
}

#[test]
fn a_virtual_list_leaves_a_heading_an_app_gave_an_item_row() {
    // Makes the row of "Row 2" a heading.
    fn create(
        spawner: In<ItemViewSpawner>,
        items: Query<&Item<String>>,
        mut nodes: Query<&mut AccessibilityNode>,
    ) {
        if items
            .get(spawner.item)
            .is_ok_and(|item| item.data == "Row 2")
            && let Ok(mut node) = nodes.get_mut(spawner.view)
        {
            node.set_role(Role::Heading);
        }
    }

    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let creator = ItemViewCreator::new(app.world_mut().register_system(create));
    let list = app
        .world_mut()
        .spawn((
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            creator,
            Selection::builder()
                .one()
                .build_with_items((1..=3).map(|number| Item::new(format!("Row {number}")))),
            ChildOf(root),
        ))
        .id();
    let roles = |app: &mut App| {
        let mut places: Vec<(usize, Role)> = row_places(app)
            .into_iter()
            .map(|(index, role, ..)| (index, role))
            .collect();
        places.sort_by_key(|(index, _)| *index);
        places.into_iter().map(|(_, role)| role).collect::<Vec<_>>()
    };
    let app_heading = [Role::ListItem, Role::Heading, Role::ListItem];
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(roles(&mut app), app_heading);

    let height = RowHeight::new(40.0).unwrap();
    app.world_mut()
        .entity_mut(list)
        .insert(VirtualListHeaders::new(height, [0]));
    app.update();
    app.update();
    assert_eq!(
        roles(&mut app),
        [Role::Heading, Role::Heading, Role::ListItem]
    );

    app.world_mut()
        .entity_mut(list)
        .remove::<VirtualListHeaders>();
    app.update();
    app.update();
    assert_eq!(roles(&mut app), app_heading);
}

#[test]
fn a_custom_virtual_list_row_loses_the_apps_name_when_handed_to_another_item() {
    // Names the first 100 items only, on the node or by an `AccessibleLabel`.
    fn create(
        spawner: In<ItemViewSpawner>,
        items: Query<&Item<String>>,
        mut nodes: Query<&mut AccessibilityNode>,
        mut commands: Commands,
    ) {
        let number = items
            .get(spawner.item)
            .ok()
            .and_then(|item| item.data.parse::<u32>().ok())
            .filter(|number| *number < 100);
        let Some(number) = number else {
            return;
        };
        let name = format!("App {number}");
        if number % 2 == 0 {
            if let Ok(mut node) = nodes.get_mut(spawner.view) {
                node.set_label(name);
            }
        } else {
            commands
                .entity(spawner.view)
                .insert(AccessibleLabel::new(name));
        }
    }

    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let create = app.world_mut().register_system(create);
    let area = app
        .world_mut()
        .spawn((
            Node {
                height: px(100),
                overflow: Overflow::scroll_y(),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let list = app
        .world_mut()
        .spawn((
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            ItemViewCreator::new(create),
            Selection::builder()
                .zero_or_more()
                .build_with_items(Vec::<Item<String>>::new()),
            ChildOf(area),
        ))
        .id();
    for index in 0..1_000 {
        app.world_mut()
            .spawn((Item::new(index.to_string()), ItemOf(list)));
    }
    for _ in 0..4 {
        app.update();
    }
    for (offset, named) in [(0.0, true), (500.0, false), (3.0, true)] {
        app.world_mut()
            .entity_mut(area)
            .insert(ScrollPosition(Vec2::new(0.0, offset * 28.0)));
        app.update();
        let names = row_names(&mut app);
        assert!(names.iter().any(|(item, _)| item.is_some()));
        for (item, name) in names {
            let wanted = item.filter(|_| named).map(|item| format!("App {item}"));
            assert_eq!(name, wanted, "scrolled to {offset}");
        }
    }
}

#[test]
fn a_first_page_down_on_a_virtual_list_without_an_active_row_lands_on_the_first_item() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let mut list = Entity::PLACEHOLDER;
    app.world_mut().entity_mut(root).with_children(|root| {
        list = root
            .spawn((
                VirtualList::new(RowHeight::new(28.0).unwrap()),
                Selection::builder()
                    .zero_or_more()
                    .build_with_items(Vec::<Item<String>>::new()),
            ))
            .id();
    });
    for _ in 0..3 {
        app.update();
    }
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(list, FocusCause::Navigated);
    app.update();
    let first = app
        .world_mut()
        .spawn((Item::new("Row 1".to_string()), ItemOf(list)))
        .id();
    for index in 2..=100 {
        app.world_mut()
            .spawn((Item::new(format!("Row {index}")), ItemOf(list)));
    }
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(active_row(&app, list), None);

    send_key(&mut app, KeyCode::PageDown, ButtonState::Pressed, false);
    app.update();

    let row = active_row(&app, list).unwrap();
    assert_eq!(
        app.world()
            .get::<VirtualListRow>(row)
            .and_then(|row| row.shown.map(|shown| shown.item)),
        Some(first)
    );
}

fn virtual_row_with_button(
    spawner: In<ItemViewSpawner>,
    items: Query<&Item<String>>,
    mut commands: Commands,
) {
    let Ok(item) = items.get(spawner.item) else {
        return;
    };
    let label = format!("In row {}", item.data);
    commands.entity(spawner.view).with_children(|view| {
        view.spawn((
            Name::new(label.clone()),
            PushButton::from_label(label),
            Node {
                width: px(90),
                ..default()
            },
        ));
    });
}

fn spawn_virtual_list_with_creator(world: &mut World) {
    let create = world.register_system(virtual_row_with_button);
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("creator scroll area"),
            Node {
                width: px(240),
                height: px(200),
                ..default()
            },
            ScrollArea::bundle(
                move |parent: &mut ChildSpawner| {
                    parent.spawn((
                        Name::new("creator list"),
                        VirtualList::new(RowHeight::new(48.0).unwrap()),
                        ItemViewCreator::new(create),
                        Selection::builder()
                            .one()
                            .build_with_items((1..=100).map(|row| Item::new(format!("Row {row}")))),
                    ));
                },
                true,
                false,
            ),
        ));
    });
}

fn shown_rows_with_children(app: &mut App) -> Vec<(String, Vec<String>)> {
    let world = app.world_mut();
    let mut rows: Vec<(usize, String, Vec<String>)> = world
        .query::<(&VirtualListRow, &Node, Option<&Children>)>()
        .iter(world)
        .filter(|(_, node, _)| node.display != Display::None)
        .filter_map(|(row, _, children)| {
            let item = world.get::<Item<String>>(row.shown?.item)?.data.clone();
            let names = children
                .into_iter()
                .flatten()
                .filter_map(|child| world.get::<Name>(*child))
                .map(|name| name.as_str().to_owned())
                .collect();
            Some((row.shown?.index, item, names))
        })
        .collect();
    rows.sort_unstable();
    rows.into_iter()
        .map(|(_, item, names)| (item, names))
        .collect()
}

#[derive(Resource, Default)]
struct InsertedRows(Vec<Option<ShownItem>>);

#[test]
fn a_virtual_list_row_shows_an_item_with_its_index_or_nothing_and_an_insert_observer_gets_both() {
    let mut app = widgets_app();
    app.init_resource::<InsertedRows>();
    app.add_observer(
        |t: On<Insert<VirtualListRow>>,
         rows: Query<&VirtualListRow>,
         mut seen: ResMut<InsertedRows>| {
            if let Ok(row) = rows.get(t.event_target()) {
                seen.0.push(row.shown);
            }
        },
    );
    spawn_virtual_list_with_creator(app.world_mut());
    for _ in 0..4 {
        app.update();
    }

    let world = app.world_mut();
    let shown: Vec<_> = world
        .query::<&VirtualListRow>()
        .iter(world)
        .filter_map(|row| row.shown)
        .collect();
    assert!(!shown.is_empty());
    for ShownItem { index, item } in shown {
        let text = world.get::<Item<String>>(item).unwrap().data.clone();
        assert_eq!(text, format!("Row {}", index + 1));
    }

    let seen = &app.world().get_resource::<InsertedRows>().unwrap().0;
    assert!(seen.iter().any(Option::is_some), "no insert showed an item");
    assert!(seen.iter().flatten().all(|shown| shown.index < 100));
}

#[test]
fn a_virtual_list_runs_its_creator_again_for_a_row_handed_to_another_item() {
    let mut app = widgets_app();
    spawn_virtual_list_with_creator(app.world_mut());
    for _ in 0..4 {
        app.update();
    }
    let assert_each_row_holds_one_button_for_its_item = |app: &mut App| {
        let rows = shown_rows_with_children(app);
        assert!(!rows.is_empty());
        for (item, children) in rows {
            assert_eq!(children, [format!("In row {item}")], "row of {item}");
        }
    };
    assert_each_row_holds_one_button_for_its_item(&mut app);
    let (rows, entities) = rows_and_entities(&mut app);
    let first = shown_rows_with_children(&mut app);
    assert_eq!(first.first().map(|(item, _)| item.as_str()), Some("Row 1"));

    let contents = app
        .world_mut()
        .query_filtered::<Entity, With<ScrollContents>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .entity_mut(contents)
        .insert(ScrollPosition(Vec2::new(0.0, 2_400.0)));
    for _ in 0..3 {
        app.update();
    }

    assert_each_row_holds_one_button_for_its_item(&mut app);
    let scrolled = shown_rows_with_children(&mut app);
    assert!(
        scrolled.iter().all(|row| !first.contains(row)),
        "{scrolled:?} still shows a row of {first:?}"
    );
    assert_eq!(rows_and_entities(&mut app), (rows, entities));
    let world = app.world_mut();
    let row_one_buttons = world
        .query::<&Name>()
        .iter(world)
        .filter(|name| name.as_str() == "In row Row 1")
        .count();
    assert_eq!(row_one_buttons, 0, "the old children are gone");
}

#[test]
fn a_click_on_a_button_in_a_virtual_list_row_leaves_the_selection_alone() {
    let selected = |items: &[&str]| {
        Step::check(Check::app(WidgetsCheck::Selected {
            of: Target::name("creator list"),
            items: items.iter().map(ToString::to_string).collect(),
        }))
    };
    let scenario = Scenario::new("a click on a button in a row is the button's")
        .setup(spawn_virtual_list_with_creator)
        .steps([
            Step::wait(4),
            selected(&["Row 1"]),
            Step::move_to(Target::name("In row Row 3")),
            Step::click(),
            selected(&["Row 1"]),
            Step::move_to(Target::nth(3, Target::component::<VirtualListRow>())),
            Step::click(),
            selected(&["Row 4"]),
        ]);
    let report = play(&scenario);
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn a_virtual_list_row_follows_its_items_text_changing_in_place() {
    let mut app = widgets_app();
    WidgetsSetup::VirtualList.build(app.world_mut()).unwrap();
    for _ in 0..4 {
        app.update();
    }
    let world = app.world_mut();
    let row_one = world
        .query::<(Entity, &Item<String>)>()
        .iter(world)
        .find_map(|(entity, item)| (item.data == "Row 1").then_some(entity))
        .unwrap();
    world.entity_mut(row_one).insert(Item::new("Changed"));
    app.update();

    assert_eq!(
        shown_rows(&mut app).first().map(String::as_str),
        Some("Changed")
    );
}

#[test]
fn a_virtual_list_over_a_selection_reference_shows_and_marks_the_referenced_selection() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let shared = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["a", "b", "c"].map(Item::new)),
        )
        .id();
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            Selection::reference(shared),
        ));
    });
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(shown_rows(&mut app), ["a", "b", "c"]);

    let [_, b, _] = items_of(&app, shared);
    change(&mut app, shared, move |selection| {
        selection.set_selection([b])
    });
    app.update();

    let world = app.world_mut();
    let selected: Vec<Option<Entity>> = world
        .query_filtered::<&VirtualListRow, With<Selected>>()
        .iter(world)
        .map(|row| row.shown.map(|shown| shown.item))
        .collect();
    assert_eq!(selected, [Some(b)]);
}

fn shown_row_backgrounds(app: &mut App) -> Vec<Color> {
    let world = app.world_mut();
    let mut rows: Vec<(usize, Color)> = world
        .query::<(&VirtualListRow, &Node, &BackgroundColor)>()
        .iter(world)
        .filter(|(_, node, _)| node.display != Display::None)
        .filter_map(|(row, _, background)| Some((row.shown?.index, background.0)))
        .collect();
    rows.sort_unstable_by_key(|(index, _)| *index);
    rows.into_iter().map(|(_, color)| color).collect()
}

fn settled_virtual_list_app() -> App {
    let mut app = widgets_app();
    WidgetsSetup::VirtualList.build(app.world_mut()).unwrap();
    for _ in 0..4 {
        app.update();
    }
    app
}

#[test]
fn idle_frames_leave_a_virtual_lists_rows_as_they_were() {
    let mut app = settled_virtual_list_app();
    let text = shown_rows(&mut app);
    let backgrounds = shown_row_backgrounds(&mut app);
    let counts = rows_and_entities(&mut app);
    for _ in 0..30 {
        app.update();
    }
    assert_eq!(shown_rows(&mut app), text);
    assert_eq!(shown_row_backgrounds(&mut app), backgrounds);
    assert_eq!(rows_and_entities(&mut app), counts);
}

#[test]
fn a_virtual_list_row_follows_a_theme_change_after_idle_frames() {
    let mut app = settled_virtual_list_app();
    for _ in 0..10 {
        app.update();
    }
    let before = shown_row_backgrounds(&mut app);
    let mut theme = app.world_mut().get_resource_mut::<Theme>().unwrap();
    let mode = if theme.mode() == ThemeMode::Dark {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    theme.set_mode(mode);
    app.update();
    app.update();
    let after = shown_row_backgrounds(&mut app);
    assert_eq!(before.len(), after.len());
    assert_ne!(before, after, "the rows kept the old theme's colors");
}

#[test]
fn a_virtual_list_row_follows_a_selection_change_after_idle_frames() {
    let mut app = settled_virtual_list_app();
    for _ in 0..10 {
        app.update();
    }
    let (list, _) = virtual_list_and_contents(&mut app);
    let before = shown_row_backgrounds(&mut app);
    let third = app
        .world()
        .get::<ItemValues>(list)
        .unwrap()
        .iter()
        .nth(2)
        .unwrap();
    change(&mut app, list, move |selection| {
        selection.set_selection([third])
    });
    app.update();

    let world = app.world_mut();
    let selected: Vec<Option<Entity>> = world
        .query_filtered::<&VirtualListRow, With<Selected>>()
        .iter(world)
        .map(|row| row.shown.map(|shown| shown.item))
        .collect();
    assert_eq!(selected, [Some(third)]);
    assert_ne!(before, shown_row_backgrounds(&mut app));
}

#[test]
fn a_virtual_list_row_follows_a_text_change_after_idle_frames() {
    let mut app = settled_virtual_list_app();
    for _ in 0..10 {
        app.update();
    }
    let world = app.world_mut();
    let row_two = world
        .query::<(Entity, &Item<String>)>()
        .iter(world)
        .find_map(|(entity, item)| (item.data == "Row 2").then_some(entity))
        .unwrap();
    world.entity_mut(row_two).insert(Item::new("Renamed"));
    app.update();
    assert_eq!(
        shown_rows(&mut app).get(1).map(String::as_str),
        Some("Renamed")
    );
}

#[test]
fn a_virtual_list_shows_an_item_added_after_idle_frames() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let shared = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["a", "b", "c"].map(Item::new)),
        )
        .id();
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            Selection::reference(shared),
        ));
    });
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(shown_rows(&mut app), ["a", "b", "c"]);

    app.world_mut().spawn((Item::new("d"), ItemOf(shared)));
    app.update();
    app.update();
    assert_eq!(shown_rows(&mut app), ["a", "b", "c", "d"]);
}

#[test]
fn invalid_virtual_list_row_heights_are_rejected_and_the_minimum_keeps_the_pool_bounded() {
    for row_height in [0.0, -1.0, f32::NAN, f32::INFINITY, 1e-30] {
        assert!(matches!(
            RowHeight::new(row_height),
            Err(RowHeightError::NotFinite | RowHeightError::BelowMinimum)
        ));
    }

    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            VirtualList::new(RowHeight::new(MIN_ROW_HEIGHT).unwrap()),
            Selection::builder()
                .one()
                .build_with_items((0..10_000).map(|row| Item::new(row.to_string()))),
        ));
    });
    for _ in 0..4 {
        app.update();
    }
    assert!(rows_and_entities(&mut app).0 < 100);
}

#[test]
fn separated_virtual_list_rejects_a_row_height_at_or_below_its_chrome() {
    for row_height in [10.0, 22.0] {
        let height = RowHeight::new(row_height).unwrap();
        assert!(matches!(
            VirtualList::separated(height),
            Err(RowHeightError::SeparatedTooShort)
        ));
    }
}

#[test]
fn a_separated_virtual_list_with_a_row_height_just_above_its_padding_and_ring_shows_rows() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            VirtualList::separated(RowHeight::new(23.0).unwrap()).unwrap(),
            Selection::builder()
                .one()
                .build_with_items(["a", "b", "c"].map(Item::new)),
        ));
    });
    for _ in 0..4 {
        app.update();
    }

    assert!(rows_and_entities(&mut app).0 > 0);
}
