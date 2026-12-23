//! `InteractionDisabled` on a composite widget.

use crate::helpers::{
    click, click_with, headless_app, item_entities_of, press, press_key_on, press_with,
    selected_items, settle_frames,
};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed, Selected};
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::filter_chips::{Chip, ChipView, FilterChips};
use bevy_pluim::gallery::{Gallery, GalleryActivated, GalleryActs, GalleryCard, GalleryCardView};
use bevy_pluim::light_dark_toggle::{LightDarkOption, LightDarkToggle, ThemePreference};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::segmented_control::{Segment, SegmentedControl};
use bevy_pluim::select::{Item, ItemOf, Selection};
use bevy_pluim::tab_bar::{TabBar, TabBarTab};
use bevy_pluim::toolbar::{Tool, Toolbar, ToolbarButton, ToolbarStyle};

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
