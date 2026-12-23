//! `examples` tests.

use crate::helpers::{select_by_text, single_entity_with, ui_root_count};
use crate::hud_ui;
use crate::overview;
use bevy::MinimalPlugins;
use bevy::asset::AssetPlugin;
use bevy::camera::ClearColor;
use bevy::input::InputPlugin;
use bevy::picking::DefaultPickingPlugins;
use bevy::prelude::*;
use bevy::window::WindowPlugin;
use bevy_pluim::WidgetsPlugin;
use bevy_pluim::list::ItemView;
use bevy_pluim::numeric_stepper::NumericStepper;
use bevy_pluim::panel::Panel;
use bevy_pluim::slider::Slider;
use bevy_pluim::tab_bar::{TabBar, TabBarTab};
use bevy_pluim::toolbar::ToolbarButton;

#[test]
fn the_hud_example_builds_and_runs() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(WindowPlugin {
        primary_window: None,
        ..default()
    });
    app.add_plugins(InputPlugin);
    app.add_plugins(DefaultPickingPlugins);
    // The HUD is spawned from scenes (`bsn!`), which need the asset and scene plugins.
    app.add_plugins((AssetPlugin::default(), bevy::scene::ScenePlugin));
    app.init_resource::<ClearColor>();
    app.init_resource::<Assets<Image>>();
    app.add_plugins((WidgetsPlugin, hud_ui::HudPlugin));
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(ui_root_count(&mut app), 1);
    let world = app.world_mut();
    assert_eq!(world.query::<&Panel>().iter(world).count(), 2);
    assert_eq!(world.query::<&ItemView>().iter(world).count(), 4);
    assert_eq!(world.query::<&Slider>().iter(world).count(), 1);
    assert_eq!(world.query::<&ToolbarButton>().iter(world).count(), 9);
}

#[test]
fn the_overview_example_builds_and_every_page_runs() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(WindowPlugin {
        primary_window: None,
        ..default()
    });
    app.add_plugins(InputPlugin);
    app.add_plugins(DefaultPickingPlugins);
    app.add_plugins((AssetPlugin::default(), bevy::scene::ScenePlugin));
    app.init_resource::<ClearColor>();
    app.init_resource::<Assets<Image>>();
    app.add_plugins((WidgetsPlugin, overview::OverviewPlugin));
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(ui_root_count(&mut app), 1);
    let bar = single_entity_with::<TabBar>(&mut app);
    let pages = [
        "Buttons",
        "Icon buttons",
        "Labels",
        "Tags",
        "Lists",
        "Combos",
        "Filter combos",
        "Colors",
        "Segmented control",
        "Light dark toggle",
        "Filter chips",
        "Tabs and trails",
        "Slider and stepper",
        "Text field",
        "Toolbar",
        "Gallery",
        "Cards and panels",
        "Collapsible cards",
        "Setting rows",
        "Scroll area",
        "Reveal",
        "Tooltip and toast",
        "Theme editor",
    ];
    {
        let world = app.world_mut();
        assert_eq!(world.query::<&TabBarTab>().iter(world).count(), pages.len());
    }
    for page in pages {
        select_by_text(&mut app, bar, page);
        for _ in 0..4 {
            app.update();
        }
        let world = app.world_mut();
        let texts = world
            .query::<&Text>()
            .iter(world)
            .filter(|text| text.0 == page)
            .count();
        assert_eq!(texts, 2, "the {page} page has its header");
        let unbuilt = world
            .query_filtered::<(), (With<NumericStepper>, Without<Children>)>()
            .iter(world)
            .count();
        assert_eq!(unbuilt, 0, "every stepper on the {page} page is built");
    }
    assert_eq!(ui_root_count(&mut app), 1);
}
