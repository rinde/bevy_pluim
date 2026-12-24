//! `InteractionDisabled` on a composite widget.

use crate::helpers::{
    click, click_with, headless_app, headless_app_with, item_entities_of, press, press_key_on,
    press_with, select_by_text, selected_items, settle_frames, spawn_tab_bar, tabs_of,
};
use bevy::input_focus::pointer_focus::PointerFocusPlugin;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed, Selected};
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::color_palette::ColorPalette;
use bevy_pluim::color_palette_combo::ColorPaletteCombo;
use bevy_pluim::combo::Combo;
use bevy_pluim::filter_chips::{Chip, ChipView, FilterChips};
use bevy_pluim::filter_combo::FilterCombo;
use bevy_pluim::float::Float;
use bevy_pluim::gallery::{Gallery, GalleryActivated, GalleryActs, GalleryCard, GalleryCardView};
use bevy_pluim::light_dark_toggle::{LightDarkOption, LightDarkToggle, ThemePreference};
use bevy_pluim::link::Link;
use bevy_pluim::list::{ItemView, List};
use bevy_pluim::numeric_stepper::{NumericStepper, Value};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::segmented_control::{Segment, SegmentedControl};
use bevy_pluim::select::{Item, ItemOf, Selection};
use bevy_pluim::slider::Slider;
use bevy_pluim::tab_bar::{TabBar, TabBarTab};
use bevy_pluim::text_field::TextField;
use bevy_pluim::toolbar::{Tool, Toolbar, ToolbarButton, ToolbarStyle};
use bevy_pluim::virtual_list::{RowHeight, VirtualList};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Kind {
    Segmented,
    Chips,
    Toolbar,
    Gallery,
    Toggle,
    Tabs,
}

struct Screen {
    app: App,
    kind: Kind,
    before: Entity,
    widget: Entity,
    after: Entity,
}

fn selection<T: Send + Sync + 'static>(data: [T; 3]) -> impl Bundle {
    Selection::builder()
        .one()
        .build_with_items(data.map(|data| Item { data }))
}

fn card(label: &str) -> GalleryCard {
    GalleryCard::new(Handle::default(), label, "Cars")
}

/// A widget between two buttons, spawned disabled when `disabled`.
fn screen(kind: Kind, disabled: bool) -> Screen {
    let mut app = headless_app();
    let world = app.world_mut();
    world.spawn((Window::default(), PrimaryWindow));
    let root = world.spawn(Node::default()).id();
    let before = world
        .spawn((PushButton::from_label("Before"), ChildOf(root)))
        .id();
    let mut spawned = world.spawn_empty();
    if disabled {
        spawned.insert(InteractionDisabled);
    }
    let names = || ["a", "b", "c"].map(String::from);
    match kind {
        Kind::Segmented => spawned.insert((SegmentedControl, selection(names()))),
        Kind::Chips => spawned.insert((FilterChips, selection(["a", "b", "c"].map(Chip::new)))),
        Kind::Toolbar => spawned.insert((
            Toolbar::new(ToolbarStyle::Filled),
            selection(["a", "b", "c"].map(|label| Tool::new(Handle::default(), label))),
        )),
        Kind::Gallery => spawned.insert((Gallery, selection(["a", "b", "c"].map(card)))),
        Kind::Toggle => spawned.insert(LightDarkToggle),
        Kind::Tabs => spawned.insert((TabBar, selection(names()))),
    };
    let widget = spawned.insert(ChildOf(root)).id();
    let after = world
        .spawn((PushButton::from_label("After"), ChildOf(root)))
        .id();
    settle_frames(&mut app);
    Screen {
        app,
        kind,
        before,
        widget,
        after,
    }
}

impl Screen {
    fn entries(&mut self) -> Vec<Entity> {
        let kind = self.kind;
        let widget = self.widget;
        let world = self.app.world_mut();
        let mut children = world.query::<&Children>();
        let mut found = Vec::new();
        for entity in children.query(world).iter_descendants_depth_first(widget) {
            let entry = world.entity(entity);
            let is_entry = match kind {
                Kind::Segmented => entry.contains::<Segment>(),
                Kind::Chips => entry.contains::<ChipView>(),
                Kind::Toolbar => entry.contains::<ToolbarButton>(),
                Kind::Gallery => entry.contains::<GalleryCardView>(),
                Kind::Toggle => entry.contains::<LightDarkOption>(),
                Kind::Tabs => entry.contains::<TabBarTab>(),
            };
            if is_entry {
                found.push(entity);
            }
        }
        found
    }

    fn picked(&self) -> String {
        if self.kind == Kind::Toggle {
            let preference = self.app.world().get_resource::<ThemePreference>();
            format!("{preference:?}")
        } else {
            format!("{:?}", selected_items(&self.app, self.widget))
        }
    }

    fn disable(&mut self) {
        self.app
            .world_mut()
            .entity_mut(self.widget)
            .insert(InteractionDisabled);
        settle_frames(&mut self.app);
    }

    fn enable(&mut self) {
        self.app
            .world_mut()
            .entity_mut(self.widget)
            .remove::<InteractionDisabled>();
        settle_frames(&mut self.app);
    }

    fn tab_stops(&mut self) -> usize {
        self.entries()
            .into_iter()
            .filter(|entry| {
                self.app
                    .world()
                    .get::<TabIndex>(*entry)
                    .is_some_and(|index| index.0 >= 0)
            })
            .count()
    }

    fn focus(&self) -> Option<Entity> {
        self.app.world().get_resource::<InputFocus>().unwrap().get()
    }

    fn focus_on(&mut self, entity: Entity) {
        self.app
            .world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(entity, FocusCause::Navigated);
        settle_frames(&mut self.app);
    }

    fn disabled(&self, entity: Entity) -> bool {
        self.app
            .world()
            .entity(entity)
            .contains::<InteractionDisabled>()
    }

    fn tap(&mut self, entry: Entity) {
        let finger = PointerId::Touch(1);
        press_with(&mut self.app, entry, PointerButton::Primary, finger);
        click_with(&mut self.app, entry, PointerButton::Primary, finger);
        settle_frames(&mut self.app);
    }

    fn assert_inert(&mut self) {
        let picked = self.picked();
        for entry in self.entries() {
            click(&mut self.app, entry);
            settle_frames(&mut self.app);
            self.tap(entry);
            assert_eq!(self.picked(), picked, "a pointer picked on {:?}", self.kind);
            for key in [
                KeyCode::Space,
                KeyCode::Enter,
                KeyCode::ArrowRight,
                KeyCode::ArrowLeft,
                KeyCode::ArrowDown,
                KeyCode::ArrowUp,
                KeyCode::Home,
                KeyCode::End,
            ] {
                self.focus_on(entry);
                press_key_on(&mut self.app, key);
                assert_eq!(self.picked(), picked, "{key:?} picked on {:?}", self.kind);
            }
        }
        assert_eq!(self.tab_stops(), 0);
        self.focus_on(self.before);
        press_key_on(&mut self.app, KeyCode::Tab);
        assert_eq!(self.focus(), Some(self.after), "Tab passes {:?}", self.kind);
    }

    /// Picks another entry than the first by click and by keyboard.
    fn assert_works(&mut self) {
        let entries = self.entries();
        let (first, last) = (entries[0], *entries.last().unwrap());
        click(&mut self.app, first);
        settle_frames(&mut self.app);
        let picked = self.picked();
        click(&mut self.app, last);
        settle_frames(&mut self.app);
        assert_ne!(self.picked(), picked, "a click picks on {:?}", self.kind);
        assert_eq!(self.tab_stops(), 1);
        let picked = self.picked();
        self.focus_on(first);
        press_key_on(&mut self.app, KeyCode::Space);
        settle_frames(&mut self.app);
        assert_ne!(self.picked(), picked, "Space picks on {:?}", self.kind);
    }
}

fn check(kind: Kind) {
    let mut screen = screen(kind, false);
    screen.assert_works();
    let entries = screen.entries();
    screen.focus_on(entries[0]);

    screen.disable();
    assert_ne!(screen.focus(), Some(entries[0]));
    screen.assert_inert();

    screen.enable();
    assert!(entries.iter().all(|entry| !screen.disabled(*entry)));
    screen.assert_works();
}

fn check_spawned_disabled(kind: Kind) {
    let mut screen = screen(kind, true);
    screen.assert_inert();
    screen.enable();
    screen.assert_works();
}

#[test]
fn a_disabled_segmented_control_ignores_pointer_and_keyboard_until_enabled() {
    check(Kind::Segmented);
    check_spawned_disabled(Kind::Segmented);
}

#[test]
fn disabled_filter_chips_ignore_pointer_and_keyboard_until_enabled() {
    check(Kind::Chips);
    check_spawned_disabled(Kind::Chips);
}

#[test]
fn a_disabled_toolbar_ignores_pointer_and_keyboard_until_enabled() {
    check(Kind::Toolbar);
    check_spawned_disabled(Kind::Toolbar);
}

#[test]
fn a_disabled_gallery_ignores_pointer_and_keyboard_until_enabled() {
    check(Kind::Gallery);
    check_spawned_disabled(Kind::Gallery);
}

#[test]
fn a_disabled_light_dark_toggle_ignores_pointer_and_keyboard_until_enabled() {
    check(Kind::Toggle);
    check_spawned_disabled(Kind::Toggle);
}

#[test]
fn a_disabled_tab_bar_ignores_pointer_and_keyboard_and_has_no_tab_stop_until_enabled() {
    check(Kind::Tabs);
    check_spawned_disabled(Kind::Tabs);
}

#[test]
fn a_disabled_tab_bar_still_shows_its_selected_tab() {
    let mut screen = screen(Kind::Tabs, false);
    screen.disable();
    let entries = screen.entries();
    assert!(screen.app.world().entity(entries[0]).contains::<Selected>());
}

#[test]
fn an_entry_the_app_disabled_stays_disabled_as_its_widget_is_disabled_and_enabled() {
    for kind in [
        Kind::Segmented,
        Kind::Chips,
        Kind::Toolbar,
        Kind::Gallery,
        Kind::Toggle,
        Kind::Tabs,
    ] {
        let mut screen = screen(kind, false);
        let entries = screen.entries();
        let (before, during, lifted) = (entries[0], entries[1], entries[2]);
        screen
            .app
            .world_mut()
            .entity_mut(before)
            .insert(InteractionDisabled);
        screen
            .app
            .world_mut()
            .entity_mut(lifted)
            .insert(InteractionDisabled);
        screen.disable();
        screen
            .app
            .world_mut()
            .entity_mut(during)
            .insert(InteractionDisabled);
        screen
            .app
            .world_mut()
            .entity_mut(lifted)
            .remove::<InteractionDisabled>();
        settle_frames(&mut screen.app);
        // A tab bar passes nothing on to its tabs.
        assert_eq!(screen.disabled(lifted), kind != Kind::Tabs, "{kind:?}");
        assert_eq!(screen.tab_stops(), 0, "{kind:?}");

        screen.enable();
        assert!(screen.disabled(before), "{kind:?}");
        assert!(screen.disabled(during), "{kind:?}");
        assert!(!screen.disabled(lifted), "{kind:?}");
        assert_eq!(screen.tab_stops(), 1, "{kind:?}");
    }
}

#[test]
fn an_entry_added_to_a_disabled_widget_cannot_be_used() {
    for kind in [
        Kind::Segmented,
        Kind::Chips,
        Kind::Toolbar,
        Kind::Gallery,
        Kind::Tabs,
    ] {
        let mut screen = screen(kind, true);
        let owner = screen.widget;
        let name = String::from("d");
        let world = screen.app.world_mut();
        match kind {
            Kind::Chips => world.spawn((
                Item {
                    data: Chip::new(name),
                },
                ItemOf(owner),
            )),
            Kind::Toolbar => world.spawn((
                Item {
                    data: Tool::new(Handle::default(), name),
                },
                ItemOf(owner),
            )),
            Kind::Gallery => world.spawn((Item { data: card("d") }, ItemOf(owner))),
            _ => world.spawn((Item { data: name }, ItemOf(owner))),
        };
        settle_frames(&mut screen.app);
        assert_eq!(item_entities_of(&screen.app, owner).len(), 4);
        let entries = screen.entries();
        assert_eq!(entries.len(), 4, "{kind:?}");
        assert_eq!(screen.disabled(entries[3]), kind != Kind::Tabs, "{kind:?}");
        screen.assert_inert();
        screen.enable();
        assert!(!screen.disabled(entries[3]), "{kind:?}");
    }
}

#[test]
fn an_arrow_key_that_arrives_as_the_widget_is_disabled_picks_nothing() {
    for kind in [Kind::Segmented, Kind::Chips, Kind::Gallery] {
        let mut screen = screen(kind, false);
        let entry = screen.entries()[0];
        screen.focus_on(entry);
        let picked = screen.picked();
        // No frame in between: the focus is still on the entry when the key arrives.
        screen
            .app
            .world_mut()
            .entity_mut(screen.widget)
            .insert(InteractionDisabled);
        press_key_on(&mut screen.app, KeyCode::ArrowRight);
        assert_eq!(screen.picked(), picked, "{kind:?}");
    }
}

#[derive(Resource, Default)]
struct Activated(u32);

#[test]
fn a_disabled_gallery_that_acts_does_not_report_an_activation() {
    let mut screen = screen(Kind::Gallery, false);
    screen.app.init_resource::<Activated>();
    screen
        .app
        .add_observer(|_: On<GalleryActivated>, mut activated: ResMut<Activated>| activated.0 += 1);
    screen
        .app
        .world_mut()
        .entity_mut(screen.widget)
        .insert(GalleryActs);
    screen.disable();
    screen.assert_inert();
    assert_eq!(screen.app.world().get_resource::<Activated>().unwrap().0, 0);
}

#[test]
fn an_entry_held_down_as_its_widget_is_disabled_is_not_left_pressed() {
    let mut screen = screen(Kind::Segmented, false);
    let entry = screen.entries()[1];
    press(&mut screen.app, entry);
    assert!(screen.app.world().entity(entry).contains::<Pressed>());
    screen.disable();
    assert!(!screen.app.world().entity(entry).contains::<Pressed>());
}

#[derive(Debug, Copy, Clone)]
enum Control {
    Button,
    Link,
    Slider,
    TextField,
    Stepper,
    List,
    PaletteRows,
    VirtualList,
    Combo,
    FilterCombo,
    PaletteCombo,
    Toolbar,
    Tabs,
}

impl Control {
    // `Checkbox` and `Switch` need a real press, see `checkbox.rs`.
    const ALL: [Self; 13] = [
        Self::Button,
        Self::Link,
        Self::Slider,
        Self::TextField,
        Self::Stepper,
        Self::List,
        Self::PaletteRows,
        Self::VirtualList,
        Self::Combo,
        Self::FilterCombo,
        Self::PaletteCombo,
        Self::Toolbar,
        Self::Tabs,
    ];

    fn spawn(self, world: &mut World) -> Entity {
        let items = || selection(["a", "b", "c"].map(String::from));
        match self {
            Self::Button => world.spawn(PushButton::from_label("a")),
            Self::Link => world.spawn(Link::new("a")),
            Self::Slider => world.spawn(Slider::new(0.0, 0.0, 1.0).unwrap()),
            Self::TextField => world.spawn(TextField::new("a")),
            Self::Stepper => world.spawn((
                NumericStepper::default(),
                Value::new_f32(0.0, 0.0, 9.0, 1.0).unwrap(),
            )),
            Self::List => world.spawn((List, items())),
            Self::PaletteRows => world.spawn((
                ColorPalette,
                selection([Color::BLACK, Color::WHITE, Color::NONE]),
            )),
            Self::VirtualList => {
                world.spawn((VirtualList::new(RowHeight::new(30.0).unwrap()), items()))
            }
            Self::Combo => world.spawn((Combo, items())),
            Self::FilterCombo => world.spawn((FilterCombo::default(), items())),
            Self::PaletteCombo => world.spawn((
                ColorPaletteCombo,
                selection([Color::BLACK, Color::WHITE, Color::NONE]),
            )),
            Self::Toolbar => world.spawn((
                Toolbar::new(ToolbarStyle::Filled),
                selection(["a", "b", "c"].map(|label| Tool::new(Handle::default(), label))),
            )),
            Self::Tabs => world.spawn((TabBar, items())),
        }
        .id()
    }
}

fn focus_of(app: &App) -> Option<Entity> {
    app.world().get_resource::<InputFocus>().unwrap().get()
}

/// `widget` and what is under it, less its closed popup, which no pointer reaches.
fn parts_of(app: &App, widget: Entity) -> Vec<Entity> {
    let mut parts = vec![widget];
    let mut next = 0;
    while let Some(&part) = parts.get(next) {
        if let Some(children) = app.world().get::<Children>(part) {
            parts.extend(
                children
                    .iter()
                    .filter(|child| app.world().get::<Float>(*child).is_none()),
            );
        }
        next += 1;
    }
    parts
}

#[test]
fn a_press_on_any_part_of_a_disabled_widget_leaves_the_focus_where_it_was() {
    for control in Control::ALL {
        let mut app = headless_app_with(|app| {
            app.add_plugins(PointerFocusPlugin);
        });
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let widget = control.spawn(app.world_mut());
        settle_frames(&mut app);
        app.world_mut()
            .entity_mut(widget)
            .insert(InteractionDisabled);
        settle_frames(&mut app);
        let elsewhere = app.world_mut().spawn(Node::default()).id();

        for part in parts_of(&app, widget) {
            app.world_mut()
                .get_resource_mut::<InputFocus>()
                .unwrap()
                .set(elsewhere, FocusCause::Navigated);
            press(&mut app, part);
            settle_frames(&mut app);
            let name = app.world().get::<Name>(part).cloned();
            assert_eq!(focus_of(&app), Some(elsewhere), "{control:?}, {name:?}");
        }
    }
}

#[test]
fn a_button_enabled_again_takes_the_focus_on_a_press() {
    let mut app = headless_app_with(|app| {
        app.add_plugins(PointerFocusPlugin);
    });
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("a"), InteractionDisabled))
        .id();
    settle_frames(&mut app);
    assert_eq!(app.world().get::<TabIndex>(button), None);

    app.world_mut()
        .entity_mut(button)
        .remove::<InteractionDisabled>();
    settle_frames(&mut app);
    assert_eq!(app.world().get::<TabIndex>(button), Some(&TabIndex(0)));
    press(&mut app, button);
    settle_frames(&mut app);
    assert_eq!(focus_of(&app), Some(button));
}

#[test]
fn a_press_on_a_disabled_row_leaves_the_focus_where_it_was() {
    for control in [Control::List, Control::PaletteRows] {
        let mut app = headless_app_with(|app| {
            app.add_plugins(PointerFocusPlugin);
        });
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let widget = control.spawn(app.world_mut());
        settle_frames(&mut app);
        let row = parts_of(&app, widget)
            .into_iter()
            .find(|part| app.world().get::<ItemView>(*part).is_some())
            .unwrap();
        app.world_mut().entity_mut(row).insert(InteractionDisabled);
        let elsewhere = app.world_mut().spawn(Node::default()).id();
        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(elsewhere, FocusCause::Navigated);
        settle_frames(&mut app);

        for part in parts_of(&app, row) {
            press(&mut app, part);
            settle_frames(&mut app);
            assert_eq!(focus_of(&app), Some(elsewhere), "{control:?}");
        }
    }
}

fn tab_screen() -> (App, Entity, Vec<Entity>, Entity) {
    let mut app = headless_app_with(|app| {
        app.add_plugins(PointerFocusPlugin);
    });
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let bar = spawn_tab_bar(&mut app, selection(["a", "b", "c"].map(String::from)));
    let tabs = tabs_of(&app, bar);
    let elsewhere = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(elsewhere, FocusCause::Navigated);
    settle_frames(&mut app);
    (app, bar, tabs, elsewhere)
}

#[test]
fn a_press_on_a_disabled_tab_leaves_the_focus_where_it_was() {
    let (mut app, _, tabs, elsewhere) = tab_screen();
    app.world_mut()
        .entity_mut(tabs[1])
        .insert(InteractionDisabled);
    settle_frames(&mut app);

    press(&mut app, tabs[1]);
    settle_frames(&mut app);
    assert_eq!(focus_of(&app), Some(elsewhere));

    app.world_mut()
        .entity_mut(tabs[1])
        .remove::<InteractionDisabled>();
    settle_frames(&mut app);
    press(&mut app, tabs[1]);
    settle_frames(&mut app);
    assert_eq!(focus_of(&app), Some(tabs[1]));
}

#[test]
fn a_tab_bar_enabled_again_keeps_its_disabled_tab_disabled() {
    let (mut app, bar, tabs, elsewhere) = tab_screen();
    app.world_mut()
        .entity_mut(tabs[1])
        .insert(InteractionDisabled);
    app.world_mut().entity_mut(bar).insert(InteractionDisabled);
    settle_frames(&mut app);
    app.world_mut()
        .entity_mut(tabs[1])
        .remove::<InteractionDisabled>();
    settle_frames(&mut app);
    assert_eq!(app.world().get::<TabIndex>(tabs[1]), None);
    app.world_mut()
        .entity_mut(tabs[1])
        .insert(InteractionDisabled);
    app.world_mut()
        .entity_mut(bar)
        .remove::<InteractionDisabled>();
    settle_frames(&mut app);

    press(&mut app, tabs[1]);
    settle_frames(&mut app);
    assert_eq!(focus_of(&app), Some(elsewhere));
    press(&mut app, tabs[2]);
    settle_frames(&mut app);
    assert_eq!(focus_of(&app), Some(tabs[2]));
}

#[test]
fn a_disabled_tab_bar_marks_the_tab_of_its_selection() {
    let mut app = headless_app();
    let bar = app
        .world_mut()
        .spawn((
            TabBar,
            InteractionDisabled,
            selection(["a", "b", "c"].map(String::from)),
        ))
        .id();
    settle_frames(&mut app);
    let tabs = tabs_of(&app, bar);
    let marked = |app: &App| {
        tabs.iter()
            .map(|tab| app.world().get::<Selected>(*tab).is_some())
            .collect::<Vec<_>>()
    };
    assert_eq!(marked(&app), [true, false, false]);

    select_by_text(&mut app, bar, "b");
    settle_frames(&mut app);
    assert_eq!(marked(&app), [false, true, false]);
}
