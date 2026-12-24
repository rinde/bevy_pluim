//! Scenario tests of `FilterCombo`.

use bevy::ecs::system::RunSystemOnce;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, Selected};
use bevy::ui_widgets::ActiveDescendant;
use bevy::window::PrimaryWindow;
use bevy_pluim::combo::ComboState;
use bevy_pluim::filter_combo::{FilterCombo, FilterComboRefs};
use bevy_pluim::select::{Item, ItemValues, Selection, SelectionParam};
use bevy_stagecraft::DEFAULT_WINDOW_SIZE;

use crate::common::{spawn_camera_and_root, widgets_app};
use crate::{
    ComboKind, a_capped_popup_moves_above_once_it_fits_there, edges, item_views, send_key, settle,
};

#[test]
fn a_capped_filter_combo_popup_moves_above_once_the_window_has_grown() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Filter, false);
}

#[test]
fn a_filter_combo_popup_opens_above_after_being_capped_while_open_before() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Filter, true);
}

/// A `FilterCombo` of 200 options; while closed, option 150 was renamed and selected.
fn long_filter_combo_app() -> (App, Entity, FilterComboRefs) {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let combo = app
        .world_mut()
        .spawn((
            FilterCombo::default(),
            Node {
                margin: UiRect::top(px(300)),
                width: px(200),
                ..default()
            },
            Selection::builder()
                .zero_or_one()
                .build_with_items((0..200).map(|n| Item::new(format!("Option {n}")))),
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    let refs = *app.world().get::<FilterComboRefs>(combo).unwrap();

    let item = app
        .world()
        .get::<ItemValues>(combo)
        .unwrap()
        .iter()
        .nth(150)
        .unwrap();
    app.world_mut().get_mut::<Item<String>>(item).unwrap().data = "Renamed".to_string();
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(combo, |selection| selection.set_selection([item]));
        })
        .unwrap();
    (app, combo, refs)
}

#[test]
fn a_long_filter_combo_first_shows_every_option_with_the_selected_one_in_view() {
    let (mut app, combo, refs) = long_filter_combo_app();
    assert!(item_views(&app, refs.list()).is_empty());
    for opening in 0..2 {
        app.world_mut().entity_mut(combo).insert(ComboState::Open);
        let shown = |app: &App| {
            app.world()
                .get::<InheritedVisibility>(refs.popup())
                .unwrap()
                .get()
        };
        let mut frames = 0;
        while !shown(&app) {
            frames += 1;
            assert!(frames <= 3, "the popup never showed");
            app.update();
        }
        let rows = item_views(&app, refs.list());
        assert_eq!(rows.len(), 200, "opening {opening}");
        assert!(app.world().entity(rows[150]).contains::<Selected>());
        assert_eq!(
            app.world().get::<ActiveDescendant>(refs.input()).unwrap().0,
            Some(rows[150])
        );
        assert_eq!(
            app.world().get_resource::<InputFocus>().unwrap().get(),
            Some(refs.input())
        );
        let (list, row) = (edges(&app, refs.list()), edges(&app, rows[150]));
        let popup = edges(&app, refs.popup());
        assert!(
            popup.0 >= 9.0 && popup.1 <= DEFAULT_WINDOW_SIZE.1 as f32 - 9.0,
            "in the window: {popup:?}"
        );
        assert!(
            row.0 >= list.0 && row.1 <= list.1,
            "in view: {row:?} {list:?}"
        );
        settle(&mut app);
        assert_eq!(edges(&app, refs.popup()), popup, "it moved after showing");
        assert_eq!(edges(&app, rows[150]), row, "it scrolled after showing");

        app.world_mut().entity_mut(combo).insert(ComboState::Closed);
        settle(&mut app);
        assert!(item_views(&app, refs.list()).is_empty());
    }
}

#[test]
fn a_character_typed_right_after_opening_a_long_filter_combo_filters_it() {
    // The key arrives in the frame of the opening, and in each of the two after it.
    for frames_before_key in 0..3 {
        let (mut app, combo, refs) = long_filter_combo_app();
        app.world_mut().entity_mut(combo).insert(ComboState::Open);
        for _ in 0..frames_before_key {
            app.update();
        }
        let window = app
            .world_mut()
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(app.world())
            .unwrap();
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyR,
            logical_key: Key::Character("r".into()),
            state: ButtonState::Pressed,
            text: Some("r".into()),
            repeat: false,
            window,
        });
        settle(&mut app);
        let rows = item_views(&app, refs.list());
        let shown: Vec<Entity> = rows
            .iter()
            .copied()
            .filter(|&row| app.world().get::<Node>(row).unwrap().display != Display::None)
            .collect();
        assert_eq!(shown, [rows[150]], "{frames_before_key}");
        assert_eq!(
            app.world().get::<ActiveDescendant>(refs.input()).unwrap().0,
            Some(rows[150])
        );
    }
}

#[test]
fn arrow_up_right_after_opening_a_long_filter_combo_does_not_scroll_it() {
    // The popup is placed in the first frame; the key arrives in one of the two after it.
    for frames_before_key in 1..3 {
        let (mut app, combo, refs) = long_filter_combo_app();
        app.world_mut().entity_mut(combo).insert(ComboState::Open);
        for _ in 0..frames_before_key {
            app.update();
        }
        let rows = item_views(&app, refs.list());
        let scrolled = app.world().get::<ScrollPosition>(refs.list()).unwrap().0.y;
        assert!(scrolled > 0.0, "{frames_before_key}");
        press(&mut app, KeyCode::ArrowUp, false);
        assert_eq!(
            app.world().get::<ActiveDescendant>(refs.input()).unwrap().0,
            Some(rows[149])
        );
        assert_eq!(
            app.world().get::<ScrollPosition>(refs.list()).unwrap().0.y,
            scrolled,
            "{frames_before_key}"
        );
    }
}

/// The index of the active option among the shown rows, which must be inside the list's view.
fn active_in_view(app: &App, refs: FilterComboRefs) -> usize {
    let active = app
        .world()
        .get::<ActiveDescendant>(refs.input())
        .unwrap()
        .0
        .unwrap();
    let (list, row) = (edges(app, refs.list()), edges(app, active));
    // A popup's largest scroll position leaves out its 1 px border.
    assert!(
        row.0 >= list.0 - 0.5 && row.1 <= list.1 + 1.5,
        "in view: {row:?} {list:?}"
    );
    item_views(app, refs.list())
        .into_iter()
        .filter(|&view| app.world().get::<Node>(view).unwrap().display != Display::None)
        .position(|view| view == active)
        .unwrap()
}

/// Presses a key, or repeats a held one, and lets the list scroll.
fn press(app: &mut App, key: KeyCode, repeat: bool) {
    send_key(app, key, ButtonState::Pressed, repeat);
    settle(app);
}

#[test]
#[expect(clippy::cast_sign_loss, reason = "both lengths are positive")]
fn page_keys_move_the_active_option_of_a_filter_combo_by_the_rows_in_view() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let combo = app
        .world_mut()
        .spawn((
            FilterCombo::default(),
            Selection::builder()
                .zero_or_one()
                .build_with_items((0..100).map(|n| Item::new(format!("Row {n:02}")))),
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    let refs = *app.world().get::<FilterComboRefs>(combo).unwrap();
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    settle(&mut app);
    assert_eq!(active_in_view(&app, refs), 0);

    let rows = item_views(&app, refs.list());
    let pitch = edges(&app, rows[1]).0 - edges(&app, rows[0]).0;
    let list = app.world().get::<ComputedNode>(refs.list()).unwrap();
    let page = (list.size().y / pitch).floor() as usize;
    assert!(page > 1 && page < 50, "{page}");

    press(&mut app, KeyCode::PageDown, false);
    assert_eq!(active_in_view(&app, refs), page);
    press(&mut app, KeyCode::PageDown, true);
    assert_eq!(active_in_view(&app, refs), 2 * page);
    for _ in 0..100 / page {
        press(&mut app, KeyCode::PageDown, true);
    }
    assert_eq!(active_in_view(&app, refs), 99);
    press(&mut app, KeyCode::PageUp, false);
    assert_eq!(active_in_view(&app, refs), 99 - page);
    for _ in 0..100 / page {
        press(&mut app, KeyCode::PageUp, true);
    }
    assert_eq!(active_in_view(&app, refs), 0);

    // The query leaves the 19 rows with a 1, and a page counts only those.
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .unwrap();
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Digit1,
        logical_key: Key::Character("1".into()),
        state: ButtonState::Pressed,
        text: Some("1".into()),
        repeat: false,
        window,
    });
    settle(&mut app);
    let first = active_in_view(&app, refs);
    press(&mut app, KeyCode::PageDown, false);
    assert_eq!(active_in_view(&app, refs), (first + page).min(18));
    for _ in 0..19 {
        press(&mut app, KeyCode::PageDown, false);
    }
    assert_eq!(active_in_view(&app, refs), 18);
}
