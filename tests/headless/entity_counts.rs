//! How many entities each widget adds, so that a new one per widget or item does not go unseen.

use crate::helpers::{headless_app, settle_frames, spawn_panel_a, spawn_panel_b};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::badge::Badge;
use bevy_pluim::breadcrumbs::BreadCrumbs;
use bevy_pluim::callout::{Callout, CalloutAt};
use bevy_pluim::card::Card;
use bevy_pluim::checkbox::Checkbox;
use bevy_pluim::collapsible_card::{CollapsibleCard, FoldEdge};
use bevy_pluim::color_palette::ColorPalette;
use bevy_pluim::color_palette_combo::ColorPaletteCombo;
use bevy_pluim::color_push_button::ColorPushButton;
use bevy_pluim::combo::Combo;
use bevy_pluim::confirm_dialog::ConfirmDialog;
use bevy_pluim::context_menu::ContextMenu;
use bevy_pluim::divider::Divider;
use bevy_pluim::ellipsis_label::EllipsisLabel;
use bevy_pluim::filter_chips::{Chip, FilterChips};
use bevy_pluim::filter_combo::FilterCombo;
use bevy_pluim::float::Float;
use bevy_pluim::gallery::{Gallery, GalleryCard};
use bevy_pluim::icon::Icon;
use bevy_pluim::icon_button::{IconButton, IconButtonSize};
use bevy_pluim::kbd::Kbd;
use bevy_pluim::label::Label;
use bevy_pluim::light_dark_toggle::LightDarkToggle;
use bevy_pluim::line_badge::LineBadge;
use bevy_pluim::link::Link;
use bevy_pluim::list::List;
use bevy_pluim::menu::{Menu, MenuEntry};
use bevy_pluim::modal::{Modal, ModalState};
use bevy_pluim::numeric_stepper::{NumericStepper, Value};
use bevy_pluim::panel::Panel;
use bevy_pluim::pill::Pill;
use bevy_pluim::popover::{Popover, PopoverState};
use bevy_pluim::progress_bar::ProgressBar;
use bevy_pluim::push_button::PushButton;
use bevy_pluim::reveal::{RevealControl, RevealGroup};
use bevy_pluim::scroll_area::ScrollArea;
use bevy_pluim::segmented_control::SegmentedControl;
use bevy_pluim::select::{Item, ItemOf, ItemsRef, Selection, SelectionValue};
use bevy_pluim::setting_row::{SettingRow, SettingRows};
use bevy_pluim::slider::Slider;
use bevy_pluim::spinner::Spinner;
use bevy_pluim::stack::{Stack, StackItem};
use bevy_pluim::switch::Switch;
use bevy_pluim::tab_bar::TabBar;
use bevy_pluim::text_field::TextField;
use bevy_pluim::theme_editor::ThemeEditor;
use bevy_pluim::toast::Toast;
use bevy_pluim::toolbar::{Tool, Toolbar, ToolbarStyle};
use bevy_pluim::tooltip::Tooltip;
use bevy_pluim::virtual_list::{RowHeight, VirtualList};

/// One widget with a fixed content. `total` counts the widget's own entity, its parts, popups
/// and observers, but not what the app brings: items, anchors and parents.
struct Row {
    module: &'static str,
    name: &'static str,
    total: usize,
    /// The number of items and what each one adds, for a widget with items.
    items: Option<(usize, usize)>,
    prepare: Prepare,
}

/// Spawns under `parent` what the app brings, and returns what spawns the widget.
type Prepare = fn(&mut World, Entity, usize) -> Spawn;
type Spawn = Box<dyn FnOnce(&mut World)>;

const fn widget(module: &'static str, name: &'static str, total: usize, prepare: Prepare) -> Row {
    Row {
        module,
        name,
        total,
        items: None,
        prepare,
    }
}

const fn with_items(
    module: &'static str,
    name: &'static str,
    items: usize,
    total: usize,
    per_item: usize,
    prepare: Prepare,
) -> Row {
    Row {
        module,
        name,
        total,
        items: Some((items, per_item)),
        prepare,
    }
}

/// Modules of `lib.rs` that hold no widget.
const NOT_WIDGETS: [&str; 3] = ["select", "tailwind", "theme"];

const TABLE: &[Row] = &[
    widget("badge", "Badge", 1, badge),
    with_items("breadcrumbs", "BreadCrumbs", 3, 17, 6, breadcrumbs),
    widget("callout", "Callout", 2, callout),
    widget("card", "Card", 1, card),
    widget("checkbox", "Checkbox", 4, checkbox),
    widget("collapsible_card", "CollapsibleCard", 4, collapsible_card),
    with_items("color_palette", "ColorPalette", 3, 11, 3, color_palette),
    with_items(
        "color_palette_combo",
        "ColorPaletteCombo, closed",
        200,
        14,
        0,
        color_palette_combo,
    ),
    widget("color_push_button", "ColorPushButton", 3, color_push_button),
    with_items("combo", "Combo, closed", 200, 17, 0, combo),
    widget(
        "confirm_dialog",
        "ConfirmDialog, closed",
        33,
        confirm_dialog,
    ),
    widget("context_menu", "ContextMenu", 0, context_menu),
    widget("divider", "Divider", 1, divider),
    with_items("filter_chips", "FilterChips", 3, 10, 3, filter_chips),
    with_items(
        "filter_combo",
        "FilterCombo, closed",
        200,
        28,
        0,
        filter_combo,
    ),
    widget("ellipsis_label", "EllipsisLabel", 4, ellipsis_label),
    widget("float", "Float", 1, float),
    with_items("gallery", "Gallery", 3, 19, 5, gallery),
    widget("icon", "Icon", 1, icon),
    widget("icon_button", "IconButton", 4, icon_button),
    widget("kbd", "Kbd", 1, kbd),
    widget("label", "Label", 1, label),
    widget(
        "light_dark_toggle",
        "LightDarkToggle",
        14,
        light_dark_toggle,
    ),
    widget("line_badge", "LineBadge", 1, line_badge),
    widget("link", "Link", 3, link),
    with_items("list", "List", 3, 8, 2, list),
    with_items("menu", "Menu", 3, 16, 5, menu),
    widget("modal", "Modal, closed", 21, modal),
    widget("numeric_stepper", "NumericStepper", 12, numeric_stepper),
    widget("panel", "Panel", 19, panel),
    widget("pill", "Pill", 1, pill),
    widget("popover", "Popover, closed", 6, popover),
    widget("progress_bar", "ProgressBar", 2, progress_bar),
    widget("push_button", "PushButton", 4, push_button),
    widget("reveal", "RevealGroup with a RevealControl", 2, reveal),
    widget("scroll_area", "ScrollArea", 8, scroll_area),
    with_items(
        "segmented_control",
        "SegmentedControl",
        3,
        11,
        3,
        segmented_control,
    ),
    widget("setting_row", "SettingRow", 7, setting_row),
    with_items("setting_row", "SettingRows", 3, 22, 7, setting_rows),
    widget("slider", "Slider", 5, slider),
    widget("spinner", "Spinner", 1, spinner),
    with_items("stack", "Stack", 2, 2, 0, stack),
    widget("switch", "Switch", 3, switch),
    with_items("tab_bar", "TabBar", 3, 8, 2, tab_bar),
    widget("text_field", "TextField", 9, text_field),
    widget("theme_editor", "ThemeEditor", 1461, theme_editor),
    widget("toast", "Toast", 3, toast),
    with_items("toolbar", "Toolbar", 3, 10, 3, toolbar),
    widget("tooltip", "Tooltip, hidden", 0, tooltip),
    with_items("virtual_list", "VirtualList", 10_000, 63, 0, virtual_list),
];

fn spawning(bundle: impl Bundle) -> Spawn {
    Box::new(move |world| {
        world.spawn(bundle);
    })
}

fn source<B: Bundle>(world: &mut World, items: usize, mut item: impl FnMut(usize) -> B) -> Entity {
    let source = world.spawn_empty().id();
    for index in 0..items {
        world.spawn((item(index), ItemOf(source)));
    }
    source
}

fn strings(world: &mut World, items: usize) -> Entity {
    source(world, items, |index| Item::new(format!("Item {index}")))
}

fn colors(world: &mut World, items: usize) -> Entity {
    source(world, items, |_| Item { data: Color::BLACK })
}

fn chooses_one(source: Entity) -> impl Bundle {
    Selection::builder().one().build_with_items_ref(source)
}

fn badge(world: &mut World, parent: Entity, _: usize) -> Spawn {
    let button = world
        .spawn((PushButton::from_label("Inbox"), ChildOf(parent)))
        .id();
    Box::new(move |world| {
        world.entity_mut(button).insert(Badge::count(3));
    })
}

fn breadcrumbs(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let source = strings(world, 0);
    let crumbs: Vec<Entity> = (0..items)
        .map(|index| {
            world
                .spawn((Item::new(format!("Crumb {index}")), ItemOf(source)))
                .id()
        })
        .collect();
    let selection = SelectionValue::OneOrMore(crumbs.into_iter().collect()).into_component();
    spawning((BreadCrumbs, selection, ItemsRef(source), ChildOf(parent)))
}

fn callout(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Callout::new("Here"), CalloutAt(Vec2::ZERO), ChildOf(parent)))
}

fn card(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Card, ChildOf(parent)))
}

fn checkbox(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Checkbox::new("Signals"), ChildOf(parent)))
}

fn collapsible_card(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((CollapsibleCard::new(FoldEdge::Top), ChildOf(parent)))
}

fn color_palette(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let source = colors(world, items);
    spawning((ColorPalette, chooses_one(source), ChildOf(parent)))
}

fn color_palette_combo(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let source = colors(world, items);
    spawning((ColorPaletteCombo, chooses_one(source), ChildOf(parent)))
}

fn color_push_button(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((ColorPushButton::new(Color::BLACK), ChildOf(parent)))
}

fn combo(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let source = strings(world, items);
    spawning((Combo, chooses_one(source), ChildOf(parent)))
}

fn confirm_dialog(_: &mut World, parent: Entity, _: usize) -> Spawn {
    let dialog = ConfirmDialog::new("Delete?", "It is gone.", "Delete", "Keep");
    spawning((dialog, ModalState::Closed, ChildOf(parent)))
}

fn context_menu(world: &mut World, parent: Entity, _: usize) -> Spawn {
    let area = world.spawn((Node::default(), ChildOf(parent))).id();
    let popover = world
        .spawn((Popover::new(area), PopoverState::Closed, ChildOf(parent)))
        .id();
    let menu = world.spawn((Menu, ChildOf(popover))).id();
    Box::new(move |world| {
        world.entity_mut(area).insert(ContextMenu::new(menu));
    })
}

fn divider(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Divider, ChildOf(parent)))
}

fn filter_chips(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let source = source(world, items, |index| Item {
        data: Chip::new(format!("Chip {index}")),
    });
    spawning((FilterChips, chooses_one(source), ChildOf(parent)))
}

fn filter_combo(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let source = strings(world, items);
    spawning((FilterCombo::default(), chooses_one(source), ChildOf(parent)))
}

fn float(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Node::default(), Float, ChildOf(parent)))
}

fn ellipsis_label(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((
        EllipsisLabel::new(Label::regular("Trains")),
        ChildOf(parent),
    ))
}

fn gallery(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let source = source(world, items, |index| Item {
        data: GalleryCard::new(Handle::default(), format!("Card {index}"), "Group"),
    });
    spawning((Gallery, chooses_one(source), ChildOf(parent)))
}

fn icon(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Icon::bundle(Handle::default(), 16.0), ChildOf(parent)))
}

fn icon_button(_: &mut World, parent: Entity, _: usize) -> Spawn {
    let button = IconButton::new(Handle::default(), "Close", IconButtonSize::default());
    spawning((button, ChildOf(parent)))
}

fn kbd(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Kbd::new("F2"), ChildOf(parent)))
}

fn label(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Label::regular("Trains"), ChildOf(parent)))
}

fn light_dark_toggle(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((LightDarkToggle, ChildOf(parent)))
}

fn line_badge(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((LineBadge::new("M1", Color::BLACK), ChildOf(parent)))
}

fn link(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Link::new("More"), ChildOf(parent)))
}

fn list(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let source = strings(world, items);
    spawning((List, chooses_one(source), ChildOf(parent)))
}

fn menu(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let anchor = world.spawn((Node::default(), ChildOf(parent))).id();
    let popover = world
        .spawn((Popover::new(anchor), PopoverState::Closed, ChildOf(parent)))
        .id();
    let source = source(world, items, |index| Item {
        data: MenuEntry::new(format!("Entry {index}")),
    });
    let selection = Selection::builder()
        .zero_or_one()
        .build_with_items_ref(source);
    spawning((Menu, selection, ChildOf(popover)))
}

fn modal(_: &mut World, parent: Entity, _: usize) -> Spawn {
    let modal = Modal::new(Panel::new("Edit"));
    spawning((modal, ModalState::Closed, ChildOf(parent)))
}

fn numeric_stepper(_: &mut World, parent: Entity, _: usize) -> Spawn {
    let value = Value::new_u32(1, 0, 10, 1).unwrap();
    spawning((NumericStepper::default(), value, ChildOf(parent)))
}

fn panel(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Panel::new("Trains"), ChildOf(parent)))
}

fn pill(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Pill::new("New"), ChildOf(parent)))
}

fn popover(world: &mut World, parent: Entity, _: usize) -> Spawn {
    let anchor = world.spawn((Node::default(), ChildOf(parent))).id();
    spawning((Popover::new(anchor), PopoverState::Closed, ChildOf(parent)))
}

fn progress_bar(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((ProgressBar::new("Loading"), ChildOf(parent)))
}

fn push_button(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((PushButton::from_label("Go"), ChildOf(parent)))
}

fn reveal(_: &mut World, parent: Entity, _: usize) -> Spawn {
    Box::new(move |world| {
        let group = world
            .spawn((Node::default(), RevealGroup, ChildOf(parent)))
            .id();
        world.spawn((Node::default(), RevealControl, ChildOf(group)));
    })
}

fn scroll_area(_: &mut World, parent: Entity, _: usize) -> Spawn {
    let area = ScrollArea::bundle(|_: &mut ChildSpawner| {}, true, true);
    spawning((area, ChildOf(parent)))
}

fn segmented_control(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let source = strings(world, items);
    spawning((SegmentedControl, chooses_one(source), ChildOf(parent)))
}

fn setting_row(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((SettingRow::new("Sound", "Play sounds."), ChildOf(parent)))
}

fn setting_rows(_: &mut World, parent: Entity, items: usize) -> Spawn {
    Box::new(move |world| {
        let rows = world.spawn((SettingRows, ChildOf(parent))).id();
        for _ in 0..items {
            world.spawn((SettingRow::new("Sound", "Play sounds."), ChildOf(rows)));
        }
    })
}

fn slider(_: &mut World, parent: Entity, _: usize) -> Spawn {
    let slider = Slider::new(0.0, 0.0, 1.0).unwrap();
    spawning((slider, ChildOf(parent)))
}

fn spinner(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Spinner::new("Loading"), ChildOf(parent)))
}

/// One child is built, that of the selected item, by a creator that spawns a single entity.
fn stack(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let creators = [
        world.register_system(spawn_panel_a),
        world.register_system(spawn_panel_b),
    ];
    let source = source(world, items, |index| {
        (
            Item::new(format!("Panel {index}")),
            StackItem::new(creators[index % creators.len()]),
        )
    });
    let selection_ref = world.spawn(chooses_one(source)).id();
    spawning((Node::default(), Stack { selection_ref }, ChildOf(parent)))
}

fn switch(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Switch::new("Signals"), ChildOf(parent)))
}

fn tab_bar(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let source = strings(world, items);
    spawning((TabBar, chooses_one(source), ChildOf(parent)))
}

fn text_field(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((TextField::new("Name"), ChildOf(parent)))
}

fn theme_editor(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((ThemeEditor, ChildOf(parent)))
}

fn toast(_: &mut World, parent: Entity, _: usize) -> Spawn {
    spawning((Toast::new("Saved"), ChildOf(parent)))
}

fn toolbar(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let source = source(world, items, |index| Item {
        data: Tool::new(Handle::default(), format!("Tool {index}")),
    });
    let bar = Toolbar::new(ToolbarStyle::Filled);
    spawning((bar, chooses_one(source), ChildOf(parent)))
}

fn tooltip(world: &mut World, parent: Entity, _: usize) -> Spawn {
    let node = world.spawn((Node::default(), ChildOf(parent))).id();
    Box::new(move |world| {
        world.entity_mut(node).insert(Tooltip::new("A tip"));
    })
}

fn virtual_list(world: &mut World, parent: Entity, items: usize) -> Spawn {
    let source = strings(world, items);
    let list = VirtualList::new(RowHeight::new(28.0).unwrap());
    spawning((list, chooses_one(source), ChildOf(parent)))
}

/// The entities that `row`'s widget adds with `items` items.
fn count(row: &Row, items: usize) -> usize {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let mut added = 0;
    // The first round spawns what an app has once, such as observers and cached systems.
    for _ in 0..2 {
        let parent = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
        let spawn = (row.prepare)(app.world_mut(), parent, items);
        settle_frames(&mut app);
        let before = app.world().entities().count_spawned();
        spawn(app.world_mut());
        settle_frames(&mut app);
        added = app.world().entities().count_spawned() - before;
    }
    added as usize
}

fn mismatch(name: &str, field: &str, expected: usize, actual: usize) -> String {
    let direction = if actual > expected { "more" } else { "fewer" };
    format!(
        "`{name}` adds {direction} entities than the table says: change `{field}` of its row in \
         `TABLE` of tests/headless/entity_counts.rs from {expected} to {actual}, and give the \
         reason in the pull request"
    )
}

/// What to report if `total` entities with `items` items and `doubled` with twice as many do not
/// make `per_item` for each item.
fn per_item_mismatch(
    name: &str,
    items: usize,
    per_item: usize,
    total: usize,
    doubled: usize,
) -> Option<String> {
    match doubled.checked_sub(total) {
        Some(added) if added % items == 0 => {
            let actual = added / items;
            (actual != per_item).then(|| mismatch(name, "per_item", per_item, actual))
        }
        _ => Some(format!(
            "`{name}` adds {total} entities with {items} items and {doubled} with {}, which no \
             `per_item` describes: change `items` or `per_item` (now {items} and {per_item}) of \
             its row in `TABLE` of tests/headless/entity_counts.rs, and give the reason in the \
             pull request",
            items * 2
        )),
    }
}

#[test]
fn each_widget_adds_as_many_entities_as_the_table_says() {
    let mut mismatches = Vec::new();
    for row in TABLE {
        let total = count(row, row.items.map_or(0, |(items, _)| items));
        if total != row.total {
            mismatches.push(mismatch(row.name, "total", row.total, total));
        }
        if let Some((items, per_item)) = row.items {
            let doubled = count(row, items * 2);
            mismatches.extend(per_item_mismatch(row.name, items, per_item, total, doubled));
        }
    }
    assert!(mismatches.is_empty(), "\n{}", mismatches.join("\n"));
}

#[test]
fn a_per_item_count_that_the_table_cannot_say_is_reported() {
    assert_eq!(per_item_mismatch("List", 3, 2, 8, 14), None);
    for (per_item, doubled) in [(2, 15), (0, 7)] {
        let message = per_item_mismatch("List", 3, per_item, 8, doubled).unwrap();
        assert!(message.contains("`per_item`"), "{message}");
        assert!(message.contains("pull request"), "{message}");
    }
}

#[test]
fn every_widget_module_has_a_row_in_the_entity_table() {
    let missing: Vec<&str> = include_str!("../../src/lib.rs")
        .lines()
        .filter_map(|line| line.strip_prefix("pub mod ")?.strip_suffix(';'))
        .filter(|module| !NOT_WIDGETS.contains(module))
        .filter(|module| TABLE.iter().all(|row| row.module != *module))
        .collect();
    assert!(
        missing.is_empty(),
        "add a row for each of {missing:?} to `TABLE` in tests/headless/entity_counts.rs"
    );
}
