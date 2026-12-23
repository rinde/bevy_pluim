//! `filter_chips` tests.

use crate::helpers::{
    accessibility_changed_at, accessibility_node_of, activate, background, chip_views,
    despawns_the_source_of_a_widget, five, headless_app,
    points_a_live_selection_at_items_that_are_gone, replaces_a_source_by_an_empty_one,
    reset_accessibility_node, settle, settle_frames, spawn_chips, three_chips, toggle_theme,
};
use bevy::input_focus::InputFocus;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy_pluim::filter_chips::{Chip, ChipRefs, ChipView, FilterChips};
use bevy_pluim::select::{Item, ItemOf, ItemValues, ItemsRef, Selection, SelectionValue};
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, Theme};

fn chip_texts(app: &App, view: Entity) -> (String, String) {
    let refs = app.world().entity(view).get::<ChipRefs>().unwrap();
    let text = |e: Entity| app.world().entity(e).get::<Text>().unwrap().0.clone();
    (text(refs.label()), text(refs.count()))
}

#[test]
fn filter_chips_show_a_chip_per_item_with_label_and_count_and_the_first_active() {
    let mut app = headless_app();
    let (_, chips) = spawn_chips(&mut app, three_chips());
    let views = chip_views(&app, chips);
    assert_eq!(views.len(), 3);
    assert_eq!(chip_texts(&app, views[0]), ("All".into(), "4".into()));
    assert_eq!(
        chip_texts(&app, views[2]),
        ("Problems".into(), String::new())
    );

    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert_eq!(background(&app, views[0]), colors.chip_on);
    assert_eq!(background(&app, views[1]), Color::NONE);
    let label = app
        .world()
        .entity(views[0])
        .get::<ChipRefs>()
        .unwrap()
        .label();
    let ink = app.world().entity(label).get::<TextColor>().unwrap().0;
    assert_eq!(ink, colors.chip_on_ink);
}

#[test]
fn activating_a_chip_selects_it_and_fills_it() {
    let mut app = headless_app();
    let (_, chips) = spawn_chips(&mut app, three_chips());
    let views = chip_views(&app, chips);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();

    activate(&mut app, views[1]);

    let selection = app.world().entity(chips).get::<Selection>().unwrap();
    let item = app
        .world()
        .entity(views[1])
        .get::<ChipView>()
        .unwrap()
        .item();
    assert_eq!(selection.as_selection().unwrap().single(), Some(item));
    assert_eq!(background(&app, views[1]), colors.chip_on);
    assert_eq!(background(&app, views[0]), Color::NONE);

    activate(&mut app, views[1]);
    assert_eq!(background(&app, views[1]), colors.chip_on);
}

#[test]
fn activating_the_active_chip_leaves_the_selection_unchanged() {
    let mut app = headless_app();
    let (_, chips) = spawn_chips(&mut app, three_chips());
    let views = chip_views(&app, chips);
    let before = app
        .world()
        .entity(chips)
        .get::<Selection>()
        .unwrap()
        .clone();

    activate(&mut app, views[0]);

    let after = app.world().entity(chips).get::<Selection>().unwrap();
    assert_eq!(*after, before);
}

#[test]
fn updating_the_count_of_an_item_changes_the_text_of_its_chip_without_respawning_it() {
    let mut app = headless_app();
    let (_, chips) = spawn_chips(&mut app, three_chips());
    let views = chip_views(&app, chips);
    let item = app
        .world()
        .entity(views[2])
        .get::<ChipView>()
        .unwrap()
        .item();

    app.world_mut()
        .entity_mut(item)
        .get_mut::<Item<Chip>>()
        .unwrap()
        .data
        .count = Some(7);
    app.update();
    assert_eq!(chip_texts(&app, views[2]), ("Problems".into(), "7".into()));

    app.world_mut()
        .entity_mut(item)
        .get_mut::<Item<Chip>>()
        .unwrap()
        .data
        .count = None;
    app.update();
    assert_eq!(chip_views(&app, chips), views);
    assert_eq!(
        chip_texts(&app, views[2]),
        ("Problems".into(), String::new())
    );
}

#[test]
fn adding_and_removing_items_adds_and_removes_chips() {
    let mut app = headless_app();
    let (_, chips) = spawn_chips(&mut app, three_chips());
    let items = app.world().entity(chips).get::<ItemValues>().unwrap();
    let removed = items[1];

    app.world_mut().entity_mut(removed).despawn();
    app.world_mut().spawn((
        Item {
            data: Chip::new("New"),
        },
        ItemOf(chips),
    ));
    app.update();
    app.update();

    let texts = chip_views(&app, chips)
        .into_iter()
        .map(|view| chip_texts(&app, view).0)
        .collect::<Vec<_>>();
    assert_eq!(texts, ["All", "Problems", "New"]);
}

#[test]
fn filter_chips_share_a_selection_by_reference() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let selection = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(three_chips().map(|data| Item { data })),
        )
        .id();
    let chips = app
        .world_mut()
        .spawn((FilterChips, Selection::reference(selection), ChildOf(root)))
        .id();
    app.update();
    app.update();
    app.update();
    let views = chip_views(&app, chips);
    assert_eq!(views.len(), 3);

    activate(&mut app, views[2]);

    let item = app
        .world()
        .entity(views[2])
        .get::<ChipView>()
        .unwrap()
        .item();
    let selected = app.world().entity(selection).get::<Selection>().unwrap();
    assert_eq!(selected.as_selection().unwrap().single(), Some(item));
}

#[test]
fn a_theme_change_restyles_the_chips() {
    let mut app = headless_app();
    let (_, chips) = spawn_chips(&mut app, three_chips());
    let views = chip_views(&app, chips);

    toggle_theme(&mut app);
    app.update();

    assert_eq!(
        background(&app, views[0]),
        DEFAULT_DARK_THEME_COLORS.chip_on
    );
    let border = app.world().entity(views[1]).get::<BorderColor>().unwrap();
    assert_eq!(border.top, DEFAULT_DARK_THEME_COLORS.chip_border);
}

#[test]
fn filter_chips_do_not_look_at_their_chips_in_a_frame_without_a_change() {
    let mut app = headless_app();
    let (_, chips) = spawn_chips(&mut app, three_chips());
    let views = chip_views(&app, chips);
    let item = app.world().get::<ChipView>(views[1]).unwrap().item();

    // Break the children by hand: a frame with nothing to react to must leave it alone.
    app.world_mut().entity_mut(views[1]).despawn();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(chip_views(&app, chips).len(), 2);

    app.world_mut()
        .get_mut::<Item<Chip>>(item)
        .unwrap()
        .set_changed();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(chip_views(&app, chips).len(), 3);
}

fn break_chips(app: &mut App, chips: Entity) -> Entity {
    let views = chip_views(app, chips);
    let item = app.world().get::<ChipView>(views[1]).unwrap().item();
    app.world_mut().entity_mut(views[1]).despawn();
    item
}

#[test]
fn a_change_to_one_chips_source_leaves_independent_chips_alone() {
    let mut app = headless_app();
    let (_, first) = spawn_chips(&mut app, three_chips());
    let (_, second) = spawn_chips(&mut app, three_chips());
    let item = break_chips(&mut app, first);
    break_chips(&mut app, second);
    settle(&mut app);
    assert_eq!(chip_views(&app, first).len(), 2);
    assert_eq!(chip_views(&app, second).len(), 2);

    app.world_mut()
        .get_mut::<Item<Chip>>(item)
        .unwrap()
        .set_changed();
    settle(&mut app);
    assert_eq!(
        chip_views(&app, first).len(),
        3,
        "the changed source rebuilds"
    );
    assert_eq!(
        chip_views(&app, second).len(),
        2,
        "an independent one is not looked at"
    );
}

#[test]
fn chips_sharing_a_selection_or_items_are_all_rebuilt_by_a_change_to_the_source() {
    let mut app = headless_app();
    let (root, first) = spawn_chips(&mut app, three_chips());
    let (_, other) = spawn_chips(&mut app, three_chips());
    let shared = app
        .world_mut()
        .spawn((FilterChips, Selection::reference(first), ChildOf(root)))
        .id();
    let over_items = app
        .world_mut()
        .spawn((
            FilterChips,
            Selection::Value(SelectionValue::ZeroOrOne(None)),
            ItemsRef(first),
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    for chips in [first, shared, over_items, other] {
        assert_eq!(chip_views(&app, chips).len(), 3);
    }
    let item = break_chips(&mut app, first);
    break_chips(&mut app, shared);
    break_chips(&mut app, over_items);
    break_chips(&mut app, other);
    settle(&mut app);

    app.world_mut()
        .get_mut::<Item<Chip>>(item)
        .unwrap()
        .set_changed();
    settle(&mut app);
    for chips in [first, shared, over_items] {
        assert_eq!(chip_views(&app, chips).len(), 3);
    }
    assert_eq!(chip_views(&app, other).len(), 2);

    app.world_mut().spawn((
        Item {
            data: Chip::new("Extra"),
        },
        ItemOf(first),
    ));
    settle(&mut app);
    for chips in [first, shared, over_items] {
        assert_eq!(chip_views(&app, chips).len(), 4);
    }
    assert_eq!(chip_views(&app, other).len(), 2);
}

#[test]
fn replacing_the_items_ref_moves_the_chips_to_the_new_source_and_removals_are_seen() {
    let mut app = headless_app();
    let (root, first) = spawn_chips(&mut app, three_chips());
    let (_, second) = spawn_chips(&mut app, [Chip::new("X"), Chip::new("Y"), Chip::new("Z")]);
    let over = app
        .world_mut()
        .spawn((
            FilterChips,
            Selection::Value(SelectionValue::ZeroOrOne(None)),
            ItemsRef(first),
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    let texts = |app: &App| -> Vec<String> {
        chip_views(app, over)
            .into_iter()
            .map(|v| chip_texts(app, v).0)
            .collect()
    };
    assert_eq!(texts(&app), ["All", "Running", "Problems"]);

    app.world_mut().entity_mut(over).insert(ItemsRef(second));
    settle(&mut app);
    assert_eq!(texts(&app), ["X", "Y", "Z"]);

    let old_item = app
        .world()
        .get::<ChipView>(chip_views(&app, first)[0])
        .unwrap()
        .item();
    app.world_mut().entity_mut(old_item).despawn();
    settle(&mut app);
    assert_eq!(texts(&app), ["X", "Y", "Z"]);
    assert_eq!(chip_views(&app, first).len(), 2);

    let new_item = app
        .world()
        .get::<ChipView>(chip_views(&app, second)[2])
        .unwrap()
        .item();
    app.world_mut().entity_mut(new_item).despawn();
    settle(&mut app);
    assert_eq!(texts(&app), ["X", "Y"]);
    assert_eq!(chip_views(&app, second).len(), 2);

    let kept = app
        .world()
        .get::<ChipView>(chip_views(&app, second)[0])
        .unwrap()
        .item();
    app.world_mut().entity_mut(kept).remove::<Item<Chip>>();
    settle(&mut app);
    assert_eq!(texts(&app), ["Y"]);
    assert_eq!(chip_views(&app, second).len(), 1);
}

#[test]
fn a_pending_selection_is_repaired_when_its_items_arrive_and_the_chips_follow() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let chips = app
        .world_mut()
        .spawn((
            FilterChips,
            Selection::builder()
                .one()
                .build_with_items(std::iter::empty::<Item<Chip>>()),
            ChildOf(root),
        ))
        .id();
    let other = app
        .world_mut()
        .spawn((
            FilterChips,
            Selection::builder().one().build_with_items([Item {
                data: Chip::new("Only"),
            }]),
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    assert!(chip_views(&app, chips).is_empty());
    let other_before = chip_views(&app, other);
    assert_eq!(other_before.len(), 1);
    app.world_mut().entity_mut(other_before[0]).despawn();

    app.world_mut().spawn((
        Item {
            data: Chip::new("First"),
        },
        ItemOf(chips),
    ));
    settle(&mut app);
    let views = chip_views(&app, chips);
    assert_eq!(views.len(), 1);
    assert_eq!(chip_texts(&app, views[0]).0, "First");
    let selected = app
        .world()
        .get::<Selection>(chips)
        .unwrap()
        .as_selection()
        .unwrap()
        .single();
    assert_eq!(
        selected,
        Some(app.world().get::<ChipView>(views[0]).unwrap().item())
    );
    assert!(
        chip_views(&app, other).is_empty(),
        "the unrelated row is left alone"
    );
}

fn chip_label_color(app: &App, view: Entity) -> Color {
    let label = app.world().get::<ChipRefs>(view).unwrap().label();
    app.world().get::<TextColor>(label).unwrap().0
}

#[test]
fn filter_chips_restyle_only_the_rows_whose_selection_changed() {
    let mut app = headless_app();
    let (root, first) = spawn_chips(&mut app, three_chips());
    let (_, second) = spawn_chips(&mut app, three_chips());
    let shared = app
        .world_mut()
        .spawn((FilterChips, Selection::reference(first), ChildOf(root)))
        .id();
    settle(&mut app);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    let wrong = Color::srgb(1.0, 0.0, 0.0);
    let item_of = |app: &App, row: Entity, i: usize| {
        app.world()
            .get::<ChipView>(chip_views(app, row)[i])
            .unwrap()
            .item()
    };
    let wanted = item_of(&app, first, 2);

    // Knock a chip of the second row out of step without a selection change.
    let second_views = chip_views(&app, second);
    app.world_mut()
        .entity_mut(second_views[1])
        .insert(BackgroundColor(wrong));
    settle(&mut app);
    assert_eq!(background(&app, second_views[1]), wrong);

    app.world_mut()
        .entity_mut(first)
        .insert(Selection::Value(SelectionValue::One(wanted)));
    settle(&mut app);
    let first_views = chip_views(&app, first);
    let shared_views = chip_views(&app, shared);
    assert_eq!(background(&app, first_views[2]), colors.chip_on);
    assert_eq!(background(&app, first_views[0]), Color::NONE);
    assert_eq!(background(&app, shared_views[2]), colors.chip_on);
    assert_eq!(background(&app, shared_views[0]), Color::NONE);
    assert_eq!(
        background(&app, second_views[1]),
        wrong,
        "the independent row is not restyled"
    );

    let own = item_of(&app, second, 1);
    app.world_mut()
        .entity_mut(second)
        .insert(Selection::Value(SelectionValue::One(own)));
    settle(&mut app);
    assert_eq!(background(&app, second_views[1]), colors.chip_on);
}

#[test]
fn a_hover_and_an_item_edit_are_restyled_in_a_frame_where_a_selection_changed() {
    let mut app = headless_app();
    let (_, first) = spawn_chips(&mut app, three_chips());
    let (_, second) = spawn_chips(&mut app, three_chips());
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    let wrong = Color::srgb(1.0, 0.0, 0.0);
    let second_views = chip_views(&app, second);
    let wanted = app
        .world()
        .get::<ChipView>(chip_views(&app, first)[1])
        .unwrap()
        .item();
    let edited = app.world().get::<ChipView>(second_views[2]).unwrap().item();
    assert_eq!(
        chip_label_color(&app, second_views[0]),
        colors.chip_on_ink,
        "the active chip of the second row"
    );
    assert_eq!(
        chip_label_color(&app, second_views[1]),
        colors.text_secondary
    );
    app.world_mut()
        .entity_mut(second_views[0])
        .insert(BackgroundColor(wrong));

    // Only `Update` runs: `PreUpdate` would put `Hovered` back to false in an app with no pointer.
    app.world_mut()
        .entity_mut(first)
        .insert(Selection::Value(SelectionValue::One(wanted)));
    app.world_mut()
        .entity_mut(second_views[1])
        .insert(Hovered(true));
    app.world_mut()
        .get_mut::<Item<Chip>>(edited)
        .unwrap()
        .data
        .label = "Renamed".into();
    for _ in 0..3 {
        app.world_mut().run_schedule(Update);
    }

    assert_eq!(
        chip_label_color(&app, second_views[1]),
        colors.text_primary,
        "the hovered chip is restyled"
    );
    assert_eq!(chip_texts(&app, second_views[2]).0, "Renamed");
    assert_eq!(
        background(&app, second_views[0]),
        wrong,
        "a chip of the independent row that did not change is left alone"
    );
}

#[test]
fn an_item_edit_restyles_only_the_chips_of_rows_drawing_from_its_items() {
    let mut app = headless_app();
    let (root, first) = spawn_chips(&mut app, three_chips());
    let (_, second) = spawn_chips(&mut app, three_chips());
    let shared = app
        .world_mut()
        .spawn((FilterChips, Selection::reference(first), ChildOf(root)))
        .id();
    settle(&mut app);
    let wrong = Color::srgb(1.0, 0.0, 0.0);
    let item = |app: &App, row: Entity, i: usize| {
        app.world()
            .get::<ChipView>(chip_views(app, row)[i])
            .unwrap()
            .item()
    };
    let edited = item(&app, first, 2);
    let first_views = chip_views(&app, first);
    let shared_views = chip_views(&app, shared);
    let second_views = chip_views(&app, second);
    for chip in [first_views[1], shared_views[2], second_views[2]] {
        app.world_mut()
            .entity_mut(chip)
            .insert(BackgroundColor(wrong));
    }
    app.world_mut()
        .get_mut::<Item<Chip>>(edited)
        .unwrap()
        .data
        .label = "Renamed".into();
    settle(&mut app);

    assert_eq!(chip_texts(&app, first_views[2]).0, "Renamed");
    assert_eq!(chip_texts(&app, shared_views[2]).0, "Renamed");
    assert_ne!(background(&app, shared_views[2]), wrong, "shared row");
    assert_eq!(background(&app, first_views[1]), wrong, "other item");
    assert_eq!(background(&app, second_views[2]), wrong, "other source");
}

#[test]
fn filter_chips_restore_role_label_and_toggle_after_a_reset_and_follow_the_selection() {
    let mut app = headless_app();
    let (_, chips) = spawn_chips(&mut app, three_chips());
    let views = chip_views(&app, chips);
    let node = accessibility_node_of(&app, views[0]);
    assert_eq!(node.role(), accesskit::Role::RadioButton);
    assert_eq!(node.label(), Some("All 4"));
    assert_eq!(node.toggled(), Some(accesskit::Toggled::True));

    reset_accessibility_node(&mut app, views[1]);
    app.update();
    let node = accessibility_node_of(&app, views[1]);
    assert_eq!(node.role(), accesskit::Role::RadioButton);
    assert_eq!(node.label(), Some("Running 2"));
    assert_eq!(node.toggled(), Some(accesskit::Toggled::False));

    activate(&mut app, views[1]);
    app.update();
    assert_eq!(
        accessibility_node_of(&app, views[0]).toggled(),
        Some(accesskit::Toggled::False)
    );
    assert_eq!(
        accessibility_node_of(&app, views[1]).toggled(),
        Some(accesskit::Toggled::True)
    );
}

#[test]
fn filter_chips_leave_their_accessibility_nodes_alone_on_idle_frames_and_for_other_chips() {
    let mut app = headless_app();
    let (_, chips) = spawn_chips(&mut app, three_chips());
    let (_, other) = spawn_chips(&mut app, three_chips());
    let views = chip_views(&app, chips);
    let others = chip_views(&app, other);
    let all: Vec<_> = views.iter().chain(&others).copied().collect();
    let before: Vec<_> = all
        .iter()
        .map(|e| accessibility_changed_at(&app, *e))
        .collect();
    app.update();
    app.update();
    let now: Vec<_> = all
        .iter()
        .map(|e| accessibility_changed_at(&app, *e))
        .collect();
    assert_eq!(before, now, "idle frames wrote a node");

    activate(&mut app, views[2]);
    app.update();
    for e in &others {
        assert_eq!(
            accessibility_changed_at(&app, *e),
            before[all.iter().position(|a| a == e).unwrap()],
            "a chip of another widget was written"
        );
    }
    assert_eq!(
        accessibility_node_of(&app, views[2]).toggled(),
        Some(accesskit::Toggled::True)
    );
}

#[test]
fn a_structural_change_to_chips_keeps_the_views_and_the_focus_of_the_items_that_stay() {
    let mut app = headless_app();
    let (_, chips) = spawn_chips(&mut app, three_chips());
    let before = chip_views(&app, chips);
    let item_of =
        |app: &App, view: Entity| app.world().entity(view).get::<ChipView>().unwrap().item();
    let removed = item_of(&app, before[1]);
    app.world_mut()
        .insert_resource(InputFocus::from_entity(before[2]));

    app.world_mut().entity_mut(removed).despawn();
    app.world_mut().spawn((
        Item {
            data: Chip::new("New"),
        },
        ItemOf(chips),
    ));
    for _ in 0..3 {
        app.update();
    }

    let after = chip_views(&app, chips);
    assert_eq!(after.len(), 3);
    assert_eq!(after[0], before[0]);
    assert_eq!(after[1], before[2]);
    assert!(!after.contains(&before[1]));
    assert_eq!(chip_texts(&app, after[2]).0, "New");
    assert_eq!(
        app.world().get_resource::<InputFocus>().unwrap().get(),
        Some(before[2])
    );
}

#[test]
fn a_filter_chips_row_clears_and_refills_as_its_source_is_replaced_emptied_and_restored() {
    replaces_a_source_by_an_empty_one(
        "filter chips",
        |app, source| {
            let root = app.world_mut().spawn(Node::default()).id();
            let chips = app
                .world_mut()
                .spawn((
                    FilterChips,
                    Selection::builder().one().build_with_items_ref(source),
                    ChildOf(root),
                ))
                .id();
            settle_frames(app);
            chips
        },
        five(|l| Chip::new(l)),
        |app, chips| chip_views(app, chips).len(),
    );
}

#[test]
fn a_filter_chips_row_is_cleared_when_the_source_behind_its_selection_is_despawned() {
    despawns_the_source_of_a_widget(
        "filter chips",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let chips = app
                .world_mut()
                .spawn((FilterChips, Selection::reference(selection), ChildOf(root)))
                .id();
            settle_frames(app);
            chips
        },
        ["p", "q", "r"].map(Chip::new),
        |app, chips| chip_views(app, chips).len(),
    );
}

#[test]
fn a_filter_chips_row_over_items_that_are_gone_shows_nothing_and_recovers() {
    points_a_live_selection_at_items_that_are_gone(
        "filter chips",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let chips = app
                .world_mut()
                .spawn((FilterChips, Selection::reference(selection), ChildOf(root)))
                .id();
            settle_frames(app);
            chips
        },
        ["p", "q", "r", "s"].map(Chip::new),
        |app, chips| chip_views(app, chips).len(),
    );
}

#[test]
fn filter_chips_that_lose_their_selection_lose_their_chips() {
    let mut app = headless_app();
    let (_, chips) = spawn_chips(&mut app, three_chips());
    assert_eq!(chip_views(&app, chips).len(), 3);

    app.world_mut().entity_mut(chips).remove::<Selection>();
    settle_frames(&mut app);

    assert_eq!(chip_views(&app, chips).len(), 0);
}
