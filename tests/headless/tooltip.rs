//! `tooltip` tests.

use crate::helpers::{
    NodeWrites, access_of, bar_behind, click_with, finger_down, finger_moves, finger_up,
    give_width, headless_app, headless_app_with, hold_still, hover, is_dragged, is_hovered,
    long_press_app, node_writes, pointer_location, press_and_drag, press_key_on, press_with,
    record_node_writes, reset_accessibility_node, scroll_of, scrub_stepper_app, segments_of,
    selected_items, set_render_target, settle, spawn_segmented_control, spawn_tab_bar,
    spawn_toolbar, tabs_of, tap_in_one_frame, tick, toolbar_buttons, tooltip_app, touch,
    touch_slider, value_of_slider,
};
use bevy::a11y::AccessibilityNode;
use bevy::input::touch::TouchPhase;
use bevy::input_focus::pointer_focus::PointerFocusPlugin;
use bevy::input_focus::{FocusCause, InputFocus, InputFocusVisible};
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerDrag, PointerPress, PointerRelease};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::ui::{ComputedNode, FixedNode, Pressed, UiGlobalTransform};
use bevy::ui_widgets::{Activate, ScrollbarDragState};
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::UiRoot;
use bevy_pluim::badge::Badge;
use bevy_pluim::color_palette_combo::{ColorPaletteCombo, ColorPaletteComboRefs};
use bevy_pluim::combo::{Combo, ComboRefs};
use bevy_pluim::ellipsis_label::EllipsisLabel;
use bevy_pluim::filter_combo::{FilterCombo, FilterComboRefs};
use bevy_pluim::float::Float;
use bevy_pluim::icon_button::{IconButton, IconButtonSize};
use bevy_pluim::kbd::Kbd;
use bevy_pluim::label::Label;
use bevy_pluim::list::{ItemView, List};
use bevy_pluim::modal::{Modal, ModalRefs, ModalState};
use bevy_pluim::numeric_stepper::{NumericStepper, Value};
use bevy_pluim::panel::Panel;
use bevy_pluim::push_button::PushButton;
use bevy_pluim::segmented_control::SegmentLabels;
use bevy_pluim::select::{Item, Selection};
use bevy_pluim::setting_row::SettingRow;
use bevy_pluim::text_field::{TextField, TextFieldError, TextFieldRefs};
use bevy_pluim::toolbar::ToolbarStyle;
use bevy_pluim::tooltip::{Tooltip, TooltipPopup};

fn tooltip_popups(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut query = world.query_filtered::<&Children, With<TooltipPopup>>();
    let children: Vec<Entity> = query
        .iter(world)
        .flat_map(RelationshipTarget::iter)
        .collect();
    children
        .into_iter()
        .filter_map(|c| world.get::<Text>(c).map(|t| t.0.clone()))
        .collect()
}

#[test]
fn hovering_an_icon_button_longer_than_the_delay_shows_its_name_and_leaving_hides_it() {
    let (mut app, button) = tooltip_app();
    app.world_mut().entity_mut(button).insert(Hovered(true));
    tick(&mut app);
    tick(&mut app);
    assert!(
        tooltip_popups(&mut app).is_empty(),
        "shown before the delay"
    );

    for _ in 0..3 {
        tick(&mut app);
    }
    assert_eq!(tooltip_popups(&mut app), ["Pause"]);

    app.world_mut().entity_mut(button).insert(Hovered(false));
    tick(&mut app);
    tick(&mut app);
    assert!(tooltip_popups(&mut app).is_empty());
}

#[test]
fn a_press_hides_the_tooltip_until_the_pointer_has_left_and_returned() {
    let (mut app, button) = tooltip_app();
    app.world_mut().entity_mut(button).insert(Hovered(true));
    for _ in 0..6 {
        tick(&mut app);
    }
    assert_eq!(tooltip_popups(&mut app), ["Pause"]);

    app.world_mut().entity_mut(button).insert(Pressed);
    tick(&mut app);
    tick(&mut app);
    assert!(tooltip_popups(&mut app).is_empty());

    app.world_mut().entity_mut(button).remove::<Pressed>();
    for _ in 0..6 {
        tick(&mut app);
    }
    assert!(
        tooltip_popups(&mut app).is_empty(),
        "came back while still hovered"
    );

    app.world_mut().entity_mut(button).insert(Hovered(false));
    tick(&mut app);
    app.world_mut().entity_mut(button).insert(Hovered(true));
    for _ in 0..6 {
        tick(&mut app);
    }
    assert_eq!(tooltip_popups(&mut app), ["Pause"]);
}

#[test]
fn a_tooltip_popup_is_a_fixed_child_of_its_node() {
    let (mut app, button) = tooltip_app();
    app.world_mut().entity_mut(button).insert(Hovered(true));
    for _ in 0..6 {
        tick(&mut app);
    }
    let world = app.world_mut();
    let popups: Vec<(Option<Entity>, bool)> = world
        .query_filtered::<(Option<&ChildOf>, Has<FixedNode>), With<TooltipPopup>>()
        .iter(world)
        .map(|(parent, fixed)| (parent.map(ChildOf::parent), fixed))
        .collect();
    assert_eq!(popups, [(Some(button), true)]);
}

fn placement_app(window: (u32, u32), center: Vec2, size: Vec2) -> (App, Entity) {
    let mut app = headless_app();
    app.world_mut().spawn((
        Window {
            resolution: window.into(),
            ..default()
        },
        PrimaryWindow,
    ));
    let node = app
        .world_mut()
        .spawn((
            Node::default(),
            Tooltip::new("Tip"),
            ComputedNode {
                size,
                inverse_scale_factor: 1.0,
                ..default()
            },
            UiGlobalTransform::from_translation(center),
        ))
        .id();
    app.world_mut().entity_mut(node).insert(Hovered(true));
    for _ in 0..4 {
        tick(&mut app);
    }
    (app, node)
}

fn placed_popup(app: &mut App, popup_size: Vec2) -> (f32, f32) {
    let popup = {
        let world = app.world_mut();
        world
            .query_filtered::<Entity, With<TooltipPopup>>()
            .single(world)
            .unwrap()
    };
    app.world_mut().entity_mut(popup).insert(ComputedNode {
        size: popup_size,
        inverse_scale_factor: 1.0,
        ..default()
    });
    tick(app);
    let node = app.world().get::<Node>(popup).unwrap();
    let px = |val: Val| match val {
        Val::Px(px) => Some(px),
        _ => None,
    };
    (px(node.left).unwrap(), px(node.top).unwrap())
}

#[test]
fn a_tooltip_popup_stays_inside_a_restricted_viewport_not_the_primary_window() {
    let popup = Vec2::new(100.0, 20.0);
    let (mut app, _) = placement_app((800, 600), Vec2::new(390.0, 100.0), Vec2::new(20.0, 20.0));
    assert!((placed_popup(&mut app, popup).0 - 340.0).abs() < 0.01);
    let (mut app, node) = placement_app((800, 600), Vec2::new(390.0, 100.0), Vec2::new(20.0, 20.0));
    set_render_target(&mut app, node, UVec2::new(800, 600), 2.0);
    let (left, _) = placed_popup(&mut app, popup);
    assert!(
        (left + popup.x - (400.0 - 6.0)).abs() < 0.01,
        "left {left} does not keep 6 px from the viewport's right edge"
    );
    let (mut app, node) = placement_app((800, 600), Vec2::new(390.0, 100.0), Vec2::new(20.0, 20.0));
    set_render_target(&mut app, node, UVec2::ZERO, 1.0);
    assert!((placed_popup(&mut app, popup).0 - 340.0).abs() < 0.01);
}

#[test]
fn a_tooltip_popup_keeps_six_pixels_from_the_left_and_right_window_edges() {
    let popup = Vec2::new(100.0, 20.0);
    let (mut app, _) = placement_app((800, 600), Vec2::new(10.0, 100.0), Vec2::new(20.0, 20.0));
    assert!((placed_popup(&mut app, popup).0 - 6.0).abs() < 0.01);
    let (mut app, _) = placement_app((800, 600), Vec2::new(790.0, 100.0), Vec2::new(20.0, 20.0));
    let (left, _) = placed_popup(&mut app, popup);
    assert!(
        (left + popup.x - (800.0 - 6.0)).abs() < 0.01,
        "left {left} leaves less than 6 px at the right edge"
    );
    let (mut app, _) = placement_app((800, 600), Vec2::new(400.0, 100.0), Vec2::new(20.0, 20.0));
    assert!(
        (placed_popup(&mut app, popup).0 - 350.0).abs() < 0.01,
        "a node away from the edges has its popup centered"
    );
}

#[test]
fn a_tooltip_popup_is_below_its_node_or_above_it_when_it_would_run_off_the_bottom() {
    let popup = Vec2::new(100.0, 20.0);
    let (mut app, _) = placement_app((800, 600), Vec2::new(400.0, 100.0), Vec2::new(20.0, 20.0));
    assert!((placed_popup(&mut app, popup).1 - 116.0).abs() < 0.01);
    let (mut app, _) = placement_app((800, 600), Vec2::new(400.0, 580.0), Vec2::new(20.0, 20.0));
    assert!((placed_popup(&mut app, popup).1 - 544.0).abs() < 0.01);
}

#[test]
fn a_tooltip_popup_above_a_node_in_a_short_window_stays_below_the_window_margin() {
    let (mut app, _) = placement_app((800, 60), Vec2::new(400.0, 30.0), Vec2::new(20.0, 20.0));
    let (_, top) = placed_popup(&mut app, Vec2::new(100.0, 40.0));
    assert!(top >= 6.0, "top {top} is above the window margin");
}

#[test]
fn a_tooltip_with_empty_text_shows_no_popup() {
    let (mut app, node) = placement_app((800, 600), Vec2::new(400.0, 100.0), Vec2::new(20.0, 20.0));
    app.world_mut().entity_mut(node).insert(Tooltip::new(""));
    for _ in 0..4 {
        tick(&mut app);
    }
    let world = app.world_mut();
    assert_eq!(
        world
            .query_filtered::<Entity, With<TooltipPopup>>()
            .iter(world)
            .count(),
        0,
        "an empty tooltip shows a popup"
    );
    app.world_mut()
        .entity_mut(node)
        .insert(Tooltip::new("Back"));
    tick(&mut app);
    tick(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Back"]);
}

#[test]
fn a_tooltip_removed_and_inserted_again_shows_its_popup_on_the_next_hover() {
    let (mut app, button) = tooltip_app();
    app.world_mut().entity_mut(button).insert(Hovered(true));
    for _ in 0..6 {
        tick(&mut app);
    }
    assert_eq!(tooltip_popups(&mut app), ["Pause"]);

    app.world_mut().entity_mut(button).remove::<Tooltip>();
    tick(&mut app);
    tick(&mut app);
    assert!(tooltip_popups(&mut app).is_empty());

    app.world_mut()
        .entity_mut(button)
        .insert(Tooltip::new("Again"));
    for _ in 0..6 {
        tick(&mut app);
    }
    assert_eq!(tooltip_popups(&mut app), ["Again"]);
}

#[test]
fn a_showing_tooltip_follows_a_changed_text() {
    let (mut app, button) = tooltip_app();
    app.world_mut().entity_mut(button).insert(Hovered(true));
    for _ in 0..6 {
        tick(&mut app);
    }
    assert_eq!(tooltip_popups(&mut app), ["Pause"]);

    app.world_mut()
        .entity_mut(button)
        .insert(Tooltip::new("Resume"));
    tick(&mut app);
    tick(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Resume"]);
}

#[test]
fn a_tooltip_inserted_on_a_node_the_pointer_already_rests_on_shows_after_the_delay() {
    let (mut app, button) = tooltip_app();
    app.world_mut().entity_mut(button).insert(Hovered(true));
    tick(&mut app);
    tick(&mut app);
    app.world_mut().entity_mut(button).remove::<Tooltip>();
    tick(&mut app);
    app.world_mut()
        .entity_mut(button)
        .insert(Tooltip::new("Again"));
    tick(&mut app);
    assert!(
        tooltip_popups(&mut app).is_empty(),
        "shown before the delay"
    );
    for _ in 0..6 {
        tick(&mut app);
    }
    assert_eq!(tooltip_popups(&mut app), ["Again"]);
}

#[test]
fn a_tooltip_that_was_left_starts_its_delay_again_on_the_next_hover() {
    let (mut app, button) = tooltip_app();
    app.world_mut().entity_mut(button).insert(Hovered(true));
    tick(&mut app);
    tick(&mut app);
    app.world_mut().entity_mut(button).insert(Hovered(false));
    tick(&mut app);
    tick(&mut app);
    app.world_mut().entity_mut(button).insert(Hovered(true));
    tick(&mut app);
    tick(&mut app);
    assert!(tooltip_popups(&mut app).is_empty(), "the delay was kept");
    for _ in 0..4 {
        tick(&mut app);
    }
    assert_eq!(tooltip_popups(&mut app), ["Pause"]);
}

#[test]
fn despawning_the_icon_button_removes_its_tooltip() {
    let (mut app, button) = tooltip_app();
    app.world_mut().entity_mut(button).insert(Hovered(true));
    for _ in 0..6 {
        tick(&mut app);
    }
    assert_eq!(tooltip_popups(&mut app), ["Pause"]);

    app.world_mut().entity_mut(button).despawn();
    tick(&mut app);
    assert!(tooltip_popups(&mut app).is_empty());
}

#[test]
fn a_tooltip_the_app_put_on_an_underlined_toolbar_button_is_kept() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(
        &mut app,
        ToolbarStyle::Underlined,
        Selection::builder().zero_or_one(),
    );
    let select = toolbar_buttons(&app, toolbar)[0];
    app.world_mut()
        .entity_mut(select)
        .insert(Tooltip::new("Select (1)"));
    app.update();
    app.update();
    assert_eq!(
        app.world().get::<Tooltip>(select).map(|t| t.text.as_str()),
        Some("Select (1)")
    );
}

#[test]
fn a_tooltip_stays_hidden_while_a_numeric_stepper_is_scrubbed() {
    let (mut app, _, stepper, label) = scrub_stepper_app(0);
    give_width(&mut app, stepper);
    let increase = app
        .world_mut()
        .query_filtered::<(Entity, &Tooltip), With<IconButton>>()
        .iter(app.world())
        .find(|(_, tip)| tip.text == "Increase")
        .map(|(entity, _)| entity)
        .unwrap();
    // The button stays down, or `end_scrub` ends the drag in the first frame.
    app.world_mut()
        .get_resource_mut::<ButtonInput<MouseButton>>()
        .unwrap()
        .press(MouseButton::Left);
    press_and_drag(&mut app, label, PointerButton::Primary, 20.0);
    app.world_mut().entity_mut(increase).insert(Hovered(true));
    for _ in 0..8 {
        tick(&mut app);
    }
    assert!(
        tooltip_popups(&mut app).is_empty(),
        "a tooltip showed during a scrub"
    );
}

#[test]
fn a_resting_tooltip_marks_no_node_changed() {
    let (mut app, _) = placement_app((800, 600), Vec2::new(100.0, 100.0), Vec2::new(20.0, 20.0));
    placed_popup(&mut app, Vec2::new(100.0, 20.0));
    // `tick` runs only `Update`, so the recorder runs there too.
    app.init_resource::<NodeWrites>();
    app.add_systems(Update, record_node_writes);
    tick(&mut app);
    let writes = node_writes(&mut app, |app| {
        for _ in 0..3 {
            tick(app);
        }
    });
    assert!(writes.is_empty(), "written while resting: {writes:?}");
}

fn description(app: &App, node: Entity) -> Option<String> {
    access_of(app, node).3
}

fn described_node(app: &mut App, text: &str) -> Entity {
    let mut node = accesskit::Node::new(accesskit::Role::Button);
    node.set_label("Delete");
    let node = app
        .world_mut()
        .spawn((
            Node::default(),
            AccessibilityNode::from(node),
            Tooltip::new(text),
        ))
        .id();
    app.update();
    node
}

#[test]
fn a_tooltip_describes_its_node_and_follows_a_changed_or_removed_tooltip() {
    let mut app = headless_app();
    let node = described_node(&mut app, "Pause the game first");
    assert_eq!(
        description(&app, node).as_deref(),
        Some("Pause the game first")
    );
    assert!(tooltip_popups(&mut app).is_empty());

    app.world_mut()
        .entity_mut(node)
        .insert(Tooltip::new("Removes the line"));
    app.update();
    assert_eq!(description(&app, node).as_deref(), Some("Removes the line"));

    app.world_mut().get_mut::<Tooltip>(node).unwrap().text = String::new();
    app.update();
    assert_eq!(description(&app, node), None);

    app.world_mut()
        .entity_mut(node)
        .insert(Tooltip::new("Back"));
    app.update();
    app.world_mut().entity_mut(node).remove::<Tooltip>();
    app.update();
    assert_eq!(description(&app, node), None);
}

#[test]
fn a_tooltip_that_repeats_the_label_describes_nothing() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Pause", IconButtonSize::Regular),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    assert_eq!(access_of(&app, button).1.as_deref(), Some("Pause"));
    assert_eq!(description(&app, button), None);

    app.world_mut()
        .entity_mut(button)
        .insert(Tooltip::new("Pause the trains"));
    app.update();
    assert_eq!(
        description(&app, button).as_deref(),
        Some("Pause the trains")
    );

    app.world_mut().entity_mut(button).insert(IconButton::new(
        Handle::default(),
        "Resume",
        IconButtonSize::Regular,
    ));
    app.update();
    assert_eq!(access_of(&app, button).1.as_deref(), Some("Resume"));
    assert_eq!(description(&app, button), None);
}

#[test]
fn a_tooltip_that_repeats_a_text_nodes_value_describes_nothing() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let key = app
        .world_mut()
        .spawn((Kbd::new("Trains"), Tooltip::new("Trains"), ChildOf(root)))
        .id();
    let ellipsis = app
        .world_mut()
        .spawn((
            EllipsisLabel::new(Label::regular("Trains")),
            Tooltip::new("Trains"),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    for node in [key, ellipsis] {
        assert_eq!(access_of(&app, node).2.as_deref(), Some("Trains"));
        assert_eq!(description(&app, node), None);
    }

    app.world_mut().entity_mut(key).insert(Kbd::new("Buses"));
    app.world_mut()
        .entity_mut(ellipsis)
        .insert(EllipsisLabel::new(Label::regular("Buses")));
    app.update();
    app.update();
    for node in [key, ellipsis] {
        assert_eq!(description(&app, node).as_deref(), Some("Trains"));
        app.world_mut()
            .entity_mut(node)
            .insert(Tooltip::new("Buses"));
    }
    app.update();
    for node in [key, ellipsis] {
        assert_eq!(description(&app, node), None);
    }
}

#[test]
fn a_tooltip_that_repeats_a_value_of_another_role_still_describes_it() {
    let mut app = headless_app();
    let mut node = accesskit::Node::new(accesskit::Role::TextInput);
    node.set_value("Trains");
    let node = app
        .world_mut()
        .spawn((
            Node::default(),
            AccessibilityNode::from(node),
            Tooltip::new("Trains"),
        ))
        .id();
    app.update();
    assert_eq!(description(&app, node).as_deref(), Some("Trains"));
}

#[test]
fn a_reset_accessibility_node_is_described_again_and_an_idle_frame_writes_none() {
    let mut app = headless_app();
    let node = described_node(&mut app, "Pause the game first");
    reset_accessibility_node(&mut app, node);
    app.update();
    assert_eq!(
        description(&app, node).as_deref(),
        Some("Pause the game first")
    );

    app.update();
    let written = |app: &App| {
        app.world()
            .entity(node)
            .get_ref::<AccessibilityNode>()
            .unwrap()
            .last_changed()
    };
    let before = written(&app);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(written(&app), before);
}

#[test]
fn a_description_the_app_set_stays_beside_a_tooltip() {
    let mut app = headless_app();
    let node = described_node(&mut app, "Tip");
    app.world_mut()
        .get_mut::<AccessibilityNode>(node)
        .unwrap()
        .set_description("From the app");
    app.update();
    assert_eq!(description(&app, node).as_deref(), Some("From the app"));

    app.world_mut()
        .entity_mut(node)
        .insert(Tooltip::new("Other tip"));
    app.update();
    assert_eq!(description(&app, node).as_deref(), Some("From the app"));

    app.world_mut().entity_mut(node).remove::<Tooltip>();
    app.update();
    assert_eq!(description(&app, node).as_deref(), Some("From the app"));
}

#[test]
fn a_setting_row_keeps_its_description_beside_a_tooltip() {
    let mut app = headless_app();
    let row = app
        .world_mut()
        .spawn((
            SettingRow::new("Theme", "Light or dark"),
            Tooltip::new("Tip"),
        ))
        .id();
    app.update();
    app.update();
    assert_eq!(description(&app, row).as_deref(), Some("Light or dark"));
    app.world_mut().entity_mut(row).remove::<Tooltip>();
    app.update();
    assert_eq!(description(&app, row).as_deref(), Some("Light or dark"));
}

#[test]
fn a_setting_row_without_a_description_leaves_it_to_a_tooltip() {
    let mut app = headless_app();
    let row = app
        .world_mut()
        .spawn((SettingRow::new("Theme", ""), Tooltip::new("Tip")))
        .id();
    let settle = |app: &mut App| {
        app.update();
        app.update();
    };
    settle(&mut app);
    assert_eq!(description(&app, row).as_deref(), Some("Tip"));

    for (text, expected) in [("Light or dark", "Light or dark"), ("", "Tip")] {
        app.world_mut()
            .entity_mut(row)
            .insert(SettingRow::new("Theme", text));
        settle(&mut app);
        assert_eq!(description(&app, row).as_deref(), Some(expected));
    }

    app.world_mut().entity_mut(row).remove::<Tooltip>();
    settle(&mut app);
    assert_eq!(description(&app, row), None);
}

#[test]
fn a_badge_describes_its_button_before_the_tooltip_does() {
    let mut app = headless_app();
    let node = described_node(&mut app, "Tip");
    let settle = |app: &mut App| {
        app.update();
        app.update();
    };

    app.world_mut().entity_mut(node).insert(Badge::count(3));
    settle(&mut app);
    assert_eq!(description(&app, node).as_deref(), Some("3"));

    for empty in [true, false] {
        if empty {
            app.world_mut().entity_mut(node).insert(Badge::new(""));
        } else {
            app.world_mut().entity_mut(node).remove::<Badge>();
        }
        settle(&mut app);
        assert_eq!(description(&app, node).as_deref(), Some("Tip"));
    }

    app.world_mut().entity_mut(node).insert(Badge::new(""));
    settle(&mut app);
    let written = |app: &App| {
        app.world()
            .entity(node)
            .get_ref::<AccessibilityNode>()
            .unwrap()
            .last_changed()
    };
    let before = written(&app);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(written(&app), before, "an empty badge rewrites the node");
}

/// Spawns `widget` with a tooltip and returns it with the node that `focusable` finds.
fn tipped_widget(
    widget: impl Bundle,
    focusable: fn(&World, Entity) -> Entity,
) -> (App, Entity, Entity) {
    let mut app = headless_app_with(|app| {
        app.add_plugins((bevy::text::TextPlugin, bevy::ui_widgets::TextInputPlugin));
    });
    let owner = app.world_mut().spawn((widget, Tooltip::new("Tip"))).id();
    settle(&mut app);
    let part = focusable(app.world(), owner);
    (app, owner, part)
}

fn assert_tooltip_describes_the_part(widget: impl Bundle, focusable: fn(&World, Entity) -> Entity) {
    let (mut app, owner, part) = tipped_widget(widget, focusable);
    assert_eq!(description(&app, part).as_deref(), Some("Tip"));

    app.world_mut()
        .entity_mut(owner)
        .insert(Tooltip::new("Other"));
    app.update();
    assert_eq!(description(&app, part).as_deref(), Some("Other"));

    reset_accessibility_node(&mut app, part);
    settle(&mut app);
    assert_eq!(description(&app, part).as_deref(), Some("Other"));

    app.world_mut().entity_mut(part).insert(Tooltip::new("Own"));
    app.update();
    assert_eq!(description(&app, part).as_deref(), Some("Own"));
    app.world_mut().entity_mut(part).remove::<Tooltip>();
    app.update();
    assert_eq!(description(&app, part).as_deref(), Some("Other"));

    app.world_mut().entity_mut(owner).remove::<Tooltip>();
    app.update();
    assert_eq!(description(&app, part), None);
}

fn text_field_input(world: &World, field: Entity) -> Entity {
    world.get::<TextFieldRefs>(field).unwrap().input()
}

#[test]
fn a_tooltip_on_a_combo_describes_its_button() {
    assert_tooltip_describes_the_part(Combo, |world, combo| {
        world.get::<ComboRefs>(combo).unwrap().button()
    });
}

#[test]
fn a_tooltip_on_a_filter_combo_describes_its_button() {
    assert_tooltip_describes_the_part(FilterCombo::default(), |world, combo| {
        world.get::<FilterComboRefs>(combo).unwrap().button()
    });
}

#[test]
fn a_tooltip_on_a_color_palette_combo_describes_its_button() {
    assert_tooltip_describes_the_part(ColorPaletteCombo, |world, combo| {
        world.get::<ColorPaletteComboRefs>(combo).unwrap().button()
    });
}

#[test]
fn a_tooltip_on_a_text_field_describes_its_input() {
    assert_tooltip_describes_the_part(TextField::new(""), text_field_input);
}

#[test]
fn a_text_field_error_and_a_tooltip_share_the_description_of_the_input() {
    let (mut app, field, input) = tipped_widget(TextField::new(""), text_field_input);

    app.world_mut()
        .entity_mut(field)
        .insert(TextFieldError::new("Required"));
    settle(&mut app);
    assert_eq!(description(&app, input).as_deref(), Some("Required"));

    for tooltip in [Some("Other"), None] {
        match tooltip {
            Some(text) => app.world_mut().entity_mut(field).insert(Tooltip::new(text)),
            None => app.world_mut().entity_mut(field).remove::<Tooltip>(),
        };
        settle(&mut app);
        assert_eq!(description(&app, input).as_deref(), Some("Required"));
    }

    app.world_mut()
        .entity_mut(field)
        .insert(Tooltip::new("Back"));
    app.world_mut().entity_mut(field).remove::<TextFieldError>();
    settle(&mut app);
    assert_eq!(description(&app, input).as_deref(), Some("Back"));

    let written = |app: &App| {
        app.world()
            .entity(input)
            .get_ref::<AccessibilityNode>()
            .unwrap()
            .last_changed()
    };
    let before = written(&app);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(written(&app), before, "an idle frame writes the input");
}

fn focus_app() -> (App, Entity, Vec<Entity>) {
    let mut app = headless_app_with(|app| {
        app.add_plugins(PointerFocusPlugin);
    });
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.update();
    let root = app.world_mut().spawn((UiRoot, Node::default())).id();
    let buttons = ["Back", "Pause", "Next"]
        .map(|name| {
            app.world_mut()
                .spawn((
                    IconButton::new(Handle::default(), name, IconButtonSize::Regular),
                    ChildOf(root),
                ))
                .id()
        })
        .to_vec();
    settle(&mut app);
    (app, root, buttons)
}

fn wait(app: &mut App) {
    for _ in 0..6 {
        tick(app);
    }
}

fn focus_of(app: &App) -> Option<Entity> {
    app.world().get_resource::<InputFocus>().unwrap().get()
}

#[test]
fn tab_shows_the_tooltip_of_the_focused_node_after_the_delay_and_moves_it_with_the_focus() {
    let (mut app, _, buttons) = focus_app();
    press_key_on(&mut app, KeyCode::Tab);
    assert_eq!(focus_of(&app), Some(buttons[0]));
    tick(&mut app);
    assert!(
        tooltip_popups(&mut app).is_empty(),
        "shown before the delay"
    );
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Back"]);

    press_key_on(&mut app, KeyCode::Tab);
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Pause"]);

    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .clear();
    wait(&mut app);
    assert!(tooltip_popups(&mut app).is_empty(), "outlived the focus");
}

#[test]
fn activating_a_focused_node_hides_its_tooltip_until_it_is_focused_again() {
    let (mut app, _, buttons) = focus_app();
    press_key_on(&mut app, KeyCode::Tab);
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Back"]);

    press_key_on(&mut app, KeyCode::Enter);
    wait(&mut app);
    assert_eq!(focus_of(&app), Some(buttons[0]));
    assert!(
        tooltip_popups(&mut app).is_empty(),
        "shown after activation"
    );

    press_key_on(&mut app, KeyCode::Tab);
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Pause"]);
}

#[test]
fn a_click_or_a_tap_that_focuses_a_node_shows_no_tooltip() {
    let (mut app, _, buttons) = focus_app();
    for pointer in [PointerId::Mouse, PointerId::Touch(0)] {
        press_key_on(&mut app, KeyCode::Tab);
        wait(&mut app);
        assert_eq!(tooltip_popups(&mut app).len(), 1);

        press_with(&mut app, buttons[2], PointerButton::Primary, pointer);
        app.world_mut().trigger(PointerRelease {
            entity: buttons[2],
            pointer: Pointer::new(pointer, pointer_location()),
            button: PointerButton::Primary,
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        });
        wait(&mut app);
        assert_eq!(focus_of(&app), Some(buttons[2]));
        assert!(tooltip_popups(&mut app).is_empty(), "{pointer:?}");
        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .clear();
        tick(&mut app);
    }
}

#[test]
fn a_tap_in_one_frame_on_a_plain_node_shows_no_tooltip() {
    let finger = PointerId::Touch(1);
    for end in [
        PointerAction::Release(PointerButton::Primary),
        PointerAction::Cancel,
    ] {
        let mut app = long_press_app();
        let root = app.world_mut().spawn(Node::default()).id();
        let node = app
            .world_mut()
            .spawn((Node::default(), Tooltip::new("tip"), ChildOf(root)))
            .id();
        app.update();
        hover(&mut app, &[(finger, node)]);
        for action in [PointerAction::Press(PointerButton::Primary), end] {
            let input = PointerInput::new(finger, pointer_location(), action);
            app.world_mut().write_message(input);
        }
        app.update();
        hover(&mut app, &[]);
        hold_still(&mut app);
        assert!(tooltip_popups(&mut app).is_empty(), "{end:?}");
    }
}

#[test]
fn only_the_node_hovered_or_focused_last_shows_its_tooltip() {
    let (mut app, _, buttons) = focus_app();
    app.world_mut().entity_mut(buttons[2]).insert(Hovered(true));
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Next"]);

    // A key press runs whole frames, which would clear the hover.
    app.world_mut()
        .get_resource_mut::<InputFocusVisible>()
        .unwrap()
        .0 = true;
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(buttons[0], FocusCause::Navigated);
    tick(&mut app);
    tick(&mut app);
    assert!(is_hovered(&app, buttons[2]));
    assert!(
        tooltip_popups(&mut app).is_empty(),
        "the hovered one stayed"
    );
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Back"]);

    app.world_mut().entity_mut(buttons[1]).insert(Hovered(true));
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Pause"]);

    app.world_mut()
        .entity_mut(buttons[1])
        .insert(Hovered(false));
    wait(&mut app);
    assert_eq!(
        tooltip_popups(&mut app),
        ["Back"],
        "the next newest returns"
    );
    assert!(is_hovered(&app, buttons[2]));
}

#[test]
fn of_nested_tooltips_the_inner_one_shows() {
    let mut app = headless_app();
    let outer = app.world_mut().spawn(Tooltip::new("Outer")).id();
    let inner = app
        .world_mut()
        .spawn((Tooltip::new("Inner"), ChildOf(outer)))
        .id();
    for node in [inner, outer] {
        app.world_mut().entity_mut(node).insert(Hovered(true));
    }
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Inner"]);
}

#[test]
fn arrow_keys_in_a_toolbar_show_the_tooltip_of_the_focused_tool() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let toolbar = spawn_toolbar(
        &mut app,
        ToolbarStyle::Underlined,
        Selection::builder().zero_or_one(),
    );
    let tools = toolbar_buttons(&app, toolbar);
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(tools[0], FocusCause::Navigated);
    for tool in &tools[1..3] {
        press_key_on(&mut app, KeyCode::ArrowRight);
        assert_eq!(focus_of(&app), Some(*tool));
        wait(&mut app);
        let name = app.world().get::<Tooltip>(*tool).unwrap().text.clone();
        assert_eq!(tooltip_popups(&mut app), [name]);
    }
}

#[test]
fn arrow_keys_in_a_segmented_control_show_the_tooltip_of_the_focused_segment() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let control = spawn_segmented_control(&mut app);
    app.world_mut()
        .entity_mut(control)
        .insert(SegmentLabels::Hidden);
    let segments = segments_of(&app, control);
    for (segment, name) in segments.iter().zip(["First", "Second", "Third"]) {
        app.world_mut()
            .entity_mut(*segment)
            .insert(Tooltip::new(name));
    }
    settle(&mut app);
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(segments[0], FocusCause::Navigated);
    press_key_on(&mut app, KeyCode::ArrowRight);
    wait(&mut app);
    assert_eq!(focus_of(&app), Some(segments[1]));
    assert_eq!(tooltip_popups(&mut app), ["Second"]);
}

#[test]
fn escape_closes_a_modal_while_a_tooltip_shows_in_it() {
    let (mut app, root, _) = focus_app();
    let modal = app
        .world_mut()
        .spawn((Modal::new(Panel::new("Dialog")), ChildOf(root)))
        .id();
    settle(&mut app);
    let panel = app.world().get::<ModalRefs>(modal).unwrap().panel();
    let button = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Help", IconButtonSize::Regular),
            ChildOf(panel),
        ))
        .id();
    settle(&mut app);
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(button, FocusCause::Navigated);
    app.world_mut()
        .get_resource_mut::<InputFocusVisible>()
        .unwrap()
        .0 = true;
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Help"]);

    press_key_on(&mut app, KeyCode::Escape);
    wait(&mut app);
    assert_eq!(
        app.world().get::<ModalState>(modal),
        Some(&ModalState::Closed)
    );
    assert!(tooltip_popups(&mut app).is_empty());
}

fn navigate_to(app: &mut App, entity: Entity) {
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(entity, FocusCause::Navigated);
    app.world_mut()
        .get_resource_mut::<InputFocusVisible>()
        .unwrap()
        .0 = true;
}

#[test]
fn a_tooltip_on_a_text_field_shows_when_its_input_has_the_keyboard_focus() {
    let mut app = headless_app_with(|app| {
        app.add_plugins((bevy::text::TextPlugin, bevy::ui_widgets::TextInputPlugin));
    });
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let field = app
        .world_mut()
        .spawn((TextField::new("Ada"), Tooltip::new("Your name")))
        .id();
    settle(&mut app);
    press_key_on(&mut app, KeyCode::Tab);
    let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
    assert_eq!(focus_of(&app), Some(input));
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Your name"]);

    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .clear();
    wait(&mut app);
    assert!(tooltip_popups(&mut app).is_empty(), "outlived the focus");
}

#[test]
fn a_tooltip_around_focusable_nodes_shows_while_the_focus_is_on_one_without_its_own() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let group = app
        .world_mut()
        .spawn((Node::default(), Tooltip::new("Group")))
        .id();
    let [save, load] = ["Save", "Load"].map(|label| {
        app.world_mut()
            .spawn((PushButton::from_label(label), ChildOf(group)))
            .id()
    });
    let help = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Help", IconButtonSize::Regular),
            ChildOf(group),
        ))
        .id();
    settle(&mut app);

    navigate_to(&mut app, save);
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Group"]);

    press_key_on(&mut app, KeyCode::Enter);
    wait(&mut app);
    assert!(
        tooltip_popups(&mut app).is_empty(),
        "shown after activation"
    );

    navigate_to(&mut app, load);
    wait(&mut app);
    assert!(
        tooltip_popups(&mut app).is_empty(),
        "back on a move within the group"
    );

    navigate_to(&mut app, help);
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Help"]);

    navigate_to(&mut app, load);
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Group"]);
}

#[test]
fn focus_in_a_popup_shows_no_tooltip_of_the_node_that_holds_it() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let holder = app
        .world_mut()
        .spawn((Node::default(), Tooltip::new("Holder")))
        .id();
    let float = app
        .world_mut()
        .spawn((Node::default(), Float, ChildOf(holder)))
        .id();
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("Pick"), ChildOf(float)))
        .id();
    settle(&mut app);
    navigate_to(&mut app, button);
    wait(&mut app);
    assert!(tooltip_popups(&mut app).is_empty(), "covers the popup");
}

#[test]
fn a_tooltip_on_a_numeric_stepper_yields_to_its_buttons_and_shows_while_typing() {
    let mut app = headless_app_with(|app| {
        app.add_plugins((bevy::text::TextPlugin, bevy::ui_widgets::TextInputPlugin));
    });
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let stepper = app
        .world_mut()
        .spawn((
            NumericStepper::default(),
            Value::new_u8(1, 0, 3, 1).unwrap(),
            Tooltip::new("Speed"),
        ))
        .id();
    settle(&mut app);
    let increase = app.world().get::<Children>(stepper).unwrap()[3];
    let name = app.world().get::<Tooltip>(increase).unwrap().text.clone();
    navigate_to(&mut app, increase);
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), [name]);

    press_key_on(&mut app, KeyCode::F2);
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["Speed"]);
}

#[test]
fn a_badge_and_an_app_description_leave_the_tooltip_text_out() {
    let mut app = headless_app();
    let node = described_node(&mut app, "Tip");
    let settle = |app: &mut App| {
        app.update();
        app.update();
    };
    app.world_mut().entity_mut(node).insert(Badge::count(4));
    settle(&mut app);
    assert_eq!(description(&app, node).as_deref(), Some("4"));

    app.world_mut()
        .get_mut::<AccessibilityNode>(node)
        .unwrap()
        .set_description("From the app");
    settle(&mut app);
    assert_eq!(description(&app, node).as_deref(), Some("From the app, 4"));

    app.world_mut()
        .entity_mut(node)
        .insert(Tooltip::new("Other tip"));
    settle(&mut app);
    assert_eq!(description(&app, node).as_deref(), Some("From the app, 4"));

    app.world_mut()
        .get_mut::<AccessibilityNode>(node)
        .unwrap()
        .clear_description();
    settle(&mut app);
    assert_eq!(description(&app, node).as_deref(), Some("4"));

    app.world_mut()
        .get_mut::<AccessibilityNode>(node)
        .unwrap()
        .set_description("From the app");
    settle(&mut app);
    app.world_mut().entity_mut(node).remove::<Badge>();
    settle(&mut app);
    assert_eq!(description(&app, node).as_deref(), Some("From the app"));
}

fn lift_finger(app: &mut App, node: Entity, finger: PointerId) {
    click_with(app, node, PointerButton::Primary, finger);
    app.world_mut().trigger(PointerRelease {
        entity: node,
        pointer: Pointer::new(finger, pointer_location()),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    settle(app);
}

#[test]
fn a_long_press_that_shows_a_tooltip_selects_nothing_on_the_lift() {
    let items = || {
        Selection::builder()
            .one()
            .build_with_items(["First", "Second"].map(|s| Item::new(s.to_string())))
    };
    for (tip_on_bar, list) in [(true, false), (false, false), (true, true)] {
        let mut app = tooltip_app().0;
        let widget = if list {
            let widget = app.world_mut().spawn((List, items())).id();
            settle(&mut app);
            widget
        } else {
            spawn_tab_bar(&mut app, items())
        };
        let second = if list {
            let children = app.world().get::<Children>(widget).unwrap();
            children
                .iter()
                .filter(|&child| app.world().get::<ItemView>(child).is_some())
                .nth(1)
                .unwrap()
        } else {
            tabs_of(&app, widget)[1]
        };
        let tipped = if tip_on_bar { widget } else { second };
        app.world_mut()
            .entity_mut(tipped)
            .insert(Tooltip::new("tip"));
        settle(&mut app);
        let before = selected_items(&app, widget);

        let finger = PointerId::Touch(0);
        press_with(&mut app, second, PointerButton::Primary, finger);
        wait(&mut app);
        assert_eq!(tooltip_popups(&mut app), ["tip"]);
        lift_finger(&mut app, second, finger);
        assert_eq!(selected_items(&app, widget), before, "{tip_on_bar} {list}");
        assert!(tooltip_popups(&mut app).is_empty());

        // Each touch is a pointer of its own.
        let finger = PointerId::Touch(1);
        press_with(&mut app, second, PointerButton::Primary, finger);
        lift_finger(&mut app, second, finger);
        assert_ne!(selected_items(&app, widget), before, "a tap selects");
    }
}

#[test]
fn a_press_and_a_lift_in_one_frame_leave_no_long_press_waiting() {
    let mut app = long_press_app();
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("Go"), Tooltip::new("tip")))
        .id();
    app.update();

    // A new finger was over nothing the frame before, so this release reaches no node.
    hover(&mut app, &[(FINGER, button)]);
    tap_in_one_frame(&mut app, FINGER);
    hold_still(&mut app);
    assert!(tooltip_popups(&mut app).is_empty());
}

#[derive(Resource, Default)]
struct Activations(usize);

/// One press that reaches all of `under` in the same frame, as picking sends it.
fn press_all(app: &mut App, under: &[Entity], finger: PointerId) {
    for &entity in under {
        app.world_mut().trigger(PointerPress {
            entity,
            pointer: Pointer::new(finger, pointer_location()),
            count: 1,
            button: PointerButton::Primary,
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        });
    }
    app.update();
}

/// A finger's press on all of `under`, held past the delay if `hold`, then lifted.
fn press_all_and_lift(app: &mut App, under: &[Entity], finger: PointerId, hold: bool) {
    press_all(app, under, finger);
    if hold {
        wait(app);
        assert_eq!(tooltip_popups(app), ["tip"]);
    }
    for &node in under {
        lift_finger(app, node, finger);
    }
}

#[test]
fn a_long_press_that_shows_a_tooltip_activates_no_button_outside_its_nodes() {
    for around in [false, true] {
        for reversed in [false, true] {
            let case = format!("around: {around}, reversed: {reversed}");
            let mut app = tooltip_app().0;
            app.init_resource::<Activations>();
            let button = app
                .world_mut()
                .spawn(PushButton::from_label("behind"))
                .observe(|_: On<Activate>, mut count: ResMut<Activations>| count.0 += 1)
                .id();
            let tipped = app
                .world_mut()
                .spawn((Node::default(), Tooltip::new("tip")))
                .id();
            if around {
                app.world_mut().entity_mut(tipped).insert(ChildOf(button));
            }
            settle(&mut app);
            let mut under = [tipped, button];
            if reversed {
                under.reverse();
            }

            press_all_and_lift(&mut app, &under, PointerId::Touch(0), true);
            let taps = app.world().get_resource::<Activations>().unwrap().0;
            assert_eq!(taps, 0, "{case}");

            press_all_and_lift(&mut app, &under, PointerId::Touch(1), false);
            let taps = app.world().get_resource::<Activations>().unwrap().0;
            assert_eq!(taps, 1, "{case}: a tap activates");
        }
    }
}

#[test]
fn a_long_press_that_shows_a_tooltip_takes_the_scrub_of_a_stepper_behind_it() {
    let (mut app, _, stepper, label) = scrub_stepper_app(1);
    give_width(&mut app, stepper);
    let tipped = app
        .world_mut()
        .spawn((Node::default(), Tooltip::new("tip")))
        .id();
    settle(&mut app);
    let finger = PointerId::Touch(0);
    // Or the stepper ends a scrub that no finger is down for.
    touch(&mut app, 0, Vec2::ZERO, TouchPhase::Started);
    press_all(&mut app, &[tipped, label], finger);
    wait(&mut app);
    assert_eq!(tooltip_popups(&mut app), ["tip"]);
    app.world_mut().trigger(PointerDrag {
        entity: label,
        pointer: Pointer::new(finger, pointer_location()),
        button: PointerButton::Primary,
        distance: Vec2::new(100.0, 0.0),
        delta: Vec2::new(100.0, 0.0),
    });
    app.update();
    let value = app.world().get::<Value>(stepper).unwrap();
    assert_eq!(value.as_u8(), Some(1));
}

const FINGER: PointerId = PointerId::Touch(1);

/// Holds a finger on `under` until the popup shows.
fn long_press(app: &mut App, under: &[Entity], at: Vec2) {
    finger_down(app, under, at);
    hold_still(app);
    assert_eq!(tooltip_popups(app), ["tip"]);
}

fn number(app: &App, stepper: Entity) -> Option<u8> {
    app.world().get::<Value>(stepper).unwrap().as_u8()
}

fn editors(app: &mut App) -> usize {
    let mut fields = app.world_mut().query::<&TextField>();
    fields.iter(app.world()).count()
}

#[test]
fn a_slider_with_a_tooltip_on_or_around_it_is_dragged_after_a_long_press() {
    for around in [false, true] {
        for on_thumb in [false, true] {
            let case = format!("around: {around}, on the thumb: {on_thumb}");
            let mut app = long_press_app();
            let root = app.world_mut().spawn(Node::default()).id();
            let (slider, thumb) = touch_slider(&mut app, ChildOf(root));
            let tipped = if around { root } else { slider };
            app.world_mut()
                .entity_mut(tipped)
                .insert(Tooltip::new("tip"));
            let under = [if on_thumb { thumb } else { slider }];
            let at = Vec2::new(-40.0, 0.0);
            long_press(&mut app, &under, at);
            let held = value_of_slider(&app, slider);
            assert_eq!(held > 0.0, !on_thumb, "{case}: a track jump stands");
            let pressed = app.world().entity(slider).contains::<Pressed>();
            assert_eq!(pressed, !on_thumb, "{case}");

            let to = at + Vec2::new(60.0, 0.0);
            finger_moves(&mut app, &under, at, to);
            assert!(value_of_slider(&app, slider) > held, "{case}");
            assert!(is_dragged(&app, slider), "{case}");
            finger_up(&mut app, &under, to);
            assert!(!is_dragged(&app, slider), "{case}");
        }
    }
}

#[test]
fn a_stepper_with_a_tooltip_is_scrubbed_after_a_long_press_and_a_lift_opens_no_editor() {
    for scrub in [false, true] {
        let case = format!("scrub: {scrub}");
        let mut app = long_press_app();
        let stepper = app
            .world_mut()
            .spawn((
                NumericStepper::default(),
                Value::new_u8(1, 0, 9, 1).unwrap(),
                Tooltip::new("tip"),
            ))
            .id();
        settle(&mut app);
        give_width(&mut app, stepper);
        let children = app.world().get::<Children>(stepper).unwrap();
        let label = children
            .iter()
            .find(|&child| app.world().get::<Text>(child).is_some())
            .unwrap();
        long_press(&mut app, &[label], Vec2::ZERO);
        let mut end = Vec2::ZERO;
        if scrub {
            end = Vec2::new(50.0, 0.0);
            finger_moves(&mut app, &[label], Vec2::ZERO, end);
        }
        finger_up(&mut app, &[label], end);
        settle(&mut app);
        assert_eq!(
            number(&app, stepper),
            Some(if scrub { 6 } else { 1 }),
            "{case}"
        );
        assert_eq!(editors(&mut app), 0, "{case}");
    }
}

#[test]
fn a_slider_beside_another_node_in_a_tooltip_keeps_its_drag_in_either_press_order() {
    for sibling_first in [false, true] {
        let case = format!("sibling first: {sibling_first}");
        let mut app = long_press_app();
        let tipped = app
            .world_mut()
            .spawn((Node::default(), Tooltip::new("tip")))
            .id();
        let (slider, _) = touch_slider(&mut app, ChildOf(tipped));
        let sibling = app
            .world_mut()
            .spawn((Node::default(), ChildOf(tipped)))
            .id();
        app.update();
        // Picking sends a press to each node under the finger, in no fixed order.
        let press_sibling = |app: &mut App| {
            app.world_mut().trigger(PointerPress {
                entity: sibling,
                pointer: Pointer::new(FINGER, pointer_location()),
                count: 1,
                button: PointerButton::Primary,
                hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
            });
        };
        let at = Vec2::new(40.0, 0.0);
        if sibling_first {
            press_sibling(&mut app);
        }
        finger_down(&mut app, &[slider], at);
        if !sibling_first {
            press_sibling(&mut app);
        }
        hold_still(&mut app);
        assert_eq!(tooltip_popups(&mut app), ["tip"], "{case}");
        let held = value_of_slider(&app, slider);
        assert!(held > 0.0, "{case}");
        assert!(app.world().entity(slider).contains::<Pressed>(), "{case}");

        finger_moves(&mut app, &[slider], at, Vec2::new(-60.0, 0.0));
        assert!(value_of_slider(&app, slider) < held, "{case}");
    }
}

#[test]
fn a_long_press_that_shows_a_tooltip_takes_the_drag_of_a_slider_behind_it() {
    for wobble in [0.0, 2.0] {
        let case = format!("wobble: {wobble}");
        let mut app = long_press_app();
        let tipped = app
            .world_mut()
            .spawn((Node::default(), Tooltip::new("tip")))
            .id();
        let (slider, _) = touch_slider(&mut app, ());
        let under = [tipped, slider];
        let at = Vec2::new(40.0, 0.0);
        finger_down(&mut app, &under, at);
        let moved = at + Vec2::new(wobble, 0.0);
        if wobble > 0.0 {
            finger_moves(&mut app, &under, at, moved);
        }
        hold_still(&mut app);
        assert_eq!(tooltip_popups(&mut app), ["tip"], "{case}");
        assert_eq!(value_of_slider(&app, slider).to_bits(), 0, "{case}");

        let to = Vec2::new(-20.0, 0.0);
        finger_moves(&mut app, &under, moved, to);
        finger_moves(&mut app, &under, to, at);
        assert_eq!(value_of_slider(&app, slider).to_bits(), 0, "{case}");
        assert!(!is_dragged(&app, slider), "{case}");
        finger_up(&mut app, &under, at);

        finger_down(&mut app, &[slider], at);
        finger_moves(&mut app, &[slider], at, to);
        assert!(is_dragged(&app, slider), "{case}: a new press drags");
    }
}

#[test]
fn a_long_press_that_shows_a_tooltip_puts_back_the_target_of_a_scroll_bar_behind_it() {
    for on_thumb in [false, true] {
        let case = format!("on the thumb: {on_thumb}");
        let mut app = long_press_app();
        let tipped = app
            .world_mut()
            .spawn((Node::default(), Tooltip::new("tip")))
            .id();
        let (bar, thumb, contents, _) = bar_behind(&mut app);
        let under = [tipped, if on_thumb { thumb } else { bar }];
        let at = Vec2::new(0.0, 40.0);
        finger_down(&mut app, &under, at);
        // Short of a pan, but enough to drag the thumb.
        let moved = at + Vec2::new(0.0, 2.0);
        finger_moves(&mut app, &under, at, moved);
        assert_ne!(scroll_of(&app, contents).y, 100.0, "{case}");

        hold_still(&mut app);
        assert_eq!(tooltip_popups(&mut app), ["tip"], "{case}");
        assert_eq!(scroll_of(&app, contents).y, 100.0, "{case}");

        let to = Vec2::new(0.0, -10.0);
        finger_moves(&mut app, &under, moved, to);
        finger_moves(&mut app, &under, to, Vec2::new(0.0, -40.0));
        assert_eq!(scroll_of(&app, contents).y, 100.0, "{case}");
        let drag = app.world().get::<ScrollbarDragState>(thumb).unwrap();
        assert!(!drag.dragging, "{case}");
        finger_up(&mut app, &under, Vec2::new(0.0, -40.0));

        finger_down(&mut app, &[thumb], at);
        finger_moves(&mut app, &[thumb], at, to);
        assert!(scroll_of(&app, contents).y < 100.0, "{case}: a new press");
    }
}
