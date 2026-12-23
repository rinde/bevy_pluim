//! The widget scenarios of `tests/ron/`, played in a real window.
//!
//! `--run-all` plays every scenario unattended and exits non-zero if one failed
//! (`just gallery-test`); other words filter files by name, as in `cargo test`.

#[path = "../tests/common/mod.rs"]
#[expect(
    dead_code,
    reason = "the headless app of `common` is only for the tests; the gallery needs its root node"
)]
mod common;
#[path = "../tests/widgets_check/mod.rs"]
mod widgets_check;
#[path = "../tests/widgets_setup/mod.rs"]
#[expect(dead_code, reason = "the screens' `Clicks` are only read by the tests")]
mod widgets_setup;

use std::fs;
use std::path::Path;

use bevy::app::AppExit;
use bevy::camera::Camera2d;
use bevy::prelude::*;
use bevy_pluim::select::{ItemOf, Selection};
use bevy_pluim::theme::Theme;
use bevy_pluim::{UiRoot, WidgetsPlugin};
use bevy_stagecraft::{
    AppSetup, Gallery, GalleryEntry, GalleryPlugin, NotUnderTest, Registry, Scenario,
};
use widgets_setup::{Clicks, CurrentScreen, WidgetsSetup};

const SCENARIOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/ron");

/// Where recordings are written.
const RECORDINGS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/recordings");

/// Scenario file groups by name prefix. Put a longer prefix before the shorter one it starts with.
const GROUPS: [(&str, &str); 44] = [
    ("push_button", "PushButton"),
    ("link", "Link"),
    ("list", "List"),
    ("virtual_list", "VirtualList"),
    ("combo", "Combo"),
    ("filter_combo", "FilterCombo"),
    ("theme_editor", "ThemeEditor"),
    ("color_palette_combo", "ColorPaletteCombo"),
    ("color_palette", "ColorPalette"),
    ("color_push_button", "ColorPushButton"),
    ("numeric_stepper", "NumericStepper"),
    ("slider", "Slider"),
    ("spinner", "Spinner"),
    ("checkbox", "Checkbox"),
    ("switch", "Switch"),
    ("scroll_area", "ScrollArea"),
    ("segmented_control", "SegmentedControl"),
    ("light_dark_toggle", "LightDarkToggle"),
    ("filter_chips", "FilterChips"),
    ("toolbar", "Toolbar"),
    ("gallery", "Gallery"),
    ("breadcrumbs", "BreadCrumbs"),
    ("stack", "Stack"),
    ("tabs", "Stack"),
    ("tab_bar", "TabBar"),
    ("panel", "Panel"),
    ("modal", "Modal"),
    ("confirm_dialog", "ConfirmDialog"),
    ("popover", "Popover"),
    ("menu", "Menu"),
    ("context_menu", "ContextMenu"),
    ("setting_row", "SettingRow"),
    ("badge", "Badge"),
    ("line_badge", "LineBadge"),
    ("icon_button", "IconButton"),
    ("tooltip", "Tooltip"),
    ("toast", "Toast"),
    ("progress_bar", "ProgressBar"),
    ("callout", "Callout"),
    ("reveal", "Reveal"),
    ("text_field", "TextField"),
    ("theme", "Theme"),
    ("accessibility", "Accessibility"),
    ("accessible", "Accessibility"),
];

/// The group for files that match no prefix of [`GROUPS`].
const OTHER_GROUP: &str = "Selection";

fn start_screen(world: &mut World) {
    if let Err(error) = WidgetsSetup::Buttons.build(world) {
        error!("cannot build the first screen: {error}");
    }
}

/// Removes the scenario's UI, cameras and selections, but not the gallery's, and resets the theme.
fn reset_app(world: &mut World) {
    let mut doomed: Vec<Entity> = world
        .query_filtered::<Entity, (With<UiRoot>, Without<NotUnderTest>)>()
        .iter(world)
        .collect();
    doomed.extend(
        world
            .query_filtered::<Entity, (With<Camera2d>, Without<NotUnderTest>)>()
            .iter(world),
    );
    doomed.extend(
        world
            .query_filtered::<Entity, With<Selection>>()
            .iter(world),
    );
    doomed.extend(world.query_filtered::<Entity, With<ItemOf>>().iter(world));
    for entity in doomed {
        // A root's descendants go with it; one may already be gone.
        if let Ok(entity) = world.get_entity_mut(entity) {
            entity.despawn();
        }
    }
    world.insert_resource(Theme::default());
    world.remove_resource::<CurrentScreen>();
    world.remove_resource::<Clicks>();
}

fn description(text: &str) -> String {
    text.lines()
        .map_while(|line| line.strip_prefix("//"))
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Every file in `dir` whose name contains one of `filters` (all if none), grouped by widget.
fn catalogue(dir: &Path, registry: &Registry, filters: &[String]) -> Gallery {
    let mut paths: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|file| file.ok().map(|file| file.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "ron"))
        .filter(|path| {
            let name = path.to_string_lossy();
            filters.is_empty() || filters.iter().any(|filter| name.contains(filter.as_str()))
        })
        .collect();
    paths.sort();
    let mut groups: Vec<(&str, Vec<GalleryEntry>)> = Vec::new();
    for path in paths {
        let loaded = fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|text| {
                Scenario::from_ron_with(&text, registry)
                    .map(|scenario| (scenario, description(&text)))
                    .map_err(|error| error.to_string())
            });
        let (scenario, described) = match loaded {
            Ok(loaded) => loaded,
            Err(error) => {
                warn!("skipping {}: {error}", path.display());
                continue;
            }
        };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let group = GROUPS
            .iter()
            .find(|(prefix, _)| stem.starts_with(prefix))
            .map_or(OTHER_GROUP, |(_, group)| group);
        let entry = GalleryEntry::new(scenario).described(described);
        match groups.iter_mut().find(|(name, _)| *name == group) {
            Some((_, entries)) => entries.push(entry),
            None => groups.push((group, vec![entry])),
        }
    }
    groups
        .into_iter()
        .fold(Gallery::new(), |gallery, (name, entries)| {
            gallery.group(name, entries)
        })
}

fn main() -> AppExit {
    let registry = Registry::default();
    let filters: Vec<String> = std::env::args()
        .skip(1)
        .filter(|argument| !argument.starts_with('-'))
        .collect();
    let mut plugin = GalleryPlugin::new(catalogue(Path::new(SCENARIOS), &registry, &filters))
        .with_reset(reset_app)
        .with_export_dir(RECORDINGS);
    if std::env::args().any(|arg| arg == "--run-all") {
        plugin = plugin.with_run_all();
    }
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "bevy-pluim".into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(WidgetsPlugin)
        .add_plugins(plugin)
        .add_systems(Startup, start_screen)
        .run()
}
