//! How a disabled entry of a selection widget looks.

use crate::helpers::{
    click, headless_app, is_hovered, pointer_over_or_out, press, release, run_restyle_schedules,
    settle_frames, toggle_theme,
};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Selected};
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::color_palette::ColorPalette;
use bevy_pluim::filter_chips::{Chip, ChipView, FilterChips};
use bevy_pluim::gallery::{Gallery, GalleryCard, GalleryCardView, GalleryLayer};
use bevy_pluim::light_dark_toggle::{LightDarkOption, LightDarkToggle};
use bevy_pluim::list::{CornerStyle, ItemNote, ItemView, List};
use bevy_pluim::segmented_control::{ItemIcon, Segment, SegmentedControl};
use bevy_pluim::select::{Item, Selection};
use bevy_pluim::tab_bar::{TabBar, TabBarTab};
use bevy_pluim::theme::Theme;
use bevy_pluim::toolbar::{Tool, Toolbar, ToolbarButton, ToolbarStyle};
use bevy_pluim::virtual_list::{RowHeight, VirtualList, VirtualListRow};

#[derive(Debug, Copy, Clone)]
enum Kind {
    Segmented,
    Tabs,
    Toggle,
    Chips,
    Toolbar(ToolbarStyle),
    Gallery,
    List(CornerStyle),
    VirtualList,
    Palette,
}

const KINDS: [Kind; 12] = [
    Kind::Segmented,
    Kind::Tabs,
    Kind::Toggle,
    Kind::Chips,
    Kind::Toolbar(ToolbarStyle::Filled),
    Kind::Toolbar(ToolbarStyle::Underlined),
    Kind::Gallery,
    Kind::List(CornerStyle::FollowLayout),
    Kind::List(CornerStyle::Separated),
    Kind::List(CornerStyle::Tabs),
    Kind::VirtualList,
    Kind::Palette,
];

/// Every color an entry is drawn with, in the order of its nodes.
#[derive(Debug, Clone, PartialEq, Default)]
struct Look {
    texts: Vec<Color>,
    images: Vec<Color>,
    backgrounds: Vec<Color>,
    borders: Vec<BorderColor>,
}

struct Screen {
    app: App,
    kind: Kind,
    widget: Entity,
}

fn selection<T: Send + Sync + 'static>(data: [T; 3]) -> impl Bundle {
    Selection::builder()
        .one()
        .build_with_items(data.map(|data| Item { data }))
}

fn screen(kind: Kind, disabled: bool) -> Screen {
    let mut app = headless_app();
    let world = app.world_mut();
    world.spawn((Window::default(), PrimaryWindow));
    let root = world.spawn(Node::default()).id();
    let mut spawned = world.spawn_empty();
    if disabled {
        spawned.insert(InteractionDisabled);
    }
    let names = || ["a", "b", "c"].map(String::from);
    match kind {
        Kind::Segmented => spawned.insert((
            SegmentedControl,
            Selection::builder().one().build_with_items(
                ["a", "b", "c"].map(|name| (Item::new(name), ItemIcon(Handle::default()))),
            ),
        )),
        Kind::Tabs => spawned.insert((TabBar, selection(names()))),
        Kind::Toggle => spawned.insert(LightDarkToggle),
        Kind::Chips => spawned.insert((
            FilterChips,
            selection(["a", "b", "c"].map(|label| Chip::with_count(label, 2))),
        )),
        Kind::Toolbar(style) => spawned.insert((
            Toolbar::new(style),
            selection(
                ["a", "b", "c"].map(|label| Tool::new(Handle::default(), label).with_key_hint("K")),
            ),
        )),
        Kind::Gallery => spawned.insert((
            Gallery,
            selection(["a", "b", "c"].map(|label| {
                let card = GalleryCard::new(Handle::default(), label, "Cars").with_detail("12 t");
                if label == "b" {
                    card.with_layers([GalleryLayer::new(Handle::default())])
                } else {
                    card
                }
            })),
        )),
        Kind::List(corners) => spawned.insert((
            List,
            corners,
            Selection::builder().one().build_with_items(
                ["a", "b", "c"].map(|name| (Item::new(name), ItemNote::new("4 km"))),
            ),
        )),
        Kind::VirtualList => spawned.insert((
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            selection(names()),
        )),
        Kind::Palette => spawned.insert((
            ColorPalette,
            selection([
                Color::srgb(1.0, 0.0, 0.0),
                Color::srgb(0.0, 1.0, 0.0),
                Color::srgb(0.0, 0.0, 1.0),
            ]),
        )),
    };
    let widget = spawned.insert(ChildOf(root)).id();
    settle_frames(&mut app);
    Screen { app, kind, widget }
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
                Kind::Tabs => entry.contains::<TabBarTab>(),
                Kind::Toggle => entry.contains::<LightDarkOption>(),
                Kind::Chips => entry.contains::<ChipView>(),
                Kind::Toolbar(_) => entry.contains::<ToolbarButton>(),
                Kind::Gallery => entry.contains::<GalleryCardView>(),
                Kind::List(_) | Kind::Palette => entry.contains::<ItemView>(),
                Kind::VirtualList => entry
                    .get::<VirtualListRow>()
                    .is_some_and(|row| row.shown.is_some()),
            };
            if is_entry {
                found.push(entity);
            }
        }
        found
    }

    fn look(&self, entry: Entity) -> Look {
        let mut look = Look::default();
        let mut pending = vec![entry];
        while let Some(entity) = pending.pop() {
            let node = self.app.world().entity(entity);
            if node
                .get::<Node>()
                .is_some_and(|node| node.display == Display::None)
            {
                continue;
            }
            if node.contains::<Text>() {
                look.texts.push(node.get::<TextColor>().unwrap().0);
            }
            if let Some(image) = node.get::<ImageNode>() {
                look.images.push(image.color);
            }
            if let Some(background) = node.get::<BackgroundColor>() {
                look.backgrounds.push(background.0);
            }
            if let Some(border) = node.get::<BorderColor>() {
                look.borders.push(*border);
            }
            if let Some(children) = node.get::<Children>() {
                pending.extend(children.iter());
            }
        }
        look
    }

    fn looks(&mut self) -> Vec<Look> {
        self.entries()
            .into_iter()
            .map(|entry| self.look(entry))
            .collect()
    }

    fn set_disabled(&mut self, entity: Entity, disabled: bool) {
        let mut entity = self.app.world_mut().entity_mut(entity);
        if disabled {
            entity.insert(InteractionDisabled);
        } else {
            entity.remove::<InteractionDisabled>();
        }
        settle_frames(&mut self.app);
    }

    fn hover_and_press(&mut self, entry: Entity) {
        self.app.world_mut().entity_mut(entry).insert(Hovered(true));
        pointer_over_or_out(&mut self.app, entry, true);
        press(&mut self.app, entry);
        settle_frames(&mut self.app);
    }

    /// Sets the hover `hover_and_press` lost to its frames and restyles; this repaints what the
    /// press drew, so compare looks before calling it too.
    fn restyle_hovered(&mut self, entry: Entity) {
        self.app.world_mut().entity_mut(entry).insert(Hovered(true));
        // Lists and swatches watch no `Hovered`; a theme change makes them read it.
        self.app
            .world_mut()
            .get_resource_mut::<Theme>()
            .unwrap()
            .set_changed();
        run_restyle_schedules(&mut self.app);
        assert!(is_hovered(&self.app, entry), "{:?}", self.kind);
    }

    fn leave(&mut self, entry: Entity) {
        release(&mut self.app, entry);
        self.app
            .world_mut()
            .entity_mut(entry)
            .insert(Hovered(false));
        pointer_over_or_out(&mut self.app, entry, false);
        settle_frames(&mut self.app);
    }

    fn theme(&self) -> &Theme {
        self.app.world().get_resource::<Theme>().unwrap()
    }

    /// Checks that `entry` is drawn as disabled; `selected` tells whether it is the picked one.
    fn assert_disabled_look(&self, entry: Entity, selected: bool) {
        let kind = self.kind;
        let look = self.look(entry);
        let colors = self.theme().colors();
        let gray = colors.text_disabled;
        if matches!(kind, Kind::Palette) {
            // The first background is the swatch's frame, the second its color.
            let fill = look.backgrounds[1].alpha();
            assert!((fill - 0.4).abs() < 1e-6, "{fill}");
            return;
        }
        assert!(
            !look.texts.is_empty() || !look.images.is_empty(),
            "{kind:?}"
        );
        for color in &look.texts {
            // A count or key hint is a fainter shade of the same ink.
            assert_eq!(color.with_alpha(1.0), gray, "{kind:?} text");
        }
        for color in &look.images {
            // A layered picture has its own colors, so it fades.
            let faded = color.with_alpha(1.0) == Color::WHITE && color.alpha() < 0.5;
            assert!(*color == gray || faded, "{kind:?} image {color:?}");
        }
        if matches!(kind, Kind::List(_) | Kind::VirtualList) {
            let background = look.backgrounds[0];
            assert_eq!(
                background == colors.hovered_selected_item,
                selected,
                "{kind:?} {background:?}"
            );
        }
    }

    fn selected_entry(&mut self) -> usize {
        let entries = self.entries();
        entries
            .iter()
            .position(|entry| self.app.world().entity(*entry).contains::<Selected>())
            .unwrap()
    }

    /// A track marks the picked entry with the indicator behind it, any other entry by itself.
    fn assert_selection_recognizable(&mut self, selected: usize, disabled: &[Look]) {
        let kind = self.kind;
        if matches!(kind, Kind::Segmented | Kind::Tabs | Kind::Toggle) {
            assert_eq!(self.selected_entry(), selected, "{kind:?}");
            let indicator = self.theme().colors().segmented_selected;
            let widget = self.app.world().get::<Children>(self.widget).unwrap();
            assert!(
                widget
                    .iter()
                    .any(|child| self.app.world().get::<BackgroundColor>(child)
                        == Some(&BackgroundColor(indicator))),
                "{kind:?}: the indicator stays"
            );
        } else {
            assert_ne!(
                disabled[selected],
                disabled[(selected + 1) % 3],
                "{kind:?}: the selected entry stays recognizable"
            );
        }
    }

    /// Picks the first entry, so that there is a selected entry to disable.
    fn pick_first(&mut self) {
        let first = self.entries()[0];
        match self.kind {
            Kind::Toggle | Kind::Gallery | Kind::Toolbar(_) | Kind::Chips => {
                click(&mut self.app, first);
            }
            _ => {}
        }
        self.leave(first);
    }
}

fn check_the_whole_widget(kind: Kind, dark: bool) {
    let mut screen = screen(kind, false);
    if dark {
        toggle_theme(&mut screen.app);
    }
    screen.pick_first();
    let entries = screen.entries();
    assert_eq!(entries.len(), 3, "{kind:?}");
    let selected = if matches!(kind, Kind::Toggle) {
        screen.selected_entry()
    } else {
        0
    };
    let enabled = screen.looks();

    screen.set_disabled(screen.widget, true);
    for (index, entry) in entries.iter().enumerate() {
        screen.assert_disabled_look(*entry, index == selected);
    }
    let disabled = screen.looks();
    assert_ne!(disabled, enabled, "{kind:?}");
    screen.assert_selection_recognizable(selected, &disabled);

    for entry in &entries {
        screen.hover_and_press(*entry);
        assert_eq!(screen.looks(), disabled, "{kind:?}: hover and press");
        screen.restyle_hovered(*entry);
        assert_eq!(screen.looks(), disabled, "{kind:?}: resting hover");
        screen.leave(*entry);
        assert_eq!(screen.looks(), disabled, "{kind:?}: leave");
    }

    screen.set_disabled(screen.widget, false);
    assert_eq!(screen.looks(), enabled, "{kind:?}: enabled again");
}

#[test]
fn every_entry_of_a_disabled_widget_looks_disabled_until_it_is_enabled() {
    for kind in KINDS {
        for dark in [false, true] {
            check_the_whole_widget(kind, dark);
        }
    }
}

#[test]
fn a_widget_spawned_disabled_looks_like_one_disabled_later() {
    for kind in KINDS {
        let mut later = screen(kind, false);
        later.set_disabled(later.widget, true);
        let mut spawned = screen(kind, true);
        assert_eq!(spawned.looks(), later.looks(), "{kind:?}");
    }
}

#[test]
fn a_theme_change_keeps_the_disabled_look() {
    for kind in KINDS {
        let mut screen = screen(kind, false);
        screen.pick_first();
        screen.set_disabled(screen.widget, true);
        toggle_theme(&mut screen.app);
        settle_frames(&mut screen.app);
        let selected = if matches!(kind, Kind::Toggle) {
            screen.selected_entry()
        } else {
            0
        };
        for (index, entry) in screen.entries().into_iter().enumerate() {
            screen.assert_disabled_look(entry, index == selected);
        }
    }
}

#[test]
fn a_disabled_entry_alone_looks_disabled_until_it_is_enabled() {
    // Disabling one row of a virtual list is not supported.
    for kind in KINDS
        .into_iter()
        .filter(|kind| !matches!(kind, Kind::VirtualList))
    {
        for dark in [false, true] {
            let mut screen = screen(kind, false);
            if dark {
                toggle_theme(&mut screen.app);
            }
            screen.pick_first();
            let entries = screen.entries();
            let enabled = screen.looks();

            screen.set_disabled(entries[1], true);
            screen.assert_disabled_look(entries[1], false);
            let looks = screen.looks();
            assert_ne!(looks[1], enabled[1], "{kind:?}");
            assert_eq!(looks[0], enabled[0], "{kind:?}");
            assert_eq!(looks[2], enabled[2], "{kind:?}");

            screen.hover_and_press(entries[1]);
            assert_eq!(
                screen.look(entries[1]),
                looks[1],
                "{kind:?}: hover and press"
            );
            screen.restyle_hovered(entries[1]);
            assert_eq!(screen.look(entries[1]), looks[1], "{kind:?}: resting hover");
            screen.leave(entries[1]);
            assert_eq!(screen.look(entries[1]), looks[1], "{kind:?}: leave");

            screen.set_disabled(entries[1], false);
            assert_eq!(screen.looks(), enabled, "{kind:?}: enabled again");
        }
    }
}

impl Screen {
    /// Paints every background and text of `entry` a color no restyle gives it.
    fn paint(&mut self, entry: Entity) {
        const PAINT: Color = Color::srgb(0.1, 0.2, 0.3);
        let world = self.app.world_mut();
        let mut pending = vec![entry];
        while let Some(entity) = pending.pop() {
            let mut node = world.entity_mut(entity);
            if let Some(mut background) = node.get_mut::<BackgroundColor>() {
                background.0 = PAINT;
            }
            if let Some(mut text) = node.get_mut::<TextColor>() {
                text.0 = PAINT;
            }
            if let Some(children) = node.get::<Children>() {
                pending.extend(children.iter());
            }
        }
    }
}

#[test]
fn disabling_one_row_or_swatch_restyles_no_other() {
    for kind in [Kind::List(CornerStyle::FollowLayout), Kind::Palette] {
        let mut screen = screen(kind, false);
        let entries = screen.entries();
        for &other in &[entries[0], entries[2]] {
            screen.paint(other);
        }
        settle_frames(&mut screen.app);
        let painted = screen.looks();
        for disabled in [true, false] {
            screen.set_disabled(entries[1], disabled);
            let now = screen.looks();
            assert_eq!(now[0], painted[0], "{kind:?} disabled: {disabled}");
            assert_eq!(now[2], painted[2], "{kind:?} disabled: {disabled}");
            assert_eq!(now[1] == painted[1], !disabled, "{kind:?}");
        }
    }
}
