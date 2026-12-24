//! `select` tests.

use crate::helpers::{
    Drawn, chip_views, drawn_texts, gallery_groups, headless_app, indicator_of, item_entities_of,
    item_label, segment_text, segment_texts, segments_of, select_by_text, selected_segments,
    selection_labels, settle_frames, spawn_chips, spawn_drawn, spawn_gallery, spawn_item_source,
    spawn_segmented_control, spawn_tab_bar, spawn_toolbar, tabs_of, three_chips, toolbar_buttons,
};
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::reflect::structs::Struct;
use bevy_pluim::color_palette::ColorPalette;
use bevy_pluim::filter_chips::ChipView;
use bevy_pluim::gallery::GalleryCardView;
use bevy_pluim::list::List;
use bevy_pluim::segmented_control::{Segment, SegmentIndicator, SegmentedControl};
use bevy_pluim::select::{
    Item, ItemOf, ItemValues, ItemsRef, Selection, SelectionBuilder, SelectionBuilderWithValue,
    SelectionParam, SelectionValue,
};
use bevy_pluim::tab_bar::{TabBar, TabBarTab};
use bevy_pluim::toolbar::{ToolbarButton, ToolbarStyle};

#[test]
fn a_one_and_a_one_or_more_selection_are_repaired_when_their_items_arrive_later() {
    let mut app = headless_app();
    let one = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(Vec::<Item<String>>::new()),
        )
        .id();
    let one_or_more = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one_or_more()
                .build_with_items(Vec::<Item<String>>::new()),
        )
        .id();
    for _ in 0..3 {
        app.update();
    }

    let first_of_one = app.world_mut().spawn((Item::new("a"), ItemOf(one))).id();
    let first_of_many = app
        .world_mut()
        .spawn((Item::new("b"), ItemOf(one_or_more)))
        .id();
    app.world_mut().spawn((Item::new("c"), ItemOf(one)));
    app.world_mut().spawn((Item::new("d"), ItemOf(one_or_more)));
    for _ in 0..3 {
        app.update();
    }

    assert_eq!(
        app.world().entity(one).get::<Selection>(),
        Some(&Selection::Value(SelectionValue::One(first_of_one)))
    );
    assert_eq!(
        app.world().entity(one_or_more).get::<Selection>(),
        Some(&Selection::Value(SelectionValue::OneOrMore(
            std::iter::once(first_of_many).collect()
        )))
    );
}

#[test]
fn a_selection_ref_to_a_value_resolves_to_its_holder() {
    let mut app = headless_app();
    let holder = app
        .world_mut()
        .spawn(Selection::Value(SelectionValue::ZeroOrOne(None)))
        .id();
    let reference = app.world_mut().spawn(Selection::Ref(holder)).id();
    app.update();
    let got = app
        .world_mut()
        .run_system_once(move |param: SelectionParam| {
            (
                param.get_ref(reference),
                param.get_with_ref(reference).map(|(e, _)| e),
            )
        })
        .unwrap();
    assert_eq!(got, (Some(holder), Some(holder)));
}

#[test]
fn a_selection_ref_to_an_entity_without_a_selection_resolves_to_nothing() {
    let mut app = headless_app();
    let target = app.world_mut().spawn_empty().id();
    let reference = app.world_mut().spawn((Selection::Ref(target), Marker)).id();
    app.update();
    assert_eq!(
        resolve_marked(&mut app, reference),
        (None, false, None, false)
    );
}

#[test]
fn a_selection_ref_to_a_despawned_entity_resolves_to_nothing() {
    let mut app = headless_app();
    let target = app.world_mut().spawn_empty().id();
    app.world_mut().despawn(target);
    let reference = app.world_mut().spawn((Selection::Ref(target), Marker)).id();
    app.update();
    assert_eq!(
        resolve_marked(&mut app, reference),
        (None, false, None, false)
    );
}

#[test]
fn a_selection_ref_to_itself_resolves_to_nothing() {
    let mut app = headless_app();
    let reference = app.world_mut().spawn(Marker).id();
    app.world_mut()
        .entity_mut(reference)
        .insert(Selection::Ref(reference));
    app.update();
    assert_eq!(
        resolve_marked(&mut app, reference),
        (None, false, None, false)
    );
}

#[test]
fn a_selection_ref_chain_is_not_followed() {
    let mut app = headless_app();
    let holder = app
        .world_mut()
        .spawn(Selection::Value(SelectionValue::ZeroOrOne(None)))
        .id();
    let middle = app.world_mut().spawn(Selection::Ref(holder)).id();
    let first = app.world_mut().spawn((Selection::Ref(middle), Marker)).id();
    app.update();
    assert_eq!(resolve_marked(&mut app, first), (None, false, None, false));
    let middle_ref = app
        .world_mut()
        .run_system_once(move |param: SelectionParam| param.get_ref(middle))
        .unwrap();
    assert_eq!(middle_ref, Some(holder));
}

#[derive(Component)]
struct Marker;

/// [`resolve_selection`] over the `Marker` entity only, so `single` sees one.
fn resolve_marked(app: &mut App, entity: Entity) -> (Option<Entity>, bool, Option<Entity>, bool) {
    app.world_mut()
        .run_system_once(move |param: SelectionParam<With<Marker>>| {
            (
                param.iter().next().map(|(holder, _)| holder),
                param.single().is_ok(),
                param.get_ref(entity),
                param.get_with_ref(entity).is_some(),
            )
        })
        .unwrap()
}

fn observers_of(app: &mut App, entity: Entity) -> usize {
    app.world_mut()
        .query::<&Observer>()
        .iter(app.world())
        .filter(|observer| observer.descriptor().entities().contains(&entity))
        .count()
}

#[test]
fn a_segmented_control_or_tab_bar_puts_no_observer_on_shared_items() {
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
    app.update();
    let before = observers_of(&mut app, selection);

    let control = app
        .world_mut()
        .spawn((
            SegmentedControl,
            Selection::reference(selection),
            ChildOf(root),
        ))
        .id();
    let bar = app
        .world_mut()
        .spawn((TabBar, Selection::reference(selection), ChildOf(root)))
        .id();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(observers_of(&mut app, selection), before);

    app.world_mut()
        .entity_mut(control)
        .insert(Selection::reference(selection));
    for _ in 0..2 {
        app.update();
    }
    assert_eq!(observers_of(&mut app, selection), before);

    app.world_mut().entity_mut(control).despawn();
    app.world_mut().entity_mut(bar).despawn();
    for _ in 0..2 {
        app.update();
    }
    assert_eq!(observers_of(&mut app, selection), before);
}

#[test]
fn a_list_or_color_palette_puts_no_observer_on_shared_items() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let strings = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["Dark", "Light"].map(Item::new)),
        )
        .id();
    let colors = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items([Color::BLACK, Color::WHITE].map(|data| Item { data })),
        )
        .id();
    app.update();
    let strings_before = observers_of(&mut app, strings);
    let colors_before = observers_of(&mut app, colors);

    let list = app
        .world_mut()
        .spawn((List, Selection::reference(strings), ChildOf(root)))
        .id();
    let palette = app
        .world_mut()
        .spawn((ColorPalette, Selection::reference(colors), ChildOf(root)))
        .id();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(observers_of(&mut app, strings), strings_before);
    assert_eq!(observers_of(&mut app, colors), colors_before);

    app.world_mut()
        .entity_mut(list)
        .insert(Selection::reference(strings));
    app.world_mut()
        .entity_mut(palette)
        .insert(Selection::reference(colors));
    for _ in 0..2 {
        app.update();
    }
    assert_eq!(observers_of(&mut app, strings), strings_before);
    assert_eq!(observers_of(&mut app, colors), colors_before);

    app.world_mut().entity_mut(list).despawn();
    app.world_mut().entity_mut(palette).despawn();
    for _ in 0..2 {
        app.update();
    }
    assert_eq!(observers_of(&mut app, strings), strings_before);
    assert_eq!(observers_of(&mut app, colors), colors_before);
}

fn source_texts(app: &App, source: Entity) -> Vec<String> {
    app.world()
        .get::<ItemValues>(source)
        .map_or_default(|values| values.iter().map(|item| item_label(app, item)).collect())
}

#[test]
fn a_changed_item_data_still_updates_an_existing_view() {
    let mut app = headless_app();
    let control = spawn_segmented_control(&mut app);
    let first = item_entities_of(&app, control)[0];

    app.world_mut()
        .entity_mut(first)
        .get_mut::<Item<String>>()
        .unwrap()
        .data = "Changed".to_string();
    for _ in 0..3 {
        app.update();
    }

    let texts: Vec<_> = segments_of(&app, control)
        .iter()
        .map(|s| segment_text(&app, *s))
        .collect();
    assert_eq!(texts, ["Changed", "Manual", "Off"]);
}

#[test]
fn reinserting_item_of_moves_an_item_between_item_values() {
    let mut app = headless_app();
    let old = spawn_item_source(&mut app, &["a", "b"]);
    let new = spawn_item_source(&mut app, &["c"]);
    let moved = item_entities_of(&app, old)[0];

    app.world_mut().entity_mut(moved).insert(ItemOf(new));
    app.update();

    assert_eq!(source_texts(&app, old), ["b"]);
    assert_eq!(source_texts(&app, new), ["c", "a"]);

    let last = item_entities_of(&app, old)[0];
    app.world_mut().entity_mut(last).insert(ItemOf(new));
    app.update();
    assert!(source_texts(&app, old).is_empty());
    assert_eq!(source_texts(&app, new), ["c", "a", "b"]);
}

fn spawn_control_over(app: &mut App, source: Entity) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let control = app
        .world_mut()
        .spawn((
            SegmentedControl,
            Selection::builder().one().build_with_items_ref(source),
            ChildOf(root),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    control
}

#[test]
fn replacing_items_ref_refreshes_the_selection_and_the_widget() {
    let mut app = headless_app();
    let old = spawn_item_source(&mut app, &["a", "b"]);
    let new = spawn_item_source(&mut app, &["c", "d"]);
    let control = spawn_control_over(&mut app, old);
    assert_eq!(segment_texts(&app, control), ["a", "b"]);
    select_by_text(&mut app, control, "b");
    assert_eq!(selected_segments(&app, control), ["b"]);

    app.world_mut().entity_mut(control).insert(ItemsRef(new));
    for _ in 0..3 {
        app.update();
    }

    assert_eq!(segment_texts(&app, control), ["c", "d"]);
    assert_eq!(selection_labels(&app, control), ["c"]);
    assert_eq!(selected_segments(&app, control), ["c"]);

    app.world_mut().spawn((Item::new("e"), ItemOf(old)));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(segment_texts(&app, control), ["c", "d"]);
    app.world_mut().spawn((Item::new("f"), ItemOf(new)));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(segment_texts(&app, control), ["c", "d", "f"]);
}

#[test]
fn replacing_items_ref_with_a_source_whose_items_arrive_later_selects_the_first_of_them() {
    let mut app = headless_app();
    let old = spawn_item_source(&mut app, &["a", "b"]);
    let empty = app.world_mut().spawn_empty().id();
    let control = spawn_control_over(&mut app, old);

    app.world_mut().entity_mut(control).insert(ItemsRef(empty));
    for _ in 0..3 {
        app.update();
    }
    assert!(selection_labels(&app, control).is_empty());
    assert!(selected_segments(&app, control).is_empty());

    app.world_mut().spawn((Item::new("x"), ItemOf(empty)));
    app.world_mut().spawn((Item::new("y"), ItemOf(empty)));
    for _ in 0..3 {
        app.update();
    }

    assert_eq!(segment_texts(&app, control), ["x", "y"]);
    assert_eq!(selection_labels(&app, control), ["x"]);
    assert_eq!(selected_segments(&app, control), ["x"]);
}

fn reflected_entity<C: Component + Struct>(
    app: &App,
    entity: Entity,
    name: &str,
) -> Option<Entity> {
    app.world()
        .get::<C>(entity)?
        .field(name)?
        .try_downcast_ref::<Entity>()
        .copied()
}

#[test]
fn the_item_and_owner_of_a_selection_view_are_read_by_getters_and_by_reflection() {
    let mut app = headless_app();

    let control = spawn_segmented_control(&mut app);
    let segment = segments_of(&app, control)[0];
    let segment_ref = app.world().get::<Segment>(segment).unwrap();
    assert_eq!(
        reflected_entity::<Segment>(&app, segment, "item"),
        Some(segment_ref.item())
    );
    assert_eq!(
        reflected_entity::<Segment>(&app, segment, "owner"),
        Some(control)
    );
    assert_eq!(segment_ref.owner(), control);
    let indicator = indicator_of(&app, control);
    assert_eq!(
        reflected_entity::<SegmentIndicator>(&app, indicator, "owner"),
        Some(control)
    );
    assert_eq!(
        app.world()
            .get::<SegmentIndicator>(indicator)
            .unwrap()
            .owner(),
        control
    );

    let bar = spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["General", "Audio"].map(Item::new)),
    );
    let tab = tabs_of(&app, bar)[0];
    let tab_ref = app.world().get::<TabBarTab>(tab).unwrap();
    assert_eq!(
        reflected_entity::<TabBarTab>(&app, tab, "item"),
        Some(tab_ref.item())
    );
    assert_eq!(reflected_entity::<TabBarTab>(&app, tab, "owner"), Some(bar));
    assert_eq!(tab_ref.owner(), bar);

    let (_, chips) = spawn_chips(&mut app, three_chips());
    let chip = chip_views(&app, chips)[0];
    let chip_ref = app.world().get::<ChipView>(chip).unwrap();
    assert_eq!(
        reflected_entity::<ChipView>(&app, chip, "item"),
        Some(chip_ref.item())
    );
    assert_eq!(
        reflected_entity::<ChipView>(&app, chip, "owner"),
        Some(chips)
    );
    assert_eq!(chip_ref.owner(), chips);

    let gallery = spawn_gallery(&mut app);
    let card = gallery_groups(&app, gallery)[0].1[0];
    let card_ref = app.world().get::<GalleryCardView>(card).unwrap();
    assert_eq!(
        reflected_entity::<GalleryCardView>(&app, card, "item"),
        Some(card_ref.item())
    );
    assert_eq!(
        reflected_entity::<GalleryCardView>(&app, card, "owner"),
        Some(gallery)
    );
    assert_eq!(card_ref.owner(), gallery);

    let toolbar = spawn_toolbar(&mut app, ToolbarStyle::Filled, Selection::builder().one());
    let button = toolbar_buttons(&app, toolbar)[0];
    let button_ref = app.world().get::<ToolbarButton>(button).unwrap();
    assert_eq!(
        reflected_entity::<ToolbarButton>(&app, button, "item"),
        Some(button_ref.item())
    );
    assert_eq!(
        reflected_entity::<ToolbarButton>(&app, button, "owner"),
        Some(toolbar)
    );
    assert_eq!(button_ref.owner(), toolbar);
}

#[test]
fn switching_to_a_source_without_items_clears_the_views_and_follows_its_first_item() {
    let selections: [(
        &str,
        fn(SelectionBuilder) -> SelectionBuilderWithValue,
        bool,
    ); 2] = [
        ("one", SelectionBuilder::one, true),
        ("zero or one", SelectionBuilder::zero_or_one, false),
    ];
    for kind in [
        Drawn::List,
        Drawn::VirtualList,
        Drawn::Segments,
        Drawn::Tabs,
    ] {
        for (name, selection, mandatory) in selections {
            let context = format!("{kind:?} over a {name} selection");
            let mut app = headless_app();
            let a = spawn_item_source(&mut app, &["a", "b"]);
            let b = app.world_mut().spawn_empty().id();
            let widget = spawn_drawn(&mut app, kind, a, selection);
            assert_eq!(drawn_texts(&mut app, kind, widget), ["a", "b"], "{context}");

            app.world_mut().entity_mut(widget).insert(ItemsRef(b));
            settle_frames(&mut app);
            assert!(
                drawn_texts(&mut app, kind, widget).is_empty(),
                "{context}: cleared"
            );
            assert!(
                selection_labels(&app, widget).is_empty(),
                "{context}: nothing selected"
            );

            app.world_mut().spawn((Item::new("e"), ItemOf(a)));
            settle_frames(&mut app);
            assert!(
                drawn_texts(&mut app, kind, widget).is_empty(),
                "{context}: old source"
            );

            app.world_mut().spawn((Item::new("x"), ItemOf(b)));
            settle_frames(&mut app);
            assert_eq!(
                drawn_texts(&mut app, kind, widget),
                ["x"],
                "{context}: first item"
            );
            let expected: &[&str] = if mandatory { &["x"] } else { &[] };
            assert_eq!(
                selection_labels(&app, widget),
                expected,
                "{context}: selection"
            );

            app.world_mut().entity_mut(widget).insert(ItemsRef(a));
            settle_frames(&mut app);
            assert_eq!(
                drawn_texts(&mut app, kind, widget),
                ["a", "b", "e"],
                "{context}: back"
            );
        }
    }
}

/// A `ZeroOrMore` selection over three items, and a `Selection::Ref` to it.
fn shared_selection(app: &mut App) -> (Entity, Entity, [Entity; 3]) {
    let holder = app
        .world_mut()
        .spawn(Selection::Value(SelectionValue::ZeroOrMore(
            std::iter::empty().collect(),
        )))
        .id();
    let items = ["a", "b", "c"].map(|label| {
        app.world_mut()
            .spawn((Item::new(label), ItemOf(holder)))
            .id()
    });
    let reference = app.world_mut().spawn(Selection::Ref(holder)).id();
    app.update();
    (holder, reference, items)
}

fn selected_of(app: &App, holder: Entity) -> Vec<Entity> {
    app.world()
        .get::<Selection>(holder)
        .and_then(Selection::as_selection)
        .map_or_default(|value| value.iter().collect())
}

#[test]
fn two_updates_in_one_run_build_on_each_other_and_say_whether_each_changed_something() {
    let mut app = headless_app();
    let (holder, reference, [a, b, c]) = shared_selection(&mut app);

    let (changed, seen) = app
        .world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            let changed = [
                selections.update_selection(holder, |s| s.toggle_selected(a)),
                selections.update_selection(reference, |s| s.toggle_selected(b)),
                selections.update_selection(holder, |s| s.push(a)),
                selections.update_selection(holder, |s| s.push(c)),
                selections.update_selection(reference, |s| s.toggle_selected(c)),
            ];
            let iterated = selections
                .iter()
                .map(|(entity, value)| (entity, value.iter().collect::<Vec<_>>()))
                .collect::<Vec<_>>();
            let seen = [holder, reference].map(|entity| {
                selections
                    .get(entity)
                    .map(|value| value.iter().collect::<Vec<_>>())
            });
            (changed, (seen, iterated))
        })
        .unwrap();

    assert_eq!(changed, [true, true, false, true, true]);
    let (seen, iterated) = seen;
    assert_eq!(seen, [Some(vec![a, b]), Some(vec![a, b])]);
    assert_eq!(iterated, vec![(holder, vec![a, b]); 2]);
    assert_eq!(selected_of(&app, holder), vec![a, b]);
}

#[derive(Component)]
struct Single;

#[test]
fn two_updates_in_one_run_of_the_one_filtered_selection_build_on_each_other() {
    let mut app = headless_app();
    let (holder, _, [a, b, _]) = shared_selection(&mut app);
    app.world_mut().entity_mut(holder).insert(Single);

    let seen = app
        .world_mut()
        .run_system_once(move |mut selections: SelectionParam<With<Single>>| {
            selections.update_selection_single(|s| s.push(a));
            selections.update_selection_single(|s| s.push(b));
            selections
                .single()
                .map(|(_, value)| value.iter().collect::<Vec<_>>())
                .ok()
        })
        .unwrap();

    assert_eq!(seen, Some(vec![a, b]));
    assert_eq!(selected_of(&app, holder), vec![a, b]);
}

#[derive(EntityEvent)]
struct Pick {
    entity: Entity,
    items: [Entity; 2],
}

#[test]
fn queued_selections_do_not_carry_over_to_the_next_run_of_a_system_or_observer() {
    let mut app = headless_app();
    let (holder, _, [a, b, c]) = shared_selection(&mut app);
    let toggle = app.world_mut().register_system(
        move |In(items): In<[Entity; 2]>, mut selections: SelectionParam| {
            for item in items {
                selections.update_selection(holder, |s| s.toggle_selected(item));
            }
        },
    );
    app.world_mut()
        .add_observer(|pick: On<Pick>, mut selections: SelectionParam| {
            for item in pick.items {
                selections.update_selection(pick.entity, |s| s.toggle_selected(item));
            }
        });
    let clear =
        |app: &mut App| {
            app.world_mut().entity_mut(holder).insert(Selection::Value(
                SelectionValue::ZeroOrMore(std::iter::empty().collect()),
            ));
        };

    app.world_mut().run_system_with(toggle, [a, b]).unwrap();
    assert_eq!(selected_of(&app, holder), vec![a, b]);
    clear(&mut app);
    app.world_mut().run_system_with(toggle, [b, c]).unwrap();
    assert_eq!(selected_of(&app, holder), vec![b, c]);

    clear(&mut app);
    app.world_mut().trigger(Pick {
        entity: holder,
        items: [a, b],
    });
    app.world_mut().flush();
    assert_eq!(selected_of(&app, holder), vec![a, b]);
    clear(&mut app);
    app.world_mut().trigger(Pick {
        entity: holder,
        items: [b, c],
    });
    app.world_mut().flush();
    assert_eq!(selected_of(&app, holder), vec![b, c]);
}

#[test]
fn an_observer_that_runs_again_before_a_flush_builds_on_its_queued_selection() {
    let mut app = headless_app();
    let (holder, reference, [a, b, c]) = shared_selection(&mut app);
    app.world_mut()
        .add_observer(|pick: On<Pick>, mut selections: SelectionParam| {
            for item in pick.items {
                selections.update_selection(pick.entity, |s| s.toggle_selected(item));
            }
        });

    app.world_mut().trigger(Pick {
        entity: holder,
        items: [a, b],
    });
    app.world_mut().trigger(Pick {
        entity: reference,
        items: [c, c],
    });
    app.world_mut().flush();
    assert_eq!(selected_of(&app, holder), vec![a, b]);

    app.world_mut().trigger(Pick {
        entity: holder,
        items: [a, c],
    });
    app.world_mut().flush();
    assert_eq!(selected_of(&app, holder), vec![b, c]);
}

#[test]
fn a_selection_param_says_its_name_when_debugged() {
    let mut app = headless_app();
    let debug = app
        .world_mut()
        .run_system_once(|selections: SelectionParam| format!("{selections:?}"))
        .unwrap();
    assert!(debug.starts_with("SelectionParam"), "{debug}");
}
