//! `popover` tests.

use crate::helpers::{
    controls, expanded, headless_app, label, pointer_location, press_key_on, settle,
};
use bevy::a11y::AccessibilityNode;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus, InputFocusVisible};
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::ui::auto_directional_navigation::AutoDirectionalNavigation;
use bevy::ui::{ComputedNode, FixedNode, InteractionDisabled};
use bevy::window::PrimaryWindow;
use bevy_pluim::combo::{Combo, ComboRefs};
use bevy_pluim::numeric_stepper::{NumericStepper, Value};
use bevy_pluim::popover::{Popover, PopoverClosed, PopoverState};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::select::{Item, Selection};
use bevy_pluim::text_field::{TextField, TextFieldRefs};

#[derive(Resource, Default)]
struct Closes(u32);

#[derive(Resource, Default)]
struct Enables(u32);

struct Screen {
    app: App,
    root: Entity,
    /// Holds the anchor.
    row: Entity,
    anchor: Entity,
    popover: Entity,
}

fn screen() -> Screen {
    let mut app = headless_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.init_resource::<Closes>();
    let root = app.world_mut().spawn(Node::default()).id();
    let row = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
    let anchor = app
        .world_mut()
        .spawn((PushButton::from_label("Open"), ChildOf(row)))
        .id();
    settle(&mut app);
    focus(&mut app, anchor);
    let popover = spawn_popover(&mut app, root, Popover::new(anchor).with_name("Filters"));
    Screen {
        app,
        root,
        row,
        anchor,
        popover,
    }
}

fn spawn_popover(app: &mut App, parent: Entity, popover: Popover) -> Entity {
    let popover = app
        .world_mut()
        .spawn((popover, ChildOf(parent)))
        .observe(|_: On<PopoverClosed>, mut closes: ResMut<Closes>| closes.0 += 1)
        .id();
    settle(app);
    popover
}

fn focus(app: &mut App, entity: Entity) {
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(entity, FocusCause::Navigated);
    settle(app);
}

fn focus_of(app: &App) -> Option<Entity> {
    app.world().get_resource::<InputFocus>().unwrap().get()
}

fn state(app: &App, popover: Entity) -> PopoverState {
    *app.world().get::<PopoverState>(popover).unwrap()
}

fn closes(app: &App) -> u32 {
    app.world().get_resource::<Closes>().unwrap().0
}

fn visibility(app: &App, popover: Entity) -> Visibility {
    *app.world().get::<Visibility>(popover).unwrap()
}

#[test]
fn a_new_popover_is_open_visible_and_focused_and_stays_so() {
    let Screen {
        mut app, popover, ..
    } = screen();
    settle(&mut app);
    assert_eq!(state(&app, popover), PopoverState::Open);
    assert_eq!(visibility(&app, popover), Visibility::Visible);
    assert_eq!(focus_of(&app), Some(popover));
    assert_eq!(closes(&app), 0);
}

#[test]
fn closing_a_popover_from_the_app_returns_the_focus_and_reports_nothing() {
    let Screen {
        mut app,
        anchor,
        popover,
        ..
    } = screen();
    app.world_mut()
        .entity_mut(popover)
        .insert(PopoverState::Closed);
    settle(&mut app);
    assert_eq!(visibility(&app, popover), Visibility::Hidden);
    assert_eq!(focus_of(&app), Some(anchor));
    assert_eq!(closes(&app), 0);
}

#[test]
fn escape_closes_a_popover_from_its_contents_and_returns_the_focus() {
    let Screen {
        mut app,
        anchor,
        popover,
        ..
    } = screen();
    let inside = app
        .world_mut()
        .spawn((PushButton::from_label("Apply"), ChildOf(popover)))
        .id();
    settle(&mut app);
    focus(&mut app, inside);
    assert_eq!(state(&app, popover), PopoverState::Open);

    press_key_on(&mut app, KeyCode::Escape);
    settle(&mut app);

    assert_eq!(state(&app, popover), PopoverState::Closed);
    assert_eq!(focus_of(&app), Some(anchor));
    assert_eq!(closes(&app), 1);
}

#[test]
fn the_focus_leaving_a_popover_closes_it_and_stays_where_it_went() {
    let Screen {
        mut app,
        root,
        popover,
        ..
    } = screen();
    let other = app
        .world_mut()
        .spawn((PushButton::from_label("Other"), ChildOf(root)))
        .id();
    settle(&mut app);

    focus(&mut app, other);

    assert_eq!(state(&app, popover), PopoverState::Closed);
    assert_eq!(focus_of(&app), Some(other));
    assert_eq!(closes(&app), 1);
}

#[test]
fn the_focus_going_back_to_the_anchor_closes_the_popover() {
    let Screen {
        mut app,
        anchor,
        popover,
        ..
    } = screen();
    focus(&mut app, anchor);
    assert_eq!(state(&app, popover), PopoverState::Closed);
    assert_eq!(focus_of(&app), Some(anchor));
    assert_eq!(closes(&app), 1);
}

#[test]
fn scrolling_an_area_around_the_anchor_closes_the_popover() {
    let Screen {
        mut app,
        row,
        popover,
        ..
    } = screen();
    assert_eq!(
        state(&app, popover),
        PopoverState::Open,
        "new nodes scroll nothing"
    );

    app.world_mut().get_mut::<ScrollPosition>(row).unwrap().y = 10.0;
    settle(&mut app);

    assert_eq!(state(&app, popover), PopoverState::Closed);
    assert_eq!(closes(&app), 1);
}

#[test]
fn hiding_the_anchor_or_the_popovers_surroundings_closes_it() {
    for case in ["display", "visibility", "surroundings"] {
        let Screen {
            mut app,
            root,
            row,
            anchor,
            popover,
            ..
        } = screen();
        match case {
            "display" => app.world_mut().get_mut::<Node>(row).unwrap().display = Display::None,
            "visibility" => {
                app.world_mut().entity_mut(row).insert(Visibility::Hidden);
            }
            _ => {
                let page = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
                app.world_mut().entity_mut(popover).insert(ChildOf(page));
                settle(&mut app);
                app.world_mut().get_mut::<Node>(page).unwrap().display = Display::None;
            }
        }
        settle(&mut app);

        assert_eq!(state(&app, popover), PopoverState::Closed, "{case}");
        assert_eq!(visibility(&app, popover), Visibility::Hidden, "{case}");
        // A hidden anchor cannot take the focus back.
        let back = (case == "surroundings").then_some(anchor);
        assert_eq!(focus_of(&app), back, "{case}");
        assert_eq!(closes(&app), 1, "{case}");
    }
}

#[test]
fn a_popover_opened_on_a_hidden_anchor_closes_again() {
    let Screen {
        mut app,
        row,
        popover,
        ..
    } = screen();
    app.world_mut()
        .entity_mut(popover)
        .insert(PopoverState::Closed);
    app.world_mut().get_mut::<Node>(row).unwrap().display = Display::None;
    settle(&mut app);

    app.world_mut()
        .entity_mut(popover)
        .insert(PopoverState::Open);
    settle(&mut app);

    assert_eq!(state(&app, popover), PopoverState::Closed);
}

#[test]
fn despawning_the_anchor_closes_the_popover() {
    let Screen {
        mut app,
        anchor,
        popover,
        ..
    } = screen();
    app.world_mut().entity_mut(anchor).despawn();
    settle(&mut app);

    assert_eq!(state(&app, popover), PopoverState::Closed);
    assert_eq!(focus_of(&app), None);
    assert_eq!(closes(&app), 1);
}

#[test]
fn an_anchor_says_whether_its_popover_is_open_and_which_it_controls() {
    let Screen {
        mut app,
        anchor,
        popover,
        ..
    } = screen();
    assert_eq!(expanded(&app, anchor), Some(true));
    assert_eq!(controls(&app, anchor), [popover.to_bits()]);
    let node = app.world().get::<AccessibilityNode>(popover).unwrap();
    assert_eq!(node.role(), accesskit::Role::Dialog);
    assert_eq!(label(&app, popover), Some("Filters"));

    app.world_mut()
        .entity_mut(popover)
        .insert(PopoverState::Closed);
    settle(&mut app);
    assert_eq!(expanded(&app, anchor), Some(false));
    assert_eq!(controls(&app, anchor), [popover.to_bits()]);

    app.world_mut().entity_mut(popover).despawn();
    settle(&mut app);
    assert_eq!(expanded(&app, anchor), None);
    assert!(controls(&app, anchor).is_empty());
}

#[test]
fn an_anchor_of_two_popovers_speaks_of_the_open_one() {
    let Screen {
        mut app,
        root,
        anchor,
        popover,
        ..
    } = screen();
    app.world_mut()
        .entity_mut(popover)
        .insert(PopoverState::Closed);
    settle(&mut app);
    let second = spawn_popover(&mut app, root, Popover::new(anchor));
    assert_eq!(expanded(&app, anchor), Some(true));
    assert_eq!(controls(&app, anchor), [second.to_bits()]);
}

#[test]
fn inserting_a_popover_again_moves_it_to_the_new_anchor_and_renames_it() {
    let Screen {
        mut app,
        root,
        anchor,
        popover,
        ..
    } = screen();
    let other = app
        .world_mut()
        .spawn((PushButton::from_label("Other"), ChildOf(root)))
        .id();
    settle(&mut app);
    let parts = app.world().get::<Children>(popover).unwrap().len();

    app.world_mut()
        .entity_mut(popover)
        .insert(Popover::new(other));
    settle(&mut app);

    assert_eq!(state(&app, popover), PopoverState::Open);
    assert_eq!(expanded(&app, anchor), None);
    assert_eq!(expanded(&app, other), Some(true));
    assert_eq!(label(&app, popover), None);
    assert_eq!(app.world().get::<Children>(popover).unwrap().len(), parts);
}

fn is_disabled_node(app: &App, entity: Entity) -> bool {
    app.world()
        .get::<AccessibilityNode>(entity)
        .unwrap()
        .is_disabled()
}

#[test]
fn a_popover_leaves_the_accessibility_disabled_flag_of_its_anchor_alone() {
    let Screen {
        mut app,
        anchor,
        popover,
        ..
    } = screen();
    app.world_mut()
        .get_mut::<AccessibilityNode>(anchor)
        .unwrap()
        .set_disabled();

    app.world_mut()
        .entity_mut(popover)
        .insert(Popover::new(anchor).with_name("Renamed"));
    settle(&mut app);

    assert!(is_disabled_node(&app, anchor));
}

#[test]
fn a_popover_on_the_button_of_a_disabled_combo_leaves_it_disabled() {
    let Screen { mut app, root, .. } = screen();
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items([Item::new("a".to_string())]),
            InteractionDisabled,
            ChildOf(root),
        ))
        .id();
    settle(&mut app);
    let button = app.world().get::<ComboRefs>(combo).unwrap().button();
    // The combo disables its button again at once, so watch for the removal itself.
    app.init_resource::<Enables>();
    app.world_mut()
        .entity_mut(button)
        .observe(|_: On<Remove<InteractionDisabled>>, mut enables: ResMut<Enables>| enables.0 += 1);

    spawn_popover(&mut app, root, Popover::new(button));

    assert_eq!(app.world().get_resource::<Enables>().unwrap().0, 0);
    assert!(app.world().get::<InteractionDisabled>(button).is_some());
    assert!(is_disabled_node(&app, button));
}

#[test]
fn disabling_a_popover_does_not_disable_its_anchor() {
    let Screen {
        mut app,
        anchor,
        popover,
        ..
    } = screen();

    app.world_mut()
        .entity_mut(popover)
        .insert(InteractionDisabled);
    settle(&mut app);

    assert!(app.world().get::<InteractionDisabled>(anchor).is_none());
    assert!(!is_disabled_node(&app, anchor));
}

#[test]
fn despawning_an_open_popover_returns_the_focus_and_reports_nothing() {
    let Screen {
        mut app,
        anchor,
        popover,
        ..
    } = screen();
    app.world_mut().entity_mut(popover).despawn();
    settle(&mut app);
    assert_eq!(focus_of(&app), Some(anchor));
    assert_eq!(closes(&app), 0);
}

#[test]
fn escape_closes_a_popover_opened_from_a_popover_first() {
    let Screen {
        mut app, popover, ..
    } = screen();
    let more = app
        .world_mut()
        .spawn((PushButton::from_label("More"), ChildOf(popover)))
        .id();
    settle(&mut app);
    focus(&mut app, more);
    let inner = spawn_popover(&mut app, popover, Popover::new(more));
    assert_eq!(state(&app, popover), PopoverState::Open);
    let z = |app: &App, popover| app.world().get::<GlobalZIndex>(popover).unwrap().0;
    assert!(
        z(&app, inner) > z(&app, popover),
        "the inner one draws on top"
    );

    press_key_on(&mut app, KeyCode::Escape);
    settle(&mut app);

    assert_eq!(state(&app, inner), PopoverState::Closed);
    assert_eq!(state(&app, popover), PopoverState::Open);
    assert_eq!(focus_of(&app), Some(more));

    press_key_on(&mut app, KeyCode::Escape);
    settle(&mut app);
    assert_eq!(state(&app, popover), PopoverState::Closed);
}

#[test]
fn the_release_that_opens_a_popover_from_another_control_does_not_close_it() {
    let Screen {
        mut app, popover, ..
    } = screen();
    app.world_mut()
        .entity_mut(popover)
        .insert(PopoverState::Closed);
    settle(&mut app);
    let pointer = |app: &mut App, action| {
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            pointer_location(),
            action,
        ));
    };

    pointer(&mut app, PointerAction::Press(PointerButton::Primary));
    app.update();
    app.world_mut()
        .entity_mut(popover)
        .insert(PopoverState::Open);
    pointer(&mut app, PointerAction::Release(PointerButton::Primary));
    settle(&mut app);
    assert_eq!(state(&app, popover), PopoverState::Open);

    pointer(&mut app, PointerAction::Press(PointerButton::Primary));
    app.update();
    pointer(&mut app, PointerAction::Release(PointerButton::Primary));
    settle(&mut app);
    assert_eq!(state(&app, popover), PopoverState::Closed);
}

/// Puts a text field in the popover and focuses its input.
fn type_in_a_text_field(app: &mut App, popover: Entity) {
    let field = app
        .world_mut()
        .spawn((TextField::new("Amsterdam"), ChildOf(popover)))
        .id();
    settle(app);
    let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
    focus(app, input);
}

/// Puts a stepper in the popover and opens its editor with F2.
fn type_in_a_stepper(app: &mut App, popover: Entity) {
    let stepper = app
        .world_mut()
        .spawn((
            NumericStepper::default(),
            Value::new_u8(1, 0, 3, 1).unwrap(),
            ChildOf(popover),
        ))
        .id();
    settle(app);
    focus(app, stepper);
    press_key_on(app, KeyCode::F2);
    settle(app);
    let world = app.world_mut();
    let input = world
        .query::<&TextFieldRefs>()
        .single(world)
        .unwrap()
        .input();
    assert_eq!(focus_of(app), Some(input), "F2 opens the editor");
}

#[test]
fn enter_and_escape_in_a_field_leave_the_popover_open_with_the_focus() {
    let fields: [(&str, fn(&mut App, Entity)); 2] = [
        ("text field", type_in_a_text_field),
        ("stepper", type_in_a_stepper),
    ];
    for (name, type_in) in fields {
        for key in [KeyCode::Enter, KeyCode::Escape] {
            let Screen {
                mut app, popover, ..
            } = screen();
            type_in(&mut app, popover);

            press_key_on(&mut app, key);
            settle(&mut app);

            assert_eq!(state(&app, popover), PopoverState::Open, "{name} {key:?}");
            assert_eq!(focus_of(&app), Some(popover), "{name} {key:?}");
            assert_eq!(closes(&app), 0, "{name} {key:?}");

            press_key_on(&mut app, KeyCode::Escape);
            settle(&mut app);
            assert_eq!(state(&app, popover), PopoverState::Closed, "{name} {key:?}");
        }
    }
}

#[test]
fn a_field_in_an_inner_popover_gives_the_focus_to_that_popover() {
    let Screen {
        mut app, popover, ..
    } = screen();
    let more = app
        .world_mut()
        .spawn((PushButton::from_label("More"), ChildOf(popover)))
        .id();
    settle(&mut app);
    focus(&mut app, more);
    let inner = spawn_popover(&mut app, popover, Popover::new(more));
    type_in_a_text_field(&mut app, inner);

    press_key_on(&mut app, KeyCode::Enter);
    settle(&mut app);

    assert_eq!(focus_of(&app), Some(inner));
    assert_eq!(state(&app, inner), PopoverState::Open);
    assert_eq!(state(&app, popover), PopoverState::Open);
}

#[test]
fn a_stepper_button_gets_its_focus_back_from_the_editor_in_a_popover() {
    let Screen {
        mut app, popover, ..
    } = screen();
    let stepper = app
        .world_mut()
        .spawn((
            NumericStepper::default(),
            Value::new_u8(1, 0, 3, 1).unwrap(),
            ChildOf(popover),
        ))
        .id();
    settle(&mut app);
    let button = app.world().get::<Children>(stepper).unwrap()[1];
    focus(&mut app, button);
    press_key_on(&mut app, KeyCode::F2);
    settle(&mut app);
    assert_ne!(focus_of(&app), Some(button), "F2 opens the editor");

    press_key_on(&mut app, KeyCode::Enter);
    settle(&mut app);

    assert_eq!(focus_of(&app), Some(button));
    assert_eq!(state(&app, popover), PopoverState::Open);
}

#[test]
fn the_focus_leaving_a_popover_closes_the_popover_around_its_anchor() {
    for under_root in [true, false] {
        let Screen {
            mut app,
            root,
            popover: outer,
            ..
        } = screen();
        let row = app
            .world_mut()
            .spawn((PushButton::from_label("Row"), ChildOf(outer)))
            .id();
        let outside = app
            .world_mut()
            .spawn((PushButton::from_label("Outside"), ChildOf(root)))
            .id();
        settle(&mut app);
        let parent = if under_root { root } else { outer };
        let inner = spawn_popover(&mut app, parent, Popover::new(row));
        assert_eq!(state(&app, outer), PopoverState::Open);
        app.world_mut().insert_resource(InputFocusVisible(true));
        focus(&mut app, outside);
        assert_eq!(state(&app, inner), PopoverState::Closed, "{under_root}");
        assert_eq!(state(&app, outer), PopoverState::Closed, "{under_root}");
        // Once each.
        assert_eq!(closes(&app), 2, "{under_root}");
    }
}

/// Gives the popover a size and contents of `content` logical pixels, as layout would: the
/// headless app has none.
fn lay_out(screen: &mut Screen, content: f32) {
    screen
        .app
        .world_mut()
        .entity_mut(screen.popover)
        .insert(ComputedNode {
            size: Vec2::splat(100.0),
            content_size: Vec2::new(100.0, content),
            inverse_scale_factor: 1.0,
            ..default()
        });
}

fn scroll_of(screen: &Screen) -> f32 {
    screen
        .app
        .world()
        .get::<ScrollPosition>(screen.popover)
        .unwrap()
        .y
}

/// The keys that reached the node around the popover.
#[derive(Resource, Default)]
struct Passed(Vec<KeyCode>);

fn watch_passed_keys(screen: &mut Screen) {
    screen.app.init_resource::<Passed>();
    screen.app.world_mut().entity_mut(screen.root).observe(
        |input: On<FocusedInput<KeyboardInput>>, mut passed: ResMut<Passed>| {
            if input.input.state.is_pressed() {
                passed.0.push(input.input.key_code);
            }
        },
    );
}

const SCROLLING_KEYS: [KeyCode; 6] = [
    KeyCode::ArrowDown,
    KeyCode::ArrowUp,
    KeyCode::PageDown,
    KeyCode::PageUp,
    KeyCode::End,
    KeyCode::Home,
];

#[test]
fn the_keys_scroll_a_focused_popover_that_overflows_and_go_no_further() {
    let mut screen = screen();
    lay_out(&mut screen, 1000.0);
    watch_passed_keys(&mut screen);
    assert_eq!(focus_of(&screen.app), Some(screen.popover));

    let mut at = Vec::new();
    for key in SCROLLING_KEYS {
        press_key_on(&mut screen.app, key);
        at.push(scroll_of(&screen));
    }

    // A wheel line is 100 px, the view 100 px and the end 900 px.
    assert_eq!(at, [100.0, 0.0, 100.0, 0.0, 900.0, 0.0]);
    assert_eq!(screen.app.world().get_resource::<Passed>().unwrap().0, []);
    assert_eq!(state(&screen.app, screen.popover), PopoverState::Open);
}

#[test]
fn a_popover_that_fits_lets_the_scrolling_keys_go_on() {
    let mut screen = screen();
    lay_out(&mut screen, 100.0);
    watch_passed_keys(&mut screen);

    for key in SCROLLING_KEYS {
        press_key_on(&mut screen.app, key);
    }

    assert_eq!(scroll_of(&screen), 0.0);
    assert_eq!(
        screen.app.world().get_resource::<Passed>().unwrap().0,
        SCROLLING_KEYS
    );
}

/// An overflowing popover with a focused button in it.
fn tall_screen_with_a_focused_button() -> (Screen, Entity) {
    let mut screen = screen();
    let inside = screen
        .app
        .world_mut()
        .spawn((PushButton::from_label("Apply"), ChildOf(screen.popover)))
        .id();
    settle(&mut screen.app);
    lay_out(&mut screen, 1000.0);
    focus(&mut screen.app, inside);
    watch_passed_keys(&mut screen);
    (screen, inside)
}

fn passed(screen: &mut Screen) -> Vec<KeyCode> {
    std::mem::take(
        &mut screen
            .app
            .world_mut()
            .get_resource_mut::<Passed>()
            .unwrap()
            .0,
    )
}

#[test]
fn the_keys_a_focused_control_leaves_scroll_an_overflowing_popover() {
    let (mut screen, inside) = tall_screen_with_a_focused_button();

    let mut at = Vec::new();
    for key in SCROLLING_KEYS {
        press_key_on(&mut screen.app, key);
        at.push(scroll_of(&screen));
    }

    assert_eq!(at, [100.0, 0.0, 100.0, 0.0, 900.0, 0.0]);
    assert_eq!(passed(&mut screen), []);
    assert_eq!(focus_of(&screen.app), Some(inside));
}

#[test]
fn a_key_that_cannot_move_the_popover_around_the_focus_goes_on() {
    let (mut screen, _) = tall_screen_with_a_focused_button();

    for key in [KeyCode::ArrowUp, KeyCode::Home, KeyCode::ArrowRight] {
        press_key_on(&mut screen.app, key);
        assert_eq!(passed(&mut screen), [key]);
    }
    assert_eq!(scroll_of(&screen), 0.0);

    lay_out(&mut screen, 100.0);
    for key in SCROLLING_KEYS {
        press_key_on(&mut screen.app, key);
    }
    assert_eq!(passed(&mut screen), SCROLLING_KEYS);
    assert_eq!(scroll_of(&screen), 0.0);
}

#[test]
fn a_shortcut_or_a_directional_navigation_arrow_does_not_scroll_the_popover_around_the_focus() {
    let (mut screen, inside) = tall_screen_with_a_focused_button();
    screen
        .app
        .world_mut()
        .get_resource_mut::<ButtonInput<KeyCode>>()
        .unwrap()
        .press(KeyCode::ControlLeft);
    press_key_on(&mut screen.app, KeyCode::ArrowDown);
    assert_eq!(scroll_of(&screen), 0.0);
    screen
        .app
        .world_mut()
        .get_resource_mut::<ButtonInput<KeyCode>>()
        .unwrap()
        .reset_all();

    screen
        .app
        .world_mut()
        .entity_mut(inside)
        .insert(AutoDirectionalNavigation::default());
    press_key_on(&mut screen.app, KeyCode::ArrowDown);
    assert_eq!(scroll_of(&screen), 0.0);
}

#[test]
fn the_keys_of_a_popup_in_a_popover_do_not_scroll_it() {
    let (mut screen, _) = tall_screen_with_a_focused_button();
    let popup = screen
        .app
        .world_mut()
        .spawn((Node::default(), FixedNode, ChildOf(screen.popover)))
        .id();
    let button = screen
        .app
        .world_mut()
        .spawn((PushButton::from_label("Accept"), ChildOf(popup)))
        .id();
    settle(&mut screen.app);
    lay_out(&mut screen, 1000.0);
    focus(&mut screen.app, button);

    press_key_on(&mut screen.app, KeyCode::PageDown);

    assert_eq!(scroll_of(&screen), 0.0);
}
