//! `color_palette_combo` tests.

use crate::helpers::{
    BLUE, GREEN, RED, accessibility_changed_at, accessibility_node_of, check_naming_a_combo,
    check_that_hiding_a_panel_closes_the_combo, click, click_row, combo_square, combo_value,
    controls, expanded, headless_app, item_views, items_of, label, label_of, mislabel,
    no_entity_with, pointer_location, press_key_on, reset_accessibility_node, selected_colors,
    selection_colors, settle, settle_frames, single_entity_with, three_colors, typed_source,
};
use bevy::a11y::AccessibilityNode;
use bevy::ecs::system::RunSystemOnce;
use bevy::input_focus::InputFocus;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::{ComputedNode, FixedNode, Selected, UiGlobalTransform};
use bevy::ui_widgets::Activate;
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::UiRoot;
use bevy_pluim::color_palette::{ColorName, ColorPalette};
use bevy_pluim::color_palette_combo::{
    ColorPaletteCombo, ColorPaletteComboButton, ColorPaletteComboFloat, ColorPaletteComboRefs,
    ColorPaletteComboState as PaletteComboState, ColorPaletteDefault, ColorPaletteDefaultButton,
};
use bevy_pluim::color_push_button::ColorPushButton;
use bevy_pluim::float::Float;
use bevy_pluim::icon_button::ToggleState;
use bevy_pluim::list::ItemView;
use bevy_pluim::push_button::PushButton;
use bevy_pluim::select::{
    Item, ItemOf, ItemValues, ItemsRef, Selection, SelectionParam, SelectionValue,
};
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS, Theme, ThemeMode};

fn spawn_palette_combo(app: &mut App) -> (Entity, Entity) {
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((
            ColorPaletteCombo,
            Selection::builder()
                .zero_or_one()
                .build_with_items([Color::WHITE, Color::BLACK].map(|data| Item { data })),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    (combo, single_entity_with::<ColorPushButton>(app))
}

#[test]
fn an_open_palette_popup_follows_its_button_when_the_window_resizes() {
    let mut app = headless_app();
    let window = app
        .world_mut()
        .spawn((
            Window {
                resolution: (800, 600).into(),
                ..default()
            },
            PrimaryWindow,
        ))
        .id();
    let (combo, button) = spawn_palette_combo(&mut app);
    let popup = app
        .world()
        .get::<ColorPaletteComboRefs>(combo)
        .unwrap()
        .popup();
    let button_at = |app: &mut App, x: f32| {
        app.world_mut().entity_mut(button).insert((
            ComputedNode {
                size: Vec2::new(40.0, 20.0),
                inverse_scale_factor: 1.0,
                ..default()
            },
            UiGlobalTransform::from_translation(Vec2::new(x, 100.0)),
        ));
    };
    button_at(&mut app, 390.0);
    app.world_mut().entity_mut(popup).insert(ComputedNode {
        size: Vec2::new(100.0, 50.0),
        inverse_scale_factor: 1.0,
        ..default()
    });
    app.world_mut()
        .entity_mut(combo)
        .insert(PaletteComboState::Open);
    app.update();
    let left = |app: &App| app.world().get::<Node>(popup).unwrap().left;
    assert_eq!(left(&app), Val::Px(340.0));

    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .resolution
        .set(400.0, 300.0);
    button_at(&mut app, 190.0);
    app.update();
    assert_eq!(left(&app), Val::Px(140.0));
}

#[test]
fn the_root_refs_of_a_palette_combo_point_at_its_live_parts() {
    let mut app = headless_app();
    let (combo, button) = spawn_palette_combo(&mut app);
    let refs = *app.world().get::<ColorPaletteComboRefs>(combo).unwrap();
    assert_eq!(refs.button(), button);
    let world = app.world();
    assert!(world.entity(button).contains::<ColorPaletteComboButton>());
    assert_eq!(
        world.get::<Name>(button).map(Name::as_str),
        Some("ColorPaletteComboButton")
    );
    assert!(
        world
            .entity(refs.popup())
            .contains::<ColorPaletteComboFloat>()
    );
    assert!(world.entity(refs.palette()).contains::<ColorPalette>());

    app.world_mut().entity_mut(combo).insert(ColorPaletteCombo);
    app.update();
    let again = *app.world().get::<ColorPaletteComboRefs>(combo).unwrap();
    assert_eq!(again.popup(), refs.popup());
    let mut popups = app.world_mut().query::<&ColorPaletteComboFloat>();
    assert_eq!(popups.iter(app.world()).count(), 1);

    app.world_mut().entity_mut(combo).despawn();
    app.update();
    assert_eq!(popups.iter(app.world()).count(), 0);
    let mut palettes = app.world_mut().query::<&ColorPalette>();
    assert_eq!(palettes.iter(app.world()).count(), 0);
}

#[test]
fn a_color_palette_combo_button_says_whether_its_popup_is_open() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let (combo, button) = spawn_palette_combo(&mut app);
    assert_eq!(expanded(&app, button), Some(false), "closed to begin with");

    click(&mut app, button);
    assert_eq!(
        app.world().entity(combo).get::<PaletteComboState>(),
        Some(&PaletteComboState::Open)
    );
    assert_eq!(expanded(&app, button), Some(true));

    click(&mut app, button);
    assert_eq!(
        app.world().entity(combo).get::<PaletteComboState>(),
        Some(&PaletteComboState::Closed)
    );
    assert_eq!(expanded(&app, button), Some(false));
}

#[test]
fn a_color_palette_combo_button_writes_its_accessibility_node_only_when_the_color_changes() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let (combo, button) = spawn_palette_combo(&mut app);
    let before = accessibility_changed_at(&app, button);
    app.update();
    app.update();
    assert_eq!(accessibility_changed_at(&app, button), before, "idle");

    app.world_mut()
        .run_system_once(
            move |mut selections: SelectionParam, items: Query<(Entity, &Item<Color>)>| {
                let item = items
                    .iter()
                    .find(|(_, i)| i.data == Color::BLACK)
                    .unwrap()
                    .0;
                selections.update_selection(combo, |s| s.set_selection([item]));
            },
        )
        .unwrap();
    app.update();
    app.update();
    assert_ne!(accessibility_changed_at(&app, button), before, "changed");
    let after = accessibility_changed_at(&app, button);
    app.update();
    app.update();
    assert_eq!(accessibility_changed_at(&app, button), after, "idle again");
}

#[test]
fn a_swatch_and_the_combo_button_use_the_name_of_an_item_and_follow_its_changes() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let (combo, button) = spawn_palette_combo(&mut app);
    let root = app.world_mut().spawn(Node::default()).id();
    let palette = app
        .world_mut()
        .spawn((ColorPalette, Selection::reference(combo), ChildOf(root)))
        .id();
    app.update();
    app.update();
    let items = app.world().get::<ItemValues>(combo).unwrap().to_vec();
    let (white, black) = (items[0], items[1]);
    let swatches = item_views(&app, palette);
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(combo, |s| s.set_selection([white]));
        })
        .unwrap();

    let names = |app: &mut App, expected: [&str; 2]| {
        app.update();
        app.update();
        let labels: Vec<_> = swatches.iter().map(|s| label(app, *s).unwrap()).collect();
        assert_eq!(labels, expected);
        let node = app.world().get::<AccessibilityNode>(button).unwrap();
        assert_eq!(node.value(), Some(expected[0]));
        let written = |app: &App| {
            swatches
                .iter()
                .chain([&button])
                .map(|e| accessibility_changed_at(app, *e))
                .collect::<Vec<_>>()
        };
        let before = written(app);
        app.update();
        app.update();
        assert_eq!(written(app), before, "idle");
    };

    names(&mut app, ["#ffffff", "#000000"]);
    app.world_mut()
        .entity_mut(white)
        .insert(ColorName("Snow".into()));
    names(&mut app, ["Snow", "#000000"]);
    app.world_mut().get_mut::<ColorName>(white).unwrap().0 = "Chalk".into();
    app.world_mut()
        .entity_mut(black)
        .insert(ColorName("Soot".into()));
    names(&mut app, ["Chalk", "Soot"]);
    app.world_mut().entity_mut(white).remove::<ColorName>();
    names(&mut app, ["#ffffff", "Soot"]);
}

#[test]
fn a_color_palette_combo_button_controls_its_palette() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let (_, button) = spawn_palette_combo(&mut app);
    let palette = single_entity_with::<ColorPalette>(&mut app);
    assert_eq!(controls(&app, button), vec![palette.to_bits()]);
}

fn two_color_selection() -> impl Bundle {
    Selection::builder()
        .zero_or_one()
        .build_with_items([Color::WHITE, Color::BLACK].map(|data| Item { data }))
}

fn palette_value(app: &App, button: Entity) -> Option<String> {
    let node = app.world().get::<AccessibilityNode>(button)?;
    node.value().map(str::to_string)
}

#[test]
fn a_palette_default_entry_shows_only_for_a_selection_that_may_be_empty() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let items = || [Color::WHITE, Color::BLACK].map(|data| Item { data });
    let builders = [
        (Selection::builder().zero_or_one(), Display::Flex),
        (Selection::builder().zero_or_more(), Display::Flex),
        (Selection::builder().one(), Display::None),
        (Selection::builder().one_or_more(), Display::None),
    ];
    for (builder, display) in builders {
        let combo = app
            .world_mut()
            .spawn((
                ColorPaletteCombo,
                ColorPaletteDefault::default(),
                builder.build_with_items(items()),
                ChildOf(root),
            ))
            .id();
        app.update();
        app.update();
        let entry = single_entity_with::<ColorPaletteDefaultButton>(&mut app);
        assert_eq!(app.world().get::<Node>(entry).unwrap().display, display);
        app.world_mut().entity_mut(combo).despawn();
        app.update();
        assert!(no_entity_with::<ColorPaletteDefaultButton>(&mut app));
    }
}

#[test]
fn a_palette_default_entry_is_on_while_nothing_is_selected_and_names_the_combo() {
    let mut app = headless_app();
    let (combo, button) = spawn_palette_combo(&mut app);
    assert!(no_entity_with::<ColorPaletteDefaultButton>(&mut app));
    app.world_mut()
        .entity_mut(combo)
        .insert(ColorPaletteDefault::default());
    app.update();
    app.update();
    let entry = single_entity_with::<ColorPaletteDefaultButton>(&mut app);
    let on = |app: &App| app.world().get::<ToggleState>(entry).unwrap().0;
    assert!(on(&app));
    assert_eq!(palette_value(&app, button).as_deref(), Some("Default"));

    // Picking it again leaves it on.
    app.world_mut().trigger(Activate { entity: entry });
    app.update();
    app.update();
    assert!(on(&app));

    app.world_mut()
        .entity_mut(combo)
        .insert(ColorPaletteDefault {
            label: "No color".to_string(),
        });
    app.update();
    app.update();
    assert_eq!(
        single_entity_with::<ColorPaletteDefaultButton>(&mut app),
        entry
    );
    assert_eq!(
        app.world().get::<PushButton>(entry),
        Some(&PushButton::from_label("No color"))
    );
    assert_eq!(palette_value(&app, button).as_deref(), Some("No color"));

    app.world_mut()
        .entity_mut(combo)
        .remove::<ColorPaletteDefault>();
    app.update();
    app.update();
    assert!(no_entity_with::<ColorPaletteDefaultButton>(&mut app));
    assert!(palette_value(&app, button).is_none_or(|value| value.is_empty()));
}

#[test]
fn a_palette_default_entry_clears_a_selection_of_many_and_leaves_the_popup_open() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((
            ColorPaletteCombo,
            ColorPaletteDefault::default(),
            Selection::builder()
                .zero_or_more()
                .build_with_items([Color::WHITE, Color::BLACK].map(|data| Item { data })),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    let all = app.world().get::<ItemValues>(combo).unwrap().iter();
    let selected = SelectionValue::ZeroOrMore(all.collect()).into_component();
    app.world_mut()
        .entity_mut(combo)
        .insert(selected)
        .insert(PaletteComboState::Open);
    app.update();
    app.update();
    let entry = single_entity_with::<ColorPaletteDefaultButton>(&mut app);
    assert!(!app.world().get::<ToggleState>(entry).unwrap().0);

    app.world_mut().trigger(Activate { entity: entry });
    app.update();
    app.update();
    assert!(app.world().get::<ToggleState>(entry).unwrap().0);
    assert_eq!(palette_combo_state(&app, combo), PaletteComboState::Open);
}

fn entities_named(app: &mut App, entity_name: &str) -> Vec<Entity> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Name)>();
    query
        .iter(world)
        .filter(|(_, name)| name.as_str() == entity_name)
        .map(|(entity, _)| entity)
        .collect()
}

fn palette_combo_floats(app: &mut App) -> Vec<Entity> {
    entities_named(app, "ColorPaletteCombo popup")
}

#[test]
fn a_color_palette_combo_gets_its_popup_when_the_app_has_two_ui_roots() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let other_root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((ColorPaletteCombo, two_color_selection(), ChildOf(root)))
        .id();

    app.update();
    app.update();

    assert!(app.world().entity(root).contains::<UiRoot>());
    assert!(app.world().entity(other_root).contains::<UiRoot>());
    assert_eq!(
        app.world().entity(combo).get::<PaletteComboState>(),
        Some(&PaletteComboState::Closed)
    );
    let floats = palette_combo_floats(&mut app);
    assert_eq!(floats.len(), 1, "one popup, got {floats:?}");
}

#[test]
fn a_color_palette_combo_popup_border_is_the_themes_highlight_when_spawned_and_after_a_change() {
    let mut app = headless_app();
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(ThemeMode::Dark);
    let root = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .spawn((ColorPaletteCombo, two_color_selection(), ChildOf(root)));
    assert_popup_borders_are_highlight(&mut app, 1);

    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(ThemeMode::Light);
    app.update();
    app.update();
    assert_popup_borders_are_highlight(&mut app, 1);

    app.world_mut()
        .spawn((ColorPaletteCombo, two_color_selection(), ChildOf(root)));
    assert_popup_borders_are_highlight(&mut app, 2);
}

fn assert_popup_borders_are_highlight(app: &mut App, count: usize) {
    let expected = BorderColor::all(
        app.world()
            .get_resource::<Theme>()
            .unwrap()
            .colors()
            .border_highlight,
    );
    let floats = palette_combo_floats(app);
    assert_eq!(floats.len(), count);
    for float in floats {
        assert_eq!(
            app.world().entity(float).get::<BorderColor>(),
            Some(&expected)
        );
    }
}

#[test]
fn a_color_palette_combo_popup_is_named_after_its_combo() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    for name in ["first", "second"] {
        app.world_mut().spawn((
            ColorPaletteCombo,
            Name::new(name),
            two_color_selection(),
            ChildOf(root),
        ));
    }
    app.world_mut()
        .spawn((ColorPaletteCombo, two_color_selection(), ChildOf(root)));

    app.update();
    app.update();

    for popup in ["first popup", "second popup", "ColorPaletteCombo popup"] {
        let popups = entities_named(&mut app, popup);
        assert_eq!(popups.len(), 1, "one {popup:?}, got {popups:?}");
        assert_eq!(
            app.world()
                .entity(popups[0])
                .get::<ChildOf>()
                .and_then(|c| app.world().get::<Name>(c.0))
                .map(Name::as_str),
            Some(popup.trim_end_matches(" popup")),
            "{popup:?} is a child of its combo"
        );
    }
}

#[test]
fn a_color_palette_combo_spawns_its_popup_as_a_fixed_child_of_the_combo() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let panel = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
    let combo = app
        .world_mut()
        .spawn((ColorPaletteCombo, two_color_selection(), ChildOf(panel)))
        .id();

    app.update();
    app.update();

    let floats = palette_combo_floats(&mut app);
    assert_eq!(floats.len(), 1, "one popup, got {floats:?}");
    assert_eq!(
        app.world().entity(floats[0]).get::<ChildOf>().map(|c| c.0),
        Some(combo)
    );
    assert!(app.world().entity(floats[0]).contains::<FixedNode>());
}

#[test]
fn a_color_palette_combo_without_a_parent_gets_its_popup() {
    let mut app = headless_app();
    let combo = app
        .world_mut()
        .spawn((ColorPaletteCombo, two_color_selection()))
        .id();

    app.update();
    app.update();

    assert_eq!(
        app.world().entity(combo).get::<PaletteComboState>(),
        Some(&PaletteComboState::Closed)
    );
    assert_eq!(palette_combo_floats(&mut app).len(), 1);
}

fn only_palette_selection(app: &mut App) -> Option<Selection> {
    let palette = single_entity_with::<ColorPalette>(app);
    app.world().entity(palette).get::<Selection>().cloned()
}

#[test]
fn a_color_palette_combo_popup_refers_to_the_combos_selection_as_soon_as_it_is_spawned() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((ColorPaletteCombo, two_color_selection(), ChildOf(root)))
        .id();

    assert_eq!(
        only_palette_selection(&mut app),
        Some(Selection::reference(combo))
    );
}

#[test]
fn a_color_palette_combo_popup_refers_to_the_selection_the_combo_refers_to_as_soon_as_it_is_spawned()
 {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let selection_ref = app.world_mut().spawn(two_color_selection()).id();
    app.world_mut().spawn((
        ColorPaletteCombo,
        Selection::reference(selection_ref),
        ChildOf(root),
    ));

    assert_eq!(
        only_palette_selection(&mut app),
        Some(Selection::reference(selection_ref))
    );
}

#[test]
fn a_color_palette_combo_popup_follows_the_selection_the_combo_is_given_later() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let first = app.world_mut().spawn(two_color_selection()).id();
    let second = app.world_mut().spawn(two_color_selection()).id();
    let combo = app
        .world_mut()
        .spawn((
            ColorPaletteCombo,
            Selection::reference(first),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    assert_eq!(
        only_palette_selection(&mut app),
        Some(Selection::reference(first))
    );

    app.world_mut()
        .entity_mut(combo)
        .insert(Selection::reference(second));
    app.update();

    assert_eq!(
        only_palette_selection(&mut app),
        Some(Selection::reference(second))
    );
}

#[test]
fn a_color_palette_combo_given_its_selection_after_it_is_spawned_passes_it_to_its_popup() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let selection_ref = app.world_mut().spawn(two_color_selection()).id();
    let combo = app
        .world_mut()
        .spawn((ColorPaletteCombo, ChildOf(root)))
        .id();
    app.update();
    assert_eq!(only_palette_selection(&mut app), None);

    app.world_mut()
        .entity_mut(combo)
        .insert(Selection::reference(selection_ref));
    app.update();

    assert_eq!(
        only_palette_selection(&mut app),
        Some(Selection::reference(selection_ref))
    );
}

#[test]
fn the_popup_swatches_of_a_color_palette_combo_show_the_selection_the_combo_refers_to() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let selection_ref = app
        .world_mut()
        .spawn(
            Selection::builder()
                .zero_or_one()
                .build_with_items([RED, GREEN, BLUE].map(|data| Item { data })),
        )
        .id();
    app.update();
    let green = {
        let world = app.world_mut();
        let mut items = world.query::<(Entity, &Item<Color>)>();
        items
            .iter(world)
            .find(|(_, item)| item.data == GREEN)
            .map(|(entity, _)| entity)
            .unwrap()
    };
    app.world_mut()
        .entity_mut(selection_ref)
        .insert(Selection::Value(SelectionValue::ZeroOrOne(Some(green))));
    app.world_mut().spawn((
        ColorPaletteCombo,
        Selection::reference(selection_ref),
        ChildOf(root),
    ));
    app.update();
    app.update();

    let palette = single_entity_with::<ColorPalette>(&mut app);
    let button = single_entity_with::<ColorPushButton>(&mut app);
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    click(&mut app, button);
    assert_eq!(selected_colors(&app, palette), [GREEN]);
}

fn white_and_black() -> Vec<Item<Color>> {
    [Color::WHITE, Color::BLACK]
        .into_iter()
        .map(|data| Item { data })
        .collect()
}

fn open_palette_combo_over(app: &mut App, selection: impl Bundle) -> (Entity, Entity, Vec<Entity>) {
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((ColorPaletteCombo, selection, ChildOf(root)))
        .id();
    app.update();
    app.update();
    let button = single_entity_with::<ColorPushButton>(app);
    click(app, button);
    assert_eq!(
        app.world().entity(combo).get::<PaletteComboState>(),
        Some(&PaletteComboState::Open)
    );
    let palette = single_entity_with::<ColorPalette>(app);
    let swatches = item_views(app, palette);
    assert_eq!(swatches.len(), 2);
    (combo, palette, swatches)
}

fn palette_combo_state(app: &App, combo: Entity) -> PaletteComboState {
    *app.world()
        .entity(combo)
        .get::<PaletteComboState>()
        .unwrap()
}

#[test]
fn a_click_on_a_swatch_closes_the_popup_of_a_palette_combo_that_holds_one_item_at_most() {
    for (name, selection) in [
        (
            "ZeroOrOne",
            Selection::builder()
                .zero_or_one()
                .build_with_items(white_and_black()),
        ),
        (
            "One",
            Selection::builder()
                .one()
                .build_with_items(white_and_black()),
        ),
    ] {
        let mut app = headless_app();
        let (combo, _, swatches) = open_palette_combo_over(&mut app, selection);

        click_row(&mut app, swatches[1]);

        assert_eq!(
            palette_combo_state(&app, combo),
            PaletteComboState::Closed,
            "{name}"
        );
    }
}

#[test]
fn a_click_on_the_selected_swatch_closes_the_popup_of_a_one_palette_combo_and_keeps_the_selection()
{
    let mut app = headless_app();
    let (combo, palette, swatches) = open_palette_combo_over(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(white_and_black()),
    );
    assert_eq!(selected_colors(&app, palette), [Color::WHITE]);

    click_row(&mut app, swatches[0]);

    assert_eq!(palette_combo_state(&app, combo), PaletteComboState::Closed);
    let button = single_entity_with::<ColorPushButton>(&mut app);
    click(&mut app, button);
    assert_eq!(selected_colors(&app, palette), [Color::WHITE]);
}

#[test]
fn a_click_on_the_popup_of_a_palette_combo_that_is_not_on_a_swatch_leaves_it_open() {
    let mut app = headless_app();
    let (combo, palette, swatches) = open_palette_combo_over(&mut app, two_color_selection());

    click_row(&mut app, palette);

    assert_eq!(palette_combo_state(&app, combo), PaletteComboState::Open);
    assert!(
        selected_colors(&app, palette).is_empty(),
        "nothing was picked"
    );
    assert!(
        swatches
            .iter()
            .all(|s| !app.world().entity(*s).contains::<Selected>())
    );
}

#[test]
fn a_click_with_another_button_on_a_swatch_leaves_the_popup_open() {
    let mut app = headless_app();
    let (combo, _, swatches) = open_palette_combo_over(&mut app, two_color_selection());

    app.world_mut().trigger(PointerClick {
        entity: swatches[1],
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        count: 1,
        button: PointerButton::Secondary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: std::time::Duration::ZERO,
    });
    app.update();

    assert_eq!(palette_combo_state(&app, combo), PaletteComboState::Open);
}

fn palette_combo_parts(app: &mut App, combo: Entity) -> (usize, usize, usize) {
    let world = app.world_mut();
    let entities: Vec<Entity> = world.query::<Entity>().iter(world).collect();
    let below = |has: fn(EntityRef) -> bool| {
        entities
            .iter()
            .filter(|&&e| has(world.entity(e)) && is_below(world, e, combo))
            .count()
    };
    (
        below(|e| e.contains::<ColorPushButton>()),
        below(|e| e.contains::<Float>()),
        below(|e| e.contains::<ColorPalette>()),
    )
}

fn is_below(world: &World, entity: Entity, ancestor: Entity) -> bool {
    let mut current = entity;
    while let Some(child_of) = world.entity(current).get::<ChildOf>() {
        current = child_of.parent();
        if current == ancestor {
            return true;
        }
    }
    false
}

#[test]
fn inserting_a_color_palette_combo_again_keeps_one_button_one_popup_and_one_palette() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((ColorPaletteCombo, two_color_selection(), ChildOf(root)))
        .id();
    app.update();
    app.update();
    assert_eq!(palette_combo_parts(&mut app, combo), (1, 1, 1));

    app.world_mut().entity_mut(combo).insert(ColorPaletteCombo);
    app.update();
    app.update();

    assert_eq!(palette_combo_parts(&mut app, combo), (1, 1, 1));
}

#[test]
fn removing_a_color_palette_combo_removes_its_button_popup_and_palette() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((ColorPaletteCombo, two_color_selection(), ChildOf(root)))
        .id();
    app.update();
    app.update();
    assert_eq!(palette_combo_parts(&mut app, combo), (1, 1, 1));

    app.world_mut()
        .entity_mut(combo)
        .remove::<ColorPaletteCombo>();
    app.update();
    app.update();

    assert_eq!(palette_combo_parts(&mut app, combo), (0, 0, 0));
    let has_children = app
        .world()
        .entity(combo)
        .get::<Children>()
        .is_some_and(|c| !c.is_empty());
    assert!(!has_children, "no children left");

    app.world_mut().entity_mut(combo).insert(ColorPaletteCombo);
    app.update();
    app.update();
    assert_eq!(palette_combo_parts(&mut app, combo), (1, 1, 1));
}

fn select_items(app: &mut App, selection_ref: Entity, items: &[Entity]) {
    let items = items.to_vec();
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(selection_ref, |s| s.set_selection(items.clone()));
        })
        .unwrap();
    app.update();
    app.update();
}

#[test]
fn a_color_palette_combo_over_many_shows_the_first_selected_color_and_names_them_all() {
    use bevy::color::palettes::tailwind::{BLUE_500, GREEN_500, RED_500};
    let none = Color::Srgba(Srgba::NONE);
    let (red, blue, green): (Color, Color, Color) =
        (RED_500.into(), BLUE_500.into(), GREEN_500.into());
    for (name, builder, first) in [
        ("ZeroOrMore", Selection::builder().zero_or_more(), none),
        ("OneOrMore", Selection::builder().one_or_more(), red),
    ] {
        let mut app = headless_app();
        let (combo, button) = {
            app.world_mut().spawn((Window::default(), PrimaryWindow));
            let root = app.world_mut().spawn(Node::default()).id();
            let combo = app
                .world_mut()
                .spawn((
                    ColorPaletteCombo,
                    builder.build_with_items(three_colors()),
                    ChildOf(root),
                ))
                .id();
            app.update();
            app.update();
            (combo, single_entity_with::<ColorPushButton>(&mut app))
        };
        let items = items_of(&app, combo);
        assert_eq!(combo_square(&app, button), first, "{name}: initial");
        assert_eq!(
            combo_value(&app, button),
            if first == none { "" } else { "red-500" },
            "{name}: initial value"
        );

        select_items(&mut app, combo, &[items[1], items[0]]);
        assert_eq!(combo_square(&app, button), blue, "{name}: first selected");
        assert_eq!(
            combo_value(&app, button),
            "blue-500, red-500",
            "{name}: order"
        );

        select_items(&mut app, combo, &[items[0], items[1], items[2]]);
        assert_eq!(combo_square(&app, button), red, "{name}");
        assert_eq!(combo_value(&app, button), "red-500, blue-500, green-500");

        select_items(&mut app, combo, &[items[1], items[2]]);
        assert_eq!(combo_square(&app, button), blue, "{name}: red deselected");
        assert_eq!(combo_value(&app, button), "blue-500, green-500");

        select_items(&mut app, combo, &[items[2]]);
        assert_eq!(combo_square(&app, button), green, "{name}");
        assert_eq!(combo_value(&app, button), "green-500");

        if name == "ZeroOrMore" {
            select_items(&mut app, combo, &[]);
            assert_eq!(combo_square(&app, button), none, "{name}: nothing selected");
            assert_eq!(combo_value(&app, button), "");
        }
        let accessible = app.world().get::<AccessibilityNode>(button).unwrap();
        assert_eq!(accessible.label(), None, "{name}: no label");
    }
}

#[test]
fn a_color_palette_combo_over_a_shared_selection_of_many_follows_it() {
    use bevy::color::palettes::tailwind::{BLUE_500, GREEN_500};
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let shared = app
        .world_mut()
        .spawn(
            Selection::builder()
                .zero_or_more()
                .build_with_items(three_colors()),
        )
        .id();
    let root = app.world_mut().spawn(Node::default()).id();
    app.world_mut().spawn((
        ColorPaletteCombo,
        Selection::reference(shared),
        ChildOf(root),
    ));
    app.update();
    app.update();
    let button = single_entity_with::<ColorPushButton>(&mut app);
    let items = items_of(&app, shared);
    assert_eq!(combo_square(&app, button), Color::Srgba(Srgba::NONE));
    assert_eq!(combo_value(&app, button), "");

    select_items(&mut app, shared, &[items[2], items[1]]);
    assert_eq!(combo_square(&app, button), Color::from(GREEN_500));
    assert_eq!(combo_value(&app, button), "green-500, blue-500");

    select_items(&mut app, shared, &[items[1]]);
    assert_eq!(combo_square(&app, button), Color::from(BLUE_500));
    assert_eq!(combo_value(&app, button), "blue-500");
}

#[test]
fn a_color_palette_combo_with_a_mandatory_selection_that_is_pending_is_transparent_and_unnamed() {
    for (name, builder) in [
        ("One", Selection::builder().one()),
        ("OneOrMore", Selection::builder().one_or_more()),
    ] {
        let mut app = headless_app();
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let root = app.world_mut().spawn(Node::default()).id();
        let combo = app
            .world_mut()
            .spawn((
                ColorPaletteCombo,
                builder.build_with_items(Vec::<Item<Color>>::new()),
                ChildOf(root),
            ))
            .id();
        app.update();
        app.update();
        let button = single_entity_with::<ColorPushButton>(&mut app);
        assert_eq!(
            combo_square(&app, button),
            Color::Srgba(Srgba::NONE),
            "{name}"
        );
        assert_eq!(combo_value(&app, button), "", "{name}");

        app.world_mut().spawn((
            Item {
                data: Color::from(bevy::color::palettes::tailwind::RED_500),
            },
            ItemOf(combo),
        ));
        app.update();
        app.update();
        app.update();
        assert_eq!(
            combo_square(&app, button),
            Color::from(bevy::color::palettes::tailwind::RED_500),
            "{name}"
        );
        assert_eq!(combo_value(&app, button), "red-500", "{name}");
    }
}

#[test]
fn a_swatch_click_leaves_the_popup_of_a_palette_combo_over_many_open() {
    for (name, builder) in [
        ("ZeroOrMore", Selection::builder().zero_or_more()),
        ("OneOrMore", Selection::builder().one_or_more()),
    ] {
        let mut app = headless_app();
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let root = app.world_mut().spawn(Node::default()).id();
        let combo = app
            .world_mut()
            .spawn((
                ColorPaletteCombo,
                builder.build_with_items(three_colors()),
                ChildOf(root),
            ))
            .id();
        app.update();
        app.update();
        let button = single_entity_with::<ColorPushButton>(&mut app);
        click(&mut app, button);
        assert_eq!(palette_combo_state(&app, combo), PaletteComboState::Open);
        let palette = single_entity_with::<ColorPalette>(&mut app);
        let swatches = item_views(&app, palette);
        assert_eq!(swatches.len(), 3);

        click_row(&mut app, swatches[1]);
        click_row(&mut app, swatches[2]);

        assert_eq!(
            palette_combo_state(&app, combo),
            PaletteComboState::Open,
            "{name}"
        );
        assert!(selection_colors(&app, combo).len() >= 2, "{name}");
        assert_eq!(
            combo_value(&app, button).split(", ").count(),
            selection_colors(&app, combo).len(),
            "{name}"
        );
    }
}

fn closed_palette_combo_over(app: &mut App, selection: impl Bundle) -> (Entity, Entity) {
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((ColorPaletteCombo, selection, ChildOf(root)))
        .id();
    app.update();
    app.update();
    let palette = single_entity_with::<ColorPalette>(app);
    (combo, palette)
}

#[test]
fn a_closed_color_palette_combo_builds_no_swatches_until_it_opens() {
    let mut app = headless_app();
    let (combo, palette) = closed_palette_combo_over(&mut app, two_color_selection());
    assert!(item_views(&app, palette).is_empty());

    let button = single_entity_with::<ColorPushButton>(&mut app);
    click(&mut app, button);
    assert_eq!(palette_combo_state(&app, combo), PaletteComboState::Open);
    assert_eq!(item_views(&app, palette).len(), 2);

    click(&mut app, button);
    app.update();
    assert_eq!(palette_combo_state(&app, combo), PaletteComboState::Closed);
    assert!(item_views(&app, palette).is_empty());

    click(&mut app, button);
    assert_eq!(item_views(&app, palette).len(), 2);
}

#[test]
fn a_color_palette_combo_toggled_twice_in_one_frame_ends_as_its_last_state() {
    for (last, swatches) in [(PaletteComboState::Closed, 0), (PaletteComboState::Open, 2)] {
        let mut app = headless_app();
        let (combo, palette) = closed_palette_combo_over(&mut app, two_color_selection());

        app.world_mut().entity_mut(combo).insert(last.inverse());
        app.world_mut().entity_mut(combo).insert(last);
        app.update();
        app.update();

        assert_eq!(item_views(&app, palette).len(), swatches, "{last:?}");
    }
}

#[test]
fn a_reopened_color_palette_combo_shows_the_selection_changed_while_it_was_closed() {
    let mut app = headless_app();
    let (_, palette) = closed_palette_combo_over(&mut app, two_color_selection());
    let button = single_entity_with::<ColorPushButton>(&mut app);
    let black = {
        let world = app.world_mut();
        let mut items = world.query::<(Entity, &Item<Color>)>();
        items
            .iter(world)
            .find(|(_, item)| item.data == Color::BLACK)
            .map(|(entity, _)| entity)
            .unwrap()
    };
    let owner = single_entity_with::<ColorPaletteCombo>(&mut app);
    app.world_mut()
        .entity_mut(owner)
        .insert(Selection::Value(SelectionValue::ZeroOrOne(Some(black))));
    app.update();
    assert!(item_views(&app, palette).is_empty());

    click(&mut app, button);
    assert_eq!(selected_colors(&app, palette), [Color::BLACK]);
}

#[test]
fn items_added_while_a_color_palette_combo_is_closed_have_swatches_once_it_opens() {
    let mut app = headless_app();
    let (_, palette) = closed_palette_combo_over(&mut app, two_color_selection());
    let button = single_entity_with::<ColorPushButton>(&mut app);
    let items = app.world().get::<ItemsRef>(palette).map(|r| r.0);
    let owner = items.unwrap_or_else(|| single_entity_with::<ColorPaletteCombo>(&mut app));
    app.world_mut().spawn((Item { data: RED }, ItemOf(owner)));
    app.update();
    assert!(item_views(&app, palette).is_empty());

    click(&mut app, button);
    assert_eq!(item_views(&app, palette).len(), 3);

    app.world_mut().spawn((Item { data: BLUE }, ItemOf(owner)));
    app.update();
    app.update();
    assert_eq!(item_views(&app, palette).len(), 4);
}

#[test]
fn an_open_color_palette_combo_popup_is_visible_and_takes_the_focus() {
    let mut app = headless_app();
    let (combo, palette, _) = open_palette_combo_over(&mut app, two_color_selection());
    app.update();
    let float = app
        .world()
        .get::<ColorPaletteComboRefs>(combo)
        .map(ColorPaletteComboRefs::popup)
        .unwrap();
    assert_eq!(
        app.world().get::<Visibility>(float),
        Some(&Visibility::Visible)
    );
    assert_eq!(
        app.world()
            .get_resource::<InputFocus>()
            .and_then(InputFocus::get),
        Some(palette)
    );
}

#[test]
fn despawning_color_palette_combos_open_or_dormant_leaves_no_swatches_behind() {
    let mut app = headless_app();
    let (open, _, _) = open_palette_combo_over(&mut app, two_color_selection());
    app.world_mut().entity_mut(open).despawn();
    app.update();
    app.update();
    let mut views = app.world_mut().query::<&ItemView>();
    assert_eq!(views.iter(app.world()).count(), 0);

    let mut app = headless_app();
    let (closed, _) = closed_palette_combo_over(&mut app, two_color_selection());
    app.world_mut().entity_mut(closed).despawn();
    app.update();
    let mut palettes = app.world_mut().query::<&ColorPalette>();
    assert_eq!(palettes.iter(app.world()).count(), 0);
}

fn swatch_looks(app: &App, palette: Entity) -> Vec<(Color, Color, Color)> {
    item_views(app, palette)
        .into_iter()
        .map(|view| {
            let world = app.world();
            let background = world.get::<BackgroundColor>(view).unwrap().0;
            let border = world.get::<BorderColor>(view).unwrap().top;
            let square = world.entity(view).get::<Children>().unwrap()[0];
            let inner = world.get::<BorderColor>(square).unwrap().top;
            (background, border, inner)
        })
        .collect()
}

#[test]
fn swatches_built_after_a_theme_change_while_the_popup_was_closed_carry_the_new_theme() {
    let selection = || {
        Selection::builder()
            .one()
            .build_with_items([Color::WHITE, Color::BLACK].map(|data| Item { data }))
    };

    let mut reference = headless_app();
    reference
        .world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(ThemeMode::Dark);
    let (_, reference_palette, _) = open_palette_combo_over(&mut reference, selection());
    let wanted = swatch_looks(&reference, reference_palette);

    let mut app = headless_app();
    let (_, palette) = closed_palette_combo_over(&mut app, selection());
    assert!(item_views(&app, palette).is_empty());
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(ThemeMode::Dark);
    app.update();
    app.update();
    assert!(item_views(&app, palette).is_empty());

    let button = single_entity_with::<ColorPushButton>(&mut app);
    click(&mut app, button);
    app.update();
    let looks = swatch_looks(&app, palette);
    assert_eq!(looks.len(), 2);
    assert_eq!(looks, wanted);

    let dark = DEFAULT_DARK_THEME_COLORS.background_primary;
    let light = DEFAULT_LIGHT_THEME_COLORS.background_primary;
    assert_ne!(dark, light);
    for (background, ..) in &looks {
        assert_eq!(*background, dark);
    }
    assert_eq!(looks[1].1, dark);
    assert_ne!(looks[0].1, dark);
    assert_ne!(looks[0].1, light);
}

#[test]
fn a_dormant_palette_woken_over_an_empty_source_has_no_swatches_until_its_first_item() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let a = typed_source(&mut app, [Color::WHITE, Color::BLACK]);
    let b = app.world_mut().spawn_empty().id();
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((
            ColorPaletteCombo,
            Selection::builder().zero_or_one().build_with_items_ref(a),
            ChildOf(root),
        ))
        .id();
    settle_frames(&mut app);
    app.world_mut().entity_mut(combo).insert(ItemsRef(b));
    settle_frames(&mut app);
    let button = single_entity_with::<ColorPushButton>(&mut app);
    click(&mut app, button);
    settle_frames(&mut app);
    let palette = single_entity_with::<ColorPalette>(&mut app);
    assert!(item_views(&app, palette).is_empty(), "woken over b");

    app.world_mut()
        .spawn((Item { data: Color::WHITE }, ItemOf(b)));
    settle_frames(&mut app);
    assert_eq!(item_views(&app, palette).len(), 1, "first item of b");

    app.world_mut().entity_mut(combo).insert(ItemsRef(a));
    settle_frames(&mut app);
    assert_eq!(item_views(&app, palette).len(), 2, "back to a");
}

#[test]
fn a_palette_combo_value_returns_after_a_reset_and_follows_an_edited_color() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let (combo, button) = spawn_palette_combo(&mut app);
    let item = items_of(&app, combo)[1];
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(combo, |s| s.set_selection([item]));
        })
        .unwrap();
    app.update();
    app.update();
    let value = |app: &App| {
        accessibility_node_of(app, button)
            .value()
            .map(str::to_string)
    };
    let black = value(&app);

    mislabel(&mut app, button);
    app.update();
    assert_eq!(label_of(&app, button), Some("stale"), "idle visit");

    reset_accessibility_node(&mut app, button);
    app.update();
    assert_eq!(value(&app), black);
    assert_eq!(label_of(&app, button), None);

    app.world_mut().get_mut::<Item<Color>>(item).unwrap().data = Color::WHITE;
    app.update();
    assert_ne!(value(&app), black);
}

#[test]
fn the_square_of_a_palette_combo_follows_selected_items_that_lose_and_regain_their_color() {
    let mut app = headless_app();
    let combo = app
        .world_mut()
        .spawn((
            ColorPaletteCombo,
            Selection::builder()
                .zero_or_more()
                .build_with_items(three_colors()),
        ))
        .id();
    settle_frames(&mut app);
    let items = items_of(&app, combo);
    let (red, blue) = (items[0], items[1]);
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(combo, |s| s.set_selection([red, blue]));
        })
        .unwrap();
    settle_frames(&mut app);
    let button = single_entity_with::<ColorPushButton>(&mut app);
    let colors = three_colors();
    assert_eq!(combo_square(&app, button), colors[0].data);

    app.world_mut().entity_mut(red).remove::<Item<Color>>();
    settle_frames(&mut app);
    assert_eq!(combo_square(&app, button), colors[1].data);

    app.world_mut().entity_mut(blue).remove::<Item<Color>>();
    settle_frames(&mut app);
    assert_eq!(combo_square(&app, button), Color::Srgba(Srgba::NONE));

    app.world_mut().entity_mut(red).insert(colors[0].clone());
    settle_frames(&mut app);
    assert_eq!(combo_square(&app, button), colors[0].data);
}

#[test]
fn hiding_the_panel_of_an_open_palette_combo_closes_it() {
    let mut app = headless_app();
    let panel = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((
            ColorPaletteCombo,
            Selection::builder()
                .one()
                .build_with_items([Item { data: Color::BLACK }]),
            ChildOf(panel),
        ))
        .id();
    settle_frames(&mut app);
    let refs = *app.world().get::<ColorPaletteComboRefs>(combo).unwrap();
    check_that_hiding_a_panel_closes_the_combo(&mut app, panel, combo, refs.button(), refs.popup());
}

#[test]
fn a_color_palette_combo_takes_its_accessible_name_from_its_accessible_label() {
    let mut app = headless_app();
    let (combo, button) = spawn_palette_combo(&mut app);
    check_naming_a_combo(&mut app, combo, button);
}

#[test]
fn down_moves_a_row_in_the_popup_of_a_palette_combo_and_tab_still_leads_to_the_default_entry() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((
            ColorPaletteCombo,
            ColorPaletteDefault::default(),
            Selection::builder()
                .zero_or_more()
                .build_with_items([RED; 14].map(|data| Item { data })),
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    let button = single_entity_with::<ColorPushButton>(&mut app);
    click(&mut app, button);
    settle(&mut app);
    let palette = single_entity_with::<ColorPalette>(&mut app);
    let swatches = item_views(&app, palette);

    press_key_on(&mut app, KeyCode::ArrowDown);
    press_key_on(&mut app, KeyCode::ArrowDown);
    press_key_on(&mut app, KeyCode::Enter);
    settle(&mut app);
    assert!(app.world().entity(swatches[12]).contains::<Selected>());

    press_key_on(&mut app, KeyCode::Tab);
    settle(&mut app);
    let entry = single_entity_with::<ColorPaletteDefaultButton>(&mut app);
    assert_eq!(
        app.world().get_resource::<InputFocus>().unwrap().get(),
        Some(entry)
    );
    assert_eq!(
        app.world().get::<PaletteComboState>(combo),
        Some(&PaletteComboState::Open)
    );
}
