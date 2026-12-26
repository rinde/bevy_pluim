//! `context_menu` tests.

use std::time::Duration;

use crate::helpers::{
    bar_behind, finger_down, finger_moves, finger_up, give_width, hold_still, hover, is_dragged,
    lay_out, numbered_finger, pointer_location, press_key_on, scroll_of, selected_items, settle,
    spawn_tab_bar, tabs_of, tap_in_one_frame, touch_slider, value_of_slider, wheel_app,
};
use bevy::camera::NormalizedRenderTarget;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick, PointerDrag, PointerPress, PointerRelease};
use bevy::picking::pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{ComputedNode, InteractionDisabled, Pressed, UiGlobalTransform};
use bevy::ui_widgets::{Activate, ActiveDescendant, ScrollbarDragState, ValueChange};
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::context_menu::{ContextMenu, ContextTarget};
use bevy_pluim::list::{ItemView, List};
use bevy_pluim::menu::{Menu, MenuEntry};
use bevy_pluim::numeric_stepper::{NumericStepper, Value};
use bevy_pluim::popover::{Popover, PopoverState};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::select::{Item, ItemValues, Selection};
use bevy_pluim::tooltip::{Tooltip, TooltipPopup};
use bevy_pluim::virtual_list::{RowHeight, VirtualList, VirtualListHeaders, VirtualListRow};

const FINGER: PointerId = PointerId::Touch(1);
const AT: Vec2 = Vec2::new(120.0, 90.0);

#[derive(Resource, Default)]
struct Activations(u32);

struct Screen {
    app: App,
    root: Entity,
    popover: Entity,
    menu: Entity,
}

/// An app with one closed popover holding a menu; a frame lasts a tenth of a second.
fn screen() -> Screen {
    let mut app = wheel_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let anchor = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
    let popover = app
        .world_mut()
        .spawn((Popover::new(anchor), PopoverState::Closed, ChildOf(root)))
        .id();
    let menu = app
        .world_mut()
        .spawn((
            Menu,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["Rename", "Delete"].map(|label| Item {
                    data: MenuEntry::new(label),
                })),
            ChildOf(popover),
        ))
        .id();
    settle(&mut app);
    Screen {
        app,
        root,
        popover,
        menu,
    }
}

impl Screen {
    fn plain_node(&mut self) -> Entity {
        let node = self
            .app
            .world_mut()
            .spawn((
                Node::default(),
                ContextMenu::new(self.menu),
                ChildOf(self.root),
            ))
            .id();
        settle(&mut self.app);
        node
    }

    fn list(&mut self) -> (Entity, Vec<Entity>) {
        let list = self
            .app
            .world_mut()
            .spawn((
                List,
                ContextMenu::new(self.menu),
                Selection::builder()
                    .zero_or_more()
                    .build_with_items(["a", "b", "c"].map(|s| Item::new(s.to_string()))),
                ChildOf(self.root),
            ))
            .id();
        settle(&mut self.app);
        let world = self.app.world();
        let rows = world
            .get::<Children>(list)
            .unwrap()
            .iter()
            .filter(|&child| world.get::<ItemView>(child).is_some())
            .collect();
        (list, rows)
    }

    /// A list of 100 rows, two of them in view, in a scroll area.
    fn virtual_list(&mut self) -> (Entity, Entity) {
        let area = self
            .app
            .world_mut()
            .spawn((
                Node {
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                ChildOf(self.root),
            ))
            .id();
        let list = self
            .app
            .world_mut()
            .spawn((
                VirtualList::new(RowHeight::new(28.0).unwrap()),
                ContextMenu::new(self.menu),
                Selection::builder()
                    .zero_or_more()
                    .build_with_items((0..100).map(|i| Item::new(i.to_string()))),
                ChildOf(area),
            ))
            .id();
        lay_out(&mut self.app, area, Vec2::new(200.0, 56.0), Vec2::ZERO);
        lay_out(&mut self.app, list, Vec2::new(200.0, 2800.0), Vec2::ZERO);
        self.app
            .world_mut()
            .entity_mut(list)
            .insert(UiGlobalTransform::from_xy(0.0, 1372.0));
        settle(&mut self.app);
        (area, list)
    }

    fn virtual_row(&mut self, index: usize) -> Entity {
        let world = self.app.world_mut();
        let mut rows = world.query::<(Entity, &VirtualListRow)>();
        rows.iter(world)
            .find(|(_, row)| row.shown.is_some_and(|shown| shown.index == index))
            .map(|(row, _)| row)
            .unwrap()
    }

    fn virtual_item(&self, list: Entity, index: usize) -> Option<Entity> {
        let items = self.app.world().get::<ItemValues>(list).unwrap();
        items.iter().nth(index)
    }

    fn state(&self) -> PopoverState {
        *self.app.world().get::<PopoverState>(self.popover).unwrap()
    }

    fn close(&mut self) {
        self.app
            .world_mut()
            .entity_mut(self.popover)
            .insert(PopoverState::Closed);
        settle(&mut self.app);
    }

    fn target(&self) -> Option<(Entity, Option<Entity>)> {
        self.app
            .world()
            .get::<ContextTarget>(self.menu)
            .map(|target| (target.node(), target.item()))
    }

    fn top_left(&self) -> (Val, Val) {
        let node = self.app.world().get::<Node>(self.popover).unwrap();
        (node.left, node.top)
    }
}

fn pointer(id: PointerId, position: Vec2) -> Pointer {
    let location = Location {
        target: NormalizedRenderTarget::None {
            width: 1,
            height: 1,
        },
        position,
    };
    Pointer::new(id, location)
}

fn hit() -> HitData {
    HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
}

fn press(app: &mut App, entity: Entity, id: PointerId, button: PointerButton) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer(id, AT),
        count: 1,
        button,
        hit: hit(),
    });
    app.update();
}

/// The click and release of a lift, as picking sends them.
fn lift(app: &mut App, entity: Entity, id: PointerId, button: PointerButton) {
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: pointer(id, AT),
        count: 1,
        button,
        hit: hit(),
        duration: Duration::ZERO,
    });
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer(id, AT),
        button,
        hit: hit(),
    });
    app.update();
}

fn secondary_click(app: &mut App, entity: Entity) {
    press(app, entity, PointerId::Mouse, PointerButton::Secondary);
    lift(app, entity, PointerId::Mouse, PointerButton::Secondary);
    settle(app);
}

/// Holds a finger on `entity` for longer than the delay.
fn hold(app: &mut App, entity: Entity) {
    press(app, entity, FINGER, PointerButton::Primary);
    for _ in 0..7 {
        app.update();
    }
}

fn focus(app: &mut App, entity: Entity) {
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(entity, FocusCause::Navigated);
    settle(app);
}

fn shift_f10(app: &mut App) {
    press_key_on(app, KeyCode::ShiftLeft);
    press_key_on(app, KeyCode::F10);
    settle(app);
}

fn item_of(app: &App, row: Entity) -> Entity {
    app.world().get::<ItemView>(row).unwrap().item()
}

#[test]
fn a_secondary_click_opens_the_menu_at_the_pointer_and_tells_the_node() {
    let mut screen = screen();
    let node = screen.plain_node();
    press(
        &mut screen.app,
        node,
        PointerId::Mouse,
        PointerButton::Primary,
    );
    lift(
        &mut screen.app,
        node,
        PointerId::Mouse,
        PointerButton::Primary,
    );
    settle(&mut screen.app);
    assert_eq!(screen.state(), PopoverState::Closed, "a primary click");

    secondary_click(&mut screen.app, node);
    assert_eq!(screen.state(), PopoverState::Open);
    assert_eq!(screen.target(), Some((node, None)));
    assert_eq!(screen.top_left(), (Val::Px(AT.x), Val::Px(AT.y)));
    screen.close();
    assert_eq!(
        screen
            .app
            .world()
            .get::<Popover>(screen.popover)
            .map(|p| p.anchor == node),
        Some(false),
        "the app's popover keeps its anchor"
    );
}

#[test]
fn a_node_inside_opens_it_and_a_disabled_one_does_not() {
    let mut screen = screen();
    let node = screen.plain_node();
    let button = screen
        .app
        .world_mut()
        .spawn((PushButton::from_label("Inside"), ChildOf(node)))
        .id();
    settle(&mut screen.app);
    secondary_click(&mut screen.app, button);
    assert_eq!(screen.target(), Some((node, None)));
    screen.close();

    screen
        .app
        .world_mut()
        .entity_mut(node)
        .insert(InteractionDisabled);
    secondary_click(&mut screen.app, button);
    assert_eq!(screen.state(), PopoverState::Closed);

    let outer = screen.plain_node();
    screen
        .app
        .world_mut()
        .entity_mut(node)
        .insert(ChildOf(outer));
    secondary_click(&mut screen.app, button);
    assert_eq!(
        screen.state(),
        PopoverState::Closed,
        "no outer menu instead"
    );
}

#[test]
fn choosing_an_entry_closes_the_menu_and_opening_it_otherwise_forgets_the_target() {
    let mut screen = screen();
    let node = screen.plain_node();
    secondary_click(&mut screen.app, node);
    let entry = screen.app.world().get::<Children>(screen.menu).unwrap()[0];
    screen.app.world_mut().trigger(Activate { entity: entry });
    settle(&mut screen.app);
    assert_eq!(screen.state(), PopoverState::Closed);

    screen
        .app
        .world_mut()
        .entity_mut(screen.popover)
        .insert(PopoverState::Open);
    settle(&mut screen.app);
    assert_eq!(screen.target(), None);
}

#[test]
fn a_held_finger_opens_the_menu_and_the_lift_activates_nothing() {
    let mut screen = screen();
    let node = screen.plain_node();
    screen.app.init_resource::<Activations>();
    let button = screen
        .app
        .world_mut()
        .spawn((PushButton::from_label("Inside"), ChildOf(node)))
        .observe(|_: On<Activate>, mut count: ResMut<Activations>| count.0 += 1)
        .id();
    settle(&mut screen.app);

    press(&mut screen.app, button, FINGER, PointerButton::Primary);
    screen.app.update();
    assert_eq!(screen.state(), PopoverState::Closed, "before the delay");
    for _ in 0..6 {
        screen.app.update();
    }
    assert_eq!(screen.state(), PopoverState::Open);
    assert_eq!(screen.top_left(), (Val::Px(AT.x), Val::Px(AT.y)));
    lift(&mut screen.app, button, FINGER, PointerButton::Primary);
    settle(&mut screen.app);
    assert_eq!(
        screen.state(),
        PopoverState::Open,
        "the lift closes nothing"
    );
    assert_eq!(
        screen.app.world().get_resource::<Activations>().unwrap().0,
        0
    );
}

#[test]
fn a_tap_and_a_finger_that_moves_open_nothing() {
    let mut screen = screen();
    let node = screen.plain_node();
    press(&mut screen.app, node, FINGER, PointerButton::Primary);
    lift(&mut screen.app, node, FINGER, PointerButton::Primary);
    for _ in 0..7 {
        screen.app.update();
    }
    assert_eq!(screen.state(), PopoverState::Closed, "a tap");

    press(&mut screen.app, node, FINGER, PointerButton::Primary);
    screen.app.world_mut().trigger(PointerDrag {
        entity: node,
        pointer: pointer(FINGER, AT),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 8.0),
        delta: Vec2::new(0.0, 8.0),
    });
    for _ in 0..7 {
        screen.app.update();
    }
    assert_eq!(screen.state(), PopoverState::Closed, "a moving finger");
}

#[test]
fn the_menu_wins_from_a_tooltip() {
    let mut screen = screen();
    let node = screen.plain_node();
    screen
        .app
        .world_mut()
        .entity_mut(node)
        .insert(Tooltip::new("Tip"));
    hold(&mut screen.app, node);
    assert_eq!(screen.state(), PopoverState::Open);
    let mut popups = screen.app.world_mut().query::<&TooltipPopup>();
    assert_eq!(popups.iter(screen.app.world()).count(), 0);
}

#[test]
fn a_secondary_click_on_a_list_row_opens_it_for_the_item_and_picks_nothing() {
    let mut screen = screen();
    let (list, rows) = screen.list();
    let item = item_of(&screen.app, rows[1]);
    secondary_click(&mut screen.app, rows[1]);
    assert_eq!(screen.state(), PopoverState::Open);
    assert_eq!(screen.target(), Some((list, Some(item))));
    assert!(selected_items(&screen.app, list).is_empty());
}

#[test]
fn a_held_finger_on_a_list_row_picks_nothing() {
    let mut screen = screen();
    let (list, rows) = screen.list();
    let item = item_of(&screen.app, rows[2]);
    hold(&mut screen.app, rows[2]);
    lift(&mut screen.app, rows[2], FINGER, PointerButton::Primary);
    settle(&mut screen.app);
    assert_eq!(screen.target(), Some((list, Some(item))));
    assert!(selected_items(&screen.app, list).is_empty());
}

#[test]
fn the_menu_key_and_shift_f10_open_it_at_the_active_row_of_a_list() {
    let mut screen = screen();
    let (list, rows) = screen.list();
    focus(&mut screen.app, list);
    press_key_on(&mut screen.app, KeyCode::ArrowDown);
    let active = screen.app.world().get::<ActiveDescendant>(list).unwrap().0;
    let item = item_of(&screen.app, active.unwrap());
    assert!(rows.contains(&active.unwrap()));
    press_key_on(&mut screen.app, KeyCode::ContextMenu);
    settle(&mut screen.app);
    assert_eq!(screen.state(), PopoverState::Open);
    assert_eq!(screen.target(), Some((list, Some(item))));

    screen.close();
    focus(&mut screen.app, list);
    press_key_on(&mut screen.app, KeyCode::F10);
    assert_eq!(screen.state(), PopoverState::Closed, "F10 alone");
    shift_f10(&mut screen.app);
    assert_eq!(screen.state(), PopoverState::Open);
}

#[test]
fn shift_f10_opens_it_below_the_focused_node() {
    let mut screen = screen();
    let node = screen.plain_node();
    lay_out(&mut screen.app, node, Vec2::new(40.0, 20.0), Vec2::ZERO);
    screen
        .app
        .world_mut()
        .entity_mut(node)
        .insert(UiGlobalTransform::from_xy(100.0, 50.0));
    focus(&mut screen.app, node);
    shift_f10(&mut screen.app);
    assert_eq!(screen.target(), Some((node, None)));
    assert_eq!(screen.top_left(), (Val::Px(80.0), Val::Px(60.0)));
}

#[test]
fn a_row_of_a_scrolled_virtual_list_gives_its_own_item() {
    let mut screen = screen();
    let (area, list) = screen.virtual_list();
    screen
        .app
        .world_mut()
        .get_mut::<ScrollPosition>(area)
        .unwrap()
        .0 = Vec2::new(0.0, 1400.0);
    // The scroll is no scroll under an open menu.
    settle(&mut screen.app);

    let item = screen.virtual_item(list, 50);
    let row = screen.virtual_row(50);
    secondary_click(&mut screen.app, row);
    assert_eq!(screen.state(), PopoverState::Open);
    assert_eq!(screen.target(), Some((list, item)));
    assert!(selected_items(&screen.app, list).is_empty());

    screen.close();
    hold(&mut screen.app, row);
    lift(&mut screen.app, row, FINGER, PointerButton::Primary);
    settle(&mut screen.app);
    assert_eq!(screen.target(), Some((list, item)));
    assert!(selected_items(&screen.app, list).is_empty());
}

#[test]
fn a_header_row_of_a_virtual_list_gives_no_item() {
    let mut screen = screen();
    let (_, list) = screen.virtual_list();
    screen
        .app
        .world_mut()
        .entity_mut(list)
        .insert(VirtualListHeaders::new(RowHeight::new(28.0).unwrap(), [0]));
    settle(&mut screen.app);
    let header = screen.virtual_row(0);
    let inside = screen
        .app
        .world_mut()
        .spawn((Node::default(), ChildOf(header)))
        .id();
    for node in [header, inside] {
        secondary_click(&mut screen.app, node);
        assert_eq!(screen.state(), PopoverState::Open);
        assert_eq!(screen.target(), Some((list, None)), "click");
        screen.close();
        hold(&mut screen.app, node);
        lift(&mut screen.app, node, FINGER, PointerButton::Primary);
        settle(&mut screen.app);
        assert_eq!(screen.state(), PopoverState::Open);
        assert_eq!(screen.target(), Some((list, None)), "long press");
        screen.close();
    }

    let item = screen.virtual_item(list, 1);
    let row = screen.virtual_row(1);
    secondary_click(&mut screen.app, row);
    assert_eq!(screen.target(), Some((list, item)), "the row below");
}

#[test]
fn a_held_finger_on_a_tab_opens_the_menu_and_selects_no_tab() {
    let mut screen = screen();
    let bar = spawn_tab_bar(
        &mut screen.app,
        Selection::builder()
            .one()
            .build_with_items(["First", "Second"].map(|s| Item::new(s.to_string()))),
    );
    screen
        .app
        .world_mut()
        .entity_mut(bar)
        .insert(ContextMenu::new(screen.menu));
    settle(&mut screen.app);
    let second = tabs_of(&screen.app, bar)[1];
    hold(&mut screen.app, second);
    lift(&mut screen.app, second, FINGER, PointerButton::Primary);
    settle(&mut screen.app);
    assert_eq!(screen.state(), PopoverState::Open);
    let first = selected_items(&screen.app, bar);
    assert_eq!(
        first,
        [screen
            .app
            .world()
            .get::<ItemValues>(bar)
            .unwrap()
            .iter()
            .next()
            .unwrap()]
    );

    screen.close();
    press(&mut screen.app, second, FINGER, PointerButton::Primary);
    lift(&mut screen.app, second, FINGER, PointerButton::Primary);
    settle(&mut screen.app);
    assert_ne!(selected_items(&screen.app, bar), first, "a tap selects");
}

/// Picking sends an event to each node under the pointer, a row and its list, in either order.
#[test]
fn the_row_wins_from_the_list_it_lies_on_whichever_is_heard_first() {
    let mut screen = screen();
    let (list, rows) = screen.list();
    let item = item_of(&screen.app, rows[1]);
    for order in [[rows[1], list], [list, rows[1]]] {
        for node in order {
            screen.app.world_mut().trigger(PointerClick {
                entity: node,
                pointer: pointer(PointerId::Mouse, AT),
                count: 1,
                button: PointerButton::Secondary,
                hit: hit(),
                duration: Duration::ZERO,
            });
        }
        settle(&mut screen.app);
        assert_eq!(screen.target(), Some((list, Some(item))), "click");
        screen.close();

        for node in order {
            screen.app.world_mut().trigger(PointerPress {
                entity: node,
                pointer: pointer(FINGER, AT),
                count: 1,
                button: PointerButton::Primary,
                hit: hit(),
            });
        }
        for _ in 0..7 {
            screen.app.update();
        }
        assert_eq!(screen.target(), Some((list, Some(item))), "long press");
        screen.close();
        for node in order {
            lift(&mut screen.app, node, FINGER, PointerButton::Primary);
        }
    }
}

#[test]
fn a_press_and_a_lift_in_one_frame_leave_no_long_press_waiting() {
    let mut screen = screen();
    let button = screen
        .app
        .world_mut()
        .spawn((
            PushButton::from_label("Go"),
            ContextMenu::new(screen.menu),
            ChildOf(screen.root),
        ))
        .id();
    settle(&mut screen.app);

    // A new finger was over nothing the frame before, so this release reaches no node.
    hover(&mut screen.app, &[(FINGER, button)]);
    tap_in_one_frame(&mut screen.app, FINGER);
    hold_still(&mut screen.app);
    assert_eq!(screen.state(), PopoverState::Closed);
}

#[test]
fn a_tap_in_one_frame_on_a_plain_node_opens_no_menu() {
    for end in [
        PointerAction::Release(PointerButton::Primary),
        PointerAction::Cancel,
    ] {
        let mut screen = screen();
        let node = screen.plain_node();
        hover(&mut screen.app, &[(FINGER, node)]);
        for action in [PointerAction::Press(PointerButton::Primary), end] {
            let input = PointerInput::new(FINGER, pointer_location(), action);
            screen.app.world_mut().write_message(input);
        }
        screen.app.update();
        hover(&mut screen.app, &[]);
        hold_still(&mut screen.app);
        assert_eq!(screen.state(), PopoverState::Closed, "{end:?}");
    }
}

#[test]
fn a_long_press_that_opens_the_menu_activates_no_button_beside_its_node() {
    for reversed in [false, true] {
        let mut screen = screen();
        let node = screen.plain_node();
        screen.app.init_resource::<Activations>();
        let button = screen
            .app
            .world_mut()
            .spawn((PushButton::from_label("behind"), ChildOf(screen.root)))
            .observe(|_: On<Activate>, mut count: ResMut<Activations>| count.0 += 1)
            .id();
        settle(&mut screen.app);
        let mut under = [node, button];
        if reversed {
            under.reverse();
        }
        // One press reaches both in the same frame, as picking sends it.
        for entity in under {
            screen.app.world_mut().trigger(PointerPress {
                entity,
                pointer: pointer(FINGER, AT),
                count: 1,
                button: PointerButton::Primary,
                hit: hit(),
            });
        }
        for _ in 0..7 {
            screen.app.update();
        }
        assert_eq!(screen.state(), PopoverState::Open, "reversed: {reversed}");
        for entity in under {
            lift(&mut screen.app, entity, FINGER, PointerButton::Primary);
        }
        let taps = screen.app.world().get_resource::<Activations>().unwrap().0;
        assert_eq!(taps, 0, "reversed: {reversed}");
    }
}

fn assert_menu_took_the_slider(screen: &Screen, slider: Entity, case: &str) {
    assert_eq!(screen.state(), PopoverState::Open, "{case}");
    assert_eq!(value_of_slider(&screen.app, slider).to_bits(), 0, "{case}");
    assert!(!is_dragged(&screen.app, slider), "{case}");
    assert!(
        !screen.app.world().entity(slider).contains::<Pressed>(),
        "{case}"
    );
}

#[test]
fn a_menu_opened_by_a_long_press_takes_the_drag_of_a_slider_on_or_in_its_node() {
    for on_node in [false, true] {
        for on_thumb in [false, true] {
            for wobble in [0.0, 3.0] {
                let case = format!("on: {on_node}, thumb: {on_thumb}, wobble: {wobble}");
                let mut screen = screen();
                let parent = if on_node {
                    screen.root
                } else {
                    screen.plain_node()
                };
                let (slider, thumb) = touch_slider(&mut screen.app, ChildOf(parent));
                if on_node {
                    let menu = ContextMenu::new(screen.menu);
                    screen.app.world_mut().entity_mut(slider).insert(menu);
                }
                screen.app.init_resource::<Changes>();
                screen.app.world_mut().entity_mut(slider).observe(
                    |change: On<ValueChange<f32>>, mut changes: ResMut<Changes>| {
                        changes.0.push((change.value, change.is_final));
                    },
                );
                let under = [if on_thumb { thumb } else { slider }];
                let at = Vec2::new(40.0, 0.0);
                finger_down(&mut screen.app, &under, at);
                let moved = at + Vec2::new(wobble, 0.0);
                if wobble > 0.0 {
                    finger_moves(&mut screen.app, &under, at, moved);
                }
                hold_still(&mut screen.app);
                assert_menu_took_the_slider(&screen, slider, &case);
                let changes = &screen.app.world().get_resource::<Changes>().unwrap().0;
                if let Some(&last) = changes.last() {
                    assert_eq!(last, (0.0, true), "{case}: {changes:?}");
                } else {
                    assert!(on_thumb && wobble == 0.0, "{case}");
                }

                let to = Vec2::new(-60.0, 0.0);
                finger_moves(&mut screen.app, &under, moved, to);
                finger_moves(&mut screen.app, &under, to, at);
                assert_menu_took_the_slider(&screen, slider, &case);
                finger_up(&mut screen.app, &under, at);

                screen.close();
                finger_down(&mut screen.app, &under, at);
                finger_moves(&mut screen.app, &under, at, to);
                assert!(is_dragged(&screen.app, slider), "{case}: a new press");
            }
        }
    }
}

#[derive(Resource, Default)]
struct Changes(Vec<(f32, bool)>);

#[test]
fn a_menu_opened_by_a_long_press_takes_the_scrub_of_a_stepper_on_or_in_its_node() {
    for on_node in [false, true] {
        let case = format!("on the node: {on_node}");
        let mut screen = screen();
        let parent = if on_node {
            screen.root
        } else {
            screen.plain_node()
        };
        let stepper = screen
            .app
            .world_mut()
            .spawn((
                NumericStepper::default(),
                Value::new_u8(1, 0, 9, 1).unwrap(),
                ChildOf(parent),
            ))
            .id();
        settle(&mut screen.app);
        if on_node {
            let menu = ContextMenu::new(screen.menu);
            screen.app.world_mut().entity_mut(stepper).insert(menu);
        }
        // Narrow, so a wobble that does not end the long press scrubs.
        give_width(&mut screen.app, stepper);
        screen
            .app
            .world_mut()
            .get_mut::<ComputedNode>(stepper)
            .unwrap()
            .size
            .x = 10.0;
        let children = screen.app.world().get::<Children>(stepper).unwrap();
        let label = children
            .iter()
            .find(|&child| screen.app.world().get::<Text>(child).is_some())
            .unwrap();
        let number = |app: &App| app.world().get::<Value>(stepper).unwrap().as_u8();

        finger_down(&mut screen.app, &[label], Vec2::ZERO);
        let wobble = Vec2::new(3.0, 0.0);
        finger_moves(&mut screen.app, &[label], Vec2::ZERO, wobble);
        assert_eq!(number(&screen.app), Some(4), "{case}");
        hold_still(&mut screen.app);
        assert_eq!(screen.state(), PopoverState::Open, "{case}");
        assert_eq!(number(&screen.app), Some(1), "{case}");
        finger_moves(&mut screen.app, &[label], wobble, Vec2::new(8.0, 0.0));
        assert_eq!(number(&screen.app), Some(1), "{case}");
    }
}

#[test]
fn a_menu_opened_by_a_long_press_takes_the_drag_of_a_scroll_bar_in_its_node() {
    for on_thumb in [false, true] {
        let case = format!("on the thumb: {on_thumb}");
        let mut screen = screen();
        let node = screen.plain_node();
        let (bar, thumb, contents, owner) = bar_behind(&mut screen.app);
        screen
            .app
            .world_mut()
            .entity_mut(owner)
            .insert(ChildOf(node));
        let under = [if on_thumb { thumb } else { bar }];
        let at = Vec2::new(0.0, 40.0);
        finger_down(&mut screen.app, &under, at);
        hold_still(&mut screen.app);
        assert_eq!(screen.state(), PopoverState::Open, "{case}");
        assert_eq!(scroll_of(&screen.app, contents).y, 100.0, "{case}");

        let to = Vec2::new(0.0, -10.0);
        finger_moves(&mut screen.app, &under, at, to);
        finger_moves(&mut screen.app, &under, to, Vec2::new(0.0, -40.0));
        assert_eq!(scroll_of(&screen.app, contents).y, 100.0, "{case}");
        let drag = screen.app.world().get::<ScrollbarDragState>(thumb).unwrap();
        assert!(!drag.dragging, "{case}");
        finger_up(&mut screen.app, &under, Vec2::new(0.0, -40.0));

        screen.close();
        let thumb_under = [thumb];
        finger_down(&mut screen.app, &thumb_under, at);
        finger_moves(&mut screen.app, &thumb_under, at, to);
        assert!(
            scroll_of(&screen.app, contents).y < 100.0,
            "{case}: a new press"
        );
    }
}

#[test]
fn a_second_finger_that_long_presses_a_held_scroll_thumb_leaves_its_drag_to_the_first() {
    let mut screen = screen();
    let node = screen.plain_node();
    let (_, thumb, contents, owner) = bar_behind(&mut screen.app);
    screen
        .app
        .world_mut()
        .entity_mut(owner)
        .insert(ChildOf(node));
    let at = |y| Vec2::new(0.0, y);
    finger_down(&mut screen.app, &[thumb], at(0.0));
    finger_moves(&mut screen.app, &[thumb], at(0.0), at(5.0));
    let dragged_to = scroll_of(&screen.app, contents).y;

    let second = |app: &mut App, y, action| {
        numbered_finger(app, 2, &[thumb], at(y), action);
    };
    let press = PointerAction::Press(PointerButton::Primary);
    second(&mut screen.app, 5.0, press);
    hold_still(&mut screen.app);
    let action = PointerAction::Move { delta: at(1.0) };
    second(&mut screen.app, 6.0, action);

    finger_moves(&mut screen.app, &[thumb], at(5.0), at(15.0));
    assert!(scroll_of(&screen.app, contents).y > dragged_to);
}
