//! `filter_combo` tests.

use crate::helpers::{
    CreatedViews, accessibility_node_of, check_naming_a_combo,
    check_that_hiding_a_panel_closes_the_combo, click_row, headless_app, headless_app_with,
    input_text, item_views, items_of, label_of, mislabel, pointer_location, rename,
    reset_accessibility_node, row_text, select_by_text, settle_frames, spawn_row,
};
use bevy::a11y::AccessibilityNode;
use bevy::ecs::system::RunSystemOnce;
use bevy::input_focus::InputFocus;
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::ui::Selected;
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::combo::{Combo, ComboRefs, ComboState};
use bevy_pluim::filter_combo::{FilterCombo, FilterComboRefs};
use bevy_pluim::list::{ItemHeader, ItemView, ItemViewCreator, List};
use bevy_pluim::push_button::{PushButton, PushButtonRefs};
use bevy_pluim::select::{
    Item, ItemOf, ItemValues, Selection, SelectionBuilder, SelectionBuilderWithValue,
    SelectionParam, SelectionValue,
};
use bevy_pluim::text_field::TextField;
use bevy_pluim::theme::Theme;

const CITIES: [&str; 4] = ["Amsterdam", "Delft", "Den Haag", "Utrecht"];

struct FilterApp {
    app: App,
    window: Entity,
    root: Entity,
    combo: Entity,
    refs: FilterComboRefs,
}

#[derive(Resource, Default)]
struct BubbledKeys(Vec<KeyCode>);

fn filter_app_with(
    names: &[&str],
    selection: impl FnOnce(SelectionBuilder) -> SelectionBuilderWithValue,
) -> FilterApp {
    filter_app_with_header(names, None, selection)
}

/// A filter combo over `names`, the item named `header` of which is an [`ItemHeader`].
fn filter_app_with_header(
    names: &[&str],
    header: Option<&str>,
    selection: impl FnOnce(SelectionBuilder) -> SelectionBuilderWithValue,
) -> FilterApp {
    let mut app = headless_app_with(|app| {
        app.add_plugins((bevy::text::TextPlugin, bevy::ui_widgets::TextInputPlugin));
    });
    app.init_resource::<BubbledKeys>();
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.world_mut().spawn(Camera2d);
    let root = app
        .world_mut()
        .spawn(Node::default())
        .observe(
            |key: On<bevy::input_focus::FocusedInput<bevy::input::keyboard::KeyboardInput>>,
             mut log: ResMut<BubbledKeys>| {
                log.0.push(key.event().input.key_code);
            },
        )
        .id();
    let items: Vec<Item<String>> = names.iter().map(|name| Item::new(*name)).collect();
    let combo = app
        .world_mut()
        .spawn((
            FilterCombo::default().with_name("City"),
            selection(Selection::builder()).build_with_items(items),
            ChildOf(root),
        ))
        .id();
    if let Some(header) = header {
        let world = app.world_mut();
        let item = world
            .query::<(Entity, &Item<String>)>()
            .iter(world)
            .find(|(_, item)| item.data == header)
            .map(|(item, _)| item)
            .unwrap();
        world.entity_mut(item).insert(ItemHeader(true));
    }
    for _ in 0..4 {
        app.update();
    }
    let refs = *app.world().entity(combo).get::<FilterComboRefs>().unwrap();
    FilterApp {
        app,
        window,
        root,
        combo,
        refs,
    }
}

fn filter_app() -> FilterApp {
    filter_app_with(&CITIES, SelectionBuilder::zero_or_one)
}

impl FilterApp {
    fn settle(&mut self) {
        for _ in 0..4 {
            self.app.update();
        }
    }

    fn open(&mut self) {
        self.app
            .world_mut()
            .entity_mut(self.combo)
            .insert(ComboState::Open);
        self.settle();
    }

    fn state(&self) -> ComboState {
        *self
            .app
            .world()
            .entity(self.combo)
            .get::<ComboState>()
            .unwrap()
    }

    fn focus(&self) -> Option<Entity> {
        self.app.world().get_resource::<InputFocus>().unwrap().get()
    }

    fn key_with(
        &mut self,
        key_code: KeyCode,
        key: bevy::input::keyboard::Key,
        text: Option<&str>,
        repeat: bool,
    ) {
        self.app
            .world_mut()
            .write_message(bevy::input::keyboard::KeyboardInput {
                key_code,
                logical_key: key,
                state: bevy::input::ButtonState::Pressed,
                text: text.map(Into::into),
                repeat,
                window: self.window,
            });
        self.settle();
    }

    fn key(&mut self, key_code: KeyCode) {
        use bevy::input::keyboard::Key;
        let key = match key_code {
            KeyCode::ArrowDown => Key::ArrowDown,
            KeyCode::ArrowUp => Key::ArrowUp,
            KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
            KeyCode::Escape => Key::Escape,
            KeyCode::Tab => Key::Tab,
            KeyCode::Backspace => Key::Backspace,
            KeyCode::Space => Key::Space,
            other => {
                return self.key_with(
                    other,
                    Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
                    None,
                    false,
                );
            }
        };
        let text = (key_code == KeyCode::Space).then_some(" ");
        self.key_with(key_code, key, text, false);
    }

    fn type_text(&mut self, text: &str) {
        for character in text.chars() {
            let s = character.to_string();
            let code = if character == ' ' {
                KeyCode::Space
            } else {
                KeyCode::KeyA
            };
            let key = if character == ' ' {
                bevy::input::keyboard::Key::Space
            } else {
                bevy::input::keyboard::Key::Character(s.as_str().into())
            };
            self.key_with(code, key, Some(&s), false);
        }
    }

    /// Deletes the last character of the query. The headless app has no font layout, which
    /// Bevy's own Backspace needs to find the character, so the text is set the way an edit
    /// that deleted would leave it; the edit system reports the change as it does for typing.
    fn backspace(&mut self) {
        let input = self.refs.input();
        let mut text = self.query_text();
        text.pop();
        let mut editable = self
            .app
            .world_mut()
            .entity_mut(input)
            .into_mut::<bevy::text::EditableText>()
            .unwrap();
        editable.pending_edits.clear();
        editable.editor.set_text(&text);
        editable.queue_edit(bevy::text::TextEdit::TextEnd(false));
        self.settle();
    }

    fn paste(&mut self, text: &str) {
        let input = self.refs.input();
        self.app
            .world_mut()
            .entity_mut(input)
            .get_mut::<bevy::text::EditableText>()
            .unwrap()
            .queue_edit(bevy::text::TextEdit::Insert(text.into()));
        self.settle();
    }

    fn query_text(&self) -> String {
        input_text(&self.app, self.refs.input())
    }

    fn shown(&self) -> Vec<String> {
        self.rows()
            .into_iter()
            .filter(|(_, shown)| *shown)
            .map(|(label, _)| label)
            .collect()
    }

    fn rows(&self) -> Vec<(String, bool)> {
        let world = self.app.world();
        let list = world.entity(self.refs.list());
        let Some(children) = list.get::<Children>() else {
            return Vec::new();
        };
        children
            .iter()
            .filter_map(|row| {
                let view = world.entity(row).get::<ItemView>()?;
                let label = world
                    .entity(view.item())
                    .get::<Item<String>>()?
                    .data
                    .clone();
                let shown = world.entity(row).get::<Node>()?.display != Display::None;
                Some((label, shown))
            })
            .collect()
    }

    fn row_of(&self, label: &str) -> Entity {
        let world = self.app.world();
        world
            .entity(self.refs.list())
            .get::<Children>()
            .unwrap()
            .iter()
            .find(|row| {
                world.entity(*row).get::<ItemView>().is_some_and(|view| {
                    world
                        .entity(view.item())
                        .get::<Item<String>>()
                        .is_some_and(|item| item.data == label)
                })
            })
            .unwrap()
    }

    /// Read from the items, as a closed combo has no rows.
    fn item_of(&self, label: &str) -> Entity {
        let world = self.app.world();
        world
            .entity(self.combo)
            .get::<ItemValues>()
            .unwrap()
            .iter()
            .find(|item| {
                world
                    .entity(*item)
                    .get::<Item<String>>()
                    .is_some_and(|item| item.data == label)
            })
            .unwrap()
    }

    fn active(&mut self) -> Option<String> {
        let world = self.app.world_mut();
        let mut query = world.query::<(Entity, &ItemView, &Outline)>();
        let rows: Vec<(Entity, Entity)> = query
            .iter(world)
            .filter(|(row, ..)| {
                world
                    .entity(self.refs.list())
                    .get::<Children>()
                    .is_some_and(|children| children.contains(row))
            })
            .map(|(row, view, _)| (row, view.item()))
            .collect();
        assert!(rows.len() <= 1, "{} active rows", rows.len());
        rows.first().map(|(_, item)| {
            world
                .entity(*item)
                .get::<Item<String>>()
                .unwrap()
                .data
                .clone()
        })
    }

    fn selected(&self) -> Vec<String> {
        let world = self.app.world();
        let selection = world.entity(self.combo).get::<Selection>().unwrap();
        let value = selection.as_selection().unwrap();
        value
            .iter()
            .map(|item| {
                world
                    .entity(item)
                    .get::<Item<String>>()
                    .unwrap()
                    .data
                    .clone()
            })
            .collect()
    }

    fn button_text(&self) -> String {
        let world = self.app.world();
        let button = world
            .entity(self.refs.button())
            .get::<PushButtonRefs>()
            .unwrap()
            .label();
        world.entity(button).get::<Text>().unwrap().0.clone()
    }

    fn node(&self, entity: Entity) -> &AccessibilityNode {
        self.app
            .world()
            .entity(entity)
            .get::<AccessibilityNode>()
            .unwrap()
    }

    fn bubbled_keys(&self) -> Vec<KeyCode> {
        self.app
            .world()
            .get_resource::<BubbledKeys>()
            .unwrap()
            .0
            .clone()
    }
}

#[test]
fn a_filter_combo_with_a_view_creator_draws_its_options_and_its_button_through_it() {
    let mut app = headless_app_with(|app| {
        app.add_plugins((bevy::text::TextPlugin, bevy::ui_widgets::TextInputPlugin));
    });
    app.init_resource::<CreatedViews>();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.world_mut().spawn(Camera2d);
    let create = app.world_mut().register_system(spawn_row);
    let combo = app
        .world_mut()
        .spawn((
            FilterCombo::default(),
            ItemViewCreator::new(create),
            Selection::builder()
                .zero_or_one()
                .build_with_items([Item::new("a"), Item::new("b")]),
        ))
        .id();
    for _ in 0..4 {
        app.update();
    }
    let refs = *app.world().entity(combo).get::<FilterComboRefs>().unwrap();
    let displays = |app: &App| {
        let world = app.world();
        let label = world
            .entity(refs.button())
            .get::<PushButtonRefs>()
            .unwrap()
            .label();
        let value = world
            .entity(refs.button())
            .get::<Children>()
            .unwrap()
            .iter()
            .find(|part| {
                world.entity(*part).contains::<Name>()
                    && !world
                        .entity(*part)
                        .contains::<bevy_pluim::push_button::PushButtonLabel>()
                    && world.entity(*part).get::<Name>().unwrap().as_str() == "FilterComboValue"
            })
            .unwrap();
        (
            world.entity(label).get::<Node>().unwrap().display,
            world.entity(value).get::<Node>().unwrap().display,
            value,
        )
    };

    let (label, value_display, value) = displays(&app);
    assert_eq!((label, value_display), (Display::Flex, Display::None));
    assert!(app.world().entity(value).get::<Children>().is_none());
    assert!(item_views(&app, refs.list()).is_empty());
    // Rows come from the creator at each opening, and go as the popup closes.
    for _ in 0..2 {
        for (state, rows) in [(ComboState::Open, 2), (ComboState::Closed, 0)] {
            app.world_mut().entity_mut(combo).insert(state);
            app.update();
            app.update();
            assert_eq!(item_views(&app, refs.list()).len(), rows);
        }
    }
    let created = app.world().get_resource::<CreatedViews>().unwrap().0.len();
    assert_eq!(created, 4);

    let b = {
        let world = app.world_mut();
        world
            .query::<(Entity, &Item<String>)>()
            .iter(world)
            .find(|(_, item)| item.data == "b")
            .map(|(item, _)| item)
            .unwrap()
    };
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(combo, |s| s.set_selection([b]))
        })
        .unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (label, value_display, value) = displays(&app);
    assert_eq!((label, value_display), (Display::None, Display::Flex));
    assert_eq!(
        app.world().entity(value).get::<Children>().unwrap().len(),
        2
    );
    assert!(
        app.world()
            .get_resource::<CreatedViews>()
            .unwrap()
            .0
            .contains(&(b, value))
    );
}

#[test]
fn a_filter_combo_opens_with_every_option_an_empty_query_and_the_focus_in_its_search_box() {
    let mut fa = filter_app();
    assert_eq!(fa.state(), ComboState::Closed);
    fa.open();
    assert_eq!(fa.state(), ComboState::Open);
    assert_eq!(fa.shown(), CITIES);
    assert_eq!(fa.query_text(), "");
    assert_eq!(fa.focus(), Some(fa.refs.input()));
    assert_eq!(fa.active().as_deref(), Some("Amsterdam"));
}

#[test]
fn typing_filters_the_options_by_case_insensitive_substring_in_source_order() {
    let mut fa = filter_app();
    fa.open();
    fa.type_text("DEL");
    assert_eq!(fa.shown(), ["Delft"]);
    fa.backspace();
    fa.backspace();
    fa.backspace();
    assert_eq!(fa.shown(), CITIES);
    fa.type_text("e");
    assert_eq!(fa.shown(), CITIES);
    fa.type_text("n");
    assert_eq!(fa.shown(), ["Den Haag"]);
}

#[test]
fn a_query_with_a_space_and_a_pasted_query_filter_too() {
    let mut fa = filter_app();
    fa.open();
    fa.type_text("n h");
    assert_eq!(fa.shown(), ["Den Haag"]);
    fa.backspace();
    fa.backspace();
    fa.backspace();
    assert_eq!(fa.shown(), CITIES);
    fa.paste("utr");
    assert_eq!(fa.query_text(), "utr");
    assert_eq!(fa.shown(), ["Utrecht"]);
    fa.paste("x");
    assert_eq!(fa.shown(), Vec::<String>::new());
}

#[test]
fn space_types_a_space_in_the_query_and_picks_nothing() {
    let mut fa = filter_app();
    fa.open();
    fa.type_text("den");
    fa.key(KeyCode::Space);
    assert_eq!(fa.query_text(), "den ");
    assert_eq!(fa.shown(), ["Den Haag"]);
    fa.key(KeyCode::Space);
    assert_eq!(fa.query_text(), "den  ");
    assert_eq!(fa.shown(), Vec::<String>::new());
    assert!(fa.selected().is_empty());
    assert_eq!(fa.state(), ComboState::Open);
}

#[test]
fn a_query_with_no_match_shows_the_empty_line_and_enter_does_nothing() {
    let mut fa = filter_app();
    fa.open();
    let empty = fa.refs.empty();
    let display = |fa: &FilterApp| fa.app.world().entity(empty).get::<Node>().unwrap().display;
    assert_eq!(display(&fa), Display::None);
    fa.type_text("zzz");
    assert_eq!(fa.shown(), Vec::<String>::new());
    assert_eq!(display(&fa), Display::Flex);
    assert_eq!(fa.active(), None);
    fa.key(KeyCode::Enter);
    assert_eq!(fa.state(), ComboState::Open);
    assert!(fa.selected().is_empty());
    assert_eq!(fa.focus(), Some(fa.refs.input()));
    for _ in 0..3 {
        fa.backspace();
    }
    assert_eq!(fa.shown(), CITIES);
    assert_eq!(display(&fa), Display::None);
}

#[test]
fn arrow_keys_move_the_active_option_through_the_matches_only_and_wrap() {
    let mut fa = filter_app();
    fa.open();
    fa.type_text("e");
    fa.type_text("d");
    fa.backspace();
    fa.backspace();
    fa.type_text("de");
    assert_eq!(fa.shown(), ["Delft", "Den Haag"]);
    assert_eq!(fa.active().as_deref(), Some("Delft"));
    fa.key(KeyCode::ArrowDown);
    assert_eq!(fa.active().as_deref(), Some("Den Haag"));
    fa.key(KeyCode::ArrowDown);
    assert_eq!(fa.active().as_deref(), Some("Delft"));
    fa.key(KeyCode::ArrowUp);
    assert_eq!(fa.active().as_deref(), Some("Den Haag"));
    assert!(fa.selected().is_empty());
    fa.type_text("n");
    assert_eq!(fa.query_text(), "den");
    assert_eq!(fa.shown(), ["Den Haag"]);
}

#[test]
fn a_held_arrow_key_repeats_and_no_navigation_key_reaches_the_application() {
    let mut fa = filter_app();
    fa.open();
    for _ in 0..2 {
        fa.key_with(
            KeyCode::ArrowDown,
            bevy::input::keyboard::Key::ArrowDown,
            None,
            true,
        );
    }
    assert_eq!(fa.active().as_deref(), Some("Den Haag"));
    fa.key(KeyCode::ArrowUp);
    fa.key(KeyCode::PageDown);
    fa.key(KeyCode::PageUp);
    fa.key(KeyCode::Enter);
    let bubbled = fa.bubbled_keys();
    assert!(
        !bubbled.iter().any(|key| matches!(
            key,
            KeyCode::ArrowDown
                | KeyCode::ArrowUp
                | KeyCode::PageDown
                | KeyCode::PageUp
                | KeyCode::Enter
        )),
        "{bubbled:?}"
    );
}

#[test]
fn enter_picks_the_original_item_of_a_single_selection_and_closes_with_the_focus_on_the_button() {
    let mut fa = filter_app();
    fa.open();
    fa.type_text("utr");
    let utrecht = fa.item_of("Utrecht");
    fa.key(KeyCode::Enter);
    assert_eq!(fa.selected(), ["Utrecht"]);
    let selection = fa.app.world().entity(fa.combo).get::<Selection>().unwrap();
    assert_eq!(selection.as_selection().unwrap().single(), Some(utrecht));
    assert_eq!(fa.state(), ComboState::Closed);
    assert_eq!(fa.focus(), Some(fa.refs.button()));
    assert_eq!(fa.button_text(), "Utrecht");
    fa.open();
    assert_eq!(fa.query_text(), "");
    assert_eq!(fa.shown(), CITIES);
    assert_eq!(fa.active().as_deref(), Some("Utrecht"));
}

#[test]
fn the_numpad_enter_picks_too() {
    let mut fa = filter_app();
    fa.open();
    fa.key_with(
        KeyCode::NumpadEnter,
        bevy::input::keyboard::Key::Enter,
        None,
        false,
    );
    assert_eq!(fa.selected(), ["Amsterdam"]);
    assert_eq!(fa.state(), ComboState::Closed);
}

#[test]
fn a_selection_of_many_stays_open_with_its_query_after_enter() {
    let mut fa = filter_app_with(&CITIES, SelectionBuilder::zero_or_more);
    fa.open();
    fa.type_text("de");
    fa.key(KeyCode::Enter);
    assert_eq!(fa.selected(), ["Delft"]);
    assert_eq!(fa.state(), ComboState::Open);
    assert_eq!(fa.query_text(), "de");
    fa.key(KeyCode::ArrowDown);
    fa.key(KeyCode::Enter);
    assert_eq!(fa.selected(), ["Delft", "Den Haag"]);
    assert_eq!(fa.state(), ComboState::Open);
    fa.key(KeyCode::Enter);
    assert_eq!(fa.selected(), ["Delft"]);
}

#[test]
fn every_selection_cardinality_picks_through_the_filter() {
    for (name, multiple) in [
        ("one", false),
        ("zero_or_one", false),
        ("one_or_more", true),
        ("zero_or_more", true),
    ] {
        let mut fa = filter_app_with(&CITIES, |b| match name {
            "one" => b.one(),
            "zero_or_one" => b.zero_or_one(),
            "one_or_more" => b.one_or_more(),
            _ => b.zero_or_more(),
        });
        fa.open();
        fa.type_text("utr");
        fa.key(KeyCode::Enter);
        assert!(fa.selected().contains(&"Utrecht".to_string()), "{name}");
        assert_eq!(fa.state() == ComboState::Open, multiple, "{name}");
    }
}

#[test]
fn filtering_never_changes_the_selection_and_a_hidden_selected_option_stays_selected() {
    let mut fa = filter_app();
    let delft = fa.item_of("Delft");
    fa.app
        .world_mut()
        .entity_mut(fa.combo)
        .insert(Selection::Value(SelectionValue::ZeroOrOne(Some(delft))));
    fa.settle();
    assert_eq!(fa.selected(), ["Delft"]);
    fa.open();
    assert_eq!(fa.active().as_deref(), Some("Delft"));
    fa.type_text("utr");
    assert_eq!(fa.shown(), ["Utrecht"]);
    assert_eq!(fa.selected(), ["Delft"]);
    assert!(
        fa.app
            .world()
            .entity(fa.row_of("Delft"))
            .contains::<Selected>()
    );
    assert!(
        !fa.app
            .world()
            .entity(fa.row_of("Utrecht"))
            .contains::<Selected>()
    );
    fa.key(KeyCode::ArrowDown);
    for _ in 0..3 {
        fa.backspace();
    }
    assert_eq!(fa.selected(), ["Delft"]);
    assert!(
        fa.app
            .world()
            .entity(fa.row_of("Delft"))
            .contains::<Selected>()
    );
    assert_eq!(fa.button_text(), "Delft");
}

#[test]
fn the_active_option_stays_while_it_matches_and_moves_to_the_first_match_when_it_does_not() {
    let mut fa = filter_app();
    fa.open();
    fa.key(KeyCode::ArrowDown);
    fa.key(KeyCode::ArrowDown);
    assert_eq!(fa.active().as_deref(), Some("Den Haag"));
    fa.type_text("e");
    assert_eq!(fa.active().as_deref(), Some("Den Haag"), "still matches");
    fa.type_text("n");
    assert_eq!(fa.active().as_deref(), Some("Den Haag"));
    fa.backspace();
    fa.backspace();
    fa.type_text("lf");
    assert_eq!(fa.shown(), ["Delft"]);
    assert_eq!(fa.active().as_deref(), Some("Delft"), "first match");
}

#[test]
fn escape_closes_without_picking_and_reopening_starts_unfiltered() {
    let mut fa = filter_app_with(&CITIES, SelectionBuilder::zero_or_more);
    fa.open();
    fa.type_text("del");
    fa.key(KeyCode::Enter);
    fa.type_text("f");
    fa.key(KeyCode::Escape);
    assert_eq!(fa.state(), ComboState::Closed);
    assert_eq!(fa.selected(), ["Delft"]);
    assert_eq!(fa.focus(), Some(fa.refs.button()));
    fa.open();
    assert_eq!(fa.query_text(), "");
    assert_eq!(fa.shown(), CITIES);
}

#[test]
fn tab_closes_without_picking_and_the_focus_goes_where_tab_sent_it() {
    let mut fa = filter_app();
    let other = fa
        .app
        .world_mut()
        .spawn((PushButton::from_label("After"), ChildOf(fa.root)))
        .id();
    fa.settle();
    fa.open();
    fa.type_text("utr");
    fa.key(KeyCode::Tab);
    assert_eq!(fa.state(), ComboState::Closed);
    assert!(fa.selected().is_empty());
    assert_ne!(fa.focus(), Some(fa.refs.input()));
    assert_ne!(fa.focus(), None);
    let _ = other;
}

#[test]
fn losing_the_focus_to_something_else_closes_the_popup_without_taking_the_focus_back() {
    let mut fa = filter_app();
    let other = fa
        .app
        .world_mut()
        .spawn((PushButton::from_label("Other"), ChildOf(fa.root)))
        .id();
    fa.settle();
    fa.open();
    fa.app
        .world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(other, bevy::input_focus::FocusCause::Navigated);
    fa.settle();
    assert_eq!(fa.state(), ComboState::Closed);
    assert_eq!(fa.focus(), Some(other));
    assert!(fa.selected().is_empty());
}

#[test]
fn closing_never_leaves_the_focus_on_the_hidden_search_box() {
    let mut fa = filter_app();
    fa.open();
    fa.app
        .world_mut()
        .entity_mut(fa.combo)
        .insert(ComboState::Closed);
    fa.settle();
    assert_eq!(fa.focus(), Some(fa.refs.button()));
}

#[test]
fn the_other_widgets_on_the_same_items_stay_unfiltered() {
    let mut fa = filter_app();
    let list = fa
        .app
        .world_mut()
        .spawn((List, Selection::reference(fa.combo), ChildOf(fa.root)))
        .id();
    fa.settle();
    fa.open();
    fa.type_text("utr");
    let rows = fa.app.world().entity(list).get::<Children>().unwrap().len();
    assert_eq!(rows, CITIES.len());
    assert!(
        fa.app
            .world()
            .entity(list)
            .get::<Children>()
            .unwrap()
            .iter()
            .all(|row| fa.app.world().entity(row).get::<Node>().unwrap().display != Display::None)
    );
}

#[test]
fn a_pending_one_selection_is_repaired_by_the_first_item_and_filtering_leaves_it_alone() {
    let mut fa = filter_app_with(&[], SelectionBuilder::one);
    fa.open();
    assert_eq!(fa.shown(), Vec::<String>::new());
    let empty = fa.refs.empty();
    assert_eq!(
        fa.app.world().entity(empty).get::<Node>().unwrap().display,
        Display::Flex
    );
    fa.key(KeyCode::Enter);
    assert_eq!(fa.state(), ComboState::Open);
    let item = fa
        .app
        .world_mut()
        .spawn((Item::new("Leiden"), ItemOf(fa.combo)))
        .id();
    fa.settle();
    assert_eq!(fa.shown(), ["Leiden"]);
    assert_eq!(fa.selected(), ["Leiden"]);
    assert_eq!(fa.active().as_deref(), Some("Leiden"));
    assert_eq!(
        fa.app.world().entity(empty).get::<Node>().unwrap().display,
        Display::None
    );
    let _ = item;
}

#[test]
fn added_removed_and_renamed_items_are_filtered_while_the_popup_is_open() {
    let mut fa = filter_app();
    fa.open();
    fa.type_text("de");
    assert_eq!(fa.shown(), ["Delft", "Den Haag"]);
    fa.app
        .world_mut()
        .spawn((Item::new("Deventer"), ItemOf(fa.combo)));
    fa.app
        .world_mut()
        .spawn((Item::new("Zwolle"), ItemOf(fa.combo)));
    fa.settle();
    assert_eq!(fa.shown(), ["Delft", "Den Haag", "Deventer"]);
    let utrecht = fa.item_of("Utrecht");
    let delft = fa.item_of("Delft");
    fa.app
        .world_mut()
        .entity_mut(utrecht)
        .get_mut::<Item<String>>()
        .unwrap()
        .data = "Delden".to_string();
    fa.app
        .world_mut()
        .entity_mut(delft)
        .get_mut::<Item<String>>()
        .unwrap()
        .data = "Gouda".to_string();
    fa.settle();
    assert_eq!(fa.shown(), ["Den Haag", "Delden", "Deventer"]);
    assert_eq!(fa.active().as_deref(), Some("Den Haag"));
    let den_haag = fa.item_of("Den Haag");
    fa.app.world_mut().entity_mut(den_haag).despawn();
    fa.settle();
    assert_eq!(fa.shown(), ["Delden", "Deventer"]);
    assert_eq!(fa.active().as_deref(), Some("Delden"));
}

#[test]
fn renaming_an_item_of_another_source_does_not_rematch_an_open_filter_combo() {
    let mut fa = filter_app();
    let other = fa
        .app
        .world_mut()
        .spawn(
            Selection::builder()
                .zero_or_one()
                .build_with_items(vec![Item::new("Berlin"), Item::new("Bern")]),
        )
        .id();
    fa.settle();
    fa.open();
    // Hide a row by hand: only a rematch of this combo shows it again.
    let row = fa.row_of("Delft");
    fa.app.world_mut().get_mut::<Node>(row).unwrap().display = Display::None;
    let berlin = fa
        .app
        .world()
        .entity(other)
        .get::<ItemValues>()
        .unwrap()
        .iter()
        .next()
        .unwrap();
    fa.app
        .world_mut()
        .get_mut::<Item<String>>(berlin)
        .unwrap()
        .data = "Bremen".to_string();
    fa.settle();
    assert_eq!(
        fa.app.world().get::<Node>(row).unwrap().display,
        Display::None,
        "a rename in an unrelated source rematched the combo"
    );
    let utrecht = fa.item_of("Utrecht");
    fa.app
        .world_mut()
        .get_mut::<Item<String>>(utrecht)
        .unwrap()
        .data = "UTRECHT-Zuid".to_string();
    fa.settle();
    assert_eq!(
        fa.app.world().get::<Node>(row).unwrap().display,
        Display::Flex
    );
    fa.type_text("zuid");
    assert_eq!(fa.shown(), ["UTRECHT-Zuid"]);
}

#[test]
fn pointing_the_combo_at_other_items_filters_the_new_ones() {
    let mut fa = filter_app();
    let other = fa
        .app
        .world_mut()
        .spawn(Selection::builder().zero_or_one().build_with_items(vec![
            Item::new("Berlin"),
            Item::new("Bern"),
            Item::new("Paris"),
        ]))
        .id();
    fa.open();
    fa.type_text("ber");
    fa.app
        .world_mut()
        .entity_mut(fa.combo)
        .insert(Selection::reference(other));
    fa.settle();
    assert_eq!(fa.shown(), ["Berlin", "Bern"]);
    assert_eq!(fa.active().as_deref(), Some("Berlin"));
    fa.key(KeyCode::ArrowDown);
    fa.key(KeyCode::Enter);
    let selection = fa.app.world().entity(other).get::<Selection>().unwrap();
    let picked = selection.as_selection().unwrap().single().unwrap();
    assert_eq!(
        fa.app
            .world()
            .entity(picked)
            .get::<Item<String>>()
            .unwrap()
            .data,
        "Bern"
    );
}

#[test]
fn a_clicked_option_picks_by_the_same_rules_and_a_click_outside_closes_without_picking() {
    let mut fa = filter_app();
    fa.open();
    fa.type_text("utr");
    let row = fa.row_of("Utrecht");
    click_row(&mut fa.app, row);
    fa.settle();
    assert_eq!(fa.selected(), ["Utrecht"]);

    let mut fa = filter_app();
    fa.open();
    fa.type_text("utr");
    fa.app
        .world_mut()
        .write_message(bevy::picking::pointer::PointerInput::new(
            PointerId::Mouse,
            pointer_location(),
            bevy::picking::pointer::PointerAction::Release(PointerButton::Primary),
        ));
    fa.app.update();
    fa.settle();
    assert_eq!(fa.state(), ComboState::Closed);
    assert!(fa.selected().is_empty());
}

#[test]
fn the_search_box_and_the_button_tell_a_screen_reader_how_they_belong_together() {
    let mut fa = filter_app();
    let (button, input, list) = (fa.refs.button(), fa.refs.input(), fa.refs.list());
    let id = |e: Entity| accesskit::NodeId(e.to_bits());
    assert_eq!(fa.node(button).role(), accesskit::Role::ComboBox);
    assert_eq!(fa.node(button).is_expanded(), Some(false));
    assert_eq!(fa.node(button).controls(), [id(list)]);
    assert_eq!(fa.node(button).label(), Some("City"));
    assert!(
        fa.node(input).is_hidden(),
        "the closed search box is out of the tree"
    );
    fa.open();
    assert_eq!(fa.node(button).is_expanded(), Some(true));
    assert!(!fa.node(input).is_hidden());
    assert_eq!(fa.node(input).role(), accesskit::Role::ComboBox);
    assert_eq!(fa.node(input).label(), Some("City"));
    assert_eq!(fa.node(input).value(), Some(""));
    assert_eq!(fa.node(input).controls(), [id(list)]);
    assert_eq!(fa.node(input).is_expanded(), Some(true));
    assert_eq!(
        fa.node(input).active_descendant(),
        Some(id(fa.row_of("Amsterdam")))
    );
    fa.type_text("del");
    assert_eq!(fa.node(input).value(), Some("del"));
    assert_eq!(
        fa.node(input).active_descendant(),
        Some(id(fa.row_of("Delft")))
    );
    assert!(fa.node(fa.row_of("Amsterdam")).is_hidden());
    assert!(!fa.node(fa.row_of("Delft")).is_hidden());
    fa.type_text("x");
    assert_eq!(fa.node(input).active_descendant(), None);
    let empty = fa.refs.empty();
    assert!(!fa.node(empty).is_hidden());
    assert_eq!(fa.node(empty).role(), accesskit::Role::Status);
    assert_eq!(fa.node(empty).label(), Some("No matching items"));
    fa.key(KeyCode::Escape);
    assert_eq!(fa.node(input).active_descendant(), None);
    assert_eq!(fa.node(button).is_expanded(), Some(false));
    assert!(fa.node(input).is_hidden());
    assert!(fa.node(empty).is_hidden());
}

#[test]
fn the_selected_options_are_selected_for_a_screen_reader_and_the_button_says_which() {
    let mut fa = filter_app_with(&CITIES, SelectionBuilder::zero_or_more);
    fa.open();
    fa.type_text("de");
    fa.key(KeyCode::Enter);
    fa.key(KeyCode::ArrowDown);
    fa.key(KeyCode::Enter);
    assert_eq!(fa.node(fa.refs.button()).value(), Some("Delft, Den Haag"));
    assert!(
        fa.app
            .world()
            .entity(fa.row_of("Delft"))
            .contains::<Selected>()
    );
    assert!(
        fa.app
            .world()
            .entity(fa.row_of("Den Haag"))
            .contains::<Selected>()
    );
}

#[test]
fn the_popup_follows_the_theme_in_both_modes() {
    let mut fa = filter_app();
    fa.open();
    for dark in [false, true] {
        if dark {
            fa.app
                .world_mut()
                .get_resource_mut::<Theme>()
                .unwrap()
                .light_dark_toggle();
            fa.settle();
        }
        let colors = *fa.app.world().get_resource::<Theme>().unwrap().colors();
        let world = fa.app.world();
        let popup = world.entity(fa.refs.popup());
        assert_eq!(
            popup.get::<BackgroundColor>().unwrap().0,
            colors.background_primary
        );
        assert_eq!(popup.get::<BorderColor>().unwrap().top, colors.border);
        let outline = world
            .entity(fa.row_of("Amsterdam"))
            .get::<Outline>()
            .unwrap()
            .color;
        assert_eq!(outline, colors.focus_ring);
    }
}

#[test]
fn despawning_a_filter_combo_leaves_nothing_behind() {
    let mut fa = filter_app();
    fa.open();
    fa.type_text("de");
    let (combo, input) = (fa.combo, fa.refs.input());
    fa.app.world_mut().entity_mut(combo).despawn();
    fa.settle();
    assert!(fa.app.world().get_entity(input).is_err());
    fa.key(KeyCode::ArrowDown);
    fa.key(KeyCode::Enter);
    let mut parts = fa.app.world_mut().query::<&FilterComboRefs>();
    assert_eq!(parts.iter(fa.app.world()).count(), 0);
}

#[test]
fn an_ordinary_combo_is_unchanged_next_to_a_filter_combo() {
    let mut fa = filter_app();
    let combo = fa
        .app
        .world_mut()
        .spawn((Combo, Selection::reference(fa.combo), ChildOf(fa.root)))
        .id();
    fa.settle();
    let list = fa
        .app
        .world()
        .entity(combo)
        .get::<ComboRefs>()
        .unwrap()
        .list();
    fa.app
        .world_mut()
        .entity_mut(combo)
        .insert(ComboState::Open);
    fa.settle();
    assert_eq!(fa.focus(), Some(list));
    fa.key(KeyCode::ArrowDown);
    fa.key(KeyCode::Enter);
    assert_eq!(fa.selected().len(), 1);
    assert_eq!(
        fa.app.world().entity(combo).get::<ComboState>(),
        Some(&ComboState::Closed)
    );
    assert_eq!(fa.state(), ComboState::Closed);
}

#[test]
fn spawning_a_filter_combo_does_not_move_the_keyboard_focus_into_itself() {
    let fa = filter_app();
    assert_ne!(fa.focus(), Some(fa.refs.button()));
    assert_ne!(fa.focus(), Some(fa.refs.input()));
}

#[test]
fn shift_tab_to_the_button_closes_the_popup_without_picking_but_a_press_on_it_does_not() {
    let mut fa = filter_app();
    fa.open();
    fa.type_text("utr");
    fa.app
        .world_mut()
        .get_resource_mut::<ButtonInput<KeyCode>>()
        .unwrap()
        .press(KeyCode::ShiftLeft);
    fa.key(KeyCode::Tab);
    fa.app
        .world_mut()
        .get_resource_mut::<ButtonInput<KeyCode>>()
        .unwrap()
        .release(KeyCode::ShiftLeft);
    assert_eq!(fa.state(), ComboState::Closed);
    assert!(fa.selected().is_empty());
    assert_eq!(fa.focus(), Some(fa.refs.button()));
}

#[test]
fn renaming_an_item_updates_a_filter_combos_button_rows_and_matches() {
    let mut fa = filter_app();
    let delft = fa.item_of("Delft");
    fa.app
        .world_mut()
        .entity_mut(fa.combo)
        .insert(Selection::Value(SelectionValue::ZeroOrOne(Some(delft))));
    fa.settle();
    assert_eq!(fa.button_text(), "Delft");
    fa.open();
    fa.type_text("utr");
    assert_eq!(fa.shown(), ["Utrecht"]);
    let delft_row = fa.row_of("Delft");
    let amsterdam_row = fa.row_of("Amsterdam");

    rename(&mut fa.app, delft, "Utrecht Zuid");
    assert_eq!(fa.button_text(), "Utrecht Zuid");
    assert_eq!(row_text(&fa.app, delft_row), "Utrecht Zuid");
    assert_eq!(fa.shown(), ["Utrecht Zuid", "Utrecht"]);
    assert_eq!(fa.row_of("Utrecht Zuid"), delft_row, "the row was rebuilt");
    assert_eq!(fa.row_of("Amsterdam"), amsterdam_row);

    rename(&mut fa.app, delft, "Delft");
    assert_eq!(fa.shown(), ["Utrecht"]);
    assert_eq!(fa.button_text(), "Delft");
}

#[test]
fn a_filter_combo_never_activates_or_picks_a_header_and_hides_it_while_typing() {
    let mut fa = filter_app_with_header(
        &["Group", "Amsterdam", "Delft"],
        Some("Group"),
        SelectionBuilder::zero_or_one,
    );
    fa.open();
    assert_eq!(fa.shown(), ["Group", "Amsterdam", "Delft"]);
    assert_eq!(
        fa.active().as_deref(),
        Some("Amsterdam"),
        "the header is not the first active row"
    );
    for expected in ["Delft", "Amsterdam", "Delft"] {
        fa.key(KeyCode::ArrowDown);
        assert_eq!(fa.active().as_deref(), Some(expected));
    }
    fa.key(KeyCode::ArrowUp);
    fa.key(KeyCode::ArrowUp);
    assert_eq!(
        fa.active().as_deref(),
        Some("Delft"),
        "up wraps past the header"
    );
    fa.key(KeyCode::Enter);
    assert_eq!(fa.selected(), ["Delft"]);

    fa.open();
    fa.type_text("a");
    assert_eq!(fa.shown(), ["Amsterdam"], "the header hides while typing");
}

#[test]
fn filter_combo_nodes_follow_renames_and_resets_and_idle_frames_do_not_visit_them() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((
            FilterCombo::default(),
            Selection::builder()
                .zero_or_one()
                .build_with_items(["a", "b"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    select_by_text(&mut app, combo, "b");
    let refs = *app.world().get::<FilterComboRefs>(combo).unwrap();
    let item = items_of(&app, combo)[1];

    mislabel(&mut app, refs.button());
    app.update();
    assert_eq!(label_of(&app, refs.button()), Some("stale"), "idle visit");

    for node in [refs.button(), refs.input()] {
        reset_accessibility_node(&mut app, node);
        app.update();
        assert_eq!(
            accessibility_node_of(&app, node).role(),
            accesskit::Role::ComboBox
        );
    }
    assert_eq!(
        accessibility_node_of(&app, refs.button()).value(),
        Some("b")
    );

    rename(&mut app, item, "c");
    assert_eq!(
        accessibility_node_of(&app, refs.button()).value(),
        Some("c")
    );
}

#[test]
fn hiding_the_panel_of_an_open_filter_combo_closes_it() {
    let mut app = headless_app();
    let panel = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((
            FilterCombo::default(),
            Selection::builder()
                .zero_or_one()
                .build_with_items(["a", "b"].map(|s| Item::new(s.to_string()))),
            ChildOf(panel),
        ))
        .id();
    settle_frames(&mut app);
    let refs = *app.world().get::<FilterComboRefs>(combo).unwrap();
    check_that_hiding_a_panel_closes_the_combo(&mut app, panel, combo, refs.button(), refs.popup());
}

#[test]
fn a_filter_combo_takes_its_accessible_name_from_its_accessible_label() {
    let mut app = headless_app();
    let spawn = |app: &mut App| {
        app.world_mut()
            .spawn((
                FilterCombo::default(),
                Selection::builder()
                    .zero_or_one()
                    .build_with_items(["a", "b"].map(Item::new)),
            ))
            .id()
    };
    let combo = spawn(&mut app);
    let named = spawn(&mut app);
    app.world_mut()
        .entity_mut(named)
        .insert(AccessibleLabel::new("Speed"));
    settle_frames(&mut app);
    let refs = *app.world().get::<FilterComboRefs>(named).unwrap();
    for node in [refs.button(), refs.input()] {
        assert_eq!(label_of(&app, node), Some("Speed"));
    }
    assert!(app.world().get::<AccessibilityNode>(named).is_none());

    let refs = *app.world().get::<FilterComboRefs>(combo).unwrap();
    check_naming_a_combo(&mut app, combo, refs.button());
    settle_frames(&mut app);
    assert_eq!(label_of(&app, refs.input()), Some("Search"));
}

#[test]
fn an_accessible_label_wins_over_the_name_of_a_filter_combo_and_keeps_its_query() {
    let mut fa = filter_app();
    let labels = |fa: &FilterApp| {
        [fa.refs.button(), fa.refs.input()].map(|node| label_of(&fa.app, node).map(str::to_string))
    };
    let both = |name: &str| [name, name].map(|name| Some(name.to_string()));
    assert_eq!(labels(&fa), both("City"));

    fa.open();
    fa.type_text("del");
    for (label, name) in [
        (Some("Town"), "Town"),
        (Some("Place"), "Place"),
        (None, "City"),
    ] {
        let mut combo = fa.app.world_mut().entity_mut(fa.combo);
        match label {
            Some(label) => combo.insert(AccessibleLabel::new(label)),
            None => combo.remove::<AccessibleLabel>(),
        };
        fa.settle();
        assert_eq!(labels(&fa), both(name));
        assert_eq!(fa.query_text(), "del");
        assert_eq!(fa.shown(), ["Delft"]);
    }
}

/// The search box's placeholder and name and the empty line's text, on screen and for a screen
/// reader.
fn check_filter_texts(app: &App, refs: FilterComboRefs, [placeholder, name, empty]: [&str; 3]) {
    let world = app.world();
    let field = world.get::<TextField>(refs.field()).unwrap();
    assert_eq!(field.placeholder.as_deref(), Some(placeholder));
    let mut nodes = vec![refs.field()];
    let mut on_screen = false;
    while let Some(node) = nodes.pop() {
        on_screen |= world
            .get::<Text>(node)
            .is_some_and(|text| text.0 == placeholder);
        nodes.extend(world.get::<Children>(node).into_iter().flatten().copied());
    }
    assert!(on_screen, "{placeholder} is not on screen");
    assert_eq!(label_of(app, refs.input()), Some(name));
    assert_eq!(world.get::<Text>(refs.empty()).unwrap().0, empty);
    assert_eq!(label_of(app, refs.empty()), Some(empty));
}

#[test]
fn a_filter_combo_shows_the_english_texts_without_a_setting() {
    let mut app = headless_app();
    let combo = app
        .world_mut()
        .spawn((
            FilterCombo::default(),
            Selection::builder()
                .zero_or_one()
                .build_with_items(["a"].map(Item::new)),
        ))
        .id();
    settle_frames(&mut app);
    let refs = *app.world().get::<FilterComboRefs>(combo).unwrap();
    check_filter_texts(&app, refs, ["Search..", "Search", "No matching items"]);
}

#[test]
fn a_filter_combo_shows_the_apps_texts_and_follows_their_change() {
    let mut app = headless_app();
    let texts = |[placeholder, name, empty]: [&str; 3]| {
        FilterCombo::default()
            .with_search_placeholder(placeholder)
            .with_search_name(name)
            .with_no_matches_text(empty)
    };
    let dutch = ["Zoek..", "Zoeken", "Niets gevonden"];
    let french = ["Chercher..", "Chercher", "Aucun"];
    let combo = app
        .world_mut()
        .spawn((
            texts(dutch),
            Selection::builder()
                .zero_or_one()
                .build_with_items(["a"].map(Item::new)),
        ))
        .id();
    settle_frames(&mut app);
    let refs = *app.world().get::<FilterComboRefs>(combo).unwrap();
    check_filter_texts(&app, refs, dutch);

    app.world_mut().entity_mut(combo).insert(texts(french));
    settle_frames(&mut app);
    check_filter_texts(&app, refs, french);

    app.world_mut()
        .entity_mut(combo)
        .insert(FilterCombo::default());
    settle_frames(&mut app);
    check_filter_texts(&app, refs, ["Search..", "Search", "No matching items"]);
}

#[test]
fn the_name_of_a_filter_combo_wins_over_its_search_name() {
    let mut app = headless_app();
    let combo = app
        .world_mut()
        .spawn((
            FilterCombo::default()
                .with_name("City")
                .with_search_name("Zoeken"),
            Selection::builder()
                .zero_or_one()
                .build_with_items(["a"].map(Item::new)),
        ))
        .id();
    settle_frames(&mut app);
    let refs = *app.world().get::<FilterComboRefs>(combo).unwrap();
    assert_eq!(label_of(&app, refs.input()), Some("City"));

    app.world_mut()
        .entity_mut(combo)
        .insert(FilterCombo::default().with_name("Town"));
    settle_frames(&mut app);
    assert_eq!(label_of(&app, refs.button()), Some("Town"));
    assert_eq!(label_of(&app, refs.input()), Some("Town"));
}
