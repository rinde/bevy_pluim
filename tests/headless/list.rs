//! `list` tests.

use crate::helpers::{
    CreatedViews, Drawn, NodeWrites, RowButton, RowText, accessible_label,
    assert_views_follow_item_order, background, children_of, click_and_release, click_row,
    click_with, despawns_the_source_of_a_widget, headless_app, hold_key_on, hover,
    hover_and_toggle_theme, item_label, item_views, items_of, label_of, mislabel, move_hover,
    node_writes, pointer_action, pointer_location, pointer_over_or_out,
    points_a_live_selection_at_items_that_are_gone, press, press_key_on, press_with, real_input,
    record_node_writes, release_with, rename, reset_accessibility_node, row_text, selected_colors,
    selected_items, selection_labels, settle, settle_frames, slide_off, slide_on, spawn_drawn,
    spawn_item_source, spawn_palette, spawn_row, tap_beside, toggle_theme, views_of_list,
    wheel_app,
};
use bevy::a11y::AccessibilityNode;
use bevy::ecs::system::RunSystemOnce;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerCancel, PointerDragEnd};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed, Selected};
use bevy::ui_widgets::{ActiveDescendant, ListBox, ListBoxMultiSelect, ListItem, ValueChange};
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::UiRoot;
use bevy_pluim::checkbox::Checkbox;
use bevy_pluim::color_palette::ColorPalette;
use bevy_pluim::combo::Combo;
use bevy_pluim::filter_combo::FilterCombo;
use bevy_pluim::list::{
    CornerStyle, ItemHeader, ItemNote, ItemView, ItemViewCreator, List, ListLayout, NoDefaultItems,
};
use bevy_pluim::select::{
    Item, ItemOf, ItemValues, ItemsRef, Selection, SelectionBuilder, SelectionBuilderWithValue,
    SelectionParam, SelectionValue,
};
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS, Theme, ThemeMode};

fn spawn_list(
    app: &mut App,
    selection: SelectionBuilderWithValue,
    labels: &[&str],
) -> (Entity, Vec<Entity>, Entity) {
    let root = app.world_mut().spawn(Node::default()).id();
    let items: Vec<_> = labels.iter().map(|label| Item::new(*label)).collect();
    let selection_ref = app
        .world_mut()
        .spawn(selection.build_with_items(items))
        .id();
    let list = spawn_list_on(app, root, selection_ref);
    let views = item_views(app, list);
    (list, views, selection_ref)
}

fn spawn_list_on(app: &mut App, root: Entity, selection_ref: Entity) -> Entity {
    let list = app
        .world_mut()
        .spawn((List, Selection::reference(selection_ref), ChildOf(root)))
        .id();
    app.update();
    app.update();
    list
}

#[test]
fn a_default_list_row_is_a_view_and_a_label_with_no_observer_entity_and_still_follows_the_pointer()
{
    let mut app = headless_app();
    let (_list, views, _selection) =
        spawn_list(&mut app, Selection::builder().zero_or_one(), &["a", "b"]);
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    for view in &views {
        let entity = app.world().entity(*view);
        assert!(
            entity.get::<bevy::ecs::observer::ObservedBy>().is_none(),
            "a default row has no observer entity of its own (#766)"
        );
        assert_eq!(
            entity.get::<Children>().map(RelationshipTarget::len),
            Some(1)
        );
    }
    let view = *views.first().unwrap();
    pointer_over_or_out(&mut app, view, true);
    assert_eq!(background(&app, view), colors.hovered_item);
    pointer_over_or_out(&mut app, view, false);
    assert_ne!(background(&app, view), colors.hovered_item);
}

#[test]
fn a_list_grid_with_zero_columns_does_not_panic_and_acts_as_one_column() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let list = app
        .world_mut()
        .spawn((
            List,
            ListLayout::VerticalGrid { columns: 0 },
            Selection::builder()
                .one()
                .build_with_items(["a", "b", "c"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    let palette = app
        .world_mut()
        .spawn((
            ColorPalette,
            ListLayout::VerticalGrid { columns: 0 },
            Selection::builder().one().build_with_items(
                [Color::WHITE, Color::BLACK, Color::NONE].map(|data| Item { data }),
            ),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(ThemeMode::Dark);
    app.update();
    app.update();
    for widget in [list, palette] {
        assert_eq!(item_views(&app, widget).len(), 3);
        let node = app.world().entity(widget).get::<Node>().unwrap();
        assert_eq!(node.grid_template_columns.len(), 1, "one column track");
    }
}

#[test]
fn a_list_keeps_the_node_fields_the_app_gave_it() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let list = app
        .world_mut()
        .spawn((
            List,
            Node {
                width: Val::Px(120.0),
                margin: UiRect::all(Val::Px(7.0)),
                ..default()
            },
            Selection::builder()
                .one()
                .build_with_items(["a", "b"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    app.world_mut().entity_mut(list).insert(List);
    app.update();
    app.update();
    let node = app.world().entity(list).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Px(120.0));
    assert_eq!(node.margin, UiRect::all(Val::Px(7.0)));
    assert_eq!(
        node.display,
        Display::Flex,
        "a one-column list is a flex column"
    );
    assert_eq!(node.flex_direction, FlexDirection::Column);
    assert_eq!(node.position_type, PositionType::Relative);
}

#[test]
fn changing_the_layout_of_a_live_list_updates_its_grid() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let list = app
        .world_mut()
        .spawn((
            List,
            Node {
                width: Val::Px(120.0),
                ..default()
            },
            Selection::builder()
                .one()
                .build_with_items(["a", "b", "c"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    let reference = app
        .world_mut()
        .spawn((
            List,
            ListLayout::VerticalGrid { columns: 3 },
            Selection::builder()
                .one()
                .build_with_items(["a", "b", "c"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    app.world_mut()
        .entity_mut(list)
        .insert(ListLayout::VerticalGrid { columns: 3 });
    app.update();
    app.update();
    let node = app.world().entity(list).get::<Node>().unwrap();
    let expected = app.world().entity(reference).get::<Node>().unwrap();
    assert_eq!(node.grid_auto_flow, expected.grid_auto_flow);
    assert_eq!(node.grid_template_columns, expected.grid_template_columns);
    assert_eq!(node.grid_template_columns.len(), 1);
    assert_eq!(node.display, Display::Grid, "several columns need the grid");
    assert_eq!(node.width, Val::Px(120.0), "the app's width survives");

    app.world_mut()
        .entity_mut(list)
        .insert(ListLayout::Horizontal);
    app.update();
    let node = app.world().entity(list).get::<Node>().unwrap();
    assert_eq!(node.grid_auto_flow, GridAutoFlow::ColumnDense);
    assert!(node.grid_template_columns.is_empty());
    assert_eq!(
        node.display,
        Display::Flex,
        "one row is a flex row, not a grid (#766)"
    );
    assert_eq!(node.flex_direction, FlexDirection::Row);

    app.world_mut()
        .entity_mut(list)
        .insert(ListLayout::Vertical);
    app.update();
    let node = app.world().entity(list).get::<Node>().unwrap();
    assert_eq!(
        node.display,
        Display::Flex,
        "back to one column is a flex column"
    );
    assert_eq!(node.flex_direction, FlexDirection::Column);
}

/// The radii of each row of `list`: top left, top right, bottom right, bottom left.
fn row_radii(app: &App, list: Entity) -> Vec<BorderRadius> {
    item_views(app, list)
        .into_iter()
        .map(|view| app.world().get::<Node>(view).unwrap().border_radius)
        .collect()
}

#[test]
fn inserting_a_layout_or_corner_style_restyles_a_live_list_and_its_rows() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let list = app
        .world_mut()
        .spawn((
            List,
            Selection::builder()
                .one()
                .build_with_items(["a", "b", "c"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    let (radius, padding) = {
        let theme = app.world().get_resource::<Theme>().unwrap();
        (theme.control_radius, theme.item_padding)
    };
    let zero = Val::ZERO;

    app.world_mut()
        .entity_mut(list)
        .insert(ListLayout::Horizontal);
    app.update();
    assert_eq!(
        row_radii(&app, list),
        [
            BorderRadius::new(radius, zero, zero, radius),
            BorderRadius::new(zero, zero, zero, zero),
            BorderRadius::new(zero, radius, radius, zero),
        ]
    );

    app.world_mut()
        .entity_mut(list)
        .insert(CornerStyle::Separated);
    app.update();
    assert_eq!(row_radii(&app, list), [BorderRadius::all(radius); 3]);
    let row = item_views(&app, list)[0];
    assert_ne!(app.world().get::<Node>(row).unwrap().padding, padding);
    let node = app.world().get::<Node>(list).unwrap();
    assert_eq!(node.padding, UiRect::all(Val::Px(6.0)));
    assert_eq!(node.column_gap, Val::Px(2.0));
    assert_eq!(node.border_radius, BorderRadius::all(zero));

    app.world_mut().entity_mut(list).insert(CornerStyle::None);
    app.update();
    assert_eq!(row_radii(&app, list), [BorderRadius::ZERO; 3]);
    assert_eq!(app.world().get::<Node>(row).unwrap().padding, padding);
    let node = app.world().get::<Node>(list).unwrap();
    assert_eq!(node.padding, UiRect::ZERO);
    assert_eq!((node.row_gap, node.column_gap), (zero, zero));
}

#[test]
fn leaving_the_separated_style_keeps_the_spacing_the_app_set() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let own = UiRect::all(Val::Px(17.0));
    let list = app
        .world_mut()
        .spawn((
            List,
            Node {
                padding: own,
                row_gap: Val::Px(9.0),
                ..default()
            },
            Selection::builder()
                .one()
                .build_with_items(["a", "b"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    app.update();
    for style in [CornerStyle::Separated, CornerStyle::FollowLayout] {
        app.world_mut().entity_mut(list).insert(style);
        app.update();
    }
    let node = app.world().get::<Node>(list).unwrap();
    assert_eq!((node.padding, node.row_gap), (own, Val::Px(9.0)));

    // Set while separated: it is the app's, and stays.
    app.world_mut()
        .entity_mut(list)
        .insert(CornerStyle::Separated);
    app.update();
    app.world_mut().get_mut::<Node>(list).unwrap().row_gap = Val::Px(30.0);
    app.world_mut()
        .entity_mut(list)
        .insert(CornerStyle::FollowLayout);
    app.update();
    let node = app.world().get::<Node>(list).unwrap();
    assert_eq!((node.padding, node.row_gap), (own, Val::Px(30.0)));
}

fn selected_labels(app: &App, list: Entity) -> Vec<String> {
    item_views(app, list)
        .into_iter()
        .filter(|view| app.world().entity(*view).contains::<Selected>())
        .map(|view| {
            let item_ref = app.world().entity(view).get::<ItemView>().unwrap().item();
            item_label(app, item_ref)
        })
        .collect()
}

fn list_box_picks(app: &mut App, list: Entity, row: Entity) {
    app.world_mut().trigger(ValueChange::<Entity> {
        source: list,
        value: row,
        is_final: true,
    });
    app.update();
}

#[test]
fn a_list_is_a_list_box_and_its_items_are_list_items() {
    let mut app = headless_app();
    let (list, views, _) = spawn_list(&mut app, Selection::builder().one(), &["a", "b"]);

    assert!(app.world().entity(list).contains::<ListBox>());
    assert_eq!(views.len(), 2);
    for view in views {
        assert!(app.world().entity(view).contains::<ListItem>());
    }
}

#[test]
fn the_items_of_the_selection_are_selected_and_the_others_are_not() {
    let mut app = headless_app();
    let (list, views, selection_ref) =
        spawn_list(&mut app, Selection::builder().one(), &["a", "b", "c"]);
    assert_eq!(selected_labels(&app, list), ["a"]);

    let c = app
        .world()
        .entity(views[2])
        .get::<ItemView>()
        .unwrap()
        .item();
    app.world_mut()
        .entity_mut(selection_ref)
        .insert(Selection::Value(SelectionValue::One(c)));
    app.update();

    assert_eq!(selected_labels(&app, list), ["c"]);
}

#[test]
fn lists_sharing_a_selection_all_show_it_as_selected() {
    let mut app = headless_app();
    let (first, _, selection_ref) =
        spawn_list(&mut app, Selection::builder().zero_or_more(), &["a", "b"]);
    let root = app.world_mut().spawn(Node::default()).id();
    let second = spawn_list_on(&mut app, root, selection_ref);
    assert!(selected_labels(&app, second).is_empty());

    let views = item_views(&app, first);
    list_box_picks(&mut app, first, views[1]);

    assert_eq!(selected_labels(&app, first), ["b"]);
    assert_eq!(selected_labels(&app, second), ["b"]);
}

#[test]
fn a_list_box_multi_select_is_on_a_list_over_a_selection_of_many() {
    let mut app = headless_app();
    for (selection, multiple) in [
        (Selection::builder().one(), false),
        (Selection::builder().zero_or_one(), false),
        (Selection::builder().one_or_more(), true),
        (Selection::builder().zero_or_more(), true),
    ] {
        let (list, _, _) = spawn_list(&mut app, selection, &["a", "b"]);

        assert_eq!(
            app.world().entity(list).contains::<ListBoxMultiSelect>(),
            multiple
        );
    }
}

#[test]
fn clicking_an_item_selects_it_and_replaces_the_selection_of_a_one_list() {
    let mut app = headless_app();
    let (list, views, selection_ref) =
        spawn_list(&mut app, Selection::builder().one(), &["a", "b"]);

    click_row(&mut app, views[1]);

    assert_eq!(selection_labels(&app, selection_ref), ["b"]);
    assert_eq!(selected_labels(&app, list), ["b"]);

    click_row(&mut app, views[1]);

    assert_eq!(selection_labels(&app, selection_ref), ["b"]);
    assert_eq!(selected_labels(&app, list), ["b"]);
}

#[test]
fn clicking_the_selected_item_of_a_zero_or_one_list_deselects_it() {
    let mut app = headless_app();
    let (list, views, selection_ref) =
        spawn_list(&mut app, Selection::builder().zero_or_one(), &["a", "b"]);

    click_row(&mut app, views[0]);
    assert_eq!(selected_labels(&app, list), ["a"]);

    click_row(&mut app, views[1]);
    assert_eq!(selected_labels(&app, list), ["b"]);

    click_row(&mut app, views[1]);

    assert!(selection_labels(&app, selection_ref).is_empty());
    assert!(selected_labels(&app, list).is_empty());
}

#[test]
fn clicking_a_selected_item_that_is_not_the_first_deselects_it() {
    // The `ListBox` sends a change for every selected row but the first one, and
    // the release of the same click deselects it: the click must not undo itself.
    let mut app = headless_app();
    let (list, views, selection_ref) = spawn_list(
        &mut app,
        Selection::builder().zero_or_more(),
        &["a", "b", "c"],
    );
    for view in &views[..2] {
        click_row(&mut app, *view);
    }
    assert_eq!(selected_labels(&app, list), ["a", "b"]);

    click_row(&mut app, views[1]);

    assert_eq!(selection_labels(&app, selection_ref), ["a"]);
    assert_eq!(selected_labels(&app, list), ["a"]);
}

#[test]
fn the_last_selected_item_of_a_one_or_more_list_stays_selected() {
    let mut app = headless_app();
    let (list, views, selection_ref) =
        spawn_list(&mut app, Selection::builder().one_or_more(), &["a", "b"]);
    assert_eq!(selected_labels(&app, list), ["a"]);

    click_row(&mut app, views[0]);

    assert_eq!(selection_labels(&app, selection_ref), ["a"]);
    assert_eq!(selected_labels(&app, list), ["a"]);

    click_row(&mut app, views[1]);
    click_row(&mut app, views[0]);

    assert_eq!(selection_labels(&app, selection_ref), ["b"]);
    assert_eq!(selected_labels(&app, list), ["b"]);
}

#[test]
fn what_the_list_box_picks_is_selected_as_far_as_the_selection_allows() {
    let mut app = headless_app();
    let (list, views, selection_ref) =
        spawn_list(&mut app, Selection::builder().one_or_more(), &["a", "b"]);

    list_box_picks(&mut app, list, views[1]);

    assert_eq!(selection_labels(&app, selection_ref), ["a", "b"]);
    assert_eq!(selected_labels(&app, list), ["a", "b"]);

    let stranger = app.world_mut().spawn_empty().id();
    list_box_picks(&mut app, list, stranger);

    assert_eq!(selection_labels(&app, selection_ref), ["a", "b"]);
}

#[test]
fn a_view_for_a_new_item_starts_unselected_unless_the_item_is_in_the_selection() {
    let mut app = headless_app();
    let (list, _, selection_ref) =
        spawn_list(&mut app, Selection::builder().zero_or_more(), &["a"]);
    assert_eq!(item_views(&app, list).len(), 1);

    app.world_mut()
        .spawn((Item::new("b"), ItemOf(selection_ref)));
    app.update();
    app.update();

    assert_eq!(item_views(&app, list).len(), 2);
    assert!(selected_labels(&app, list).is_empty());

    let item_c = app
        .world_mut()
        .spawn((Item::new("c"), ItemOf(selection_ref)))
        .id();
    app.world_mut()
        .entity_mut(selection_ref)
        .insert(Selection::Value(SelectionValue::ZeroOrMore(
            smallvec::smallvec![item_c],
        )));
    app.update();
    app.update();

    assert_eq!(item_views(&app, list).len(), 3);
    assert_eq!(selected_labels(&app, list), ["c"]);
}

#[test]
fn changing_the_theme_under_a_hovered_list_item_keeps_it_hovered() {
    let mut app = headless_app();
    let (_list, views, _selection) =
        spawn_list(&mut app, Selection::builder().zero_or_one(), &["a", "b"]);

    hover_and_toggle_theme(&mut app, views[1]);

    let dark = DEFAULT_DARK_THEME_COLORS;
    assert_eq!(background(&app, views[1]), dark.hovered_item);
    assert_eq!(background(&app, views[0]), dark.background_primary);
}

#[test]
fn changing_the_theme_under_a_hovered_selected_list_item_keeps_it_selected_and_hovered() {
    let mut app = headless_app();
    let (list, views, _selection) = spawn_list(&mut app, Selection::builder().one(), &["a", "b"]);
    assert_eq!(selected_labels(&app, list), ["a"], "the first is selected");

    hover_and_toggle_theme(&mut app, views[0]);

    let dark = DEFAULT_DARK_THEME_COLORS;
    assert_eq!(background(&app, views[0]), dark.selected_hovered_item);

    app.world_mut().entity_mut(views[0]).insert(Hovered(false));
    toggle_theme(&mut app);
    app.world_mut().run_schedule(Update);
    assert_eq!(
        background(&app, views[0]),
        DEFAULT_LIGHT_THEME_COLORS.selected_item,
        "the pointer left, so it is only selected"
    );
}

fn spawn_custom_list(app: &mut App, selection: SelectionBuilderWithValue) -> (Entity, Entity) {
    app.init_resource::<CreatedViews>();
    let create = app.world_mut().register_system(spawn_row);
    let root = app.world_mut().spawn(Node::default()).id();
    let selection_ref = app
        .world_mut()
        .spawn(selection.build_with_items([Item::new("a"), Item::new("b")]))
        .id();
    let list = app
        .world_mut()
        .spawn((
            List,
            ItemViewCreator::new(create),
            Selection::reference(selection_ref),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    (list, selection_ref)
}

fn nested(app: &App, view: Entity) -> (Entity, Entity) {
    let children = app.world().entity(view).get::<Children>().unwrap();
    let text = children
        .iter()
        .find(|c| app.world().entity(*c).contains::<RowText>())
        .unwrap();
    let button = children
        .iter()
        .find(|c| app.world().entity(*c).contains::<RowButton>())
        .unwrap();
    (text, button)
}

#[test]
fn a_custom_view_creator_runs_once_per_item_and_fills_the_view() {
    let mut app = headless_app();
    let (list, _) = spawn_custom_list(&mut app, Selection::builder().one());

    let views = item_views(&app, list);
    assert_eq!(views.len(), 2);
    let created = app
        .world()
        .get_resource::<CreatedViews>()
        .unwrap()
        .0
        .clone();
    assert_eq!(created.len(), 2);
    for view in views {
        assert!(created.iter().any(|(_, v)| *v == view));
        assert!(!app.world().entity(view).contains::<Text>());
        nested(&app, view);
    }
    app.update();
    assert_eq!(
        app.world().get_resource::<CreatedViews>().unwrap().0.len(),
        2
    );
}

#[test]
fn adding_and_removing_items_adds_and_removes_custom_views() {
    let mut app = headless_app();
    let (list, selection_ref) = spawn_custom_list(&mut app, Selection::builder().one());

    app.world_mut()
        .spawn((Item::new("c"), ItemOf(selection_ref)));
    app.update();
    app.update();
    assert_eq!(item_views(&app, list).len(), 3);
    assert_eq!(
        app.world().get_resource::<CreatedViews>().unwrap().0.len(),
        3
    );

    let third = item_views(&app, list)[2];
    let item = app.world().entity(third).get::<ItemView>().unwrap().item();
    app.world_mut().entity_mut(item).despawn();
    app.update();
    app.update();
    assert_eq!(item_views(&app, list).len(), 2);
}

#[test]
fn selecting_a_custom_view_restyles_it_like_a_default_one() {
    let mut app = headless_app();
    let (list, _) = spawn_custom_list(&mut app, Selection::builder().one());
    let views = item_views(&app, list);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert!(app.world().entity(views[0]).contains::<Selected>());
    assert_eq!(background(&app, views[0]), colors.selected_item);
    assert_eq!(background(&app, views[1]), colors.background_primary);

    list_box_picks(&mut app, list, views[1]);

    assert!(!app.world().entity(views[0]).contains::<Selected>());
    assert!(app.world().entity(views[1]).contains::<Selected>());
    assert_eq!(background(&app, views[0]), colors.background_primary);
    assert_eq!(background(&app, views[1]), colors.selected_item);
}

#[test]
fn a_press_on_a_nested_button_leaves_the_custom_view_and_the_selection_alone() {
    let mut app = headless_app();
    let (list, selection_ref) = spawn_custom_list(&mut app, Selection::builder().one());
    let views = item_views(&app, list);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    let (_, button) = nested(&app, views[1]);

    press(&mut app, button);
    assert_eq!(background(&app, views[1]), colors.background_primary);
    click_and_release(&mut app, button);

    assert_eq!(selection_labels(&app, selection_ref), ["a"]);
    assert!(!app.world().entity(views[1]).contains::<Selected>());
    assert_eq!(background(&app, views[1]), colors.background_primary);
}

#[test]
fn a_press_on_a_nested_checkbox_leaves_the_custom_view_alone() {
    let mut app = headless_app();
    let (list, _) = spawn_custom_list(&mut app, Selection::builder().one());
    let view = views_of_list(&mut app, list)[1];
    let checkbox = app
        .world_mut()
        .spawn((Checkbox::new("Shown"), ChildOf(view)))
        .id();
    app.update();
    let before = background(&app, view);
    press(&mut app, checkbox);
    assert_eq!(background(&app, view), before);
}

#[test]
fn a_press_on_a_combo_nested_in_a_custom_view_leaves_the_view_alone() {
    let mut app = headless_app();
    let (list, _) = spawn_custom_list(&mut app, Selection::builder().one());
    let views = item_views(&app, list);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    let combos = [
        app.world_mut().spawn((Combo, ChildOf(views[1]))).id(),
        app.world_mut()
            .spawn((FilterCombo::default(), ChildOf(views[1])))
            .id(),
    ];
    app.update();

    for combo in combos {
        press(&mut app, combo);
        assert_eq!(background(&app, views[1]), colors.background_primary);
    }
}

#[test]
fn a_press_on_the_text_of_a_custom_view_presses_the_row() {
    let mut app = headless_app();
    let (list, _) = spawn_custom_list(&mut app, Selection::builder().one());
    let views = item_views(&app, list);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    let (text, _) = nested(&app, views[1]);

    press(&mut app, text);

    assert_eq!(background(&app, views[1]), colors.selected_item);
}

#[test]
fn releasing_on_a_selected_custom_view_in_a_zero_or_one_list_deselects_it() {
    let mut app = headless_app();
    let (list, selection_ref) = spawn_custom_list(&mut app, Selection::builder().zero_or_one());
    let views = item_views(&app, list);
    list_box_picks(&mut app, list, views[1]);
    assert_eq!(selection_labels(&app, selection_ref), ["b"]);
    let (text, _) = nested(&app, views[1]);

    click_row(&mut app, text);

    assert!(selection_labels(&app, selection_ref).is_empty());
}

fn spawn_separated_list(app: &mut App, labels: &[&str]) -> (Entity, Vec<Entity>) {
    let root = app.world_mut().spawn(Node::default()).id();
    let items: Vec<_> = labels.iter().map(|label| Item::new(*label)).collect();
    let selection_ref = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items(items))
        .id();
    let list = app
        .world_mut()
        .spawn((
            List,
            CornerStyle::Separated,
            Selection::reference(selection_ref),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    let views = item_views(app, list);
    (list, views)
}

fn ring(app: &App, view: Entity) -> Color {
    app.world().entity(view).get::<BorderColor>().unwrap().top
}

#[test]
fn a_separated_list_has_no_border_or_background_and_rounds_every_row() {
    let mut app = headless_app();
    let (list, views) = spawn_separated_list(&mut app, &["a", "b", "c"]);
    let radius = app.world().get_resource::<Theme>().unwrap().control_radius;

    let node = app.world().entity(list).get::<Node>().unwrap();
    assert_eq!(node.border, UiRect::ZERO);
    assert_eq!(node.padding, UiRect::all(Val::Px(6.0)));
    assert_eq!(
        (node.row_gap, node.column_gap),
        (Val::Px(2.0), Val::Px(2.0))
    );
    assert_eq!(background(&app, list), Color::NONE);

    assert_eq!(views.len(), 3);
    for view in views {
        let node = app.world().entity(view).get::<Node>().unwrap();
        assert_eq!(node.border_radius, BorderRadius::all(radius));
        assert_eq!(node.padding, UiRect::axes(Val::Px(12.0), Val::Px(10.0)));
    }
}

#[test]
fn the_selected_row_of_a_separated_list_has_a_ring_and_the_strong_hover_background() {
    let mut app = headless_app();
    let (_, views) = spawn_separated_list(&mut app, &["a", "b"]);
    let colors = DEFAULT_LIGHT_THEME_COLORS;

    assert_eq!(ring(&app, views[0]), colors.selection_ring);
    assert_eq!(background(&app, views[0]), colors.hovered_selected_item);
    assert_eq!(ring(&app, views[1]), Color::NONE);
    assert_eq!(background(&app, views[1]), Color::NONE);
}

#[test]
fn selecting_a_row_of_a_separated_list_moves_the_ring_to_it() {
    let mut app = headless_app();
    let (list, views) = spawn_separated_list(&mut app, &["a", "b"]);

    list_box_picks(&mut app, list, views[1]);

    assert_eq!(
        ring(&app, views[1]),
        DEFAULT_LIGHT_THEME_COLORS.selection_ring
    );
    assert_eq!(ring(&app, views[0]), Color::NONE);
    assert_eq!(background(&app, views[0]), Color::NONE);
}

#[test]
fn a_separated_list_follows_a_theme_change() {
    let mut app = headless_app();
    let (_, views) = spawn_separated_list(&mut app, &["a", "b"]);

    toggle_theme(&mut app);
    app.update();

    assert_eq!(
        ring(&app, views[0]),
        DEFAULT_DARK_THEME_COLORS.selection_ring
    );
    assert_eq!(
        background(&app, views[0]),
        DEFAULT_DARK_THEME_COLORS.hovered_selected_item
    );
    assert_eq!(background(&app, views[1]), Color::NONE);
}

#[test]
fn a_list_row_shows_its_items_note_and_follows_changes_to_it() {
    let mut app = headless_app();
    let world = app.world_mut();
    world.spawn((Camera2d, UiRoot));
    let list = world
        .spawn((
            Node::default(),
            List,
            Selection::builder().one().build_with_items([
                (Item::new("Delft"), ItemNote::warning("< unreachable >")),
                (Item::new("Utrecht"), ItemNote::new("")),
            ]),
        ))
        .id();
    for _ in 0..4 {
        app.update();
    }

    let row = |app: &mut App, label: &str| -> Entity {
        let world = app.world_mut();
        let mut views = world.query::<(Entity, &ItemView)>();
        let mut items = Vec::new();
        for (view, item_view) in views.iter(world) {
            items.push((view, item_view.item()));
        }
        items
            .into_iter()
            .find(|(_, item)| {
                world
                    .get::<Item<String>>(*item)
                    .is_some_and(|i| i.data == label)
            })
            .map(|(view, _)| view)
            .unwrap()
    };
    let name = |app: &App, view: Entity| {
        app.world()
            .get::<AccessibilityNode>(view)
            .and_then(|node| node.label().map(str::to_string))
    };
    let texts = |app: &mut App, view: Entity| -> Vec<String> {
        let world = app.world_mut();
        let children: Vec<Entity> = world
            .get::<Children>(view)
            .map_or_default(|c| c.iter().collect());
        children
            .into_iter()
            .filter_map(|c| world.get::<Text>(c).map(|t| t.0.clone()))
            .collect()
    };

    let delft = row(&mut app, "Delft");
    let utrecht = row(&mut app, "Utrecht");
    assert_eq!(texts(&mut app, delft), ["Delft", "< unreachable >"]);
    assert_eq!(name(&app, delft).as_deref(), Some("Delft < unreachable >"));
    assert_eq!(texts(&mut app, utrecht), ["Utrecht"]);
    assert_eq!(name(&app, utrecht).as_deref(), Some("Utrecht"));

    let item_of = |app: &App, view: Entity| app.world().get::<ItemView>(view).unwrap().item();
    let (delft_item, utrecht_item) = (item_of(&app, delft), item_of(&app, utrecht));
    app.world_mut()
        .entity_mut(delft_item)
        .insert(ItemNote::new("closed"));
    app.world_mut()
        .entity_mut(utrecht_item)
        .insert(ItemNote::new("4 km"));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(texts(&mut app, delft), ["Delft", "closed"]);
    assert_eq!(name(&app, delft).as_deref(), Some("Delft closed"));
    assert_eq!(texts(&mut app, utrecht), ["Utrecht", "4 km"]);
    app.world_mut()
        .get_mut::<ItemNote>(utrecht_item)
        .unwrap()
        .text = "5 km".into();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(texts(&mut app, utrecht), ["Utrecht", "5 km"]);
    assert_eq!(name(&app, utrecht).as_deref(), Some("Utrecht 5 km"));
    app.world_mut().entity_mut(delft_item).remove::<ItemNote>();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(texts(&mut app, delft), ["Delft"]);
    assert_eq!(name(&app, delft).as_deref(), Some("Delft"));
    assert!(app.world().get_entity(list).is_ok());
}

#[test]
fn a_note_change_resyncs_only_the_rows_of_its_item_and_a_theme_change_all_of_them() {
    let mut app = headless_app();
    let world = app.world_mut();
    world.spawn((Camera2d, UiRoot));
    let spawn_list = |world: &mut World, label: &str| {
        world
            .spawn((
                Node::default(),
                List,
                Selection::builder()
                    .one()
                    .build_with_items([(Item::new(label.to_string()), ItemNote::new("note"))]),
            ))
            .id()
    };
    let first = spawn_list(world, "First");
    let second = spawn_list(world, "Second");
    let sharing = world
        .spawn((
            Node::default(),
            List,
            Selection::builder().one().build_with_items_ref(first),
        ))
        .id();
    for _ in 0..4 {
        app.update();
    }

    let notes_of = |app: &mut App, list: Entity| -> Vec<Entity> {
        let world = app.world_mut();
        let mut views = world.query::<(Entity, &ItemView)>();
        let views: Vec<Entity> = views
            .iter(world)
            .filter(|(_, view)| view.list() == list)
            .map(|(view, _)| view)
            .collect();
        views
            .into_iter()
            .flat_map(|view| {
                world
                    .get::<Children>(view)
                    .map_or_default(|c| c.iter().collect::<Vec<_>>())
            })
            .filter(|child| {
                world
                    .get::<Text>(*child)
                    .is_some_and(|t| t.0 == "note" || t.0 == "stale")
            })
            .collect()
    };
    let (first_notes, second_notes, shared_notes) = (
        notes_of(&mut app, first),
        notes_of(&mut app, second),
        notes_of(&mut app, sharing),
    );
    assert_eq!(
        (first_notes.len(), second_notes.len(), shared_notes.len()),
        (1, 1, 1)
    );

    for note in [first_notes[0], second_notes[0], shared_notes[0]] {
        app.world_mut().get_mut::<Text>(note).unwrap().0 = "stale".to_string();
    }
    let item_of = |app: &App, list: Entity| {
        let mut views = app.world().try_query::<&ItemView>().unwrap();
        views
            .iter(app.world())
            .find(|view| view.list() == list)
            .unwrap()
            .item()
    };
    let first_item = item_of(&app, first);
    app.world_mut()
        .entity_mut(first_item)
        .insert(ItemNote::warning("changed"));
    for _ in 0..3 {
        app.update();
    }
    let text = |app: &App, note: Entity| app.world().get::<Text>(note).unwrap().0.clone();
    assert_eq!(text(&app, first_notes[0]), "changed");
    assert_eq!(text(&app, shared_notes[0]), "changed", "a shared note");
    assert_eq!(
        text(&app, second_notes[0]),
        "stale",
        "an unrelated list is not looked at"
    );

    app.world_mut()
        .entity_mut(first_item)
        .insert(ItemNote::new(""));
    for _ in 0..3 {
        app.update();
    }
    assert!(notes_of(&mut app, first).is_empty());
    assert!(app.world().get_entity(shared_notes[0]).is_err());
    assert_eq!(text(&app, second_notes[0]), "stale");

    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(ThemeMode::Dark);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(text(&app, second_notes[0]), "note");
}

#[test]
fn a_list_pointed_at_other_items_ignores_changes_to_the_old_ones() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let old = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["a", "b"].map(Item::new)),
        )
        .id();
    let new = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["x", "y", "z"].map(Item::new)),
        )
        .id();
    let list = app
        .world_mut()
        .spawn((List, Selection::reference(old), ChildOf(root)))
        .id();
    app.update();
    app.update();
    assert_eq!(item_views(&app, list).len(), 2);

    app.world_mut()
        .entity_mut(list)
        .insert(Selection::reference(new));
    app.update();
    app.update();
    let labels = |app: &App| {
        item_views(app, list)
            .into_iter()
            .map(|view| item_label(app, app.world().get::<ItemView>(view).unwrap().item()))
            .collect::<Vec<_>>()
    };
    assert_eq!(labels(&app), ["x", "y", "z"]);

    app.world_mut().spawn((Item::new("c"), ItemOf(old)));
    app.update();
    app.update();
    assert_eq!(
        labels(&app),
        ["x", "y", "z"],
        "old items no longer drive the list"
    );

    app.world_mut().spawn((Item::new("w"), ItemOf(new)));
    app.update();
    app.update();
    assert_eq!(labels(&app), ["x", "y", "z", "w"]);

    app.world_mut()
        .entity_mut(list)
        .insert(Selection::reference(old));
    app.update();
    app.update();
    assert_eq!(labels(&app), ["a", "b", "c"]);
}

fn view_labels(app: &App, list: Entity) -> Vec<String> {
    item_views(app, list)
        .into_iter()
        .map(|view| item_label(app, app.world().get::<ItemView>(view).unwrap().item()))
        .collect()
}

#[test]
fn a_list_keeps_its_views_and_their_children_when_items_are_added_and_removed() {
    let mut app = headless_app();
    let (list, items) = spawn_custom_list(&mut app, Selection::builder().one());
    let before = item_views(&app, list);
    assert_eq!(before.len(), 2);
    let app_child = app.world_mut().spawn(Name::new("app child")).id();
    app.world_mut().entity_mut(before[0]).add_child(app_child);
    app.world_mut()
        .get_resource_mut::<CreatedViews>()
        .unwrap()
        .0
        .clear();

    app.world_mut().spawn((Item::new("c"), ItemOf(items)));
    app.update();
    app.update();
    let after = item_views(&app, list);
    assert_eq!(view_labels(&app, list), ["a", "b", "c"]);
    assert_eq!(
        after[..2],
        before[..],
        "existing views are the same entities"
    );
    assert!(app.world().get::<ChildOf>(app_child).is_some());
    let created = &app.world().get_resource::<CreatedViews>().unwrap().0;
    assert_eq!(created.len(), 1, "the creator runs for the new item only");
    assert_eq!(created[0].1, after[2]);

    let b = app.world().get::<ItemView>(after[1]).unwrap().item();
    app.world_mut().entity_mut(b).despawn();
    app.update();
    app.update();
    assert_eq!(view_labels(&app, list), ["a", "c"]);
    assert!(app.world().get_entity(after[1]).is_err());
    assert_eq!(item_views(&app, list), [after[0], after[2]]);
    assert!(app.world().get::<ChildOf>(app_child).is_some());
}

#[test]
fn a_list_despawns_a_second_view_of_the_same_item() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let items = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["a", "b"].map(Item::new)),
        )
        .id();
    let list = app
        .world_mut()
        .spawn((List, Selection::reference(items), ChildOf(root)))
        .id();
    app.update();
    app.update();
    let views = item_views(&app, list);
    let copy = *app.world().get::<ItemView>(views[0]).unwrap();
    let twin = app.world_mut().spawn((copy, ChildOf(list))).id();
    app.world_mut().spawn((Item::new("c"), ItemOf(items)));
    app.update();
    app.update();
    assert!(app.world().get_entity(twin).is_err());
    assert_eq!(view_labels(&app, list), ["a", "b", "c"]);
    assert_eq!(item_views(&app, list)[..2], views[..]);
}

#[test]
fn a_list_of_thousands_of_items_gets_one_view_each_and_marks_the_selected_one() {
    const COUNT: usize = 4_000;
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let items = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items((0..COUNT).map(|i| Item::new(format!("item {i}")))),
        )
        .id();
    let list = app
        .world_mut()
        .spawn((List, Selection::reference(items), ChildOf(root)))
        .id();
    app.update();
    app.update();
    let labels = view_labels(&app, list);
    assert_eq!(labels.len(), COUNT);
    assert_eq!(labels.first().map(String::as_str), Some("item 0"));
    assert_eq!(labels.last().map(String::as_str), Some("item 3999"));
    assert_eq!(selected_labels(&app, list), ["item 0"]);

    let first_views = item_views(&app, list);
    app.world_mut().spawn((Item::new("last"), ItemOf(items)));
    app.update();
    app.update();
    let views = item_views(&app, list);
    assert_eq!(views.len(), COUNT + 1);
    assert_eq!(views[..COUNT], first_views[..]);
    assert_eq!(selected_labels(&app, list), ["item 0"]);
}

#[test]
fn renaming_an_item_updates_the_visible_and_accessible_text_of_every_list_that_shows_it() {
    let mut app = headless_app();
    app.world_mut().spawn((Camera2d, UiRoot));
    let first = app
        .world_mut()
        .spawn((
            Node::default(),
            List,
            Selection::builder()
                .one()
                .build_with_items(["Alpha", "Beta"].map(|s| Item::new(s.to_string()))),
        ))
        .id();
    let sharing = app
        .world_mut()
        .spawn((
            Node::default(),
            List,
            Selection::builder().one().build_with_items_ref(first),
        ))
        .id();
    let other = app
        .world_mut()
        .spawn((
            Node::default(),
            List,
            Selection::builder()
                .one()
                .build_with_items(["Alpha", "Gamma"].map(|s| Item::new(s.to_string()))),
        ))
        .id();
    for _ in 0..4 {
        app.update();
    }
    let before_first = views_of_list(&mut app, first);
    let before_sharing = views_of_list(&mut app, sharing);
    let before_other = views_of_list(&mut app, other);
    let by_text = |app: &App, views: &[Entity], text: &str| {
        *views
            .iter()
            .find(|view| row_text(app, **view) == text)
            .unwrap()
    };
    let alpha_first = by_text(&app, &before_first, "Alpha");
    let alpha_sharing = by_text(&app, &before_sharing, "Alpha");
    let beta_first = by_text(&app, &before_first, "Beta");
    let alpha_other = by_text(&app, &before_other, "Alpha");
    let item = app.world().get::<ItemView>(alpha_first).unwrap().item();

    rename(&mut app, item, "Alfa");

    for (list, before) in [
        (first, &before_first),
        (sharing, &before_sharing),
        (other, &before_other),
    ] {
        let mut now = views_of_list(&mut app, list);
        let mut was = before.clone();
        now.sort();
        was.sort();
        assert_eq!(now, was, "rows were rebuilt");
    }
    for view in [alpha_first, alpha_sharing] {
        assert_eq!(row_text(&app, view), "Alfa");
        assert_eq!(accessible_label(&app, view).as_deref(), Some("Alfa"));
    }
    assert_eq!(row_text(&app, beta_first), "Beta");
    assert_eq!(row_text(&app, alpha_other), "Alpha");
}

#[test]
fn renaming_an_item_leaves_a_custom_view_alone_while_a_default_row_sharing_it_updates() {
    let mut app = headless_app();
    let (custom, items) = spawn_custom_list(&mut app, Selection::builder().one());
    let default_list = app
        .world_mut()
        .spawn((
            Node::default(),
            List,
            Selection::builder().one().build_with_items_ref(items),
        ))
        .id();
    for _ in 0..4 {
        app.update();
    }
    let custom_views = views_of_list(&mut app, custom);
    let default_views = views_of_list(&mut app, default_list);
    assert_eq!(custom_views.len(), 2);
    assert_eq!(default_views.len(), 2);
    let item = app.world().get::<ItemView>(custom_views[0]).unwrap().item();
    let default_view = *default_views
        .iter()
        .find(|view| app.world().get::<ItemView>(**view).unwrap().item() == item)
        .unwrap();
    let children_before: Vec<Vec<Entity>> = custom_views
        .iter()
        .map(|view| app.world().get::<Children>(*view).unwrap().to_vec())
        .collect();
    // `ItemLabel` is crate-private: copy it from the default row's label onto the creator's
    // text, so that the text is one that `sync_item_label_text` would overwrite were it not for
    // the `CustomView` filter.
    let label_id = app
        .world()
        .components()
        .iter_registered()
        .find(|(_, info)| info.name().to_string().ends_with("ItemLabel"))
        .map(|(id, _)| id)
        .unwrap();
    let default_label = app
        .world()
        .get::<Children>(default_view)
        .unwrap()
        .iter()
        .find(|c| app.world().entity(*c).contains_id(label_id))
        .unwrap();
    for view in &custom_views {
        let (text, _) = nested(&app, *view);
        app.world_mut()
            .entity_mut(default_label)
            .clone_with_opt_in(text, move |builder| {
                builder.allow_by_ids(label_id);
            });
        assert!(app.world().entity(text).contains_id(label_id));
    }
    let created_before = app.world().get_resource::<CreatedViews>().unwrap().0.len();

    rename(&mut app, item, "renamed");

    assert_eq!(row_text(&app, default_view), "renamed");
    for (view, before) in custom_views.iter().zip(&children_before) {
        assert_eq!(
            &app.world().get::<Children>(*view).unwrap().to_vec(),
            before,
            "the creator's children were rebuilt"
        );
        let (text, _) = nested(&app, *view);
        assert_eq!(app.world().get::<Text>(text).unwrap().0, "row");
    }
    assert_eq!(
        app.world().get_resource::<CreatedViews>().unwrap().0.len(),
        created_before,
        "the creator ran again"
    );
}

#[test]
fn a_list_drops_selected_from_its_views_when_cleared_and_gives_a_one_selection_its_first_item() {
    let mut app = headless_app();
    let a = spawn_item_source(&mut app, &["a", "b"]);
    let b = app.world_mut().spawn_empty().id();
    let list = spawn_drawn(&mut app, Drawn::List, a, SelectionBuilder::one);
    let old_views = item_views(&app, list);
    assert_eq!(old_views.len(), 2);
    assert!(app.world().entity(old_views[0]).contains::<Selected>());

    app.world_mut().entity_mut(list).insert(ItemsRef(b));
    settle_frames(&mut app);
    assert!(item_views(&app, list).is_empty());
    assert!(
        old_views
            .iter()
            .all(|view| app.world().get_entity(*view).is_err()),
        "no stale view stays"
    );
    assert!(selection_labels(&app, list).is_empty());

    app.world_mut().spawn((Item::new("x"), ItemOf(b)));
    settle_frames(&mut app);
    let views = item_views(&app, list);
    assert_eq!(views.len(), 1);
    assert!(app.world().entity(views[0]).contains::<Selected>());
    assert_eq!(selection_labels(&app, list), ["x"]);

    let only = app.world().get::<ItemValues>(b).unwrap()[0];
    app.world_mut().entity_mut(only).despawn();
    settle_frames(&mut app);
    assert!(item_views(&app, list).is_empty());
    let mut selected = app.world_mut().query_filtered::<Entity, With<Selected>>();
    assert_eq!(selected.iter(app.world()).count(), 0);
}

#[test]
fn simultaneous_selection_changes_update_only_the_lists_that_follow_them() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let spawn_list = |app: &mut App, items: [&'static str; 2]| {
        app.world_mut()
            .spawn((
                List,
                Selection::builder()
                    .one()
                    .build_with_items(items.map(Item::new)),
                ChildOf(root),
            ))
            .id()
    };
    let a = spawn_list(&mut app, ["a1", "a2"]);
    let b = spawn_list(&mut app, ["b1", "b2"]);
    let c = spawn_list(&mut app, ["c1", "c2"]);
    let source = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["s1", "s2"].map(Item::new)),
        )
        .id();
    let first = app
        .world_mut()
        .spawn((List, Selection::reference(source), ChildOf(root)))
        .id();
    let second = app
        .world_mut()
        .spawn((List, Selection::reference(source), ChildOf(root)))
        .id();
    for _ in 0..3 {
        app.update();
    }

    app.world_mut()
        .run_system_once(
            move |mut selections: SelectionParam, items: Query<(Entity, &Item<String>)>| {
                for (selection, text) in [(a, "a2"), (b, "b2"), (source, "s2")] {
                    let item = items.iter().find(|(_, i)| i.data == text).unwrap().0;
                    selections.update_selection(selection, |s| s.set_selection([item]));
                }
            },
        )
        .unwrap();
    app.update();
    app.update();

    assert_eq!(selected_labels(&app, a), ["a2"]);
    assert_eq!(selected_labels(&app, b), ["b2"]);
    assert_eq!(selected_labels(&app, c), ["c1"]);
    assert_eq!(selected_labels(&app, first), ["s2"]);
    assert_eq!(selected_labels(&app, second), ["s2"]);
}

#[test]
fn a_new_row_leaves_the_node_of_the_rows_that_keep_their_corners_unchanged() {
    let mut app = headless_app();
    app.init_resource::<NodeWrites>();
    app.add_systems(Last, record_node_writes);
    let (list, _, source) = spawn_list(
        &mut app,
        Selection::builder().zero_or_more(),
        &["a", "b", "c"],
    );
    settle(&mut app);
    let rows = item_views(&app, list);

    let writes = node_writes(&mut app, |app| {
        app.world_mut().spawn((Item::new("d"), ItemOf(source)));
        settle(app);
    });

    assert_eq!(item_views(&app, list).len(), 4);
    // The former last row loses its rounded bottom corners.
    let written: Vec<bool> = rows.iter().map(|row| writes.contains(row)).collect();
    assert_eq!(written, [false, false, true]);
}

#[test]
fn a_list_is_cleared_when_the_source_behind_its_selection_is_despawned() {
    despawns_the_source_of_a_widget(
        "list",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let list = app
                .world_mut()
                .spawn((List, Selection::reference(selection), ChildOf(root)))
                .id();
            settle_frames(app);
            list
        },
        ["p", "q", "r"].map(String::from),
        |app, list| item_views(app, list).len(),
    );
}

#[test]
fn a_list_over_items_that_are_gone_shows_nothing_and_recovers() {
    points_a_live_selection_at_items_that_are_gone(
        "list",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let list = app
                .world_mut()
                .spawn((List, Selection::reference(selection), ChildOf(root)))
                .id();
            settle_frames(app);
            list
        },
        ["p", "q", "r", "s"].map(String::from),
        |app, list| item_views(app, list).len(),
    );
}

#[test]
fn a_header_row_of_a_custom_view_list_goes_when_its_item_loses_its_string() {
    let mut app = headless_app();
    app.init_resource::<CreatedViews>();
    let create = app.world_mut().register_system(spawn_row);
    let list = app
        .world_mut()
        .spawn((
            Node::default(),
            List,
            ItemViewCreator::new(create),
            Selection::builder().one().build_with_items([
                (Item::new("h"), ItemHeader(true)),
                (Item::new("x"), ItemHeader(false)),
            ]),
        ))
        .id();
    settle_frames(&mut app);
    let views = children_of(&app, list);
    let items: Vec<Entity> = views
        .iter()
        .map(|view| app.world().get::<ItemView>(*view).unwrap().item())
        .collect();
    let created = |app: &App| app.world().get_resource::<CreatedViews>().unwrap().0.len();
    assert_eq!(created(&app), 1, "the creator does not run for a header");

    for &item in &items {
        app.world_mut().entity_mut(item).remove::<Item<String>>();
    }
    settle_frames(&mut app);
    assert_eq!(children_of(&app, list), [views[1]], "a custom row stays");
    assert_eq!(created(&app), 1);

    app.world_mut().entity_mut(items[0]).insert(Item::new("i"));
    settle_frames(&mut app);
    let rows = children_of(&app, list);
    assert_eq!(rows.len(), 2);
    assert_eq!(row_text(&app, rows[0]), "i");
    assert!(!app.world().entity(rows[0]).contains::<ListItem>());
    assert_eq!(rows[1], views[1]);
    assert_eq!(created(&app), 1);
}

#[test]
fn a_header_item_is_a_heading_row_that_keys_and_clicks_skip_and_that_follows_the_theme() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let list = app
        .world_mut()
        .spawn((
            Node::default(),
            List,
            Selection::builder().one().build_with_items([
                (Item::new("Ordinary"), ItemNote::new("")),
                (Item::new("Symmetrical"), ItemNote::new("")),
                (Item::new("Switch"), ItemNote::new("")),
            ]),
        ))
        .id();
    let world = app.world_mut();
    let header_item = world
        .query::<(Entity, &Item<String>)>()
        .iter(world)
        .find(|(_, item)| item.data == "Symmetrical")
        .map(|(item, _)| item)
        .unwrap();
    world.entity_mut(header_item).insert(ItemHeader(true));
    settle_frames(&mut app);
    let view_of = |app: &mut App, label: &str| -> Entity {
        let world = app.world_mut();
        let mut views = world.query::<(Entity, &ItemView)>();
        let found: Vec<(Entity, Entity)> = views.iter(world).map(|(v, i)| (v, i.item())).collect();
        found
            .into_iter()
            .find(|(_, item)| {
                world
                    .get::<Item<String>>(*item)
                    .is_some_and(|i| i.data == label)
            })
            .map(|(view, _)| view)
            .unwrap()
    };
    let (first, title_row, bottom) = (
        view_of(&mut app, "Ordinary"),
        view_of(&mut app, "Symmetrical"),
        view_of(&mut app, "Switch"),
    );
    assert!(!app.world().entity(title_row).contains::<ListItem>());
    assert!(app.world().entity(first).contains::<ListItem>());
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(title_row)
            .unwrap()
            .label(),
        Some("Symmetrical")
    );

    // The arrow keys walk over the header.
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(list, FocusCause::Navigated);
    settle_frames(&mut app);
    let active = |app: &App| app.world().get::<ActiveDescendant>(list).unwrap().0;
    assert_eq!(active(&app), Some(first));
    press_key_on(&mut app, KeyCode::ArrowDown);
    assert_eq!(active(&app), Some(bottom), "the header is skipped");
    press_key_on(&mut app, KeyCode::ArrowUp);
    assert_eq!(active(&app), Some(first));

    // A click on the header picks nothing.
    let before = selected_items(&app, list);
    click_and_release(&mut app, title_row);
    assert_eq!(selected_items(&app, list), before);
    click_and_release(&mut app, bottom);
    let last_item = app.world().get::<ItemView>(bottom).unwrap().item();
    assert_eq!(selected_items(&app, list), vec![last_item]);

    // The header is no hover or selection colour, and its text follows the theme.
    let label = app.world().get::<Children>(title_row).unwrap()[0];
    for (mode, colors) in [
        (ThemeMode::Light, DEFAULT_LIGHT_THEME_COLORS),
        (ThemeMode::Dark, DEFAULT_DARK_THEME_COLORS),
    ] {
        app.world_mut()
            .get_resource_mut::<Theme>()
            .unwrap()
            .set_mode(mode);
        settle_frames(&mut app);
        assert_eq!(background(&app, title_row), colors.background_primary);
        assert_eq!(
            app.world().get::<TextColor>(label).unwrap().0,
            colors.text_secondary
        );
    }
}

#[test]
fn an_item_header_can_be_attached_through_build_with_items() {
    let mut app = headless_app();
    app.world_mut().spawn((
        List,
        Selection::builder().zero_or_one().build_with_items([
            (Item::new("Ordinary"), ItemHeader(false)),
            (Item::new("Switches"), ItemHeader(true)),
        ]),
    ));
    settle_frames(&mut app);
    let world = app.world_mut();
    let rows = world
        .query_filtered::<(), (With<ItemView>, Without<ListItem>)>()
        .iter(world)
        .count();
    assert_eq!(rows, 1, "only `ItemHeader(true)` makes a heading row");
}

#[test]
fn list_views_follow_the_order_of_their_items() {
    let mut app = headless_app();
    let list = app
        .world_mut()
        .spawn((
            List,
            CornerStyle::FollowLayout,
            Selection::builder()
                .one()
                .build_with_items(["a", "b", "c"].map(Item::new)),
        ))
        .id();
    app.update();
    app.update();
    let new_item = app.world_mut().spawn(Item::new("d")).id();

    assert_views_follow_item_order(&mut app, list, new_item);

    let radius = app.world().get_resource::<Theme>().unwrap().control_radius;
    let views = item_views(&app, list);
    let corners: Vec<_> = views
        .iter()
        .map(|view| app.world().get::<Node>(*view).unwrap().border_radius)
        .collect();
    assert_eq!(
        corners,
        [
            BorderRadius::new(radius, radius, Val::ZERO, Val::ZERO),
            BorderRadius::new(Val::ZERO, Val::ZERO, Val::ZERO, Val::ZERO),
            BorderRadius::new(Val::ZERO, Val::ZERO, Val::ZERO, Val::ZERO),
            BorderRadius::new(Val::ZERO, Val::ZERO, radius, radius),
        ]
    );
}

#[test]
fn a_list_keeps_its_views_when_only_an_items_text_changes() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let list = app
        .world_mut()
        .spawn((
            List,
            Selection::builder()
                .one()
                .build_with_items(["a", "b"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    settle_frames(&mut app);
    let views = children_of(&app, list);
    let item = app.world().get::<ItemValues>(list).unwrap()[0];

    app.world_mut().get_mut::<Item<String>>(item).unwrap().data = "c".into();
    settle_frames(&mut app);

    assert_eq!(children_of(&app, list), views);
}

#[test]
fn only_a_primary_click_or_touch_picks_a_list_row() {
    let mut app = headless_app();
    let (list, views, _) = spawn_list(&mut app, Selection::builder().zero_or_more(), &["a", "b"]);
    // Click the label, as a real pointer does.
    let label = app.world().entity(views[1]).get::<Children>().unwrap()[0];

    for button in [PointerButton::Secondary, PointerButton::Middle] {
        click_with(&mut app, label, button, PointerId::Mouse);
        assert!(
            selected_labels(&app, list).is_empty(),
            "{button:?} picks nothing"
        );
    }
    click_with(&mut app, label, PointerButton::Primary, PointerId::Touch(1));
    assert_eq!(selected_labels(&app, list), ["b"], "a touch picks");
    click_with(&mut app, label, PointerButton::Secondary, PointerId::Mouse);
    assert_eq!(selected_labels(&app, list), ["b"], "no deselect");
    click_with(&mut app, label, PointerButton::Primary, PointerId::Mouse);
    assert!(
        selected_labels(&app, list).is_empty(),
        "a primary click toggles"
    );
}

#[test]
fn a_secondary_or_middle_click_picks_no_custom_row_or_swatch() {
    let mut app = headless_app();
    let (_, selection_ref) = spawn_custom_list(&mut app, Selection::builder().zero_or_more());
    let (palette, swatches, _) = spawn_palette(&mut app, Selection::builder().zero_or_more());
    let view = app
        .world()
        .get_resource::<CreatedViews>()
        .unwrap()
        .0
        .first()
        .unwrap()
        .1;
    let (text, button) = nested(&app, view);

    for pointer_button in [PointerButton::Secondary, PointerButton::Middle] {
        for target in [view, text, button, swatches[0]] {
            click_with(&mut app, target, pointer_button, PointerId::Mouse);
            // Checked after each click: a second pick would toggle the first one back.
            assert!(selection_labels(&app, selection_ref).is_empty());
            assert!(selected_colors(&app, palette).is_empty());
        }
    }
}

#[test]
fn a_secondary_or_middle_press_shows_no_custom_row_or_swatch_pressed() {
    let mut app = headless_app();
    let (list, _) = spawn_custom_list(&mut app, Selection::builder().zero_or_more());
    let (palette, swatches, _) = spawn_palette(&mut app, Selection::builder().zero_or_more());
    let row = item_views(&app, list)[1];
    let (text, _) = nested(&app, row);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    let border = |app: &App| {
        app.world()
            .entity(swatches[0])
            .get::<BorderColor>()
            .copied()
    };
    let resting = border(&app);

    for button in [PointerButton::Secondary, PointerButton::Middle] {
        for target in [row, text, swatches[0]] {
            press_with(&mut app, target, button, PointerId::Mouse);
            assert_eq!(background(&app, row), colors.background_primary);
            assert_eq!(border(&app), resting);
        }
    }

    for target in [text, swatches[0]] {
        press(&mut app, target);
    }
    let pressed = border(&app);
    assert_eq!(background(&app, row), colors.selected_item);
    assert_ne!(pressed, resting);
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        for target in [text, swatches[0]] {
            press_with(&mut app, target, button, PointerId::Mouse);
            assert_eq!(background(&app, row), colors.selected_item, "{button:?}");
            assert_eq!(border(&app), pressed, "{button:?}");
            release_with(&mut app, target, button, PointerId::Mouse);
            assert_eq!(background(&app, row), colors.selected_item, "{button:?}");
            assert_eq!(border(&app), pressed, "{button:?}");
        }
    }
    for target in [text, swatches[0]] {
        click_with(&mut app, target, PointerButton::Primary, PointerId::Mouse);
        release_with(&mut app, target, PointerButton::Primary, PointerId::Mouse);
    }
    assert!(
        app.world().entity(row).contains::<Selected>(),
        "still picks"
    );
    assert!(!selected_colors(&app, palette).is_empty(), "still picks");
}

#[test]
fn another_button_leaves_the_pressed_look_of_a_held_default_row_alone() {
    let mut app = headless_app();
    let (_, views, _) = spawn_list(&mut app, Selection::builder().zero_or_more(), &["a", "b"]);
    let row = views[1];
    let resting = background(&app, row);
    press(&mut app, row);
    let pressed = background(&app, row);
    assert_ne!(pressed, resting);

    for button in [PointerButton::Secondary, PointerButton::Middle] {
        press_with(&mut app, row, button, PointerId::Mouse);
        assert_eq!(background(&app, row), pressed, "press {button:?}");
        release_with(&mut app, row, button, PointerId::Mouse);
        assert_eq!(background(&app, row), pressed, "release {button:?}");
    }
    click_with(&mut app, row, PointerButton::Primary, PointerId::Mouse);
    release_with(&mut app, row, PointerButton::Primary, PointerId::Mouse);
    assert!(
        app.world().entity(row).contains::<Selected>(),
        "still picks"
    );
}

/// The mouse comes onto `target`, a row or swatch or what is in it, or leaves it.
fn mouse_over_or_out(app: &mut App, view: Entity, target: Entity, over: bool) {
    pointer_over_or_out(app, target, over);
    // A custom view takes its hover look from this, which a whole frame here would reset.
    app.world_mut().entity_mut(view).insert(Hovered(over));
    app.world_mut().run_schedule(Update);
}

#[test]
fn a_second_pointer_that_taps_a_held_row_neither_picks_nor_releases_it() {
    let primary = PointerButton::Primary;
    let finger = PointerId::Touch(1);
    let second = PointerId::Touch(2);
    let mut app = wheel_app();
    let (_, views, _) = spawn_list(&mut app, Selection::builder().zero_or_more(), &["a", "b"]);
    let row = views[1];
    real_input(
        &mut app,
        finger,
        row,
        Vec2::ZERO,
        PointerAction::Press(primary),
    );
    let held = background(&app, row);

    tap_beside(&mut app, row, second);

    assert!(app.world().entity(row).contains::<Pressed>());
    assert_eq!(background(&app, row), held);
    assert!(!app.world().entity(row).contains::<Selected>());

    real_input(
        &mut app,
        finger,
        row,
        Vec2::ZERO,
        PointerAction::Release(primary),
    );
    assert!(app.world().entity(row).contains::<Selected>());
}

#[test]
fn a_finger_that_comes_or_goes_leaves_the_hover_tint_of_a_row_under_the_mouse() {
    let primary = PointerButton::Primary;
    let finger = PointerId::Touch(1);
    let mut app = wheel_app();
    let (_, views, _) = spawn_list(&mut app, Selection::builder().zero_or_more(), &["a", "b"]);
    let row = views[1];

    for held in [false, true] {
        let rest = background(&app, row);
        slide_on(&mut app, PointerId::Mouse, row);
        if held {
            let press = PointerAction::Press(primary);
            real_input(&mut app, PointerId::Mouse, row, Vec2::ZERO, press);
        }
        let under_mouse = background(&app, row);
        assert_ne!(under_mouse, rest, "held: {held}");

        slide_on(&mut app, finger, row);
        assert_eq!(background(&app, row), under_mouse, "arrived, held: {held}");
        slide_off(&mut app, finger);
        assert_eq!(background(&app, row), under_mouse, "left, held: {held}");

        if held {
            let release = PointerAction::Release(primary);
            real_input(&mut app, PointerId::Mouse, row, Vec2::ZERO, release);
        }
        hover(&mut app, &[]);
        app.update();
    }
}

/// The background and border of a view, and the border of the square of a swatch.
fn view_look(app: &App, view: Entity) -> (Color, Option<BorderColor>, Option<BorderColor>) {
    let square = app.world().get::<Children>(view).and_then(|c| c.first());
    (
        background(app, view),
        app.world().get::<BorderColor>(view).copied(),
        square.and_then(|&square| app.world().get::<BorderColor>(square).copied()),
    )
}

/// A default row, a custom row and a swatch, each with the node a press on it hits.
fn holdable_views(app: &mut App) -> [(Entity, Entity); 3] {
    let (_, rows, _) = spawn_list(app, Selection::builder().zero_or_more(), &["a", "b"]);
    let (custom, _) = spawn_custom_list(app, Selection::builder().zero_or_more());
    let (_, swatches, _) = spawn_palette(app, Selection::builder().zero_or_more());
    let row = item_views(app, custom)[1];
    let (text, _) = nested(app, row);
    [(rows[1], rows[1]), (row, text), (swatches[0], swatches[0])]
}

#[test]
fn a_mouse_that_arrives_on_a_row_or_swatch_held_by_a_finger_leaves_it_pressed() {
    let mut app = headless_app();
    for (view, target) in holdable_views(&mut app) {
        press(&mut app, target);
        mouse_over_or_out(&mut app, view, target, true);
        let held_under_mouse = view_look(&app, view);
        release_with(&mut app, target, PointerButton::Primary, PointerId::Mouse);
        mouse_over_or_out(&mut app, view, target, false);
        mouse_over_or_out(&mut app, view, target, true);
        let hovered = view_look(&app, view);
        assert_ne!(held_under_mouse, hovered, "{view}");
        mouse_over_or_out(&mut app, view, target, false);

        press_with(
            &mut app,
            target,
            PointerButton::Primary,
            PointerId::Touch(1),
        );
        mouse_over_or_out(&mut app, view, target, true);
        assert_eq!(view_look(&app, view), held_under_mouse, "{view}");

        mouse_over_or_out(&mut app, view, target, false);
        mouse_over_or_out(&mut app, view, target, true);
        assert_eq!(view_look(&app, view), held_under_mouse, "back: {view}");
    }
}

/// Each holdable view, its press target and a view of the same list to pick.
fn holdable_views_with_a_neighbor(app: &mut App) -> [(Entity, Entity, Entity); 3] {
    holdable_views(app).map(|(view, target)| {
        let list = app.world().get::<ItemView>(view).unwrap().list();
        let other = item_views(app, list)
            .into_iter()
            .find(|&other| other != view)
            .unwrap();
        (view, target, other)
    })
}

/// Holds `target` with a finger, runs `change`, and checks that the restyle left `view` as a
/// press paints it.
fn assert_restyle_keeps_the_press(
    app: &mut App,
    view: Entity,
    target: Entity,
    what: &str,
    change: impl FnOnce(&mut App),
) {
    let finger = PointerId::Touch(1);
    press_with(app, target, PointerButton::Primary, finger);
    change(app);
    settle(app);
    let restyled = view_look(app, view);
    press_with(app, target, PointerButton::Primary, finger);
    assert_eq!(restyled, view_look(app, view), "{what}: {view}");

    release_with(app, target, PointerButton::Primary, finger);
    mouse_over_or_out(app, view, target, false);
    assert_ne!(restyled, view_look(app, view), "{what} rest: {view}");
}

#[test]
fn a_theme_change_keeps_the_pressed_look_of_a_held_row_or_swatch() {
    let mut app = headless_app();
    for (view, target) in holdable_views(&mut app) {
        assert_restyle_keeps_the_press(&mut app, view, target, "theme", toggle_theme);
    }
}

#[test]
fn a_selection_change_keeps_the_pressed_look_of_a_held_row_or_swatch() {
    let mut app = headless_app();
    for (view, target, other) in holdable_views_with_a_neighbor(&mut app) {
        assert_restyle_keeps_the_press(&mut app, view, target, "selection", |app| {
            click_row(app, other);
            assert!(app.world().entity(other).contains::<Selected>());
        });
    }
}

#[test]
fn an_item_color_edit_keeps_the_pressed_look_of_a_held_swatch() {
    let mut app = headless_app();
    let (_, swatches, _) = spawn_palette(&mut app, Selection::builder().zero_or_more());
    let swatch = swatches[0];
    let item = app.world().get::<ItemView>(swatch).unwrap().item();
    assert_restyle_keeps_the_press(&mut app, swatch, swatch, "color", |app| {
        app.world_mut().get_mut::<Item<Color>>(item).unwrap().data = Color::WHITE;
    });
}

#[test]
fn disabling_the_list_of_a_held_row_or_swatch_ends_its_pressed_look_for_good() {
    let finger = PointerId::Touch(1);
    let mut app = headless_app();
    for (view, target) in holdable_views(&mut app) {
        let list = app.world().get::<ItemView>(view).unwrap().list();
        let enabled_resting = view_look(&app, view);
        app.world_mut().entity_mut(list).insert(InteractionDisabled);
        settle(&mut app);
        let disabled_resting = view_look(&app, view);
        app.world_mut()
            .entity_mut(list)
            .remove::<InteractionDisabled>();
        settle(&mut app);

        press_with(&mut app, target, PointerButton::Primary, finger);
        app.world_mut().entity_mut(list).insert(InteractionDisabled);
        settle(&mut app);
        assert_eq!(view_look(&app, view), disabled_resting, "{view}");

        release_with(&mut app, target, PointerButton::Primary, finger);
        app.world_mut()
            .entity_mut(list)
            .remove::<InteractionDisabled>();
        settle(&mut app);
        assert!(!app.world().entity(view).contains::<Pressed>(), "{view}");
        assert_eq!(view_look(&app, view), enabled_resting, "{view}");
    }
}

#[test]
fn a_row_or_swatch_is_held_until_a_release_a_cancel_or_the_end_of_a_drag() {
    let finger = PointerId::Touch(1);
    let pointer = || Pointer::new(finger, pointer_location());
    let hit = || HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
    let mut app = headless_app();
    for (view, target) in holdable_views(&mut app) {
        mouse_over_or_out(&mut app, view, target, true);
        let hovered = view_look(&app, view);
        mouse_over_or_out(&mut app, view, target, false);
        for end in ["release", "cancel", "drag end"] {
            press_with(&mut app, target, PointerButton::Primary, finger);
            assert!(app.world().entity(view).contains::<Pressed>(), "{end}");
            match end {
                "release" => release_with(&mut app, target, PointerButton::Primary, finger),
                "cancel" => app.world_mut().trigger(PointerCancel {
                    entity: target,
                    pointer: pointer(),
                    hit: hit(),
                }),
                // The finger lifts off the view, so no release reaches it.
                _ => app.world_mut().trigger(PointerDragEnd {
                    entity: target,
                    pointer: pointer(),
                    button: PointerButton::Primary,
                    distance: Vec2::X * 100.0,
                }),
            }
            app.update();
            assert!(!app.world().entity(view).contains::<Pressed>(), "{end}");
            // A release leaves a swatch as it was until the pointer goes.
            mouse_over_or_out(&mut app, view, target, false);
            mouse_over_or_out(&mut app, view, target, true);
            assert_eq!(view_look(&app, view), hovered, "{end}: {view}");
            mouse_over_or_out(&mut app, view, target, false);
        }
    }
}

#[test]
fn a_custom_row_that_a_finger_slid_off_drops_its_pressed_look_on_the_lift() {
    let finger = PointerId::Touch(1);
    let mut app = headless_app();
    let (list, _) = spawn_custom_list(&mut app, Selection::builder().zero_or_more());
    let row = item_views(&app, list)[1];
    let (text, _) = nested(&app, row);
    let resting = background(&app, row);
    press_with(&mut app, text, PointerButton::Primary, finger);
    assert_ne!(background(&app, row), resting);

    app.world_mut().trigger(PointerDragEnd {
        entity: text,
        pointer: Pointer::new(finger, pointer_location()),
        button: PointerButton::Primary,
        distance: Vec2::X * 100.0,
    });
    app.update();

    assert_eq!(background(&app, row), resting);
}

/// A finger on a custom row of a `wheel_app`, and the node in the row it is on.
fn held_custom_row() -> (App, Entity, Entity, Color) {
    let mut app = wheel_app();
    let (list, _) = spawn_custom_list(&mut app, Selection::builder().zero_or_more());
    let row = item_views(&app, list)[1];
    let (text, _) = nested(&app, row);
    let resting = background(&app, row);
    real_input(
        &mut app,
        PointerId::Touch(1),
        text,
        Vec2::ZERO,
        PointerAction::Press(PointerButton::Primary),
    );
    (app, row, text, resting)
}

#[test]
fn a_mouse_that_leaves_a_custom_row_held_by_a_finger_leaves_it_pressed() {
    let (mut app, row, text, resting) = held_custom_row();
    let held = background(&app, row);
    assert_ne!(held, resting);

    for _ in 0..2 {
        move_hover(&mut app, PointerId::Mouse, &[text]);
        app.update();
        assert_ne!(background(&app, row), held, "hover tint");

        move_hover(&mut app, PointerId::Mouse, &[]);
        app.update();
        assert_eq!(background(&app, row), held);
    }
}

#[test]
fn a_mouse_that_leaves_a_custom_row_that_no_finger_is_still_on_leaves_it_at_rest() {
    for disabled in [false, true] {
        let (mut app, row, text, resting) = held_custom_row();
        move_hover(&mut app, PointerId::Mouse, &[text]);
        app.update();
        if disabled {
            let list = app.world().get::<ItemView>(row).unwrap().list();
            app.world_mut().entity_mut(list).insert(InteractionDisabled);
        } else {
            move_hover(&mut app, PointerId::Touch(1), &[]);
        }
        app.update();

        move_hover(&mut app, PointerId::Mouse, &[]);
        app.update();

        assert_eq!(background(&app, row), resting, "disabled: {disabled}");
    }
}

#[test]
fn a_finger_that_slides_off_a_held_custom_row_leaves_it_at_rest_until_it_returns() {
    for cancel in [false, true] {
        let (mut app, row, text, resting) = held_custom_row();
        let held = background(&app, row);

        move_hover(&mut app, PointerId::Touch(1), &[]);
        app.update();
        assert_eq!(background(&app, row), resting);

        move_hover(&mut app, PointerId::Touch(1), &[text]);
        app.update();
        assert_eq!(background(&app, row), held);

        move_hover(&mut app, PointerId::Touch(1), &[]);
        app.update();
        let end = if cancel {
            PointerAction::Cancel
        } else {
            PointerAction::Release(PointerButton::Primary)
        };
        pointer_action(&mut app, PointerId::Touch(1), Vec2::ZERO, end);
        app.update();
        assert!(!app.world().entity(row).contains::<Pressed>());
        assert_eq!(background(&app, row), resting, "cancel: {cancel}");
    }
}

#[test]
fn a_finger_holding_a_custom_row_keeps_it_pressed_over_its_children_and_not_past_them() {
    let (mut app, row, _, resting) = held_custom_row();
    let held = background(&app, row);
    let (text, button) = nested(&app, row);

    for under in [button, row, text, button] {
        move_hover(&mut app, PointerId::Touch(1), &[under]);
        app.update();
        assert_eq!(background(&app, row), held, "{under}");
    }

    move_hover(&mut app, PointerId::Touch(1), &[]);
    app.update();
    assert_eq!(background(&app, row), resting);
}

#[test]
fn a_finger_that_slides_off_a_custom_row_under_the_mouse_leaves_it_hovered_until_the_mouse_leaves()
{
    let (mut app, row, text, resting) = held_custom_row();
    move_hover(&mut app, PointerId::Mouse, &[text]);
    app.update();
    let hovered_and_held = background(&app, row);

    move_hover(&mut app, PointerId::Touch(1), &[]);
    app.update();
    assert_ne!(background(&app, row), hovered_and_held, "the mouse's hover");
    assert_ne!(background(&app, row), resting, "the mouse's hover");

    move_hover(&mut app, PointerId::Mouse, &[]);
    app.update();
    assert_eq!(background(&app, row), resting);
}

#[test]
fn a_finger_that_slides_off_a_custom_row_after_the_mouse_left_it_leaves_it_at_rest() {
    let (mut app, row, text, resting) = held_custom_row();
    let held = background(&app, row);
    move_hover(&mut app, PointerId::Mouse, &[text]);
    app.update();
    move_hover(&mut app, PointerId::Mouse, &[]);
    app.update();
    assert_eq!(background(&app, row), held);

    move_hover(&mut app, PointerId::Touch(1), &[]);
    app.update();
    assert_eq!(background(&app, row), resting);
}

#[test]
fn a_mouse_that_arrives_on_a_custom_row_whose_holder_slid_off_hovers_it() {
    let (mut app, row, text, resting) = held_custom_row();
    move_hover(&mut app, PointerId::Touch(1), &[]);
    app.update();
    assert_eq!(background(&app, row), resting);

    move_hover(&mut app, PointerId::Mouse, &[text]);
    app.update();
    let arrived = background(&app, row);
    assert_ne!(arrived, resting);
    for _ in 0..2 {
        toggle_theme(&mut app);
        app.update();
    }
    assert_eq!(background(&app, row), arrived);

    move_hover(&mut app, PointerId::Mouse, &[]);
    app.update();
    assert_eq!(background(&app, row), resting);
}

#[test]
fn list_row_labels_follow_the_item_and_note_and_idle_frames_do_not_visit_them() {
    let mut app = headless_app();
    let (_, views, selection) = spawn_list(&mut app, Selection::builder().one(), &["a", "b"]);
    let item = items_of(&app, selection)[1];

    mislabel(&mut app, views[0]);
    app.update();
    assert_eq!(label_of(&app, views[0]), Some("stale"), "idle visit");

    reset_accessibility_node(&mut app, views[0]);
    app.update();
    assert_eq!(label_of(&app, views[0]), Some("a"));

    rename(&mut app, item, "c");
    assert_eq!(label_of(&app, views[1]), Some("c"));
    app.world_mut()
        .entity_mut(item)
        .insert(ItemNote::new("open"));
    app.update();
    assert_eq!(label_of(&app, views[1]), Some("c open"));
    app.world_mut().get_mut::<ItemNote>(item).unwrap().text = "closed".into();
    app.update();
    assert_eq!(label_of(&app, views[1]), Some("c closed"));
    app.world_mut().entity_mut(item).remove::<ItemNote>();
    app.update();
    assert_eq!(label_of(&app, views[1]), Some("c"));
}

#[test]
fn a_disabled_list_or_color_palette_changes_no_selection_until_it_is_enabled_again() {
    for is_palette in [false, true] {
        let mut app = headless_app();
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let (list, views, selection) = if is_palette {
            spawn_palette(&mut app, Selection::builder().zero_or_more())
        } else {
            spawn_list(
                &mut app,
                Selection::builder().zero_or_more(),
                &["a", "b", "c"],
            )
        };
        let items = items_of(&app, selection);
        click_with(&mut app, views[0], PointerButton::Primary, PointerId::Mouse);
        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(list, FocusCause::Navigated);
        app.update();
        app.world_mut().entity_mut(list).insert(InteractionDisabled);
        app.update();

        // The first row is selected, so a click on it would deselect it.
        for view in [views[0], views[1]] {
            for pointer in [PointerId::Mouse, PointerId::Touch(1)] {
                click_with(&mut app, view, PointerButton::Primary, pointer);
                assert_eq!(
                    selected_items(&app, selection),
                    [items[0]],
                    "palette: {is_palette}, {pointer:?}"
                );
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
            assert_eq!(
                selected_items(&app, selection),
                [items[0]],
                "palette: {is_palette}, {key:?}"
            );
        }

        app.world_mut()
            .entity_mut(list)
            .remove::<InteractionDisabled>();
        app.update();
        click_with(&mut app, views[1], PointerButton::Primary, PointerId::Mouse);
        assert_eq!(selected_items(&app, selection), [items[0], items[1]]);
        press_key_on(&mut app, KeyCode::End);
        press_key_on(&mut app, KeyCode::Enter);
        assert_eq!(selected_items(&app, selection), items);
    }
}

/// A focused grid of `columns` over `count` items, and its rows in order.
fn focused_grid(columns: u16, count: usize) -> (App, Entity, Vec<Entity>) {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let list = app
        .world_mut()
        .spawn((
            List,
            ListLayout::VerticalGrid { columns },
            Selection::builder()
                .zero_or_one()
                .build_with_items((0..count).map(|n| Item::new(n.to_string()))),
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(list, FocusCause::Navigated);
    settle(&mut app);
    let rows = item_views(&app, list);
    (app, list, rows)
}

fn active_cell(app: &App, list: Entity, rows: &[Entity]) -> usize {
    let active = app.world().get::<ActiveDescendant>(list).unwrap().0;
    rows.iter().position(|row| Some(*row) == active).unwrap()
}

#[test]
fn up_and_down_move_by_a_row_of_a_grid_and_stop_at_the_first_and_last() {
    for (count, column, bottom) in [(12, 1, 10), (10, 2, 9)] {
        let (mut app, list, rows) = focused_grid(3, count);
        for _ in 0..column {
            press_key_on(&mut app, KeyCode::ArrowRight);
        }
        for expected in [column + 3, column + 6, bottom, bottom] {
            press_key_on(&mut app, KeyCode::ArrowDown);
            assert_eq!(active_cell(&app, list, &rows), expected, "{count} items");
        }
        let column = bottom % 3;
        for expected in [column + 6, column + 3, column, column] {
            press_key_on(&mut app, KeyCode::ArrowUp);
            assert_eq!(active_cell(&app, list, &rows), expected, "{count} items");
        }
    }
}

#[test]
fn a_held_up_or_down_arrow_moves_by_rows_of_a_grid_and_left_and_right_still_wrap() {
    let (mut app, list, rows) = focused_grid(3, 10);
    press_key_on(&mut app, KeyCode::ArrowRight);
    for expected in [4, 7, 9, 9] {
        hold_key_on(&mut app, KeyCode::ArrowDown);
        assert_eq!(active_cell(&app, list, &rows), expected);
    }
    for expected in [6, 3, 0, 0] {
        hold_key_on(&mut app, KeyCode::ArrowUp);
        assert_eq!(active_cell(&app, list, &rows), expected);
    }
    press_key_on(&mut app, KeyCode::ArrowLeft);
    assert_eq!(active_cell(&app, list, &rows), 9);
    hold_key_on(&mut app, KeyCode::ArrowRight);
    assert_eq!(active_cell(&app, list, &rows), 0);
}

#[test]
fn up_and_down_step_through_a_grid_whose_rows_are_not_item_view_children() {
    for (wrapped, item_view) in [(true, true), (false, false), (true, false)] {
        let mut app = headless_app();
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let root = app.world_mut().spawn(Node::default()).id();
        let list = app
            .world_mut()
            .spawn((
                List,
                NoDefaultItems,
                ListLayout::VerticalGrid { columns: 3 },
                Selection::builder()
                    .zero_or_one()
                    .build_with_items((0..6).map(|n| Item::new(n.to_string()))),
                ChildOf(root),
            ))
            .id();
        settle(&mut app);
        let rows: Vec<Entity> = items_of(&app, list)
            .into_iter()
            .map(|item| {
                let parent = if wrapped {
                    app.world_mut().spawn((Node::default(), ChildOf(list))).id()
                } else {
                    list
                };
                let mut row = app.world_mut().spawn((Node::default(), ChildOf(parent)));
                if item_view {
                    row.insert(ItemView::new(item, list));
                } else {
                    row.insert(ListItem);
                }
                row.id()
            })
            .collect();
        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(list, FocusCause::Navigated);
        settle(&mut app);

        let shape = format!("wrapped: {wrapped}, item view: {item_view}");
        press_key_on(&mut app, KeyCode::ArrowDown);
        assert_eq!(active_cell(&app, list, &rows), 1, "{shape}");
        for expected in [2, 3, 4] {
            hold_key_on(&mut app, KeyCode::ArrowDown);
            assert_eq!(active_cell(&app, list, &rows), expected, "{shape}");
        }
        for expected in [3, 2] {
            hold_key_on(&mut app, KeyCode::ArrowUp);
            assert_eq!(active_cell(&app, list, &rows), expected, "{shape}");
        }
    }
}

#[test]
fn a_list_row_goes_when_its_item_loses_its_string_and_comes_back_with_it() {
    let mut app = headless_app();
    let (list, views, source) = spawn_list(&mut app, Selection::builder().one(), &["a", "b"]);
    let item = app.world().get::<ItemValues>(source).unwrap()[0];

    app.world_mut().entity_mut(item).remove::<Item<String>>();
    settle_frames(&mut app);
    assert_eq!(children_of(&app, list), [views[1]]);

    app.world_mut().entity_mut(item).insert(Item::new("c"));
    settle_frames(&mut app);
    let rows = children_of(&app, list);
    assert_eq!(rows.len(), 2);
    assert_eq!(row_text(&app, rows[0]), "c");
    assert!(app.world().entity(rows[0]).contains::<Selected>());
    assert_eq!(rows[1], views[1]);
}
