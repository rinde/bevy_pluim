//! `setting_row` tests.

use crate::helpers::headless_app;
use bevy::a11y::AccessibilityNode;
use bevy::prelude::*;
use bevy_pluim::label::Label;
use bevy_pluim::setting_row::{SettingRow, SettingRowRefs, SettingRows};
use bevy_pluim::theme::Theme;

#[test]
fn a_setting_row_has_a_title_a_description_and_a_control_slot() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let row = app
        .world_mut()
        .spawn((SettingRow::new("Theme", "Light or dark"), ChildOf(root)))
        .id();
    app.update();
    app.update();

    let refs = *app.world().get::<SettingRowRefs>(row).unwrap();
    let text = |entity| app.world().get::<Text>(entity).unwrap().0.clone();
    assert_eq!(text(refs.title()), "Theme");
    assert_eq!(text(refs.description()), "Light or dark");
    assert!(app.world().get::<Node>(refs.control_slot()).is_some());

    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert_eq!(
        app.world().get::<TextColor>(refs.title()).unwrap().0,
        colors.text_primary
    );
    assert_eq!(
        app.world().get::<TextColor>(refs.description()).unwrap().0,
        colors.text_secondary
    );

    let control = app
        .world_mut()
        .spawn((Label::regular("control"), ChildOf(refs.control_slot())))
        .id();
    app.update();
    assert_eq!(
        app.world().get::<ChildOf>(control).unwrap().parent(),
        refs.control_slot()
    );
}

#[test]
fn a_setting_row_is_a_group_labeled_with_its_title_and_described_by_its_description() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let row = app
        .world_mut()
        .spawn((SettingRow::new("Theme", "Light or dark"), ChildOf(root)))
        .id();
    app.update();
    app.update();

    let node = app.world().get::<AccessibilityNode>(row).unwrap();
    assert_eq!(node.role(), accesskit::Role::Group);
    assert_eq!(node.label(), Some("Theme"));
    assert_eq!(node.description(), Some("Light or dark"));
}

#[test]
fn inserting_a_setting_row_again_changes_its_text_and_keeps_its_control() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let row = app
        .world_mut()
        .spawn((SettingRow::new("A", "first"), ChildOf(root)))
        .id();
    app.update();
    app.update();
    let refs = *app.world().get::<SettingRowRefs>(row).unwrap();
    let control = app
        .world_mut()
        .spawn((Node::default(), ChildOf(refs.control_slot())))
        .id();
    let children_before: Vec<Entity> = app.world().get::<Children>(row).unwrap().to_vec();

    app.world_mut()
        .entity_mut(row)
        .insert(SettingRow::new("B", "second"));
    app.update();
    app.update();

    assert_eq!(app.world().get::<Text>(refs.title()).unwrap().0, "B");
    assert_eq!(
        app.world().get::<Text>(refs.description()).unwrap().0,
        "second"
    );
    let node = app.world().get::<AccessibilityNode>(row).unwrap();
    assert_eq!(node.label(), Some("B"));
    assert_eq!(node.description(), Some("second"));
    assert_eq!(*app.world().get::<SettingRowRefs>(row).unwrap(), refs);
    assert_eq!(
        app.world().get::<Children>(row).unwrap().to_vec(),
        children_before
    );
    assert_eq!(
        app.world().get::<ChildOf>(control).unwrap().parent(),
        refs.control_slot()
    );
}

#[test]
fn of_three_setting_rows_only_the_first_two_show_a_divider() {
    let mut app = headless_app();
    let rows = app.world_mut().spawn(SettingRows).id();
    let spawned: Vec<Entity> = ["A", "B", "C"]
        .into_iter()
        .map(|title| {
            app.world_mut()
                .spawn((SettingRow::new(title, "description"), ChildOf(rows)))
                .id()
        })
        .collect();
    app.update();
    app.update();

    let display = |app: &App, row: Entity| {
        let refs = *app.world().get::<SettingRowRefs>(row).unwrap();
        app.world().get::<Node>(refs.divider()).unwrap().display
    };
    let displays: Vec<Display> = spawned.iter().map(|row| display(&app, *row)).collect();
    assert_eq!(displays, [Display::Flex, Display::Flex, Display::None]);

    let fourth = app
        .world_mut()
        .spawn((SettingRow::new("D", "description"), ChildOf(rows)))
        .id();
    app.update();
    app.update();
    assert_eq!(display(&app, spawned[2]), Display::Flex);
    assert_eq!(display(&app, fourth), Display::None);
}

fn setting_row_divider_displays(app: &App, column: Entity) -> Vec<Display> {
    app.world()
        .get::<Children>(column)
        .map_or_default(|children| {
            children
                .iter()
                .filter_map(|child| app.world().get::<SettingRowRefs>(child).copied())
                .map(|refs| app.world().get::<Node>(refs.divider()).unwrap().display)
                .collect()
        })
}

fn spawn_setting_rows(app: &mut App, titles: &[&str]) -> (Entity, Vec<Entity>) {
    let column = app.world_mut().spawn(SettingRows).id();
    let rows = titles
        .iter()
        .map(|title| {
            app.world_mut()
                .spawn((SettingRow::new(*title, "description"), ChildOf(column)))
                .id()
        })
        .collect();
    app.update();
    app.update();
    (column, rows)
}

#[test]
fn removing_the_last_setting_row_hides_the_divider_of_the_new_last_one() {
    let mut app = headless_app();
    let (column, rows) = spawn_setting_rows(&mut app, &["A", "B", "C"]);
    app.world_mut().entity_mut(rows[2]).despawn();
    app.update();
    assert_eq!(
        setting_row_divider_displays(&app, column),
        [Display::Flex, Display::None]
    );
}

#[test]
fn reordering_setting_rows_moves_the_missing_divider_to_the_new_last_row() {
    let mut app = headless_app();
    let (column, rows) = spawn_setting_rows(&mut app, &["A", "B", "C"]);
    app.world_mut()
        .entity_mut(column)
        .insert_children(0, &[rows[2]]);
    app.update();
    assert_eq!(
        setting_row_divider_displays(&app, column),
        [Display::Flex, Display::Flex, Display::None]
    );
    let last = *app.world().get::<Children>(column).unwrap().last().unwrap();
    assert_eq!(last, rows[1]);
    let refs = *app.world().get::<SettingRowRefs>(rows[1]).unwrap();
    assert_eq!(
        app.world().get::<Node>(refs.divider()).unwrap().display,
        Display::None
    );
}

#[test]
fn non_row_children_of_setting_rows_do_not_count_as_the_last_row() {
    let mut app = headless_app();
    let (column, rows) = spawn_setting_rows(&mut app, &["A", "B"]);
    app.world_mut().spawn((Node::default(), ChildOf(column)));
    app.update();
    assert_eq!(
        setting_row_divider_displays(&app, column),
        [Display::Flex, Display::None]
    );
    let extra = app
        .world_mut()
        .spawn((Node::default(), ChildOf(column)))
        .id();
    app.update();
    app.world_mut().entity_mut(extra).despawn();
    app.world_mut().entity_mut(rows[1]).despawn();
    app.update();
    assert_eq!(setting_row_divider_displays(&app, column), [Display::None]);
}

#[test]
fn empty_setting_rows_and_a_column_with_only_other_children_are_left_alone() {
    let mut app = headless_app();
    let empty = app.world_mut().spawn(SettingRows).id();
    let other = app.world_mut().spawn(SettingRows).id();
    app.world_mut().spawn((Node::default(), ChildOf(other)));
    app.update();
    app.update();
    assert!(app.world().get::<Children>(empty).is_none());
    assert!(setting_row_divider_displays(&app, other).is_empty());
}

#[test]
fn a_column_gets_its_dividers_when_the_marker_is_added_to_an_existing_parent() {
    let mut app = headless_app();
    let parent = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .spawn((SettingRow::new("A", "d"), ChildOf(parent)));
    app.world_mut()
        .spawn((SettingRow::new("B", "d"), ChildOf(parent)));
    app.update();
    app.update();
    app.world_mut().entity_mut(parent).insert(SettingRows);
    app.update();
    assert_eq!(
        setting_row_divider_displays(&app, parent),
        [Display::Flex, Display::None]
    );
}

#[test]
fn a_quiet_frame_leaves_setting_row_dividers_alone_and_a_change_touches_only_its_column() {
    let mut app = headless_app();
    let (first, first_rows) = spawn_setting_rows(&mut app, &["A", "B"]);
    let (second, second_rows) = spawn_setting_rows(&mut app, &["C", "D"]);
    let divider =
        |app: &App, row: Entity| app.world().get::<SettingRowRefs>(row).unwrap().divider();
    let first_divider = divider(&app, first_rows[0]);
    app.world_mut()
        .get_mut::<Node>(first_divider)
        .unwrap()
        .display = Display::None;
    app.update();
    assert_eq!(
        app.world().get::<Node>(first_divider).unwrap().display,
        Display::None
    );
    app.world_mut().entity_mut(second_rows[1]).despawn();
    app.update();
    assert_eq!(
        app.world().get::<Node>(first_divider).unwrap().display,
        Display::None
    );
    assert_eq!(setting_row_divider_displays(&app, second), [Display::None]);
    assert_eq!(setting_row_divider_displays(&app, first)[1], Display::None);
}

#[test]
fn two_inserts_of_a_setting_row_in_one_command_batch_build_one_set_of_parts_and_the_last_wins() {
    let mut app = headless_app();
    let row = app.world_mut().spawn_empty().id();
    let app_child = app.world_mut().spawn((Node::default(), ChildOf(row))).id();
    app.world_mut().commands().queue(move |world: &mut World| {
        // Both inserts happen before the hooks' own commands run.
        world.insert_batch([
            (row, SettingRow::new("A", "first")),
            (row, SettingRow::new("B", "second")),
        ]);
    });
    app.world_mut().flush();
    app.update();
    app.update();

    let refs = *app.world().get::<SettingRowRefs>(row).unwrap();
    assert_eq!(app.world().get::<Children>(row).unwrap().len(), 3);
    assert!(
        app.world()
            .get::<Children>(row)
            .unwrap()
            .contains(&app_child)
    );
    assert_eq!(app.world().get::<Text>(refs.title()).unwrap().0, "B");
    assert_eq!(
        app.world().get::<Text>(refs.description()).unwrap().0,
        "second"
    );
    let node = app.world().get::<AccessibilityNode>(row).unwrap();
    assert_eq!(node.label(), Some("B"));
}
