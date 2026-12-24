//! Compares a picture of every page of the `overview` example, in the light and
//! the dark theme, with the one in `tests/pictures`. Needs a software or real
//! GPU, so it is built only with the `record` feature; see `docs/testing.md`.

#![expect(clippy::unwrap_used, clippy::panic, reason = "tests may abort loudly")]

#[path = "../examples/overview/ui/mod.rs"]
#[expect(dead_code, reason = "the example's own `main` is not run by the test")]
mod overview;

use std::collections::BTreeSet;
use std::path::PathBuf;

use bevy::prelude::*;
use bevy_pluim::WidgetsPlugin;
use bevy_pluim::light_dark_toggle::ThemePreference;
use bevy_pluim::select::{Item, SelectionParam};
use bevy_pluim::stack::StackItem;
use bevy_pluim::tab_bar::TabBar;
use bevy_stagecraft::{Check, HeadlessPlugins, Recorder, Scenario, Step, Tolerance};

/// The update that opens the page: the first page is built by then, which a `Stack` needs in
/// order to hide it.
const OPEN_FRAME: u32 = 10;
/// Updates before the picture, by which the animations of the opened page are over.
const REST_FRAMES: u32 = 120;
/// Room for the antialiasing of another version of the software GPU, well below a moved edge.
const CHANNEL_TOLERANCE: u8 = 4;
const PIXEL_SHARE_TOLERANCE: f64 = 0.0001;

macro_rules! pages {
    ($($test:ident: $title:literal,)*) => {
        const PAGES: &[&str] = &[$($title),*];

        $(
            #[test]
            #[ignore = "needs a GPU: run by `just pictures`"]
            fn $test() {
                compare_page($title);
            }
        )*
    };
}

pages! {
    buttons: "Buttons",
    icon_buttons: "Icon buttons",
    labels: "Labels",
    tags: "Tags",
    lists: "Lists",
    combos: "Combos",
    filter_combos: "Filter combos",
    colors: "Colors",
    segmented_control: "Segmented control",
    light_dark_toggle: "Light dark toggle",
    filter_chips: "Filter chips",
    tabs_and_trails: "Tabs and trails",
    slider_and_stepper: "Slider and stepper",
    text_field: "Text field",
    toolbar: "Toolbar",
    gallery: "Gallery",
    cards_and_panels: "Cards and panels",
    collapsible_cards: "Collapsible cards",
    setting_rows: "Setting rows",
    scroll_area: "Scroll area",
    reveal: "Reveal",
    tooltip_and_toast: "Tooltip and toast",
    theme_editor: "Theme editor",
}

#[test]
#[ignore = "needs the `record` feature: run by `just pictures`"]
fn every_page_of_the_overview_has_a_picture_test_and_no_picture_is_left_over() {
    let mut app = App::new();
    app.add_plugins(HeadlessPlugins::default());
    add_overview(&mut app);
    app.finish();
    app.cleanup();
    app.update();

    let world = app.world_mut();
    let tabs: BTreeSet<String> = world
        .query_filtered::<&Item<String>, With<StackItem>>()
        .iter(world)
        .map(|item| item.data.clone())
        .collect();
    let tested: BTreeSet<String> = PAGES.iter().map(ToString::to_string).collect();
    assert_eq!(tabs, tested, "add the new page to `pages!`");

    let pictured: BTreeSet<String> = std::fs::read_dir(pictures())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    let expected: BTreeSet<String> = PAGES.iter().map(|title| slug(title)).collect();
    // A missing picture fails its page's test, which may still be writing it.
    let left_over: Vec<_> = pictured.difference(&expected).collect();
    assert!(
        left_over.is_empty(),
        "remove {left_over:?} from tests/pictures"
    );
}

fn pictures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pictures")
}

/// The directory of a page's pictures, as the tester names it after the scenario.
fn slug(title: &str) -> String {
    title.to_lowercase().replace(' ', "-")
}

fn add_overview(app: &mut App) {
    app.init_resource::<ClearColor>();
    app.add_plugins((
        bevy::scene::ScenePlugin,
        WidgetsPlugin,
        overview::OverviewPlugin,
    ));
}

fn compare_page(title: &'static str) {
    let failures: Vec<_> = [
        ("light", ThemePreference::Light),
        ("dark", ThemePreference::Dark),
    ]
    .into_iter()
    .flat_map(|(name, theme)| {
        let picture = Check::Screenshot {
            name: name.into(),
            of: None,
            tolerance: Tolerance::default()
                .with_colour(CHANNEL_TOLERANCE)
                .with_pixels(PIXEL_SHARE_TOLERANCE),
        };
        let scenario = Scenario::new(slug(title))
            .with_base_dir(pictures())
            .step(Step::check(picture));
        let checked = Recorder::new(move |app| {
            add_overview(app);
            app.insert_resource(theme);
        })
        .settle(move |world| rest_on(world, title))
        .scenario(scenario)
        .check()
        .unwrap();
        checked
            .scenarios
            .into_iter()
            .filter(|scenario| !scenario.passed())
            .map(move |scenario| format!("{name}: {:#?}", scenario.report.failures()))
    })
    .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[derive(Resource, Default)]
struct Frames(u32);

/// Opens the page, lets it come to rest and then stops time at zero, so that
/// spinners and progress bars are where they start.
fn rest_on(world: &mut World, title: &'static str) -> bool {
    let mut frames = world.get_resource_or_init::<Frames>();
    frames.0 += 1;
    let frames = frames.0;
    if frames == OPEN_FRAME {
        world.run_system_cached_with(open_page, title).unwrap();
    }
    if frames == REST_FRAMES {
        world.run_system_cached_with(assert_shown, title).unwrap();
        let mut time = Time::<Virtual>::default();
        time.pause();
        world.insert_resource(time);
    }
    // Two more updates, for the systems that read the stopped time.
    frames >= REST_FRAMES + 2
}

/// Keeps a picture of the wrong page from being stored.
fn assert_shown(
    title: In<&'static str>,
    pages: Query<(Entity, &Name, &Node)>,
    children: Query<&Children>,
    texts: Query<&Text>,
) {
    let shown: Vec<_> = pages
        .iter()
        .filter(|(_, name, node)| name.as_str() == "Page" && node.display != Display::None)
        .map(|(page, ..)| page)
        .collect();
    let headed = |page| {
        children
            .iter_descendants(page)
            .any(|part| texts.get(part).is_ok_and(|text| text.0 == *title))
    };
    assert!(
        matches!(shown[..], [page] if headed(page)),
        "{} is not the one page shown",
        *title
    );
}

fn open_page(
    title: In<&'static str>,
    bar: Single<Entity, With<TabBar>>,
    tabs: Query<(Entity, &Item<String>), With<StackItem>>,
    mut selections: SelectionParam,
) {
    let Some((tab, _)) = tabs.iter().find(|(_, item)| item.data == *title) else {
        panic!("the overview has no page {}", *title);
    };
    selections.update_selection(*bar, |selection| selection.set_selection([tab]));
}
