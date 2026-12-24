//! Scenario tests of the plugin as a whole: every screen builds, roots and layout.

use std::path::Path;

use bevy::prelude::*;
use bevy_pluim::badge::Badge;
use bevy_pluim::callout::Callout;
use bevy_pluim::checkbox::Checkbox;
use bevy_pluim::collapsible_card::{CollapsibleCard, CollapsibleCardRefs, FoldEdge};
use bevy_pluim::color_palette_combo::{ColorPaletteCombo, ColorPaletteComboRefs};
use bevy_pluim::color_push_button::ColorPushButton;
use bevy_pluim::combo::{Combo, ComboRefs};
use bevy_pluim::filter_chips::{Chip, FilterChips};
use bevy_pluim::filter_combo::{FilterCombo, FilterComboRefs};
use bevy_pluim::float::Float;
use bevy_pluim::gallery::{Gallery, GalleryCard};
use bevy_pluim::icon_button::{IconButton, IconButtonSize};
use bevy_pluim::kbd::Kbd;
use bevy_pluim::light_dark_toggle::LightDarkToggle;
use bevy_pluim::line_badge::LineBadge;
use bevy_pluim::link::Link;
use bevy_pluim::menu::{Menu, MenuEntry};
use bevy_pluim::modal::Modal;
use bevy_pluim::panel::{Panel, PanelRefs};
use bevy_pluim::pill::Pill;
use bevy_pluim::popover::Popover;
use bevy_pluim::progress_bar::ProgressBar;
use bevy_pluim::push_button::PushButton;
use bevy_pluim::segmented_control::SegmentedControl;
use bevy_pluim::select::{Item, Selection};
use bevy_pluim::setting_row::{SettingRow, SettingRows};
use bevy_pluim::switch::Switch;
use bevy_pluim::tab_bar::TabBar;
use bevy_pluim::text_field::TextField;
use bevy_pluim::theme_editor::{ThemeEditor, ThemeEditorRefs};
use bevy_pluim::toast::{Toast, ToastStack};
use bevy_pluim::toolbar::{Tool, Toolbar, ToolbarStyle};
use bevy_pluim::virtual_list::{RowHeight, VirtualList};
use bevy_stagecraft::{AppSetup, Check, Scenario, Step};

use crate::common::{spawn_camera_and_root, widgets_app};
use crate::widgets_setup::WidgetsSetup;
use crate::{laid_out, play};

#[test]
fn every_widgets_setup_screen_builds_and_shows_its_theme_button() {
    // A screen added to `WidgetsSetup` goes in here.
    let screens = [
        WidgetsSetup::Buttons,
        WidgetsSetup::Combos,
        WidgetsSetup::Lists,
        WidgetsSetup::ScrollAreas,
        WidgetsSetup::BreadCrumbs,
        WidgetsSetup::Tabs,
        WidgetsSetup::ColorPalette,
        WidgetsSetup::NamedSwatches,
        WidgetsSetup::NumericStepper,
        WidgetsSetup::Slider,
        WidgetsSetup::Checkboxes,
        WidgetsSetup::Switches,
        WidgetsSetup::SegmentedControls,
        WidgetsSetup::LightDarkToggle,
        WidgetsSetup::FilterChips,
        WidgetsSetup::Panel,
        WidgetsSetup::CollapsibleCard,
        WidgetsSetup::SettingRows,
        WidgetsSetup::Badge,
        WidgetsSetup::LineBadges,
        WidgetsSetup::EllipsisLabels,
        WidgetsSetup::Spinners,
        WidgetsSetup::IconButtons,
        WidgetsSetup::Gallery,
        WidgetsSetup::Toolbar,
        WidgetsSetup::Tooltip,
        WidgetsSetup::Toast,
        WidgetsSetup::ProgressBar,
        WidgetsSetup::Callout,
        WidgetsSetup::TextFields,
        WidgetsSetup::ButtonNames,
        WidgetsSetup::Themed,
        WidgetsSetup::VirtualList,
        WidgetsSetup::SeparatedVirtualList,
        WidgetsSetup::GroupedVirtualList,
        WidgetsSetup::ComboRows,
        WidgetsSetup::FilterComboRows,
        WidgetsSetup::ComboInGroup,
        WidgetsSetup::ComboControls,
        WidgetsSetup::FilterCombos,
        WidgetsSetup::ThemeEditor,
        WidgetsSetup::Reveal,
        WidgetsSetup::Modal,
        WidgetsSetup::ConfirmDialog,
        WidgetsSetup::Popover,
        WidgetsSetup::Menu,
        WidgetsSetup::ContextMenu,
    ];
    for screen in screens {
        let scenario = Scenario::new(format!("{screen:?}"))
            .app_setup(screen)
            .steps([Step::wait(2), Step::check(Check::shows("Change theme"))]);
        let report = play(&scenario);
        assert!(report.passed(), "{screen:?}: {:#?}", report.failures());
    }
}

#[test]
fn a_widgets_setup_captures_as_the_screen_it_built() {
    let mut world = World::new();
    assert_eq!(
        WidgetsSetup::capture(&mut world, Path::new("."), "x"),
        Ok(None)
    );
    for screen in [WidgetsSetup::Lists, WidgetsSetup::Themed] {
        screen.build(&mut world).unwrap();
        assert_eq!(
            WidgetsSetup::capture(&mut world, Path::new("."), "x"),
            Ok(Some(screen))
        );
    }
}

#[test]
fn the_cursor_overlays_roots_get_no_ui_root() {
    let mut app = App::new();
    app.add_plugins((
        bevy_stagecraft::HeadlessPlugins::default(),
        bevy_stagecraft::overlay::CursorOverlayPlugin,
    ));
    app.init_resource::<ClearColor>();
    app.add_plugins(bevy_pluim::WidgetsPlugin);
    app.finish();
    app.cleanup();
    spawn_camera_and_root(app.world_mut());
    app.update();
    app.update();

    let roots = app
        .world_mut()
        .query_filtered::<Entity, With<bevy_pluim::UiRoot>>()
        .iter(app.world())
        .count();
    assert_eq!(roots, 1, "only the app's own root is a UiRoot");
}

#[test]
fn widgets_stack_their_parts_when_the_app_brings_a_node() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let wide = || Node {
        width: px(420.0),
        ..default()
    };
    let cities = || {
        Selection::builder()
            .one()
            .build_with_items(["Delft", "Leiden"].map(Item::new))
    };
    let world = app.world_mut();
    let rows = world.spawn((SettingRows, wide(), ChildOf(root))).id();
    let first = world
        .spawn((SettingRow::new("One", "The first"), wide(), ChildOf(rows)))
        .id();
    let second = world
        .spawn((SettingRow::new("Two", "The second"), ChildOf(rows)))
        .id();
    let top = world
        .spawn((CollapsibleCard::new(FoldEdge::Top), wide(), ChildOf(root)))
        .id();
    let bottom = world
        .spawn((
            CollapsibleCard::new(FoldEdge::Bottom),
            wide(),
            ChildOf(root),
        ))
        .id();
    let panel = world
        .spawn((Panel::new("Trains"), wide(), ChildOf(root)))
        .id();
    let editor = world.spawn((ThemeEditor, wide(), ChildOf(root))).id();
    let padded = world
        .spawn((
            ThemeEditor,
            Node {
                padding: UiRect::all(px(30.0)),
                row_gap: px(3.0),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let combo = world.spawn((Combo, wide(), cities(), ChildOf(root))).id();
    let filter = world
        .spawn((FilterCombo::default(), wide(), cities(), ChildOf(root)))
        .id();
    let palette = world
        .spawn((
            ColorPaletteCombo,
            wide(),
            Selection::builder()
                .one()
                .build_with_items([Color::WHITE, Color::BLACK].map(|data| Item { data })),
            ChildOf(root),
        ))
        .id();
    for card in [top, bottom] {
        let body = app.world().get::<CollapsibleCardRefs>(card).unwrap().body();
        app.world_mut().spawn((
            Node {
                height: px(40.0),
                ..default()
            },
            ChildOf(body),
        ));
    }
    for _ in 0..6 {
        app.update();
    }

    let child = |app: &App, entity: Entity, index: usize| {
        app.world().get::<Children>(entity).unwrap()[index]
    };
    let assert_above = |app: &App, name: &str, upper: Entity, lower: Entity| {
        let (upper, lower) = (laid_out(app, upper), laid_out(app, lower));
        assert!(
            upper.max.y <= lower.min.y + 0.5,
            "{name}: {upper:?} is not above {lower:?}"
        );
    };
    assert_above(&app, "SettingRows", first, second);
    assert_above(
        &app,
        "SettingRow",
        child(&app, first, 0),
        child(&app, first, 1),
    );
    for (name, card) in [("Top card", top), ("Bottom card", bottom)] {
        assert_above(&app, name, child(&app, card, 0), child(&app, card, 1));
    }
    let header = app
        .world()
        .get::<CollapsibleCardRefs>(top)
        .unwrap()
        .header();
    assert_eq!(header, child(&app, top, 0));
    let header = app
        .world()
        .get::<CollapsibleCardRefs>(bottom)
        .unwrap()
        .header();
    assert_eq!(header, child(&app, bottom, 1));
    let refs = *app.world().get::<PanelRefs>(panel).unwrap();
    assert_above(&app, "Panel", refs.header(), refs.scroll_area());
    let refs = *app.world().get::<ThemeEditorRefs>(editor).unwrap();
    assert_above(&app, "ThemeEditor", refs.mode_label(), refs.scroll_area());
    let node = app.world().get::<Node>(padded).unwrap();
    assert_eq!(node.padding, UiRect::all(px(30.0)));
    assert_eq!(node.row_gap, px(3.0));
    let button = app.world().get::<ComboRefs>(combo).unwrap().button();
    let filter_button = app.world().get::<FilterComboRefs>(filter).unwrap().button();
    assert_above(&app, "Combo", button, child(&app, combo, 1));
    let palette_button = app
        .world()
        .get::<ColorPaletteComboRefs>(palette)
        .unwrap()
        .button();
    for (name, button) in [
        ("Combo", button),
        ("FilterCombo", filter_button),
        ("ColorPaletteCombo", palette_button),
    ] {
        let width = laid_out(&app, button).width();
        assert!((width - 420.0).abs() < 0.5, "{name} button is {width} wide");
    }
}

/// The size and offset of `widget` and every node under it, popups aside, relative to its center.
fn layout_of(app: &App, widget: Entity) -> Vec<(Vec2, Vec2)> {
    let origin = laid_out(app, widget).center();
    let mut found = Vec::new();
    let mut open = vec![widget];
    while let Some(entity) = open.pop() {
        // A scroll bar's stand-in has a `ComputedNode` but no place.
        if app.world().get::<UiGlobalTransform>(entity).is_some() {
            let rect = laid_out(app, entity);
            found.push((rect.size(), rect.center() - origin));
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            // A popup is placed against the window, not the widget.
            open.extend(
                children
                    .iter()
                    .filter(|child| app.world().get::<Float>(*child).is_none()),
            );
        }
    }
    found
}

/// Spawns one widget of each kind in a wrapper of its own, with `node` as its `Node` or with none,
/// and returns each with its wrapper and horizontal margin.
fn widgets_with_and_without_a_node(
    app: &mut App,
    with_node: bool,
) -> Vec<(&'static str, Entity, Entity)> {
    let root = spawn_camera_and_root(app.world_mut());
    let world = app.world_mut();
    let names = ["Delft", "Leiden", "Haarlem"];
    let strings = || {
        Selection::builder()
            .one()
            .build_with_items(names.map(Item::new))
    };
    let chips = Selection::builder().one().build_with_items(
        ["Intercity", "Sprinter", "Night train", "Freight"].map(|label| Item {
            data: Chip::new(label),
        }),
    );
    let cards =
        Selection::builder()
            .one()
            .build_with_items(
                [("Tram", "Rail"), ("Ferry", "Water")].map(|(label, group)| Item {
                    data: GalleryCard::new(Handle::default(), label, group),
                }),
            );
    let tools = Selection::builder()
        .one()
        .build_with_items(["Draw", "Erase"].map(|label| Item {
            data: Tool::new(Handle::default(), label),
        }));
    let mut spawned = Vec::new();
    let mut spawn = |world: &mut World, name: &'static str, width: f32, bundle: Box<dyn Spawn>| {
        // The wrapper leaves the widget the same room whatever its margin is.
        let margin = if places_itself(name) && name != "Toast" {
            0.0
        } else if with_node {
            8.0
        } else if name == "Link" {
            4.0
        } else {
            0.0
        };
        // A stretched button shows where it puts its parts.
        let (flex_direction, align_items) = if matches!(name, "PushButton" | "ColorPushButton") {
            (FlexDirection::Column, AlignItems::Stretch)
        } else {
            (FlexDirection::Row, AlignItems::FlexStart)
        };
        let wrapper = world
            .spawn((
                Node {
                    width: px(2.0f32.mul_add(margin, width)),
                    flex_shrink: 0.0,
                    flex_direction,
                    align_items,
                    ..default()
                },
                ChildOf(root),
            ))
            .id();
        let node = with_node.then(|| Node {
            margin: UiRect::all(px(margin)),
            // The default width of a theme editor is the app's to keep or replace.
            width: if name == "ThemeEditor" {
                px(width)
            } else {
                Val::Auto
            },
            ..default()
        });
        let widget = bundle.spawn(world, wrapper, node);
        spawned.push((name, wrapper, widget));
        (wrapper, widget)
    };
    spawn(
        world,
        "SegmentedControl",
        300.0,
        boxed((SegmentedControl, strings())),
    );
    spawn(world, "TabBar", 300.0, boxed((TabBar, strings())));
    spawn(world, "LightDarkToggle", 300.0, boxed(LightDarkToggle));
    spawn(world, "FilterChips", 200.0, boxed((FilterChips, chips)));
    spawn(
        world,
        "Toolbar",
        300.0,
        boxed((Toolbar::new(ToolbarStyle::Filled), tools)),
    );
    spawn(world, "Gallery", 100.0, boxed((Gallery, cards)));
    spawn(world, "Link", 200.0, boxed(Link::new("Timetable")));
    spawn(world, "Pill", 200.0, boxed(Pill::new("Idle")));
    spawn(world, "Kbd", 200.0, boxed(Kbd::new("R")));
    spawn(
        world,
        "ProgressBar",
        300.0,
        boxed(ProgressBar::new("Loading")),
    );
    spawn(world, "Callout", 200.0, boxed(Callout::new("Hi")));
    spawn(world, "TextField", 200.0, boxed(TextField::new("Delft")));
    spawn(
        world,
        "VirtualList",
        200.0,
        boxed((
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            Selection::builder()
                .one()
                .build_with_items(names.map(Item::new)),
        )),
    );
    spawn(world, "ThemeEditor", 440.0, boxed(ThemeEditor));
    spawn(
        world,
        "Toast",
        600.0,
        boxed(Toast::new(
            "The 14:32 Intercity to Leiden Centraal now leaves from platform 5 instead of platform 3",
        )),
    );
    spawn(
        world,
        "PushButton",
        300.0,
        boxed(PushButton::new("Depart", ">")),
    );
    spawn(
        world,
        "ColorPushButton",
        300.0,
        boxed(ColorPushButton::new(Color::BLACK)),
    );
    spawn(
        world,
        "IconButton",
        100.0,
        boxed((
            IconButton::new(Handle::default(), "Refresh", IconButtonSize::default()),
            Badge::new("3"),
        )),
    );
    spawn(
        world,
        "LineBadge",
        100.0,
        boxed(LineBadge::new("7", Color::BLACK)),
    );
    spawn(world, "Checkbox", 200.0, boxed(Checkbox::new("Delays")));
    spawn(world, "Switch", 200.0, boxed(Switch::new("Delays")));
    spawn(
        world,
        "Menu",
        300.0,
        boxed((
            Menu,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["Rename", "Delete"].map(|label| Item {
                    data: MenuEntry::new(label),
                })),
        )),
    );
    let modal = Modal::new(Panel::new("Trains"));
    let (anchor, _) = spawn(world, "Modal", 300.0, boxed(modal));
    let (_, popover) = spawn(world, "Popover", 300.0, boxed(Popover::new(anchor)));
    let (_, stack) = spawn(world, "ToastStack", 200.0, boxed(ToastStack));
    for _ in 0..2 {
        app.world_mut().spawn((
            Node {
                width: px(120.0),
                height: px(20.0),
                ..default()
            },
            ChildOf(popover),
        ));
    }
    for _ in 0..2 {
        app.world_mut().spawn((
            Node {
                width: px(50.0),
                height: px(20.0),
                ..default()
            },
            ChildOf(stack),
        ));
    }
    for _ in 0..8 {
        app.update();
    }
    spawned
}

/// Whether the widget's position is not its parent's to choose.
fn places_itself(name: &str) -> bool {
    matches!(
        name,
        "Callout" | "ToastStack" | "Toast" | "Modal" | "Popover"
    )
}

/// A bundle that can be spawned with or without a `Node` next to it.
trait Spawn {
    fn spawn(self: Box<Self>, world: &mut World, parent: Entity, node: Option<Node>) -> Entity;
}

struct Boxed<B>(B);

impl<B: Bundle> Spawn for Boxed<B> {
    fn spawn(self: Box<Self>, world: &mut World, parent: Entity, node: Option<Node>) -> Entity {
        match node {
            Some(node) => world.spawn((self.0, node, ChildOf(parent))).id(),
            None => world.spawn((self.0, ChildOf(parent))).id(),
        }
    }
}

fn boxed<B: Bundle>(bundle: B) -> Box<dyn Spawn> {
    Box::new(Boxed(bundle))
}

#[test]
fn widgets_keep_their_layout_when_the_app_brings_a_node() {
    let mut bare_app = widgets_app();
    let bare = widgets_with_and_without_a_node(&mut bare_app, false);
    let mut noded_app = widgets_app();
    let noded = widgets_with_and_without_a_node(&mut noded_app, true);

    let mut differences = Vec::new();
    for ((name, _, plain), (_, wrapper, widget)) in bare.into_iter().zip(noded) {
        let (expected, actual) = (layout_of(&bare_app, plain), layout_of(&noded_app, widget));
        let same = expected.len() == actual.len()
            && expected
                .iter()
                .zip(&actual)
                .all(|(a, b)| a.0.abs_diff_eq(b.0, 0.5) && a.1.abs_diff_eq(b.1, 0.5));
        if !same {
            differences.push(format!("{name}: {expected:?}\n  with a Node: {actual:?}"));
        }
        // Also the fields that only show in a crowded or a stretching parent.
        let node = noded_app.world().get::<Node>(widget).unwrap().clone();
        let mut bare_node = bare_app.world().get::<Node>(plain).unwrap().clone();
        bare_node.margin = node.margin;
        // Alignment in the parent is the app's.
        bare_node.align_self = node.align_self;
        bare_node.justify_self = node.justify_self;
        if name == "ThemeEditor" {
            bare_node.width = node.width;
        }
        // An open popover is placed against its anchor.
        if name == "Popover" {
            bare_node.left = node.left;
            bare_node.top = node.top;
            bare_node.max_height = node.max_height;
        }
        if node != bare_node {
            differences.push(format!("{name}: {bare_node:#?}\n  with a Node: {node:#?}"));
        }
        let margin = node.margin;
        let chosen = if places_itself(name) && name != "Toast" {
            0.0
        } else {
            8.0
        };
        assert_eq!(margin, UiRect::all(px(chosen)), "{name}");
        if !places_itself(name) {
            let outer = laid_out(&noded_app, wrapper).min;
            let inner = laid_out(&noded_app, widget).min;
            assert!(
                inner.abs_diff_eq(outer + Vec2::splat(8.0), 0.5),
                "{name}: {inner:?} in {outer:?}"
            );
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn a_widget_keeps_the_padding_and_gaps_the_app_chose() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let chosen = || Node {
        padding: UiRect::all(px(30.0)),
        column_gap: px(7.0),
        ..default()
    };
    let control = app
        .world_mut()
        .spawn((SegmentedControl, chosen(), ChildOf(root)))
        .id();
    let pill = app
        .world_mut()
        .spawn((Pill::new("Idle"), chosen(), ChildOf(root)))
        .id();
    app.update();
    // Replacing an immutable widget leaves the Node alone.
    app.world_mut()
        .entity_mut(pill)
        .insert(Pill::new("Running"));
    app.update();

    for entity in [control, pill] {
        let node = app.world().get::<Node>(entity).unwrap();
        assert_eq!(node.padding, UiRect::all(px(30.0)));
        assert_eq!(node.column_gap, px(7.0));
    }
}
