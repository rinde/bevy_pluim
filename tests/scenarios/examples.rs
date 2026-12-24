//! Scenario tests of the examples and the scenario gallery.

use bevy::ecs::system::RunSystemOnce;
use std::path::Path;

use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_pluim::light_dark_toggle::LightDarkToggle;
use bevy_pluim::list::ItemView;
use bevy_pluim::select::{Item, SelectionParam};
use bevy_pluim::tab_bar::TabBar;

use crate::overview;
use crate::settle;

#[test]
fn every_page_of_the_overview_is_centered_in_the_same_area_and_fits_the_window() {
    let mut app = App::new();
    app.add_plugins(bevy_stagecraft::HeadlessPlugins::default());
    app.init_resource::<ClearColor>();
    app.add_plugins(bevy::scene::ScenePlugin);
    app.add_plugins((bevy_pluim::WidgetsPlugin, overview::OverviewPlugin));
    app.finish();
    app.cleanup();
    settle(&mut app);

    let world = app.world_mut();
    assert_eq!(world.query::<&LightDarkToggle>().iter(world).count(), 1);
    assert!(
        world
            .query::<&Text>()
            .iter(world)
            .all(|text| text.0 != "Change theme"),
        "the \"Change theme\" button is gone"
    );

    let bar = world
        .query_filtered::<Entity, With<TabBar>>()
        .single(world)
        .unwrap();
    let toggle = world
        .query_filtered::<Entity, With<LightDarkToggle>>()
        .single(world)
        .unwrap();
    let rect = |entity| {
        let size = world.get::<ComputedNode>(entity).unwrap().size();
        let center = world.get::<UiGlobalTransform>(entity).unwrap().translation;
        Rect::from_center_size(center, size)
    };
    let toggle_rect = rect(toggle);
    let bar_rect = rect(bar);
    assert!(
        (toggle_rect.min.x - 10.0).abs() <= 1.0,
        "toggle at the left edge"
    );
    assert!(
        (toggle_rect.min.y - 10.0).abs() <= 1.0,
        "toggle at the top edge"
    );
    assert!(toggle_rect.max.y <= bar_rect.min.y, "toggle above the tabs");
    let tabs: Vec<String> = world
        .query::<&Item<String>>()
        .iter(world)
        .map(|item| item.data.clone())
        .collect();
    assert_eq!(tabs.len(), 23);
    let mut area = None;
    for tab in &tabs {
        let name = tab.clone();
        app.world_mut()
            .run_system_once(
                move |mut selections: SelectionParam, items: Query<(Entity, &Item<String>)>| {
                    let item = items.iter().find(|(_, i)| i.data == name).unwrap().0;
                    selections.update_selection(bar, |s| s.set_selection([item]));
                },
            )
            .unwrap();
        settle(&mut app);
        settle(&mut app);
        let world = app.world_mut();
        let mut shown = world.query::<(Entity, &Name, &Node, &ComputedNode, &UiGlobalTransform)>();
        let pages: Vec<_> = shown
            .iter(world)
            .filter(|(_, name, node, ..)| name.as_str() == "Page" && node.display != Display::None)
            .map(|(entity, _, _, computed, transform)| {
                (entity, computed.size(), transform.translation)
            })
            .collect();
        assert_eq!(pages.len(), 1, "{tab}: one page is shown");
        let (page, size, center) = pages[0];
        let (first_size_x, first_center_x) = *area.get_or_insert((size.x, center.x));
        assert_eq!((size.x, center.x), (first_size_x, first_center_x), "{tab}");
        assert!(size.y <= 720.0 - 40.0, "{tab} is {} high", size.y);
        assert!(center.x + size.x / 2.0 <= 1280.0, "{tab}");
        let left = center.x - size.x / 2.0;
        let right = center.x + size.x / 2.0;
        let mut parts = vec![page];
        let mut checked = 0;
        for _depth in 0..2 {
            let mut next = Vec::new();
            for parent in parts {
                let Some(children) = world.get::<Children>(parent) else {
                    continue;
                };
                for child in children.iter() {
                    let (Some(computed), Some(transform)) = (
                        world.get::<ComputedNode>(child),
                        world.get::<UiGlobalTransform>(child),
                    ) else {
                        continue;
                    };
                    let half = computed.size().x / 2.0;
                    assert!(
                        transform.translation.x - half >= left - 1.0
                            && transform.translation.x + half <= right + 1.0,
                        "{tab}: a part sticks out of the page"
                    );
                    checked += 1;
                    next.push(child);
                }
            }
            parts = next;
        }
        assert!(
            checked >= 2,
            "{tab}: the header and the variants were looked at"
        );
        let rows: Vec<Entity> = world
            .get::<Children>(page)
            .unwrap()
            .iter()
            .filter(|child| {
                world
                    .get::<Node>(*child)
                    .is_some_and(|node| node.flex_wrap == FlexWrap::Wrap)
            })
            .collect();
        assert_eq!(rows.len(), 1, "{tab}: one wrapping row of variants");
        let rect = |world: &World, entity: Entity| {
            let computed = world.get::<ComputedNode>(entity).unwrap();
            let center = world.get::<UiGlobalTransform>(entity).unwrap().translation;
            let size = computed.size();
            Rect::from_center_size(center, size)
        };
        let row = rect(world, rows[0]);
        let page_rect = rect(world, page);
        if row.width() < page_rect.width() {
            assert!(
                (row.center().x - page_rect.center().x).abs() <= 1.0,
                "{tab}: the row of variants is not centered in the page"
            );
        }
        let variants: Vec<Rect> = world
            .get::<Children>(rows[0])
            .unwrap()
            .iter()
            .map(|variant| rect(world, variant))
            .collect();
        assert!(!variants.is_empty(), "{tab}: the row has variants");
        let mut lines: Vec<(f32, f32, f32)> = Vec::new();
        for variant in &variants {
            match lines
                .iter_mut()
                .find(|(top, ..)| (top - variant.min.y).abs() < 1.0)
            {
                Some((_, left, right)) => {
                    *left = left.min(variant.min.x);
                    *right = right.max(variant.max.x);
                }
                None => lines.push((variant.min.y, variant.min.x, variant.max.x)),
            }
        }
        for (_, left, right) in &lines {
            assert!(
                ((left + right) / 2.0 - row.center().x).abs() <= 1.0,
                "{tab}: a line of variants ({left}..{right}) is not centered in the row {}..{}",
                row.min.x,
                row.max.x
            );
        }
        for (i, a) in variants.iter().enumerate() {
            for b in variants.iter().skip(i + 1) {
                let overlap = a.intersect(*b);
                assert!(
                    overlap.width() <= 0.0 || overlap.height() <= 0.0,
                    "{tab}: two variants overlap: {a:?} and {b:?}"
                );
            }
        }
    }
}

#[test]
fn the_overview_scroll_area_page_has_rows_and_visible_scroll_bars() {
    let mut app = App::new();
    app.add_plugins(bevy_stagecraft::HeadlessPlugins::default());
    app.init_resource::<ClearColor>();
    app.add_plugins(bevy::scene::ScenePlugin);
    app.add_plugins((bevy_pluim::WidgetsPlugin, overview::OverviewPlugin));
    app.finish();
    app.cleanup();
    settle(&mut app);
    let bar = app
        .world_mut()
        .query_filtered::<Entity, With<TabBar>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .run_system_once(
            move |mut selections: SelectionParam, items: Query<(Entity, &Item<String>)>| {
                let item = items
                    .iter()
                    .find(|(_, i)| i.data == "Scroll area")
                    .unwrap()
                    .0;
                selections.update_selection(bar, |s| s.set_selection([item]));
            },
        )
        .unwrap();
    settle(&mut app);
    settle(&mut app);
    let world = app.world_mut();
    let views = world.query::<&ItemView>().iter(world).count();
    assert_eq!(views, 40, "two lists of 20 rows");
    let shown = world
        .query::<(&bevy_pluim::scroll_area::ScrollBar, &Visibility)>()
        .iter(world)
        .filter(|(_, v)| **v != Visibility::Hidden)
        .count();
    assert_eq!(
        shown, 8,
        "the bars of the six areas that overflow: the two lists' and the squares' areas (the list areas' horizontal bar needs text layout)"
    );
}

/// Gallery groups with no touch scenario because they are not interactive, or
/// are built only from widgets whose own groups have one.
const GROUPS_WITHOUT_TOUCH: [(&str, &str); 10] = [
    (
        "ThemeEditor",
        "a card of steppers, sliders, combos and fields, each covered by its own group",
    ),
    (
        "Stack",
        "shows the child its selection names; a tab bar switches it (`TabBar`)",
    ),
    (
        "SettingRow",
        "display only: a title, description and control slot",
    ),
    ("Badge", "display only: a pill in the corner of a button"),
    (
        "LineBadge",
        "display only: text on a colored circle or pill",
    ),
    ("ProgressBar", "display only: how far a task is"),
    ("Callout", "display only: a text pinned to a point"),
    ("Spinner", "display only: a turning ring"),
    ("Theme", "colors and fonts, no input"),
    ("Accessibility", "the accessibility tree, not input"),
];

#[test]
fn every_interactive_gallery_group_has_a_touch_scenario() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    // `GROUPS` lives in the gallery example, which a test cannot import.
    let gallery = std::fs::read_to_string(root.join("examples/gallery.rs")).unwrap();
    let table = gallery
        .split("const GROUPS")
        .nth(1)
        .and_then(|rest| rest.split("];").next())
        .expect("examples/gallery.rs has a `const GROUPS` table");
    let groups: Vec<(&str, &str)> = table
        .lines()
        .filter_map(|line| {
            let mut quoted = line.split('"').skip(1).step_by(2);
            Some((quoted.next()?, quoted.next()?))
        })
        .collect();
    assert!(
        groups.len() > 20,
        "the GROUPS table was not read: {groups:?}"
    );

    let mut with_touch = std::collections::BTreeSet::new();
    for file in std::fs::read_dir(root.join("tests/ron")).unwrap() {
        let path = file.unwrap().path();
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        if path.extension().is_none_or(|e| e != "ron") || !stem.contains("_touch") {
            continue;
        }
        // The gallery's rule: the first prefix that matches picks the group.
        if let Some((_, group)) = groups.iter().find(|(prefix, _)| stem.starts_with(prefix)) {
            with_touch.insert(*group);
        }
    }

    let mut missing: Vec<&str> = groups
        .iter()
        .map(|(_, group)| *group)
        .filter(|group| {
            !with_touch.contains(group)
                && !GROUPS_WITHOUT_TOUCH
                    .iter()
                    .any(|(exempt, _)| exempt == group)
        })
        .collect();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "these gallery groups have no `*_touch*.ron` scenario in tests/ron: {missing:?}; add one \
         or, if the widget takes no input, list it in GROUPS_WITHOUT_TOUCH"
    );
    for (exempt, reason) in GROUPS_WITHOUT_TOUCH {
        assert!(
            groups.iter().any(|(_, group)| *group == exempt),
            "{exempt} ({reason}) is exempt but is not a gallery group"
        );
        assert!(
            !with_touch.contains(exempt),
            "{exempt} has a touch scenario now: take it off GROUPS_WITHOUT_TOUCH"
        );
    }
}
