//! `segmented_control` tests.

use crate::helpers::{
    accessibility_changed_at, accessibility_node_of, activate, background, click,
    despawns_the_source_of_a_widget, headless_app, indicator_of,
    points_a_live_selection_at_items_that_are_gone, press_key_on, reset_accessibility_node,
    segment_text, segment_texts, segments_of, select_by_text, selected_segments, settle,
    settle_frames, spawn_segmented_control, swap_items, toggle_theme,
    widgets_added_after_their_selection,
};
use bevy::a11y::AccessibilityNode;
use bevy::ecs::system::RunSystemOnce;
use bevy::input_focus::InputFocus;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Selected;
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::segmented_control::{
    ItemIcon, Segment, SegmentIcon, SegmentLabels, SegmentedControl,
};
use bevy_pluim::select::{Item, ItemOf, Selection, SelectionValue};
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS, Theme};
use bevy_pluim::tooltip::Tooltip;

#[test]
fn a_segmented_control_shows_a_segment_per_item_with_the_first_selected() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);

    let segments = segments_of(&app, control);
    let texts: Vec<_> = segments.iter().map(|s| segment_text(&app, *s)).collect();
    assert_eq!(texts, ["Auto", "Manual", "Off"]);
    assert_eq!(selected_segments(&app, control), ["Auto"]);
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(background(&app, control), colors.segmented_track);
    assert_eq!(background(&app, segments[0]), Color::NONE);
    assert_eq!(background(&app, segments[1]), Color::NONE);
}

#[test]
fn clicking_a_segment_selects_it() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let segments = segments_of(&app, control);

    activate(&mut app, segments[1]);

    assert_eq!(selected_segments(&app, control), ["Manual"]);
    assert_eq!(background(&app, segments[0]), Color::NONE);
    assert_eq!(background(&app, segments[1]), Color::NONE);

    activate(&mut app, segments[1]);
    assert_eq!(selected_segments(&app, control), ["Manual"]);
}

fn spawn_clearable_segmented_control(app: &mut App) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let control = app
        .world_mut()
        .spawn((
            SegmentedControl,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["Locomotives", "Coaches", "Wagons"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    control
}

#[test]
fn clicking_the_picked_segment_of_a_zero_or_one_control_clears_it() {
    let mut app = headless_app();
    let control = spawn_clearable_segmented_control(&mut app);
    let segments = segments_of(&app, control);
    assert!(selected_segments(&app, control).is_empty());

    click(&mut app, segments[1]);
    assert_eq!(selected_segments(&app, control), ["Coaches"]);

    click(&mut app, segments[2]);
    assert_eq!(selected_segments(&app, control), ["Wagons"]);

    click(&mut app, segments[2]);
    assert!(selected_segments(&app, control).is_empty());
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    let label = app.world().entity(segments[2]).get::<Children>().unwrap()[0];
    assert_eq!(
        app.world().entity(label).get::<TextColor>().unwrap().0,
        colors.text_secondary
    );
    let indicator = indicator_of(&app, control);
    assert_eq!(
        app.world().entity(indicator).get::<Node>().unwrap().display,
        Display::None
    );

    click(&mut app, segments[0]);
    assert_eq!(selected_segments(&app, control), ["Locomotives"]);
}

#[test]
fn enter_or_space_on_the_picked_segment_of_a_zero_or_one_control_clears_it() {
    for key in [KeyCode::Enter, KeyCode::Space] {
        let mut app = headless_app();
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let control = spawn_clearable_segmented_control(&mut app);
        let segments = segments_of(&app, control);
        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(segments[0], bevy::input_focus::FocusCause::Navigated);
        app.update();

        press_key_on(&mut app, key);
        assert_eq!(selected_segments(&app, control), ["Locomotives"], "{key:?}");

        press_key_on(&mut app, KeyCode::ArrowRight);
        assert_eq!(selected_segments(&app, control), ["Coaches"], "{key:?}");

        press_key_on(&mut app, key);
        assert!(
            selected_segments(&app, control).is_empty(),
            "{key:?} clears"
        );
    }
}

#[test]
fn activating_the_picked_segment_of_a_one_control_keeps_it() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let segments = segments_of(&app, control);

    click(&mut app, segments[0]);

    assert_eq!(selected_segments(&app, control), ["Auto"]);
}

#[test]
fn a_clearable_segmented_control_is_a_group_of_toggle_buttons() {
    let mut app = headless_app();
    let control = spawn_clearable_segmented_control(&mut app);
    let segments = segments_of(&app, control);

    assert_eq!(
        accessibility_node_of(&app, control).role(),
        accesskit::Role::Group
    );
    for segment in &segments {
        let node = accessibility_node_of(&app, *segment);
        assert_eq!(node.role(), accesskit::Role::Button);
        assert_eq!(node.toggled(), Some(accesskit::Toggled::False));
    }

    click(&mut app, segments[1]);
    assert_eq!(
        accessibility_node_of(&app, segments[1]).toggled(),
        Some(accesskit::Toggled::True)
    );
    click(&mut app, segments[1]);
    assert_eq!(
        accessibility_node_of(&app, segments[1]).toggled(),
        Some(accesskit::Toggled::False)
    );
    assert_eq!(
        accessibility_node_of(&app, segments[1]).role(),
        accesskit::Role::Button
    );
}

#[test]
fn a_selection_changed_through_the_selection_param_restyles_the_segments() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let segments = segments_of(&app, control);

    select_by_text(&mut app, control, "Off");

    assert_eq!(selected_segments(&app, control), ["Off"]);
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(background(&app, segments[0]), Color::NONE);
    assert_eq!(background(&app, segments[2]), Color::NONE);
    let label = app.world().entity(segments[2]).get::<Children>().unwrap()[0];
    assert_eq!(
        app.world().entity(label).get::<TextColor>().unwrap().0,
        colors.segmented_selected_text
    );
}

#[test]
fn a_segmented_control_follows_a_selection_it_refers_to() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let selection = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["Dark", "Light"].map(Item::new)),
        )
        .id();
    let control = app
        .world_mut()
        .spawn((
            SegmentedControl,
            Selection::reference(selection),
            ChildOf(root),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(selected_segments(&app, control), ["Dark"]);

    let segments = segments_of(&app, control);
    activate(&mut app, segments[1]);
    assert_eq!(selected_segments(&app, control), ["Light"]);
    let value = app.world().entity(selection).get::<Selection>().unwrap();
    assert!(matches!(value, Selection::Value(SelectionValue::One(_))));

    select_by_text(&mut app, selection, "Dark");
    assert_eq!(selected_segments(&app, control), ["Dark"]);
    assert_eq!(background(&app, segments[0]), Color::NONE);
    assert_eq!(background(&app, segments[1]), Color::NONE);
}

#[test]
fn a_segmented_control_follows_a_theme_change() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let segments = segments_of(&app, control);

    toggle_theme(&mut app);
    app.update();

    let colors = DEFAULT_DARK_THEME_COLORS;
    assert_eq!(background(&app, control), colors.segmented_track);
    assert_eq!(
        background(&app, indicator_of(&app, control)),
        colors.segmented_selected
    );
    assert_eq!(background(&app, segments[0]), Color::NONE);
}

#[test]
fn an_unselected_segment_shows_primary_text_while_hovered_and_secondary_after() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let segments = segments_of(&app, control);
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    let label_color = |app: &App, segment: Entity| {
        let label = app.world().entity(segment).get::<Children>().unwrap()[0];
        app.world().entity(label).get::<TextColor>().unwrap().0
    };
    assert_eq!(label_color(&app, segments[1]), colors.text_secondary);

    app.world_mut()
        .entity_mut(segments[1])
        .insert(Hovered(true));
    app.world_mut().run_schedule(Update);
    app.world_mut().run_schedule(Update);
    assert_eq!(label_color(&app, segments[1]), colors.text_primary);
    assert_eq!(background(&app, segments[1]), Color::NONE);
    assert_eq!(label_color(&app, segments[2]), colors.text_secondary);

    app.world_mut()
        .entity_mut(segments[1])
        .insert(Hovered(false));
    app.world_mut().run_schedule(Update);
    app.world_mut().run_schedule(Update);
    assert_eq!(label_color(&app, segments[1]), colors.text_secondary);
}

#[test]
fn a_hovered_selected_segment_keeps_the_selected_text() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let segments = segments_of(&app, control);

    app.world_mut()
        .entity_mut(segments[0])
        .insert(Hovered(true));
    app.world_mut().run_schedule(Update);
    app.world_mut().run_schedule(Update);

    let label = app.world().entity(segments[0]).get::<Children>().unwrap()[0];
    assert_eq!(
        app.world().entity(label).get::<TextColor>().unwrap().0,
        DEFAULT_LIGHT_THEME_COLORS.segmented_selected_text
    );
}

#[test]
fn segments_of_two_controls_hovered_in_one_frame_are_both_restyled() {
    let mut app = headless_app();
    let controls = [
        spawn_segmented_control(&mut app),
        spawn_segmented_control(&mut app),
    ];
    let hovered = controls.map(|control| segments_of(&app, control)[1]);

    for segment in hovered {
        app.world_mut().entity_mut(segment).insert(Hovered(true));
    }
    app.world_mut().run_schedule(Update);

    for segment in hovered {
        let label = app.world().entity(segment).get::<Children>().unwrap()[0];
        assert_eq!(
            app.world().entity(label).get::<TextColor>().unwrap().0,
            DEFAULT_LIGHT_THEME_COLORS.text_primary
        );
    }
}

#[test]
fn adding_and_removing_items_adds_and_removes_segments() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let removed = app.world().entity(segments_of(&app, control)[1]);
    let removed_item = removed.get::<Segment>().unwrap().item();
    let items_ref = control;

    app.world_mut().entity_mut(removed_item).despawn();
    app.world_mut().spawn((Item::new("New"), ItemOf(items_ref)));
    app.update();
    app.update();
    app.update();

    let texts: Vec<_> = segments_of(&app, control)
        .into_iter()
        .map(|s| segment_text(&app, s))
        .collect();
    assert_eq!(texts, ["Auto", "Off", "New"]);
    assert_eq!(selected_segments(&app, control), ["Auto"]);
    let segments = segments_of(&app, control);
    assert_eq!(background(&app, segments[2]), Color::NONE);
    activate(&mut app, segments[2]);
    assert_eq!(selected_segments(&app, control), ["New"]);
}

fn spawn_mixed_icon_control(app: &mut App) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let control = app
        .world_mut()
        .spawn((
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["Grid", "List"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let grid = item_with_text(app, "Grid");
    app.world_mut()
        .entity_mut(grid)
        .insert(ItemIcon(Handle::default()));
    for _ in 0..3 {
        app.update();
    }
    control
}

fn icon_of(app: &App, segment: Entity) -> Option<Entity> {
    app.world().entity(segment).get::<Children>().and_then(|c| {
        c.iter()
            .find(|c| app.world().entity(*c).contains::<SegmentIcon>())
    })
}

fn label_display(app: &App, segment: Entity) -> Display {
    let label = app
        .world()
        .entity(segment)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|c| app.world().entity(*c).contains::<Text>())
        .unwrap();
    app.world().entity(label).get::<Node>().unwrap().display
}

fn text_of(app: &App, segment: Entity) -> String {
    app.world()
        .get::<Children>(segment)
        .unwrap()
        .iter()
        .find_map(|c| app.world().get::<Text>(c))
        .unwrap()
        .0
        .clone()
}

fn item_with_text(app: &mut App, text: &'static str) -> Entity {
    app.world_mut()
        .run_system_once(move |items: Query<(Entity, &Item<String>)>| {
            items.iter().find(|(_, i)| i.data == text).unwrap().0
        })
        .unwrap()
}

#[test]
fn a_segment_of_an_item_with_an_icon_gets_a_sixteen_pixel_icon_before_its_text() {
    let mut app = headless_app();
    let control = spawn_mixed_icon_control(&mut app);
    let segments = segments_of(&app, control);
    let icon = icon_of(&app, segments[0]).unwrap();
    assert!(icon_of(&app, segments[1]).is_none());
    assert_eq!(
        app.world().entity(segments[0]).get::<Children>().unwrap()[0],
        icon
    );
    let node = app.world().entity(icon).get::<Node>().unwrap();
    assert_eq!((node.width, node.height), (Val::Px(16.0), Val::Px(16.0)));
    assert_eq!(label_display(&app, segments[0]), Display::Flex);
}

#[test]
fn the_icon_of_a_segment_follows_the_color_of_its_text_and_the_theme() {
    let mut app = headless_app();
    let control = spawn_mixed_icon_control(&mut app);
    let segment = segments_of(&app, control)[0];
    let icon = icon_of(&app, segment).unwrap();
    let color = |app: &App| app.world().entity(icon).get::<ImageNode>().unwrap().color;
    assert_eq!(
        color(&app),
        DEFAULT_LIGHT_THEME_COLORS.segmented_selected_text
    );
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .light_dark_toggle();
    app.update();
    app.update();
    assert_eq!(
        color(&app),
        DEFAULT_DARK_THEME_COLORS.segmented_selected_text
    );
}

#[test]
fn hidden_labels_hide_the_text_only_of_items_with_an_icon_and_add_a_tooltip() {
    let mut app = headless_app();
    let control = spawn_mixed_icon_control(&mut app);
    let segments = segments_of(&app, control);
    app.world_mut()
        .entity_mut(control)
        .insert(SegmentLabels::Hidden);
    app.update();
    app.update();
    assert_eq!(label_display(&app, segments[0]), Display::None);
    assert_eq!(label_display(&app, segments[1]), Display::Flex);
    assert_eq!(
        app.world()
            .entity(segments[0])
            .get::<Tooltip>()
            .unwrap()
            .text,
        "Grid"
    );
    assert!(app.world().entity(segments[1]).get::<Tooltip>().is_none());
    app.world_mut()
        .entity_mut(control)
        .insert(SegmentLabels::Shown);
    app.update();
    app.update();
    assert_eq!(label_display(&app, segments[0]), Display::Flex);
    assert!(app.world().entity(segments[0]).get::<Tooltip>().is_none());
}

#[test]
fn an_app_tooltip_swapped_in_over_the_widgets_own_is_kept_and_not_removed_on_shown() {
    let mut app = headless_app();
    let control = spawn_mixed_icon_control(&mut app);
    let segment = segments_of(&app, control)[0];
    let tip = |app: &App| {
        app.world()
            .entity(segment)
            .get::<Tooltip>()
            .map(|t| t.text.clone())
    };
    app.world_mut()
        .entity_mut(control)
        .insert(SegmentLabels::Hidden);
    app.update();
    app.update();
    assert_eq!(tip(&app).as_deref(), Some("Grid"));
    app.world_mut()
        .entity_mut(segment)
        .insert(Tooltip::new("Mine"));
    app.world_mut()
        .entity_mut(control)
        .insert(SegmentLabels::Shown);
    app.update();
    app.update();
    assert_eq!(tip(&app).as_deref(), Some("Mine"));
}

#[test]
fn an_app_tooltip_on_a_segment_survives_label_and_icon_changes_and_is_not_overwritten() {
    let mut app = headless_app();
    let control = spawn_mixed_icon_control(&mut app);
    let segments = segments_of(&app, control);
    let grid = item_with_text(&mut app, "Grid");
    app.world_mut()
        .entity_mut(segments[0])
        .insert(Tooltip::new("Mine"));
    let tip = |app: &App| {
        app.world()
            .entity(segments[0])
            .get::<Tooltip>()
            .map(|t| t.text.clone())
    };
    let settle = |app: &mut App| {
        app.update();
        app.update();
    };
    app.world_mut()
        .entity_mut(control)
        .insert(SegmentLabels::Shown);
    settle(&mut app);
    assert_eq!(tip(&app).as_deref(), Some("Mine"));
    app.world_mut()
        .entity_mut(grid)
        .insert(ItemIcon(Handle::default()));
    settle(&mut app);
    assert_eq!(tip(&app).as_deref(), Some("Mine"));
    app.world_mut()
        .entity_mut(control)
        .insert(SegmentLabels::Hidden);
    settle(&mut app);
    assert_eq!(tip(&app).as_deref(), Some("Mine"));
    app.world_mut()
        .entity_mut(control)
        .insert(SegmentLabels::Shown);
    settle(&mut app);
    assert_eq!(tip(&app).as_deref(), Some("Mine"));
}

#[test]
fn changing_or_removing_an_item_icon_updates_its_segment_in_place() {
    let mut app = headless_app();
    let control = spawn_mixed_icon_control(&mut app);
    let segments = segments_of(&app, control);
    let indicator = indicator_of(&app, control);
    let icon = icon_of(&app, segments[0]).unwrap();
    let grid = item_with_text(&mut app, "Grid");
    let other = Handle::<Image>::Uuid(
        bevy::asset::uuid::Uuid::from_u128(7),
        std::marker::PhantomData,
    );
    app.world_mut()
        .entity_mut(grid)
        .insert(ItemIcon(other.clone()));
    app.update();
    app.update();
    assert_eq!(
        app.world().entity(icon).get::<ImageNode>().unwrap().image,
        other
    );
    assert_eq!(segments_of(&app, control), segments);

    app.world_mut().get_mut::<ItemIcon>(grid).unwrap().0 = Handle::default();
    app.update();
    app.update();
    assert_eq!(
        app.world().entity(icon).get::<ImageNode>().unwrap().image,
        Handle::default()
    );

    app.world_mut().entity_mut(grid).remove::<ItemIcon>();
    app.update();
    app.update();
    assert!(icon_of(&app, segments[0]).is_none());
    assert_eq!(segments_of(&app, control), segments);
    assert_eq!(indicator_of(&app, control), indicator);

    let list = item_with_text(&mut app, "List");
    app.world_mut()
        .entity_mut(list)
        .insert(ItemIcon(Handle::default()));
    app.update();
    app.update();
    assert!(icon_of(&app, segments[1]).is_some());
    assert_eq!(segments_of(&app, control), segments);
}

#[test]
fn changing_an_items_text_updates_its_segment_in_place() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let segments = segments_of(&app, control);
    let item = app
        .world()
        .entity(segments[1])
        .get::<Segment>()
        .unwrap()
        .item();

    app.world_mut()
        .entity_mut(item)
        .get_mut::<Item<String>>()
        .unwrap()
        .data = "Custom".into();
    for _ in 0..3 {
        app.update();
    }

    assert_eq!(segments_of(&app, control), segments);
    let texts: Vec<_> = segments.iter().map(|s| segment_text(&app, *s)).collect();
    assert_eq!(texts, ["Auto", "Custom", "Off"]);
}

#[test]
fn a_segment_goes_when_its_item_loses_its_string_and_comes_back_with_it() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let segments = segments_of(&app, control);
    let item = app.world().get::<Segment>(segments[0]).unwrap().item();

    app.world_mut().entity_mut(item).remove::<Item<String>>();
    settle_frames(&mut app);
    assert_eq!(segments_of(&app, control), segments[1..]);

    app.world_mut().entity_mut(item).insert(Item::new("Back"));
    settle_frames(&mut app);
    let back = segments_of(&app, control);
    assert_eq!(back[1..], segments[1..]);
    assert_eq!(segment_text(&app, back[0]), "Back");
    assert!(app.world().entity(back[0]).contains::<Selected>());
}

#[test]
fn an_item_inserted_in_the_middle_puts_its_segment_there() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let before = segments_of(&app, control);

    let new = app.world_mut().spawn(Item::new("Middle")).id();
    app.world_mut()
        .entity_mut(control)
        .insert_related::<ItemOf>(1, &[new]);
    for _ in 0..3 {
        app.update();
    }

    let segments = segments_of(&app, control);
    let texts: Vec<_> = segments.iter().map(|s| segment_text(&app, *s)).collect();
    assert_eq!(texts, ["Auto", "Middle", "Manual", "Off"]);
    assert_eq!(segments[0], before[0]);
    assert_eq!(segments[2], before[1]);
    assert_eq!(segments[3], before[2]);
}

#[test]
fn reordering_items_reorders_their_segments() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let before = segments_of(&app, control);
    let last = app
        .world()
        .entity(before[2])
        .get::<Segment>()
        .unwrap()
        .item();

    app.world_mut()
        .entity_mut(control)
        .insert_related::<ItemOf>(0, &[last]);
    for _ in 0..3 {
        app.update();
    }

    let segments = segments_of(&app, control);
    assert_eq!(segments, [before[2], before[0], before[1]]);
}

#[test]
fn a_segmented_control_is_cleared_when_the_source_behind_its_selection_is_despawned() {
    despawns_the_source_of_a_widget(
        "segmented control",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let control = app
                .world_mut()
                .spawn((
                    SegmentedControl,
                    Selection::reference(selection),
                    ChildOf(root),
                ))
                .id();
            settle_frames(app);
            control
        },
        ["p", "q", "r"].map(String::from),
        |app, control| segments_of(app, control).len(),
    );
}

#[test]
fn a_segmented_control_follows_only_the_selection_it_draws_from() {
    let mut app = headless_app();
    let first = spawn_segmented_control(&mut app);
    let second = spawn_segmented_control(&mut app);
    let root = app.world().get::<ChildOf>(first).unwrap().parent();
    let shared = app
        .world_mut()
        .spawn((SegmentedControl, Selection::reference(first), ChildOf(root)))
        .id();
    settle(&mut app);
    let item_of = |app: &App, control: Entity, i: usize| {
        app.world()
            .get::<Segment>(segments_of(app, control)[i])
            .unwrap()
            .item()
    };
    let wanted = item_of(&app, first, 2);

    // Knock the second control's `Selected` out of step without a selection change.
    let auto = segments_of(&app, second)[0];
    app.world_mut().entity_mut(auto).remove::<Selected>();
    settle(&mut app);
    assert!(selected_segments(&app, second).is_empty());

    app.world_mut()
        .entity_mut(first)
        .insert(Selection::Value(SelectionValue::One(wanted)));
    settle(&mut app);
    assert_eq!(selected_segments(&app, first), ["Off"]);
    assert_eq!(selected_segments(&app, shared), ["Off"]);
    assert!(
        selected_segments(&app, second).is_empty(),
        "the independent control is not looked at"
    );

    let own = item_of(&app, second, 1);
    app.world_mut()
        .entity_mut(second)
        .insert(Selection::Value(SelectionValue::One(own)));
    settle(&mut app);
    assert_eq!(selected_segments(&app, second), ["Manual"]);
}

#[test]
fn reinserting_a_segmented_controls_selection_does_not_change_any_node() {
    // A write to a `Node`, even of equal values, makes Bevy lay the tree out again.
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    settle(&mut app);
    settle(&mut app);

    let item = app
        .world()
        .get::<Segment>(segments_of(&app, control)[1])
        .unwrap()
        .item();
    app.world_mut()
        .entity_mut(control)
        .insert(Selection::Value(SelectionValue::One(item)));
    settle(&mut app);
    let nodes: Vec<Entity> = segments_of(&app, control)
        .into_iter()
        .chain([control, indicator_of(&app, control)])
        .collect();
    let before = app.world().read_change_tick();
    app.world_mut()
        .entity_mut(control)
        .insert(Selection::Value(SelectionValue::One(item)));
    app.update();
    for entity in nodes {
        let changed = app
            .world()
            .entity(entity)
            .get_ref::<Node>()
            .unwrap()
            .last_changed();
        assert!(
            !changed.is_newer_than(before, app.world().read_change_tick()),
            "the Node of {entity} was written by a restyle that changed nothing"
        );
    }
}

#[test]
fn replacing_one_controls_selection_restyles_only_that_control() {
    let mut app = headless_app();
    let first = spawn_segmented_control(&mut app);
    let second = spawn_segmented_control(&mut app);
    settle(&mut app);

    // Marks that a restyle of the second control would overwrite.
    let red = Color::srgb(1.0, 0.0, 0.0);
    let second_segment = segments_of(&app, second)[1];
    let second_label = app
        .world()
        .entity(second_segment)
        .get::<Children>()
        .unwrap()[0];
    let second_indicator = indicator_of(&app, second);
    for entity in [second, second_segment, second_indicator] {
        app.world_mut()
            .entity_mut(entity)
            .insert(BackgroundColor(red));
    }
    app.world_mut()
        .entity_mut(second_label)
        .insert(TextColor(red));

    let wanted = app
        .world()
        .get::<Segment>(segments_of(&app, first)[2])
        .unwrap()
        .item();
    app.world_mut()
        .entity_mut(first)
        .insert(Selection::Value(SelectionValue::One(wanted)));
    settle(&mut app);

    assert_eq!(selected_segments(&app, first), ["Off"]);
    assert_eq!(background(&app, second), red);
    assert_eq!(background(&app, second_segment), red);
    assert_eq!(background(&app, second_indicator), red);
    assert_eq!(
        app.world()
            .entity(second_label)
            .get::<TextColor>()
            .unwrap()
            .0,
        red,
        "the other control's label is not restyled"
    );
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(background(&app, first), colors.segmented_track);
    let first_label = app
        .world()
        .entity(segments_of(&app, first)[2])
        .get::<Children>()
        .unwrap()[0];
    assert_eq!(
        app.world()
            .entity(first_label)
            .get::<TextColor>()
            .unwrap()
            .0,
        colors.segmented_selected_text
    );
}

#[test]
fn a_segmented_control_keeps_its_accessibility_nodes_right_through_resets_and_selection_changes() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let other = spawn_segmented_control(&mut app);
    let segments = segments_of(&app, control);
    let others = segments_of(&app, other);
    let node = accessibility_node_of(&app, segments[0]);
    assert_eq!(node.role(), accesskit::Role::RadioButton);
    assert_eq!(node.label(), Some("Auto"));
    assert_eq!(node.toggled(), Some(accesskit::Toggled::True));

    let before: Vec<_> = others
        .iter()
        .map(|e| accessibility_changed_at(&app, *e))
        .collect();
    app.update();
    app.update();
    for (e, tick) in others.iter().zip(&before) {
        assert_eq!(accessibility_changed_at(&app, *e), *tick, "idle write");
    }

    reset_accessibility_node(&mut app, segments[1]);
    app.update();
    let node = accessibility_node_of(&app, segments[1]);
    assert_eq!(node.role(), accesskit::Role::RadioButton);
    assert_eq!(node.label(), Some("Manual"));
    assert_eq!(node.toggled(), Some(accesskit::Toggled::False));

    select_by_text(&mut app, control, "Manual");
    assert_eq!(
        accessibility_node_of(&app, segments[0]).toggled(),
        Some(accesskit::Toggled::False)
    );
    assert_eq!(
        accessibility_node_of(&app, segments[1]).toggled(),
        Some(accesskit::Toggled::True)
    );
    for (e, tick) in others.iter().zip(&before) {
        assert_eq!(accessibility_changed_at(&app, *e), *tick, "other control");
    }
}

#[test]
fn a_segment_label_follows_a_change_of_its_items_text_in_the_accessibility_node() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let segments = segments_of(&app, control);
    let item = app
        .world()
        .get::<Segment>(segments[2])
        .map(Segment::item)
        .unwrap();
    app.world_mut().get_mut::<Item<String>>(item).unwrap().data = "Never".into();
    app.update();
    app.update();
    assert_eq!(
        accessibility_node_of(&app, segments[2]).label(),
        Some("Never")
    );
}

fn spawn_many_icon_controls(app: &mut App, controls: usize, segments: usize) -> Vec<Entity> {
    let root = app.world_mut().spawn(Node::default()).id();
    let ids: Vec<Entity> = (0..controls)
        .map(|_| {
            app.world_mut()
                .spawn((
                    SegmentedControl,
                    SegmentLabels::Hidden,
                    Selection::builder()
                        .one()
                        .build_with_items((0..segments).map(|i| format!("S{i}")).map(Item::new)),
                    ChildOf(root),
                ))
                .id()
        })
        .collect();
    for _ in 0..3 {
        app.update();
    }
    ids
}

#[test]
fn many_icon_segmented_controls_keep_one_icon_and_hidden_label_per_segment() {
    let mut app = headless_app();
    let controls = spawn_many_icon_controls(&mut app, 30, 40);
    let items: Vec<Entity> = {
        let world = app.world_mut();
        world
            .query_filtered::<Entity, With<Item<String>>>()
            .iter(world)
            .collect()
    };
    for item in &items {
        app.world_mut()
            .entity_mut(*item)
            .insert(ItemIcon(Handle::default()));
    }
    for _ in 0..3 {
        app.update();
    }
    for _ in 0..20 {
        app.world_mut()
            .entity_mut(items[0])
            .insert(ItemIcon(Handle::default()));
        app.update();
    }
    for control in &controls {
        for segment in segments_of(&app, *control) {
            let icons = app
                .world()
                .entity(segment)
                .get::<Children>()
                .unwrap()
                .iter()
                .filter(|c| app.world().entity(*c).contains::<SegmentIcon>())
                .count();
            assert_eq!(icons, 1);
            assert_eq!(label_display(&app, segment), Display::None);
        }
    }
    for item in &items {
        app.world_mut().entity_mut(*item).remove::<ItemIcon>();
    }
    for _ in 0..3 {
        app.update();
    }
    for control in &controls {
        for segment in segments_of(&app, *control) {
            assert!(icon_of(&app, segment).is_none());
            assert_eq!(label_display(&app, segment), Display::Flex);
        }
    }
}

#[test]
fn a_segmented_control_added_after_its_selection_shows_its_segments() {
    for frame_between in [true, false] {
        widgets_added_after_their_selection::<SegmentedControl>(
            &mut headless_app(),
            frame_between,
            segment_texts,
        );
    }
}

#[test]
fn a_segmented_control_keeps_the_segments_of_kept_items_and_a_child_of_the_app_through_a_swap() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let before = segments_of(&app, control);
    let own = app.world_mut().spawn(ChildOf(control)).id();
    app.update();
    swap_items(&mut app, control, &["Manual"], &["New"]);
    let after = segments_of(&app, control);
    assert_eq!(segment_texts(&app, control), ["Auto", "Off", "New"]);
    assert_eq!(after[..2], [before[0], before[2]]);
    assert!(app.world().get_entity(before[1]).is_err());
    assert!(app.world().get_entity(own).is_ok());
    assert_eq!(selected_segments(&app, control), ["Auto"]);
}

#[test]
fn a_segmented_control_over_items_that_are_gone_shows_nothing_and_recovers() {
    points_a_live_selection_at_items_that_are_gone(
        "segmented control",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let control = app
                .world_mut()
                .spawn((
                    SegmentedControl,
                    Selection::reference(selection),
                    ChildOf(root),
                ))
                .id();
            settle_frames(app);
            control
        },
        ["p", "q", "r", "s"].map(String::from),
        |app, control| segments_of(app, control).len(),
    );
}

#[test]
fn renaming_a_shared_item_updates_the_segment_of_every_control_that_shows_it() {
    let mut app = headless_app();
    let source = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["Grid", "List"].map(Item::new)),
        )
        .id();
    let spawn = |app: &mut App, labels| {
        let control = app
            .world_mut()
            .spawn((SegmentedControl, labels, Selection::reference(source)))
            .id();
        settle(app);
        control
    };
    let first = spawn(&mut app, SegmentLabels::Shown);
    let second = spawn(&mut app, SegmentLabels::Hidden);
    let item = item_with_text(&mut app, "List");

    // A control that goes away must not stop the others from following.
    app.world_mut().entity_mut(first).despawn();
    let third = spawn(&mut app, SegmentLabels::Shown);
    app.world_mut()
        .entity_mut(item)
        .insert(ItemIcon(Handle::default()));
    settle(&mut app);
    app.world_mut().get_mut::<Item<String>>(item).unwrap().data = "Rows".into();
    settle(&mut app);

    for control in [second, third] {
        let segment = segments_of(&app, control)[1];
        assert_eq!(text_of(&app, segment), "Rows");
        assert!(icon_of(&app, segment).is_some());
        let node = app.world().get::<AccessibilityNode>(segment).unwrap();
        assert_eq!(node.label(), Some("Rows"));
    }
    let tooltip = |control| {
        let segment = segments_of(&app, control)[1];
        app.world().get::<Tooltip>(segment).map(|t| t.text.clone())
    };
    assert_eq!(tooltip(second), Some("Rows".to_owned()));
    assert_eq!(tooltip(third), None);
}

#[test]
fn a_change_of_one_item_leaves_the_segments_of_other_items_alone() {
    let mut app = headless_app();
    let control = spawn_mixed_icon_control(&mut app);
    app.world_mut()
        .entity_mut(control)
        .insert(SegmentLabels::Hidden);
    settle(&mut app);
    let grid = segments_of(&app, control)[0];
    let label = app
        .world()
        .get::<Children>(grid)
        .unwrap()
        .iter()
        .find(|c| app.world().get::<Text>(*c).is_some())
        .unwrap();
    // Hand edits stand until something makes the widget look at this segment.
    app.world_mut().get_mut::<Text>(label).unwrap().0 = "untouched".into();
    app.world_mut().get_mut::<Node>(label).unwrap().display = Display::Flex;

    let list = item_with_text(&mut app, "List");
    app.world_mut().get_mut::<Item<String>>(list).unwrap().data = "Rows".into();
    app.world_mut()
        .entity_mut(list)
        .insert(ItemIcon(Handle::default()));
    settle(&mut app);

    assert_eq!(app.world().get::<Text>(label).unwrap().0, "untouched");
    assert_eq!(label_display(&app, grid), Display::Flex);
    assert_eq!(text_of(&app, segments_of(&app, control)[1]), "Rows");
}
