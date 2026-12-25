//! `color_palette` tests.

use crate::helpers::{
    BLUE, GREEN, NodeWrites, RED, assert_views_follow_item_order, background, click, click_row,
    combo_square, combo_value, despawns_the_source_of_a_widget, headless_app, hover,
    hover_and_toggle_theme, item_views, items_of, label_of, mislabel, node_writes, pointers_app,
    points_a_live_selection_at_items_that_are_gone, real_input, record_node_writes,
    replaces_a_source_by_an_empty_one, reset_accessibility_node, selected_colors, selection_colors,
    settle, settle_frames, single_entity_with, spawn_palette, spawn_palette_on, swatch_color,
    three_colors, toggle_theme,
};
use bevy::a11y::AccessibilityNode;
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{ListBox, ListBoxMultiSelect, ListItem};
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::color_palette::ColorPalette;
use bevy_pluim::color_palette_combo::ColorPaletteCombo;
use bevy_pluim::color_push_button::ColorPushButton;
use bevy_pluim::list::ItemView;
use bevy_pluim::select::{Item, ItemOf, ItemValues, Selection, SelectionValue};
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, Theme, ThemeMode};

#[test]
fn a_theme_change_restyles_a_palette_after_one_without_swatches() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let empty = app
        .world_mut()
        .spawn((
            ColorPalette,
            Selection::builder()
                .one()
                .build_with_items(Vec::<Item<Color>>::new()),
            ChildOf(root),
        ))
        .id();
    let populated = app
        .world_mut()
        .spawn((
            ColorPalette,
            Selection::builder()
                .one()
                .build_with_items([Color::WHITE, Color::BLACK].map(|data| Item { data })),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    assert!(item_views(&app, empty).is_empty());
    let swatches = item_views(&app, populated);
    assert_eq!(swatches.len(), 2);

    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(ThemeMode::Dark);
    app.update();
    app.update();

    for swatch in swatches {
        assert_eq!(
            background(&app, swatch),
            DEFAULT_DARK_THEME_COLORS.background_primary
        );
    }
}

#[test]
fn a_palette_is_a_list_box_and_its_swatches_are_list_items() {
    let mut app = headless_app();
    let (palette, swatches, _) = spawn_palette(&mut app, Selection::builder().zero_or_one());

    assert!(app.world().entity(palette).contains::<ListBox>());
    assert_eq!(swatches.len(), 3);
    for swatch in swatches {
        assert!(app.world().entity(swatch).contains::<ListItem>());
    }
}

#[test]
fn the_swatches_of_the_selection_are_selected_and_the_others_are_not() {
    let mut app = headless_app();
    let (palette, swatches, selection_ref) =
        spawn_palette(&mut app, Selection::builder().zero_or_one());
    assert!(selected_colors(&app, palette).is_empty());

    let blue = app
        .world()
        .entity(swatches[2])
        .get::<ItemView>()
        .unwrap()
        .item();
    app.world_mut()
        .entity_mut(selection_ref)
        .insert(Selection::Value(SelectionValue::ZeroOrOne(Some(blue))));
    app.update();

    assert_eq!(selected_colors(&app, palette), [BLUE]);
}

#[test]
fn palettes_sharing_a_selection_all_show_it_as_selected() {
    let mut app = headless_app();
    let (first, swatches, selection_ref) =
        spawn_palette(&mut app, Selection::builder().zero_or_more());
    let root = app.world_mut().spawn(Node::default()).id();
    let second = spawn_palette_on(&mut app, root, selection_ref);
    assert!(selected_colors(&app, second).is_empty());

    click_row(&mut app, swatches[1]);

    assert_eq!(selected_colors(&app, first), [GREEN]);
    assert_eq!(selected_colors(&app, second), [GREEN]);
}

#[test]
fn a_palette_over_a_selection_of_many_is_a_multi_select_list_box() {
    let mut app = headless_app();
    for (selection, multiple) in [
        (Selection::builder().one(), false),
        (Selection::builder().zero_or_one(), false),
        (Selection::builder().one_or_more(), true),
        (Selection::builder().zero_or_more(), true),
    ] {
        let (palette, _, _) = spawn_palette(&mut app, selection);

        assert_eq!(
            app.world().entity(palette).contains::<ListBoxMultiSelect>(),
            multiple
        );
    }
}

#[test]
fn clicking_a_swatch_selects_it_and_clicking_the_selected_one_deselects_it() {
    let mut app = headless_app();
    let (palette, swatches, selection_ref) =
        spawn_palette(&mut app, Selection::builder().zero_or_one());

    click_row(&mut app, swatches[0]);
    assert_eq!(selection_colors(&app, selection_ref), [RED]);
    assert_eq!(selected_colors(&app, palette), [RED]);

    click_row(&mut app, swatches[2]);
    assert_eq!(selection_colors(&app, selection_ref), [BLUE]);
    assert_eq!(selected_colors(&app, palette), [BLUE]);

    click_row(&mut app, swatches[2]);
    assert!(selection_colors(&app, selection_ref).is_empty());
    assert!(selected_colors(&app, palette).is_empty());
}

#[test]
fn clicking_a_selected_swatch_that_is_not_the_first_deselects_it() {
    let mut app = headless_app();
    let (palette, swatches, selection_ref) =
        spawn_palette(&mut app, Selection::builder().zero_or_more());
    for swatch in &swatches[..2] {
        click_row(&mut app, *swatch);
    }
    assert_eq!(selected_colors(&app, palette), [RED, GREEN]);

    click_row(&mut app, swatches[1]);

    assert_eq!(selection_colors(&app, selection_ref), [RED]);
    assert_eq!(selected_colors(&app, palette), [RED]);
}

#[test]
fn the_selection_rules_decide_what_a_swatch_click_does() {
    let mut app = headless_app();
    let (palette, swatches, selection_ref) = spawn_palette(&mut app, Selection::builder().one());
    assert_eq!(selected_colors(&app, palette), [RED]);

    click_row(&mut app, swatches[1]);
    assert_eq!(selected_colors(&app, palette), [GREEN]);
    click_row(&mut app, swatches[1]);
    assert_eq!(selection_colors(&app, selection_ref), [GREEN]);
    assert_eq!(selected_colors(&app, palette), [GREEN]);
}

#[test]
fn a_swatch_spawned_for_an_item_of_the_selection_starts_selected() {
    let mut app = headless_app();
    let (palette, _, selection_ref) = spawn_palette(&mut app, Selection::builder().zero_or_more());
    let yellow = app
        .world_mut()
        .spawn((
            Item {
                data: Color::srgb(1.0, 1.0, 0.0),
            },
            ItemOf(selection_ref),
        ))
        .id();
    app.world_mut()
        .entity_mut(selection_ref)
        .insert(Selection::Value(SelectionValue::ZeroOrMore(
            smallvec::smallvec![yellow],
        )));
    app.update();
    app.update();

    assert_eq!(item_views(&app, palette).len(), 4);
    assert_eq!(selected_colors(&app, palette), [Color::srgb(1.0, 1.0, 0.0)]);
}

fn swatch_border(app: &App, swatch: Entity) -> (Color, Color) {
    let outer = app.world().entity(swatch).get::<BorderColor>().unwrap().top;
    let square = app.world().entity(swatch).get::<Children>().unwrap()[0];
    let inner = app.world().entity(square).get::<BorderColor>().unwrap().top;
    (outer, inner)
}

fn resting_dark_border(app: &mut App, swatch: Entity) -> (Color, Color) {
    app.world_mut().entity_mut(swatch).insert(Hovered(false));
    toggle_theme(app);
    app.world_mut().run_schedule(Update);
    toggle_theme(app);
    app.world_mut().run_schedule(Update);
    swatch_border(app, swatch)
}

#[test]
fn changing_the_theme_under_a_hovered_swatch_keeps_it_hovered() {
    let mut app = headless_app();
    let (_palette, swatches, _selection) =
        spawn_palette(&mut app, Selection::builder().zero_or_one());

    hover_and_toggle_theme(&mut app, swatches[1]);
    let hovered = swatch_border(&app, swatches[1]);

    assert_ne!(
        hovered,
        resting_dark_border(&mut app, swatches[1]),
        "the swatch under the pointer keeps its hover highlight"
    );
}

#[test]
fn changing_the_theme_under_a_hovered_selected_swatch_keeps_it_selected_and_hovered() {
    let mut app = headless_app();
    let (_palette, swatches, _selection) = spawn_palette(&mut app, Selection::builder().one());

    hover_and_toggle_theme(&mut app, swatches[0]);
    let hovered = swatch_border(&app, swatches[0]);

    assert_ne!(
        hovered,
        resting_dark_border(&mut app, swatches[0]),
        "the selected swatch under the pointer is highlighted more than a selected one"
    );
}

#[test]
fn a_palette_pointed_at_other_items_ignores_changes_to_the_old_ones() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let palette_items = |data: Vec<Color>| {
        Selection::builder()
            .one()
            .build_with_items(data.into_iter().map(|data| Item { data }))
    };
    let old = app.world_mut().spawn(palette_items(vec![RED, GREEN])).id();
    let new = app
        .world_mut()
        .spawn(palette_items(vec![BLUE, RED, GREEN, Color::WHITE]))
        .id();
    let palette = app
        .world_mut()
        .spawn((ColorPalette, Selection::reference(old), ChildOf(root)))
        .id();
    app.update();
    app.update();
    assert_eq!(item_views(&app, palette).len(), 2);

    app.world_mut()
        .entity_mut(palette)
        .insert(Selection::reference(new));
    app.update();
    app.update();
    assert_eq!(item_views(&app, palette).len(), 4);

    app.world_mut().spawn((Item { data: BLUE }, ItemOf(old)));
    app.update();
    app.update();
    assert_eq!(
        item_views(&app, palette).len(),
        4,
        "old items no longer drive the palette"
    );

    app.world_mut().spawn((Item { data: BLUE }, ItemOf(new)));
    app.update();
    app.update();
    assert_eq!(item_views(&app, palette).len(), 5);
}

#[test]
fn a_palette_despawns_a_second_swatch_of_one_item_and_keeps_the_others() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let colors = [Color::WHITE, Color::BLACK];
    let items = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(colors.map(|data| Item { data })),
        )
        .id();
    let palette = app
        .world_mut()
        .spawn((ColorPalette, Selection::reference(items), ChildOf(root)))
        .id();
    app.update();
    app.update();
    let views = item_views(&app, palette);
    assert_eq!(views.len(), 2);
    let copy = *app.world().get::<ItemView>(views[0]).unwrap();
    let twin = app.world_mut().spawn((copy, ChildOf(palette))).id();
    app.world_mut()
        .spawn((Item { data: Color::BLACK }, ItemOf(items)));
    app.update();
    app.update();
    assert!(app.world().get_entity(twin).is_err());
    let after = item_views(&app, palette);
    assert_eq!(after.len(), 3);
    assert_eq!(after[..2], views[..]);
}

#[test]
fn editing_an_item_color_in_place_updates_its_swatch_highlight_combo_preview_and_name() {
    use bevy::color::palettes::tailwind::{BLUE_500, GREEN_500, RED_500, YELLOW_300};
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((
            ColorPaletteCombo,
            Selection::builder().one().build_with_items(three_colors()),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    let button = single_entity_with::<ColorPushButton>(&mut app);
    click(&mut app, button);
    app.update();
    let palette = single_entity_with::<ColorPalette>(&mut app);
    let swatches = item_views(&app, palette);
    assert_eq!(swatches.len(), 3);
    let items = items_of(&app, combo);
    let border = |app: &App, swatch: Entity| app.world().get::<BorderColor>(swatch).unwrap().top;
    let before_border = border(&app, swatches[0]);
    let other_border = border(&app, swatches[1]);
    assert_eq!(combo_square(&app, button), Color::from(RED_500));

    let edited: Color = YELLOW_300.into();
    app.world_mut()
        .entity_mut(items[0])
        .get_mut::<Item<Color>>()
        .unwrap()
        .data = edited;
    app.update();
    app.update();

    assert_eq!(swatch_color(&app, swatches[0]), edited);
    assert_eq!(swatch_color(&app, swatches[1]), Color::from(BLUE_500));
    assert_eq!(swatch_color(&app, swatches[2]), Color::from(GREEN_500));
    assert_ne!(border(&app, swatches[0]), before_border, "highlight");
    assert_eq!(border(&app, swatches[1]), other_border, "unrelated row");
    assert_eq!(combo_square(&app, button), edited, "combo preview");
    assert_eq!(combo_value(&app, button), "yellow-300");
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(swatches[0])
            .unwrap()
            .label(),
        Some("yellow-300")
    );
    assert_eq!(item_views(&app, palette), swatches);
}

#[test]
fn a_color_palette_clears_and_refills_as_its_source_is_replaced_emptied_and_restored() {
    replaces_a_source_by_an_empty_one(
        "color palette",
        |app, source| {
            let root = app.world_mut().spawn(Node::default()).id();
            let palette = app
                .world_mut()
                .spawn((
                    ColorPalette,
                    Selection::builder().one().build_with_items_ref(source),
                    ChildOf(root),
                ))
                .id();
            settle_frames(app);
            palette
        },
        [
            Color::WHITE,
            Color::BLACK,
            Color::srgb(1.0, 0.0, 0.0),
            Color::srgb(0.0, 1.0, 0.0),
            Color::srgb(0.0, 0.0, 1.0),
        ],
        |app, palette| item_views(app, palette).len(),
    );
}

#[test]
fn a_new_swatch_leaves_the_node_of_the_other_swatches_unchanged() {
    let mut app = headless_app();
    app.init_resource::<NodeWrites>();
    app.add_systems(Last, record_node_writes);
    let root = app.world_mut().spawn(Node::default()).id();
    let palette = app
        .world_mut()
        .spawn((
            ColorPalette,
            Selection::builder()
                .one()
                .build_with_items([Color::WHITE, Color::BLACK].map(|data| Item { data })),
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    let swatches = item_views(&app, palette);
    let squares: Vec<Entity> = swatches
        .iter()
        .flat_map(|view| app.world().get::<Children>(*view).unwrap().iter())
        .collect();

    let writes = node_writes(&mut app, |app| {
        app.world_mut().spawn((Item { data: RED }, ItemOf(palette)));
        settle(app);
    });

    assert_eq!(item_views(&app, palette).len(), 3);
    assert!(
        swatches.iter().chain(&squares).all(|e| !writes.contains(e)),
        "an old swatch was written"
    );
}

#[test]
fn a_color_palette_is_cleared_when_the_source_behind_its_selection_is_despawned() {
    despawns_the_source_of_a_widget(
        "color palette",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let palette = app
                .world_mut()
                .spawn((ColorPalette, Selection::reference(selection), ChildOf(root)))
                .id();
            settle_frames(app);
            palette
        },
        [Color::WHITE, Color::BLACK, Color::srgb(1.0, 0.0, 0.0)],
        |app, palette| item_views(app, palette).len(),
    );
}

#[test]
fn a_color_palette_over_items_that_are_gone_shows_nothing_and_recovers() {
    points_a_live_selection_at_items_that_are_gone(
        "color palette",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let palette = app
                .world_mut()
                .spawn((ColorPalette, Selection::reference(selection), ChildOf(root)))
                .id();
            settle_frames(app);
            palette
        },
        [
            Color::WHITE,
            Color::BLACK,
            Color::srgb(1.0, 0.0, 0.0),
            Color::srgb(0.0, 1.0, 0.0),
        ],
        |app, palette| item_views(app, palette).len(),
    );
}

#[test]
fn palette_swatches_follow_the_order_of_their_items() {
    let mut app = headless_app();
    let palette = app
        .world_mut()
        .spawn((
            ColorPalette,
            Selection::builder()
                .one()
                .build_with_items([RED, GREEN, BLUE].map(|data| Item { data })),
        ))
        .id();
    app.update();
    app.update();
    let new_item = app.world_mut().spawn(Item { data: Color::WHITE }).id();

    assert_views_follow_item_order(&mut app, palette, new_item);
}

#[test]
fn a_swatch_goes_when_its_item_loses_its_color_and_comes_back_with_it() {
    let mut app = headless_app();
    let (palette, swatches, source) = spawn_palette(&mut app, Selection::builder().one());
    let item = app.world().get::<ItemValues>(source).unwrap()[0];

    app.world_mut().entity_mut(item).remove::<Item<Color>>();
    settle_frames(&mut app);
    assert_eq!(item_views(&app, palette), swatches[1..]);

    app.world_mut()
        .entity_mut(item)
        .insert(Item { data: Color::WHITE });
    settle_frames(&mut app);
    let after = item_views(&app, palette);
    assert_eq!(after.len(), 3);
    assert_eq!(after[1..], swatches[1..]);
    assert_eq!(selected_colors(&app, palette), [Color::WHITE]);
}

#[test]
fn swatch_names_return_after_a_reset_and_idle_frames_do_not_visit_them() {
    let mut app = headless_app();
    let (_, swatches, _) = spawn_palette(&mut app, Selection::builder().one());
    let name = label_of(&app, swatches[0]).unwrap().to_string();

    mislabel(&mut app, swatches[0]);
    app.update();
    assert_eq!(label_of(&app, swatches[0]), Some("stale"), "idle visit");

    reset_accessibility_node(&mut app, swatches[0]);
    app.update();
    assert_eq!(label_of(&app, swatches[0]), Some(name.as_str()));
}

/// The borders of a swatch and of its square, which show its state.
fn swatch_look(app: &App, swatch: Entity) -> [BorderColor; 2] {
    let square = app.world().get::<Children>(swatch).unwrap()[0];
    [swatch, square].map(|node| *app.world().get::<BorderColor>(node).unwrap())
}

fn mouse_buttons(app: &mut App) -> Mut<'_, ButtonInput<MouseButton>> {
    app.world_mut()
        .get_resource_mut::<ButtonInput<MouseButton>>()
        .unwrap()
}

#[test]
fn a_held_swatch_keeps_its_pressed_look_when_another_pointer_comes_and_leaves() {
    let primary = PointerButton::Primary;
    let finger = PointerId::Touch(1);
    let mut app = pointers_app();
    let (_, swatches, _) = spawn_palette(&mut app, Selection::builder().zero_or_more());
    // A release picks a swatch, so each holder takes its own. Not red: its `Selected` and
    // `SelectedHover` borders are the same.
    let holders = [(PointerId::Mouse, finger), (finger, PointerId::Mouse)];
    for ((holder, other), swatch) in holders.into_iter().zip(swatches.into_iter().skip(1)) {
        let rest = swatch_look(&app, swatch);
        let press = PointerAction::Press(primary);
        if holder == PointerId::Mouse {
            // Without it the app sends the resting mouse an `Over` every frame, which repaints.
            mouse_buttons(&mut app).press(MouseButton::Left);
        }
        real_input(&mut app, holder, swatch, Vec2::ZERO, press);
        let held = swatch_look(&app, swatch);
        assert_ne!(held, rest, "{holder:?}");

        hover(&mut app, &[(holder, swatch), (other, swatch)]);
        app.update();
        if holder == PointerId::Mouse {
            assert_eq!(swatch_look(&app, swatch), held, "arrived");
        }
        hover(&mut app, &[(holder, swatch)]);
        app.update();
        assert!(app.world().entity(swatch).contains::<Pressed>());
        assert_eq!(swatch_look(&app, swatch), held, "{holder:?}");

        let release = PointerAction::Release(primary);
        mouse_buttons(&mut app).release_all();
        real_input(&mut app, holder, swatch, Vec2::ZERO, release);
        hover(&mut app, &[]);
        app.update();
    }
}

#[test]
fn a_swatch_whose_holder_slid_off_looks_at_rest_after_another_pointer_leaves() {
    let primary = PointerButton::Primary;
    let finger = PointerId::Touch(1);
    let mut app = pointers_app();
    let (_, swatches, _) = spawn_palette(&mut app, Selection::builder().zero_or_more());
    let swatch = swatches[0];
    let rest = swatch_look(&app, swatch);
    let press = PointerAction::Press(primary);
    real_input(&mut app, finger, swatch, Vec2::ZERO, press);
    hover(&mut app, &[]);
    app.update();
    hover(&mut app, &[(PointerId::Mouse, swatch)]);
    app.update();
    hover(&mut app, &[]);
    app.update();

    assert!(app.world().entity(swatch).contains::<Pressed>());
    assert_eq!(swatch_look(&app, swatch), rest);
}

#[test]
fn a_finger_that_comes_or_goes_leaves_the_hover_look_of_a_swatch_under_the_mouse() {
    let finger = PointerId::Touch(1);
    let mut app = pointers_app();
    let (_, swatches, _) = spawn_palette(&mut app, Selection::builder().zero_or_more());
    let swatch = swatches[1];
    // Without it the app sends the resting mouse an `Over` every frame, which repaints.
    mouse_buttons(&mut app).press(MouseButton::Left);
    let rest = swatch_look(&app, swatch);
    hover(&mut app, &[(PointerId::Mouse, swatch)]);
    app.update();
    let hovered = swatch_look(&app, swatch);
    assert_ne!(hovered, rest);

    hover(&mut app, &[(PointerId::Mouse, swatch), (finger, swatch)]);
    app.update();
    assert_eq!(swatch_look(&app, swatch), hovered, "arrived");
    hover(&mut app, &[(PointerId::Mouse, swatch)]);
    app.update();
    assert_eq!(swatch_look(&app, swatch), hovered, "left");
}
