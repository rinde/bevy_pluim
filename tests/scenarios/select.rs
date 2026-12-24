//! Scenario tests of selections and the `selected` check of `WidgetsCheck`.

use bevy::color::palettes::tailwind::{BLUE_500, GREEN_500, RED_500};

use bevy::prelude::*;
use bevy_pluim::breadcrumbs::BreadCrumbs;
use bevy_pluim::color_palette::ColorPalette;
use bevy_pluim::combo::Combo;
use bevy_pluim::list::{ItemView, List};
use bevy_pluim::select::{Item, Selection, SelectionValue};
use bevy_stagecraft::{
    AppCheck, Check, NoiseFilter, Probe, Scenario, Step, Target, WorldSnapshot, suggest_checks,
};

use crate::common::{spawn_camera_and_root, widgets_app};
use crate::widgets_check::WidgetsCheck;
use crate::widgets_setup::WidgetsSetup;
use crate::{LETTERS, change, items_of, named, play, selected};

struct Selections {
    shared: Entity,
    trail: Entity,
    colors: Entity,
}

fn selection_app() -> (App, Selections) {
    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).insert(Name::new("root"));
    let items = || LETTERS.map(Item::new);
    let shared = world
        .spawn(
            Selection::builder()
                .zero_or_more()
                .build_with_items(items()),
        )
        .id();
    let trail = world
        .spawn(Selection::builder().one_or_more().build_with_items(items()))
        .id();
    let colors = world
        .spawn(Selection::builder().zero_or_one().build_with_items(
            [BLUE_500, RED_500, GREEN_500].map(|c| Item {
                data: Color::Srgba(c),
            }),
        ))
        .id();
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            List,
            Name::new("one"),
            Selection::builder().one().build_with_items(items()),
        ));
        root.spawn((
            List,
            Name::new("zero or one"),
            Selection::builder().zero_or_one().build_with_items(items()),
        ));
        root.spawn((
            List,
            Name::new("one or more"),
            Selection::builder().one_or_more().build_with_items(items()),
        ));
        root.spawn((
            List,
            Name::new("zero or more"),
            Selection::builder()
                .zero_or_more()
                .build_with_items(items()),
        ));
        root.spawn((List, Name::new("ref list"), Selection::reference(shared)));
        root.spawn((Combo, Name::new("combo"), Selection::reference(shared)));
        root.spawn((BreadCrumbs, Name::new("trail"), Selection::reference(trail)));
        root.spawn((
            ColorPalette,
            Name::new("palette"),
            Selection::reference(colors),
        ));
    });
    for _ in 0..3 {
        app.update();
    }
    (
        app,
        Selections {
            shared,
            trail,
            colors,
        },
    )
}

#[test]
fn selected_follows_a_one_selection() {
    let (mut app, _) = selection_app();
    let list = named(&mut app, "one");
    let [_, b, _] = items_of(&app, list);
    assert_eq!(selected(&app, "one", &["a"]), Ok(()));

    change(&mut app, list, move |s| s.toggle_selected(b));

    assert_eq!(selected(&app, "one", &["b"]), Ok(()));
    let failure = selected(&app, "one", &["a"]).unwrap_err();
    assert!(
        failure.contains(r#"["b"] selected, not ["a"]"#),
        "{failure}"
    );
}

#[test]
fn selected_follows_a_zero_or_one_selection() {
    let (mut app, _) = selection_app();
    let list = named(&mut app, "zero or one");
    let [_, b, c] = items_of(&app, list);
    assert_eq!(selected(&app, "zero or one", &[]), Ok(()));

    change(&mut app, list, move |s| s.toggle_selected(b));
    assert_eq!(selected(&app, "zero or one", &["b"]), Ok(()));

    change(&mut app, list, move |s| s.set_selection([c]));
    assert_eq!(selected(&app, "zero or one", &["c"]), Ok(()));

    change(&mut app, list, SelectionValue::clear);
    assert_eq!(selected(&app, "zero or one", &[]), Ok(()));
    let failure = selected(&app, "zero or one", &["c"]).unwrap_err();
    assert!(failure.contains(r#"[] selected, not ["c"]"#), "{failure}");
}

#[test]
fn selected_follows_a_one_or_more_selection() {
    let (mut app, _) = selection_app();
    let list = named(&mut app, "one or more");
    let [_, b, c] = items_of(&app, list);
    assert_eq!(selected(&app, "one or more", &["a"]), Ok(()));

    change(&mut app, list, move |s| s.push(c));
    change(&mut app, list, move |s| s.push(b));
    assert_eq!(selected(&app, "one or more", &["a", "c", "b"]), Ok(()));

    change(&mut app, list, SelectionValue::pop);
    assert_eq!(selected(&app, "one or more", &["a", "c"]), Ok(()));
    let failure = selected(&app, "one or more", &["a", "b"]).unwrap_err();
    assert!(
        failure.contains(r#"["a", "c"] selected, not ["a", "b"]"#),
        "{failure}"
    );
}

#[test]
fn selected_follows_a_zero_or_more_selection_and_its_order() {
    let (mut app, _) = selection_app();
    let list = named(&mut app, "zero or more");
    let [a, _, c] = items_of(&app, list);
    assert_eq!(selected(&app, "zero or more", &[]), Ok(()));

    change(&mut app, list, move |s| s.toggle_selected(c));
    change(&mut app, list, move |s| s.toggle_selected(a));
    assert_eq!(selected(&app, "zero or more", &["c", "a"]), Ok(()));
    assert!(selected(&app, "zero or more", &["a", "c"]).is_err());

    change(&mut app, list, move |s| s.trim_to_length(1));
    assert_eq!(selected(&app, "zero or more", &["c"]), Ok(()));

    change(&mut app, list, SelectionValue::clear);
    assert_eq!(selected(&app, "zero or more", &[]), Ok(()));
}

#[test]
fn selected_follows_a_selection_ref_from_every_widget_that_shares_it() {
    let (mut app, Selections { shared, .. }) = selection_app();
    let [a, _, c] = items_of(&app, shared);
    assert_eq!(selected(&app, "ref list", &[]), Ok(()));
    assert_eq!(selected(&app, "combo", &[]), Ok(()));

    let list = named(&mut app, "ref list");
    change(&mut app, list, move |s| s.toggle_selected(c));
    assert_eq!(selected(&app, "ref list", &["c"]), Ok(()));
    assert_eq!(selected(&app, "combo", &["c"]), Ok(()));

    change(&mut app, shared, move |s| s.toggle_selected(a));
    assert_eq!(selected(&app, "ref list", &["c", "a"]), Ok(()));
    assert_eq!(selected(&app, "combo", &["c", "a"]), Ok(()));
    assert!(selected(&app, "combo", &["c"]).is_err());
}

#[test]
fn selected_reads_the_trail_of_breadcrumbs() {
    let (mut app, Selections { trail, .. }) = selection_app();
    let [_, b, _] = items_of(&app, trail);
    assert_eq!(selected(&app, "trail", &["a"]), Ok(()));

    change(&mut app, trail, move |s| s.push(b));

    assert_eq!(selected(&app, "trail", &["a", "b"]), Ok(()));
}

#[test]
fn selected_names_a_color_by_its_tailwind_class() {
    let (mut app, Selections { colors, .. }) = selection_app();
    let [_, red, _] = items_of(&app, colors);
    assert_eq!(selected(&app, "palette", &[]), Ok(()));

    change(&mut app, colors, move |s| s.toggle_selected(red));

    assert_eq!(selected(&app, "palette", &["red-500"]), Ok(()));
    let failure = selected(&app, "palette", &["blue-500"]).unwrap_err();
    assert!(
        failure.contains(r#"["red-500"] selected, not ["blue-500"]"#),
        "{failure}"
    );
}

#[test]
fn selected_fails_when_the_target_is_missing_or_holds_no_selection() {
    let (app, _) = selection_app();

    let missing = selected(&app, "nothing of this name", &[]).unwrap_err();
    assert!(missing.contains("nothing of this name"), "{missing}");

    let none = selected(&app, "root", &[]).unwrap_err();
    assert!(none.contains("no selection"), "{none}");
}

#[test]
fn the_facts_propose_a_selected_for_every_widget_with_a_selection_and_all_hold() {
    let (app, _) = selection_app();
    let probe = Probe::new(app.world());

    let facts = WidgetsCheck::facts(&probe);

    for fact in &facts {
        assert_eq!(fact.run(&probe), Ok(()), "{fact:?}");
    }
    let of_lists = |index| Target::nth(index, Target::component::<List>());
    let wanted = [
        (of_lists(0), vec!["a"]),
        (of_lists(1), vec![]),
        (of_lists(2), vec!["a"]),
        (of_lists(3), vec![]),
        (of_lists(4), vec![]),
        (Target::component::<Combo>(), vec![]),
        (Target::component::<BreadCrumbs>(), vec!["a"]),
        (Target::component::<ColorPalette>(), vec![]),
    ];
    let wanted: Vec<_> = wanted
        .into_iter()
        .map(|(of, items)| WidgetsCheck::Selected {
            of,
            items: items.into_iter().map(str::to_owned).collect(),
        })
        .collect();
    assert_eq!(facts, wanted);
}

#[test]
fn a_recording_suggests_selected_for_the_selection_that_changed() {
    let (mut app, _) = selection_app();
    let list = named(&mut app, "one or more");
    let [_, b, _] = items_of(&app, list);
    let filter = NoiseFilter::default();
    let before = WorldSnapshot::take(app.world(), &filter);

    change(&mut app, list, move |s| s.push(b));

    let after = WorldSnapshot::take(app.world(), &filter);
    let suggested = suggest_checks(&before, &after, app.world());
    let wanted = Check::app(WidgetsCheck::Selected {
        of: Target::nth(2, Target::component::<List>()),
        items: vec!["a".to_owned(), "b".to_owned()],
    });
    assert!(suggested.contains(&wanted), "{suggested:#?}");
    let unchanged = Check::app(WidgetsCheck::Selected {
        of: Target::nth(0, Target::component::<List>()),
        items: vec!["a".to_owned()],
    });
    assert!(!suggested.contains(&unchanged), "{suggested:#?}");
}

#[test]
fn clicking_items_changes_what_selected_reports_in_a_scenario() {
    let first_list = || Target::nth(0, Target::component::<List>());
    let second_item_of_first_list = Target::nth(
        1,
        Target::within(first_list(), Target::component::<ItemView>()),
    );
    let selected = |of: Target, items: &[&str]| {
        Step::check(Check::app(WidgetsCheck::Selected {
            of,
            items: items.iter().map(ToString::to_string).collect(),
        }))
    };
    let scenario = Scenario::new("clicking an item selects it")
        .app_setup(WidgetsSetup::Lists)
        .steps([
            Step::wait(2),
            selected(first_list(), &["Netherlands"]),
            Step::move_to(second_item_of_first_list),
            Step::click(),
            selected(first_list(), &["Netherlands", "Canada"]),
            selected(
                Target::nth(2, Target::component::<List>()),
                &["Netherlands", "Canada"],
            ),
            selected(Target::nth(1, Target::component::<List>()), &["NL"]),
        ]);
    let report = play(&scenario);
    assert!(report.passed(), "{:#?}", report.failures());

    let wrong = Scenario::new("a wrong claim fails")
        .app_setup(WidgetsSetup::Lists)
        .steps([Step::wait(2), selected(first_list(), &["Canada"])]);
    let report = play(&wrong);
    assert!(!report.passed());
    assert!(
        report
            .failures()
            .iter()
            .any(|failure| failure.contains(r#"["Netherlands"] selected, not ["Canada"]"#)),
        "{:#?}",
        report.failures()
    );
}
