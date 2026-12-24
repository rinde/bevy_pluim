//! Scenario tests of `Label`.

use bevy::a11y::AccessibilityNode;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_pluim::ellipsis_label::EllipsisLabel;
use bevy_pluim::label::Label;
use bevy_pluim::theme::Theme;

use crate::common::{spawn_camera_and_root, widgets_app};
use crate::{accessibility_node, named, text_widgets_app};

#[test]
fn a_label_lies_where_its_parents_align_items_puts_it() {
    for flex_direction in [FlexDirection::Row, FlexDirection::Column] {
        for align_items in [
            AlignItems::FlexStart,
            AlignItems::Center,
            AlignItems::FlexEnd,
            AlignItems::Stretch,
        ] {
            let mut app = widgets_app();
            let world = app.world_mut();
            let root = spawn_camera_and_root(world);
            let parent = world
                .spawn((
                    Node {
                        width: Val::Px(300.0),
                        height: Val::Px(300.0),
                        flex_direction,
                        align_items,
                        ..default()
                    },
                    ChildOf(root),
                ))
                .id();
            let label = world.spawn((Label::regular("Row"), ChildOf(parent))).id();
            for _ in 0..4 {
                app.update();
            }

            // Start and end of the node along the parent's cross axis.
            let span = |entity| {
                let node = app.world().get::<ComputedNode>(entity).unwrap();
                let center = app
                    .world()
                    .get::<UiGlobalTransform>(entity)
                    .unwrap()
                    .translation;
                let (center, size) = match flex_direction {
                    FlexDirection::Row => (center.y, node.size().y),
                    _ => (center.x, node.size().x),
                };
                (center - size / 2.0, center + size / 2.0)
            };
            let (start, end) = span(parent);
            let (label_start, label_end) = span(label);
            let near = |a: f32, b: f32| (a - b).abs() <= 1.0;
            let placed = match align_items {
                AlignItems::FlexStart => near(label_start, start) && label_end < end,
                AlignItems::FlexEnd => near(label_end, end) && label_start > start,
                AlignItems::Center => {
                    near(label_start - start, end - label_end) && label_start > start
                }
                _ => near(label_start, start) && near(label_end, end),
            };
            assert!(
                placed,
                "{flex_direction:?} {align_items:?}: {label_start}..{label_end} in {start}..{end}"
            );
        }
    }
}

#[test]
fn a_label_is_a_label_with_its_text_as_value_that_follows_a_new_label() {
    let mut app = text_widgets_app();
    let node = accessibility_node(&mut app, "title");
    assert_eq!(format!("{:?}", node.role()), "Label");
    assert_eq!(node.value(), Some("Trains"));

    let entity = named(&mut app, "title");
    app.world_mut()
        .entity_mut(entity)
        .insert(Label::title("Stops"));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(accessibility_node(&mut app, "title").value(), Some("Stops"));
}

const LONG: &str = "The quick brown fox jumps over the lazy dog";

struct Harness {
    app: App,
    row: Entity,
    label: Entity,
}

/// A row of `width` logical pixels holding an ellipsis label of `label`, then `siblings`.
fn ellipsis_row(width: f32, label: Label, siblings: &[&str]) -> Harness {
    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    let row = world
        .spawn((
            Node {
                width: Val::Px(width),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let label = world.spawn((EllipsisLabel::new(label), ChildOf(row))).id();
    for sibling in siblings {
        world.spawn((Label::regular(*sibling), ChildOf(row)));
    }
    settle(&mut app);
    Harness { app, row, label }
}

fn settle(app: &mut App) {
    for _ in 0..8 {
        app.update();
    }
}

fn part(app: &App, label: Entity, name: &str) -> Entity {
    app.world()
        .get::<Children>(label)
        .unwrap()
        .iter()
        .find(|child| app.world().get::<Name>(*child).unwrap().as_str() == name)
        .unwrap()
}

fn shown(app: &App, label: Entity) -> String {
    let text = part(app, label, "EllipsisLabelShown");
    app.world().get::<Text>(text).unwrap().0.clone()
}

fn width_of(app: &App, entity: Entity) -> f32 {
    let node = app.world().get::<ComputedNode>(entity).unwrap();
    node.size().x * node.inverse_scale_factor()
}

fn set_width(row: &mut Harness, width: f32) {
    let mut node = row.app.world_mut().get_mut::<Node>(row.row).unwrap();
    node.width = Val::Px(width);
    settle(&mut row.app);
}

/// The shown text is a proper prefix of `full` with an ellipsis, no wider than the label, and
/// one character more would not have fit.
fn assert_cut(app: &App, label: Entity, full: &str) {
    assert_cut_with(app, label, full, "..");
}

fn assert_cut_with(app: &App, label: Entity, full: &str, ellipsis: &str) {
    let text = shown(app, label);
    let prefix = text.strip_suffix(ellipsis).unwrap();
    assert!(full.starts_with(prefix), "{text}");
    assert!(prefix.len() < full.len(), "{text}");
    let room = width_of(app, label);
    let drawn = width_of(app, part(app, label, "EllipsisLabelShown"));
    assert!(drawn <= room + 1.0, "{text}: {drawn} in {room}");
    // Within a few characters of the edge, so it is the longest prefix and not any prefix.
    assert!(room - drawn < 20.0, "{text}: {drawn} in {room}");
}

#[test]
fn an_ellipsis_label_with_room_shows_the_whole_text_at_its_width() {
    let row = ellipsis_row(800.0, Label::regular(LONG), &[]);
    assert_eq!(shown(&row.app, row.label), LONG);

    let mut app = row.app;
    let plain = app
        .world_mut()
        .spawn((Label::regular(LONG), ChildOf(row.row)))
        .id();
    settle(&mut app);
    assert!((width_of(&app, row.label) - width_of(&app, plain)).abs() <= 1.0);
}

#[test]
fn an_ellipsis_label_follows_the_width_of_its_room() {
    let mut row = ellipsis_row(150.0, Label::regular(LONG), &[]);
    assert_cut(&row.app, row.label, LONG);
    let narrow = shown(&row.app, row.label);
    set_width(&mut row, 220.0);
    assert_cut(&row.app, row.label, LONG);
    assert!(shown(&row.app, row.label).len() > narrow.len());
    set_width(&mut row, 800.0);
    assert_eq!(shown(&row.app, row.label), LONG);
    set_width(&mut row, 150.0);
    assert_eq!(shown(&row.app, row.label), narrow);
    set_width(&mut row, 0.0);
    assert_eq!(shown(&row.app, row.label), "..");
    assert!(width_of(&row.app, row.label) <= 0.5);
}

#[test]
fn an_ellipsis_label_gives_up_its_width_before_its_siblings_do() {
    let sibling = "Status: running";
    let mut row = ellipsis_row(250.0, Label::regular(LONG), &[sibling]);
    assert_cut(&row.app, row.label, LONG);
    let height = |row: &Harness| {
        let children = row.app.world().get::<Children>(row.row).unwrap();
        let node = row.app.world().get::<ComputedNode>(children[1]).unwrap();
        (node.size().y, width_of(&row.app, children[1]))
    };
    let cramped = height(&row);
    set_width(&mut row, 800.0);
    assert_eq!(cramped, height(&row));
    // Narrower than the sibling: the label has nothing left.
    set_width(&mut row, 60.0);
    assert!(width_of(&row.app, row.label) <= 0.5);
}

#[test]
fn an_ellipsis_label_with_the_apps_node_also_gives_up_its_width_first() {
    let mut row = ellipsis_row(250.0, Label::regular(LONG), &["Status: running"]);
    let sibling = row.app.world().get::<Children>(row.row).unwrap()[1];
    let size = |app: &App| app.world().get::<ComputedNode>(sibling).unwrap().size();
    let one_line = size(&row.app);
    let own = row
        .app
        .world_mut()
        .spawn((
            EllipsisLabel::new(Label::regular(LONG)),
            Node {
                margin: UiRect::left(Val::Px(1.0)),
                ..default()
            },
        ))
        .id();
    row.app.world_mut().entity_mut(row.label).despawn();
    row.app.world_mut().entity_mut(row.row).insert_child(0, own);
    settle(&mut row.app);
    assert_cut(&row.app, own, LONG);
    assert_eq!(size(&row.app), one_line);
}

#[test]
fn an_ellipsis_label_follows_its_text_theme_and_ui_scale() {
    let mut row = ellipsis_row(150.0, Label::regular(LONG), &[]);
    let before = shown(&row.app, row.label);

    row.app
        .world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .font_size_secondary *= 2.0;
    settle(&mut row.app);
    assert_cut(&row.app, row.label, LONG);
    assert!(shown(&row.app, row.label).len() < before.len());

    row.app
        .world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .font_size_secondary /= 2.0;
    settle(&mut row.app);
    assert_eq!(shown(&row.app, row.label), before);

    // The row stays 150 logical pixels, and so does the cut.
    row.app.insert_resource(UiScale(2.0));
    settle(&mut row.app);
    assert_cut(&row.app, row.label, LONG);

    row.app
        .world_mut()
        .entity_mut(row.label)
        .insert(EllipsisLabel::new(Label::regular("Short")));
    settle(&mut row.app);
    assert_eq!(shown(&row.app, row.label), "Short");
    assert_eq!(row.app.world().get::<Children>(row.label).unwrap().len(), 3);
}

#[test]
fn an_ellipsis_label_uses_the_ellipsis_of_an_apps_font_that_has_one() {
    let mut row = ellipsis_row(150.0, Label::regular(LONG), &[]);
    assert_cut(&row.app, row.label, LONG);

    let font = Font::from_bytes(include_bytes!("../fonts/ellipsis.ttf").to_vec());
    let font = row
        .app
        .world_mut()
        .get_resource_mut::<Assets<Font>>()
        .unwrap()
        .add(font);
    row.app
        .world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .body_font = font;
    settle(&mut row.app);
    assert_cut_with(&row.app, row.label, LONG, "…");

    row.app
        .world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .body_font = Handle::default();
    settle(&mut row.app);
    assert_cut(&row.app, row.label, LONG);
}

#[test]
fn an_ellipsis_overline_is_cut_in_upper_case() {
    let row = ellipsis_row(150.0, Label::overline(LONG), &[]);
    assert_cut(&row.app, row.label, &LONG.to_uppercase());
}

#[test]
fn an_ellipsis_label_in_a_column_that_does_not_stretch_stays_inside_it() {
    for align_items in [
        AlignItems::FlexStart,
        AlignItems::Center,
        AlignItems::Stretch,
    ] {
        let mut row = ellipsis_row(150.0, Label::regular(LONG), &[]);
        let mut node = row.app.world_mut().get_mut::<Node>(row.row).unwrap();
        node.flex_direction = FlexDirection::Column;
        node.align_items = align_items;
        settle(&mut row.app);
        assert_cut(&row.app, row.label, LONG);
        assert!(width_of(&row.app, row.label) <= 150.5, "{align_items:?}");
    }
}

#[test]
fn an_ellipsis_label_is_read_out_whole() {
    let row = ellipsis_row(100.0, Label::regular(LONG), &[]);
    let node = row.app.world().get::<AccessibilityNode>(row.label).unwrap();
    assert_eq!(format!("{:?}", node.role()), "Label");
    assert_eq!(node.value(), Some(LONG));
    for child in row.app.world().get::<Children>(row.label).unwrap() {
        assert!(row.app.world().get::<AccessibilityNode>(*child).is_none());
    }
}

#[derive(Resource, Default)]
struct TextWrites(usize);

#[test]
fn an_idle_ellipsis_label_writes_no_text() {
    let mut row = ellipsis_row(150.0, Label::regular(LONG), &[]);
    row.app.init_resource::<TextWrites>().add_systems(
        Last,
        |changed: Query<(), Changed<Text>>, mut writes: ResMut<TextWrites>| {
            writes.0 += changed.iter().count();
        },
    );
    settle(&mut row.app);
    row.app
        .world_mut()
        .get_resource_mut::<TextWrites>()
        .unwrap()
        .0 = 0;
    settle(&mut row.app);
    assert_eq!(row.app.world().get_resource::<TextWrites>().unwrap().0, 0);
}
