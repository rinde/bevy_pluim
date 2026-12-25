//! `combo` tests.

use crate::helpers::{
    accessibility_changed_at, accessibility_node_of, activate, background, check_naming_a_combo,
    check_that_hiding_a_panel_closes_the_combo, click, controls, expanded, headless_app,
    headless_app_with, hold_key_on, hover, item_views, items_of, label_of, mislabel,
    pointer_location, pointer_over_or_out, press, press_key_on, rename, reset_accessibility_node,
    row_text, select_by_text, selected_items, selection_labels, set_render_target, settle_frames,
    spawn_combo, toggle_theme, views_of_list, wheel_app,
};
use bevy::a11y::AccessibilityNode;
use bevy::ecs::system::RunSystemOnce;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus, InputFocusVisible};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::{ComputedNode, InteractionDisabled, Pressed, Selected, UiGlobalTransform};
use bevy::ui_widgets::{Activate, ActiveDescendant, Button, ListItem};
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::color_palette_combo::{ColorPaletteCombo, ColorPaletteComboRefs};
use bevy_pluim::combo::{Combo, ComboButton, ComboList, ComboPlaceholder, ComboRefs, ComboState};
use bevy_pluim::filter_combo::{FilterCombo, FilterComboRefs};
use bevy_pluim::icon::Icon;
use bevy_pluim::list::{ItemHeader, ItemNote, ItemView, ItemViewCreator, ItemViewSpawner};
use bevy_pluim::push_button::PushButtonRefs;
use bevy_pluim::select::{Item, ItemValues, Selection, SelectionParam, SelectionValue};
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS, Theme, ThemeMode};

#[test]
fn the_root_refs_of_a_combo_point_at_its_live_parts() {
    let mut app = headless_app();
    let (combo, button) = spawn_combo(&mut app);
    let refs = *app.world().get::<ComboRefs>(combo).unwrap();
    assert_eq!(refs.button(), button);
    assert!(app.world().entity(button).contains::<ComboButton>());
    assert!(app.world().entity(refs.list()).contains::<ComboList>());

    app.world_mut().entity_mut(combo).insert(Combo);
    app.update();
    assert_eq!(
        app.world().get::<ComboRefs>(combo).unwrap().button(),
        button
    );
    let mut buttons = app.world_mut().query::<&ComboButton>();
    assert_eq!(buttons.iter(app.world()).count(), 1);

    app.world_mut().entity_mut(combo).despawn();
    app.update();
    assert_eq!(buttons.iter(app.world()).count(), 0);
    let mut lists = app.world_mut().query::<&ComboList>();
    assert_eq!(lists.iter(app.world()).count(), 0);
}

#[test]
fn a_combo_state_on_an_entity_that_is_not_a_combo_does_nothing() {
    let mut app = headless_app();
    let plain = app.world_mut().spawn(Node::default()).id();
    let other = app.world_mut().spawn(Node::default()).id();
    let before = app.world().entity(other).get::<Visibility>().copied();
    app.world_mut().entity_mut(plain).insert(ComboState::Open);
    app.update();
    app.update();
    assert_eq!(
        app.world().entity(plain).get::<ComboState>(),
        Some(&ComboState::Open)
    );
    assert_eq!(
        app.world().entity(other).get::<Visibility>().copied(),
        before
    );
    assert!(
        app.world()
            .get_resource::<InputFocus>()
            .is_none_or(|focus| focus.get().is_none())
    );
}

#[test]
fn a_combo_button_says_whether_its_popup_is_open() {
    let mut app = headless_app();
    let (combo, button) = spawn_combo(&mut app);
    assert_eq!(expanded(&app, button), Some(false), "closed to begin with");

    click(&mut app, button);
    assert_eq!(
        app.world().entity(combo).get::<ComboState>(),
        Some(&ComboState::Open)
    );
    assert_eq!(expanded(&app, button), Some(true));

    click(&mut app, button);
    assert_eq!(
        app.world().entity(combo).get::<ComboState>(),
        Some(&ComboState::Closed)
    );
    assert_eq!(expanded(&app, button), Some(false));
}

#[test]
fn a_combo_button_controls_its_list() {
    let mut app = headless_app();
    let (combo, button) = spawn_combo(&mut app);
    let list = app.world().get::<ComboRefs>(combo).unwrap().list();
    assert_eq!(controls(&app, button), vec![list.to_bits()]);
}

#[test]
fn a_combo_button_shows_a_chevron_image_after_its_label_not_text() {
    let mut app = headless_app();
    let (_, button) = spawn_combo(&mut app);
    let children = app.world().get::<Children>(button).unwrap();
    assert_eq!(children.len(), 2);
    let label = children[0];
    let chevron = children[1];
    assert!(app.world().get::<Text>(label).is_some());
    assert!(app.world().get::<Text>(chevron).is_none());
    assert!(app.world().get::<Icon>(chevron).is_some());
    assert!(app.world().get::<ImageNode>(chevron).is_some());
}

#[test]
fn a_combo_button_writes_its_accessibility_node_only_when_the_shown_text_changes() {
    let mut app = headless_app();
    let (combo, button) = spawn_combo(&mut app);
    let before = accessibility_changed_at(&app, button);
    app.update();
    app.update();
    assert_eq!(accessibility_changed_at(&app, button), before, "idle");

    select_by_text(&mut app, combo, "b");
    let node = app.world().get::<AccessibilityNode>(button).unwrap();
    assert_eq!(node.value(), Some("b"));
    assert_ne!(accessibility_changed_at(&app, button), before, "changed");
    let after = accessibility_changed_at(&app, button);
    app.update();
    app.update();
    assert_eq!(accessibility_changed_at(&app, button), after, "idle again");
}

#[test]
fn a_combo_opens_when_its_button_is_activated_and_not_when_it_is_only_pressed() {
    let mut app = headless_app();
    let (combo, button) = spawn_combo(&mut app);

    press(&mut app, button);
    assert_eq!(
        app.world().entity(combo).get::<ComboState>(),
        Some(&ComboState::Closed),
        "a press is not yet an Activate"
    );
    assert_eq!(expanded(&app, button), Some(false));

    activate(&mut app, button);
    assert_eq!(
        app.world().entity(combo).get::<ComboState>(),
        Some(&ComboState::Open),
        "Enter or Space on a focused button is an Activate too"
    );
    assert_eq!(expanded(&app, button), Some(true));
}

#[test]
fn a_disabled_combo_button_does_not_open_its_popup() {
    let mut app = headless_app();
    let (combo, button) = spawn_combo(&mut app);
    app.world_mut()
        .entity_mut(button)
        .insert(InteractionDisabled);
    app.update();

    click(&mut app, button);

    assert_eq!(
        app.world().entity(combo).get::<ComboState>(),
        Some(&ComboState::Closed)
    );
    assert_eq!(expanded(&app, button), Some(false));
}

#[test]
fn a_combo_list_stays_inside_the_ui_target_of_its_button_and_falls_back_to_the_window() {
    let list_left = |target: Option<(UVec2, f32)>| {
        let mut app = headless_app();
        app.world_mut().spawn((
            Window {
                resolution: (800, 600).into(),
                ..default()
            },
            PrimaryWindow,
        ));
        let (combo, button) = spawn_combo(&mut app);
        let list = app.world().entity(combo).get::<ComboRefs>().unwrap().list();
        app.world_mut().entity_mut(button).insert((
            ComputedNode {
                size: Vec2::new(40.0, 20.0),
                inverse_scale_factor: 1.0,
                ..default()
            },
            UiGlobalTransform::from_translation(Vec2::new(390.0, 100.0)),
        ));
        app.world_mut().entity_mut(list).insert(ComputedNode {
            size: Vec2::new(100.0, 50.0),
            inverse_scale_factor: 1.0,
            ..default()
        });
        if let Some((physical, scale)) = target {
            set_render_target(&mut app, button, physical, scale);
        }
        click(&mut app, button);
        app.update();
        let Val::Px(left) = app.world().get::<Node>(list).unwrap().left else {
            return f32::NAN;
        };
        left
    };
    assert!((list_left(None) - 370.0).abs() < 0.01);
    assert!((list_left(Some((UVec2::new(400, 300), 1.0))) - 290.0).abs() < 0.01);
    assert!((list_left(Some((UVec2::new(800, 600), 2.0))) - 290.0).abs() < 0.01);
    assert!((list_left(Some((UVec2::ZERO, 1.0))) - 370.0).abs() < 0.01);
}

fn accessible_value(app: &App, entity: Entity) -> Option<String> {
    app.world()
        .get::<AccessibilityNode>(entity)
        .unwrap()
        .value()
        .map(str::to_string)
}

fn combo_label(app: &App, button: Entity) -> String {
    let label = app.world().get::<PushButtonRefs>(button).unwrap().label();
    app.world().get::<Text>(label).unwrap().0.clone()
}

#[test]
fn a_combo_shows_select_dots_by_default_while_nothing_is_selected() {
    let mut app = headless_app();
    let (_, button) = spawn_combo(&mut app);
    assert_eq!(combo_label(&app, button), "Select..");
}

#[test]
fn a_combo_shows_its_placeholder_while_nothing_is_selected_and_the_selection_after() {
    let mut app = headless_app();
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            ComboPlaceholder("Pick a country".to_string()),
            Selection::builder()
                .zero_or_one()
                .build_with_items(["a", "b"].map(|s| Item::new(s.to_string()))),
        ))
        .id();
    app.update();
    app.update();
    let button = app.world().get::<ComboRefs>(combo).unwrap().button();
    assert_eq!(combo_label(&app, button), "Pick a country");
    assert_eq!(accessible_value(&app, button), Some(String::new()));

    click(&mut app, button);
    app.update();
    let list = app.world().get::<ComboRefs>(combo).unwrap().list();
    let item = app
        .world()
        .get::<Children>(list)
        .unwrap()
        .iter()
        .find(|child| app.world().get::<ItemView>(*child).is_some())
        .unwrap();
    click(&mut app, item);
    app.update();
    app.update();
    assert_eq!(combo_label(&app, button), "a");
}

#[test]
fn inserting_a_placeholder_changes_the_text_of_a_live_combo() {
    let mut app = headless_app();
    let (combo, button) = spawn_combo(&mut app);
    app.world_mut()
        .entity_mut(combo)
        .insert(ComboPlaceholder("Nothing yet".to_string()));
    app.update();
    app.update();
    assert_eq!(combo_label(&app, button), "Nothing yet");
    assert_eq!(accessible_value(&app, button), Some(String::new()));
}

#[test]
fn a_combo_pointed_at_another_selection_follows_it_and_picks_into_it_only() {
    for inserted_late in [false, true] {
        let mut app = headless_app();
        let source = |app: &mut App, labels: [&str; 2]| {
            app.world_mut()
                .spawn(
                    Selection::builder()
                        .one()
                        .build_with_items(labels.map(Item::new)),
                )
                .id()
        };
        let first = source(&mut app, ["a", "b"]);
        let second = source(&mut app, ["c", "d"]);
        app.update();
        let combo = if inserted_late {
            let combo = app.world_mut().spawn(Combo).id();
            app.update();
            app.world_mut()
                .entity_mut(combo)
                .insert(Selection::reference(first));
            combo
        } else {
            app.world_mut()
                .spawn((Combo, Selection::reference(first)))
                .id()
        };
        app.update();
        app.update();
        let refs = *app.world().get::<ComboRefs>(combo).unwrap();
        let list_ref = |app: &App| app.world().get::<Selection>(refs.list()).cloned();
        assert_eq!(combo_label(&app, refs.button()), "a", "{inserted_late}");
        assert_eq!(list_ref(&app), Some(Selection::reference(first)));

        app.world_mut()
            .entity_mut(combo)
            .insert(Selection::reference(second));
        app.update();
        app.update();
        assert_eq!(combo_label(&app, refs.button()), "c", "{inserted_late}");
        assert_eq!(list_ref(&app), Some(Selection::reference(second)));

        click(&mut app, refs.button());
        app.update();
        let row = item_views(&app, refs.list())[1];
        click(&mut app, row);
        app.update();
        app.update();
        assert_eq!(selection_labels(&app, second), ["d"], "{inserted_late}");
        assert_eq!(selection_labels(&app, first), ["a"]);
        assert_eq!(combo_label(&app, refs.button()), "d");
    }
}

/// A primary mouse press and release on `target` as `PointerInput` messages, which picking turns
/// into the pointer events; needs [`wheel_app`].
fn real_click(app: &mut App, target: Entity) {
    use bevy::picking::pointer::{PointerAction, PointerInput};

    hover(app, &[(PointerId::Mouse, target)]);
    app.update();
    for action in [
        PointerAction::Press(PointerButton::Primary),
        PointerAction::Release(PointerButton::Primary),
    ] {
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            pointer_location(),
            action,
        ));
        app.update();
    }
    settle_frames(app);
}

#[test]
fn a_combo_names_only_the_selected_items_that_still_have_text() {
    for kind in [ComboKind::Plain, ComboKind::Filter] {
        let mut app = headless_app();
        let source = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .zero_or_more()
                    .build_with_items(["a", "b"].map(Item::new)),
            )
            .id();
        app.update();
        let items = app.world().get::<ItemValues>(source).unwrap().to_vec();
        app.world_mut()
            .entity_mut(source)
            .insert(Selection::Value(SelectionValue::ZeroOrMore(
                items.clone().into(),
            )));
        let mut combo = app.world_mut().spawn(Selection::reference(source));
        match kind {
            ComboKind::Plain => combo.insert(Combo),
            _ => combo.insert(FilterCombo::default()),
        };
        let combo = combo.id();
        settle_frames(&mut app);
        let button = match kind {
            ComboKind::Plain => app.world().get::<ComboRefs>(combo).unwrap().button(),
            _ => app.world().get::<FilterComboRefs>(combo).unwrap().button(),
        };
        let shown = |app: &App| (combo_label(app, button), accessible_value(app, button));
        let both = |text: &str| (text.to_string(), Some(text.to_string()));
        assert_eq!(shown(&app), both("a, b"), "{kind:?}");

        app.world_mut()
            .entity_mut(items[0])
            .remove::<Item<String>>();
        settle_frames(&mut app);
        assert_eq!(shown(&app), both("b"), "{kind:?}");

        app.world_mut()
            .entity_mut(items[1])
            .remove::<Item<String>>();
        settle_frames(&mut app);
        assert_eq!(shown(&app), both(""), "{kind:?}");

        app.world_mut()
            .entity_mut(items[0])
            .insert(Item::new("again".to_string()));
        settle_frames(&mut app);
        assert_eq!(shown(&app), both("again"), "{kind:?}");
    }
}

#[test]
fn renaming_the_selected_item_updates_a_combos_button_and_popup_but_not_its_placeholder() {
    let mut app = headless_app();
    let (combo, button) = spawn_combo(&mut app);
    let list = app.world().get::<ComboRefs>(combo).unwrap().list();
    assert_eq!(combo_label(&app, button), "Select..");
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    settle_frames(&mut app);
    let views = views_of_list(&mut app, list);
    let a = app.world().get::<ItemView>(views[0]).unwrap().item();
    let b = app.world().get::<ItemView>(views[1]).unwrap().item();

    rename(&mut app, a, "first");
    assert_eq!(combo_label(&app, button), "Select..");
    assert_eq!(row_text(&app, views[0]), "first");

    app.world_mut()
        .entity_mut(combo)
        .insert(Selection::Value(SelectionValue::ZeroOrOne(Some(a))));
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(combo_label(&app, button), "first");

    rename(&mut app, a, "renamed");
    assert_eq!(combo_label(&app, button), "renamed");
    assert_eq!(accessible_value(&app, button).as_deref(), Some("renamed"));
    assert_eq!(row_text(&app, views[0]), "renamed");

    rename(&mut app, b, "other");
    assert_eq!(combo_label(&app, button), "renamed");
    assert_eq!(row_text(&app, views[1]), "other");
}

#[test]
fn a_combo_popup_skips_a_header_for_keys_and_clicks_and_follows_the_theme() {
    let mut app = wheel_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder().zero_or_one().build_with_items([
                (Item::new("Switches"), ItemNote::new("")),
                (Item::new("Ordinary"), ItemNote::new("")),
                (Item::new("Symmetrical"), ItemNote::new("")),
            ]),
        ))
        .id();
    let world = app.world_mut();
    let header_item = world
        .query::<(Entity, &Item<String>)>()
        .iter(world)
        .find(|(_, item)| item.data == "Switches")
        .map(|(item, _)| item)
        .unwrap();
    world.entity_mut(header_item).insert(ItemHeader(true));
    settle_frames(&mut app);
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    settle_frames(&mut app);
    let list = app.world().get::<ComboRefs>(combo).unwrap().list();
    let rows: Vec<(Entity, Entity)> = {
        let world = app.world_mut();
        let mut views = world.query::<(Entity, &ItemView)>();
        views
            .iter(world)
            .filter(|(_, view)| view.list() == list)
            .map(|(row, view)| (row, view.item()))
            .collect()
    };
    let row_of = |app: &App, label: &str| {
        rows.iter()
            .find(|(_, item)| {
                app.world()
                    .get::<Item<String>>(*item)
                    .is_some_and(|i| i.data == label)
            })
            .map(|(row, _)| *row)
            .unwrap()
    };
    let (title, ordinary, symmetrical) = (
        row_of(&app, "Switches"),
        row_of(&app, "Ordinary"),
        row_of(&app, "Symmetrical"),
    );
    assert!(!app.world().entity(title).contains::<ListItem>());

    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(list, FocusCause::Navigated);
    settle_frames(&mut app);
    let active = |app: &App| app.world().get::<ActiveDescendant>(list).unwrap().0;
    assert_eq!(active(&app), Some(ordinary));
    press_key_on(&mut app, KeyCode::ArrowDown);
    assert_eq!(active(&app), Some(symmetrical));
    press_key_on(&mut app, KeyCode::ArrowDown);
    assert_eq!(active(&app), Some(ordinary), "down wraps past the header");
    press_key_on(&mut app, KeyCode::ArrowUp);
    assert_eq!(active(&app), Some(symmetrical), "up wraps past the header");

    real_click(&mut app, title);
    assert!(selected_items(&app, combo).is_empty());
    assert_eq!(
        app.world().get::<ComboState>(combo),
        Some(&ComboState::Open),
        "a click on the header leaves the popup open"
    );
    let ordinary_item = app.world().get::<ItemView>(ordinary).unwrap().item();
    real_click(&mut app, ordinary);
    assert_eq!(
        app.world().get::<ComboState>(combo),
        Some(&ComboState::Closed),
        "picking an item closes the popup"
    );
    assert_eq!(selected_items(&app, combo), vec![ordinary_item]);

    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    settle_frames(&mut app);
    let title = views_of_list(&mut app, list)
        .into_iter()
        .find(|&view| !app.world().entity(view).contains::<ListItem>())
        .unwrap();
    let label = app.world().get::<Children>(title).unwrap()[0];
    for (mode, colors) in [
        (ThemeMode::Light, DEFAULT_LIGHT_THEME_COLORS),
        (ThemeMode::Dark, DEFAULT_DARK_THEME_COLORS),
    ] {
        app.world_mut()
            .get_resource_mut::<Theme>()
            .unwrap()
            .set_mode(mode);
        settle_frames(&mut app);
        assert_eq!(background(&app, title), colors.background_primary);
        assert_eq!(
            app.world().get::<TextColor>(label).unwrap().0,
            colors.text_secondary
        );
    }
}

/// The kinds of combo, each with its button highlighted by the same rule.
#[derive(Debug, Clone, Copy)]
enum ComboKind {
    Plain,
    Filter,
    Palette,
}

const COMBO_KINDS: [ComboKind; 3] = [ComboKind::Plain, ComboKind::Filter, ComboKind::Palette];

fn spawn_look_combo(kind: ComboKind) -> (App, Entity) {
    let mut app = headless_app_with(|app| {
        app.add_plugins((bevy::text::TextPlugin, bevy::ui_widgets::TextInputPlugin));
    });
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let strings = Selection::builder().zero_or_one();
    let items = || ["a", "b"].map(|s| Item::new(s.to_string()));
    let world = app.world_mut();
    let combo = match kind {
        ComboKind::Plain => world.spawn((Combo, strings.build_with_items(items()))).id(),
        ComboKind::Filter => world
            .spawn((FilterCombo::default(), strings.build_with_items(items())))
            .id(),
        ComboKind::Palette => world
            .spawn((
                ColorPaletteCombo,
                strings.build_with_items([Color::WHITE, Color::BLACK].map(|data| Item { data })),
            ))
            .id(),
    };
    app.world_mut().entity_mut(combo).insert(ChildOf(root));
    for _ in 0..4 {
        app.update();
    }
    let world = app.world();
    let button = match kind {
        ComboKind::Plain => world.get::<ComboRefs>(combo).unwrap().button(),
        ComboKind::Filter => world.get::<FilterComboRefs>(combo).unwrap().button(),
        ComboKind::Palette => world.get::<ColorPaletteComboRefs>(combo).unwrap().button(),
    };
    (app, button)
}

fn assert_combo_look(app: &App, button: Entity, highlighted: bool, context: &str) {
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    let (background_color, border_color) = if highlighted {
        (colors.background_secondary, colors.border_highlight)
    } else {
        (colors.background_primary, colors.border)
    };
    assert_eq!(background(app, button), background_color, "{context}");
    assert_eq!(
        app.world().get::<BorderColor>(button),
        Some(&BorderColor::all(border_color)),
        "{context}"
    );
}

fn combo_is_expanded(app: &App, button: Entity) -> bool {
    expanded(app, button) == Some(true)
}

fn press_escape(app: &mut App) {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .unwrap();
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Escape,
        logical_key: Key::Escape,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window,
    });
    app.update();
    app.update();
}

#[test]
fn a_combo_button_is_highlighted_from_a_keyboard_open_until_the_keyboard_closes_it() {
    for kind in COMBO_KINDS {
        let (mut app, button) = spawn_look_combo(kind);
        assert_combo_look(&app, button, false, &format!("{kind:?} closed"));

        activate(&mut app, button);
        assert!(combo_is_expanded(&app, button), "{kind:?}");
        assert_combo_look(&app, button, true, &format!("{kind:?} open"));

        press_escape(&mut app);
        assert!(!combo_is_expanded(&app, button), "{kind:?}");
        assert_combo_look(&app, button, false, &format!("{kind:?} escaped"));
    }
}

#[test]
fn a_combo_button_rests_once_its_popup_loses_the_focus() {
    for kind in COMBO_KINDS {
        let (mut app, button) = spawn_look_combo(kind);
        pointer_over_or_out(&mut app, button, true);
        activate(&mut app, button);
        pointer_over_or_out(&mut app, button, false);
        let other = app.world_mut().spawn(Node::default()).id();

        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(other, FocusCause::Navigated);
        for _ in 0..3 {
            app.update();
        }

        assert!(!combo_is_expanded(&app, button), "{kind:?}");
        assert_combo_look(&app, button, false, &format!("{kind:?}"));
    }
}

#[test]
fn a_theme_change_keeps_an_open_combo_button_highlighted() {
    for kind in COMBO_KINDS {
        let (mut app, button) = spawn_look_combo(kind);
        activate(&mut app, button);

        toggle_theme(&mut app);
        app.update();

        assert!(combo_is_expanded(&app, button), "{kind:?}");
        assert_combo_look(&app, button, true, &format!("{kind:?}"));
    }
}

#[test]
fn a_combo_button_is_highlighted_while_hovered_or_pressed() {
    for kind in COMBO_KINDS {
        let (mut app, button) = spawn_look_combo(kind);

        // `PreUpdate` would reset `Hovered`, as no pointer is over anything here.
        app.world_mut().entity_mut(button).insert(Hovered(true));
        app.world_mut().run_schedule(Last);
        assert_combo_look(&app, button, true, &format!("{kind:?} hovered"));
        app.world_mut().entity_mut(button).insert(Hovered(false));
        app.world_mut().run_schedule(Last);
        assert_combo_look(&app, button, false, &format!("{kind:?} left"));

        press(&mut app, button);
        assert_combo_look(&app, button, true, &format!("{kind:?} pressed"));
        app.world_mut().entity_mut(button).remove::<Pressed>();
        app.update();
        assert_combo_look(&app, button, false, &format!("{kind:?} let go"));
    }
}

#[test]
fn a_disabled_combo_button_is_not_highlighted() {
    for kind in COMBO_KINDS {
        let (mut app, button) = spawn_look_combo(kind);
        app.world_mut()
            .entity_mut(button)
            .insert(InteractionDisabled);
        app.update();

        pointer_over_or_out(&mut app, button, true);
        press(&mut app, button);
        app.world_mut().entity_mut(button).insert(Hovered(true));
        app.world_mut().run_schedule(Update);
        app.world_mut().run_schedule(Last);

        let colors = *app.world().get_resource::<Theme>().unwrap().colors();
        // A color button marks itself disabled with its border.
        let border = if matches!(kind, ComboKind::Palette) {
            colors.text_disabled
        } else {
            colors.border
        };
        assert_eq!(
            background(&app, button),
            colors.background_primary,
            "{kind:?}"
        );
        assert_eq!(
            app.world().get::<BorderColor>(button),
            Some(&BorderColor::all(border)),
            "{kind:?}"
        );
    }
}

#[test]
fn combo_values_follow_renames_and_resets_and_idle_frames_do_not_visit_them() {
    let mut app = headless_app();
    let (combo, button) = spawn_combo(&mut app);
    select_by_text(&mut app, combo, "b");
    let item = items_of(&app, combo)[1];

    mislabel(&mut app, button);
    app.update();
    assert_eq!(label_of(&app, button), Some("stale"), "idle visit");

    reset_accessibility_node(&mut app, button);
    app.update();
    let node = accessibility_node_of(&app, button);
    assert_eq!(node.role(), accesskit::Role::ComboBox);
    assert_eq!(node.value(), Some("b"));
    assert_eq!(node.label(), None);

    rename(&mut app, item, "c");
    assert_eq!(accessibility_node_of(&app, button).value(), Some("c"));

    app.world_mut().despawn(item);
    app.update();
    app.update();
    assert_eq!(accessibility_node_of(&app, button).value(), Some(""));
}

#[test]
fn a_focus_on_an_ancestor_keeps_a_hovered_popup_open_only_while_it_is_not_shown() {
    let mut app = wheel_app();
    let ancestor = app.world_mut().spawn((Node::default(), TabIndex(0))).id();
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["a", "b"].map(|s| Item::new(s.to_string()))),
            ChildOf(ancestor),
        ))
        .id();
    app.update();
    app.update();
    let list = app.world().get::<ComboRefs>(combo).unwrap().list();
    // A press hides the focus, Tab shows it.
    for (shown, expected) in [(false, ComboState::Open), (true, ComboState::Closed)] {
        app.world_mut().entity_mut(combo).insert(ComboState::Open);
        app.update();
        hover(&mut app, &[(PointerId::Mouse, list)]);
        app.world_mut()
            .get_resource_mut::<InputFocusVisible>()
            .unwrap()
            .0 = shown;
        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(ancestor, FocusCause::Navigated);
        app.update();
        app.update();
        assert_eq!(app.world().get::<ComboState>(combo), Some(&expected));
    }
}

#[test]
fn a_combo_builds_its_rows_at_each_opening_from_what_changed_while_closed() {
    #[derive(Resource, Default)]
    struct Created(usize);
    fn create(row: In<ItemViewSpawner>, mut created: ResMut<Created>, mut commands: Commands) {
        created.0 += 1;
        commands.spawn((Node::default(), ChildOf(row.view)));
    }

    let mut app = headless_app();
    app.init_resource::<Created>();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let create = app.world_mut().register_system(create);
    let (plain, plain_button) = spawn_combo(&mut app);
    let (custom, _) = spawn_combo(&mut app);
    let refs = |app: &App, combo| *app.world().get::<ComboRefs>(combo).unwrap();
    let list = refs(&app, plain).list();
    let custom_list = refs(&app, custom).list();
    app.world_mut()
        .entity_mut(custom_list)
        .insert(ItemViewCreator::new(create));
    settle_frames(&mut app);
    assert!(item_views(&app, list).is_empty());
    assert_eq!(app.world().get_resource::<Created>().unwrap().0, 0);

    let source = app
        .world_mut()
        .spawn(
            Selection::builder()
                .zero_or_one()
                .build_with_items(["x", "y", "z"].map(|s| Item::new(s.to_string()))),
        )
        .id();
    settle_frames(&mut app);
    let items = items_of(&app, source);
    app.world_mut()
        .entity_mut(items[2])
        .insert(ItemNote::new("last"));
    app.world_mut()
        .entity_mut(plain)
        .insert(Selection::reference(source));
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(source, |selection| selection.set_selection([items[1]]));
        })
        .unwrap();
    settle_frames(&mut app);
    assert!(item_views(&app, list).is_empty());

    activate(&mut app, plain_button);
    app.update();
    let rows = item_views(&app, list);
    assert_eq!(rows.len(), 3);
    assert_eq!(row_text(&app, rows[2]), "z");
    assert!(app.world().entity(rows[1]).contains::<Selected>());
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(rows[2])
            .unwrap()
            .label(),
        Some("z last")
    );
    press_key_on(&mut app, KeyCode::ArrowDown);
    assert_eq!(
        app.world().get::<ActiveDescendant>(list).unwrap().0,
        Some(rows[2]),
        "the first key moves from the selected row"
    );

    for opening in 1..=2 {
        app.world_mut().entity_mut(custom).insert(ComboState::Open);
        settle_frames(&mut app);
        assert_eq!(
            app.world().get_resource::<Created>().unwrap().0,
            2 * opening
        );
        app.world_mut()
            .entity_mut(custom)
            .insert(ComboState::Closed);
        settle_frames(&mut app);
        assert!(item_views(&app, custom_list).is_empty());
    }
}

#[test]
fn hiding_the_panel_of_an_open_combo_closes_it() {
    let mut app = headless_app();
    let panel = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["a", "b"].map(|s| Item::new(s.to_string()))),
            ChildOf(panel),
        ))
        .id();
    settle_frames(&mut app);
    let refs = *app.world().get::<ComboRefs>(combo).unwrap();
    check_that_hiding_a_panel_closes_the_combo(&mut app, panel, combo, refs.button(), refs.list());
}

#[test]
fn a_combo_opened_as_it_spawns_under_a_shown_panel_stays_open() {
    for kind in COMBO_KINDS {
        let mut app = headless_app();
        let panel = app.world_mut().spawn(Node::default()).id();
        let selection = Selection::builder()
            .zero_or_one()
            .build_with_items(["a", "b"].map(|s| Item::new(s.to_string())));
        let mut combo = app.world_mut().spawn((selection, ChildOf(panel)));
        match kind {
            ComboKind::Plain => combo.insert(Combo),
            ComboKind::Filter => combo.insert(FilterCombo::default()),
            ComboKind::Palette => combo.insert(ColorPaletteCombo),
        };
        let combo = combo.id();
        app.world_mut().flush();
        app.world_mut().entity_mut(combo).insert(ComboState::Open);
        settle_frames(&mut app);
        assert_eq!(
            app.world().get::<ComboState>(combo),
            Some(&ComboState::Open),
            "{kind:?}"
        );
    }
}

fn combo_of(app: &App, button: Entity) -> Entity {
    app.world().get::<ChildOf>(button).unwrap().parent()
}

fn set_combo_disabled(app: &mut App, entity: Entity, disabled: bool) {
    let mut entity = app.world_mut().entity_mut(entity);
    if disabled {
        entity.insert(InteractionDisabled);
    } else {
        entity.remove::<InteractionDisabled>();
    }
    for _ in 0..3 {
        app.update();
    }
}

fn is_tab_stop(app: &App, entity: Entity) -> bool {
    app.world()
        .get::<TabIndex>(entity)
        .is_some_and(|index| index.0 >= 0)
}

fn is_disabled_node(app: &App, entity: Entity) -> bool {
    app.world()
        .get::<AccessibilityNode>(entity)
        .unwrap()
        .is_disabled()
}

#[test]
fn disabling_a_combo_disables_its_button_until_it_is_enabled_again() {
    for kind in COMBO_KINDS {
        let (mut app, button) = spawn_look_combo(kind);
        let combo = combo_of(&app, button);

        set_combo_disabled(&mut app, combo, true);

        click(&mut app, button);
        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(button, FocusCause::Navigated);
        press_key_on(&mut app, KeyCode::Enter);
        assert!(!combo_is_expanded(&app, button), "{kind:?}");
        assert!(!is_tab_stop(&app, button), "{kind:?}");
        assert!(is_disabled_node(&app, button), "{kind:?}");
        assert!(
            !app.world().entity(button).contains::<Pressed>(),
            "{kind:?}"
        );
        let colors = *app.world().get_resource::<Theme>().unwrap().colors();
        assert_eq!(background(&app, button), colors.background_primary);

        set_combo_disabled(&mut app, combo, false);

        assert!(is_tab_stop(&app, button), "{kind:?}");
        assert!(!is_disabled_node(&app, button), "{kind:?}");
        click(&mut app, button);
        app.update();
        assert!(combo_is_expanded(&app, button), "{kind:?}");
    }
}

#[test]
fn disabling_a_combo_closes_its_open_popup() {
    for kind in COMBO_KINDS {
        let (mut app, button) = spawn_look_combo(kind);
        let combo = combo_of(&app, button);
        activate(&mut app, button);
        assert!(combo_is_expanded(&app, button), "{kind:?}");

        set_combo_disabled(&mut app, combo, true);

        assert_eq!(
            app.world().get::<ComboState>(combo),
            Some(&ComboState::Closed),
            "{kind:?}"
        );
        assert!(!combo_is_expanded(&app, button), "{kind:?}");
    }
}

#[test]
fn a_disabled_combo_spawned_as_such_starts_disabled() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let items = || [Item::new("a".to_string())];
    let strings = || Selection::builder().zero_or_one();
    let world = app.world_mut();
    let combos = [
        world
            .spawn((
                Combo,
                strings().build_with_items(items()),
                InteractionDisabled,
            ))
            .id(),
        world
            .spawn((
                FilterCombo::default(),
                strings().build_with_items(items()),
                InteractionDisabled,
            ))
            .id(),
        world
            .spawn((
                ColorPaletteCombo,
                strings().build_with_items([Item { data: Color::WHITE }]),
                InteractionDisabled,
            ))
            .id(),
    ];
    for combo in combos {
        world.entity_mut(combo).insert(ChildOf(root));
    }
    for _ in 0..4 {
        app.update();
    }

    let world = app.world();
    let buttons = [
        world.get::<ComboRefs>(combos[0]).unwrap().button(),
        world.get::<FilterComboRefs>(combos[1]).unwrap().button(),
        world
            .get::<ColorPaletteComboRefs>(combos[2])
            .unwrap()
            .button(),
    ];
    for button in buttons {
        assert!(!is_tab_stop(&app, button), "{button}");
        assert!(is_disabled_node(&app, button), "{button}");
    }
}

#[test]
fn an_interaction_disabled_the_app_put_on_a_combo_button_outlasts_the_combos() {
    for kind in COMBO_KINDS {
        for app_first in [true, false] {
            let (mut app, button) = spawn_look_combo(kind);
            let combo = combo_of(&app, button);
            let (first, second) = if app_first {
                (button, combo)
            } else {
                (combo, button)
            };
            set_combo_disabled(&mut app, first, true);
            set_combo_disabled(&mut app, second, true);

            set_combo_disabled(&mut app, combo, false);

            let context = format!("{kind:?}, app first: {app_first}");
            assert!(!is_tab_stop(&app, button), "{context}");
            assert!(is_disabled_node(&app, button), "{context}");
            set_combo_disabled(&mut app, button, false);
            assert!(is_tab_stop(&app, button), "{context}");
        }
    }
}

#[test]
fn a_disabled_combo_keeps_its_button_disabled_when_the_app_enables_the_button() {
    for kind in COMBO_KINDS {
        let (mut app, button) = spawn_look_combo(kind);
        let combo = combo_of(&app, button);
        set_combo_disabled(&mut app, button, true);
        set_combo_disabled(&mut app, combo, true);

        set_combo_disabled(&mut app, button, false);

        assert!(!is_tab_stop(&app, button), "{kind:?}");
        assert!(is_disabled_node(&app, button), "{kind:?}");
        set_combo_disabled(&mut app, combo, false);
        assert!(is_tab_stop(&app, button), "{kind:?}");
    }
}

#[test]
fn a_combo_takes_its_accessible_name_from_its_accessible_label() {
    let mut app = headless_app();
    let (combo, button) = spawn_combo(&mut app);
    select_by_text(&mut app, combo, "b");
    check_naming_a_combo(&mut app, combo, button);

    let named = app
        .world_mut()
        .spawn((
            Combo,
            AccessibleLabel::new("Speed"),
            Selection::builder()
                .zero_or_one()
                .build_with_items([Item::new("Low".to_string())]),
        ))
        .id();
    app.update();
    let button = app.world().get::<ComboRefs>(named).unwrap().button();
    assert_eq!(label_of(&app, button), Some("Speed"));
    assert!(app.world().get::<AccessibilityNode>(named).is_none());
}

#[test]
fn moving_the_focus_between_the_controls_of_a_popup_keeps_it_open_and_leaving_closes_it() {
    for filter in [false, true] {
        let mut app = wheel_app();
        let create = app.world_mut().register_system(
            |spawner: In<ItemViewSpawner>, mut commands: Commands| {
                commands.spawn((Node::default(), TabIndex(0), ChildOf(spawner.view)));
            },
        );
        let create = ItemViewCreator::new(create);
        let outside = app.world_mut().spawn((Node::default(), TabIndex(0))).id();
        let items = Selection::builder()
            .zero_or_one()
            .build_with_items(["a", "b"].map(|s| Item::new(s.to_string())));
        let (combo, list) = if filter {
            let combo = app
                .world_mut()
                .spawn((FilterCombo::default(), create, items))
                .id();
            settle_frames(&mut app);
            let list = app.world().get::<FilterComboRefs>(combo).unwrap().list();
            (combo, list)
        } else {
            let combo = app.world_mut().spawn((Combo, items)).id();
            app.update();
            let list = app.world().get::<ComboRefs>(combo).unwrap().list();
            app.world_mut().entity_mut(list).insert(create);
            (combo, list)
        };
        app.world_mut().entity_mut(combo).insert(ComboState::Open);
        settle_frames(&mut app);
        let controls: Vec<Entity> = views_of_list(&mut app, list)
            .into_iter()
            .map(|view| app.world().get::<Children>(view).unwrap()[0])
            .collect();
        assert_eq!(controls.len(), 2);
        for (to, expected) in [
            (controls[0], ComboState::Open),
            (controls[1], ComboState::Open),
            (outside, ComboState::Closed),
        ] {
            app.world_mut()
                .get_resource_mut::<InputFocus>()
                .unwrap()
                .set(to, FocusCause::Navigated);
            app.update();
            app.update();
            assert_eq!(app.world().get::<ComboState>(combo), Some(&expected));
        }
    }
}

#[test]
fn a_popup_that_closes_with_the_focus_on_a_control_in_it_takes_the_focus_back() {
    for kind in ["combo", "filter", "palette"] {
        for hide in [false, true] {
            let mut app = wheel_app();
            let (combo, popup, _) = spawn_open_combo(&mut app, kind, Node::default(), ());
            let control = app
                .world_mut()
                .spawn((Node::default(), TabIndex(0), ChildOf(popup)))
                .id();
            app.world_mut()
                .get_resource_mut::<InputFocus>()
                .unwrap()
                .set(control, FocusCause::Navigated);
            app.update();
            let parent = app.world().get::<ChildOf>(combo).unwrap().parent();
            if hide {
                app.world_mut().get_mut::<Node>(parent).unwrap().display = Display::None;
            } else {
                app.world_mut().entity_mut(combo).insert(ComboState::Closed);
            }
            settle_frames(&mut app);
            let button = match kind {
                "combo" => app.world().get::<ComboRefs>(combo).unwrap().button(),
                "filter" => app.world().get::<FilterComboRefs>(combo).unwrap().button(),
                _ => app
                    .world()
                    .get::<ColorPaletteComboRefs>(combo)
                    .unwrap()
                    .button(),
            };
            let expected = (!hide).then_some(button);
            let focused = app.world().get_resource::<InputFocus>().unwrap().get();
            assert_eq!(focused, expected, "{kind}, hide: {hide}");
        }
    }
}

/// Spawns one kind of combo with `ComboState::Open` and `extra` in its bundle under `parent`,
/// its second option selected; returns the combo, its popup and its option list.
fn spawn_open_combo(
    app: &mut App,
    kind: &str,
    parent: Node,
    extra: impl Bundle,
) -> (Entity, Entity, Entity) {
    let parent = app.world_mut().spawn(parent).id();
    let world = app.world_mut();
    let bundle = (ComboState::Open, ChildOf(parent), extra);
    let texts = Selection::builder()
        .zero_or_one()
        .build_with_items(["a", "b"].map(|s| Item::new(s.to_string())));
    let combo = match kind {
        "combo" => world.spawn((texts, Combo, bundle)).id(),
        "filter" => world.spawn((texts, FilterCombo::default(), bundle)).id(),
        _ => {
            let colors = Selection::builder()
                .zero_or_one()
                .build_with_items([Color::BLACK, Color::WHITE].map(|data| Item { data }));
            world.spawn((colors, ColorPaletteCombo, bundle)).id()
        }
    };
    let item = items_of(app, combo)[1];
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(combo, |s| s.set_selection([item]));
        })
        .unwrap();
    settle_frames(app);
    let (popup, list) = match kind {
        "combo" => {
            let list = app.world().get::<ComboRefs>(combo).unwrap().list();
            (list, list)
        }
        "filter" => {
            let refs = app.world().get::<FilterComboRefs>(combo).unwrap();
            (refs.popup(), refs.list())
        }
        _ => {
            let refs = app.world().get::<ColorPaletteComboRefs>(combo).unwrap();
            (refs.popup(), refs.palette())
        }
    };
    (combo, popup, list)
}

#[test]
fn a_combo_spawned_open_opens() {
    for kind in ["combo", "filter", "palette"] {
        let mut app = wheel_app();
        let (combo, popup, list) = spawn_open_combo(&mut app, kind, Node::default(), ());
        assert_eq!(
            app.world().get::<ComboState>(combo),
            Some(&ComboState::Open),
            "{kind}"
        );
        assert_eq!(
            app.world().get::<Visibility>(popup),
            Some(&Visibility::Visible),
            "{kind}"
        );
        assert_eq!(item_views(&app, list).len(), 2, "{kind}");
    }
}

#[test]
fn a_combo_spawned_open_while_hidden_or_disabled_ends_closed() {
    let hidden = Node {
        display: Display::None,
        ..default()
    };
    for kind in ["combo", "filter", "palette"] {
        for (parent, disabled) in [(hidden.clone(), false), (Node::default(), true)] {
            let mut app = wheel_app();
            let (combo, popup, _) = if disabled {
                spawn_open_combo(&mut app, kind, parent, InteractionDisabled)
            } else {
                spawn_open_combo(&mut app, kind, parent, ())
            };
            assert_eq!(
                app.world().get::<ComboState>(combo),
                Some(&ComboState::Closed),
                "{kind}, disabled: {disabled}"
            );
            assert_eq!(
                app.world().get::<Visibility>(popup),
                Some(&Visibility::Hidden),
                "{kind}, disabled: {disabled}"
            );
        }
    }
}

#[derive(Resource, Default)]
struct Activations(u32);

#[test]
fn holding_enter_or_space_on_a_button_in_a_combo_row_activates_it_once_and_keeps_the_popup_open() {
    for key in [KeyCode::Enter, KeyCode::Space] {
        let mut app = wheel_app();
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let (combo, _, list) = spawn_open_combo(&mut app, "combo", Node::default(), ());
        let view = views_of_list(&mut app, list)[0];
        let button = app
            .world_mut()
            .spawn((Node::default(), Button, TabIndex(0), ChildOf(view)))
            .id();
        app.world_mut()
            .entity_mut(button)
            .observe(|_: On<Activate>, mut count: ResMut<Activations>| count.0 += 1);
        app.init_resource::<Activations>();
        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(button, FocusCause::Navigated);
        app.update();

        press_key_on(&mut app, key);
        hold_key_on(&mut app, key);

        assert_eq!(
            app.world().get::<ComboState>(combo),
            Some(&ComboState::Open),
            "{key:?}"
        );
        assert_eq!(
            app.world().get_resource::<Activations>().unwrap().0,
            1,
            "{key:?}"
        );
    }
}

#[test]
fn holding_enter_or_space_on_a_combo_button_leaves_the_popup_open() {
    for kind in ["combo", "palette"] {
        for key in [KeyCode::Enter, KeyCode::Space] {
            let mut app = wheel_app();
            app.world_mut().spawn((Window::default(), PrimaryWindow));
            let (combo, _, _) = spawn_open_combo(&mut app, kind, Node::default(), ());
            app.world_mut().entity_mut(combo).insert(ComboState::Closed);
            settle_frames(&mut app);
            let button = if kind == "combo" {
                app.world().get::<ComboRefs>(combo).unwrap().button()
            } else {
                app.world()
                    .get::<ColorPaletteComboRefs>(combo)
                    .unwrap()
                    .button()
            };
            app.world_mut()
                .get_resource_mut::<InputFocus>()
                .unwrap()
                .set(button, FocusCause::Navigated);
            app.update();

            press_key_on(&mut app, key);
            hold_key_on(&mut app, key);

            assert_eq!(
                app.world().get::<ComboState>(combo),
                Some(&ComboState::Open),
                "{kind}, {key:?}"
            );
        }
    }
}
