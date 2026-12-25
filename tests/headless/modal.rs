//! `modal` tests.

use crate::helpers::{headless_app, press_key_on, settle};
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_pluim::color_palette_combo::{ColorPaletteCombo, ColorPaletteComboRefs};
use bevy_pluim::combo::{Combo, ComboRefs, ComboState};
use bevy_pluim::label::Label;
use bevy_pluim::modal::{Modal, ModalClosed, ModalRefs, ModalState};
use bevy_pluim::panel::{Panel, PanelRefs};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::select::{Item, Selection};

fn focus_of(app: &App) -> Option<Entity> {
    app.world().get_resource::<InputFocus>().unwrap().get()
}

#[derive(Resource, Default)]
struct ModalsClosed(u32);

#[test]
fn despawning_an_open_modal_gives_the_focus_back_and_reports_nothing() {
    let mut app = headless_app();
    app.init_resource::<ModalsClosed>();
    app.add_observer(|_: On<ModalClosed>, mut closed: ResMut<ModalsClosed>| closed.0 += 1);
    let root = app.world_mut().spawn(Node::default()).id();
    let opener = app
        .world_mut()
        .spawn((PushButton::from_label("Open"), ChildOf(root)))
        .id();
    settle(&mut app);
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(opener, FocusCause::Navigated);

    let modal = app
        .world_mut()
        .spawn((Modal::new(Panel::new("Trains")), ChildOf(root)))
        .id();
    settle(&mut app);
    let panel = app.world().get::<ModalRefs>(modal).unwrap().panel();
    assert_eq!(focus_of(&app), Some(panel));

    app.world_mut().entity_mut(modal).despawn();
    settle(&mut app);

    assert_eq!(focus_of(&app), Some(opener));
    assert_eq!(app.world().get_resource::<ModalsClosed>().unwrap().0, 0);
}

#[test]
fn a_modal_stacks_above_the_open_ones_and_takes_the_focus_back_from_outside() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let first = app
        .world_mut()
        .spawn((Modal::new(Panel::new("First")), ChildOf(root)))
        .id();
    settle(&mut app);
    let second = app
        .world_mut()
        .spawn((Modal::new(Panel::new("Second")), ChildOf(root)))
        .id();
    settle(&mut app);
    let z = |app: &App, modal| app.world().get::<GlobalZIndex>(modal).unwrap().0;
    assert!(z(&app, second) > z(&app, first));
    let first_panel = app.world().get::<ModalRefs>(first).unwrap().panel();
    let second_panel = app.world().get::<ModalRefs>(second).unwrap().panel();

    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .clear();
    settle(&mut app);
    assert_eq!(focus_of(&app), Some(second_panel));

    app.world_mut()
        .entity_mut(second)
        .insert(ModalState::Closed);
    settle(&mut app);
    assert_eq!(focus_of(&app), Some(first_panel));
}

#[test]
fn inserting_a_modal_again_updates_its_panel_and_keeps_the_contents() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let modal = app
        .world_mut()
        .spawn((Modal::new(Panel::new("Trains")), ChildOf(root)))
        .id();
    settle(&mut app);
    let refs = *app.world().get::<ModalRefs>(modal).unwrap();
    let parts = *app.world().get::<PanelRefs>(refs.panel()).unwrap();
    let content = app
        .world_mut()
        .spawn((Label::regular("Line"), ChildOf(parts.body())))
        .id();

    app.world_mut()
        .entity_mut(modal)
        .insert(Modal::new(Panel::new("Stops")));
    settle(&mut app);

    assert_eq!(*app.world().get::<ModalRefs>(modal).unwrap(), refs);
    assert_eq!(app.world().get::<Text>(parts.title()).unwrap().0, "Stops");
    assert_eq!(
        app.world().get::<ChildOf>(content).map(ChildOf::parent),
        Some(parts.body())
    );
}

#[test]
fn a_modals_panel_is_a_modal_dialog_labeled_by_its_title() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let modal = app
        .world_mut()
        .spawn((Modal::new(Panel::new("Trains")), ChildOf(root)))
        .id();
    settle(&mut app);
    let panel = app.world().get::<ModalRefs>(modal).unwrap().panel();
    let parts = app.world().get::<PanelRefs>(panel).unwrap();
    let node = app.world().get::<AccessibilityNode>(panel).unwrap();

    assert_eq!(node.role(), accesskit::Role::Dialog);
    assert!(node.is_modal());
    assert_eq!(
        node.labelled_by(),
        [accesskit::NodeId(parts.title().to_bits())]
    );
}

#[test]
fn opening_a_modal_closes_a_popup_left_open_behind_it() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["One", "Two"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    settle(&mut app);

    app.world_mut()
        .spawn((Modal::new(Panel::new("Trains")), ChildOf(root)));
    settle(&mut app);

    assert_eq!(
        app.world().get::<ComboState>(combo),
        Some(&ComboState::Closed)
    );
}

#[test]
fn closing_a_modal_closes_the_popups_inside_it() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let modal = app
        .world_mut()
        .spawn((Modal::new(Panel::new("Trains")), ChildOf(root)))
        .id();
    settle(&mut app);
    let panel = app.world().get::<ModalRefs>(modal).unwrap().panel();
    let body = app.world().get::<PanelRefs>(panel).unwrap().body();
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["One", "Two"].map(Item::new)),
            ChildOf(body),
        ))
        .id();
    let palette = app
        .world_mut()
        .spawn((
            ColorPaletteCombo,
            Selection::builder()
                .one()
                .build_with_items([Item { data: Color::BLACK }]),
            ChildOf(body),
        ))
        .id();
    settle(&mut app);
    let list = app.world().get::<ComboRefs>(combo).unwrap().list();
    let popup = app
        .world()
        .get::<ColorPaletteComboRefs>(palette)
        .unwrap()
        .popup();
    let visible = |app: &App, popup| app.world().get::<InheritedVisibility>(popup).unwrap().get();

    // One at a time: opening a combo closes the other, which loses the focus.
    for (entity, popup) in [(combo, list), (palette, popup)] {
        app.world_mut().entity_mut(modal).insert(ModalState::Open);
        settle(&mut app);
        app.world_mut().entity_mut(entity).insert(ComboState::Open);
        settle(&mut app);
        assert!(visible(&app, popup));

        app.world_mut().entity_mut(modal).insert(ModalState::Closed);
        app.update();
        assert!(!visible(&app, popup), "the popup hides in the same frame");
        assert_eq!(
            app.world().get::<ComboState>(entity),
            Some(&ComboState::Closed)
        );
    }
}

#[test]
fn an_escape_on_the_dialog_closes_a_popup_the_focus_has_left_before_the_modal() {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let modal = app
        .world_mut()
        .spawn((Modal::new(Panel::new("Trains")), ChildOf(root)))
        .id();
    settle(&mut app);
    let panel = app.world().get::<ModalRefs>(modal).unwrap().panel();
    let body = app.world().get::<PanelRefs>(panel).unwrap().body();
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["One", "Two"].map(Item::new)),
            ChildOf(body),
        ))
        .id();
    settle(&mut app);
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    settle(&mut app);

    // Sent before the list learns that it lost the focus.
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(panel, FocusCause::Navigated);
    press_key_on(&mut app, KeyCode::Escape);

    assert_eq!(
        app.world().get::<ComboState>(combo),
        Some(&ComboState::Closed)
    );
    assert_eq!(
        app.world().get::<ModalState>(modal),
        Some(&ModalState::Open)
    );
}

/// A modal with two buttons in a node of its body, and one button behind it under the root.
fn modal_with_wrapped_buttons(group: Option<TabGroup>) -> (App, Entity, [Entity; 2]) {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let modal = app
        .world_mut()
        .spawn((Modal::new(Panel::new("T")), ChildOf(root)))
        .id();
    app.world_mut()
        .spawn((PushButton::from_label("Behind"), ChildOf(root)));
    settle(&mut app);
    let panel = app.world().get::<ModalRefs>(modal).unwrap().panel();
    let body = app.world().get::<PanelRefs>(panel).unwrap().body();
    let wrapper = app.world_mut().spawn((Node::default(), ChildOf(body))).id();
    if let Some(group) = group {
        app.world_mut().entity_mut(wrapper).insert(group);
    }
    let buttons = ["B1", "B2"].map(|label| {
        app.world_mut()
            .spawn((PushButton::from_label(label), ChildOf(wrapper)))
            .id()
    });
    settle(&mut app);
    (app, panel, buttons)
}

fn tab(app: &mut App) -> Option<Entity> {
    press_key_on(app, KeyCode::Tab);
    settle(app);
    focus_of(app)
}

#[test]
fn tab_and_shift_tab_cycle_through_the_controls_in_a_plain_node_of_a_modal() {
    let (mut app, panel, [b1, b2]) = modal_with_wrapped_buttons(None);
    assert_eq!(focus_of(&app), Some(panel));

    for expected in [b1, b2, b1] {
        assert_eq!(tab(&mut app), Some(expected));
    }
    press_key_on(&mut app, KeyCode::ShiftLeft);
    for expected in [b2, b1] {
        assert_eq!(tab(&mut app), Some(expected));
    }
}

// Fails once Bevy lists a group nested in a modal one: then drop the limit from the docs.
#[test]
fn a_tab_group_of_the_app_inside_a_modal_is_not_reached_by_tab() {
    let (mut app, panel, [b1, _]) = modal_with_wrapped_buttons(Some(TabGroup::new(0)));
    for shift in [false, true] {
        if shift {
            press_key_on(&mut app, KeyCode::ShiftLeft);
        }
        assert_eq!(tab(&mut app), Some(panel));

        app.world_mut()
            .get_resource_mut::<InputFocus>()
            .unwrap()
            .set(b1, FocusCause::Navigated);
        settle(&mut app);
        assert_eq!(focus_of(&app), Some(b1));
        // Past the group Tab leaves the modal, which takes the focus back and keeps it.
        let visited: Vec<_> = (0..3).map(|_| tab(&mut app)).collect();
        assert_eq!(visited.last(), Some(&Some(panel)), "{visited:?}");
    }
}

#[test]
fn a_tab_group_of_the_app_beside_the_panel_of_a_modal_is_visited_and_then_left() {
    let (mut app, panel, [b1, b2]) = modal_with_wrapped_buttons(Some(TabGroup::new(0)));
    let wrapper = app.world().get::<ChildOf>(b1).unwrap().parent();
    let modal = app.world().get::<ChildOf>(panel).unwrap().parent();
    app.world_mut().entity_mut(wrapper).insert(ChildOf(modal));
    settle(&mut app);
    assert_eq!(focus_of(&app), Some(panel));

    // Past `b2` Tab leaves the modal, which takes the focus back.
    for expected in [b1, b2, panel, b1] {
        assert_eq!(tab(&mut app), Some(expected));
    }
}
