//! `tab_bar` tests.

use crate::helpers::{
    NodeWrites, background, despawns_the_source_of_a_widget, headless_app,
    points_a_live_selection_at_items_that_are_gone, record_node_writes, segment_text,
    segment_texts, select_by_text, selection_labels, settle, settle_frames, spawn_tab_bar,
    swap_items, tabs_of, widgets_added_after_their_selection,
};
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Selected};
use bevy::ui_widgets::{SelectedTab, Tab, TabList, ValueChange};
use bevy_pluim::segmented_control::SegmentedControl;
use bevy_pluim::select::{Item, ItemOf, Selection, SelectionValue};
use bevy_pluim::tab_bar::{TabBar, TabBarTab};
use bevy_pluim::theme::{DEFAULT_LIGHT_THEME_COLORS, Theme};

fn child_named(app: &App, parent: Entity, name: &str) -> Entity {
    app.world()
        .entity(parent)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|c| {
            app.world()
                .get::<Name>(*c)
                .is_some_and(|n| n.as_str() == name)
        })
        .unwrap()
}

fn selected_tabs(app: &App, bar: Entity) -> Vec<String> {
    tabs_of(app, bar)
        .into_iter()
        .filter(|t| app.world().entity(*t).contains::<Selected>())
        .map(|t| segment_text(app, t))
        .collect()
}

fn selected_tab(app: &App, bar: Entity) -> Option<Entity> {
    app.world().entity(bar).get::<SelectedTab>().unwrap().0
}

fn request_tab(app: &mut App, bar: Entity, tab: Entity) {
    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: bar,
        value: Some(tab),
        is_final: true,
    });
    app.update();
    app.update();
}

#[test]
fn a_tab_bar_shows_a_tab_per_item_with_the_first_selected() {
    let mut app = headless_app();
    let bar = spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["General", "Audio", "Input"].map(Item::new)),
    );

    let tabs = tabs_of(&app, bar);
    let texts: Vec<_> = tabs.iter().map(|t| segment_text(&app, *t)).collect();
    assert_eq!(texts, ["General", "Audio", "Input"]);
    assert!(app.world().entity(bar).contains::<TabList>());
    assert!(
        tabs.iter()
            .all(|t| app.world().entity(*t).contains::<Tab>())
    );
    assert_eq!(selected_tab(&app, bar), Some(tabs[0]));
    assert_eq!(selected_tabs(&app, bar), ["General"]);
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(background(&app, bar), colors.segmented_track);
    assert_eq!(
        background(&app, child_named(&app, bar, "TabIndicator")),
        colors.segmented_selected
    );
    assert_eq!(background(&app, tabs[0]), Color::NONE);
    assert_eq!(background(&app, tabs[1]), Color::NONE);
}

#[test]
fn a_tab_the_tab_list_asks_for_becomes_the_selection() {
    let mut app = headless_app();
    let bar = spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["General", "Audio", "Input"].map(Item::new)),
    );
    let tabs = tabs_of(&app, bar);

    request_tab(&mut app, bar, tabs[2]);

    assert_eq!(selection_labels(&app, bar), ["Input"]);
    assert_eq!(selected_tab(&app, bar), Some(tabs[2]));
    assert_eq!(selected_tabs(&app, bar), ["Input"]);
    let colors = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(background(&app, tabs[0]), Color::NONE);
    assert_eq!(background(&app, tabs[2]), Color::NONE);
    assert_eq!(
        background(&app, child_named(&app, bar, "TabIndicator")),
        colors.segmented_selected
    );
}

#[test]
fn a_tab_bar_follows_a_selection_it_refers_to() {
    let mut app = headless_app();
    let selection = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["Dark", "Light"].map(Item::new)),
        )
        .id();
    let bar = spawn_tab_bar(&mut app, Selection::reference(selection));
    let tabs = tabs_of(&app, bar);
    assert_eq!(selected_tabs(&app, bar), ["Dark"]);

    request_tab(&mut app, bar, tabs[1]);
    assert_eq!(selection_labels(&app, selection), ["Light"]);
    assert_eq!(selected_tabs(&app, bar), ["Light"]);

    select_by_text(&mut app, selection, "Dark");
    assert_eq!(selected_tab(&app, bar), Some(tabs[0]));
    assert_eq!(selected_tabs(&app, bar), ["Dark"]);
}

#[test]
fn a_tab_is_named_after_its_item_to_a_screen_reader() {
    let mut app = headless_app();
    let bar = spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["General", "Audio"].map(Item::new)),
    );
    let tabs = tabs_of(&app, bar);

    let bar_node = app.world().entity(bar).get::<AccessibilityNode>().unwrap();
    assert_eq!(bar_node.role(), accesskit::Role::TabList);
    let node = app
        .world()
        .entity(tabs[1])
        .get::<AccessibilityNode>()
        .unwrap();
    assert_eq!(node.role(), accesskit::Role::Tab);
    assert_eq!(node.label(), Some("Audio"));
}

#[test]
fn a_hidden_tab_bar_gives_its_tabs_tab_index_minus_one_until_shown() {
    let mut app = headless_app();
    let bar = spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["General", "Audio", "Input"].map(Item::new)),
    );
    let tabs = tabs_of(&app, bar);
    let panel = app.world().entity(bar).get::<ChildOf>().unwrap().parent();
    let indices = |app: &App| -> Vec<i32> {
        tabs.iter()
            .map(|t| app.world().entity(*t).get::<TabIndex>().unwrap().0)
            .collect()
    };
    let set_display = |app: &mut App, display: Display| {
        app.world_mut()
            .entity_mut(panel)
            .get_mut::<Node>()
            .unwrap()
            .display = display;
        app.update();
        app.update();
    };
    assert_eq!(indices(&app), [0, -1, -1]);

    set_display(&mut app, Display::None);
    assert_eq!(indices(&app), [-1, -1, -1]);
    request_tab(&mut app, bar, tabs[1]);
    assert_eq!(indices(&app), [-1, -1, -1]);
    set_display(&mut app, Display::Flex);
    assert_eq!(indices(&app), [-1, 0, -1]);

    app.world_mut().entity_mut(bar).insert(Visibility::Hidden);
    app.update();
    app.update();
    assert_eq!(indices(&app), [-1, -1, -1]);
    app.world_mut()
        .entity_mut(bar)
        .insert(Visibility::Inherited);
    app.update();
    app.update();
    assert_eq!(indices(&app), [-1, 0, -1]);
}

#[test]
fn a_quiet_tab_bar_is_not_revisited_and_a_change_to_its_tabs_or_focus_is() {
    let mut app = headless_app();
    let bar = spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["General", "Audio", "Input"].map(Item::new)),
    );
    let tabs = tabs_of(&app, bar);
    let index = |app: &App, tab: Entity| app.world().entity(tab).get::<TabIndex>().unwrap().0;

    // Plant a wrong index without marking it changed: a quiet frame must leave it alone.
    app.world_mut()
        .entity_mut(tabs[2])
        .get_mut::<TabIndex>()
        .unwrap()
        .bypass_change_detection()
        .0 = 0;
    app.update();
    app.update();
    assert_eq!(index(&app, tabs[2]), 0, "an idle bar was looked at");

    app.world_mut()
        .insert_resource(InputFocus::from_entity(tabs[1]));
    app.update();
    app.update();
    assert_eq!(
        tabs.iter().map(|t| index(&app, *t)).collect::<Vec<_>>(),
        [-1, 0, -1]
    );

    app.world_mut().insert_resource(InputFocus::default());
    app.update();
    app.update();
    assert_eq!(
        tabs.iter().map(|t| index(&app, *t)).collect::<Vec<_>>(),
        [0, -1, -1]
    );

    app.world_mut()
        .entity_mut(tabs[0])
        .insert(InteractionDisabled);
    app.update();
    app.update();
    assert!(app.world().get::<TabIndex>(tabs[0]).is_none());
    assert_eq!([index(&app, tabs[1]), index(&app, tabs[2])], [0, -1]);
    app.world_mut()
        .entity_mut(tabs[0])
        .remove::<InteractionDisabled>();
    app.update();
    app.update();
    assert_eq!(
        tabs.iter().map(|t| index(&app, *t)).collect::<Vec<_>>(),
        [0, -1, -1]
    );
}

#[test]
fn changing_an_items_text_updates_its_tab_in_place() {
    let mut app = headless_app();
    let bar = spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["General", "Audio", "Input"].map(Item::new)),
    );
    let tabs = tabs_of(&app, bar);
    let item = app
        .world()
        .entity(tabs[1])
        .get::<TabBarTab>()
        .unwrap()
        .item();

    app.world_mut()
        .entity_mut(item)
        .get_mut::<Item<String>>()
        .unwrap()
        .data = "Sound".into();
    for _ in 0..3 {
        app.update();
    }

    assert_eq!(tabs_of(&app, bar), tabs);
    let texts: Vec<_> = tabs.iter().map(|t| segment_text(&app, *t)).collect();
    assert_eq!(texts, ["General", "Sound", "Input"]);
}

#[test]
fn a_tab_goes_when_its_item_loses_its_string_and_comes_back_with_it() {
    let mut app = headless_app();
    let bar = spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["General", "Audio"].map(Item::new)),
    );
    let tabs = tabs_of(&app, bar);
    let item = app.world().get::<TabBarTab>(tabs[0]).unwrap().item();

    app.world_mut().entity_mut(item).remove::<Item<String>>();
    settle_frames(&mut app);
    assert_eq!(tabs_of(&app, bar), tabs[1..]);
    assert_eq!(selected_tab(&app, bar), None);

    app.world_mut().entity_mut(item).insert(Item::new("Back"));
    settle_frames(&mut app);
    let back = tabs_of(&app, bar);
    assert_eq!(back[1..], tabs[1..]);
    assert_eq!(segment_text(&app, back[0]), "Back");
    assert_eq!(selected_tab(&app, bar), Some(back[0]));
}

#[test]
fn an_item_inserted_in_the_middle_puts_its_tab_there() {
    let mut app = headless_app();
    let bar = spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["General", "Audio", "Input"].map(Item::new)),
    );
    let before = tabs_of(&app, bar);

    let new = app.world_mut().spawn(Item::new("Video")).id();
    app.world_mut()
        .entity_mut(bar)
        .insert_related::<ItemOf>(1, &[new]);
    for _ in 0..3 {
        app.update();
    }

    let tabs = tabs_of(&app, bar);
    let texts: Vec<_> = tabs.iter().map(|t| segment_text(&app, *t)).collect();
    assert_eq!(texts, ["General", "Video", "Audio", "Input"]);
    assert_eq!(
        [tabs[0], tabs[2], tabs[3]],
        [before[0], before[1], before[2]]
    );
}

#[test]
fn reordering_items_reorders_their_tabs() {
    let mut app = headless_app();
    let bar = spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["General", "Audio", "Input"].map(Item::new)),
    );
    let before = tabs_of(&app, bar);
    let last = app
        .world()
        .entity(before[2])
        .get::<TabBarTab>()
        .unwrap()
        .item();

    app.world_mut()
        .entity_mut(bar)
        .insert_related::<ItemOf>(0, &[last]);
    for _ in 0..3 {
        app.update();
    }

    assert_eq!(tabs_of(&app, bar), [before[2], before[0], before[1]]);
}

#[test]
fn a_tab_bar_is_cleared_when_the_source_behind_its_selection_is_despawned() {
    despawns_the_source_of_a_widget(
        "tab bar",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let bar = app
                .world_mut()
                .spawn((TabBar, Selection::reference(selection), ChildOf(root)))
                .id();
            settle_frames(app);
            bar
        },
        ["p", "q", "r"].map(String::from),
        |app, bar| tabs_of(app, bar).len(),
    );
}

#[test]
fn a_tab_bar_follows_only_the_selection_it_draws_from() {
    let mut app = headless_app();
    let items = || ["General", "Audio", "Input"].map(Item::new);
    let first = spawn_tab_bar(
        &mut app,
        Selection::builder().one().build_with_items(items()),
    );
    let second = spawn_tab_bar(
        &mut app,
        Selection::builder().one().build_with_items(items()),
    );
    let root = app.world().get::<ChildOf>(first).unwrap().parent();
    let shared = app
        .world_mut()
        .spawn((TabBar, Selection::reference(first), ChildOf(root)))
        .id();
    settle(&mut app);
    let tab_item = |app: &App, bar: Entity, i: usize| {
        app.world()
            .get::<TabBarTab>(tabs_of(app, bar)[i])
            .unwrap()
            .item()
    };
    let wanted = tab_item(&app, first, 2);

    // Knock the second bar's `SelectedTab` out of step without a selection change.
    app.world_mut().entity_mut(second).insert(SelectedTab(None));
    settle(&mut app);
    assert_eq!(selected_tab(&app, second), None);

    app.world_mut()
        .entity_mut(first)
        .insert(Selection::Value(SelectionValue::One(wanted)));
    settle(&mut app);
    assert_eq!(selected_tab(&app, first), Some(tabs_of(&app, first)[2]));
    assert_eq!(selected_tab(&app, shared), Some(tabs_of(&app, shared)[2]));
    assert_eq!(
        selected_tab(&app, second),
        None,
        "the independent bar is not looked at"
    );

    let own = tab_item(&app, second, 1);
    app.world_mut()
        .entity_mut(second)
        .insert(Selection::Value(SelectionValue::One(own)));
    settle(&mut app);
    assert_eq!(selected_tab(&app, second), Some(tabs_of(&app, second)[1]));
}

#[test]
fn a_tab_bar_added_after_its_selection_shows_its_tabs() {
    for frame_between in [true, false] {
        widgets_added_after_their_selection::<TabBar>(
            &mut headless_app(),
            frame_between,
            |app, bar| {
                tabs_of(app, bar)
                    .into_iter()
                    .map(|tab| segment_text(app, tab))
                    .collect()
            },
        );
    }
}

#[test]
fn a_tab_bar_keeps_the_tabs_of_kept_items_and_a_child_of_the_app_through_a_swap() {
    let mut app = headless_app();
    let bar = spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["General", "Audio", "Input"].map(Item::new)),
    );
    let before = tabs_of(&app, bar);
    let own = app.world_mut().spawn(ChildOf(bar)).id();
    app.update();
    swap_items(&mut app, bar, &["Audio"], &["New"]);
    let after = tabs_of(&app, bar);
    let texts: Vec<_> = after.iter().map(|t| segment_text(&app, *t)).collect();
    assert_eq!(texts, ["General", "Input", "New"]);
    assert_eq!(after[..2], [before[0], before[2]]);
    assert!(app.world().get_entity(before[1]).is_err());
    assert!(app.world().get_entity(own).is_ok());
    assert_eq!(selected_tabs(&app, bar), ["General"]);
}

#[test]
fn thousands_of_tabs_and_segments_are_built_and_reordered_in_item_order() {
    const COUNT: usize = 3_000;
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let names: Vec<String> = (0..COUNT).map(|i| format!("Item {i}")).collect();
    let bar = app
        .world_mut()
        .spawn((
            TabBar,
            Selection::builder()
                .one()
                .build_with_items(names.clone().into_iter().map(Item::new)),
            ChildOf(root),
        ))
        .id();
    let control = app
        .world_mut()
        .spawn((
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(names.clone().into_iter().map(Item::new)),
            ChildOf(root),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let texts: Vec<_> = tabs_of(&app, bar)
        .iter()
        .map(|t| segment_text(&app, *t))
        .collect();
    assert_eq!(texts, names);
    assert_eq!(segment_texts(&app, control), names);
    let before = tabs_of(&app, bar);
    let first = app
        .world()
        .entity(before[0])
        .get::<TabBarTab>()
        .unwrap()
        .item();
    let new = app.world_mut().spawn(Item::new("Front")).id();
    app.world_mut()
        .entity_mut(bar)
        .insert_related::<ItemOf>(0, &[new]);
    for _ in 0..3 {
        app.update();
    }
    let after = tabs_of(&app, bar);
    assert_eq!(after.len(), COUNT + 1);
    assert_eq!(segment_text(&app, after[0]), "Front");
    assert_eq!(after[1..], before[..]);
    assert_eq!(
        app.world()
            .entity(after[1])
            .get::<TabBarTab>()
            .unwrap()
            .item(),
        first
    );
}

#[test]
fn restyling_a_tab_bar_without_a_visible_change_does_not_write_any_node() {
    let mut app = headless_app();
    let bar = spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["General", "Audio", "Input"].map(Item::new)),
    );
    settle(&mut app);
    app.init_resource::<NodeWrites>();
    app.add_systems(Last, record_node_writes);
    settle(&mut app);
    app.world_mut()
        .get_resource_mut::<NodeWrites>()
        .unwrap()
        .0
        .clear();

    let selection = app.world().get::<Selection>(bar).unwrap().clone();
    app.world_mut().entity_mut(bar).insert(selection);
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_changed();
    settle(&mut app);
    let writes = &app.world().get_resource::<NodeWrites>().unwrap().0;
    assert!(writes.is_empty(), "nodes written again: {writes:?}");
}

#[test]
fn a_tab_bar_over_items_that_are_gone_shows_nothing_and_recovers() {
    points_a_live_selection_at_items_that_are_gone(
        "tab bar",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let bar = app
                .world_mut()
                .spawn((TabBar, Selection::reference(selection), ChildOf(root)))
                .id();
            settle_frames(app);
            bar
        },
        ["p", "q", "r", "s"].map(String::from),
        |app, bar| tabs_of(app, bar).len(),
    );
}

/// Paints every part of `bar` red, so a restyle of it shows.
fn paint_red(app: &mut App, bar: Entity) -> (Vec<Entity>, Vec<Entity>) {
    let red = Color::srgb(1.0, 0.0, 0.0);
    let tabs = tabs_of(app, bar);
    let mut backgrounds = tabs.clone();
    backgrounds.extend([bar, child_named(app, bar, "TabIndicator")]);
    let labels: Vec<_> = tabs
        .iter()
        .map(|t| app.world().get::<Children>(*t).unwrap()[0])
        .collect();
    for &entity in &backgrounds {
        app.world_mut()
            .entity_mut(entity)
            .insert(BackgroundColor(red));
    }
    for &label in &labels {
        app.world_mut().entity_mut(label).insert(TextColor(red));
    }
    (backgrounds, labels)
}

fn assert_still_red(app: &App, (backgrounds, labels): &(Vec<Entity>, Vec<Entity>)) {
    let red = Color::srgb(1.0, 0.0, 0.0);
    for &entity in backgrounds {
        assert_eq!(background(app, entity), red);
    }
    for &label in labels {
        assert_eq!(app.world().get::<TextColor>(label).unwrap().0, red);
    }
}

fn two_tab_bars(app: &mut App) -> (Entity, Entity) {
    let spawn = |app: &mut App| {
        spawn_tab_bar(
            app,
            Selection::builder()
                .one()
                .build_with_items(["General", "Audio"].map(Item::new)),
        )
    };
    let bars = (spawn(app), spawn(app));
    settle(app);
    bars
}

#[test]
fn replacing_one_bars_selection_restyles_only_that_bar() {
    let mut app = headless_app();
    let (first, second) = two_tab_bars(&mut app);
    let painted_first = paint_red(&mut app, first);
    let painted_second = paint_red(&mut app, second);

    let tab = tabs_of(&app, first)[1];
    let wanted = app.world().get::<TabBarTab>(tab).unwrap().item();
    app.world_mut()
        .entity_mut(first)
        .insert(Selection::Value(SelectionValue::One(wanted)));
    settle(&mut app);

    let colors = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(background(&app, first), colors.segmented_track);
    let label = painted_first.1[1];
    assert_eq!(
        app.world().get::<TextColor>(label).unwrap().0,
        colors.segmented_selected_text
    );
    assert_still_red(&app, &painted_second);
}

#[test]
fn hovering_a_tab_restyles_only_its_bar() {
    let mut app = headless_app();
    let (first, second) = two_tab_bars(&mut app);
    let painted_first = paint_red(&mut app, first);
    let painted_second = paint_red(&mut app, second);

    let tab = tabs_of(&app, first)[1];
    app.world_mut().entity_mut(tab).insert(Hovered(true));
    // A whole frame lets picking clear the hand-set hover.
    app.world_mut().run_schedule(Update);

    let colors = DEFAULT_LIGHT_THEME_COLORS;
    assert_eq!(background(&app, first), colors.segmented_track);
    assert_eq!(
        app.world().get::<TextColor>(painted_first.1[1]).unwrap().0,
        colors.text_primary
    );
    assert_eq!(
        background(&app, child_named(&app, first, "TabIndicator")),
        colors.segmented_selected
    );
    for tab in tabs_of(&app, first) {
        assert_eq!(background(&app, tab), Color::NONE);
    }
    assert_still_red(&app, &painted_second);
}

#[test]
fn renaming_a_shared_item_updates_the_tab_of_every_bar_that_shows_it() {
    let mut app = headless_app();
    let source = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["General", "Audio"].map(Item::new)),
        )
        .id();
    let first = spawn_tab_bar(&mut app, Selection::reference(source));
    let second = spawn_tab_bar(&mut app, Selection::reference(source));
    settle(&mut app);
    let item = app
        .world()
        .get::<TabBarTab>(tabs_of(&app, first)[1])
        .unwrap()
        .item();

    // A tab that goes away must not stop the others from following.
    app.world_mut().entity_mut(first).despawn();
    let third = spawn_tab_bar(&mut app, Selection::reference(source));
    settle(&mut app);
    app.world_mut().get_mut::<Item<String>>(item).unwrap().data = "Sound".into();
    settle(&mut app);

    for bar in [second, third] {
        let tabs = tabs_of(&app, bar);
        let texts: Vec<_> = tabs.iter().map(|t| segment_text(&app, *t)).collect();
        assert_eq!(texts, ["General", "Sound"]);
        let node = app.world().get::<AccessibilityNode>(tabs[1]).unwrap();
        assert_eq!(node.label(), Some("Sound"));
    }
}
