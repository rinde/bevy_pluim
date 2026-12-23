//! `SelectionPicked` tests.

use crate::helpers::{
    activate, chip_views, click, gallery_groups, headless_app, item_views, items_of, press_key_on,
    segments_of, settle_frames, spawn_chips, spawn_gallery, spawn_tab_bar, spawn_toolbar, tabs_of,
    three_chips, toolbar_buttons,
};
use bevy::ecs::system::RunSystemOnce;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::breadcrumbs::BreadCrumbs;
use bevy_pluim::color_palette::ColorPalette;
use bevy_pluim::color_palette_combo::{ColorPaletteCombo, ColorPaletteDefault};
use bevy_pluim::combo::{Combo, ComboRefs, ComboState};
use bevy_pluim::filter_combo::{FilterCombo, FilterComboRefs};
use bevy_pluim::link::Link;
use bevy_pluim::list::List;
use bevy_pluim::segmented_control::SegmentedControl;
use bevy_pluim::select::{Item, Selection, SelectionBuilder, SelectionParam, SelectionPicked};
use bevy_pluim::toolbar::ToolbarStyle;
use bevy_pluim::virtual_list::{RowHeight, VirtualList, VirtualListRow};

/// Each event, with the selection the observer read while handling it.
#[derive(Resource, Default)]
struct Picks(Vec<(SelectionPicked, Vec<Entity>)>);

fn app() -> App {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.init_resource::<Picks>();
    app.add_observer(
        |picked: On<SelectionPicked>, selections: SelectionParam, mut picks: ResMut<Picks>| {
            let value = selections
                .get(picked.entity)
                .map_or_default(|value| value.iter().collect());
            picks.0.push((*picked, value));
        },
    );
    app
}

fn settle(app: &mut App) {
    settle_frames(app);
    settle_frames(app);
}

/// The one event since the last call, checked against the selection its observer read.
fn picked_once(app: &mut App, entity: Entity, item: Option<Entity>, selected: bool) {
    settle(app);
    let picks = std::mem::take(&mut app.world_mut().get_resource_mut::<Picks>().unwrap().0);
    assert_eq!(picks.len(), 1, "one event per pick: {picks:?}");
    let (event, value) = &picks[0];
    assert_eq!(
        *event,
        SelectionPicked {
            entity,
            item,
            selected
        }
    );
    if let Some(item) = item {
        assert_eq!(value.contains(&item), selected, "read the new selection");
    } else {
        assert!(value.is_empty());
    }
}

fn picked_none(app: &mut App) {
    settle(app);
    let picks = &app.world().get_resource::<Picks>().unwrap().0;
    assert!(picks.is_empty(), "{picks:?}");
}

/// An `update_selection` by the app and the removal of the selected item.
fn app_changes_are_silent(app: &mut App, widget: Entity, items: &[Entity]) {
    let (first, last) = (items[0], items[items.len() - 1]);
    for item in [first, last] {
        app.world_mut()
            .run_system_once(move |mut selections: SelectionParam| {
                selections.update_selection(widget, |s| s.set_selection([item]));
            })
            .unwrap();
        picked_none(app);
    }
    app.world_mut().entity_mut(last).despawn();
    picked_none(app);
}

fn focus(app: &mut App, entity: Entity) {
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(entity, FocusCause::Navigated);
    settle(app);
}

fn spawn_widget(app: &mut App, widget: impl Bundle) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let entity = app.world_mut().spawn((widget, ChildOf(root))).id();
    settle(app);
    entity
}

fn texts() -> [Item<String>; 3] {
    ["a", "b", "c"].map(Item::new)
}

fn one_of_texts() -> impl Bundle {
    Selection::builder().one().build_with_items(texts())
}

#[test]
fn a_list_reports_a_click_and_a_key_pick_but_no_change_by_the_app() {
    let mut app = app();
    let list = spawn_widget(&mut app, (List, one_of_texts()));
    let items = items_of(&app, list);
    let rows = item_views(&app, list);

    click(&mut app, rows[1]);
    picked_once(&mut app, list, Some(items[1]), true);
    click(&mut app, rows[1]);
    picked_none(&mut app);

    focus(&mut app, list);
    press_key_on(&mut app, KeyCode::End);
    picked_none(&mut app);
    press_key_on(&mut app, KeyCode::Enter);
    picked_once(&mut app, list, Some(items[2]), true);
    press_key_on(&mut app, KeyCode::Space);
    picked_none(&mut app);

    app_changes_are_silent(&mut app, list, &items);
}

#[test]
fn a_list_over_a_shared_selection_reports_itself_and_an_item_let_go() {
    let mut app = app();
    let holder = app
        .world_mut()
        .spawn(Selection::builder().zero_or_one().build_with_items(texts()))
        .id();
    let list = spawn_widget(&mut app, (List, Selection::reference(holder)));
    let items = items_of(&app, holder);
    let rows = item_views(&app, list);

    click(&mut app, rows[1]);
    picked_once(&mut app, list, Some(items[1]), true);
    click(&mut app, rows[1]);
    picked_once(&mut app, list, Some(items[1]), false);
}

#[test]
fn a_color_palette_reports_a_click_and_a_key_pick_but_no_change_by_the_app() {
    let mut app = app();
    let colors = [Color::WHITE, Color::BLACK, Color::srgb(1.0, 0.0, 0.0)].map(|data| Item { data });
    let palette = spawn_widget(
        &mut app,
        (
            ColorPalette,
            Selection::builder().one().build_with_items(colors),
        ),
    );
    let items = items_of(&app, palette);
    let swatches = item_views(&app, palette);

    click(&mut app, swatches[1]);
    picked_once(&mut app, palette, Some(items[1]), true);
    click(&mut app, swatches[1]);
    picked_none(&mut app);

    focus(&mut app, palette);
    press_key_on(&mut app, KeyCode::End);
    press_key_on(&mut app, KeyCode::Enter);
    picked_once(&mut app, palette, Some(items[2]), true);

    app_changes_are_silent(&mut app, palette, &items);
}

#[test]
fn a_virtual_list_reports_a_click_and_a_key_pick_but_no_change_by_the_app() {
    let mut app = app();
    let list = spawn_widget(
        &mut app,
        (
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            one_of_texts(),
        ),
    );
    let items = items_of(&app, list);
    let row_of = |app: &mut App, item: Entity| {
        let mut rows = app.world_mut().query::<(Entity, &VirtualListRow)>();
        rows.iter(app.world())
            .find(|(_, row)| row.shown.is_some_and(|shown| shown.item == item))
            .map(|(row, _)| row)
            .unwrap()
    };

    let row = row_of(&mut app, items[1]);
    click(&mut app, row);
    picked_once(&mut app, list, Some(items[1]), true);
    click(&mut app, row);
    picked_none(&mut app);

    focus(&mut app, list);
    press_key_on(&mut app, KeyCode::End);
    press_key_on(&mut app, KeyCode::Enter);
    picked_once(&mut app, list, Some(items[2]), true);
    press_key_on(&mut app, KeyCode::Enter);
    picked_none(&mut app);

    app_changes_are_silent(&mut app, list, &items);
}

fn open(app: &mut App, combo: Entity) {
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    settle(app);
}

#[test]
fn a_combo_reports_itself_for_a_click_and_a_key_pick_in_its_popup() {
    let mut app = app();
    let combo = spawn_widget(&mut app, (Combo, one_of_texts()));
    let items = items_of(&app, combo);
    let list = app.world().get::<ComboRefs>(combo).unwrap().list();

    open(&mut app, combo);
    let rows = item_views(&app, list);
    click(&mut app, rows[1]);
    picked_once(&mut app, combo, Some(items[1]), true);

    open(&mut app, combo);
    let rows = item_views(&app, list);
    click(&mut app, rows[1]);
    picked_none(&mut app);

    open(&mut app, combo);
    press_key_on(&mut app, KeyCode::End);
    press_key_on(&mut app, KeyCode::Enter);
    picked_once(&mut app, combo, Some(items[2]), true);

    app_changes_are_silent(&mut app, combo, &items);
}

#[test]
fn a_filter_combo_reports_itself_for_a_click_and_a_key_pick_in_its_popup() {
    let mut app = app();
    let combo = spawn_widget(&mut app, (FilterCombo::default(), one_of_texts()));
    let items = items_of(&app, combo);
    let list = app.world().get::<FilterComboRefs>(combo).unwrap().list();

    open(&mut app, combo);
    let rows = item_views(&app, list);
    click(&mut app, rows[1]);
    picked_once(&mut app, combo, Some(items[1]), true);

    open(&mut app, combo);
    let rows = item_views(&app, list);
    click(&mut app, rows[1]);
    picked_none(&mut app);

    open(&mut app, combo);
    press_key_on(&mut app, KeyCode::ArrowDown);
    press_key_on(&mut app, KeyCode::Enter);
    picked_once(&mut app, combo, Some(items[2]), true);

    app_changes_are_silent(&mut app, combo, &items);
}

#[test]
fn a_color_palette_combo_reports_itself_for_picks_in_its_popup_and_its_default_entry() {
    let mut app = app();
    let colors = [Color::WHITE, Color::BLACK].map(|data| Item { data });
    let combo = spawn_widget(
        &mut app,
        (
            ColorPaletteCombo,
            ColorPaletteDefault::default(),
            Selection::builder().zero_or_one().build_with_items(colors),
        ),
    );
    let items = items_of(&app, combo);
    let palette = app
        .world()
        .get::<bevy_pluim::color_palette_combo::ColorPaletteComboRefs>(combo)
        .unwrap()
        .palette();
    let entry = app
        .world_mut()
        .query_filtered::<Entity, With<bevy_pluim::color_palette_combo::ColorPaletteDefaultButton>>(
        )
        .single(app.world())
        .unwrap();

    open(&mut app, combo);
    let swatches = item_views(&app, palette);
    click(&mut app, swatches[1]);
    picked_once(&mut app, combo, Some(items[1]), true);

    open(&mut app, combo);
    press_key_on(&mut app, KeyCode::Home);
    press_key_on(&mut app, KeyCode::Enter);
    picked_once(&mut app, combo, Some(items[0]), true);

    open(&mut app, combo);
    activate(&mut app, entry);
    picked_once(&mut app, combo, None, false);
    activate(&mut app, entry);
    picked_none(&mut app);

    app_changes_are_silent(&mut app, combo, &items);
}

#[test]
fn a_segmented_control_reports_a_click_and_an_arrow_key_pick_but_no_change_by_the_app() {
    let mut app = app();
    let control = spawn_widget(&mut app, (SegmentedControl, one_of_texts()));
    let items = items_of(&app, control);
    let segments = segments_of(&app, control);

    click(&mut app, segments[1]);
    picked_once(&mut app, control, Some(items[1]), true);
    activate(&mut app, segments[1]);
    picked_none(&mut app);

    focus(&mut app, segments[1]);
    press_key_on(&mut app, KeyCode::ArrowRight);
    picked_once(&mut app, control, Some(items[2]), true);
    press_key_on(&mut app, KeyCode::Enter);
    picked_none(&mut app);

    app_changes_are_silent(&mut app, control, &items);
}

#[test]
fn a_tab_bar_reports_a_click_and_a_key_pick_but_no_change_by_the_app() {
    let mut app = app();
    let bar = spawn_tab_bar(&mut app, one_of_texts());
    let items = items_of(&app, bar);
    let tabs = tabs_of(&app, bar);

    click(&mut app, tabs[1]);
    picked_once(&mut app, bar, Some(items[1]), true);
    click(&mut app, tabs[1]);
    picked_none(&mut app);

    focus(&mut app, tabs[1]);
    press_key_on(&mut app, KeyCode::ArrowRight);
    press_key_on(&mut app, KeyCode::Enter);
    picked_once(&mut app, bar, Some(items[2]), true);

    app_changes_are_silent(&mut app, bar, &items);
}

#[test]
fn filter_chips_report_a_click_and_a_key_pick_but_no_change_by_the_app() {
    let mut app = app();
    let (_, chips) = spawn_chips(&mut app, three_chips());
    let items = items_of(&app, chips);
    let views = chip_views(&app, chips);

    click(&mut app, views[1]);
    picked_once(&mut app, chips, Some(items[1]), true);
    activate(&mut app, views[1]);
    picked_none(&mut app);

    focus(&mut app, views[1]);
    press_key_on(&mut app, KeyCode::ArrowRight);
    picked_once(&mut app, chips, Some(items[2]), true);
    press_key_on(&mut app, KeyCode::Enter);
    picked_none(&mut app);

    app_changes_are_silent(&mut app, chips, &items);
}

#[test]
fn a_toolbar_reports_a_click_and_a_key_pick_but_no_change_by_the_app() {
    let mut app = app();
    let toolbar = spawn_toolbar(&mut app, ToolbarStyle::Filled, SelectionBuilder.one());
    let items = items_of(&app, toolbar);
    let buttons = toolbar_buttons(&app, toolbar);

    click(&mut app, buttons[1]);
    picked_once(&mut app, toolbar, Some(items[1]), true);
    activate(&mut app, buttons[1]);
    picked_none(&mut app);

    focus(&mut app, buttons[2]);
    press_key_on(&mut app, KeyCode::Enter);
    picked_once(&mut app, toolbar, Some(items[2]), true);

    app_changes_are_silent(&mut app, toolbar, &items);
}

#[test]
fn a_gallery_reports_a_click_and_a_key_pick_but_no_change_by_the_app() {
    let mut app = app();
    let gallery = spawn_gallery(&mut app);
    let items = items_of(&app, gallery);
    let cards: Vec<Entity> = gallery_groups(&app, gallery)
        .into_iter()
        .flat_map(|(_, cards)| cards)
        .collect();

    click(&mut app, cards[1]);
    picked_once(&mut app, gallery, Some(items[1]), true);
    activate(&mut app, cards[1]);
    picked_none(&mut app);

    focus(&mut app, cards[1]);
    press_key_on(&mut app, KeyCode::ArrowRight);
    picked_once(&mut app, gallery, Some(items[2]), true);
    press_key_on(&mut app, KeyCode::Enter);
    picked_none(&mut app);

    app_changes_are_silent(&mut app, gallery, &items);
}

fn link_of(app: &mut App, item: Entity) -> Entity {
    let mut links = app.world_mut().query_filtered::<Entity, With<Link>>();
    let links: Vec<Entity> = links.iter(app.world()).collect();
    let label = app.world().get::<Item<String>>(item).unwrap().data.clone();
    links
        .into_iter()
        .find(|link| {
            app.world()
                .get::<Children>(*link)
                .into_iter()
                .flatten()
                .any(|child| {
                    app.world()
                        .get::<Text>(*child)
                        .is_some_and(|text| text.0 == label)
                })
        })
        .unwrap()
}

#[test]
fn bread_crumbs_report_a_click_and_a_key_pick_but_no_change_by_the_app() {
    let mut app = app();
    let trail = spawn_widget(
        &mut app,
        (
            Node::default(),
            BreadCrumbs,
            Selection::builder().one_or_more().build_with_items(texts()),
        ),
    );
    let items = items_of(&app, trail);
    let fill = |app: &mut App| {
        let all = items.clone();
        app.world_mut()
            .run_system_once(move |mut selections: SelectionParam| {
                selections.update_selection(trail, |s| s.set_selection(all.clone()));
            })
            .unwrap();
        settle(app);
    };

    fill(&mut app);
    picked_none(&mut app);
    let link = link_of(&mut app, items[1]);
    click(&mut app, link);
    picked_once(&mut app, trail, Some(items[1]), true);
    let current = link_of(&mut app, items[1]);
    activate(&mut app, current);
    picked_none(&mut app);

    let first = link_of(&mut app, items[0]);
    focus(&mut app, first);
    press_key_on(&mut app, KeyCode::Enter);
    picked_once(&mut app, trail, Some(items[0]), true);

    fill(&mut app);
    app.world_mut().entity_mut(items[2]).despawn();
    picked_none(&mut app);
}
