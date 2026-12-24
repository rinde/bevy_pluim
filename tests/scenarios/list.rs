//! Scenario tests of `List`.

use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy::ui_widgets::{Activate, ListItem};
use bevy::window::PrimaryWindow;
use bevy_pluim::combo::{Combo, ComboRefs, ComboState};
use bevy_pluim::list::{ItemHeader, ItemView, ItemViewCreator, ItemViewSpawner, List, ListLayout};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::scroll_area::{ScrollArea, ScrollContents};
use bevy_pluim::select::{Item, Selection};

use crate::common::{spawn_camera_and_root, widgets_app};
use crate::widgets_setup::Clicks;
use crate::{
    active_row, directional_navigation_app, directional_navigation_screen, focus_of, logical_width,
    named, navigate_with_arrow_keys, send_key,
};

fn row_with_button(
    spawner: In<ItemViewSpawner>,
    items: Query<&Item<String>>,
    mut commands: Commands,
) {
    let Ok(item) = items.get(spawner.item) else {
        return;
    };
    let label = format!("In row {}", item.data);
    commands.entity(spawner.view).with_children(|view| {
        view.spawn((Name::new(label.clone()), PushButton::from_label(label)));
    });
}

fn button_in_a_list_row_app() -> (App, Entity) {
    let mut app = directional_navigation_app();
    let create = app.world_mut().register_system(row_with_button);
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn(Node {
            column_gap: px(20),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Name::new("row list"),
                List,
                ItemViewCreator::new(create),
                Selection::builder()
                    .one()
                    .build_with_items(["a", "b", "c"].map(Item::new)),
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
    let in_row = named(&mut app, "In row a");
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(in_row, FocusCause::Navigated);
    app.update();
    let list = named(&mut app, "row list");
    (app, list)
}

#[test]
fn a_held_arrow_key_moves_the_focus_out_of_a_button_inside_a_list_row() {
    let (mut app, _) = button_in_a_list_row_app();
    let beside = named(&mut app, "Beside");

    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Pressed, true);

    assert_eq!(focus_of(&app), Some(beside));
}

#[test]
fn a_first_arrow_press_moves_the_focus_out_of_a_button_inside_a_list_row() {
    let (mut app, _) = button_in_a_list_row_app();
    let beside = named(&mut app, "Beside");

    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Pressed, false);

    assert_eq!(focus_of(&app), Some(beside));
}

#[test]
fn home_and_end_on_a_button_inside_a_list_row_leave_the_active_row_alone() {
    let (mut app, list) = button_in_a_list_row_app();
    let in_row = named(&mut app, "In row a");
    let active = active_row(&app, list);

    send_key(&mut app, KeyCode::End, ButtonState::Pressed, false);
    assert_eq!(active_row(&app, list), active);
    send_key(&mut app, KeyCode::End, ButtonState::Released, false);
    send_key(&mut app, KeyCode::Home, ButtonState::Pressed, false);
    assert_eq!(active_row(&app, list), active);

    assert_eq!(focus_of(&app), Some(in_row));
}

#[test]
fn a_held_arrow_key_does_not_move_the_focus_out_of_a_focused_list() {
    let mut app = directional_navigation_app();
    directional_navigation_screen(app.world_mut());
    app.update();
    app.update();
    let list = named(&mut app, "nav list");
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(list, FocusCause::Navigated);
    app.update();

    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Pressed, false);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Pressed, true);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Pressed, true);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Released, false);

    assert_eq!(
        app.world().get_resource::<InputFocus>().unwrap().get(),
        Some(list)
    );
}

fn paged_list_bundle(rows: usize, layout: ListLayout) -> impl Bundle {
    (
        Name::new("paged list"),
        List,
        layout,
        Selection::builder().zero_or_one().build_with_items(
            (0..rows).map(|n| (Item::new(format!("Row {n:02}")), ItemHeader(n == 5))),
        ),
    )
}

/// The position of the active row among the pickable rows of `list`.
fn active_index(app: &App, list: Entity) -> usize {
    let active = active_row(app, list).unwrap();
    app.world()
        .get::<Children>(list)
        .unwrap()
        .iter()
        .filter(|row| app.world().get::<ListItem>(*row).is_some())
        .position(|row| row == active)
        .unwrap()
}

fn focus_list(app: &mut App, list: Entity) {
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(list, FocusCause::Navigated);
    app.update();
}

fn hold(app: &mut App, key: KeyCode) {
    send_key(app, key, ButtonState::Pressed, true);
    app.update();
}

fn tap_key(app: &mut App, key: KeyCode) {
    send_key(app, key, ButtonState::Pressed, false);
    send_key(app, key, ButtonState::Released, false);
    app.update();
}

/// The top and bottom of a node on screen.
fn vertical_span(app: &App, entity: Entity) -> (f32, f32) {
    let computed = app.world().get::<ComputedNode>(entity).unwrap();
    let center = app
        .world()
        .get::<UiGlobalTransform>(entity)
        .unwrap()
        .translation
        .y;
    let half = computed.size().y / 2.0;
    (center - half, center + half)
}

fn assert_active_in_view(app: &App, list: Entity, view: Entity) {
    let (top, bottom) = vertical_span(app, active_row(app, list).unwrap());
    let (view_top, view_bottom) = vertical_span(app, view);
    let computed = app.world().get::<ComputedNode>(view).unwrap();
    let scale = computed.inverse_scale_factor();
    let view_top = computed.border.min_inset.y.mul_add(scale, view_top);
    let view_bottom = computed.border.max_inset.y.mul_add(-scale, view_bottom);
    assert!(
        top >= view_top - 0.5 && bottom <= view_bottom + 0.5,
        "row {top}..{bottom} is outside {view_top}..{view_bottom}"
    );
}

/// How many row pitches fit in the height of `view`.
#[expect(clippy::cast_sign_loss, reason = "both lengths are positive")]
fn rows_per_view(app: &App, list: Entity, view_height: f32) -> usize {
    let rows: Vec<Entity> = app.world().get::<Children>(list).unwrap().iter().collect();
    let pitch = vertical_span(app, rows[1]).0 - vertical_span(app, rows[0]).0;
    (view_height / pitch).floor() as usize
}

fn list_in_a_scroll_area() -> (App, Entity, Entity) {
    list_in_a_scroll_area_laid_out(ListLayout::Vertical)
}

fn list_in_a_scroll_area_laid_out(layout: ListLayout) -> (App, Entity, Entity) {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let area = app
        .world_mut()
        .spawn((
            Node {
                width: px(200),
                max_height: px(200),
                ..default()
            },
            ScrollArea::bundle(
                move |parent: &mut ChildSpawner| {
                    parent.spawn(paged_list_bundle(40, layout));
                },
                true,
                false,
            ),
            ChildOf(root),
        ))
        .id();
    for _ in 0..6 {
        app.update();
    }
    let list = named(&mut app, "paged list");
    let contents = app.world().get::<ChildOf>(list).unwrap().parent();
    assert!(
        app.world().get::<ScrollContents>(contents).is_some(),
        "{area}"
    );
    focus_list(&mut app, list);
    (app, list, contents)
}

#[test]
fn held_arrows_and_page_keys_move_a_list_in_a_scroll_area_and_keep_the_active_row_in_view() {
    let (mut app, list, view) = list_in_a_scroll_area();
    let page = rows_per_view(&app, list, 200.0);
    assert!(page > 1);
    assert_eq!(active_index(&app, list), 0);

    for expected in 1..=12 {
        hold(&mut app, KeyCode::ArrowDown);
        assert_eq!(active_index(&app, list), expected);
        assert_active_in_view(&app, list, view);
    }
    hold(&mut app, KeyCode::ArrowUp);
    assert_eq!(active_index(&app, list), 11);

    tap_key(&mut app, KeyCode::Home);
    tap_key(&mut app, KeyCode::PageDown);
    // The heading after the fifth row takes room but is not a row to land on.
    let first = active_index(&app, list);
    assert!(
        first == page || first == page - 1,
        "{first} of a page of {page}"
    );
    assert_active_in_view(&app, list, view);
    hold(&mut app, KeyCode::PageDown);
    assert_eq!(active_index(&app, list), first + page);
    assert_active_in_view(&app, list, view);
    tap_key(&mut app, KeyCode::PageUp);
    assert_eq!(active_index(&app, list), first);
    assert_active_in_view(&app, list, view);

    for _ in 0..20 {
        tap_key(&mut app, KeyCode::PageDown);
    }
    assert_eq!(active_index(&app, list), 38);
    assert_active_in_view(&app, list, view);
    hold(&mut app, KeyCode::ArrowDown);
    assert_eq!(active_index(&app, list), 0);
    assert_active_in_view(&app, list, view);
    hold(&mut app, KeyCode::ArrowUp);
    assert_eq!(active_index(&app, list), 38);
    assert_active_in_view(&app, list, view);
    for _ in 0..20 {
        tap_key(&mut app, KeyCode::PageUp);
    }
    assert_eq!(active_index(&app, list), 0);
}

#[test]
fn a_list_without_a_scroll_area_pages_by_the_window_and_keeps_its_keys() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let list = app
        .world_mut()
        .spawn((paged_list_bundle(60, ListLayout::Vertical), ChildOf(root)))
        .id();
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .entity_mut(window)
        .observe(|_: On<FocusedInput<KeyboardInput>>, mut clicks: ResMut<Clicks>| clicks.0 += 1);
    app.init_resource::<Clicks>();
    for _ in 0..3 {
        app.update();
    }
    let height = app.world().get::<Window>(window).unwrap().height();
    let page = rows_per_view(&app, list, height);
    focus_list(&mut app, list);

    tap_key(&mut app, KeyCode::PageDown);
    let first = active_index(&app, list);
    assert!(
        first == page || first == page - 1,
        "{first} of a page of {page}"
    );
    hold(&mut app, KeyCode::PageUp);
    assert_eq!(active_index(&app, list), 0);
    hold(&mut app, KeyCode::ArrowDown);
    assert_eq!(active_index(&app, list), 1);

    assert_eq!(app.world().get_resource::<Clicks>().unwrap().0, 0);
}

#[test]
fn page_keys_keep_the_column_of_a_grid_and_run_along_a_horizontal_list() {
    for (layout, stride) in [
        (ListLayout::VerticalGrid { columns: 3 }, 3),
        (ListLayout::Horizontal, 1),
    ] {
        let mut app = widgets_app();
        let root = spawn_camera_and_root(app.world_mut());
        let list = app
            .world_mut()
            .spawn((
                List,
                layout,
                Selection::builder()
                    .zero_or_one()
                    .build_with_items((0..300).map(|n| Item::new(format!("{n:03}")))),
                ChildOf(root),
            ))
            .id();
        for _ in 0..3 {
            app.update();
        }
        focus_list(&mut app, list);
        hold(&mut app, KeyCode::ArrowRight);

        tap_key(&mut app, KeyCode::PageDown);
        let on = active_index(&app, list);
        assert!(on > 1 + stride && on < 299, "{layout:?}: {on}");
        assert_eq!((on - 1) % stride, 0, "{layout:?}: {on}");
        tap_key(&mut app, KeyCode::PageUp);
        assert_eq!(active_index(&app, list), 1, "{layout:?}");
    }
}

#[test]
fn up_and_down_scroll_a_grid_in_a_scroll_area_only_to_the_row_they_move_to() {
    let (mut app, list, view) =
        list_in_a_scroll_area_laid_out(ListLayout::VerticalGrid { columns: 3 });
    let scroll = |app: &App| app.world().get::<ScrollPosition>(view).unwrap().y;

    // A `ListBox` would wrap to the last row from here and scroll there.
    tap_key(&mut app, KeyCode::ArrowUp);
    assert_eq!(active_index(&app, list), 0);
    assert!(scroll(&app) < 10.0, "{}", scroll(&app));

    for _ in 0..20 {
        tap_key(&mut app, KeyCode::ArrowDown);
        assert_active_in_view(&app, list, view);
    }
    // The last of the 40 cells, one of which is a heading.
    assert_eq!(active_index(&app, list), 38);
    let bottom = scroll(&app);
    tap_key(&mut app, KeyCode::ArrowDown);
    assert!((scroll(&app) - bottom).abs() < 0.5);
    hold(&mut app, KeyCode::ArrowUp);
    assert_eq!(active_index(&app, list), 35);
    assert_active_in_view(&app, list, view);
}

#[test]
fn held_arrows_and_page_keys_work_in_the_popup_of_a_combo() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items((0..100).map(|n| Item::new(format!("Row {n:02}")))),
            ChildOf(root),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let refs = *app.world().get::<ComboRefs>(combo).unwrap();
    app.world_mut().trigger(Activate {
        entity: refs.button(),
    });
    for _ in 0..5 {
        app.update();
    }
    let list = refs.list();
    assert_eq!(focus_of(&app), Some(list));

    hold(&mut app, KeyCode::ArrowDown);
    hold(&mut app, KeyCode::ArrowDown);
    assert_eq!(active_index(&app, list), 2);
    tap_key(&mut app, KeyCode::PageDown);
    let on = active_index(&app, list);
    assert!(on > 5 && on < 99, "{on}");
    assert_active_in_view(&app, list, list);
    for _ in 0..20 {
        hold(&mut app, KeyCode::PageDown);
    }
    assert_eq!(active_index(&app, list), 99);
    assert_active_in_view(&app, list, list);
    tap_key(&mut app, KeyCode::PageUp);
    assert_eq!(active_index(&app, list), 99 - (on - 2));
    assert_active_in_view(&app, list, list);
    assert_eq!(
        app.world().get::<ComboState>(combo),
        Some(&ComboState::Open)
    );
}

fn list_scroll_area_height(rows: usize) -> (f32, f32) {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let area = app
        .world_mut()
        .spawn((
            Node {
                width: px(200),
                max_height: px(200),
                ..default()
            },
            ScrollArea::bundle(
                move |parent: &mut ChildSpawner| {
                    parent.spawn((
                        List,
                        Selection::builder()
                            .one()
                            .build_with_items((1..=rows).map(|n| Item::new(format!("Row {n}")))),
                    ));
                },
                true,
                false,
            ),
            ChildOf(root),
        ))
        .id();
    for _ in 0..6 {
        app.update();
    }
    let height = {
        let computed = app.world().get::<ComputedNode>(area).unwrap();
        computed.size().y * computed.inverse_scale_factor()
    };
    let contents = *app.world().get::<Children>(area).unwrap().first().unwrap();
    let computed = app.world().get::<ComputedNode>(contents).unwrap();
    let overflow =
        (computed.content_size().y - computed.size().y) * computed.inverse_scale_factor();
    (height, overflow)
}

#[test]
fn a_list_in_a_scroll_area_with_a_maximum_height_grows_with_its_rows_and_then_scrolls() {
    let (short, short_overflow) = list_scroll_area_height(2);
    assert!(short < 200.0, "grows to its rows: {short}");
    assert!(short_overflow < 1.0, "nothing to scroll: {short_overflow}");

    let (tall, tall_overflow) = list_scroll_area_height(30);
    assert!((tall - 200.0).abs() < 1.5, "stops at the maximum: {tall}");
    assert!(tall_overflow > 100.0, "the rest scrolls: {tall_overflow}");
}

#[test]
fn a_horizontal_list_in_a_narrow_parent_keeps_the_content_width_of_its_rows() {
    let mut app = widgets_app();
    app.world_mut().spawn(Camera2d);
    let parent = app
        .world_mut()
        .spawn(Node {
            width: px(200),
            ..default()
        })
        .id();
    app.world_mut().spawn((
        List,
        ListLayout::Horizontal,
        Selection::builder()
            .one()
            .build_with_items((0..10).map(|n| Item::new(format!("a long item label number {n}")))),
        ChildOf(parent),
    ));
    for _ in 0..6 {
        app.update();
    }
    let rows: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<ItemView>>()
        .iter(app.world())
        .collect();
    assert_eq!(rows.len(), 10);
    for row in rows {
        let width = logical_width(&app, row);
        assert!(width > 100.0, "a row shrank to {width} px in a 200 px list");
    }
}
