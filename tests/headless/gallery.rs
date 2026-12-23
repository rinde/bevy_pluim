//! `gallery` tests.

use crate::helpers::{
    AppOwnedChild, NodeWrites, accessibility_changed_at, accessibility_node_of, activate,
    background, border_top, children_of, despawns_the_source_of_a_widget, five, gallery_groups,
    headless_app, items_of, node_writes, points_a_live_selection_at_items_that_are_gone,
    record_node_writes, replaces_a_source_by_an_empty_one, reset_accessibility_node, settle,
    settle_frames, spawn_gallery, toggle_theme,
};
use bevy::a11y::AccessibilityNode;
use bevy::ecs::system::RunSystemOnce;
use bevy::input_focus::InputFocus;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy_pluim::divider::Divider;
use bevy_pluim::gallery::{
    Gallery, GalleryActivated, GalleryActs, GalleryCard, GalleryCardRefs, GalleryCardView,
    GalleryLayer, GalleryLayout,
};
use bevy_pluim::label::Label;
use bevy_pluim::select::{Item, ItemOf, Selection, SelectionParam};
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, Theme};

#[test]
fn a_gallery_keeps_children_of_the_app_through_the_first_build_and_rebuilds() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let card = |label: &str, group: &str| Item {
        data: GalleryCard::new(Handle::default(), label.to_string(), group.to_string()),
    };
    let gallery = app
        .world_mut()
        .spawn((
            Gallery,
            Selection::builder()
                .one()
                .build_with_items([card("Steam", "Locomotives")]),
            ChildOf(root),
        ))
        .id();
    let mine = app
        .world_mut()
        .spawn((AppOwnedChild, Node::default(), ChildOf(gallery)))
        .id();
    for _ in 0..3 {
        app.update();
    }
    assert!(app.world().entity(mine).contains::<AppOwnedChild>());
    assert_eq!(gallery_groups_skipping(&app, gallery, mine).len(), 1);

    let new_item = app
        .world_mut()
        .spawn((card("Passenger", "Wagons"), ItemOf(gallery)))
        .id();
    for _ in 0..3 {
        app.update();
    }
    assert!(app.world().get_entity(mine).is_ok());
    assert!(app.world().entity(mine).contains::<AppOwnedChild>());
    assert_eq!(gallery_groups_skipping(&app, gallery, mine).len(), 2);

    app.world_mut()
        .entity_mut(new_item)
        .get_mut::<Item<GalleryCard>>()
        .unwrap()
        .data
        .group = "Locomotives".into();
    for _ in 0..3 {
        app.update();
    }
    assert!(app.world().entity(mine).contains::<AppOwnedChild>());
    assert_eq!(gallery_groups_skipping(&app, gallery, mine).len(), 1);
    assert!(children_of(&app, gallery).contains(&mine));

    let later = app
        .world_mut()
        .spawn((AppOwnedChild, Node::default(), ChildOf(gallery)))
        .id();
    app.world_mut()
        .entity_mut(new_item)
        .get_mut::<Item<GalleryCard>>()
        .unwrap()
        .data
        .group = "Wagons".into();
    for _ in 0..3 {
        app.update();
    }
    assert!(app.world().entity(later).contains::<AppOwnedChild>());
    assert!(app.world().entity(mine).contains::<AppOwnedChild>());
    let children = children_of(&app, gallery);
    assert!(children.contains(&later) && children.contains(&mine));
    assert_eq!(children[0], mine);
}

fn gallery_groups_skipping(app: &App, gallery: Entity, skip: Entity) -> Vec<(String, Vec<Entity>)> {
    let mut app_children = Vec::new();
    let world = app.world();
    for child in children_of(app, gallery) {
        if child != skip && !world.entity(child).contains::<Divider>() {
            app_children.push(child);
        }
    }
    app_children
        .into_iter()
        .map(|group| {
            let parts = children_of(app, group);
            (String::new(), children_of(app, parts[1]))
        })
        .collect()
}

fn card_label(app: &App, card: Entity) -> String {
    let refs = app.world().entity(card).get::<GalleryCardRefs>().unwrap();
    app.world()
        .entity(refs.label())
        .get::<Text>()
        .unwrap()
        .0
        .clone()
}

fn picked_card_label(app: &App, gallery: Entity) -> Option<String> {
    let selection = app.world().entity(gallery).get::<Selection>().unwrap();
    let item = selection.as_selection().unwrap().single()?;
    app.world()
        .entity(item)
        .get::<Item<GalleryCard>>()
        .map(|item| item.data.label.clone())
}

#[test]
fn a_gallery_creates_a_card_per_item_under_the_heading_of_its_group() {
    let mut app = headless_app();
    let gallery = spawn_gallery(&mut app);

    let groups = gallery_groups(&app, gallery)
        .into_iter()
        .map(|(heading, cards)| {
            let labels = cards
                .iter()
                .map(|card| card_label(&app, *card))
                .collect::<Vec<_>>();
            (heading, labels)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        groups,
        [
            (
                "LOCOMOTIVES".to_string(),
                vec!["Steam".to_string(), "Diesel".into(), "Electric".into()]
            ),
            (
                "WAGONS".to_string(),
                vec!["Passenger".to_string(), "Box wagon".into()]
            ),
        ]
    );
    let children = children_of(&app, gallery);
    assert_eq!(children.len(), 3);
    assert!(app.world().entity(children[1]).contains::<Divider>());
}

#[test]
fn clicking_a_card_in_the_second_group_deselects_the_one_in_the_first() {
    let mut app = headless_app();
    let gallery = spawn_gallery(&mut app);
    let groups = gallery_groups(&app, gallery);
    let first = groups[0].1[0];
    let wagon = groups[1].1[1];
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert_eq!(picked_card_label(&app, gallery).as_deref(), Some("Steam"));
    assert_eq!(border_top(&app, first), colors.selection_ring);

    activate(&mut app, wagon);

    assert_eq!(
        picked_card_label(&app, gallery).as_deref(),
        Some("Box wagon")
    );
    assert_eq!(border_top(&app, wagon), colors.selection_ring);
    assert_eq!(border_top(&app, first), colors.border);
    assert_eq!(background(&app, first), colors.card_surface);
}

#[test]
fn a_selection_changed_through_selection_param_moves_the_ring() {
    let mut app = headless_app();
    let gallery = spawn_gallery(&mut app);
    let groups = gallery_groups(&app, gallery);
    let target = groups[0].1[2];
    let item = app
        .world()
        .entity(target)
        .get::<GalleryCardView>()
        .unwrap()
        .item();
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();

    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(gallery, |selection| selection.set_selection([item]));
        })
        .unwrap();
    app.update();
    app.update();

    assert_eq!(border_top(&app, target), colors.selection_ring);
    assert_eq!(background(&app, target), colors.hovered_selected_item);
    assert_eq!(border_top(&app, groups[0].1[0]), colors.border);
    let thickness = |card: Entity| app.world().entity(card).get::<Node>().unwrap().border.left;
    assert_eq!(thickness(target), Val::Px(2.0));
    assert_eq!(thickness(groups[0].1[0]), Val::Px(1.0));
}

#[test]
fn a_gallery_shares_a_selection_by_reference_and_names_its_cards() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let selection = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["a", "b"].map(|label| Item {
                    data: GalleryCard::new(Handle::default(), label, "G"),
                })),
        )
        .id();
    let gallery = app
        .world_mut()
        .spawn((Gallery, Selection::reference(selection), ChildOf(root)))
        .id();
    app.update();
    app.update();
    app.update();
    let cards = gallery_groups(&app, gallery).remove(0).1;
    assert_eq!(cards.len(), 2);

    activate(&mut app, cards[1]);

    let item = app
        .world()
        .entity(cards[1])
        .get::<GalleryCardView>()
        .unwrap()
        .item();
    let selected = app.world().entity(selection).get::<Selection>().unwrap();
    assert_eq!(selected.as_selection().unwrap().single(), Some(item));
    let node = app
        .world()
        .entity(cards[1])
        .get::<AccessibilityNode>()
        .unwrap();
    assert_eq!(node.label(), Some("b"));
}

#[test]
fn a_theme_change_restyles_the_gallery() {
    let mut app = headless_app();
    let gallery = spawn_gallery(&mut app);
    let groups = gallery_groups(&app, gallery);

    toggle_theme(&mut app);
    app.update();
    app.update();

    let colors = DEFAULT_DARK_THEME_COLORS;
    assert_eq!(border_top(&app, groups[0].1[0]), colors.selection_ring);
    assert_eq!(background(&app, groups[1].1[0]), colors.card_surface);
}

#[test]
fn a_gallery_does_not_look_at_its_items_in_a_frame_without_a_change() {
    let mut app = headless_app();
    let gallery = spawn_gallery(&mut app);
    let groups = gallery_groups(&app, gallery);
    assert_eq!(groups.len(), 2);
    let card = groups[1].1[1];
    let item = app.world().get::<GalleryCardView>(card).unwrap().item();

    // Move the last card to a group of its own without Bevy noticing: a frame with nothing to
    // react to must not look at the items, so the gallery stays as it was.
    app.world_mut()
        .get_mut::<Item<GalleryCard>>(item)
        .unwrap()
        .bypass_change_detection()
        .data
        .group = "Specials".into();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(gallery_groups(&app, gallery), groups);

    app.world_mut()
        .get_mut::<Item<GalleryCard>>(item)
        .unwrap()
        .set_changed();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(gallery_groups(&app, gallery).len(), 3);
}

#[test]
fn a_gallery_still_rebuilds_its_groups_when_the_group_of_an_item_changes() {
    let mut app = headless_app();
    let gallery = spawn_gallery(&mut app);
    let groups = gallery_groups(&app, gallery);
    assert_eq!(groups.len(), 2);
    let card = groups[1].1[1];
    let item = app.world().get::<GalleryCardView>(card).unwrap().item();

    for _ in 0..3 {
        app.update();
    }
    assert_eq!(gallery_groups(&app, gallery), groups);
    app.world_mut()
        .get_mut::<Item<GalleryCard>>(item)
        .unwrap()
        .data
        .group = "Specials".into();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(gallery_groups(&app, gallery).len(), 3);
}

#[test]
fn a_gallery_keeps_its_card_accessibility_nodes_right_through_resets_and_leaves_idle_frames_alone()
{
    let mut app = headless_app();
    let gallery = spawn_gallery(&mut app);
    let cards: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<GalleryCardView>>()
        .iter(app.world())
        .collect();
    assert_eq!(cards.len(), 5);
    let _ = gallery;
    let before: Vec<_> = cards
        .iter()
        .map(|e| accessibility_changed_at(&app, *e))
        .collect();
    app.update();
    app.update();
    for (e, tick) in cards.iter().zip(&before) {
        assert_eq!(accessibility_changed_at(&app, *e), *tick, "idle write");
    }
    let card = cards[3];
    reset_accessibility_node(&mut app, card);
    app.update();
    let node = accessibility_node_of(&app, card);
    assert_eq!(node.role(), accesskit::Role::RadioButton);
    assert!(node.label().is_some());
    assert_eq!(node.toggled(), Some(accesskit::Toggled::False));
}

#[test]
fn a_structural_change_to_a_gallery_keeps_the_cards_of_the_items_that_stay() {
    let mut app = headless_app();
    let gallery = spawn_gallery(&mut app);
    let cards_before = gallery_groups(&app, gallery);
    let flat = |groups: &[(String, Vec<Entity>)]| {
        groups
            .iter()
            .flat_map(|(_, cards)| cards.clone())
            .collect::<Vec<_>>()
    };
    let before = flat(&cards_before);
    assert_eq!(before.len(), 5);
    app.world_mut()
        .insert_resource(InputFocus::from_entity(before[4]));
    let removed = app
        .world()
        .entity(before[1])
        .get::<GalleryCardView>()
        .unwrap()
        .item();

    app.world_mut().entity_mut(removed).despawn();
    app.world_mut().spawn((
        Item {
            data: GalleryCard::new(Handle::default(), "Tram", "Light rail"),
        },
        ItemOf(gallery),
    ));
    for _ in 0..3 {
        app.update();
    }

    let groups = gallery_groups(&app, gallery);
    assert_eq!(
        groups
            .iter()
            .map(|(title, _)| title.as_str())
            .collect::<Vec<_>>(),
        ["LOCOMOTIVES", "WAGONS", "LIGHT RAIL"]
    );
    let after = flat(&groups);
    assert_eq!(after.len(), 5);
    assert_eq!(after[..4], [before[0], before[2], before[3], before[4]]);
    assert!(!after.contains(&before[1]));
    assert_eq!(
        app.world().get_resource::<InputFocus>().unwrap().get(),
        Some(before[4])
    );
}

#[test]
fn a_gallery_clears_and_refills_as_its_source_is_replaced_emptied_and_restored() {
    replaces_a_source_by_an_empty_one(
        "gallery",
        |app, source| {
            let root = app.world_mut().spawn(Node::default()).id();
            let gallery = app
                .world_mut()
                .spawn((
                    Gallery,
                    Selection::builder().one().build_with_items_ref(source),
                    ChildOf(root),
                ))
                .id();
            settle_frames(app);
            gallery
        },
        five(|label| GalleryCard::new(Handle::default(), label, "Group")),
        |app, gallery| children_of(app, gallery).len(),
    );
}

#[test]
fn a_resting_gallery_marks_no_node_changed() {
    let mut app = headless_app();
    app.init_resource::<NodeWrites>();
    app.add_systems(Last, record_node_writes);
    spawn_gallery(&mut app);
    settle(&mut app);
    let writes = node_writes(&mut app, settle);
    assert!(writes.is_empty(), "written while resting: {writes:?}");
}

#[test]
fn a_gallery_is_cleared_when_the_source_behind_its_selection_is_despawned() {
    despawns_the_source_of_a_widget(
        "gallery",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let gallery = app
                .world_mut()
                .spawn((Gallery, Selection::reference(selection), ChildOf(root)))
                .id();
            settle_frames(app);
            gallery
        },
        ["p", "q", "r"].map(|label| GalleryCard::new(Handle::default(), label, "Group")),
        |app, gallery| children_of(app, gallery).len(),
    );
}

#[test]
fn a_gallery_over_items_that_are_gone_shows_nothing_and_recovers() {
    points_a_live_selection_at_items_that_are_gone(
        "gallery",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let gallery = app
                .world_mut()
                .spawn((Gallery, Selection::reference(selection), ChildOf(root)))
                .id();
            settle_frames(app);
            gallery
        },
        ["p", "q", "r", "s"].map(|label| GalleryCard::new(Handle::default(), label, "Group")),
        |app, gallery| children_of(app, gallery).len(),
    );
}

fn spawn_cars(app: &mut App, extra: impl Bundle) -> (Entity, Vec<Entity>) {
    let root = app.world_mut().spawn(Node::default()).id();
    let cards = [
        GalleryCard::new(Handle::default(), "Tender", "Cars")
            .with_layers([
                GalleryLayer::new(Handle::default()),
                GalleryLayer::new(Handle::default()).with_tint(Color::srgb(1.0, 0.0, 0.0)),
            ])
            .with_detail("Coal"),
        GalleryCard::new(Handle::default(), "Boxcar", "Cars"),
    ]
    .map(|data| Item { data });
    let gallery = app
        .world_mut()
        .spawn((
            Gallery,
            Selection::builder().zero_or_one().build_with_items(cards),
            extra,
            ChildOf(root),
        ))
        .id();
    for _ in 0..4 {
        app.update();
    }
    let cards = app
        .world_mut()
        .query_filtered::<(Entity, &GalleryCardView), ()>()
        .iter(app.world())
        .filter(|(_, view)| view.owner() == gallery)
        .map(|(card, _)| card)
        .collect::<Vec<_>>();
    (gallery, cards)
}

fn card_named(app: &App, cards: &[Entity], label: &str) -> Entity {
    *cards
        .iter()
        .find(|card| card_label(app, **card) == label)
        .unwrap()
}

#[test]
fn a_card_with_layers_draws_them_in_order_with_their_tints_and_hides_the_icon() {
    let mut app = headless_app();
    let (_, cards) = spawn_cars(&mut app, ());
    let tender = card_named(&app, &cards, "Tender");
    let boxcar = card_named(&app, &cards, "Boxcar");
    let refs = *app.world().get::<GalleryCardRefs>(tender).unwrap();
    let layers = children_of(&app, refs.layers());
    assert_eq!(layers.len(), 2);
    let tints = layers
        .iter()
        .map(|layer| app.world().get::<ImageNode>(*layer).unwrap().color)
        .collect::<Vec<_>>();
    assert_eq!(tints, [Color::WHITE, Color::srgb(1.0, 0.0, 0.0)]);
    let display = |entity: Entity| app.world().get::<Node>(entity).unwrap().display;
    assert_eq!(display(refs.layers()), Display::Flex);
    assert_eq!(display(refs.image()), Display::None);

    let plain = *app.world().get::<GalleryCardRefs>(boxcar).unwrap();
    assert_eq!(display(plain.layers()), Display::None);
    assert_eq!(display(plain.image()), Display::Flex);
    assert!(children_of(&app, plain.layers()).is_empty());
}

#[test]
fn changing_the_layers_of_a_card_updates_its_pictures_in_place() {
    let mut app = headless_app();
    let (_, cards) = spawn_cars(&mut app, ());
    let tender = card_named(&app, &cards, "Tender");
    let refs = *app.world().get::<GalleryCardRefs>(tender).unwrap();
    let item = app.world().get::<GalleryCardView>(tender).unwrap().item();
    let first = children_of(&app, refs.layers())[0];
    let green = Color::srgb(0.0, 1.0, 0.0);
    app.world_mut()
        .get_mut::<Item<GalleryCard>>(item)
        .unwrap()
        .data
        .layers = vec![GalleryLayer::new(Handle::default()).with_tint(green)];
    for _ in 0..3 {
        app.update();
    }
    let layers = children_of(&app, refs.layers());
    assert_eq!(layers, [first]);
    assert_eq!(app.world().get::<ImageNode>(first).unwrap().color, green);
}

#[test]
fn a_card_shows_its_second_line_in_the_secondary_style_only_when_it_has_one() {
    let mut app = headless_app();
    let (_, cards) = spawn_cars(&mut app, ());
    let detail = |app: &App, label: &str| {
        let refs = app
            .world()
            .get::<GalleryCardRefs>(card_named(app, &cards, label))
            .unwrap();
        let entity = app.world().entity(refs.detail());
        (
            entity.get::<Node>().unwrap().display,
            entity
                .get::<Text>()
                .map_or_else(String::new, |text| text.0.clone()),
            matches!(entity.get::<Label>(), Some(Label::Secondary(_))),
        )
    };
    assert_eq!(detail(&app, "Tender"), (Display::Flex, "Coal".into(), true));
    assert_eq!(detail(&app, "Boxcar").0, Display::None);

    let item = app
        .world()
        .get::<GalleryCardView>(card_named(&app, &cards, "Tender"))
        .unwrap()
        .item();
    app.world_mut()
        .get_mut::<Item<GalleryCard>>(item)
        .unwrap()
        .data
        .detail = Some("Water".into());
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(detail(&app, "Tender").1, "Water");
}

#[test]
fn a_grid_gallery_has_one_grid_of_cards_without_titles_and_keeps_the_cards_when_the_layout_changes()
{
    let mut app = headless_app();
    let (gallery, cards) = spawn_cars(&mut app, GalleryLayout::Grid);
    let children = children_of(&app, gallery);
    assert_eq!(children.len(), 1);
    let grid = app.world().get::<Node>(children[0]).unwrap();
    assert_eq!(grid.display, Display::Grid);
    assert_eq!(grid.column_gap, Val::Px(8.0));
    assert_eq!(grid.row_gap, Val::Px(8.0));
    assert_eq!(grid.grid_template_columns.len(), 1);
    assert_eq!(children_of(&app, children[0]).len(), 2);
    let width = app.world().get::<Node>(cards[0]).unwrap().width;
    assert_eq!(width, Val::Percent(100.0));

    app.world_mut()
        .entity_mut(gallery)
        .insert(GalleryLayout::Grouped);
    for _ in 0..3 {
        app.update();
    }
    let groups = gallery_groups(&app, gallery);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].1.len(), 2);
    assert!(cards.iter().all(|card| groups[0].1.contains(card)));
    let width = app.world().get::<Node>(cards[0]).unwrap().width;
    assert_eq!(width, Val::Px(104.0));
}

#[test]
fn activating_a_card_of_a_gallery_that_acts_reports_its_item_and_picks_nothing() {
    #[derive(Resource, Default)]
    struct Activated(Vec<(Entity, Entity)>);
    let mut app = headless_app();
    app.init_resource::<Activated>();
    app.add_observer(|t: On<GalleryActivated>, mut seen: ResMut<Activated>| {
        seen.0.push((t.entity, t.item));
    });
    let (gallery, cards) = spawn_cars(&mut app, GalleryActs);
    let boxcar = card_named(&app, &cards, "Boxcar");
    let item = app.world().get::<GalleryCardView>(boxcar).unwrap().item();

    activate(&mut app, boxcar);
    activate(&mut app, boxcar);

    assert_eq!(
        app.world().get_resource::<Activated>().unwrap().0,
        [(gallery, item), (gallery, item)]
    );
    assert_eq!(picked_card_label(&app, gallery), None);
    let node = app.world().get::<AccessibilityNode>(boxcar).unwrap();
    assert_eq!(node.role(), accesskit::Role::Button);
    assert_eq!(node.toggled(), None);
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(gallery)
            .unwrap()
            .role(),
        accesskit::Role::Group
    );
}

#[test]
fn a_hovered_card_of_a_gallery_that_acts_has_the_accent_ring() {
    let mut app = headless_app();
    let (_, cards) = spawn_cars(&mut app, GalleryActs);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    let boxcar = card_named(&app, &cards, "Boxcar");
    assert_eq!(border_top(&app, boxcar), colors.border);

    app.world_mut().entity_mut(boxcar).insert(Hovered(true));
    app.world_mut().run_schedule(Update);

    assert_eq!(border_top(&app, boxcar), colors.accent);
    assert_eq!(
        app.world().get::<Node>(boxcar).unwrap().border.left,
        Val::Px(2.0)
    );
}

#[test]
fn a_gallery_that_stops_acting_picks_again() {
    let mut app = headless_app();
    let (gallery, cards) = spawn_cars(&mut app, GalleryActs);
    app.world_mut().entity_mut(gallery).remove::<GalleryActs>();
    for _ in 0..3 {
        app.update();
    }
    let boxcar = card_named(&app, &cards, "Boxcar");
    activate(&mut app, boxcar);
    assert_eq!(picked_card_label(&app, gallery).as_deref(), Some("Boxcar"));
    assert_eq!(
        app.world().get::<AccessibilityNode>(boxcar).unwrap().role(),
        accesskit::Role::RadioButton
    );
}

#[test]
fn a_gallery_that_loses_its_selection_loses_its_groups() {
    let mut app = headless_app();
    let gallery = spawn_gallery(&mut app);
    assert!(!gallery_groups(&app, gallery).is_empty());

    app.world_mut().entity_mut(gallery).remove::<Selection>();
    settle_frames(&mut app);

    assert_eq!(children_of(&app, gallery).len(), 0);
}

#[test]
fn a_gallery_card_is_redrawn_for_its_own_changes_and_idle_frames_do_not_visit_it() {
    let mut app = headless_app();
    let gallery = spawn_gallery(&mut app);
    let item = items_of(&app, gallery)[1];
    let card = app
        .world_mut()
        .query::<(Entity, &GalleryCardView)>()
        .iter(app.world())
        .find(|(_, view)| view.item() == item)
        .unwrap()
        .0;
    let label = app.world().get::<GalleryCardRefs>(card).unwrap().label();
    app.world_mut()
        .get_mut::<Text>(label)
        .unwrap()
        .bypass_change_detection()
        .0 = "stale".into();
    app.update();
    assert_eq!(app.world().get::<Text>(label).unwrap().0, "stale");

    app.world_mut()
        .get_mut::<Item<GalleryCard>>(item)
        .unwrap()
        .data
        .label = "Tram".into();
    app.update();
    assert_eq!(app.world().get::<Text>(label).unwrap().0, "Tram");
}
