//! Scenario tests of `Combo`.

use bevy::ecs::system::RunSystemOnce;

use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, Selected, UiGlobalTransform};
use bevy::ui_widgets::ActiveDescendant;
use bevy::window::{PrimaryWindow, WindowResized};
use bevy_pluim::combo::{Combo, ComboButton, ComboRefs, ComboState};
use bevy_pluim::context_menu::ContextMenu;
use bevy_pluim::list::ItemView;
use bevy_pluim::menu::{Menu, MenuEntry, MenuEntryView};
use bevy_pluim::popover::{Popover, PopoverState};
use bevy_pluim::select::{Item, ItemValues, Selection, SelectionParam};
use bevy_stagecraft::{Check, DEFAULT_WINDOW_SIZE, Scenario, Step, Target, WidgetRole};

use crate::common::{spawn_camera_and_root, widgets_app};
use crate::widgets_check::WidgetsCheck;
use crate::{
    ComboKind, LETTERS, ResizedCombo, a_capped_popup_moves_above_once_it_fits_there, edges,
    full_popup_height, image_target_app, item_views, play, send_key, settle,
};

fn picking_several_in_a_combo() -> Scenario {
    let combo_is =
        |state| Check::component::<ComboState>(Target::name("multi combo"), "").eq(state);
    let item = |label: &str| {
        Target::within(
            Target::name("multi combo"),
            Target::role(WidgetRole::ListItem, label),
        )
    };
    Scenario::new("picks in a combo over several items leave it open")
        .setup(|world| {
            let root = spawn_camera_and_root(world);
            world.spawn((
                Combo,
                Name::new("multi combo"),
                Selection::builder()
                    .zero_or_more()
                    .build_with_items(LETTERS.map(Item::new)),
                ChildOf(root),
            ));
        })
        .steps([
            Step::wait(2),
            Step::move_to(Target::within(
                Target::name("multi combo"),
                Target::component::<ComboButton>(),
            )),
            Step::click(),
            Step::check(combo_is(ComboState::Open)),
            Step::move_to(item("a")),
            Step::click(),
            Step::move_to(item("c")),
            Step::click(),
            Step::check(combo_is(ComboState::Open)),
            Step::check(Check::app(WidgetsCheck::Selected {
                of: Target::name("multi combo"),
                items: vec!["a".to_owned(), "c".to_owned()],
            })),
            Step::move_to(Target::screen(Vec2::new(900.0, 500.0))),
            Step::click(),
            Step::check(combo_is(ComboState::Closed)),
        ])
}

#[test]
fn picks_in_a_combo_over_several_items_leave_it_open_in_a_window_and_in_an_image() {
    let report = play(&picking_several_in_a_combo());
    assert!(report.passed(), "{:#?}", report.failures());
    let report = picking_several_in_a_combo().run_in(&mut image_target_app());
    assert!(report.passed(), "{:#?}", report.failures());
}

/// A [`Combo`] `left` pixels into an 800 pixel wide window.
struct SizedCombo {
    app: App,
    combo: Entity,
    list: Entity,
    button: Entity,
}

impl SizedCombo {
    fn open<const N: usize>(left: f32, width: f32, options: [&'static str; N]) -> Self {
        let mut app = widgets_app();
        let root = spawn_camera_and_root(app.world_mut());
        let world = app.world_mut();
        let (window, mut primary) = world
            .query_filtered::<(Entity, &mut Window), With<PrimaryWindow>>()
            .single_mut(world)
            .unwrap();
        primary.resolution.set(800.0, 600.0);
        world.write_message(WindowResized {
            window,
            width: 800.0,
            height: 600.0,
        });
        let combo = world
            .spawn((
                Combo,
                Node {
                    margin: UiRect::left(px(left)),
                    width: px(width),
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                Selection::builder()
                    .zero_or_one()
                    .build_with_items(options.map(|option| Item::new(option.to_string()))),
                ChildOf(root),
            ))
            .id();
        app.update();
        app.update();
        let refs = *app.world().get::<ComboRefs>(combo).unwrap();
        let mut scene = Self {
            app,
            combo,
            list: refs.list(),
            button: refs.button(),
        };
        scene
            .app
            .world_mut()
            .entity_mut(combo)
            .insert(ComboState::Open);
        scene.settle();
        scene
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.app.update();
        }
    }

    fn set_width(&mut self, width: f32) {
        let mut node = self.app.world_mut().get_mut::<Node>(self.combo).unwrap();
        node.width = px(width);
        self.settle();
    }

    /// The left and right of a node in logical pixels.
    fn sides(&self, node: Entity) -> (f32, f32) {
        let world = self.app.world();
        let computed = world.get::<ComputedNode>(node).unwrap();
        let center = world.get::<UiGlobalTransform>(node).unwrap().translation.x;
        let half = computed.size().x / 2.0;
        let scale = computed.inverse_scale_factor();
        ((center - half) * scale, (center + half) * scale)
    }

    fn width(&self, node: Entity) -> f32 {
        let (left, right) = self.sides(node);
        right - left
    }

    fn rows(&self) -> Vec<Entity> {
        let world = self.app.world();
        world
            .get::<Children>(self.list)
            .unwrap()
            .iter()
            .filter(|child| world.get::<ItemView>(*child).is_some())
            .collect()
    }

    fn assert_rows_fill_the_popup(&self) {
        let computed = self.app.world().get::<ComputedNode>(self.list).unwrap();
        let insets = (computed.border.min_inset.x
            + computed.border.max_inset.x
            + computed.padding.min_inset.x
            + computed.padding.max_inset.x)
            * computed.inverse_scale_factor();
        let inner = self.width(self.list) - insets;
        let rows = self.rows();
        assert!(!rows.is_empty());
        for row in rows {
            let width = self.width(row);
            assert!((width - inner).abs() < 1.0, "row {width} of {inner}");
        }
    }
}

#[test]
fn a_combo_popup_with_short_options_is_as_wide_as_its_button() {
    let scene = SizedCombo::open(20.0, 200.0, ["a", "b", "c"]);
    assert_eq!(scene.sides(scene.list), scene.sides(scene.button));
    scene.assert_rows_fill_the_popup();
}

#[test]
fn a_combo_popup_with_a_long_option_is_wider_than_its_button() {
    let long = "An option far too long to fit under a narrow button";
    let scene = SizedCombo::open(20.0, 100.0, ["a", long]);
    let (popup, button) = (scene.sides(scene.list), scene.sides(scene.button));
    assert!(popup.1 - popup.0 > 200.0, "popup: {popup:?}");
    assert!((popup.0 - button.0).abs() < 1.0, "{popup:?} {button:?}");
    scene.assert_rows_fill_the_popup();
}

#[test]
fn a_combo_popup_as_wide_as_its_button_stays_inside_the_window_at_the_right_edge() {
    let scene = SizedCombo::open(600.0, 200.0, ["a", "b", "c"]);
    let (left, right) = scene.sides(scene.list);
    assert!((right - left - 200.0).abs() < 1.0, "{left} {right}");
    assert!(right <= 790.5 && left >= 10.0, "{left} {right}");
}

#[test]
fn a_combo_popup_widening_at_the_right_edge_never_leaves_the_window() {
    let mut scene = SizedCombo::open(600.0, 100.0, ["a", "b", "c"]);
    let mut node = scene.app.world_mut().get_mut::<Node>(scene.combo).unwrap();
    node.width = px(200);
    for frame in 0..4 {
        scene.app.update();
        let (left, right) = scene.sides(scene.list);
        assert!(right <= 790.5, "frame {frame}: {left} {right}");
    }
}

#[test]
fn an_open_combo_popup_follows_the_width_of_its_button() {
    let mut scene = SizedCombo::open(20.0, 200.0, ["a", "b", "c"]);
    for width in [320.0, 120.0] {
        scene.set_width(width);
        assert!((scene.width(scene.list) - width).abs() < 1.0, "{width}");
        scene.assert_rows_fill_the_popup();
    }
}

#[test]
fn a_capped_combo_popup_moves_above_once_the_window_has_grown() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Plain, false);
}

#[test]
fn a_combo_popup_opens_above_after_being_capped_while_open_before() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Plain, true);
}

/// A capped popup, then a window with `spare` more room below the button than the whole popup needs.
fn barely_fitting_below(kind: ComboKind, spare: f32) -> (ResizedCombo, f32) {
    let full = full_popup_height(kind);
    let top = full + 60.0;
    let mut scene = ResizedCombo::new(kind, 220.0, 0.0);
    scene.set_state(ComboState::Open);
    scene.resize(2000.0, top);
    let button_bottom = scene.edges(scene.button).1;
    scene.resize(220.0, 0.0);
    // The palette popup hangs 3 px off its button; the window keeps a 10 px margin below a popup.
    let gap = if matches!(kind, ComboKind::Palette) {
        3.0
    } else {
        0.0
    };
    scene.resize(button_bottom + gap + full + 10.0 + spare, top);
    (scene, full)
}

#[test]
fn a_capped_popup_moves_above_when_it_is_barely_too_tall_for_below() {
    for kind in [ComboKind::Plain, ComboKind::Filter, ComboKind::Palette] {
        let (scene, full) = barely_fitting_below(kind, -1.0);
        scene.assert_whole_above(full);
    }
}

#[test]
fn a_capped_popup_stays_below_when_it_just_fits_there() {
    for kind in [ComboKind::Plain, ComboKind::Filter, ComboKind::Palette] {
        let (scene, full) = barely_fitting_below(kind, 0.0);
        scene.assert_below();
        let (top, bottom) = scene.edges(scene.popup);
        assert!(
            (bottom - top - full).abs() < 0.5,
            "{kind:?}: {top} {bottom}"
        );
    }
}

/// Shrinking by a pixel leaves the popup capped by less than its borders.
#[test]
fn a_popup_capped_by_one_pixel_moves_above() {
    for kind in [ComboKind::Plain, ComboKind::Filter, ComboKind::Palette] {
        let (mut scene, full) = barely_fitting_below(kind, 0.0);
        let window_height = scene.window_height() - 1.0;
        scene.resize(window_height, full + 60.0);
        scene.assert_whole_above(full);
    }
}

#[test]
fn a_scrolled_capped_combo_popup_keeps_its_height_once_the_window_has_grown() {
    for kind in [ComboKind::Plain, ComboKind::Filter] {
        let full = full_popup_height(kind);
        let top = full + 60.0;
        let mut scene = ResizedCombo::new(kind, 220.0, 0.0);
        scene.set_state(ComboState::Open);
        scene.scroll_to_end();
        scene.resize(2000.0, top);
        let button_bottom = scene.edges(scene.button).1;
        scene.resize(220.0, 0.0);
        scene.scroll_to_end();
        scene.resize(button_bottom + 10.0 + full, top);
        scene.assert_below();
    }
}

/// A combo of 200 options whose option 150 was selected while it was closed.
fn long_combo_app() -> (App, Entity) {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Node {
                margin: UiRect::top(px(300)),
                width: px(200),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            Selection::builder()
                .zero_or_one()
                .build_with_items((0..200).map(|n| Item::new(format!("Option {n}")))),
            ChildOf(root),
        ))
        .id();
    settle(&mut app);

    // Picked while closed, far below the first page of the popup.
    let item = app
        .world()
        .get::<ItemValues>(combo)
        .unwrap()
        .iter()
        .nth(150)
        .unwrap();
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(combo, |selection| selection.set_selection([item]));
        })
        .unwrap();
    (app, combo)
}

#[test]
fn a_long_combo_first_shows_its_popup_in_place_with_the_selected_row_in_view() {
    let (mut app, combo) = long_combo_app();
    let list = app.world().get::<ComboRefs>(combo).unwrap().list();
    assert!(item_views(&app, list).is_empty());
    for opening in 0..2 {
        app.world_mut().entity_mut(combo).insert(ComboState::Open);
        let shown = |app: &App| app.world().get::<InheritedVisibility>(list).unwrap().get();
        let mut frames = 0;
        while !shown(&app) {
            frames += 1;
            assert!(frames <= 3, "the popup never showed");
            app.update();
        }
        let rows = item_views(&app, list);
        assert_eq!(rows.len(), 200, "opening {opening}");
        assert!(app.world().entity(rows[150]).contains::<Selected>());
        let (popup, row) = (edges(&app, list), edges(&app, rows[150]));
        assert!(
            popup.0 >= 9.0 && popup.1 <= DEFAULT_WINDOW_SIZE.1 as f32 - 9.0,
            "in the window: {popup:?}"
        );
        assert!(
            row.0 >= popup.0 && row.1 <= popup.1,
            "in view: {row:?} {popup:?}"
        );
        settle(&mut app);
        assert_eq!(edges(&app, list), popup, "it moved after showing");
        assert_eq!(edges(&app, rows[150]), row, "it scrolled after showing");

        app.world_mut().entity_mut(combo).insert(ComboState::Closed);
        settle(&mut app);
        assert!(item_views(&app, list).is_empty());
    }
}

#[test]
fn a_long_combo_popup_scrolls_its_last_row_inside_its_border() {
    let (mut app, combo) = long_combo_app();
    let list = app.world().get::<ComboRefs>(combo).unwrap().list();
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    settle(&mut app);
    let rows = item_views(&app, list);
    let inside = |app: &App| {
        let computed = app.world().get::<ComputedNode>(list).unwrap();
        computed
            .border
            .max_inset
            .y
            .mul_add(-computed.inverse_scale_factor(), edges(app, list).1)
    };

    send_key(&mut app, KeyCode::End, ButtonState::Pressed, false);
    send_key(&mut app, KeyCode::End, ButtonState::Released, false);
    settle(&mut app);
    let bottom = edges(&app, rows[199]).1;
    assert!(bottom <= inside(&app) + 0.1, "{bottom} {}", inside(&app));
}

#[test]
fn a_key_right_after_opening_a_long_combo_keeps_the_active_row_in_view() {
    // The key arrives in the frame of the opening, and in each of the two after it.
    for frames_before_key in 0..3 {
        let (mut app, combo) = long_combo_app();
        let list = app.world().get::<ComboRefs>(combo).unwrap().list();
        for opening in 0..2 {
            app.world_mut().entity_mut(combo).insert(ComboState::Open);
            for _ in 0..frames_before_key {
                app.update();
            }
            send_key(&mut app, KeyCode::ArrowDown, ButtonState::Pressed, false);
            send_key(&mut app, KeyCode::ArrowDown, ButtonState::Released, false);
            settle(&mut app);
            let rows = item_views(&app, list);
            assert_eq!(
                app.world().get::<ActiveDescendant>(list).unwrap().0,
                Some(rows[151]),
                "{frames_before_key} {opening}"
            );
            let (popup, row) = (edges(&app, list), edges(&app, rows[151]));
            assert!(
                row.0 >= popup.0 && row.1 <= popup.1,
                "{frames_before_key} {opening}: {row:?} {popup:?}"
            );
            app.world_mut().entity_mut(combo).insert(ComboState::Closed);
            settle(&mut app);
        }
    }
}

/// A combo whose rows open a context menu in a popover under the root, as any popover is spawned.
fn a_context_menu_on_the_rows_of_a_combo(steps: impl IntoIterator<Item = Step>) -> Scenario {
    Scenario::new("a context menu on a combo row keeps the combo open")
        .setup(|world| {
            let root = spawn_camera_and_root(world);
            let anchor = world.spawn((Node::default(), ChildOf(root))).id();
            let popover = world
                .spawn((
                    Popover::new(anchor),
                    PopoverState::Closed,
                    Name::new("popover"),
                    ChildOf(root),
                ))
                .id();
            let menu = world
                .spawn((
                    Menu,
                    Name::new("menu"),
                    Selection::builder()
                        .zero_or_one()
                        .build_with_items(["Rename", "Delete"].map(|label| Item {
                            data: MenuEntry::new(label),
                        })),
                    ChildOf(popover),
                ))
                .id();
            world.add_observer(
                move |insert: On<Insert<ItemView>>,
                      menus: Query<(), With<MenuEntryView>>,
                      mut commands: Commands| {
                    let row = insert.event_target();
                    if !menus.contains(row) {
                        commands.entity(row).insert(ContextMenu::new(menu));
                    }
                },
            );
            world.spawn((
                Combo,
                Name::new("combo"),
                Selection::builder()
                    .zero_or_one()
                    .build_with_items(LETTERS.map(Item::new)),
                ChildOf(root),
            ));
        })
        .steps(
            [
                Step::wait(2),
                Step::move_to(Target::within(
                    Target::name("combo"),
                    Target::component::<ComboButton>(),
                )),
                Step::click(),
                Step::wait(3),
            ]
            .into_iter()
            .chain(steps),
        )
}

fn combo_row(label: &str) -> Target {
    Target::within(
        Target::name("combo"),
        Target::role(WidgetRole::ListItem, label),
    )
}

fn first_entry() -> Target {
    Target::nth(
        0,
        Target::within(Target::name("menu"), Target::component::<MenuEntryView>()),
    )
}

fn states(combo: ComboState, popover: PopoverState) -> [Step; 3] {
    [
        Step::wait(3),
        Step::check(Check::component::<ComboState>(Target::name("combo"), "").eq(combo)),
        Step::check(Check::component::<PopoverState>(Target::name("popover"), "").eq(popover)),
    ]
}

#[test]
fn a_press_in_a_context_menu_from_a_combo_row_keeps_the_combo_open() {
    let open = [
        Step::move_to(combo_row("b")),
        Step::Click(MouseButton::Right),
    ];
    let mut steps = Vec::new();
    // Picking an entry.
    steps.extend(open.clone());
    steps.extend(states(ComboState::Open, PopoverState::Open));
    steps.extend([Step::move_to(first_entry()), Step::click()]);
    steps.extend(states(ComboState::Open, PopoverState::Closed));
    // Escape.
    steps.extend(open.clone());
    steps.extend(states(ComboState::Open, PopoverState::Open));
    steps.push(Step::tap(KeyCode::Escape));
    steps.extend(states(ComboState::Open, PopoverState::Closed));
    // A press elsewhere in the combo popup closes only the menu.
    steps.extend(open);
    steps.extend([Step::move_to(combo_row("a")), Step::click()]);
    steps.extend(states(ComboState::Closed, PopoverState::Closed));
    let report = play(&a_context_menu_on_the_rows_of_a_combo(steps));
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn a_press_outside_a_context_menu_and_its_combo_closes_both() {
    let mut steps = vec![
        Step::move_to(combo_row("b")),
        Step::Click(MouseButton::Right),
    ];
    steps.extend(states(ComboState::Open, PopoverState::Open));
    steps.extend([
        Step::move_to(Target::screen(Vec2::new(900.0, 500.0))),
        Step::click(),
    ]);
    steps.extend(states(ComboState::Closed, PopoverState::Closed));
    let report = play(&a_context_menu_on_the_rows_of_a_combo(steps));
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn tab_out_of_a_context_menu_closes_the_combo_it_was_opened_from() {
    let mut steps = vec![
        Step::move_to(combo_row("b")),
        Step::Click(MouseButton::Right),
    ];
    steps.extend(states(ComboState::Open, PopoverState::Open));
    steps.push(Step::tap(KeyCode::Tab));
    steps.extend(states(ComboState::Closed, PopoverState::Closed));
    let report = play(&a_context_menu_on_the_rows_of_a_combo(steps));
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn a_finger_and_the_menu_key_open_a_context_menu_on_a_combo_row() {
    // A long press, then a tap on an entry.
    let mut steps = vec![
        Step::touch_down(combo_row("b")),
        Step::wait(60),
        Step::touch_up(),
    ];
    steps.extend(states(ComboState::Open, PopoverState::Open));
    steps.push(Step::touch_tap(first_entry()));
    steps.extend(states(ComboState::Open, PopoverState::Closed));
    // The menu key on the active row of the focused list, then Enter.
    steps.extend([
        Step::tap(KeyCode::ArrowDown),
        Step::wait(2),
        Step::tap(KeyCode::ContextMenu),
    ]);
    steps.extend(states(ComboState::Open, PopoverState::Open));
    steps.push(Step::tap(KeyCode::Enter));
    steps.extend(states(ComboState::Open, PopoverState::Closed));
    let report = play(&a_context_menu_on_the_rows_of_a_combo(steps));
    assert!(report.passed(), "{:#?}", report.failures());
}
