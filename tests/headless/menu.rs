//! `menu` tests.

use crate::helpers::{
    accessibility_changed_at, activate, background, headless_app, headless_app_with, label, press,
    settle, toggle_theme,
};
use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::pointer_focus::PointerFocusPlugin;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::menu::{Menu, MenuActivated, MenuEntry, MenuEntryView};
use bevy_pluim::popover::{Popover, PopoverClosed, PopoverState};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::select::{Item, Selection, SelectionValue};
use bevy_pluim::theme::Theme;

/// What the menu and its popover reported, in order.
#[derive(Resource, Default)]
struct Events(Vec<String>);

struct Screen {
    app: App,
    popover: Entity,
    menu: Entity,
}

fn entries() -> [Item<MenuEntry>; 4] {
    [
        MenuEntry::new("Rename").with_shortcut("F2"),
        MenuEntry::new("Duplicate"),
        MenuEntry::new("Archive").disabled(),
        MenuEntry::new("Delete").in_group(1),
    ]
    .map(|data| Item { data })
}

fn screen() -> Screen {
    screen_in(headless_app())
}

fn screen_in(mut app: App) -> Screen {
    app.init_resource::<Events>();
    let root = app.world_mut().spawn(Node::default()).id();
    let anchor = app
        .world_mut()
        .spawn((PushButton::from_label("More"), ChildOf(root)))
        .id();
    let popover = app
        .world_mut()
        .spawn((
            Popover::new(anchor).with_name("Line 1"),
            PopoverState::Closed,
            ChildOf(root),
        ))
        .observe(|_: On<PopoverClosed>, mut events: ResMut<Events>| events.0.push("closed".into()))
        .id();
    let menu = app
        .world_mut()
        .spawn((
            Menu,
            Selection::builder()
                .zero_or_one()
                .build_with_items(entries()),
            ChildOf(popover),
        ))
        .observe(
            |chosen: On<MenuActivated>,
             items: Query<&Item<MenuEntry>>,
             mut events: ResMut<Events>| {
                events.0.push(
                    items
                        .get(chosen.item)
                        .map_or_else(|_| String::new(), |item| item.data.label.clone()),
                );
            },
        )
        .id();
    settle(&mut app);
    Screen { app, popover, menu }
}

fn views(app: &App, menu: Entity) -> Vec<Entity> {
    app.world()
        .get::<Children>(menu)
        .unwrap()
        .iter()
        .filter(|&child| app.world().get::<MenuEntryView>(child).is_some())
        .collect()
}

fn node(app: &App, entity: Entity) -> &AccessibilityNode {
    app.world().get::<AccessibilityNode>(entity).unwrap()
}

fn disabled(app: &App, entity: Entity) -> bool {
    app.world().get::<InteractionDisabled>(entity).is_some()
}

fn open(app: &mut App, popover: Entity) {
    app.world_mut()
        .entity_mut(popover)
        .insert(PopoverState::Open);
    settle(app);
}

fn events(app: &App) -> Vec<String> {
    app.world().get_resource::<Events>().unwrap().0.clone()
}

fn set_entry(app: &mut App, menu: Entity, index: usize, edit: impl FnOnce(&mut MenuEntry)) {
    let view = views(app, menu)[index];
    let item = app.world().get::<MenuEntryView>(view).unwrap().item();
    edit(
        &mut app
            .world_mut()
            .get_mut::<Item<MenuEntry>>(item)
            .unwrap()
            .data,
    );
    settle(app);
}

#[test]
fn a_menu_and_its_entries_have_their_roles_names_shortcuts_and_disabled_state() {
    let Screen { app, menu, .. } = screen();
    assert_eq!(node(&app, menu).role(), Role::Menu);
    assert_eq!(label(&app, menu), Some("Line 1"));
    let views = views(&app, menu);
    let names: Vec<_> = views.iter().map(|&view| label(&app, view)).collect();
    assert_eq!(
        names,
        ["Rename", "Duplicate", "Archive", "Delete"].map(Some)
    );
    assert!(
        views
            .iter()
            .all(|&v| node(&app, v).role() == Role::MenuItem)
    );
    assert_eq!(node(&app, views[0]).keyboard_shortcut(), Some("F2"));
    assert_eq!(node(&app, views[1]).keyboard_shortcut(), None);
    let off: Vec<_> = views.iter().map(|&v| node(&app, v).is_disabled()).collect();
    assert_eq!(off, [false, false, true, false]);
}

#[test]
fn an_idle_menu_writes_no_accessibility_node() {
    let Screen { mut app, menu, .. } = screen();
    let mut nodes = views(&app, menu);
    nodes.push(menu);
    let ticks = |app: &App| {
        nodes
            .iter()
            .map(|&n| accessibility_changed_at(app, n))
            .collect::<Vec<_>>()
    };
    let before = ticks(&app);
    settle(&mut app);
    assert_eq!(ticks(&app), before);
}

#[test]
fn a_menu_has_a_divider_before_each_new_group() {
    let Screen { app, menu, .. } = screen();
    let children: Vec<bool> = app
        .world()
        .get::<Children>(menu)
        .unwrap()
        .iter()
        .map(|child| app.world().get::<MenuEntryView>(child).is_some())
        .collect();
    assert_eq!(children, [true, true, true, false, true]);
}

#[test]
fn choosing_an_entry_closes_the_popover_then_reports_it_and_selects_nothing() {
    let Screen {
        mut app,
        popover,
        menu,
    } = screen();
    open(&mut app, popover);
    let delete = views(&app, menu)[3];

    activate(&mut app, delete);

    assert_eq!(
        app.world().get::<PopoverState>(popover),
        Some(&PopoverState::Closed)
    );
    assert_eq!(events(&app), ["Delete", "closed"]);
    assert_eq!(
        app.world().get::<Selection>(menu),
        Some(&Selection::Value(SelectionValue::ZeroOrOne(None)))
    );
}

#[test]
fn a_press_on_a_disabled_entry_leaves_the_focus_where_it_was() {
    let Screen {
        mut app,
        popover,
        menu,
    } = screen_in(headless_app_with(|app| {
        app.add_plugins(PointerFocusPlugin);
    }));
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    open(&mut app, popover);
    let views = views(&app, menu);
    let focus = |app: &App| app.world().get_resource::<InputFocus>().unwrap().get();
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(views[1], FocusCause::Navigated);
    settle(&mut app);
    let label_of_archive = app.world().get::<Children>(views[2]).unwrap()[0];

    for target in [views[2], label_of_archive] {
        press(&mut app, target);
        settle(&mut app);
        assert_eq!(focus(&app), Some(views[1]));
    }

    set_entry(&mut app, menu, 1, |entry| entry.disabled = true);
    assert_eq!(
        focus(&app),
        Some(views[3]),
        "the focused entry passes it on"
    );

    set_entry(&mut app, menu, 2, |entry| entry.disabled = false);
    press(&mut app, views[2]);
    settle(&mut app);
    assert_eq!(
        focus(&app),
        Some(views[2]),
        "an enabled again entry takes it"
    );
}

#[test]
fn a_disabled_entry_cannot_be_chosen() {
    let Screen {
        mut app,
        popover,
        menu,
    } = screen();
    open(&mut app, popover);
    let archive = views(&app, menu)[2];

    activate(&mut app, archive);

    assert_eq!(
        app.world().get::<PopoverState>(popover),
        Some(&PopoverState::Open)
    );
    assert_eq!(events(&app), Vec::<String>::new());
}

#[test]
fn an_entry_follows_its_item_as_it_is_edited() {
    let Screen { mut app, menu, .. } = screen();
    set_entry(&mut app, menu, 1, |entry| {
        entry.label = "Copy".into();
        entry.disabled = true;
    });
    let view = views(&app, menu)[1];
    assert_eq!(label(&app, view), Some("Copy"));
    assert!(disabled(&app, view));
    assert!(node(&app, view).is_disabled());

    set_entry(&mut app, menu, 1, |entry| entry.disabled = false);
    assert!(!disabled(&app, view));
    assert!(!node(&app, view).is_disabled());
}

#[test]
fn a_disabled_menu_disables_every_entry_and_keeps_those_disabled_by_themselves() {
    let Screen { mut app, menu, .. } = screen();
    app.world_mut().entity_mut(menu).insert(InteractionDisabled);
    settle(&mut app);
    let off = |app: &App| {
        views(app, menu)
            .iter()
            .map(|&v| disabled(app, v))
            .collect::<Vec<_>>()
    };
    assert_eq!(off(&app), [true; 4]);
    set_entry(&mut app, menu, 1, |entry| entry.disabled = true);

    app.world_mut()
        .entity_mut(menu)
        .remove::<InteractionDisabled>();
    settle(&mut app);
    assert_eq!(off(&app), [false, true, true, false]);

    app.world_mut().entity_mut(menu).insert(InteractionDisabled);
    settle(&mut app);
    set_entry(&mut app, menu, 1, |entry| entry.disabled = false);
    assert_eq!(off(&app), [true; 4]);
}

#[test]
fn a_theme_change_recolors_the_entries() {
    let Screen { mut app, menu, .. } = screen();
    let view = views(&app, menu)[0];
    let label_entity = app
        .world()
        .get::<Children>(view)
        .unwrap()
        .iter()
        .find(|&child| {
            app.world()
                .get::<Text>(child)
                .is_some_and(|t| t.0 == "Rename")
        })
        .unwrap();
    let color = |app: &App| app.world().get::<TextColor>(label_entity).unwrap().0;
    let before = color(&app);

    toggle_theme(&mut app);
    settle(&mut app);

    let theme = app.world().get_resource::<Theme>().unwrap();
    assert_eq!(color(&app), theme.colors().text_primary);
    assert_ne!(color(&app), before);
    assert_eq!(background(&app, view), Color::NONE);
}

#[test]
fn renaming_the_popover_renames_the_menu_unless_it_has_its_own_label() {
    let Screen {
        mut app,
        popover,
        menu,
    } = screen();
    let anchor = app.world().get::<Popover>(popover).unwrap().anchor;
    app.world_mut()
        .entity_mut(popover)
        .insert(Popover::new(anchor).with_name("Line 2"));
    settle(&mut app);
    assert_eq!(label(&app, menu), Some("Line 2"));

    app.world_mut()
        .entity_mut(menu)
        .insert(AccessibleLabel::new("Actions"));
    settle(&mut app);
    assert_eq!(label(&app, menu), Some("Actions"));
}
