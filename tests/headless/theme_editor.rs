//! `theme_editor` tests.

use crate::helpers::{
    count_toasts, headless_app, select_by_text, single_entity_with, ui_root_count,
};
use crate::overview;
use bevy::MinimalPlugins;
use bevy::asset::AssetPlugin;
use bevy::camera::ClearColor;
use bevy::input::InputPlugin;
use bevy::picking::DefaultPickingPlugins;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use bevy::window::WindowPlugin;
use bevy_pluim::UiRoot;
use bevy_pluim::WidgetsPlugin;
use bevy_pluim::numeric_stepper::Value;
use bevy_pluim::push_button::PushButton;
use bevy_pluim::select::{Item, Selection, SelectionValue};
use bevy_pluim::tab_bar::TabBar;
use bevy_pluim::theme::{DEFAULT_LIGHT_THEME_COLORS, Theme, ThemeMode};
use bevy_pluim::theme_editor::{
    ThemeEditor, ThemeEditorRefs, ThemeParameterEditor, theme_parameters,
};
use bevy_pluim::toast::Toast;

fn theme_editor_app() -> App {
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
    let bar = single_entity_with::<TabBar>(&mut app);
    select_by_text(&mut app, bar, "Theme editor");
    for _ in 0..6 {
        app.update();
    }
    app
}

#[test]
fn the_theme_editor_has_a_row_for_each_editable_color_slot() {
    let mut app = theme_editor_app();
    assert_eq!(ui_root_count(&mut app), 1);
    let slots = bevy_pluim::theme_editor::editable_color_slots();
    assert!(slots.len() > 20);
    let world = app.world_mut();
    assert_eq!(
        world
            .query::<&bevy_pluim::theme_editor::ThemeColorSlot>()
            .iter(world)
            .count(),
        slots.len()
    );
    assert_eq!(
        world
            .query::<&bevy_pluim::theme_editor::ThemeColorSwatch>()
            .iter(world)
            .count(),
        slots.len()
    );
}

#[test]
fn picking_a_color_in_the_theme_editor_sets_that_slot_of_the_theme_in_use() {
    let mut app = theme_editor_app();
    let (combo, items) = {
        let world = app.world_mut();
        let combo = world
            .query::<(Entity, &bevy_pluim::theme_editor::ThemeColorSlot)>()
            .iter(world)
            .find(|(_, slot)| slot.0 == "accent")
            .map(|(e, _)| e)
            .unwrap();
        let red = world
            .query::<&Item<Color>>()
            .iter(world)
            .map(|i| i.data)
            .nth(60)
            .unwrap();
        (combo, red)
    };
    let picked = {
        let world = app.world_mut();
        world
            .query::<(Entity, &Item<Color>)>()
            .iter(world)
            .find(|(_, i)| i.data == items)
            .map(|(e, _)| e)
            .unwrap()
    };
    let dark_before = app
        .world()
        .get_resource::<Theme>()
        .unwrap()
        .colors_of(ThemeMode::Dark);
    app.world_mut()
        .entity_mut(combo)
        .insert(Selection::Value(SelectionValue::ZeroOrOne(Some(picked))));
    for _ in 0..3 {
        app.update();
    }
    let theme = app.world().get_resource::<Theme>().unwrap();
    let mode = theme.mode();
    assert_eq!(
        bevy_pluim::theme_editor::color_slot(theme.colors(), "accent"),
        Some(items)
    );
    assert_eq!(
        bevy_pluim::theme_editor::color_slot(&theme.colors_of(mode), "accent"),
        Some(items)
    );
    if mode == ThemeMode::Light {
        assert_eq!(theme.colors_of(ThemeMode::Dark), dark_before);
    }
}

fn pick_accent_in_the_theme_editor(app: &mut App) -> Color {
    let combo = {
        let world = app.world_mut();
        world
            .query::<(Entity, &bevy_pluim::theme_editor::ThemeColorSlot)>()
            .iter(world)
            .find(|(_, slot)| slot.0 == "accent")
            .map(|(e, _)| e)
            .unwrap()
    };
    let (picked, color) = {
        let world = app.world_mut();
        let color = world
            .query::<&Item<Color>>()
            .iter(world)
            .map(|i| i.data)
            .nth(60)
            .unwrap();
        let picked = world
            .query::<(Entity, &Item<Color>)>()
            .iter(world)
            .find(|(_, i)| i.data == color)
            .map(|(e, _)| e)
            .unwrap();
        (picked, color)
    };
    app.world_mut()
        .entity_mut(combo)
        .insert(Selection::Value(SelectionValue::ZeroOrOne(Some(picked))));
    for _ in 0..3 {
        app.update();
    }
    color
}

#[test]
fn picking_a_color_in_the_theme_editor_in_dark_mode_sets_the_dark_half_only() {
    let mut app = theme_editor_app();
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .light_dark_toggle();
    app.update();
    app.update();
    let before = app.world().get_resource::<Theme>().unwrap().clone();
    assert_eq!(before.mode(), ThemeMode::Dark);

    let red = pick_accent_in_the_theme_editor(&mut app);

    let theme = app.world().get_resource::<Theme>().unwrap();
    assert_eq!(theme.mode(), ThemeMode::Dark);
    assert_ne!(
        bevy_pluim::theme_editor::color_slot(&before.colors_of(ThemeMode::Dark), "accent"),
        Some(red),
        "the pick is a change"
    );
    assert_eq!(
        bevy_pluim::theme_editor::color_slot(&theme.colors_of(ThemeMode::Dark), "accent"),
        Some(red)
    );
    assert_eq!(
        bevy_pluim::theme_editor::color_slot(theme.colors(), "accent"),
        Some(red)
    );
    assert_eq!(
        theme.colors_of(ThemeMode::Light),
        before.colors_of(ThemeMode::Light)
    );
}

/// The color of the item selected in the theme editor's `background_primary` combo.
fn background_combo_color(app: &mut App) -> Option<Color> {
    let world = app.world_mut();
    let combo = world
        .query::<(Entity, &bevy_pluim::theme_editor::ThemeColorSlot)>()
        .iter(world)
        .find(|(_, slot)| slot.0 == "background_primary")
        .map(|(e, _)| e)
        .unwrap();
    let selected = match world.get::<Selection>(combo).unwrap() {
        Selection::Value(value) => value.single(),
        Selection::Ref(_) => None,
    };
    selected.map(|item| world.get::<Item<Color>>(item).unwrap().data)
}

#[derive(Resource, Default)]
struct ThemeWrites(usize);

#[test]
fn deselecting_the_theme_editors_selected_color_keeps_it_shown() {
    let mut app = theme_editor_app();
    let shown = background_combo_color(&mut app);
    assert!(shown.is_some());
    let before = app.world().get_resource::<Theme>().unwrap().clone();
    let world = app.world_mut();
    let combo = world
        .query::<(Entity, &bevy_pluim::theme_editor::ThemeColorSlot)>()
        .iter(world)
        .find(|(_, slot)| slot.0 == "background_primary")
        .map(|(e, _)| e)
        .unwrap();
    world
        .entity_mut(combo)
        .insert(Selection::Value(SelectionValue::ZeroOrOne(None)));
    app.update();
    assert_eq!(background_combo_color(&mut app), shown);
    let theme = app.world().get_resource::<Theme>().unwrap();
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        assert_eq!(theme.colors_of(mode), before.colors_of(mode));
    }
}

#[test]
fn the_theme_editor_combos_follow_the_theme_without_writing_to_it() {
    let mut app = theme_editor_app();
    app.init_resource::<ThemeWrites>().add_systems(
        Last,
        (|mut writes: ResMut<ThemeWrites>| writes.0 += 1).run_if(resource_changed::<Theme>),
    );
    for _ in 0..3 {
        app.update();
    }
    let background_of = |app: &App, mode| {
        let theme = app.world().get_resource::<Theme>().unwrap();
        bevy_pluim::theme_editor::color_slot(&theme.colors_of(mode), "background_primary")
    };
    assert_eq!(
        background_combo_color(&mut app),
        background_of(&app, ThemeMode::Light)
    );

    let palette_color = bevy_pluim::tailwind::COLORS[60].color;
    for (mode, color, shown) in [
        (ThemeMode::Light, palette_color, Some(palette_color)),
        (ThemeMode::Light, Color::srgb(0.1, 0.2, 0.3), None),
        (ThemeMode::Dark, palette_color, Some(palette_color)),
    ] {
        app.world_mut().get_resource_mut::<ThemeWrites>().unwrap().0 = 0;
        let mut theme = app.world_mut().get_resource_mut::<Theme>().unwrap();
        let mut colors = theme.colors_of(mode);
        assert!(bevy_pluim::theme_editor::set_color_slot(
            &mut colors,
            "background_primary",
            color
        ));
        theme.set_colors(mode, colors);
        theme.set_mode(mode);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(background_combo_color(&mut app), shown);
        assert_eq!(background_of(&app, mode), Some(color));
        assert_eq!(app.world().get_resource::<ThemeWrites>().unwrap().0, 1);
    }
}

#[test]
fn the_theme_editor_pair_source_has_both_blocks_and_follows_an_edit_to_the_dark_half() {
    let mut theme = Theme::default();
    let source = overview::theme_editor::pair_source(&theme);
    assert!(source.contains("const LIGHT: ThemeColors = ThemeColors {\n"));
    assert!(source.contains("const DARK: ThemeColors = ThemeColors {\n"));

    let mut dark = theme.colors_of(ThemeMode::Dark);
    assert!(bevy_pluim::theme_editor::set_color_slot(
        &mut dark,
        "accent",
        Color::srgba(0.25, 0.5, 0.75, 1.0)
    ));
    theme.set_colors(ThemeMode::Dark, dark);
    let edited = overview::theme_editor::pair_source(&theme);
    let (light_block, dark_block) = edited.split_once("const DARK").unwrap();
    assert!(dark_block.contains("    accent: Color::srgba(0.25, 0.5, 0.75, 1"));
    assert!(!light_block.contains("0.25, 0.5, 0.75"));
    assert_eq!(
        light_block,
        overview::theme_editor::pair_source(&Theme::default())
            .split_once("const DARK")
            .unwrap()
            .0,
        "the light block is untouched"
    );
}

#[test]
fn activating_the_theme_editors_export_button_spawns_a_toast_under_the_ui_root() {
    let mut app = theme_editor_app();
    let export = {
        let world = app.world_mut();
        let label = world
            .query::<(&Text, &ChildOf)>()
            .iter(world)
            .find(|(text, _)| text.0 == "Export")
            .map(|(_, child_of)| child_of.parent())
            .unwrap();
        assert!(
            world.get::<PushButton>(label).is_some(),
            "the label is in a PushButton"
        );
        label
    };
    let root = {
        let world = app.world_mut();
        world
            .query_filtered::<Entity, With<UiRoot>>()
            .single(world)
            .unwrap()
    };
    assert_eq!(count_toasts(&mut app), 0);

    app.world_mut().trigger(Activate { entity: export });
    app.update();
    app.update();

    let world = app.world_mut();
    let toasts: Vec<Entity> = world
        .query_filtered::<Entity, With<Toast>>()
        .iter(world)
        .collect();
    assert_eq!(toasts.len(), 1);
    assert!(
        world
            .get::<ChildOf>(toasts[0])
            .is_some_and(|child_of| child_of.parent() == root
                || world
                    .get::<ChildOf>(child_of.parent())
                    .is_some_and(|stack| stack.parent() == root)),
        "the toast is under the UI root (directly or in its stack)"
    );
}

#[test]
fn the_theme_editor_exports_every_color_slot_as_rust_text() {
    use bevy::reflect::structs::Struct as _;
    let source = overview::theme_editor::colors_source("LIGHT", &DEFAULT_LIGHT_THEME_COLORS);
    assert!(source.starts_with("const LIGHT: ThemeColors = ThemeColors {\n"));
    assert!(source.ends_with("};\n"));
    let lines = source.lines().count();
    assert_eq!(lines, DEFAULT_LIGHT_THEME_COLORS.field_len() + 2);
    assert!(source.contains("    accent: Color::srgba("));
}

#[test]
fn every_number_of_the_theme_has_a_row_in_the_theme_editor() {
    use bevy::reflect::structs::Struct as _;
    let theme = Theme::default();
    let names: Vec<&str> = theme_parameters().iter().map(|p| p.name).collect();
    for i in 0..theme.field_len() {
        let field = theme.name_at(i).unwrap();
        let value = theme.field_at(i).unwrap();
        if value.try_downcast_ref::<Val>().is_some() || value.try_downcast_ref::<f32>().is_some() {
            assert!(names.contains(&field), "`{field}` has no row");
        } else if value.try_downcast_ref::<UiRect>().is_some() {
            for side in ["left", "right", "top", "bottom"] {
                let name = format!("{field}.{side}");
                assert!(names.contains(&name.as_str()), "`{name}` has no row");
            }
        } else if value.try_downcast_ref::<ShadowStyle>().is_some() {
            assert!(
                names.iter().any(|n| n.starts_with(&format!("{field}."))),
                "`{field}` has no row"
            );
        }
    }
    let mut sorted = names.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), names.len());
}

#[test]
fn a_theme_parameter_reads_what_it_sets_and_stays_in_its_range() {
    for parameter in theme_parameters() {
        let mut theme = Theme::default();
        parameter.apply(&mut theme, parameter.max + 100.0);
        assert!(
            (parameter.value(&theme) - parameter.max).abs() < f32::EPSILON,
            "{}",
            parameter.name
        );
        parameter.apply(&mut theme, parameter.min - 100.0);
        assert!(
            (parameter.value(&theme) - parameter.min).abs() < f32::EPSILON,
            "{}",
            parameter.name
        );
        let middle = f32::midpoint(parameter.min, parameter.max).round();
        parameter.apply(&mut theme, middle);
        assert!((parameter.value(&theme) - middle).abs() < f32::EPSILON);
        let mut expected = Theme::default();
        parameter.apply(&mut expected, middle);
        assert_eq!(format!("{theme:?}"), format!("{expected:?}"));
    }
}

fn editor_stepper(app: &mut App, name: &str) -> Entity {
    let world = app.world_mut();
    world
        .query::<(Entity, &ThemeParameterEditor)>()
        .iter(world)
        .find(|(_, editor)| editor.0 == name)
        .map(|(entity, _)| entity)
        .unwrap()
}

#[test]
fn the_theme_editor_has_a_stepper_for_each_number_showing_the_value_in_the_theme() {
    let mut app = theme_editor_app();
    let count = {
        let world = app.world_mut();
        world.query::<&ThemeParameterEditor>().iter(world).count()
    };
    assert_eq!(count, theme_parameters().len());
    let stepper = editor_stepper(&mut app, "control_radius");
    let value = app.world().entity(stepper).get::<Value>().unwrap();
    assert_eq!(value.as_f32(), Some(8.0));
}

#[test]
fn stepping_a_number_in_the_theme_editor_sets_it_in_the_theme_and_only_it() {
    let mut app = theme_editor_app();
    let before = app.world().get_resource::<Theme>().unwrap().clone();
    let stepper = editor_stepper(&mut app, "control_radius");
    app.world_mut()
        .trigger(bevy_pluim::numeric_stepper::ValueChange {
            entity: stepper,
            value: Value::new_f32(14.0, 0.0, 32.0, 1.0).unwrap(),
        });
    app.update();
    app.update();
    let theme = app.world().get_resource::<Theme>().unwrap();
    assert_eq!(theme.control_radius, Val::Px(14.0));
    let mut expected = before;
    expected.control_radius = Val::Px(14.0);
    assert_eq!(format!("{theme:?}"), format!("{expected:?}"));
}

#[test]
fn the_theme_editor_edits_the_padding_sides_and_the_shadow_geometry_too() {
    let mut app = theme_editor_app();
    for (name, check) in [
        (
            "item_padding.top",
            (|t: &Theme| t.item_padding.top) as fn(&Theme) -> Val,
        ),
        ("compact_button_padding.left", |t| {
            t.compact_button_padding.left
        }),
        ("color_button_padding.bottom", |t| {
            t.color_button_padding.bottom
        }),
        ("shadow_style.blur_radius", |t| t.large_shadow().blur_radius),
    ] {
        let stepper = editor_stepper(&mut app, name);
        app.world_mut()
            .trigger(bevy_pluim::numeric_stepper::ValueChange {
                entity: stepper,
                value: Value::new_f32(17.0, 0.0, 40.0, 1.0).unwrap(),
            });
        app.update();
        app.update();
        assert_eq!(
            check(app.world().get_resource::<Theme>().unwrap()),
            Val::Px(17.0),
            "{name}"
        );
    }
}

#[test]
fn a_change_to_the_theme_moves_the_steppers_of_the_theme_editor() {
    let mut app = theme_editor_app();
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .font_size_body = 21.0;
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .item_padding
        .left = Val::Px(9.0);
    for _ in 0..3 {
        app.update();
    }
    let body = editor_stepper(&mut app, "font_size_body");
    assert_eq!(
        app.world().entity(body).get::<Value>().unwrap().as_f32(),
        Some(21.0)
    );
    let left = editor_stepper(&mut app, "item_padding.left");
    assert_eq!(
        app.world().entity(left).get::<Value>().unwrap().as_f32(),
        Some(9.0)
    );
}

#[test]
fn the_theme_editor_says_which_half_it_edits_and_follows_the_toggle() {
    let mut app = theme_editor_app();
    let label_text = |app: &mut App| {
        let world = app.world_mut();
        let editor = world
            .query_filtered::<&ThemeEditorRefs, With<ThemeEditor>>()
            .single(world)
            .unwrap()
            .mode_label();
        world.entity(editor).get::<Text>().unwrap().0.clone()
    };
    assert_eq!(label_text(&mut app), "Editing the light theme");
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .light_dark_toggle();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(label_text(&mut app), "Editing the dark theme");
}

#[test]
fn the_theme_editor_is_a_library_widget_that_needs_no_example_code() {
    let mut app = headless_app();
    let editor = app.world_mut().spawn((ThemeEditor, Node::default())).id();
    for _ in 0..6 {
        app.update();
    }
    let refs = *app.world().entity(editor).get::<ThemeEditorRefs>().unwrap();
    assert!(app.world().get_entity(refs.scroll_area()).is_ok());
    let slots = {
        let world = app.world_mut();
        world
            .query::<&bevy_pluim::theme_editor::ThemeColorSlot>()
            .iter(world)
            .count()
    };
    assert_eq!(
        slots,
        bevy_pluim::theme_editor::editable_color_slots().len()
    );
    app.world_mut().entity_mut(editor).despawn();
    for _ in 0..2 {
        app.update();
    }
    assert!(app.world().get_entity(refs.colors()).is_err());
    let left = {
        let world = app.world_mut();
        world.query::<&ThemeParameterEditor>().iter(world).count()
    };
    assert_eq!(left, 0);
}

#[test]
fn the_theme_editor_example_exports_the_numbers_as_a_theme_function() {
    let source = overview::theme_editor::theme_source(&Theme::default());
    assert!(source.contains("const LIGHT: ThemeColors"));
    assert!(source.contains("fn theme() -> Theme {"));
    assert!(source.contains("        control_radius: Val::Px(8.0),"));
    assert!(source.contains("        font_size_body: 15.0,"));
    assert!(source.contains("        item_padding: UiRect {\n            left: Val::Px(12.0),"));
    assert!(source.contains("    // shadow blur_radius: 8.0"));
    assert!(source.contains("..Theme::with_colors(LIGHT, DARK)"));
    assert_eq!(
        source.matches('{').count(),
        source.matches('}').count(),
        "balanced braces"
    );
}

fn warnings_during(app: &mut App, frames: usize) -> Vec<String> {
    use bevy::log::tracing::{self, Level, field::Visit};
    use bevy::log::tracing_subscriber::{self, layer::SubscriberExt};
    use std::sync::{Arc, Mutex};

    struct Message(String);
    impl Visit for Message {
        fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
            if field.name() == "message" {
                self.0 = format!("{value:?}");
            }
        }
    }
    struct Warnings(Arc<Mutex<Vec<String>>>);
    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Warnings {
        fn on_event(
            &self,
            event: &tracing::Event<'_>,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            if *event.metadata().level() == Level::WARN
                && let Ok(mut all) = self.0.lock()
            {
                let mut message = Message(String::new());
                event.record(&mut message);
                all.push(message.0);
            }
        }
    }

    let seen = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::registry().with(Warnings(seen.clone()));
    // The subscriber is thread-local, so the systems must run on this thread.
    app.edit_schedule(Update, |schedule| {
        schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
    });
    tracing::subscriber::with_default(subscriber, || {
        for _ in 0..frames {
            app.update();
        }
    });
    seen.lock().unwrap().clone()
}

fn theme_editor_over(edit: impl FnOnce(&mut Theme)) -> (App, Vec<String>) {
    let mut app = headless_app();
    edit(&mut app.world_mut().get_resource_mut::<Theme>().unwrap());
    app.world_mut().spawn((ThemeEditor, Node::default()));
    let warnings = warnings_during(&mut app, 6);
    (app, warnings)
}

fn step_editor_to(app: &mut App, name: &str, value: f32) {
    let stepper = editor_stepper(app, name);
    app.world_mut()
        .trigger(bevy_pluim::numeric_stepper::ValueChange {
            entity: stepper,
            value: Value::new_f32(value, 0.0, 100.0, 1.0).unwrap(),
        });
    app.update();
    app.update();
}

#[test]
fn a_theme_number_above_its_range_still_has_a_row_with_the_range_widened_to_it() {
    let (mut app, _) = theme_editor_over(|theme| {
        theme.control_radius = Val::Px(50.0);
        theme.font_size_body = 60.0;
        theme.scroll_bar_width = Val::Px(0.5);
    });
    let count = {
        let world = app.world_mut();
        world.query::<&ThemeParameterEditor>().iter(world).count()
    };
    assert_eq!(count, theme_parameters().len(), "a row is missing");
    for (name, shown) in [
        ("control_radius", 50.0),
        ("font_size_body", 60.0),
        ("scroll_bar_width", 0.5),
    ] {
        let stepper = editor_stepper(&mut app, name);
        let value = app.world().entity(stepper).get::<Value>().unwrap();
        assert_eq!(value.as_f32(), Some(shown), "{name}");
    }

    let stepper = editor_stepper(&mut app, "control_radius");
    assert!(
        !app.world()
            .entity(stepper)
            .get::<Value>()
            .unwrap()
            .can_increment()
    );
    assert!(
        app.world()
            .entity(stepper)
            .get::<Value>()
            .unwrap()
            .can_decrement()
    );
    step_editor_to(&mut app, "control_radius", 49.0);
    assert_eq!(
        app.world().get_resource::<Theme>().unwrap().control_radius,
        Val::Px(49.0)
    );
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .control_radius = Val::Px(70.0);
    for _ in 0..3 {
        app.update();
    }
    let stepper = editor_stepper(&mut app, "control_radius");
    assert_eq!(
        app.world().entity(stepper).get::<Value>().unwrap().as_f32(),
        Some(70.0)
    );
}

#[test]
fn a_theme_number_that_is_nan_still_has_a_row_at_its_minimum_and_a_warning_names_it() {
    let (mut app, warnings) = theme_editor_over(|theme| {
        theme.font_size_body = f32::NAN;
        theme.panel_radius = Val::Px(f32::INFINITY);
    });
    let count = {
        let world = app.world_mut();
        world.query::<&ThemeParameterEditor>().iter(world).count()
    };
    assert_eq!(count, theme_parameters().len(), "a row is missing");
    for (name, minimum) in [("font_size_body", 6.0), ("panel_radius", 0.0)] {
        let stepper = editor_stepper(&mut app, name);
        assert_eq!(
            app.world().entity(stepper).get::<Value>().unwrap().as_f32(),
            Some(minimum),
            "{name}"
        );
        assert_eq!(
            warnings.iter().filter(|w| w.contains(name)).count(),
            1,
            "{name}: {warnings:?}"
        );
    }
    assert!(
        app.world()
            .get_resource::<Theme>()
            .unwrap()
            .font_size_body
            .is_nan()
    );
    step_editor_to(&mut app, "font_size_body", 16.0);
    assert!(
        (app.world().get_resource::<Theme>().unwrap().font_size_body - 16.0).abs() < f32::EPSILON
    );
}

#[test]
fn a_theme_number_that_is_not_in_pixels_shows_0_and_is_warned_about_once() {
    let (mut app, warnings) = theme_editor_over(|theme| {
        theme.border_thickness = Val::Percent(50.0);
        theme.item_padding.left = Val::Auto;
    });
    let count = {
        let world = app.world_mut();
        world.query::<&ThemeParameterEditor>().iter(world).count()
    };
    assert_eq!(count, theme_parameters().len(), "a row is missing");
    let stepper = editor_stepper(&mut app, "border_thickness");
    assert_eq!(
        app.world().entity(stepper).get::<Value>().unwrap().as_f32(),
        Some(0.0)
    );
    for name in ["border_thickness", "item_padding.left"] {
        assert_eq!(
            warnings.iter().filter(|w| w.contains(name)).count(),
            1,
            "{name}: {warnings:?}"
        );
    }
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .panel_radius = Val::Px(12.0);
    let again = warnings_during(&mut app, 3);
    assert!(again.is_empty(), "{again:?}");
    step_editor_to(&mut app, "border_thickness", 2.0);
    assert_eq!(
        app.world()
            .get_resource::<Theme>()
            .unwrap()
            .border_thickness,
        Val::Px(2.0)
    );
}
