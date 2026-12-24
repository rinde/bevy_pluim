//! Scenario tests: `bevy_stagecraft` drives this crate's widgets with
//! scripted pointer input in a headless app, and checks what they did.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "tests may abort loudly with a case-specific diagnostic"
)]

mod common;
mod widgets_check;
mod widgets_setup;

use bevy::color::palettes::tailwind::{BLUE_500, GREEN_500, RED_500};
use bevy::ecs::schedule::{InternedScheduleLabel, ScheduleLabel, SingleThreadedExecutor};
use bevy::ecs::system::RunSystemOnce;
use bevy::text::EditableText;
use std::path::Path;

use bevy::a11y::AccessibilityNode;
use bevy::camera::{CameraUpdateSystems, NormalizedRenderTarget, RenderTarget};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input_focus::directional_navigation::{AutoNavigationConfig, DirectionalNavigationMap};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus, InputFocusVisible};
use bevy::math::CompassOctant;
use bevy::picking::input::PointerInputSettings;
use bevy::picking::pointer::{
    Location, PointerAction, PointerButton, PointerId, PointerInput, PointerLocation,
};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::ui::auto_directional_navigation::{AutoDirectionalNavigation, AutoDirectionalNavigator};
use bevy::ui::{
    CalculatedClip, ComputedNode, InteractionDisabled, IsDefaultUiCamera, Selected,
    UiGlobalTransform, UiSystems,
};
use bevy::ui_widgets::{Activate, ActiveDescendant, Button, ListItem, Tab};
use bevy::window::{PrimaryWindow, WindowResized};
use bevy_pluim::badge::Badge;
use bevy_pluim::breadcrumbs::BreadCrumbs;
use bevy_pluim::callout::{Callout, CalloutAt};
use bevy_pluim::collapsible_card::{CollapsibleCard, CollapsibleCardRefs, FoldEdge};
use bevy_pluim::color_palette::ColorPalette;
use bevy_pluim::color_palette_combo::{
    ColorPaletteCombo, ColorPaletteComboRefs, ColorPaletteDefault, ColorPaletteDefaultButton,
};
use bevy_pluim::combo::{Combo, ComboButton, ComboRefs, ComboState};
use bevy_pluim::filter_chips::{Chip, ChipView, FilterChips};
use bevy_pluim::filter_combo::{FilterCombo, FilterComboRefs};
use bevy_pluim::float::Float;
use bevy_pluim::gallery::{Gallery, GalleryCard};
use bevy_pluim::icon_button::{IconButton, IconButtonSize};
use bevy_pluim::kbd::Kbd;
use bevy_pluim::label::Label;
use bevy_pluim::light_dark_toggle::{LightDarkToggle, ThemePreference};
use bevy_pluim::link::Link;
use bevy_pluim::list::{ItemHeader, ItemView, ItemViewCreator, ItemViewSpawner, List, ListLayout};
use bevy_pluim::numeric_stepper::{NumericStepper, Value};
use bevy_pluim::panel::{Panel, PanelRefs};
use bevy_pluim::pill::Pill;
use bevy_pluim::popover::{Popover, PopoverState};
use bevy_pluim::progress_bar::ProgressBar;
use bevy_pluim::push_button::PushButton;
use bevy_pluim::scroll_area::{ScrollArea, ScrollContents};
use bevy_pluim::segmented_control::SegmentedControl;
use bevy_pluim::select::{Item, ItemOf, ItemValues, Selection, SelectionParam, SelectionValue};
use bevy_pluim::setting_row::{SettingRow, SettingRows};
use bevy_pluim::slider::Slider;
use bevy_pluim::tab_bar::{TabBar, TabBarTab};
use bevy_pluim::text_field::{
    DEFAULT_MAX_WIDTH_PX, DEFAULT_MIN_WIDTH_PX, TextField, TextFieldChange, TextFieldCommit,
    TextFieldError, TextFieldRefs,
};
use bevy_pluim::theme::{
    DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS, Theme, ThemeColors, ThemeMode,
};
use bevy_pluim::theme_editor::{ThemeEditor, ThemeEditorRefs};
use bevy_pluim::toast::{Toast, ToastStack};
use bevy_pluim::toolbar::{Tool, Toolbar, ToolbarStyle};
use bevy_pluim::tooltip::{Tooltip, TooltipPopup};
use bevy_pluim::virtual_list::{
    MIN_ROW_HEIGHT, RowHeight, RowHeightError, ShownItem, VirtualList, VirtualListRow,
};
use bevy_stagecraft::{
    AppCheck, AppSetup, Check, CheckResult, DEFAULT_WINDOW_SIZE, NoiseFilter, Probe, Registry,
    Scenario, ScenarioReport, Step, SyntheticInput, Target, WidgetRole, WorldSnapshot,
    load_ron_file, resolve, suggest_checks,
};

use common::{spawn_camera_and_root, widgets_app};
use widgets_check::{AccessibleState, WidgetsCheck};
use widgets_setup::{Clicks, WidgetsSetup};

fn add_button() -> Target {
    Target::role(WidgetRole::Button, "Add")
}

fn background_is(color: Color) -> Check {
    Check::component::<BackgroundColor>(add_button(), ".0").eq(color)
}

fn play(scenario: &Scenario) -> ScenarioReport {
    scenario.run_in(&mut widgets_app())
}

fn hover_and_click(colors: &ThemeColors) -> Scenario {
    Scenario::new("a push button follows the theme under the pointer")
        .app_setup(WidgetsSetup::Buttons)
        .steps([
            Step::check(background_is(colors.background_primary)),
            Step::move_to(add_button()),
            Step::check(background_is(colors.hovered_item)),
            Step::press(),
            Step::check(background_is(colors.selected_hovered_item)),
            Step::check(Check::resource::<Clicks>(".0").eq(0_u32)),
            Step::release(),
            Step::check(background_is(colors.hovered_item)),
            Step::check(Check::resource::<Clicks>(".0").eq(1_u32)),
            Step::move_to(Target::role(WidgetRole::Button, "Other")),
            Step::check(background_is(colors.background_primary)),
        ])
        .expect_check(Check::resource::<Clicks>(".0").eq(1_u32))
}

#[test]
fn a_push_button_follows_the_theme_under_the_pointer_and_reports_the_click() {
    let report = play(&hover_and_click(&DEFAULT_LIGHT_THEME_COLORS));
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn a_scenario_expecting_the_wrong_theme_colors_fails() {
    let report = play(&hover_and_click(&DEFAULT_DARK_THEME_COLORS));
    assert!(!report.passed());
    assert!(
        report
            .failures()
            .iter()
            .any(|failure| failure.contains("BackgroundColor")),
        "{:#?}",
        report.failures()
    );
}

fn tab_to(taps: usize, disable_other: bool, expected: &str) -> Scenario {
    let button = |label: &str| Target::role(WidgetRole::Button, label);
    let mut steps = vec![Step::wait(2)];
    steps.extend((0..taps).map(|_| Step::tap(KeyCode::Tab)));
    steps.push(Step::check(Check::app(WidgetsCheck::Focused {
        of: button(expected),
    })));
    Scenario::new("Tab moves the focus through the buttons in spawn order")
        .setup(move |world| {
            let root = spawn_camera_and_root(world);
            world.entity_mut(root).with_children(|root| {
                root.spawn(PushButton::from_label("Add"));
                let mut other = root.spawn(PushButton::from_label("Other"));
                if disable_other {
                    other.insert(InteractionDisabled);
                }
                root.spawn(PushButton::from_label("Last"));
            });
        })
        .steps(steps)
}

#[test]
fn tab_focuses_the_first_button_then_the_next_in_spawn_order() {
    for (taps, expected) in [(1, "Add"), (2, "Other"), (3, "Last"), (4, "Add")] {
        let report = play(&tab_to(taps, false, expected));
        assert!(report.passed(), "{taps} taps: {:#?}", report.failures());
    }
}

#[test]
fn tab_skips_a_disabled_button() {
    let report = play(&tab_to(2, true, "Last"));
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn a_scenario_expecting_the_wrong_focus_fails() {
    let report = play(&tab_to(2, false, "Last"));
    assert!(!report.passed());
}

#[test]
fn tab_skips_a_tab_bar_in_a_hidden_stack_panel() {
    let button = |label: &str| Target::role(WidgetRole::Button, label);
    let scenario = Scenario::new("Tab skips a tab bar in a hidden panel")
        .setup(|world| {
            let root = spawn_camera_and_root(world);
            world.entity_mut(root).with_children(|root| {
                root.spawn(PushButton::from_label("Before"));
                root.spawn(Node {
                    display: Display::None,
                    ..default()
                })
                .with_children(|panel| {
                    panel.spawn((
                        TabBar,
                        Selection::builder()
                            .one()
                            .build_with_items(["A", "B"].map(Item::new)),
                    ));
                });
                root.spawn(PushButton::from_label("After"));
            });
        })
        .steps([
            Step::wait(2),
            Step::tap(KeyCode::Tab),
            focused(button("Before")),
            Step::tap(KeyCode::Tab),
            focused(button("After")),
        ]);
    let report = play(&scenario);
    assert!(report.passed(), "{:#?}", report.failures());
}

fn navigate_with_arrow_keys(
    input: On<FocusedInput<KeyboardInput>>,
    mut navigator: AutoDirectionalNavigator,
    mut visible: ResMut<InputFocusVisible>,
) {
    let key = &input.event().input;
    if key.state != ButtonState::Pressed {
        return;
    }
    let direction = match key.key_code {
        KeyCode::ArrowUp => CompassOctant::North,
        KeyCode::ArrowDown => CompassOctant::South,
        KeyCode::ArrowLeft => CompassOctant::West,
        KeyCode::ArrowRight => CompassOctant::East,
        _ => return,
    };
    if navigator.navigate(direction).is_ok() {
        visible.0 = true;
    }
}

fn directional_navigation_app() -> App {
    let mut app = widgets_app();
    app.init_resource::<DirectionalNavigationMap>()
        .init_resource::<AutoNavigationConfig>();
    app.add_observer(|added: On<Add<Button>>, mut commands: Commands| {
        commands
            .entity(added.entity)
            .insert(AutoDirectionalNavigation::default());
    });
    app
}

fn directional_navigation_screen(world: &mut World) {
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn(Node {
            column_gap: px(20),
            ..default()
        })
        .with_children(|row| {
            row.spawn(PushButton::from_label("Left"));
            row.spawn(PushButton::from_label("Right"));
        });
        root.spawn((
            Name::new("nav list"),
            List,
            AutoDirectionalNavigation::default(),
            Selection::builder()
                .one()
                .build_with_items(["A", "B", "C"].map(Item::new)),
        ));
        root.spawn((
            Name::new("nav stepper"),
            NumericStepper::default(),
            Value::new_u16(10, 5, 15, 1).unwrap(),
        ));
    });
    let window = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
        .unwrap();
    world.entity_mut(window).observe(navigate_with_arrow_keys);
}

fn nav_row(label: &str) -> Target {
    Target::within(
        Target::name("nav list"),
        Target::role(WidgetRole::ListItem, label),
    )
}

fn increase_button() -> Target {
    Target::within(Target::name("nav stepper"), Target::name("Increase"))
}

fn focused(of: Target) -> Step {
    Step::check(Check::app(WidgetsCheck::Focused { of }))
}

#[test]
fn an_arrow_key_moves_the_focus_between_buttons_and_the_ring_follows() {
    let button = |label: &str| Target::role(WidgetRole::Button, label);
    let scenario = Scenario::new("an arrow key moves the focus between buttons")
        .setup(directional_navigation_screen)
        .steps([
            Step::wait(2),
            Step::tap(KeyCode::Tab),
            focused(button("Left")),
            Step::tap(KeyCode::ArrowRight),
            focused(button("Right")),
            Step::wait(1),
            Step::check(Check::component::<Outline>(button("Right"), ".width").eq(px(2))),
            Step::tap(KeyCode::ArrowLeft),
            focused(button("Left")),
        ]);
    let report = scenario.run_in(&mut directional_navigation_app());
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn a_focused_list_keeps_the_arrow_keys_from_directional_navigation() {
    let list = || Target::name("nav list");
    let scenario = Scenario::new("a focused list keeps the arrow keys")
        .setup(directional_navigation_screen)
        .steps([
            Step::wait(2),
            Step::tap(KeyCode::Tab),
            Step::tap(KeyCode::Tab),
            Step::tap(KeyCode::Tab),
            focused(list()),
            Step::tap(KeyCode::ArrowDown),
            focused(list()),
            Step::check(Check::app(WidgetsCheck::Active {
                of: list(),
                is: nav_row("B"),
            })),
            Step::tap(KeyCode::ArrowUp),
            Step::tap(KeyCode::ArrowUp),
            focused(list()),
            Step::check(Check::app(WidgetsCheck::Active {
                of: list(),
                is: nav_row("C"),
            })),
        ]);
    let report = scenario.run_in(&mut directional_navigation_app());
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn a_focused_stepper_button_keeps_the_arrow_keys_from_directional_navigation() {
    let scenario = Scenario::new("a focused stepper button keeps the arrow keys")
        .setup(directional_navigation_screen)
        .steps([
            Step::wait(2),
            Step::tap(KeyCode::Tab),
            Step::tap(KeyCode::Tab),
            Step::tap(KeyCode::Tab),
            Step::tap(KeyCode::Tab),
            Step::tap(KeyCode::Tab),
            focused(increase_button()),
            Step::tap(KeyCode::ArrowUp),
            Step::check(Check::shows("11")),
            focused(increase_button()),
            Step::tap(KeyCode::ArrowDown),
            Step::tap(KeyCode::ArrowDown),
            Step::check(Check::shows("9")),
            focused(increase_button()),
        ]);
    let report = scenario.run_in(&mut directional_navigation_app());
    assert!(report.passed(), "{:#?}", report.failures());
}

fn row_with_button(
    spawner: In<ItemViewSpawner>,
    items: Query<&Item<String>>,
    mut commands: Commands,
) {
    let Ok(item) = items.get(spawner.item) else {
        return;
    };
    let label = format!("In row {}", item.data);
    commands.entity(spawner.view).with_children(|view| {
        view.spawn((Name::new(label.clone()), PushButton::from_label(label)));
    });
}

fn button_in_a_list_row_app() -> (App, Entity) {
    let mut app = directional_navigation_app();
    let create = app.world_mut().register_system(row_with_button);
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn(Node {
            column_gap: px(20),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Name::new("row list"),
                List,
                ItemViewCreator::new(create),
                Selection::builder()
                    .one()
                    .build_with_items(["a", "b", "c"].map(Item::new)),
            ));
            row.spawn((Name::new("Beside"), PushButton::from_label("Beside")));
        });
    });
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .entity_mut(window)
        .observe(navigate_with_arrow_keys);
    app.update();
    app.update();
    let in_row = named(&mut app, "In row a");
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(in_row, FocusCause::Navigated);
    app.update();
    let list = named(&mut app, "row list");
    (app, list)
}

fn active_row(app: &App, list: Entity) -> Option<Entity> {
    app.world()
        .get::<ActiveDescendant>(list)
        .and_then(|active| active.0)
}

#[test]
fn a_held_arrow_key_moves_the_focus_out_of_a_button_inside_a_list_row() {
    let (mut app, _) = button_in_a_list_row_app();
    let beside = named(&mut app, "Beside");

    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Pressed, true);

    assert_eq!(focus_of(&app), Some(beside));
}

#[test]
fn a_first_arrow_press_moves_the_focus_out_of_a_button_inside_a_list_row() {
    let (mut app, _) = button_in_a_list_row_app();
    let beside = named(&mut app, "Beside");

    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Pressed, false);

    assert_eq!(focus_of(&app), Some(beside));
}

#[test]
fn home_and_end_on_a_button_inside_a_list_row_leave_the_active_row_alone() {
    let (mut app, list) = button_in_a_list_row_app();
    let in_row = named(&mut app, "In row a");
    let active = active_row(&app, list);

    send_key(&mut app, KeyCode::End, ButtonState::Pressed, false);
    assert_eq!(active_row(&app, list), active);
    send_key(&mut app, KeyCode::End, ButtonState::Released, false);
    send_key(&mut app, KeyCode::Home, ButtonState::Pressed, false);
    assert_eq!(active_row(&app, list), active);

    assert_eq!(focus_of(&app), Some(in_row));
}

fn send_key(app: &mut App, key_code: KeyCode, state: ButtonState, repeat: bool) {
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .unwrap();
    app.world_mut().write_message(KeyboardInput {
        key_code,
        logical_key: Key::Unidentified(NativeKey::Unidentified),
        state,
        text: None,
        repeat,
        window,
    });
    app.update();
}

#[test]
fn a_held_arrow_key_does_not_move_the_focus_out_of_a_focused_list() {
    let mut app = directional_navigation_app();
    directional_navigation_screen(app.world_mut());
    app.update();
    app.update();
    let list = named(&mut app, "nav list");
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(list, FocusCause::Navigated);
    app.update();

    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Pressed, false);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Pressed, true);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Pressed, true);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Released, false);

    assert_eq!(
        app.world().get_resource::<InputFocus>().unwrap().get(),
        Some(list)
    );
}

fn paged_list_bundle(rows: usize, layout: ListLayout) -> impl Bundle {
    (
        Name::new("paged list"),
        List,
        layout,
        Selection::builder().zero_or_one().build_with_items(
            (0..rows).map(|n| (Item::new(format!("Row {n:02}")), ItemHeader(n == 5))),
        ),
    )
}

/// The position of the active row among the pickable rows of `list`.
fn active_index(app: &App, list: Entity) -> usize {
    let active = active_row(app, list).unwrap();
    app.world()
        .get::<Children>(list)
        .unwrap()
        .iter()
        .filter(|row| app.world().get::<ListItem>(*row).is_some())
        .position(|row| row == active)
        .unwrap()
}

fn focus_list(app: &mut App, list: Entity) {
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(list, FocusCause::Navigated);
    app.update();
}

fn hold(app: &mut App, key: KeyCode) {
    send_key(app, key, ButtonState::Pressed, true);
    app.update();
}

fn tap_key(app: &mut App, key: KeyCode) {
    send_key(app, key, ButtonState::Pressed, false);
    send_key(app, key, ButtonState::Released, false);
    app.update();
}

/// The top and bottom of a node on screen.
fn vertical_span(app: &App, entity: Entity) -> (f32, f32) {
    let computed = app.world().get::<ComputedNode>(entity).unwrap();
    let center = app
        .world()
        .get::<UiGlobalTransform>(entity)
        .unwrap()
        .translation
        .y;
    let half = computed.size().y / 2.0;
    (center - half, center + half)
}

fn assert_active_in_view(app: &App, list: Entity, view: Entity) {
    let (top, bottom) = vertical_span(app, active_row(app, list).unwrap());
    let (view_top, view_bottom) = vertical_span(app, view);
    // A popup's largest scroll position leaves out its 1 px border.
    assert!(
        top >= view_top - 0.5 && bottom <= view_bottom + 1.5,
        "row {top}..{bottom} is outside {view_top}..{view_bottom}"
    );
}

/// How many row pitches fit in the height of `view`.
#[expect(clippy::cast_sign_loss, reason = "both lengths are positive")]
fn rows_per_view(app: &App, list: Entity, view_height: f32) -> usize {
    let rows: Vec<Entity> = app.world().get::<Children>(list).unwrap().iter().collect();
    let pitch = vertical_span(app, rows[1]).0 - vertical_span(app, rows[0]).0;
    (view_height / pitch).floor() as usize
}

fn list_in_a_scroll_area() -> (App, Entity, Entity) {
    list_in_a_scroll_area_laid_out(ListLayout::Vertical)
}

fn list_in_a_scroll_area_laid_out(layout: ListLayout) -> (App, Entity, Entity) {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let area = app
        .world_mut()
        .spawn((
            Node {
                width: px(200),
                max_height: px(200),
                ..default()
            },
            ScrollArea::bundle(
                move |parent: &mut ChildSpawner| {
                    parent.spawn(paged_list_bundle(40, layout));
                },
                true,
                false,
            ),
            ChildOf(root),
        ))
        .id();
    for _ in 0..6 {
        app.update();
    }
    let list = named(&mut app, "paged list");
    let contents = app.world().get::<ChildOf>(list).unwrap().parent();
    assert!(
        app.world().get::<ScrollContents>(contents).is_some(),
        "{area}"
    );
    focus_list(&mut app, list);
    (app, list, contents)
}

#[test]
fn held_arrows_and_page_keys_move_a_list_in_a_scroll_area_and_keep_the_active_row_in_view() {
    let (mut app, list, view) = list_in_a_scroll_area();
    let page = rows_per_view(&app, list, 200.0);
    assert!(page > 1);
    assert_eq!(active_index(&app, list), 0);

    for expected in 1..=12 {
        hold(&mut app, KeyCode::ArrowDown);
        assert_eq!(active_index(&app, list), expected);
        assert_active_in_view(&app, list, view);
    }
    hold(&mut app, KeyCode::ArrowUp);
    assert_eq!(active_index(&app, list), 11);

    tap_key(&mut app, KeyCode::Home);
    tap_key(&mut app, KeyCode::PageDown);
    // The heading after the fifth row takes room but is not a row to land on.
    let first = active_index(&app, list);
    assert!(
        first == page || first == page - 1,
        "{first} of a page of {page}"
    );
    assert_active_in_view(&app, list, view);
    hold(&mut app, KeyCode::PageDown);
    assert_eq!(active_index(&app, list), first + page);
    assert_active_in_view(&app, list, view);
    tap_key(&mut app, KeyCode::PageUp);
    assert_eq!(active_index(&app, list), first);
    assert_active_in_view(&app, list, view);

    for _ in 0..20 {
        tap_key(&mut app, KeyCode::PageDown);
    }
    assert_eq!(active_index(&app, list), 38);
    assert_active_in_view(&app, list, view);
    hold(&mut app, KeyCode::ArrowDown);
    assert_eq!(active_index(&app, list), 0);
    assert_active_in_view(&app, list, view);
    hold(&mut app, KeyCode::ArrowUp);
    assert_eq!(active_index(&app, list), 38);
    assert_active_in_view(&app, list, view);
    for _ in 0..20 {
        tap_key(&mut app, KeyCode::PageUp);
    }
    assert_eq!(active_index(&app, list), 0);
}

#[test]
fn a_list_without_a_scroll_area_pages_by_the_window_and_keeps_its_keys() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let list = app
        .world_mut()
        .spawn((paged_list_bundle(60, ListLayout::Vertical), ChildOf(root)))
        .id();
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .entity_mut(window)
        .observe(|_: On<FocusedInput<KeyboardInput>>, mut clicks: ResMut<Clicks>| clicks.0 += 1);
    app.init_resource::<Clicks>();
    for _ in 0..3 {
        app.update();
    }
    let height = app.world().get::<Window>(window).unwrap().height();
    let page = rows_per_view(&app, list, height);
    focus_list(&mut app, list);

    tap_key(&mut app, KeyCode::PageDown);
    let first = active_index(&app, list);
    assert!(
        first == page || first == page - 1,
        "{first} of a page of {page}"
    );
    hold(&mut app, KeyCode::PageUp);
    assert_eq!(active_index(&app, list), 0);
    hold(&mut app, KeyCode::ArrowDown);
    assert_eq!(active_index(&app, list), 1);

    assert_eq!(app.world().get_resource::<Clicks>().unwrap().0, 0);
}

#[test]
fn page_keys_keep_the_column_of_a_grid_and_run_along_a_horizontal_list() {
    for (layout, stride) in [
        (ListLayout::VerticalGrid { columns: 3 }, 3),
        (ListLayout::Horizontal, 1),
    ] {
        let mut app = widgets_app();
        let root = spawn_camera_and_root(app.world_mut());
        let list = app
            .world_mut()
            .spawn((
                List,
                layout,
                Selection::builder()
                    .zero_or_one()
                    .build_with_items((0..300).map(|n| Item::new(format!("{n:03}")))),
                ChildOf(root),
            ))
            .id();
        for _ in 0..3 {
            app.update();
        }
        focus_list(&mut app, list);
        hold(&mut app, KeyCode::ArrowRight);

        tap_key(&mut app, KeyCode::PageDown);
        let on = active_index(&app, list);
        assert!(on > 1 + stride && on < 299, "{layout:?}: {on}");
        assert_eq!((on - 1) % stride, 0, "{layout:?}: {on}");
        tap_key(&mut app, KeyCode::PageUp);
        assert_eq!(active_index(&app, list), 1, "{layout:?}");
    }
}

#[test]
fn up_and_down_scroll_a_grid_in_a_scroll_area_only_to_the_row_they_move_to() {
    let (mut app, list, view) =
        list_in_a_scroll_area_laid_out(ListLayout::VerticalGrid { columns: 3 });
    let scroll = |app: &App| app.world().get::<ScrollPosition>(view).unwrap().y;

    // A `ListBox` would wrap to the last row from here and scroll there.
    tap_key(&mut app, KeyCode::ArrowUp);
    assert_eq!(active_index(&app, list), 0);
    assert!(scroll(&app) < 10.0, "{}", scroll(&app));

    for _ in 0..20 {
        tap_key(&mut app, KeyCode::ArrowDown);
        assert_active_in_view(&app, list, view);
    }
    // The last of the 40 cells, one of which is a heading.
    assert_eq!(active_index(&app, list), 38);
    let bottom = scroll(&app);
    tap_key(&mut app, KeyCode::ArrowDown);
    assert!((scroll(&app) - bottom).abs() < 0.5);
    hold(&mut app, KeyCode::ArrowUp);
    assert_eq!(active_index(&app, list), 35);
    assert_active_in_view(&app, list, view);
}

#[test]
fn held_arrows_and_page_keys_work_in_the_popup_of_a_combo() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items((0..100).map(|n| Item::new(format!("Row {n:02}")))),
            ChildOf(root),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let refs = *app.world().get::<ComboRefs>(combo).unwrap();
    app.world_mut().trigger(Activate {
        entity: refs.button(),
    });
    for _ in 0..5 {
        app.update();
    }
    let list = refs.list();
    assert_eq!(focus_of(&app), Some(list));

    hold(&mut app, KeyCode::ArrowDown);
    hold(&mut app, KeyCode::ArrowDown);
    assert_eq!(active_index(&app, list), 2);
    tap_key(&mut app, KeyCode::PageDown);
    let on = active_index(&app, list);
    assert!(on > 5 && on < 99, "{on}");
    assert_active_in_view(&app, list, list);
    for _ in 0..20 {
        hold(&mut app, KeyCode::PageDown);
    }
    assert_eq!(active_index(&app, list), 99);
    assert_active_in_view(&app, list, list);
    tap_key(&mut app, KeyCode::PageUp);
    assert_eq!(active_index(&app, list), 99 - (on - 2));
    assert_active_in_view(&app, list, list);
    assert_eq!(
        app.world().get::<ComboState>(combo),
        Some(&ComboState::Open)
    );
}

fn tab_bar_beside_a_button(app: &mut App) -> [Entity; 2] {
    app.add_observer(|added: On<Add<Tab>>, mut commands: Commands| {
        commands
            .entity(added.entity)
            .insert(AutoDirectionalNavigation::default());
    });
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn(Node {
            column_gap: px(20),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Name::new("nav tab bar"),
                TabBar,
                Selection::builder()
                    .one()
                    .build_with_items(["A", "B"].map(Item::new)),
            ));
            row.spawn((Name::new("Beside"), PushButton::from_label("Beside")));
        });
    });
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .entity_mut(window)
        .observe(navigate_with_arrow_keys);
    app.update();
    app.update();
    let bar = named(app, "nav tab bar");
    app.world()
        .entity(bar)
        .get::<Children>()
        .unwrap()
        .iter()
        .filter(|c| app.world().entity(*c).contains::<TabBarTab>())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

fn focus_of(app: &App) -> Option<Entity> {
    app.world().get_resource::<InputFocus>().unwrap().get()
}

#[test]
fn a_held_arrow_key_does_not_move_the_focus_out_of_a_tab_bar() {
    let mut app = directional_navigation_app();
    let [a, b] = tab_bar_beside_a_button(&mut app);
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(b, FocusCause::Navigated);
    app.update();

    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Pressed, false);
    assert_eq!(focus_of(&app), Some(a), "the first press wraps round");
    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Pressed, true);
    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Pressed, true);
    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Released, false);

    assert_eq!(focus_of(&app), Some(a));
}

fn composite_screen(world: &mut World) {
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((Name::new("Before"), PushButton::from_label("Before")));
        root.spawn((
            Name::new("seg"),
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["A", "B", "C"].map(Item::new)),
        ));
        root.spawn((Name::new("Between"), PushButton::from_label("Between")));
        root.spawn((
            Name::new("chips"),
            FilterChips,
            Selection::builder()
                .one()
                .build_with_items(["X", "Y", "Z"].map(|label| Item {
                    data: Chip::new(label),
                })),
        ));
        root.spawn((
            Name::new("gallery"),
            Gallery,
            Selection::builder().one().build_with_items(
                [("P", "one"), ("Q", "one"), ("R", "two")].map(|(label, group)| Item {
                    data: GalleryCard::new(Handle::default(), label, group),
                }),
            ),
        ));
        root.spawn((
            Name::new("bar"),
            Toolbar::new(ToolbarStyle::Filled),
            Selection::builder()
                .one()
                .build_with_items(["Select", "Build", "Bulldoze"].map(|label| Item {
                    data: Tool::new(Handle::default(), label),
                })),
        ));
        root.spawn((Name::new("After"), PushButton::from_label("After")));
    });
    let window = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
        .unwrap();
    world.entity_mut(window).observe(navigate_with_arrow_keys);
}

fn composite_app() -> App {
    let mut app = directional_navigation_app();
    composite_screen(app.world_mut());
    settle(&mut app);
    app
}

fn settle(app: &mut App) {
    for _ in 0..4 {
        app.update();
    }
}

fn item_buttons(app: &App, owner: Entity) -> Vec<Entity> {
    fn walk(world: &World, entity: Entity, found: &mut Vec<Entity>) {
        let Some(children) = world.get::<Children>(entity) else {
            return;
        };
        for child in children {
            if world.get::<Button>(*child).is_some() {
                found.push(*child);
            }
            walk(world, *child, found);
        }
    }
    let mut found = Vec::new();
    walk(app.world(), owner, &mut found);
    found
}

fn tab_stops(app: &App, owner: Entity) -> Vec<Entity> {
    let buttons = item_buttons(app, owner);
    buttons
        .into_iter()
        .filter(|button| {
            app.world()
                .get::<TabIndex>(*button)
                .is_some_and(|index| index.0 >= 0)
        })
        .collect()
}

fn focus_on(app: &mut App, entity: Entity) {
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(entity, FocusCause::Navigated);
    settle(app);
}

fn press(app: &mut App, key: KeyCode) {
    send_key(app, key, ButtonState::Pressed, false);
    send_key(app, key, ButtonState::Released, false);
}

fn selected_texts(app: &App, owner: Entity) -> Vec<String> {
    let selection = app.world().get::<Selection>(owner).unwrap();
    let Selection::Value(value) = selection else {
        return Vec::new();
    };
    value
        .iter()
        .filter_map(|item| {
            let world = app.world();
            world
                .get::<Item<String>>(item)
                .map(|i| i.data.clone())
                .or_else(|| world.get::<Item<Chip>>(item).map(|i| i.data.label.clone()))
                .or_else(|| world.get::<Item<Tool>>(item).map(|i| i.data.label.clone()))
                .or_else(|| {
                    world
                        .get::<Item<GalleryCard>>(item)
                        .map(|i| i.data.label.clone())
                })
        })
        .collect()
}

#[test]
fn each_composite_widget_is_one_tab_stop_at_its_selected_item_or_its_first_tool() {
    let mut app = composite_app();
    for (name, selected_at) in [("seg", 0), ("chips", 0), ("gallery", 0), ("bar", 0)] {
        let owner = named(&mut app, name);
        let buttons = item_buttons(&app, owner);
        assert_eq!(buttons.len(), 3, "{name}");
        assert_eq!(tab_stops(&app, owner), vec![buttons[selected_at]], "{name}");
    }
    let seg = named(&mut app, "seg");
    let buttons = item_buttons(&app, seg);
    press_on(&mut app, buttons[2]);
    assert_eq!(tab_stops(&app, seg), vec![buttons[2]]);
}

fn press_on(app: &mut App, entity: Entity) {
    focus_on(app, entity);
    app.world_mut().trigger(Activate { entity });
    settle(app);
}

#[test]
fn arrows_move_wrap_and_pick_in_a_segmented_control_and_home_and_end_go_to_the_ends() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let buttons = item_buttons(&app, seg);
    focus_on(&mut app, buttons[0]);

    press(&mut app, KeyCode::ArrowLeft);
    assert_eq!(focus_of(&app), Some(buttons[2]), "left wraps to the last");
    assert_eq!(selected_texts(&app, seg), ["C"]);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(focus_of(&app), Some(buttons[0]), "right wraps to the first");
    assert_eq!(selected_texts(&app, seg), ["A"]);
    press(&mut app, KeyCode::ArrowDown);
    assert_eq!(focus_of(&app), Some(buttons[1]));
    press(&mut app, KeyCode::ArrowUp);
    assert_eq!(focus_of(&app), Some(buttons[0]));
    press(&mut app, KeyCode::End);
    assert_eq!(focus_of(&app), Some(buttons[2]));
    assert_eq!(selected_texts(&app, seg), ["C"]);
    press(&mut app, KeyCode::Home);
    assert_eq!(focus_of(&app), Some(buttons[0]));
    assert_eq!(selected_texts(&app, seg), ["A"]);
    assert_eq!(tab_stops(&app, seg), vec![buttons[0]]);
}

#[test]
fn the_arrows_of_a_group_with_several_selected_items_move_the_focus_only() {
    let mut app = directional_navigation_app();
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("multi"),
            FilterChips,
            Selection::builder()
                .zero_or_more()
                .build_with_items(["X", "Y", "Z"].map(|label| Item {
                    data: Chip::new(label),
                })),
        ));
    });
    settle(&mut app);
    let multi = named(&mut app, "multi");
    let buttons = item_buttons(&app, multi);
    focus_on(&mut app, buttons[0]);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(focus_of(&app), Some(buttons[1]));
    press(&mut app, KeyCode::ArrowLeft);
    press(&mut app, KeyCode::ArrowLeft);
    assert_eq!(focus_of(&app), Some(buttons[2]));
    assert!(selected_texts(&app, multi).is_empty(), "no pick by moving");
    press(&mut app, KeyCode::Space);
    assert_eq!(selected_texts(&app, multi), ["Z"], "Space still toggles");
}

#[test]
fn a_held_arrow_never_leaves_a_composite_widget_but_a_toolbars_up_and_down_reach_the_app() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let bar = named(&mut app, "bar");
    let between = named(&mut app, "Between");
    let after = named(&mut app, "After");
    let seg_buttons = item_buttons(&app, seg);
    let bar_buttons = item_buttons(&app, bar);

    focus_on(&mut app, seg_buttons[2]);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Pressed, false);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Pressed, true);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Pressed, true);
    send_key(&mut app, KeyCode::ArrowDown, ButtonState::Released, false);
    assert!(seg_buttons.contains(&focus_of(&app).unwrap()));
    assert_ne!(focus_of(&app), Some(between));

    focus_on(&mut app, bar_buttons[2]);
    for key in [
        KeyCode::ArrowRight,
        KeyCode::ArrowLeft,
        KeyCode::Home,
        KeyCode::End,
    ] {
        send_key(&mut app, key, ButtonState::Pressed, false);
        send_key(&mut app, key, ButtonState::Pressed, true);
        send_key(&mut app, key, ButtonState::Released, false);
        assert!(bar_buttons.contains(&focus_of(&app).unwrap()), "{key:?}");
    }
    assert_eq!(selected_texts(&app, bar), ["Select"]);

    focus_on(&mut app, bar_buttons[2]);
    press(&mut app, KeyCode::ArrowDown);
    assert_eq!(focus_of(&app), Some(after));
    press(&mut app, KeyCode::ArrowUp);
    assert!(bar_buttons.contains(&focus_of(&app).unwrap()));
}

#[test]
fn disabled_and_hidden_items_are_skipped_and_a_group_without_an_eligible_item_has_no_stop() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let [a, b, c] = item_buttons(&app, seg).try_into().unwrap();
    app.world_mut().entity_mut(b).insert(InteractionDisabled);
    settle(&mut app);
    assert_eq!(tab_stops(&app, seg), vec![a]);
    focus_on(&mut app, a);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(focus_of(&app), Some(c), "the disabled segment is skipped");
    press(&mut app, KeyCode::ArrowLeft);
    assert_eq!(focus_of(&app), Some(a));

    app.world_mut().entity_mut(a).insert(InteractionDisabled);
    settle(&mut app);
    assert_eq!(
        tab_stops(&app, seg),
        vec![c],
        "A went, so the stop moved on"
    );
    app.world_mut().entity_mut(c).insert(InteractionDisabled);
    settle(&mut app);
    assert!(tab_stops(&app, seg).is_empty(), "nothing eligible, no stop");

    let bar = named(&mut app, "bar");
    assert_eq!(tab_stops(&app, bar).len(), 1);
    app.world_mut()
        .entity_mut(bar)
        .get_mut::<Node>()
        .unwrap()
        .display = Display::None;
    settle(&mut app);
    assert!(
        tab_stops(&app, bar).is_empty(),
        "a hidden toolbar has no stop"
    );
    app.world_mut()
        .entity_mut(bar)
        .get_mut::<Node>()
        .unwrap()
        .display = Display::Flex;
    settle(&mut app);
    assert_eq!(
        tab_stops(&app, bar).len(),
        1,
        "and has one again when shown"
    );
}

#[test]
fn an_empty_composite_widget_contributes_no_stop_and_one_with_items_added_later_does() {
    let mut app = directional_navigation_app();
    let root = spawn_camera_and_root(app.world_mut());
    let items = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(Vec::<Item<String>>::new()),
        )
        .id();
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("empty"),
            SegmentedControl,
            Selection::reference(items),
        ));
    });
    settle(&mut app);
    let empty = named(&mut app, "empty");
    assert!(item_buttons(&app, empty).is_empty());
    assert!(tab_stops(&app, empty).is_empty());

    app.world_mut().spawn((Item::new("A"), ItemOf(items)));
    app.world_mut().spawn((Item::new("B"), ItemOf(items)));
    settle(&mut app);
    let buttons = item_buttons(&app, empty);
    assert_eq!(buttons.len(), 2);
    assert_eq!(tab_stops(&app, empty), vec![buttons[0]]);
}

#[test]
fn focus_on_a_removed_item_moves_to_the_next_then_the_previous_and_is_cleared_when_none_is_left() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let items = items_of(&app, seg);
    let buttons = item_buttons(&app, seg);
    focus_on(&mut app, buttons[1]);
    app.world_mut().entity_mut(items[1]).despawn();
    settle(&mut app);
    let after_first = item_buttons(&app, seg);
    assert_eq!(after_first.len(), 2);
    assert_eq!(
        focus_of(&app),
        Some(after_first[1]),
        "the next one takes the focus"
    );
    assert_eq!(tab_stops(&app, seg), vec![after_first[1]]);

    app.world_mut().entity_mut(items[2]).despawn();
    settle(&mut app);
    let after_second = item_buttons(&app, seg);
    assert_eq!(after_second.len(), 1);
    assert_eq!(focus_of(&app), Some(after_second[0]));

    app.world_mut()
        .entity_mut(after_second[0])
        .insert(InteractionDisabled);
    settle(&mut app);
    assert_eq!(focus_of(&app), None);
    assert!(tab_stops(&app, seg).is_empty());
}

#[test]
fn removing_an_item_or_changing_a_selection_does_not_take_the_focus_from_another_widget() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let between = named(&mut app, "Between");
    let items = items_of(&app, seg);
    let buttons = item_buttons(&app, seg);
    focus_on(&mut app, buttons[1]);
    focus_on(&mut app, between);

    app.world_mut().entity_mut(items[1]).despawn();
    settle(&mut app);
    assert_eq!(focus_of(&app), Some(between));

    let remaining = item_buttons(&app, seg);
    app.world_mut()
        .entity_mut(seg)
        .insert(Selection::Value(SelectionValue::One(items[2])));
    settle(&mut app);
    assert_eq!(focus_of(&app), Some(between));
    assert_eq!(
        tab_stops(&app, seg),
        vec![remaining[1]],
        "the stop follows the selection"
    );
}

#[test]
fn shared_selections_keep_one_stop_per_control_at_the_shared_selected_item() {
    let mut app = directional_navigation_app();
    let root = spawn_camera_and_root(app.world_mut());
    let shared = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["Dark", "Light"].map(Item::new)),
        )
        .id();
    app.world_mut().entity_mut(root).with_children(|root| {
        for name in ["one", "two"] {
            root.spawn((
                Name::new(name),
                SegmentedControl,
                Selection::reference(shared),
            ));
        }
    });
    settle(&mut app);
    let one = named(&mut app, "one");
    let two = named(&mut app, "two");
    let one_buttons = item_buttons(&app, one);
    let two_buttons = item_buttons(&app, two);
    assert_eq!(tab_stops(&app, one), vec![one_buttons[0]]);
    assert_eq!(tab_stops(&app, two), vec![two_buttons[0]]);

    focus_on(&mut app, one_buttons[0]);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(selected_texts(&app, shared), ["Light"]);
    assert_eq!(tab_stops(&app, one), vec![one_buttons[1]]);
    assert_eq!(
        tab_stops(&app, two),
        vec![two_buttons[1]],
        "the other control follows"
    );
    assert_eq!(focus_of(&app), Some(one_buttons[1]));
}

fn plant_sentinel(app: &mut App, owner: Entity) -> Vec<Entity> {
    let buttons = item_buttons(app, owner);
    for button in &buttons {
        app.world_mut().entity_mut(*button).insert(TabIndex(7));
    }
    buttons
}

fn is_untouched(app: &App, buttons: &[Entity]) -> bool {
    buttons
        .iter()
        .all(|button| app.world().get::<TabIndex>(*button) == Some(&TabIndex(7)))
}

#[test]
fn a_selection_or_focus_change_looks_only_at_the_groups_it_concerns() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let chips = named(&mut app, "chips");
    let bar = named(&mut app, "bar");
    let seg_buttons = item_buttons(&app, seg);
    let chips_planted = plant_sentinel(&mut app, chips);
    let bar_planted = plant_sentinel(&mut app, bar);

    let [_, b, _] = items_of(&app, seg);
    change(&mut app, seg, move |s| s.set_selection([b]));
    settle(&mut app);
    assert_eq!(tab_stops(&app, seg), vec![seg_buttons[1]]);
    assert!(is_untouched(&app, &chips_planted));
    assert!(is_untouched(&app, &bar_planted));

    focus_on(&mut app, seg_buttons[2]);
    assert_eq!(tab_stops(&app, seg), vec![seg_buttons[2]]);
    assert!(is_untouched(&app, &chips_planted));
    assert!(is_untouched(&app, &bar_planted));
    focus_on(&mut app, chips_planted[1]);
    assert_eq!(
        tab_stops(&app, chips),
        vec![chips_planted[1]],
        "the group that got the focus follows it"
    );
    assert!(is_untouched(&app, &bar_planted));
    focus_on(&mut app, seg_buttons[0]);
    assert_eq!(tab_stops(&app, seg), vec![seg_buttons[0]]);
    assert_eq!(
        tab_stops(&app, chips),
        vec![chips_planted[0]],
        "the group that lost the focus goes back to its entry item"
    );
    assert!(is_untouched(&app, &bar_planted));
}

#[test]
fn a_shared_selection_change_looks_at_every_group_that_reads_it_and_no_other() {
    let mut app = directional_navigation_app();
    let root = spawn_camera_and_root(app.world_mut());
    let shared = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["Dark", "Light"].map(Item::new)),
        )
        .id();
    app.world_mut().entity_mut(root).with_children(|root| {
        for name in ["one", "two"] {
            root.spawn((
                Name::new(name),
                SegmentedControl,
                Selection::reference(shared),
            ));
        }
        root.spawn((
            Name::new("other"),
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["X", "Y"].map(Item::new)),
        ));
    });
    settle(&mut app);
    let one = named(&mut app, "one");
    let two = named(&mut app, "two");
    let other = named(&mut app, "other");
    let one_planted = plant_sentinel(&mut app, one);
    let two_planted = plant_sentinel(&mut app, two);
    let other_planted = plant_sentinel(&mut app, other);

    let [_, light] = items_of_two(&app, shared);
    change(&mut app, shared, move |s| s.set_selection([light]));
    settle(&mut app);
    assert_eq!(tab_stops(&app, one), vec![one_planted[1]]);
    assert_eq!(tab_stops(&app, two), vec![two_planted[1]]);
    assert!(is_untouched(&app, &other_planted));
}

#[test]
fn a_gallery_moves_linearly_through_its_cards_across_groups_and_wraps() {
    let mut app = composite_app();
    let gallery = named(&mut app, "gallery");
    let cards = item_buttons(&app, gallery);
    assert_eq!(cards.len(), 3);
    focus_on(&mut app, cards[1]);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(focus_of(&app), Some(cards[2]), "on into the next group");
    assert_eq!(selected_texts(&app, gallery), ["R"]);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(focus_of(&app), Some(cards[0]), "round to the first");
    press(&mut app, KeyCode::End);
    assert_eq!(focus_of(&app), Some(cards[2]));
}

#[test]
fn a_toolbar_re_enters_at_the_tool_that_had_the_focus_last() {
    let mut app = composite_app();
    let bar = named(&mut app, "bar");
    let after = named(&mut app, "After");
    let tools = item_buttons(&app, bar);
    focus_on(&mut app, tools[0]);
    press(&mut app, KeyCode::ArrowRight);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(focus_of(&app), Some(tools[2]));
    assert_eq!(
        selected_texts(&app, bar),
        ["Select"],
        "moving picks nothing"
    );
    focus_on(&mut app, after);
    assert_eq!(
        tab_stops(&app, bar),
        vec![tools[2]],
        "Tab comes back to Bulldoze"
    );
    press(&mut app, KeyCode::ArrowLeft);
    focus_on(&mut app, tools[2]);
    press(&mut app, KeyCode::Enter);
    assert_eq!(selected_texts(&app, bar), ["Bulldoze"]);
}

#[test]
fn an_arrow_that_lands_on_the_selected_item_keeps_it_selected() {
    // A toggle would clear a `ZeroOrOne` selection, so the wrap must land on the picked item.
    let mut app = directional_navigation_app();
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("one"),
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["A", "B", "C"].map(Item::new)),
        ));
        root.spawn((
            Name::new("optional"),
            FilterChips,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["X", "Y"].map(|label| Item {
                    data: Chip::new(label),
                })),
        ));
        root.spawn((
            Name::new("single"),
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["Only"].map(Item::new)),
        ));
    });
    settle(&mut app);
    let one = named(&mut app, "one");
    let optional = named(&mut app, "optional");
    let single = named(&mut app, "single");

    let one_buttons = item_buttons(&app, one);
    for button in &one_buttons[1..] {
        app.world_mut()
            .entity_mut(*button)
            .insert(InteractionDisabled);
    }
    settle(&mut app);
    focus_on(&mut app, one_buttons[0]);
    for key in [
        KeyCode::ArrowRight,
        KeyCode::ArrowLeft,
        KeyCode::Home,
        KeyCode::End,
    ] {
        press(&mut app, key);
        assert_eq!(selected_texts(&app, one), ["A"], "{key:?}");
        assert_eq!(focus_of(&app), Some(one_buttons[0]), "{key:?}");
    }

    let chips = item_buttons(&app, optional);
    let items = items_of_two(&app, optional);
    app.world_mut()
        .entity_mut(optional)
        .insert(Selection::Value(SelectionValue::ZeroOrOne(Some(items[0]))));
    app.world_mut()
        .entity_mut(chips[1])
        .insert(InteractionDisabled);
    settle(&mut app);
    focus_on(&mut app, chips[0]);
    for key in [KeyCode::ArrowRight, KeyCode::ArrowLeft, KeyCode::End] {
        press(&mut app, key);
        assert_eq!(selected_texts(&app, optional), ["X"], "{key:?}");
    }

    let only = item_buttons(&app, single);
    focus_on(&mut app, only[0]);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(selected_texts(&app, single), ["Only"]);
    assert_eq!(focus_of(&app), Some(only[0]));
}

fn items_of_two(app: &App, selection: Entity) -> [Entity; 2] {
    let items: Vec<Entity> = app
        .world()
        .get::<ItemValues>(selection)
        .unwrap()
        .iter()
        .collect();
    items.try_into().unwrap()
}

fn labels_of(app: &App, buttons: &[Entity]) -> Vec<String> {
    buttons
        .iter()
        .map(|button| {
            app.world()
                .get::<AccessibilityNode>(*button)
                .and_then(|node| node.label().map(str::to_owned))
                .unwrap_or_default()
        })
        .collect()
}

#[test]
fn after_a_reorder_the_one_stop_stays_valid_and_the_arrows_follow_the_new_order() {
    let mut app = composite_app();
    for (name, expected_after) in [
        ("seg", ["C", "A", "B"]),
        ("chips", ["Z", "X", "Y"]),
        ("bar", ["Bulldoze", "Select", "Build"]),
    ] {
        let owner = named(&mut app, name);
        let before = item_buttons(&app, owner);
        let last_item = items_of(&app, owner)[2];
        app.world_mut()
            .entity_mut(owner)
            .insert_related::<ItemOf>(0, &[last_item]);
        settle(&mut app);

        let buttons = item_buttons(&app, owner);
        assert_eq!(buttons.len(), 3, "{name}");
        let labels = labels_of(&app, &buttons);
        let trimmed: Vec<&str> = labels.iter().map(|l| l.trim()).collect();
        assert_eq!(
            trimmed, expected_after,
            "{name}: the buttons follow the items"
        );
        assert_eq!(tab_stops(&app, owner).len(), 1, "{name}: one stop");

        focus_on(&mut app, buttons[0]);
        press(&mut app, KeyCode::ArrowRight);
        assert_eq!(focus_of(&app), Some(buttons[1]), "{name}: right");
        press(&mut app, KeyCode::End);
        assert_eq!(focus_of(&app), Some(buttons[2]), "{name}: End");
        press(&mut app, KeyCode::ArrowRight);
        assert_eq!(focus_of(&app), Some(buttons[0]), "{name}: wrap");
        press(&mut app, KeyCode::ArrowLeft);
        assert_eq!(focus_of(&app), Some(buttons[2]), "{name}: left wraps back");
        press(&mut app, KeyCode::Home);
        assert_eq!(focus_of(&app), Some(buttons[0]), "{name}: Home");
        assert_eq!(tab_stops(&app, owner).len(), 1, "{name}: still one stop");
        let _ = before;
    }
}

#[test]
fn a_focus_cleared_elsewhere_in_the_frame_an_item_goes_is_not_put_back() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let items = items_of(&app, seg);
    let buttons = item_buttons(&app, seg);
    focus_on(&mut app, buttons[1]);

    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .clear();
    app.world_mut().entity_mut(items[1]).despawn();
    settle(&mut app);

    assert_eq!(focus_of(&app), None, "nobody asked for the focus back");
    assert_eq!(
        tab_stops(&app, seg).len(),
        1,
        "the control still has its stop"
    );
}

#[test]
fn keys_pressed_with_the_focus_outside_a_composite_widget_are_not_taken_by_it() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let between = named(&mut app, "Between");
    focus_on(&mut app, between);
    for key in [
        KeyCode::Home,
        KeyCode::End,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
    ] {
        press(&mut app, key);
    }
    assert_eq!(selected_texts(&app, seg), ["A"], "no segment was picked");
}

#[test]
fn every_widgets_setup_screen_builds_and_shows_its_theme_button() {
    // A screen added to `WidgetsSetup` goes in here.
    let screens = [
        WidgetsSetup::Buttons,
        WidgetsSetup::Combos,
        WidgetsSetup::Lists,
        WidgetsSetup::ScrollAreas,
        WidgetsSetup::BreadCrumbs,
        WidgetsSetup::Tabs,
        WidgetsSetup::ColorPalette,
        WidgetsSetup::NamedSwatches,
        WidgetsSetup::NumericStepper,
        WidgetsSetup::Slider,
        WidgetsSetup::Checkboxes,
        WidgetsSetup::Switches,
        WidgetsSetup::SegmentedControls,
        WidgetsSetup::LightDarkToggle,
        WidgetsSetup::FilterChips,
        WidgetsSetup::Panel,
        WidgetsSetup::CollapsibleCard,
        WidgetsSetup::SettingRows,
        WidgetsSetup::Badge,
        WidgetsSetup::LineBadges,
        WidgetsSetup::Spinners,
        WidgetsSetup::IconButtons,
        WidgetsSetup::Gallery,
        WidgetsSetup::Toolbar,
        WidgetsSetup::Tooltip,
        WidgetsSetup::Toast,
        WidgetsSetup::ProgressBar,
        WidgetsSetup::Callout,
        WidgetsSetup::TextFields,
        WidgetsSetup::ButtonNames,
        WidgetsSetup::Themed,
        WidgetsSetup::VirtualList,
        WidgetsSetup::SeparatedVirtualList,
        WidgetsSetup::GroupedVirtualList,
        WidgetsSetup::ComboRows,
        WidgetsSetup::FilterComboRows,
        WidgetsSetup::ComboInGroup,
        WidgetsSetup::FilterCombos,
        WidgetsSetup::ThemeEditor,
        WidgetsSetup::Reveal,
        WidgetsSetup::Modal,
        WidgetsSetup::ConfirmDialog,
        WidgetsSetup::Popover,
        WidgetsSetup::Menu,
        WidgetsSetup::ContextMenu,
    ];
    for screen in screens {
        let scenario = Scenario::new(format!("{screen:?}"))
            .app_setup(screen)
            .steps([Step::wait(2), Step::check(Check::shows("Change theme"))]);
        let report = play(&scenario);
        assert!(report.passed(), "{screen:?}: {:#?}", report.failures());
    }
}

#[test]
fn a_widgets_setup_captures_as_the_screen_it_built() {
    let mut world = World::new();
    assert_eq!(
        WidgetsSetup::capture(&mut world, Path::new("."), "x"),
        Ok(None)
    );
    for screen in [WidgetsSetup::Lists, WidgetsSetup::Themed] {
        screen.build(&mut world).unwrap();
        assert_eq!(
            WidgetsSetup::capture(&mut world, Path::new("."), "x"),
            Ok(Some(screen))
        );
    }
}

const LETTERS: [&str; 3] = ["a", "b", "c"];

struct Selections {
    shared: Entity,
    trail: Entity,
    colors: Entity,
}

fn selection_app() -> (App, Selections) {
    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).insert(Name::new("root"));
    let items = || LETTERS.map(Item::new);
    let shared = world
        .spawn(
            Selection::builder()
                .zero_or_more()
                .build_with_items(items()),
        )
        .id();
    let trail = world
        .spawn(Selection::builder().one_or_more().build_with_items(items()))
        .id();
    let colors = world
        .spawn(Selection::builder().zero_or_one().build_with_items(
            [BLUE_500, RED_500, GREEN_500].map(|c| Item {
                data: Color::Srgba(c),
            }),
        ))
        .id();
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            List,
            Name::new("one"),
            Selection::builder().one().build_with_items(items()),
        ));
        root.spawn((
            List,
            Name::new("zero or one"),
            Selection::builder().zero_or_one().build_with_items(items()),
        ));
        root.spawn((
            List,
            Name::new("one or more"),
            Selection::builder().one_or_more().build_with_items(items()),
        ));
        root.spawn((
            List,
            Name::new("zero or more"),
            Selection::builder()
                .zero_or_more()
                .build_with_items(items()),
        ));
        root.spawn((List, Name::new("ref list"), Selection::reference(shared)));
        root.spawn((Combo, Name::new("combo"), Selection::reference(shared)));
        root.spawn((BreadCrumbs, Name::new("trail"), Selection::reference(trail)));
        root.spawn((
            ColorPalette,
            Name::new("palette"),
            Selection::reference(colors),
        ));
    });
    for _ in 0..3 {
        app.update();
    }
    (
        app,
        Selections {
            shared,
            trail,
            colors,
        },
    )
}

fn named(app: &mut App, name: &str) -> Entity {
    let mut query = app.world_mut().query::<(Entity, &Name)>();
    query
        .iter(app.world())
        .find_map(|(entity, n)| (n.as_str() == name).then_some(entity))
        .unwrap()
}

fn items_of(app: &App, selection: Entity) -> [Entity; 3] {
    let items: Vec<Entity> = app
        .world()
        .get::<ItemValues>(selection)
        .unwrap()
        .iter()
        .collect();
    items.try_into().unwrap()
}

fn change(
    app: &mut App,
    entity: Entity,
    update: impl Fn(&SelectionValue) -> Option<SelectionValue> + Send + Sync + 'static,
) {
    let changed = app
        .world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(entity, &update)
        })
        .unwrap();
    assert!(changed, "the selection did not change");
    app.update();
}

fn selected(app: &App, of: &str, items: &[&str]) -> CheckResult {
    WidgetsCheck::Selected {
        of: Target::name(of),
        items: items.iter().map(ToString::to_string).collect(),
    }
    .run(&Probe::new(app.world()))
}

#[test]
fn selected_follows_a_one_selection() {
    let (mut app, _) = selection_app();
    let list = named(&mut app, "one");
    let [_, b, _] = items_of(&app, list);
    assert_eq!(selected(&app, "one", &["a"]), Ok(()));

    change(&mut app, list, move |s| s.toggle_selected(b));

    assert_eq!(selected(&app, "one", &["b"]), Ok(()));
    let failure = selected(&app, "one", &["a"]).unwrap_err();
    assert!(
        failure.contains(r#"["b"] selected, not ["a"]"#),
        "{failure}"
    );
}

#[test]
fn selected_follows_a_zero_or_one_selection() {
    let (mut app, _) = selection_app();
    let list = named(&mut app, "zero or one");
    let [_, b, c] = items_of(&app, list);
    assert_eq!(selected(&app, "zero or one", &[]), Ok(()));

    change(&mut app, list, move |s| s.toggle_selected(b));
    assert_eq!(selected(&app, "zero or one", &["b"]), Ok(()));

    change(&mut app, list, move |s| s.set_selection([c]));
    assert_eq!(selected(&app, "zero or one", &["c"]), Ok(()));

    change(&mut app, list, SelectionValue::clear);
    assert_eq!(selected(&app, "zero or one", &[]), Ok(()));
    let failure = selected(&app, "zero or one", &["c"]).unwrap_err();
    assert!(failure.contains(r#"[] selected, not ["c"]"#), "{failure}");
}

#[test]
fn selected_follows_a_one_or_more_selection() {
    let (mut app, _) = selection_app();
    let list = named(&mut app, "one or more");
    let [_, b, c] = items_of(&app, list);
    assert_eq!(selected(&app, "one or more", &["a"]), Ok(()));

    change(&mut app, list, move |s| s.push(c));
    change(&mut app, list, move |s| s.push(b));
    assert_eq!(selected(&app, "one or more", &["a", "c", "b"]), Ok(()));

    change(&mut app, list, SelectionValue::pop);
    assert_eq!(selected(&app, "one or more", &["a", "c"]), Ok(()));
    let failure = selected(&app, "one or more", &["a", "b"]).unwrap_err();
    assert!(
        failure.contains(r#"["a", "c"] selected, not ["a", "b"]"#),
        "{failure}"
    );
}

#[test]
fn selected_follows_a_zero_or_more_selection_and_its_order() {
    let (mut app, _) = selection_app();
    let list = named(&mut app, "zero or more");
    let [a, _, c] = items_of(&app, list);
    assert_eq!(selected(&app, "zero or more", &[]), Ok(()));

    change(&mut app, list, move |s| s.toggle_selected(c));
    change(&mut app, list, move |s| s.toggle_selected(a));
    assert_eq!(selected(&app, "zero or more", &["c", "a"]), Ok(()));
    assert!(selected(&app, "zero or more", &["a", "c"]).is_err());

    change(&mut app, list, move |s| s.trim_to_length(1));
    assert_eq!(selected(&app, "zero or more", &["c"]), Ok(()));

    change(&mut app, list, SelectionValue::clear);
    assert_eq!(selected(&app, "zero or more", &[]), Ok(()));
}

#[test]
fn selected_follows_a_selection_ref_from_every_widget_that_shares_it() {
    let (mut app, Selections { shared, .. }) = selection_app();
    let [a, _, c] = items_of(&app, shared);
    assert_eq!(selected(&app, "ref list", &[]), Ok(()));
    assert_eq!(selected(&app, "combo", &[]), Ok(()));

    let list = named(&mut app, "ref list");
    change(&mut app, list, move |s| s.toggle_selected(c));
    assert_eq!(selected(&app, "ref list", &["c"]), Ok(()));
    assert_eq!(selected(&app, "combo", &["c"]), Ok(()));

    change(&mut app, shared, move |s| s.toggle_selected(a));
    assert_eq!(selected(&app, "ref list", &["c", "a"]), Ok(()));
    assert_eq!(selected(&app, "combo", &["c", "a"]), Ok(()));
    assert!(selected(&app, "combo", &["c"]).is_err());
}

#[test]
fn selected_reads_the_trail_of_breadcrumbs() {
    let (mut app, Selections { trail, .. }) = selection_app();
    let [_, b, _] = items_of(&app, trail);
    assert_eq!(selected(&app, "trail", &["a"]), Ok(()));

    change(&mut app, trail, move |s| s.push(b));

    assert_eq!(selected(&app, "trail", &["a", "b"]), Ok(()));
}

#[test]
fn selected_names_a_color_by_its_tailwind_class() {
    let (mut app, Selections { colors, .. }) = selection_app();
    let [_, red, _] = items_of(&app, colors);
    assert_eq!(selected(&app, "palette", &[]), Ok(()));

    change(&mut app, colors, move |s| s.toggle_selected(red));

    assert_eq!(selected(&app, "palette", &["red-500"]), Ok(()));
    let failure = selected(&app, "palette", &["blue-500"]).unwrap_err();
    assert!(
        failure.contains(r#"["red-500"] selected, not ["blue-500"]"#),
        "{failure}"
    );
}

#[test]
fn selected_fails_when_the_target_is_missing_or_holds_no_selection() {
    let (app, _) = selection_app();

    let missing = selected(&app, "nothing of this name", &[]).unwrap_err();
    assert!(missing.contains("nothing of this name"), "{missing}");

    let none = selected(&app, "root", &[]).unwrap_err();
    assert!(none.contains("no selection"), "{none}");
}

#[test]
fn the_facts_propose_a_selected_for_every_widget_with_a_selection_and_all_hold() {
    let (app, _) = selection_app();
    let probe = Probe::new(app.world());

    let facts = WidgetsCheck::facts(&probe);

    for fact in &facts {
        assert_eq!(fact.run(&probe), Ok(()), "{fact:?}");
    }
    let of_lists = |index| Target::nth(index, Target::component::<List>());
    let wanted = [
        (of_lists(0), vec!["a"]),
        (of_lists(1), vec![]),
        (of_lists(2), vec!["a"]),
        (of_lists(3), vec![]),
        (of_lists(4), vec![]),
        (Target::component::<Combo>(), vec![]),
        (Target::component::<BreadCrumbs>(), vec!["a"]),
        (Target::component::<ColorPalette>(), vec![]),
    ];
    let wanted: Vec<_> = wanted
        .into_iter()
        .map(|(of, items)| WidgetsCheck::Selected {
            of,
            items: items.into_iter().map(str::to_owned).collect(),
        })
        .collect();
    assert_eq!(facts, wanted);
}

#[test]
fn a_recording_suggests_selected_for_the_selection_that_changed() {
    let (mut app, _) = selection_app();
    let list = named(&mut app, "one or more");
    let [_, b, _] = items_of(&app, list);
    let filter = NoiseFilter::default();
    let before = WorldSnapshot::take(app.world(), &filter);

    change(&mut app, list, move |s| s.push(b));

    let after = WorldSnapshot::take(app.world(), &filter);
    let suggested = suggest_checks(&before, &after, app.world());
    let wanted = Check::app(WidgetsCheck::Selected {
        of: Target::nth(2, Target::component::<List>()),
        items: vec!["a".to_owned(), "b".to_owned()],
    });
    assert!(suggested.contains(&wanted), "{suggested:#?}");
    let unchanged = Check::app(WidgetsCheck::Selected {
        of: Target::nth(0, Target::component::<List>()),
        items: vec!["a".to_owned()],
    });
    assert!(!suggested.contains(&unchanged), "{suggested:#?}");
}

#[test]
fn clicking_items_changes_what_selected_reports_in_a_scenario() {
    let first_list = || Target::nth(0, Target::component::<List>());
    let second_item_of_first_list = Target::nth(
        1,
        Target::within(first_list(), Target::component::<ItemView>()),
    );
    let selected = |of: Target, items: &[&str]| {
        Step::check(Check::app(WidgetsCheck::Selected {
            of,
            items: items.iter().map(ToString::to_string).collect(),
        }))
    };
    let scenario = Scenario::new("clicking an item selects it")
        .app_setup(WidgetsSetup::Lists)
        .steps([
            Step::wait(2),
            selected(first_list(), &["Netherlands"]),
            Step::move_to(second_item_of_first_list),
            Step::click(),
            selected(first_list(), &["Netherlands", "Canada"]),
            selected(
                Target::nth(2, Target::component::<List>()),
                &["Netherlands", "Canada"],
            ),
            selected(Target::nth(1, Target::component::<List>()), &["NL"]),
        ]);
    let report = play(&scenario);
    assert!(report.passed(), "{:#?}", report.failures());

    let wrong = Scenario::new("a wrong claim fails")
        .app_setup(WidgetsSetup::Lists)
        .steps([Step::wait(2), selected(first_list(), &["Canada"])]);
    let report = play(&wrong);
    assert!(!report.passed());
    assert!(
        report
            .failures()
            .iter()
            .any(|failure| failure.contains(r#"["Netherlands"] selected, not ["Canada"]"#)),
        "{:#?}",
        report.failures()
    );
}

fn vertical_thumb() -> Target {
    Target::within(
        Target::name("vertical scroll area"),
        Target::name("ScrollThumb"),
    )
}

fn vertical_contents() -> Target {
    Target::within(
        Target::name("vertical scroll area"),
        Target::component::<ScrollContents>(),
    )
}

#[test]
fn several_drag_moves_in_one_frame_scroll_by_the_sum_of_their_deltas() {
    let grab = Scenario::new("grab the thumb")
        .app_setup(WidgetsSetup::ScrollAreas)
        .steps([
            Step::wait(2),
            Step::move_to(vertical_thumb()),
            Step::press(),
        ]);
    let mut app = widgets_app();
    let report = grab.run_in(&mut app);
    assert!(report.passed(), "{:#?}", report.failures());

    let thumb = resolve(app.world(), &vertical_thumb()).unwrap().position;
    let contents = resolve(app.world(), &vertical_contents())
        .unwrap()
        .widget
        .unwrap();
    let scroll_y = |app: &App| app.world().get::<ScrollPosition>(contents).unwrap().0.y;
    let before = scroll_y(&app);

    // The scrollbar moves the contents by contents / bar times the drag distance.
    let node = app.world().get::<ComputedNode>(contents).unwrap();
    let scale = node.inverse_scale_factor();
    let bar = node.size().y * scale;
    let total = node.content_size().y * scale;
    let per_pixel = total / bar;

    // Three moves in one frame, as a high-rate mouse delivers them; each must count.
    let step = 5.0;
    let mut input = app
        .world_mut()
        .get_resource_mut::<SyntheticInput>()
        .unwrap();
    for moves in 1..=3_u8 {
        input.move_cursor(thumb + Vec2::new(0.0, step * f32::from(moves)));
    }
    app.update();

    let scrolled = scroll_y(&app) - before;
    let wanted = 3.0 * step * per_pixel;
    assert!(
        (scrolled - wanted).abs() < 1.0,
        "scrolled {scrolled}, wanted {wanted} (three moves of {step} px at {per_pixel} per pixel)"
    );
}

fn accessible_app() -> App {
    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    let mut described = AccessibilityNode::default();
    described.set_label("Answer");
    described.set_value("42");
    described.set_expanded(true);
    world.entity_mut(root).with_children(|root| {
        root.spawn((Node::default(), Name::new("described"), described));
        root.spawn((Node::default(), Name::new("plain")));
        root.spawn((PushButton::from_label("Off"), InteractionDisabled));
    });
    for _ in 0..3 {
        app.update();
    }
    app
}

fn accessible(
    app: &App,
    of: Target,
    role: Option<&str>,
    label: Option<&str>,
    value: Option<&str>,
    states: &[AccessibleState],
) -> CheckResult {
    WidgetsCheck::Accessible {
        of,
        role: role.map(ToString::to_string),
        label: label.map(ToString::to_string),
        value: value.map(ToString::to_string),
        states: states.to_vec(),
    }
    .run(&Probe::new(app.world()))
}

#[test]
fn accessible_passes_when_role_label_value_and_states_match() {
    let app = accessible_app();
    assert_eq!(
        accessible(
            &app,
            Target::name("described"),
            Some("Unknown"),
            Some("Answer"),
            Some("42"),
            &[AccessibleState::Expanded, AccessibleState::Enabled],
        ),
        Ok(())
    );
}

#[test]
fn accessible_does_not_check_what_it_is_not_given() {
    let app = accessible_app();
    assert_eq!(
        accessible(&app, Target::name("described"), None, None, None, &[]),
        Ok(())
    );
}

#[test]
fn accessible_names_a_different_role() {
    let app = accessible_app();
    assert_eq!(
        accessible(
            &app,
            Target::name("described"),
            Some("ComboBox"),
            None,
            None,
            &[]
        ),
        Err(r#"Name("described") has role Unknown, not ComboBox"#.to_owned())
    );
}

#[test]
fn accessible_names_a_different_label() {
    let app = accessible_app();
    assert_eq!(
        accessible(
            &app,
            Target::name("described"),
            None,
            Some("Question"),
            None,
            &[]
        ),
        Err(r#"Name("described") has label "Answer", not "Question""#.to_owned())
    );
}

#[test]
fn accessible_names_a_different_value() {
    let app = accessible_app();
    assert_eq!(
        accessible(&app, Target::name("described"), None, None, Some("43"), &[]),
        Err(r#"Name("described") has value "42", not "43""#.to_owned())
    );
}

#[test]
fn accessible_names_a_state_that_does_not_hold() {
    let app = accessible_app();
    assert_eq!(
        accessible(
            &app,
            Target::name("described"),
            None,
            None,
            None,
            &[AccessibleState::Collapsed]
        ),
        Err(r#"Name("described") is expanded, not Collapsed"#.to_owned())
    );
}

#[test]
fn accessible_names_every_difference() {
    let app = accessible_app();
    assert_eq!(
        accessible(
            &app,
            Target::name("described"),
            Some("Button"),
            None,
            None,
            &[AccessibleState::Disabled, AccessibleState::Hidden]
        ),
        Err(
            r#"Name("described") has role Unknown, not Button, is enabled, not Disabled, is shown, not Hidden"#
                .to_owned()
        )
    );
}

#[test]
fn accessible_asks_a_negative_state_to_be_set() {
    let app = accessible_app();
    assert_eq!(
        accessible(
            &app,
            Target::name("described"),
            None,
            None,
            None,
            &[AccessibleState::NotSelected, AccessibleState::NotToggled]
        ),
        Err(
            r#"Name("described") is neither selected nor not selected, not NotSelected, is neither toggled nor not toggled, not NotToggled"#
                .to_owned()
        )
    );
}

#[test]
fn accessible_reads_a_disabled_push_button() {
    let app = accessible_app();
    let button = || Target::role(WidgetRole::Button, "Off");
    assert_eq!(
        accessible(
            &app,
            button(),
            Some("Button"),
            None,
            None,
            &[AccessibleState::Disabled]
        ),
        Ok(())
    );
    assert_eq!(
        accessible(
            &app,
            button(),
            None,
            None,
            None,
            &[AccessibleState::Enabled]
        ),
        Err(r#"Role(role: Button, label: "Off") is disabled, not Enabled"#.to_owned())
    );
}

#[test]
fn accessible_fails_on_a_node_without_an_accessibility_node() {
    let app = accessible_app();
    assert_eq!(
        accessible(&app, Target::name("plain"), None, None, None, &[]),
        Err(r#"Name("plain") has no AccessibilityNode"#.to_owned())
    );
}

#[test]
fn a_capped_callout_moves_above_once_it_fits_there() {
    fn resize(app: &mut App, window_height: f32) {
        let world = app.world_mut();
        let (window, mut primary) = world
            .query_filtered::<(Entity, &mut Window), With<PrimaryWindow>>()
            .single_mut(world)
            .unwrap();
        primary.resolution.set(800.0, window_height);
        world.write_message(WindowResized {
            window,
            width: 800.0,
            height: window_height,
        });
    }
    fn place(app: &mut App, callout: Entity, window_height: f32, point_y: f32) -> (f32, f32) {
        resize(app, window_height);
        app.world_mut().get_mut::<CalloutAt>(callout).unwrap().0 = Vec2::new(100.0, point_y);
        for _ in 0..8 {
            app.update();
        }
        let world = app.world();
        let computed = world.get::<ComputedNode>(callout).unwrap();
        let scale = computed.inverse_scale_factor();
        let height = computed.size().y * scale;
        let center = world
            .get::<UiGlobalTransform>(callout)
            .unwrap()
            .translation
            .y
            * scale;
        (center - height / 2.0, height)
    }
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let callout = app
        .world_mut()
        .spawn((Callout::new("a line\n".repeat(12)), ChildOf(root)))
        .id();
    let (_, full) = place(&mut app, callout, 2000.0, 20.0);
    let (_, capped) = place(&mut app, callout, full / 2.0, 20.0);
    assert!(capped < full - 40.0, "capped: {capped} of {full}");
    // Below has room for the capped height but not the whole one; above has room for it all.
    let point_y = full + 40.0;
    let (top, height) = place(&mut app, callout, point_y + full, point_y);
    assert!((height - full).abs() < 1.0, "whole: {height} of {full}");
    assert!(
        (top + height - (point_y - 16.0)).abs() < 1.0,
        "above: {top} + {height}, point {point_y}"
    );
}

#[test]
fn a_long_tooltip_wraps_and_stays_inside_the_window() {
    /// The popup's and its text's rectangles in an app `window` big, for a node at `node_at`.
    fn show(window: Vec2, node_at: Vec2, text: &str) -> (Rect, Rect) {
        let mut app = widgets_app();
        let world = app.world_mut();
        let (entity, mut primary) = world
            .query_filtered::<(Entity, &mut Window), With<PrimaryWindow>>()
            .single_mut(world)
            .unwrap();
        primary.resolution.set(window.x, window.y);
        world.write_message(WindowResized {
            window: entity,
            width: window.x,
            height: window.y,
        });
        world.spawn(Camera2d);
        // A short text first, so the long one replaces it in a showing popup.
        let node = world
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(node_at.x),
                    top: px(node_at.y),
                    width: px(20),
                    height: px(20),
                    ..default()
                },
                Tooltip::new("Tip"),
            ))
            .id();
        app.update();
        app.world_mut()
            .insert_resource(InputFocus::from_entity(node));
        app.world_mut().insert_resource(InputFocusVisible(true));
        for _ in 0..60 {
            app.update();
        }
        app.world_mut().entity_mut(node).insert(Tooltip::new(text));
        for _ in 0..8 {
            app.update();
        }
        let world = app.world_mut();
        let (popup, children) = world
            .query_filtered::<(Entity, &Children), With<TooltipPopup>>()
            .single(world)
            .unwrap();
        let text = children[0];
        let rect = |entity| {
            let computed = world.get::<ComputedNode>(entity).unwrap();
            let transform = world.get::<UiGlobalTransform>(entity).unwrap();
            let scale = computed.inverse_scale_factor();
            Rect::from_center_size(transform.translation * scale, computed.size() * scale)
        };
        (rect(popup), rect(text))
    }

    let words = "word ".repeat(42);
    let unbroken = "w".repeat(210);
    let normal = Vec2::new(1280.0, 720.0);
    let narrow = Vec2::new(200.0, 600.0);
    for text in [&words, &unbroken] {
        for (window, node_at, width) in [
            (normal, Vec2::new(600.0, 100.0), 320.0),
            (normal, Vec2::new(1250.0, 100.0), 320.0),
            (narrow, Vec2::new(90.0, 100.0), 188.0),
            (normal, Vec2::new(600.0, 690.0), 320.0),
        ] {
            let (popup, label) = show(window, node_at, text);
            let case = format!("{window} {node_at}: {popup:?} {label:?}");
            assert!((popup.width() - width).abs() < 1.0, "{case}");
            assert!(popup.height() > 3.0 * 16.0, "not wrapped, {case}");
            assert!(
                popup.min.x >= 5.5 && popup.max.x <= window.x - 5.5,
                "{case}"
            );
            assert!(
                popup.min.y >= 5.5 && popup.max.y <= window.y - 5.5,
                "{case}"
            );
            assert!(
                label.min.x >= popup.min.x && label.max.x <= popup.max.x,
                "text runs out, {case}"
            );
            if node_at.y + 20.0 + popup.height() > window.y {
                assert!(popup.max.y <= node_at.y, "not above the node, {case}");
            }
        }
    }
}

#[derive(Resource)]
struct TargetImage(Handle<Image>);

fn image_target_app() -> App {
    let mut app = widgets_app();
    let (width, height) = DEFAULT_WINDOW_SIZE;
    let image = Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
    let handle = app
        .world_mut()
        .get_resource_mut::<Assets<Image>>()
        .unwrap()
        .add(image);
    app.world_mut()
        .get_resource_mut::<SyntheticInput>()
        .unwrap()
        .set_target(Some(NormalizedRenderTarget::Image(handle.clone().into())));
    // The synthetic pointer writes its own `PointerInput`; Bevy's mouse input would add one aimed at the window.
    app.insert_resource(PointerInputSettings {
        is_mouse_enabled: false,
        is_touch_enabled: false,
    })
    .insert_resource(TargetImage(handle))
    .add_systems(
        PostUpdate,
        draw_to_the_image
            .before(CameraUpdateSystems)
            .before(UiSystems::Prepare),
    );
    app
}

fn draw_to_the_image(
    image: Res<TargetImage>,
    mut images: ResMut<Assets<Image>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<(Entity, &mut RenderTarget), With<Camera>>,
    mut commands: Commands,
) {
    if let Some(window) = windows.iter().next() {
        let width = window.resolution.physical_width().max(1);
        let height = window.resolution.physical_height().max(1);
        if let Some(mut target) = images.get_mut(&image.0)
            && (target.width(), target.height()) != (width, height)
        {
            target.texture_descriptor.size.width = width;
            target.texture_descriptor.size.height = height;
            target.data = None;
        }
    }
    for (camera, mut target) in &mut cameras {
        if matches!(*target, RenderTarget::Window(_)) {
            *target = RenderTarget::Image(image.0.clone().into());
            commands.entity(camera).insert(IsDefaultUiCamera);
        }
    }
}

fn run_image_case(path: &str) {
    // Picking works for any render target; `RelativeCursorPosition` finds nothing without a window camera.
    let registry = Registry::default();
    let scenario = load_ron_file(path, &registry).unwrap();
    if scenario.disabled().is_some() {
        return;
    }
    let label = format!("{path} [drawn to image]");
    let mut app = image_target_app();
    registry.install(app.world_mut());
    let report = scenario.run_in(&mut app);
    assert_eq!(
        report.passed(),
        scenario.should_fail_reason().is_none(),
        "{label}: {}\n{:#?}",
        scenario
            .should_fail_reason()
            .map_or("scenario failed", |reason| reason),
        report.failures(),
    );
}

include!(concat!(env!("OUT_DIR"), "/image_scenario_tests.rs"));

#[test]
fn the_tooltip_scenario_passes_when_frames_are_shorter_than_a_sixtieth_of_a_second() {
    // Real-window frames can be shorter than 1/60 s, so wait on time, not a frame count.
    let registry = Registry::default();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/ron/tooltip_shows_after_hover_and_hides_on_leave.ron"
    );
    let scenario = load_ron_file(path, &registry).unwrap();
    let mut app = widgets_app();
    registry.install(app.world_mut());
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_micros(4_167),
    ));
    let report = scenario.run_in(&mut app);
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn the_toast_scenario_passes_when_frames_are_shorter_than_a_sixtieth_of_a_second() {
    // Real-window frames can be shorter than 1/60 s, so wait on time, not a frame count.
    let registry = Registry::default();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/ron/toast_shows_stacks_and_goes.ron"
    );
    let scenario = load_ron_file(path, &registry).unwrap();
    let mut app = widgets_app();
    registry.install(app.world_mut());
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_micros(4_167),
    ));
    let report = scenario.run_in(&mut app);
    assert!(report.passed(), "{:#?}", report.failures());
}

/// Fixed seeds for shuffling a schedule: never the clock, so a failure
/// reproduces from the seed it names.
/// The schedules this crate adds systems to, by name.
fn shuffled_schedules() -> [(&'static str, InternedScheduleLabel); 4] {
    [
        ("PreUpdate", PreUpdate.intern()),
        ("Update", Update.intern()),
        ("PostUpdate", PostUpdate.intern()),
        ("Last", Last.intern()),
    ]
}

fn shuffle(app: &mut App, schedule: InternedScheduleLabel, seed: u64) {
    app.edit_schedule(schedule, |schedule| {
        let mut settings = schedule.get_build_settings();
        settings.shuffle_seed = Some(seed);
        schedule.set_build_settings(settings);
        schedule.set_executor(SingleThreadedExecutor::new());
    });
}

fn run_shuffled_case(path: &str, schedule_name: &str, seed: u64) {
    let registry = Registry::default();
    let scenario = load_ron_file(path, &registry).unwrap();
    if scenario.disabled().is_some() {
        return;
    }
    let label = format!("{path} [schedule {schedule_name}, seed {seed}]");
    let mut app = widgets_app();
    registry.install(app.world_mut());
    let (_, schedule) = shuffled_schedules()
        .into_iter()
        .find(|(name, _)| *name == schedule_name)
        .expect("generated schedule must exist");
    shuffle(&mut app, schedule, seed);
    let report = scenario.run_in(&mut app);
    assert_eq!(
        report.passed(),
        scenario.should_fail_reason().is_none(),
        "{label}: {}\n{:#?}",
        scenario
            .should_fail_reason()
            .map_or("scenario failed", |reason| reason),
        report.failures(),
    );
}

include!(concat!(env!("OUT_DIR"), "/shuffled_scenario_tests.rs"));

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
fn a_swatch_picked_under_the_pointer_keeps_its_hover_highlight_in_a_window_and_in_an_image() {
    // slate-50 is light on the light theme, so the border is darkened: 0.8 while selected and hovered, 0.6 after.
    let swatch = || {
        Target::nth(
            0,
            Target::within(Target::name("palette"), Target::component::<ItemView>()),
        )
    };
    let scenario = Scenario::new("pick the first swatch")
        .app_setup(WidgetsSetup::ColorPalette)
        .steps([Step::wait(2), Step::move_to(swatch()), Step::click()]);
    for mut app in [widgets_app(), image_target_app()] {
        let report = scenario.run_in(&mut app);
        assert!(report.passed(), "{:#?}", report.failures());

        let world = app.world();
        let view = resolve(world, &swatch()).unwrap().widget.unwrap();
        let item = world.get::<ItemView>(view).unwrap().item();
        let color = world.get::<Item<Color>>(item).unwrap().data;
        let square = *world.get::<Children>(view).unwrap().first().unwrap();
        let border = world.get::<BorderColor>(square).unwrap().top;
        assert_eq!(border, color.darker(0.8), "selected and hovered");
    }
}

#[test]
fn picks_in_a_combo_over_several_items_leave_it_open_in_a_window_and_in_an_image() {
    let report = play(&picking_several_in_a_combo());
    assert!(report.passed(), "{:#?}", report.failures());
    let report = picking_several_in_a_combo().run_in(&mut image_target_app());
    assert!(report.passed(), "{:#?}", report.failures());
}

fn chip_lines(width: f32) -> usize {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let wrapper = app
        .world_mut()
        .spawn((
            Node {
                width: px(width),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let chips = app
        .world_mut()
        .spawn((
            FilterChips,
            Selection::builder().one().build_with_items(
                [
                    Chip::with_count("All", 4),
                    Chip::with_count("Running", 2),
                    Chip::with_count("At stop", 1),
                    Chip::with_count("Problems", 1),
                ]
                .map(|data| Item { data }),
            ),
            ChildOf(wrapper),
        ))
        .id();
    for _ in 0..6 {
        app.update();
    }
    let children = app.world().entity(chips).get::<Children>().unwrap();
    let mut lines = children
        .iter()
        .filter(|c| app.world().entity(*c).contains::<ChipView>())
        .map(|c| {
            app.world()
                .get::<UiGlobalTransform>(c)
                .unwrap()
                .translation
                .y
                .round() as i32
        })
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 4, "four chips");
    lines.sort_unstable();
    lines.dedup();
    lines.len()
}

#[test]
fn filter_chips_wrap_onto_more_lines_in_a_narrower_row() {
    assert_eq!(
        chip_lines(2000.0),
        1,
        "a wide row holds the chips on one line"
    );
    assert!(
        chip_lines(100.0) > 1,
        "a row narrower than the chips wraps them"
    );
}

fn panel_body_height(rows: usize) -> (f32, f32) {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let panel = app
        .world_mut()
        .spawn((
            Panel::new("Trains").with_max_body_height(200.0).unwrap(),
            ChildOf(root),
        ))
        .id();
    let refs = *app.world().get::<PanelRefs>(panel).unwrap();
    for _ in 0..rows {
        app.world_mut().spawn((
            Node {
                height: px(50),
                width: px(100),
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(refs.body()),
        ));
    }
    for _ in 0..6 {
        app.update();
    }
    let height = |e: Entity| {
        let computed = app.world().get::<ComputedNode>(e).unwrap();
        computed.size().y * computed.inverse_scale_factor()
    };
    let overflow = {
        let contents = *app
            .world()
            .get::<Children>(refs.scroll_area())
            .unwrap()
            .first()
            .unwrap();
        let computed = app.world().get::<ComputedNode>(contents).unwrap();
        (computed.content_size().y - computed.size().y) * computed.inverse_scale_factor()
    };
    (height(refs.scroll_area()), overflow)
}

#[test]
fn a_panel_body_grows_with_its_content_up_to_its_maximum_and_then_scrolls() {
    let (short, short_overflow) = panel_body_height(2);
    // Content 100 plus 3 px of scroll-content padding per side for focus rings.
    assert!((short - 106.0).abs() < 1.5, "grows to its content: {short}");
    assert!(short_overflow < 1.0, "nothing to scroll: {short_overflow}");

    let (tall, tall_overflow) = panel_body_height(10);
    assert!((tall - 200.0).abs() < 1.5, "stops at the maximum: {tall}");
    assert!(
        (tall_overflow - 306.0).abs() < 1.5,
        "the rest scrolls: {tall_overflow}"
    );
}

#[test]
fn a_panel_body_with_control_groups_scrolls_past_its_maximum_height() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let panel = app
        .world_mut()
        .spawn((
            Panel::new("Controls").with_max_body_height(100.0).unwrap(),
            ChildOf(root),
        ))
        .id();
    let body = app.world().get::<PanelRefs>(panel).unwrap().body();
    for index in 0..12 {
        let group = app
            .world_mut()
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    flex_shrink: 0.0,
                    ..default()
                },
                ChildOf(body),
            ))
            .id();
        let row = app
            .world_mut()
            .spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    ..default()
                },
                ChildOf(group),
            ))
            .id();
        app.world_mut().spawn((
            PushButton::from_label(format!("Action {}", index + 1)),
            ChildOf(row),
        ));
        app.world_mut().spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["Red", "White", "Blue", "Yellow"].map(Item::new)),
            ChildOf(row),
        ));
        app.world_mut()
            .spawn((Slider::new(0.5, 0.0, 1.0).unwrap(), ChildOf(group)));
        app.world_mut().spawn((
            NumericStepper::default(),
            Value::new_u8(index, 0, 20, 1).unwrap(),
            ChildOf(group),
        ));
    }
    for _ in 0..6 {
        app.update();
    }
    let refs = app.world().get::<PanelRefs>(panel).unwrap();
    let area = refs.scroll_area();
    let contents = *app.world().get::<Children>(area).unwrap().first().unwrap();
    let computed = app.world().get::<ComputedNode>(contents).unwrap();
    let overflow =
        (computed.content_size().y - computed.size().y) * computed.inverse_scale_factor();
    assert!(
        overflow > 1.0,
        "control panel should scroll, overflow is {overflow}"
    );
}

fn list_scroll_area_height(rows: usize) -> (f32, f32) {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let area = app
        .world_mut()
        .spawn((
            Node {
                width: px(200),
                max_height: px(200),
                ..default()
            },
            ScrollArea::bundle(
                move |parent: &mut ChildSpawner| {
                    parent.spawn((
                        List,
                        Selection::builder()
                            .one()
                            .build_with_items((1..=rows).map(|n| Item::new(format!("Row {n}")))),
                    ));
                },
                true,
                false,
            ),
            ChildOf(root),
        ))
        .id();
    for _ in 0..6 {
        app.update();
    }
    let height = {
        let computed = app.world().get::<ComputedNode>(area).unwrap();
        computed.size().y * computed.inverse_scale_factor()
    };
    let contents = *app.world().get::<Children>(area).unwrap().first().unwrap();
    let computed = app.world().get::<ComputedNode>(contents).unwrap();
    let overflow =
        (computed.content_size().y - computed.size().y) * computed.inverse_scale_factor();
    (height, overflow)
}

#[test]
fn a_list_in_a_scroll_area_with_a_maximum_height_grows_with_its_rows_and_then_scrolls() {
    let (short, short_overflow) = list_scroll_area_height(2);
    assert!(short < 200.0, "grows to its rows: {short}");
    assert!(short_overflow < 1.0, "nothing to scroll: {short_overflow}");

    let (tall, tall_overflow) = list_scroll_area_height(30);
    assert!((tall - 200.0).abs() < 1.5, "stops at the maximum: {tall}");
    assert!(tall_overflow > 100.0, "the rest scrolls: {tall_overflow}");
}

fn text_widgets_app() -> App {
    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((Label::title("Trains"), Name::new("title")));
        root.spawn((Pill::new("Running"), Name::new("pill")));
        root.spawn((Kbd::new("Esc"), Name::new("kbd")));
        root.spawn((
            IconButton::new(Handle::default(), "Warnings", IconButtonSize::Regular),
            Badge::count(3),
            Name::new("warnings"),
        ));
    });
    for _ in 0..4 {
        app.update();
    }
    app
}

fn accessibility_node(app: &mut App, name: &str) -> AccessibilityNode {
    let entity = named(app, name);
    app.world()
        .get::<AccessibilityNode>(entity)
        .unwrap()
        .clone()
}

#[test]
fn a_label_lies_where_its_parents_align_items_puts_it() {
    for flex_direction in [FlexDirection::Row, FlexDirection::Column] {
        for align_items in [
            AlignItems::FlexStart,
            AlignItems::Center,
            AlignItems::FlexEnd,
            AlignItems::Stretch,
        ] {
            let mut app = widgets_app();
            let world = app.world_mut();
            let root = spawn_camera_and_root(world);
            let parent = world
                .spawn((
                    Node {
                        width: Val::Px(300.0),
                        height: Val::Px(300.0),
                        flex_direction,
                        align_items,
                        ..default()
                    },
                    ChildOf(root),
                ))
                .id();
            let label = world.spawn((Label::regular("Row"), ChildOf(parent))).id();
            for _ in 0..4 {
                app.update();
            }

            // Start and end of the node along the parent's cross axis.
            let span = |entity| {
                let node = app.world().get::<ComputedNode>(entity).unwrap();
                let center = app
                    .world()
                    .get::<UiGlobalTransform>(entity)
                    .unwrap()
                    .translation;
                let (center, size) = match flex_direction {
                    FlexDirection::Row => (center.y, node.size().y),
                    _ => (center.x, node.size().x),
                };
                (center - size / 2.0, center + size / 2.0)
            };
            let (start, end) = span(parent);
            let (label_start, label_end) = span(label);
            let near = |a: f32, b: f32| (a - b).abs() <= 1.0;
            let placed = match align_items {
                AlignItems::FlexStart => near(label_start, start) && label_end < end,
                AlignItems::FlexEnd => near(label_end, end) && label_start > start,
                AlignItems::Center => {
                    near(label_start - start, end - label_end) && label_start > start
                }
                _ => near(label_start, start) && near(label_end, end),
            };
            assert!(
                placed,
                "{flex_direction:?} {align_items:?}: {label_start}..{label_end} in {start}..{end}"
            );
        }
    }
}

#[test]
fn a_label_is_a_label_with_its_text_as_value_that_follows_a_new_label() {
    let mut app = text_widgets_app();
    let node = accessibility_node(&mut app, "title");
    assert_eq!(format!("{:?}", node.role()), "Label");
    assert_eq!(node.value(), Some("Trains"));

    let entity = named(&mut app, "title");
    app.world_mut()
        .entity_mut(entity)
        .insert(Label::title("Stops"));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(accessibility_node(&mut app, "title").value(), Some("Stops"));
}

#[test]
fn a_pill_is_a_status_named_by_its_text_as_given() {
    let mut app = text_widgets_app();
    let node = accessibility_node(&mut app, "pill");
    assert_eq!(format!("{:?}", node.role()), "Status");
    assert_eq!(node.label(), Some("Running"));
}

#[test]
fn a_toast_is_a_live_status_that_ignores_the_pointer_and_stacks_newest_last() {
    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    world.spawn((Toast::new("First"), Name::new("first"), ChildOf(root)));
    world.spawn((Toast::new("Second"), Name::new("second"), ChildOf(root)));
    for _ in 0..4 {
        app.update();
    }
    let node = accessibility_node(&mut app, "first");
    assert_eq!(format!("{:?}", node.role()), "Status");
    assert_eq!(node.label(), Some("First"));
    assert_eq!(format!("{:?}", node.live()), "Some(Polite)");

    let first = named(&mut app, "first");
    let second = named(&mut app, "second");
    let stack = app
        .world_mut()
        .query_filtered::<Entity, With<ToastStack>>()
        .single(app.world())
        .unwrap();
    let children: Vec<Entity> = app.world().get::<Children>(stack).unwrap().to_vec();
    assert_eq!(children, [first, second]);
    let pickable = app.world().get::<Pickable>(first).unwrap();
    assert!(!pickable.should_block_lower && !pickable.is_hoverable);
}

#[test]
fn a_kbd_is_a_label_with_the_key_as_value() {
    let mut app = text_widgets_app();
    let node = accessibility_node(&mut app, "kbd");
    assert_eq!(format!("{:?}", node.role()), "Label");
    assert_eq!(node.value(), Some("Esc"));
}

#[test]
fn a_badge_describes_its_button_and_is_not_in_the_tree_itself() {
    let mut app = text_widgets_app();
    let node = accessibility_node(&mut app, "warnings");
    assert_eq!(node.label(), Some("Warnings"));
    assert_eq!(node.description(), Some("3"));
    let badge = named(&mut app, "Badge");
    assert!(app.world().get::<AccessibilityNode>(badge).is_none());

    let entity = named(&mut app, "warnings");
    app.world_mut().entity_mut(entity).insert(Badge::count(4));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        accessibility_node(&mut app, "warnings").description(),
        Some("4")
    );

    app.world_mut().entity_mut(entity).remove::<Badge>();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(accessibility_node(&mut app, "warnings").description(), None);
}

fn accessible_step(
    of: Target,
    role: &str,
    label: Option<&str>,
    states: &[AccessibleState],
) -> Step {
    Step::check(Check::app(WidgetsCheck::Accessible {
        of,
        role: Some(role.to_owned()),
        label: label.map(ToString::to_string),
        value: None,
        states: states.to_vec(),
    }))
}

#[test]
fn a_gallery_is_a_radio_group_whose_toggle_follows_the_picked_card() {
    let card = |label: &str| {
        Target::within(
            Target::name("vehicles"),
            Target::role(WidgetRole::Button, label),
        )
    };
    let scenario = Scenario::new("a gallery is a radio group")
        .setup(|world| {
            let root = spawn_camera_and_root(world);
            world.spawn((
                Gallery,
                Name::new("vehicles"),
                AccessibleLabel::new("Vehicles"),
                Selection::builder().one().build_with_items(
                    [
                        ("Steam", "Locomotives"),
                        ("Diesel", "Locomotives"),
                        ("Boxcar", "Wagons"),
                    ]
                    .map(|(label, group)| Item {
                        data: GalleryCard::new(Handle::default(), label, group),
                    }),
                ),
                ChildOf(root),
            ));
        })
        .steps([
            Step::wait(2),
            accessible_step(
                Target::name("vehicles"),
                "RadioGroup",
                Some("Vehicles"),
                &[],
            ),
            accessible_step(
                card("Steam"),
                "RadioButton",
                Some("Steam"),
                &[AccessibleState::Toggled],
            ),
            accessible_step(
                card("Boxcar"),
                "RadioButton",
                Some("Boxcar"),
                &[AccessibleState::NotToggled],
            ),
            Step::move_to(card("Boxcar")),
            Step::click(),
            Step::wait(1),
            accessible_step(
                card("Boxcar"),
                "RadioButton",
                Some("Boxcar"),
                &[AccessibleState::Toggled],
            ),
            accessible_step(
                card("Steam"),
                "RadioButton",
                Some("Steam"),
                &[AccessibleState::NotToggled],
            ),
        ]);
    let report = play(&scenario);
    assert!(report.passed(), "{:?}", report.failures());
}

#[test]
fn a_toolbar_is_a_toolbar_of_buttons_toggled_while_their_tool_is_active() {
    let tool = |label: &str| {
        Target::within(
            Target::name("tools"),
            Target::role(WidgetRole::Button, label),
        )
    };
    let scenario = Scenario::new("a toolbar is a toolbar of toggle buttons")
        .setup(|world| {
            let root = spawn_camera_and_root(world);
            world.spawn((
                Toolbar::new(ToolbarStyle::Filled),
                Name::new("tools"),
                Selection::builder()
                    .zero_or_one()
                    .build_with_items(["Rail", "Road"].map(|label| Item {
                        data: Tool::new(Handle::default(), label),
                    })),
                ChildOf(root),
            ));
        })
        .steps([
            Step::wait(2),
            accessible_step(Target::name("tools"), "Toolbar", None, &[]),
            accessible_step(
                tool("Rail"),
                "Button",
                Some("Rail"),
                &[AccessibleState::NotToggled],
            ),
            Step::move_to(tool("Rail")),
            Step::click(),
            Step::wait(1),
            accessible_step(
                tool("Rail"),
                "Button",
                Some("Rail"),
                &[AccessibleState::Toggled],
            ),
            accessible_step(
                tool("Road"),
                "Button",
                Some("Road"),
                &[AccessibleState::NotToggled],
            ),
            Step::click(),
            Step::wait(1),
            accessible_step(
                tool("Rail"),
                "Button",
                Some("Rail"),
                &[AccessibleState::NotToggled],
            ),
        ]);
    let report = play(&scenario);
    assert!(report.passed(), "{:?}", report.failures());
}

#[test]
fn the_cursor_overlays_roots_get_no_ui_root() {
    let mut app = App::new();
    app.add_plugins((
        bevy_stagecraft::HeadlessPlugins::default(),
        bevy_stagecraft::overlay::CursorOverlayPlugin,
    ));
    app.init_resource::<ClearColor>();
    app.add_plugins(bevy_pluim::WidgetsPlugin);
    app.finish();
    app.cleanup();
    spawn_camera_and_root(app.world_mut());
    app.update();
    app.update();

    let roots = app
        .world_mut()
        .query_filtered::<Entity, With<bevy_pluim::UiRoot>>()
        .iter(app.world())
        .count();
    assert_eq!(roots, 1, "only the app's own root is a UiRoot");
}

fn virtual_list_and_contents(app: &mut App) -> (Entity, Entity) {
    let world = app.world_mut();
    let list = world
        .query_filtered::<Entity, With<VirtualList>>()
        .single(world)
        .unwrap();
    let contents = world
        .query_filtered::<Entity, With<ScrollContents>>()
        .single(world)
        .unwrap();
    (list, contents)
}

fn rows_and_entities(app: &mut App) -> (usize, usize) {
    let world = app.world_mut();
    let rows = world.query::<&VirtualListRow>().iter(world).count();
    let entities = world.query::<Entity>().iter(world).count();
    (rows, entities)
}

fn shown_rows(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut rows: Vec<(usize, String)> = world
        .query::<(&VirtualListRow, &Node, &Children)>()
        .iter(world)
        .filter(|(_, node, _)| node.display != Display::None)
        .filter_map(|(row, _, children)| {
            let text = children.iter().find_map(|child| world.get::<Text>(child))?;
            Some((row.shown?.index, text.0.clone()))
        })
        .collect();
    rows.sort_unstable();
    rows.into_iter().map(|(_, text)| text).collect()
}

#[test]
fn a_virtual_list_of_ten_thousand_rows_keeps_its_entities_bounded_at_any_scroll_position() {
    let mut app = widgets_app();
    WidgetsSetup::VirtualList.build(app.world_mut()).unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (list, contents) = virtual_list_and_contents(&mut app);
    let (rows, entities) = rows_and_entities(&mut app);
    assert_eq!(rows, 13);
    assert_eq!(
        shown_rows(&mut app).first().map(String::as_str),
        Some("Row 1")
    );

    for scroll in [1_000.0, 140_000.0, 279_000.0, 50_000.0, 1_000_000.0] {
        app.world_mut()
            .entity_mut(contents)
            .insert(ScrollPosition(Vec2::new(0.0, scroll)));
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(rows_and_entities(&mut app), (rows, entities), "at {scroll}");
    }
    let shown = shown_rows(&mut app);
    assert_eq!(shown.last().map(String::as_str), Some("Row 10000"));
    assert_eq!(shown.len(), rows);

    let items = list;
    app.world_mut()
        .spawn((Item::new("Row 10001"), ItemOf(items)));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(rows_and_entities(&mut app), (rows, entities + 1));
    assert_eq!(
        app.world().get::<ItemValues>(items).map(ItemValues::len),
        Some(10_001)
    );
}

fn shown_row_positions(app: &mut App) -> Vec<(usize, Option<usize>, Option<usize>)> {
    let world = app.world_mut();
    let mut rows: Vec<_> = world
        .query::<(&VirtualListRow, &Node, &AccessibilityNode)>()
        .iter(world)
        .filter(|(_, node, _)| node.display != Display::None)
        .filter_map(|(row, _, node)| {
            Some((row.shown?.index, node.position_in_set(), node.size_of_set()))
        })
        .collect();
    rows.sort_unstable();
    rows
}

#[test]
fn a_virtual_list_tells_a_screen_reader_where_each_row_is_among_all_its_items() {
    // A screen reader reads a pooled row as item 5,001 of 10,000, not one of 13 rows.
    let mut app = widgets_app();
    WidgetsSetup::VirtualList.build(app.world_mut()).unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (list, contents) = virtual_list_and_contents(&mut app);
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(list)
            .and_then(|node| node.size_of_set()),
        Some(10_000)
    );
    let first = shown_row_positions(&mut app);
    assert_eq!(first.first(), Some(&(0, Some(1), Some(10_000))));

    app.world_mut()
        .entity_mut(contents)
        .insert(ScrollPosition(Vec2::new(0.0, 5_000.0 * 28.0)));
    for _ in 0..3 {
        app.update();
    }
    let shown = shown_row_positions(&mut app);
    assert_eq!(shown.len(), 13);
    assert!(shown.iter().any(|(index, ..)| *index == 5_000));
    for (index, position, size) in shown {
        assert_eq!(
            (position, size),
            (Some(index + 1), Some(10_000)),
            "row of item {index}"
        );
    }
}

#[test]
fn a_separated_virtual_list_scrolled_by_gapped_rows_shows_the_rows_in_view_with_their_positions() {
    let mut app = widgets_app();
    WidgetsSetup::SeparatedVirtualList
        .build(app.world_mut())
        .unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (_, contents) = virtual_list_and_contents(&mut app);
    app.world_mut()
        .entity_mut(contents)
        .insert(ScrollPosition(Vec2::new(
            0.0,
            5_000.0f32.mul_add(46.0, 6.0),
        )));
    for _ in 0..3 {
        app.update();
    }
    let shown = shown_row_positions(&mut app);
    assert_eq!(shown.len(), 10);
    assert_eq!(shown.first().map(|(index, ..)| *index), Some(4_997));
    for (index, position, size) in shown {
        assert_eq!(
            (position, size),
            (Some(index + 1), Some(10_000)),
            "row of item {index}"
        );
    }
}

#[test]
fn a_grouped_virtual_list_gives_header_rows_and_item_rows_their_own_heights_at_any_scroll_position()
{
    let mut app = widgets_app();
    WidgetsSetup::GroupedVirtualList
        .build(app.world_mut())
        .unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (list, contents) = virtual_list_and_contents(&mut app);
    let group = 49.0f32.mul_add(28.0, 40.0);
    for (scroll, first) in [
        (0.0, 0),
        (group.mul_add(3.0, 10.0), 150),
        (group * 199.0, 9_950),
    ] {
        app.world_mut()
            .entity_mut(contents)
            .insert(ScrollPosition(Vec2::new(0.0, scroll)));
        for _ in 0..3 {
            app.update();
        }
        let world = app.world_mut();
        let height = world.get::<Node>(list).unwrap().height;
        assert_eq!(height, Val::Px(200.0 * group));
        let mut shown = 0;
        for (row, node) in world.query::<(&VirtualListRow, &Node)>().iter(world) {
            let Some(ShownItem { index, .. }) = row.shown else {
                continue;
            };
            shown += 1;
            let header = index % 50 == 0;
            assert_eq!(node.height, Val::Px(if header { 40.0 } else { 28.0 }));
            let groups = (index / 50) as f32;
            let within = (index % 50) as f32;
            let top = groups.mul_add(
                group,
                if header {
                    0.0
                } else {
                    (within - 1.0).mul_add(28.0, 40.0)
                },
            );
            assert_eq!(node.top, Val::Px(top), "row {index}");
            assert!(
                index + 20 >= first && index <= first + 20,
                "row {index} near {first}"
            );
        }
        assert!(shown >= 8);
    }
}

#[test]
fn a_virtual_list_row_that_shows_no_item_has_no_position_among_the_items() {
    // Most pool rows show nothing and must not read as item 9,999 of 3.
    let mut app = widgets_app();
    WidgetsSetup::VirtualList.build(app.world_mut()).unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (list, contents) = virtual_list_and_contents(&mut app);
    app.world_mut()
        .entity_mut(contents)
        .insert(ScrollPosition(Vec2::new(0.0, 1_000_000.0)));
    for _ in 0..3 {
        app.update();
    }
    let world = app.world_mut();
    let items: Vec<Entity> = world
        .query::<(Entity, &ItemOf)>()
        .iter(world)
        .filter(|(_, item_of)| item_of.0 == list)
        .map(|(item, _)| item)
        .collect();
    assert_eq!(items.len(), 10_000);
    for &item in items.iter().skip(3) {
        world.despawn(item);
    }
    for _ in 0..3 {
        app.update();
    }

    let world = app.world_mut();
    let rows: Vec<_> = world
        .query::<(&VirtualListRow, &AccessibilityNode)>()
        .iter(world)
        .map(|(row, node)| {
            (
                row.shown.map(|shown| shown.index),
                node.position_in_set(),
                node.size_of_set(),
            )
        })
        .collect();
    assert_eq!(rows.len(), 13);
    let empty = rows.iter().filter(|(index, ..)| index.is_none()).count();
    assert_eq!(empty, 10, "rows showing no item: {rows:?}");
    for (index, position, size) in rows {
        match index {
            Some(index) => assert_eq!((position, size), (Some(index + 1), Some(3)), "{index}"),
            None => assert_eq!((position, size), (None, None), "a row showing no item"),
        }
    }
}

/// Each row's item text (`None` when it shows no item) and accessible label.
fn row_names(app: &mut App) -> Vec<(Option<String>, Option<String>)> {
    let world = app.world_mut();
    let mut rows = world.query::<(&VirtualListRow, &AccessibilityNode)>();
    rows.iter(world)
        .map(|(row, node)| {
            let item = row.shown.and_then(|shown| {
                let item = world.get::<Item<String>>(shown.item)?;
                Some(item.data.clone())
            });
            (item, node.label().map(str::to_string))
        })
        .collect()
}

fn row_ticks(app: &mut App) -> Vec<bevy::ecs::change_detection::Tick> {
    let world = app.world_mut();
    let mut rows = world.query_filtered::<Ref<AccessibilityNode>, With<VirtualListRow>>();
    rows.iter(world).map(|node| node.last_changed()).collect()
}

#[test]
fn virtual_list_rows_are_named_by_their_item_through_scrolling_and_edits() {
    let mut app = widgets_app();
    WidgetsSetup::VirtualList.build(app.world_mut()).unwrap();
    for _ in 0..4 {
        app.update();
    }
    let (_, contents) = virtual_list_and_contents(&mut app);
    for offset in [0.0, 1.0, 7.0, 5_000.0, 9_990.0, 3.0] {
        app.world_mut()
            .entity_mut(contents)
            .insert(ScrollPosition(Vec2::new(0.0, offset * 28.0)));
        // One frame: a row never keeps the name of the item it showed before.
        app.update();
        let names = row_names(&mut app);
        assert!(names.iter().any(|(item, _)| item.is_some()));
        for (item, name) in names {
            assert_eq!(name, item, "scrolled to {offset}");
        }
    }

    let shown = app
        .world_mut()
        .query::<&VirtualListRow>()
        .iter(app.world())
        .find_map(|row| row.shown)
        .unwrap();
    app.world_mut()
        .get_mut::<Item<String>>(shown.item)
        .unwrap()
        .data = "Renamed".into();
    app.update();
    let renamed = (Some("Renamed".into()), Some("Renamed".into()));
    assert!(row_names(&mut app).contains(&renamed));

    app.update();
    let before = row_ticks(&mut app);
    app.update();
    app.update();
    assert_eq!(row_ticks(&mut app), before, "an idle frame writes no node");

    let items: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<ItemOf>>()
        .iter(app.world())
        .collect();
    for item in items.into_iter().skip(3) {
        app.world_mut().despawn(item);
    }
    for _ in 0..3 {
        app.update();
    }
    for (item, name) in row_names(&mut app) {
        assert_eq!(name, item, "after the items went");
    }
}

#[test]
fn a_custom_virtual_list_row_loses_the_apps_name_when_handed_to_another_item() {
    // Names the first 100 items only, on the node or by an `AccessibleLabel`.
    fn create(
        spawner: In<ItemViewSpawner>,
        items: Query<&Item<String>>,
        mut nodes: Query<&mut AccessibilityNode>,
        mut commands: Commands,
    ) {
        let number = items
            .get(spawner.item)
            .ok()
            .and_then(|item| item.data.parse::<u32>().ok())
            .filter(|number| *number < 100);
        let Some(number) = number else {
            return;
        };
        let name = format!("App {number}");
        if number % 2 == 0 {
            if let Ok(mut node) = nodes.get_mut(spawner.view) {
                node.set_label(name);
            }
        } else {
            commands
                .entity(spawner.view)
                .insert(AccessibleLabel::new(name));
        }
    }

    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let create = app.world_mut().register_system(create);
    let area = app
        .world_mut()
        .spawn((
            Node {
                height: px(100),
                overflow: Overflow::scroll_y(),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let list = app
        .world_mut()
        .spawn((
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            ItemViewCreator::new(create),
            Selection::builder()
                .zero_or_more()
                .build_with_items(Vec::<Item<String>>::new()),
            ChildOf(area),
        ))
        .id();
    for index in 0..1_000 {
        app.world_mut()
            .spawn((Item::new(index.to_string()), ItemOf(list)));
    }
    for _ in 0..4 {
        app.update();
    }
    for (offset, named) in [(0.0, true), (500.0, false), (3.0, true)] {
        app.world_mut()
            .entity_mut(area)
            .insert(ScrollPosition(Vec2::new(0.0, offset * 28.0)));
        app.update();
        let names = row_names(&mut app);
        assert!(names.iter().any(|(item, _)| item.is_some()));
        for (item, name) in names {
            let wanted = item.filter(|_| named).map(|item| format!("App {item}"));
            assert_eq!(name, wanted, "scrolled to {offset}");
        }
    }
}

#[test]
fn a_first_page_down_on_a_virtual_list_without_an_active_row_lands_on_the_first_item() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let mut list = Entity::PLACEHOLDER;
    app.world_mut().entity_mut(root).with_children(|root| {
        list = root
            .spawn((
                VirtualList::new(RowHeight::new(28.0).unwrap()),
                Selection::builder()
                    .zero_or_more()
                    .build_with_items(Vec::<Item<String>>::new()),
            ))
            .id();
    });
    for _ in 0..3 {
        app.update();
    }
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(list, FocusCause::Navigated);
    app.update();
    let first = app
        .world_mut()
        .spawn((Item::new("Row 1".to_string()), ItemOf(list)))
        .id();
    for index in 2..=100 {
        app.world_mut()
            .spawn((Item::new(format!("Row {index}")), ItemOf(list)));
    }
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(active_row(&app, list), None);

    send_key(&mut app, KeyCode::PageDown, ButtonState::Pressed, false);
    app.update();

    let row = active_row(&app, list).unwrap();
    assert_eq!(
        app.world()
            .get::<VirtualListRow>(row)
            .and_then(|row| row.shown.map(|shown| shown.item)),
        Some(first)
    );
}

fn virtual_row_with_button(
    spawner: In<ItemViewSpawner>,
    items: Query<&Item<String>>,
    mut commands: Commands,
) {
    let Ok(item) = items.get(spawner.item) else {
        return;
    };
    let label = format!("In row {}", item.data);
    commands.entity(spawner.view).with_children(|view| {
        view.spawn((
            Name::new(label.clone()),
            PushButton::from_label(label),
            Node {
                width: px(90),
                ..default()
            },
        ));
    });
}

fn spawn_virtual_list_with_creator(world: &mut World) {
    let create = world.register_system(virtual_row_with_button);
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("creator scroll area"),
            Node {
                width: px(240),
                height: px(200),
                ..default()
            },
            ScrollArea::bundle(
                move |parent: &mut ChildSpawner| {
                    parent.spawn((
                        Name::new("creator list"),
                        VirtualList::new(RowHeight::new(48.0).unwrap()),
                        ItemViewCreator::new(create),
                        Selection::builder()
                            .one()
                            .build_with_items((1..=100).map(|row| Item::new(format!("Row {row}")))),
                    ));
                },
                true,
                false,
            ),
        ));
    });
}

fn shown_rows_with_children(app: &mut App) -> Vec<(String, Vec<String>)> {
    let world = app.world_mut();
    let mut rows: Vec<(usize, String, Vec<String>)> = world
        .query::<(&VirtualListRow, &Node, Option<&Children>)>()
        .iter(world)
        .filter(|(_, node, _)| node.display != Display::None)
        .filter_map(|(row, _, children)| {
            let item = world.get::<Item<String>>(row.shown?.item)?.data.clone();
            let names = children
                .into_iter()
                .flatten()
                .filter_map(|child| world.get::<Name>(*child))
                .map(|name| name.as_str().to_owned())
                .collect();
            Some((row.shown?.index, item, names))
        })
        .collect();
    rows.sort_unstable();
    rows.into_iter()
        .map(|(_, item, names)| (item, names))
        .collect()
}

#[derive(Resource, Default)]
struct InsertedRows(Vec<Option<ShownItem>>);

#[test]
fn a_virtual_list_row_shows_an_item_with_its_index_or_nothing_and_an_insert_observer_gets_both() {
    let mut app = widgets_app();
    app.init_resource::<InsertedRows>();
    app.add_observer(
        |t: On<Insert<VirtualListRow>>,
         rows: Query<&VirtualListRow>,
         mut seen: ResMut<InsertedRows>| {
            if let Ok(row) = rows.get(t.event_target()) {
                seen.0.push(row.shown);
            }
        },
    );
    spawn_virtual_list_with_creator(app.world_mut());
    for _ in 0..4 {
        app.update();
    }

    let world = app.world_mut();
    let shown: Vec<_> = world
        .query::<&VirtualListRow>()
        .iter(world)
        .filter_map(|row| row.shown)
        .collect();
    assert!(!shown.is_empty());
    for ShownItem { index, item } in shown {
        let text = world.get::<Item<String>>(item).unwrap().data.clone();
        assert_eq!(text, format!("Row {}", index + 1));
    }

    let seen = &app.world().get_resource::<InsertedRows>().unwrap().0;
    assert!(seen.iter().any(Option::is_some), "no insert showed an item");
    assert!(seen.iter().flatten().all(|shown| shown.index < 100));
}

#[test]
fn a_virtual_list_runs_its_creator_again_for_a_row_handed_to_another_item() {
    let mut app = widgets_app();
    spawn_virtual_list_with_creator(app.world_mut());
    for _ in 0..4 {
        app.update();
    }
    let assert_each_row_holds_one_button_for_its_item = |app: &mut App| {
        let rows = shown_rows_with_children(app);
        assert!(!rows.is_empty());
        for (item, children) in rows {
            assert_eq!(children, [format!("In row {item}")], "row of {item}");
        }
    };
    assert_each_row_holds_one_button_for_its_item(&mut app);
    let (rows, entities) = rows_and_entities(&mut app);
    let first = shown_rows_with_children(&mut app);
    assert_eq!(first.first().map(|(item, _)| item.as_str()), Some("Row 1"));

    let contents = app
        .world_mut()
        .query_filtered::<Entity, With<ScrollContents>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .entity_mut(contents)
        .insert(ScrollPosition(Vec2::new(0.0, 2_400.0)));
    for _ in 0..3 {
        app.update();
    }

    assert_each_row_holds_one_button_for_its_item(&mut app);
    let scrolled = shown_rows_with_children(&mut app);
    assert!(
        scrolled.iter().all(|row| !first.contains(row)),
        "{scrolled:?} still shows a row of {first:?}"
    );
    assert_eq!(rows_and_entities(&mut app), (rows, entities));
    let world = app.world_mut();
    let row_one_buttons = world
        .query::<&Name>()
        .iter(world)
        .filter(|name| name.as_str() == "In row Row 1")
        .count();
    assert_eq!(row_one_buttons, 0, "the old children are gone");
}

#[test]
fn a_click_on_a_button_in_a_virtual_list_row_leaves_the_selection_alone() {
    let selected = |items: &[&str]| {
        Step::check(Check::app(WidgetsCheck::Selected {
            of: Target::name("creator list"),
            items: items.iter().map(ToString::to_string).collect(),
        }))
    };
    let scenario = Scenario::new("a click on a button in a row is the button's")
        .setup(spawn_virtual_list_with_creator)
        .steps([
            Step::wait(4),
            selected(&["Row 1"]),
            Step::move_to(Target::name("In row Row 3")),
            Step::click(),
            selected(&["Row 1"]),
            Step::move_to(Target::nth(3, Target::component::<VirtualListRow>())),
            Step::click(),
            selected(&["Row 4"]),
        ]);
    let report = play(&scenario);
    assert!(report.passed(), "{:#?}", report.failures());
}

#[test]
fn a_virtual_list_row_follows_its_items_text_changing_in_place() {
    let mut app = widgets_app();
    WidgetsSetup::VirtualList.build(app.world_mut()).unwrap();
    for _ in 0..4 {
        app.update();
    }
    let world = app.world_mut();
    let row_one = world
        .query::<(Entity, &Item<String>)>()
        .iter(world)
        .find_map(|(entity, item)| (item.data == "Row 1").then_some(entity))
        .unwrap();
    world.entity_mut(row_one).insert(Item::new("Changed"));
    app.update();

    assert_eq!(
        shown_rows(&mut app).first().map(String::as_str),
        Some("Changed")
    );
}

#[test]
fn a_virtual_list_over_a_selection_reference_shows_and_marks_the_referenced_selection() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let shared = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["a", "b", "c"].map(Item::new)),
        )
        .id();
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            Selection::reference(shared),
        ));
    });
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(shown_rows(&mut app), ["a", "b", "c"]);

    let [_, b, _] = items_of(&app, shared);
    change(&mut app, shared, move |selection| {
        selection.set_selection([b])
    });
    app.update();

    let world = app.world_mut();
    let selected: Vec<Option<Entity>> = world
        .query_filtered::<&VirtualListRow, With<Selected>>()
        .iter(world)
        .map(|row| row.shown.map(|shown| shown.item))
        .collect();
    assert_eq!(selected, [Some(b)]);
}

fn shown_row_backgrounds(app: &mut App) -> Vec<Color> {
    let world = app.world_mut();
    let mut rows: Vec<(usize, Color)> = world
        .query::<(&VirtualListRow, &Node, &BackgroundColor)>()
        .iter(world)
        .filter(|(_, node, _)| node.display != Display::None)
        .filter_map(|(row, _, background)| Some((row.shown?.index, background.0)))
        .collect();
    rows.sort_unstable_by_key(|(index, _)| *index);
    rows.into_iter().map(|(_, color)| color).collect()
}

fn settled_virtual_list_app() -> App {
    let mut app = widgets_app();
    WidgetsSetup::VirtualList.build(app.world_mut()).unwrap();
    for _ in 0..4 {
        app.update();
    }
    app
}

#[test]
fn idle_frames_leave_a_virtual_lists_rows_as_they_were() {
    let mut app = settled_virtual_list_app();
    let text = shown_rows(&mut app);
    let backgrounds = shown_row_backgrounds(&mut app);
    let counts = rows_and_entities(&mut app);
    for _ in 0..30 {
        app.update();
    }
    assert_eq!(shown_rows(&mut app), text);
    assert_eq!(shown_row_backgrounds(&mut app), backgrounds);
    assert_eq!(rows_and_entities(&mut app), counts);
}

#[test]
fn a_virtual_list_row_follows_a_theme_change_after_idle_frames() {
    let mut app = settled_virtual_list_app();
    for _ in 0..10 {
        app.update();
    }
    let before = shown_row_backgrounds(&mut app);
    let mut theme = app.world_mut().get_resource_mut::<Theme>().unwrap();
    let mode = if theme.mode() == ThemeMode::Dark {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    theme.set_mode(mode);
    app.update();
    app.update();
    let after = shown_row_backgrounds(&mut app);
    assert_eq!(before.len(), after.len());
    assert_ne!(before, after, "the rows kept the old theme's colors");
}

#[test]
fn a_virtual_list_row_follows_a_selection_change_after_idle_frames() {
    let mut app = settled_virtual_list_app();
    for _ in 0..10 {
        app.update();
    }
    let (list, _) = virtual_list_and_contents(&mut app);
    let before = shown_row_backgrounds(&mut app);
    let third = app
        .world()
        .get::<ItemValues>(list)
        .unwrap()
        .iter()
        .nth(2)
        .unwrap();
    change(&mut app, list, move |selection| {
        selection.set_selection([third])
    });
    app.update();

    let world = app.world_mut();
    let selected: Vec<Option<Entity>> = world
        .query_filtered::<&VirtualListRow, With<Selected>>()
        .iter(world)
        .map(|row| row.shown.map(|shown| shown.item))
        .collect();
    assert_eq!(selected, [Some(third)]);
    assert_ne!(before, shown_row_backgrounds(&mut app));
}

#[test]
fn a_virtual_list_row_follows_a_text_change_after_idle_frames() {
    let mut app = settled_virtual_list_app();
    for _ in 0..10 {
        app.update();
    }
    let world = app.world_mut();
    let row_two = world
        .query::<(Entity, &Item<String>)>()
        .iter(world)
        .find_map(|(entity, item)| (item.data == "Row 2").then_some(entity))
        .unwrap();
    world.entity_mut(row_two).insert(Item::new("Renamed"));
    app.update();
    assert_eq!(
        shown_rows(&mut app).get(1).map(String::as_str),
        Some("Renamed")
    );
}

#[test]
fn a_virtual_list_shows_an_item_added_after_idle_frames() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let shared = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["a", "b", "c"].map(Item::new)),
        )
        .id();
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            Selection::reference(shared),
        ));
    });
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(shown_rows(&mut app), ["a", "b", "c"]);

    app.world_mut().spawn((Item::new("d"), ItemOf(shared)));
    app.update();
    app.update();
    assert_eq!(shown_rows(&mut app), ["a", "b", "c", "d"]);
}

#[test]
fn invalid_virtual_list_row_heights_are_rejected_and_the_minimum_keeps_the_pool_bounded() {
    for row_height in [0.0, -1.0, f32::NAN, f32::INFINITY, 1e-30] {
        assert!(matches!(
            RowHeight::new(row_height),
            Err(RowHeightError::NotFinite | RowHeightError::BelowMinimum)
        ));
    }

    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            VirtualList::new(RowHeight::new(MIN_ROW_HEIGHT).unwrap()),
            Selection::builder()
                .one()
                .build_with_items((0..10_000).map(|row| Item::new(row.to_string()))),
        ));
    });
    for _ in 0..4 {
        app.update();
    }
    assert!(rows_and_entities(&mut app).0 < 100);
}

#[test]
fn separated_virtual_list_rejects_a_row_height_at_or_below_its_chrome() {
    for row_height in [10.0, 22.0] {
        let height = RowHeight::new(row_height).unwrap();
        assert!(matches!(
            VirtualList::separated(height),
            Err(RowHeightError::SeparatedTooShort)
        ));
    }
}

#[test]
fn a_separated_virtual_list_with_a_row_height_just_above_its_padding_and_ring_shows_rows() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((
            VirtualList::separated(RowHeight::new(23.0).unwrap()).unwrap(),
            Selection::builder()
                .one()
                .build_with_items(["a", "b", "c"].map(Item::new)),
        ));
    });
    for _ in 0..4 {
        app.update();
    }

    assert!(rows_and_entities(&mut app).0 > 0);
}

fn indicator_visual_left(world: &World, indicator: Entity) -> f32 {
    let node = world.get::<Node>(indicator).unwrap();
    let transform = world.get::<UiTransform>(indicator).unwrap();
    let (Val::Px(left), Val::Px(width), Val::Px(shift)) =
        (node.left, node.width, transform.translation.x)
    else {
        return f32::NAN;
    };
    left + width / 2.0 + shift - width * transform.scale.x / 2.0
}

fn indicator_left_and_goal(app: &App, control: Entity, segment: Entity) -> (f32, f32) {
    use bevy_pluim::segmented_control::SegmentIndicator;
    let world = app.world();
    let indicator = world
        .entity(control)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|c| world.entity(*c).contains::<SegmentIndicator>())
        .unwrap();
    let left = indicator_visual_left(world, indicator);
    let edge = |e: Entity| {
        let node = world.get::<ComputedNode>(e).unwrap();
        (world.get::<UiGlobalTransform>(e).unwrap().translation.x - node.size().x / 2.0)
            * node.inverse_scale_factor()
    };
    (left, edge(segment) - edge(control))
}

#[test]
fn a_segmented_control_slides_its_indicator_to_a_newly_selected_segment() {
    use bevy_pluim::segmented_control::{Segment, SegmentedControl};
    use bevy_pluim::select::{Item, Selection, SelectionParam};

    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    let control = world
        .spawn((
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["Auto", "Manual", "Off"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    for _ in 0..5 {
        app.update();
    }
    let [first, _, last]: [Entity; 3] = app
        .world()
        .entity(control)
        .get::<Children>()
        .unwrap()
        .iter()
        .filter(|c| app.world().entity(*c).contains::<Segment>())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();

    let (left, goal) = indicator_left_and_goal(&app, control, first);
    assert!((left - goal).abs() < 0.6, "{left} vs {goal}");

    let (start, _) = indicator_left_and_goal(&app, control, first);
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            let item = selections
                .get_item_values(control)
                .unwrap()
                .1
                .iter()
                .nth(2)
                .unwrap();
            selections.update_selection(control, |s| s.set_selection([item]));
        })
        .unwrap();
    for _ in 0..3 {
        app.update();
    }
    let (left, goal) = indicator_left_and_goal(&app, control, last);
    assert!(
        left > start + 1.0 && left < goal - 1.0,
        "{start} {left} {goal}"
    );

    for _ in 0..60 {
        app.update();
    }
    let (left, goal) = indicator_left_and_goal(&app, control, last);
    assert!((left - goal).abs() < 0.6, "{left} vs {goal}");
}

#[test]
fn a_switch_thumb_slides_by_transform_and_leaves_its_node_alone() {
    use bevy::ui::Checked;
    use bevy_pluim::switch::{Switch, SwitchRefs};

    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    let switch = world
        .spawn((Switch::new("Show signals"), ChildOf(root)))
        .id();
    let on = world
        .spawn((Switch::new("Show stations"), Checked, ChildOf(root)))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let thumb_of = |app: &App, switch| app.world().get::<SwitchRefs>(switch).unwrap().thumb();
    let (thumb, on_thumb) = (thumb_of(&app, switch), thumb_of(&app, on));
    let x = |app: &App, thumb| {
        let at = app.world().get::<UiTransform>(thumb).unwrap().translation.x;
        match at {
            Val::Px(px) => Some(px),
            _ => None,
        }
        .unwrap()
    };
    // Spawned on, it shows on without a slide.
    let goal = x(&app, on_thumb);
    assert!(goal > 0.0);
    let node = app.world().get::<Node>(thumb).unwrap().clone();

    app.world_mut().entity_mut(switch).insert(Checked);
    app.update();
    let midway = x(&app, thumb);
    assert!(midway > 0.0 && midway < goal, "{midway}");
    for _ in 0..60 {
        app.update();
    }
    assert!((x(&app, thumb) - goal).abs() < f32::EPSILON);
    assert_eq!(app.world().get::<Node>(thumb), Some(&node));
}

/// Spawned from inside the schedule, after the switches' own systems and before the first layout.
#[test]
fn a_switch_that_is_new_and_on_does_not_slide_in() {
    use bevy::ui::{Checked, UiSystems};
    use bevy_pluim::switch::{Switch, SwitchRefs};

    #[derive(Resource)]
    struct Spawn(Entity);

    for checked_later in [false, true] {
        let mut app = widgets_app();
        let root = spawn_camera_and_root(app.world_mut());
        app.add_systems(
            PostUpdate,
            (move |spawn: Option<Res<Spawn>>, mut commands: Commands| {
                let Some(spawn) = spawn else {
                    return;
                };
                let mut switch = commands.entity(spawn.0);
                if checked_later {
                    switch.insert((Switch::new("p"), ChildOf(root)));
                    switch.insert(Checked);
                } else {
                    switch.insert((Switch::new("p"), Checked, ChildOf(root)));
                }
                commands.remove_resource::<Spawn>();
            })
            .before(UiSystems::Prepare),
        );
        app.update();
        let switch = app.world_mut().spawn_empty().id();
        app.insert_resource(Spawn(switch));
        for frame in 0..4 {
            app.update();
            let thumb = app.world().get::<SwitchRefs>(switch).unwrap().thumb();
            let at = app.world().get::<UiTransform>(thumb).unwrap().translation;
            assert_eq!(
                at.x,
                Val::Px(16.0),
                "checked later: {checked_later}, {frame}"
            );
        }
    }
}

#[test]
fn a_sliding_indicator_moves_by_transform_and_leaves_its_node_alone() {
    use bevy_pluim::segmented_control::{SegmentIndicator, SegmentedControl};
    use bevy_pluim::select::{Item, Selection, SelectionParam};

    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    let control = world
        .spawn((
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["Auto", "Manual", "Off"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    for _ in 0..5 {
        app.update();
    }
    let indicator = app
        .world()
        .entity(control)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|c| app.world().entity(*c).contains::<SegmentIndicator>())
        .unwrap();
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            let item = selections
                .get_item_values(control)
                .unwrap()
                .1
                .iter()
                .nth(2)
                .unwrap();
            selections.update_selection(control, |s| s.set_selection([item]));
        })
        .unwrap();
    for _ in 0..3 {
        app.update();
    }
    let node = |app: &App| app.world().get::<Node>(indicator).unwrap().clone();
    let shift = |app: &App| {
        let Val::Px(x) = app
            .world()
            .get::<UiTransform>(indicator)
            .unwrap()
            .translation
            .x
        else {
            return f32::NAN;
        };
        x
    };
    let (before, shift_before) = (node(&app), shift(&app));
    assert!(shift_before < -1.0, "{shift_before}");
    for _ in 0..3 {
        app.update();
        assert_eq!(node(&app), before);
    }
    assert!(shift(&app) > shift_before);
    for _ in 0..60 {
        app.update();
    }
    assert_eq!(shift(&app), 0.0);
}

#[test]
fn an_indicator_hidden_mid_slide_has_its_transform_back_at_rest() {
    use bevy_pluim::segmented_control::{SegmentIndicator, SegmentedControl};
    use bevy_pluim::select::{Item, Selection, SelectionParam};

    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    let control = world
        .spawn((
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["Auto", "Manual", "Off"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    for _ in 0..5 {
        app.update();
    }
    let indicator = app
        .world()
        .entity(control)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|c| app.world().entity(*c).contains::<SegmentIndicator>())
        .unwrap();
    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            let item = selections
                .get_item_values(control)
                .unwrap()
                .1
                .iter()
                .nth(2)
                .unwrap();
            selections.update_selection(control, |s| s.set_selection([item]));
        })
        .unwrap();
    for _ in 0..3 {
        app.update();
    }
    let slid = app.world().get::<UiTransform>(indicator).unwrap();
    assert!(slid.translation != Val2::ZERO, "the indicator is sliding");

    let selected: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<Selected>>()
        .iter(app.world())
        .collect();
    for e in selected {
        app.world_mut().entity_mut(e).remove::<Selected>();
    }
    app.update();
    assert_eq!(
        app.world().get::<Node>(indicator).unwrap().display,
        Display::None
    );
    let transform = app.world().get::<UiTransform>(indicator).unwrap();
    assert_eq!(transform.translation, Val2::ZERO);
    assert_eq!(transform.scale, Vec2::ONE);
}

fn named_indicator_left_and_goal(
    app: &App,
    track: Entity,
    indicator: &str,
    item: Entity,
) -> (f32, f32) {
    let world = app.world();
    let indicator = world
        .entity(track)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|c| {
            world
                .get::<Name>(*c)
                .is_some_and(|n| n.as_str() == indicator)
        })
        .unwrap();
    let left = indicator_visual_left(world, indicator);
    let edge = |e: Entity| {
        let node = world.get::<ComputedNode>(e).unwrap();
        (world.get::<UiGlobalTransform>(e).unwrap().translation.x - node.size().x / 2.0)
            * node.inverse_scale_factor()
    };
    (left, edge(item) - edge(track))
}

fn assert_indicator_slides(
    app: &mut App,
    track: Entity,
    indicator: &str,
    first: Entity,
    last: Entity,
    change: impl FnOnce(&mut App),
) {
    let (left, goal) = named_indicator_left_and_goal(app, track, indicator, first);
    assert!((left - goal).abs() < 0.6, "{left} vs {goal}");

    let start = left;
    change(app);
    for _ in 0..3 {
        app.update();
    }
    let (left, goal) = named_indicator_left_and_goal(app, track, indicator, last);
    assert!(
        left > start + 1.0 && left < goal - 1.0,
        "{start} {left} {goal}"
    );

    for _ in 0..60 {
        app.update();
    }
    let (left, goal) = named_indicator_left_and_goal(app, track, indicator, last);
    assert!((left - goal).abs() < 0.6, "{left} vs {goal}");
}

#[test]
fn a_tab_bar_slides_its_indicator_to_a_newly_selected_tab() {
    use bevy_pluim::select::{Item, Selection, SelectionParam};
    use bevy_pluim::tab_bar::{TabBar, TabBarTab};

    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    let bar = world
        .spawn((
            TabBar,
            Selection::builder()
                .one()
                .build_with_items(["General", "Audio", "Input"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    for _ in 0..5 {
        app.update();
    }
    let [first, _, last]: [Entity; 3] = app
        .world()
        .entity(bar)
        .get::<Children>()
        .unwrap()
        .iter()
        .filter(|c| app.world().entity(*c).contains::<TabBarTab>())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();

    assert_indicator_slides(&mut app, bar, "TabIndicator", first, last, |app| {
        app.world_mut()
            .run_system_once(move |mut selections: SelectionParam| {
                let item = selections
                    .get_item_values(bar)
                    .unwrap()
                    .1
                    .iter()
                    .nth(2)
                    .unwrap();
                selections.update_selection(bar, |s| s.set_selection([item]));
            })
            .unwrap();
    });
}

#[test]
fn a_light_dark_toggle_slides_its_indicator_to_a_newly_chosen_option() {
    use bevy_pluim::light_dark_toggle::LightDarkOption;

    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    world.insert_resource(ThemePreference::Light);
    let toggle = world.spawn((LightDarkToggle, ChildOf(root))).id();
    for _ in 0..5 {
        app.update();
    }
    let [first, _, last]: [Entity; 3] = app
        .world()
        .entity(toggle)
        .get::<Children>()
        .unwrap()
        .iter()
        .filter(|c| app.world().entity(*c).contains::<LightDarkOption>())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();

    assert_indicator_slides(&mut app, toggle, "OptionIndicator", first, last, |app| {
        app.world_mut().insert_resource(ThemePreference::Dark);
    });
}

fn text_field_width(field: TextField, parent_width: Val, stretch: bool) -> f32 {
    let mut app = widgets_app();
    app.world_mut().spawn(Camera2d);
    let parent = app
        .world_mut()
        .spawn(Node {
            width: parent_width,
            flex_direction: FlexDirection::Column,
            align_items: if stretch {
                AlignItems::Stretch
            } else {
                AlignItems::FlexStart
            },
            ..default()
        })
        .id();
    let field = app.world_mut().spawn((field, ChildOf(parent))).id();
    for _ in 0..6 {
        app.update();
    }
    logical_width(&app, field)
}

fn logical_width(app: &App, entity: Entity) -> f32 {
    let computed = app.world().get::<ComputedNode>(entity).unwrap();
    computed.size().x * computed.inverse_scale_factor()
}

fn assert_width(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1.0,
        "width {actual}, expected {expected}"
    );
}

#[test]
fn a_text_field_with_a_minimum_above_its_maximum_is_as_wide_as_the_minimum() {
    let default_max = TextField::new("").with_min_width(px(400));
    assert_width(text_field_width(default_max, Val::Auto, false), 400.0);

    let min_first = TextField::new("")
        .with_min_width(px(400))
        .with_max_width(px(320));
    assert_width(text_field_width(min_first, Val::Auto, false), 400.0);

    let max_first = TextField::new("")
        .with_max_width(px(320))
        .with_min_width(px(400));
    assert_width(text_field_width(max_first, Val::Auto, false), 400.0);

    let stretched = TextField::new("")
        .with_max_width(px(320))
        .with_min_width(px(400));
    assert_eq!(stretched.min_width, px(400));
    assert_eq!(stretched.max_width, px(320));
    assert_width(text_field_width(stretched, px(1000), true), 400.0);
}

#[test]
fn a_text_field_from_a_scene_keeps_its_default_widths() {
    let mut app = App::new();
    app.add_plugins(bevy_stagecraft::HeadlessPlugins::default());
    app.init_resource::<ClearColor>();
    app.add_plugins((bevy::scene::ScenePlugin, bevy_pluim::WidgetsPlugin));
    app.finish();
    app.cleanup();
    app.world_mut().spawn(Camera2d);
    let [hugging, stretching] = [AlignItems::FlexStart, AlignItems::Stretch].map(|align_items| {
        let parent = app
            .world_mut()
            .spawn(Node {
                width: px(1000),
                flex_direction: FlexDirection::Column,
                align_items,
                ..default()
            })
            .id();
        let mut field = app.world_mut().spawn(ChildOf(parent));
        field
            .apply_scene(bsn! { TextField { value: "Amsterdam Centraal" } })
            .unwrap();
        field.id()
    });
    settle(&mut app);

    for (field, width) in [
        (hugging, DEFAULT_MIN_WIDTH_PX),
        (stretching, DEFAULT_MAX_WIDTH_PX),
    ] {
        let component = app.world().get::<TextField>(field).unwrap();
        assert_eq!(component.min_width, px(DEFAULT_MIN_WIDTH_PX));
        assert_eq!(component.max_width, px(DEFAULT_MAX_WIDTH_PX));
        assert_width(logical_width(&app, field), width);
    }
}

#[test]
fn a_text_field_from_a_scene_takes_limits() {
    let mut app = App::new();
    app.add_plugins(bevy_stagecraft::HeadlessPlugins::default());
    app.init_resource::<ClearColor>();
    app.add_plugins((bevy::scene::ScenePlugin, bevy_pluim::WidgetsPlugin));
    app.finish();
    app.cleanup();
    let mut field = app.world_mut().spawn_empty();
    field
        .apply_scene(bsn! {
            TextField {
                max_characters: {Some(6)},
                filter: {Some::<fn(char) -> bool>(|c| c.is_ascii_digit())},
            }
        })
        .unwrap();
    let field = field.id();
    settle(&mut app);

    let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
    let editable = app.world().get::<EditableText>(input).unwrap();
    assert_eq!(editable.max_characters, Some(6));
    assert!(
        app.world()
            .get::<bevy::text::EditableTextFilter>(input)
            .is_some()
    );
}

#[test]
fn a_horizontal_list_in_a_narrow_parent_keeps_the_content_width_of_its_rows() {
    let mut app = widgets_app();
    app.world_mut().spawn(Camera2d);
    let parent = app
        .world_mut()
        .spawn(Node {
            width: px(200),
            ..default()
        })
        .id();
    app.world_mut().spawn((
        List,
        ListLayout::Horizontal,
        Selection::builder()
            .one()
            .build_with_items((0..10).map(|n| Item::new(format!("a long item label number {n}")))),
        ChildOf(parent),
    ));
    for _ in 0..6 {
        app.update();
    }
    let rows: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<ItemView>>()
        .iter(app.world())
        .collect();
    assert_eq!(rows.len(), 10);
    for row in rows {
        let width = logical_width(&app, row);
        assert!(width > 100.0, "a row shrank to {width} px in a 200 px list");
    }
}

#[test]
fn a_long_text_field_error_wraps_within_the_field_and_has_room_below_it() {
    let mut app = widgets_app();
    app.world_mut().spawn(Camera2d);
    let parent = app
        .world_mut()
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..default()
        })
        .id();
    let field = app
        .world_mut()
        .spawn((
            TextField::new(""),
            TextFieldError::new("Wrong"),
            ChildOf(parent),
        ))
        .id();
    let below = app
        .world_mut()
        .spawn((
            Node {
                height: px(10),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let rect = |app: &App, entity: Entity| {
        let node = app.world().get::<ComputedNode>(entity).unwrap();
        let center = app.world().get::<UiGlobalTransform>(entity).unwrap();
        Rect::from_center_size(center.translation, node.size())
    };
    let shown = |app: &mut App| {
        settle(app);
        let message = app.world().get::<TextFieldRefs>(field).unwrap().error();
        let [field, message, below] =
            [field, message.unwrap(), below].map(|entity| rect(app, entity));
        assert!(
            message.min.x >= field.min.x && message.max.x <= field.max.x,
            "{message:?} is not within {field:?}"
        );
        assert!(message.min.y > field.max.y, "{message:?} covers {field:?}");
        assert!(below.min.y >= message.max.y - 0.5, "{below:?}, {message:?}");
        message.height()
    };

    let one_line = shown(&mut app);
    app.world_mut()
        .entity_mut(field)
        .insert(TextFieldError::new(
            "Enter a name of at least three letters, so that this station can be told apart \
             from all the other stations along the line",
        ));
    let wrapped = shown(&mut app);
    assert!(wrapped > 2.0 * one_line, "{wrapped} against {one_line}");

    app.world_mut()
        .entity_mut(field)
        .insert(TextFieldError::new(""));
    settle(&mut app);
    let margin = app.world().get::<Node>(field).unwrap().margin.bottom;
    assert_eq!(margin, px(4), "the room of the long message stayed");
}

#[test]
fn text_field_percentage_bounds_are_relative_to_the_parent() {
    let max = TextField::new("")
        .with_min_width(percent(30))
        .with_max_width(percent(60));
    assert_width(text_field_width(max, px(1000), true), 600.0);

    let min = TextField::new("")
        .with_min_width(percent(50))
        .with_max_width(Val::Auto);
    assert_width(text_field_width(min, px(400), false), 200.0);
}

#[test]
fn text_field_auto_bounds_do_not_constrain_the_width() {
    let auto = || {
        TextField::new("")
            .with_min_width(Val::Auto)
            .with_max_width(Val::Auto)
    };
    assert_width(text_field_width(auto(), px(700), true), 700.0);
    let narrow = text_field_width(auto(), Val::Auto, false);
    assert!(narrow < 160.0, "no default minimum: {narrow}");
}

#[test]
fn a_text_field_viewport_bound_follows_the_window() {
    let (window_width, _) = DEFAULT_WINDOW_SIZE;
    let expected = window_width as f32 / 2.0;
    let min = TextField::new("")
        .with_min_width(vw(50))
        .with_max_width(Val::Auto);
    assert_width(text_field_width(min, Val::Auto, false), expected);
}

#[test]
fn replacing_a_text_field_changes_its_widths_without_respawning_or_a_change_event() {
    #[derive(Resource, Default)]
    struct Changes(usize);

    let mut app = widgets_app();
    app.init_resource::<Changes>();
    app.world_mut().spawn(Camera2d);
    let parent = app
        .world_mut()
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..default()
        })
        .id();
    let field = app
        .world_mut()
        .spawn((TextField::new("Alpha"), ChildOf(parent)))
        .observe(|_: On<TextFieldChange>, mut changes: ResMut<Changes>| changes.0 += 1)
        .id();
    for _ in 0..6 {
        app.update();
    }
    let refs = *app.world().get::<TextFieldRefs>(field).unwrap();
    let children: Vec<Entity> = app.world().get::<Children>(field).unwrap().iter().collect();
    let before = logical_width(&app, field);
    assert_width(before, 160.0);

    app.world_mut()
        .entity_mut(field)
        .insert(TextField::new("Alpha").with_min_width(px(400)));
    for _ in 0..6 {
        app.update();
    }

    assert_width(logical_width(&app, field), 400.0);
    assert_eq!(
        app.world().get::<TextFieldRefs>(field).unwrap().input(),
        refs.input()
    );
    let after: Vec<Entity> = app.world().get::<Children>(field).unwrap().iter().collect();
    assert_eq!(after, children, "the parts are not respawned");
    assert_eq!(app.world().get_resource::<Changes>().unwrap().0, 0);
}

#[test]
fn reinserting_a_text_field_updates_value_placeholder_name_and_widths_without_events() {
    #[derive(Resource, Default)]
    struct Events(usize);

    let mut app = widgets_app();
    app.init_resource::<Events>();
    app.world_mut().spawn(Camera2d);
    let parent = app
        .world_mut()
        .spawn(Node {
            align_items: AlignItems::FlexStart,
            ..default()
        })
        .id();
    let field = app
        .world_mut()
        .spawn((
            TextField::new("Alpha")
                .with_placeholder("Old")
                .with_name("Old name"),
            ChildOf(parent),
        ))
        .observe(|_: On<TextFieldChange>, mut events: ResMut<Events>| events.0 += 1)
        .observe(|_: On<TextFieldCommit>, mut events: ResMut<Events>| events.0 += 1)
        .id();
    for _ in 0..6 {
        app.update();
    }
    let refs = *app.world().get::<TextFieldRefs>(field).unwrap();

    app.world_mut().entity_mut(field).insert(
        TextField::new("")
            .with_placeholder("New")
            .with_name("New name")
            .with_min_width(px(300)),
    );
    for _ in 0..6 {
        app.update();
    }

    let world = app.world();
    assert_eq!(
        world.get::<TextFieldRefs>(field).unwrap().input(),
        refs.input()
    );
    assert_eq!(
        world
            .get::<EditableText>(refs.input())
            .unwrap()
            .value()
            .to_string(),
        ""
    );
    assert_eq!(world.get::<Text>(refs.placeholder()).unwrap().0, "New");
    assert_eq!(
        world.get::<Node>(refs.placeholder()).unwrap().display,
        Display::Flex
    );
    assert_eq!(world.get::<Node>(field).unwrap().min_width, px(300));
    let node = world.get::<AccessibilityNode>(refs.input()).unwrap();
    assert_eq!(node.label(), Some("New name"));
    assert_eq!(
        world.get_resource::<Events>().unwrap().0,
        0,
        "no change or commit"
    );
}

fn left_edge(app: &App, entity: Entity) -> f32 {
    let world = app.world();
    let node = world.get::<ComputedNode>(entity).unwrap();
    (world
        .get::<UiGlobalTransform>(entity)
        .unwrap()
        .translation
        .x
        - node.size().x / 2.0)
        * node.inverse_scale_factor()
}

fn spawn_icon_field(app: &mut App, field: TextField) -> Entity {
    app.world_mut().spawn(Camera2d);
    let parent = app
        .world_mut()
        .spawn(Node {
            align_items: AlignItems::FlexStart,
            ..default()
        })
        .id();
    let field = app.world_mut().spawn((field, ChildOf(parent))).id();
    for _ in 0..6 {
        app.update();
    }
    field
}

#[test]
fn a_text_field_icon_sits_at_the_left_edge_and_the_text_and_placeholder_start_after_it() {
    let image: Handle<Image> = bevy::asset::uuid_handle!("3e9f4051-6273-4d84-8eb5-a0b6fc718b29");
    let mut app = widgets_app();
    let field = spawn_icon_field(&mut app, TextField::new("").with_placeholder("Filter"));
    let refs = *app.world().get::<TextFieldRefs>(field).unwrap();
    assert_eq!(refs.icon(), None);
    let plain_input = left_edge(&app, refs.input());
    let plain_placeholder = left_edge(&app, refs.placeholder());

    app.world_mut().entity_mut(field).insert(
        TextField::new("")
            .with_placeholder("Filter")
            .with_icon(image.clone()),
    );
    for _ in 0..6 {
        app.update();
    }
    let world = app.world();
    let refs = *world.get::<TextFieldRefs>(field).unwrap();
    let icon = refs.icon().unwrap();
    assert_eq!(world.get::<ImageNode>(icon).unwrap().image, image);
    assert!(world.get::<AccessibilityNode>(icon).is_none());
    assert_eq!(
        world.get::<Children>(field).unwrap().first(),
        Some(&icon),
        "the icon comes first"
    );
    let theme = world.get_resource::<Theme>().unwrap();
    assert_eq!(
        world.get::<ImageNode>(icon).unwrap().color,
        theme.colors().text_secondary
    );

    let field_left = left_edge(&app, field);
    let icon_node = world.get::<ComputedNode>(icon).unwrap();
    let icon_right = icon_node
        .size()
        .x
        .mul_add(icon_node.inverse_scale_factor(), left_edge(&app, icon));
    assert!(
        (left_edge(&app, icon) - field_left - 11.0).abs() < 1.0,
        "inside the left edge"
    );
    assert!(left_edge(&app, refs.input()) >= icon_right - 0.5);
    assert!(left_edge(&app, refs.placeholder()) >= icon_right - 0.5);
    assert!(left_edge(&app, refs.input()) > plain_input);
    assert!(left_edge(&app, refs.placeholder()) > plain_placeholder);

    let field_node = world.get::<ComputedNode>(field).unwrap();
    let field_center = world.get::<UiGlobalTransform>(field).unwrap().translation.y;
    let icon_center = world.get::<UiGlobalTransform>(icon).unwrap().translation.y;
    assert!((field_center - icon_center).abs() * field_node.inverse_scale_factor() < 1.0);

    app.world_mut()
        .entity_mut(field)
        .insert(TextField::new("").with_placeholder("Filter"));
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(
        app.world().get::<TextFieldRefs>(field).unwrap().icon(),
        None
    );
    assert!(app.world().get_entity(icon).is_err());
    assert!((left_edge(&app, refs.input()) - plain_input).abs() < 0.5);
}

#[test]
fn clicking_the_icon_of_a_text_field_focuses_its_input() {
    use bevy::picking::backend::HitData;
    use bevy::picking::pointer::{Location, PointerButton, PointerId};

    let image: Handle<Image> = bevy::asset::uuid_handle!("3e9f4051-6273-4d84-8eb5-a0b6fc718b29");
    let mut app = widgets_app();
    let field = spawn_icon_field(&mut app, TextField::new("").with_icon(image));
    let refs = *app.world().get::<TextFieldRefs>(field).unwrap();
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .clear();

    app.world_mut().trigger(PointerPress {
        entity: refs.icon().unwrap(),
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1,
                    height: 1,
                },
                position: Vec2::ZERO,
            },
        ),
        count: 1,
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.update();
    assert_eq!(
        app.world().get_resource::<InputFocus>().unwrap().get(),
        Some(refs.input())
    );
}

fn toggle_app(preference: Option<ThemePreference>) -> App {
    let mut app = directional_navigation_app();
    if let Some(preference) = preference {
        app.insert_resource(preference);
    }
    let root = spawn_camera_and_root(app.world_mut());
    app.world_mut().entity_mut(root).with_children(|root| {
        root.spawn((Name::new("Before"), PushButton::from_label("Before")));
        root.spawn((Name::new("toggle"), LightDarkToggle));
        root.spawn((Name::new("After"), PushButton::from_label("After")));
    });
    settle(&mut app);
    app
}

fn preference_of(app: &App) -> ThemePreference {
    *app.world().get_resource::<ThemePreference>().unwrap()
}

#[test]
fn a_light_dark_toggle_is_one_tab_stop_at_the_option_of_the_preference() {
    for (index, preference) in [
        ThemePreference::Light,
        ThemePreference::System,
        ThemePreference::Dark,
    ]
    .into_iter()
    .enumerate()
    {
        let mut app = toggle_app(Some(preference));
        let toggle = named(&mut app, "toggle");
        let options = item_buttons(&app, toggle);
        assert_eq!(options.len(), 3);
        assert_eq!(
            tab_stops(&app, toggle),
            vec![options[index]],
            "{preference:?}"
        );
        assert!(
            app.world().get::<TabIndex>(toggle).is_none(),
            "no stop for the container"
        );
    }
}

#[test]
fn the_entry_option_of_a_light_dark_toggle_follows_the_preference_when_it_changes_elsewhere() {
    let mut app = toggle_app(None);
    let toggle = named(&mut app, "toggle");
    let options = item_buttons(&app, toggle);
    assert_eq!(tab_stops(&app, toggle), vec![options[1]]);
    app.insert_resource(ThemePreference::Dark);
    settle(&mut app);
    assert_eq!(tab_stops(&app, toggle), vec![options[2]]);
    app.insert_resource(ThemePreference::Light);
    settle(&mut app);
    assert_eq!(tab_stops(&app, toggle), vec![options[0]]);
}

#[test]
fn arrows_move_wrap_and_set_the_preference_in_a_light_dark_toggle() {
    let mut app = toggle_app(None);
    let toggle = named(&mut app, "toggle");
    let options = item_buttons(&app, toggle);
    focus_on(&mut app, options[1]);

    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(focus_of(&app), Some(options[2]));
    assert_eq!(preference_of(&app), ThemePreference::Dark);
    assert_eq!(
        app.world().get_resource::<Theme>().unwrap().mode(),
        ThemeMode::Dark
    );
    press(&mut app, KeyCode::ArrowDown);
    assert_eq!(focus_of(&app), Some(options[0]), "wraps to the first");
    assert_eq!(preference_of(&app), ThemePreference::Light);
    assert_eq!(
        app.world().get_resource::<Theme>().unwrap().mode(),
        ThemeMode::Light
    );
    press(&mut app, KeyCode::ArrowLeft);
    assert_eq!(focus_of(&app), Some(options[2]), "wraps to the last");
    press(&mut app, KeyCode::ArrowUp);
    assert_eq!(focus_of(&app), Some(options[1]));
    assert_eq!(preference_of(&app), ThemePreference::System);
    press(&mut app, KeyCode::End);
    assert_eq!(focus_of(&app), Some(options[2]));
    assert_eq!(preference_of(&app), ThemePreference::Dark);
    press(&mut app, KeyCode::Home);
    assert_eq!(focus_of(&app), Some(options[0]));
    assert_eq!(preference_of(&app), ThemePreference::Light);
    assert_eq!(tab_stops(&app, toggle), vec![options[0]]);

    app.insert_resource(ThemePreference::Dark);
    settle(&mut app);
    focus_on(&mut app, options[0]);
    press(&mut app, KeyCode::Enter);
    assert_eq!(preference_of(&app), ThemePreference::Light);
}

#[test]
fn a_held_arrow_key_does_not_move_the_focus_out_of_a_light_dark_toggle() {
    let mut app = toggle_app(None);
    let toggle = named(&mut app, "toggle");
    let options = item_buttons(&app, toggle);
    focus_on(&mut app, options[2]);
    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Pressed, false);
    assert_eq!(
        focus_of(&app),
        Some(options[0]),
        "the first press wraps round"
    );
    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Pressed, true);
    send_key(&mut app, KeyCode::ArrowRight, ButtonState::Released, false);
    assert_eq!(
        focus_of(&app),
        Some(options[1]),
        "the repeat moves on inside the toggle and the release moves nothing"
    );
}

#[test]
fn a_light_dark_toggle_does_not_take_the_focus_from_another_widget() {
    let mut app = toggle_app(None);
    let after = named(&mut app, "After");
    focus_on(&mut app, after);
    app.insert_resource(ThemePreference::Dark);
    settle(&mut app);
    assert_eq!(focus_of(&app), Some(after));
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(
        preference_of(&app),
        ThemePreference::Dark,
        "an arrow elsewhere picks nothing"
    );
}

#[path = "../examples/overview/ui/mod.rs"]
#[expect(dead_code, reason = "the example's own `main` is not run by the test")]
mod overview;

#[test]
fn every_page_of_the_overview_is_centered_in_the_same_area_and_fits_the_window() {
    let mut app = App::new();
    app.add_plugins(bevy_stagecraft::HeadlessPlugins::default());
    app.init_resource::<ClearColor>();
    app.add_plugins(bevy::scene::ScenePlugin);
    app.add_plugins((bevy_pluim::WidgetsPlugin, overview::OverviewPlugin));
    app.finish();
    app.cleanup();
    settle(&mut app);

    let world = app.world_mut();
    assert_eq!(world.query::<&LightDarkToggle>().iter(world).count(), 1);
    assert!(
        world
            .query::<&Text>()
            .iter(world)
            .all(|text| text.0 != "Change theme"),
        "the \"Change theme\" button is gone"
    );

    let bar = world
        .query_filtered::<Entity, With<TabBar>>()
        .single(world)
        .unwrap();
    let toggle = world
        .query_filtered::<Entity, With<LightDarkToggle>>()
        .single(world)
        .unwrap();
    let rect = |entity| {
        let size = world.get::<ComputedNode>(entity).unwrap().size();
        let center = world.get::<UiGlobalTransform>(entity).unwrap().translation;
        Rect::from_center_size(center, size)
    };
    let toggle_rect = rect(toggle);
    let bar_rect = rect(bar);
    assert!(
        (toggle_rect.min.x - 10.0).abs() <= 1.0,
        "toggle at the left edge"
    );
    assert!(
        (toggle_rect.min.y - 10.0).abs() <= 1.0,
        "toggle at the top edge"
    );
    assert!(toggle_rect.max.y <= bar_rect.min.y, "toggle above the tabs");
    let tabs: Vec<String> = world
        .query::<&Item<String>>()
        .iter(world)
        .map(|item| item.data.clone())
        .collect();
    assert_eq!(tabs.len(), 23);
    let mut area = None;
    for tab in &tabs {
        let name = tab.clone();
        app.world_mut()
            .run_system_once(
                move |mut selections: SelectionParam, items: Query<(Entity, &Item<String>)>| {
                    let item = items.iter().find(|(_, i)| i.data == name).unwrap().0;
                    selections.update_selection(bar, |s| s.set_selection([item]));
                },
            )
            .unwrap();
        settle(&mut app);
        settle(&mut app);
        let world = app.world_mut();
        let mut shown = world.query::<(Entity, &Name, &Node, &ComputedNode, &UiGlobalTransform)>();
        let pages: Vec<_> = shown
            .iter(world)
            .filter(|(_, name, node, ..)| name.as_str() == "Page" && node.display != Display::None)
            .map(|(entity, _, _, computed, transform)| {
                (entity, computed.size(), transform.translation)
            })
            .collect();
        assert_eq!(pages.len(), 1, "{tab}: one page is shown");
        let (page, size, center) = pages[0];
        let (first_size_x, first_center_x) = *area.get_or_insert((size.x, center.x));
        assert_eq!((size.x, center.x), (first_size_x, first_center_x), "{tab}");
        assert!(size.y <= 720.0 - 40.0, "{tab} is {} high", size.y);
        assert!(center.x + size.x / 2.0 <= 1280.0, "{tab}");
        let left = center.x - size.x / 2.0;
        let right = center.x + size.x / 2.0;
        let mut parts = vec![page];
        let mut checked = 0;
        for _depth in 0..2 {
            let mut next = Vec::new();
            for parent in parts {
                let Some(children) = world.get::<Children>(parent) else {
                    continue;
                };
                for child in children.iter() {
                    let (Some(computed), Some(transform)) = (
                        world.get::<ComputedNode>(child),
                        world.get::<UiGlobalTransform>(child),
                    ) else {
                        continue;
                    };
                    let half = computed.size().x / 2.0;
                    assert!(
                        transform.translation.x - half >= left - 1.0
                            && transform.translation.x + half <= right + 1.0,
                        "{tab}: a part sticks out of the page"
                    );
                    checked += 1;
                    next.push(child);
                }
            }
            parts = next;
        }
        assert!(
            checked >= 2,
            "{tab}: the header and the variants were looked at"
        );
        let rows: Vec<Entity> = world
            .get::<Children>(page)
            .unwrap()
            .iter()
            .filter(|child| {
                world
                    .get::<Node>(*child)
                    .is_some_and(|node| node.flex_wrap == FlexWrap::Wrap)
            })
            .collect();
        assert_eq!(rows.len(), 1, "{tab}: one wrapping row of variants");
        let rect = |world: &World, entity: Entity| {
            let computed = world.get::<ComputedNode>(entity).unwrap();
            let center = world.get::<UiGlobalTransform>(entity).unwrap().translation;
            let size = computed.size();
            Rect::from_center_size(center, size)
        };
        let row = rect(world, rows[0]);
        let page_rect = rect(world, page);
        if row.width() < page_rect.width() {
            assert!(
                (row.center().x - page_rect.center().x).abs() <= 1.0,
                "{tab}: the row of variants is not centered in the page"
            );
        }
        let variants: Vec<Rect> = world
            .get::<Children>(rows[0])
            .unwrap()
            .iter()
            .map(|variant| rect(world, variant))
            .collect();
        assert!(!variants.is_empty(), "{tab}: the row has variants");
        let mut lines: Vec<(f32, f32, f32)> = Vec::new();
        for variant in &variants {
            match lines
                .iter_mut()
                .find(|(top, ..)| (top - variant.min.y).abs() < 1.0)
            {
                Some((_, left, right)) => {
                    *left = left.min(variant.min.x);
                    *right = right.max(variant.max.x);
                }
                None => lines.push((variant.min.y, variant.min.x, variant.max.x)),
            }
        }
        for (_, left, right) in &lines {
            assert!(
                ((left + right) / 2.0 - row.center().x).abs() <= 1.0,
                "{tab}: a line of variants ({left}..{right}) is not centered in the row {}..{}",
                row.min.x,
                row.max.x
            );
        }
        for (i, a) in variants.iter().enumerate() {
            for b in variants.iter().skip(i + 1) {
                let overlap = a.intersect(*b);
                assert!(
                    overlap.width() <= 0.0 || overlap.height() <= 0.0,
                    "{tab}: two variants overlap: {a:?} and {b:?}"
                );
            }
        }
    }
}

#[test]
fn the_overview_scroll_area_page_has_rows_and_visible_scroll_bars() {
    let mut app = App::new();
    app.add_plugins(bevy_stagecraft::HeadlessPlugins::default());
    app.init_resource::<ClearColor>();
    app.add_plugins(bevy::scene::ScenePlugin);
    app.add_plugins((bevy_pluim::WidgetsPlugin, overview::OverviewPlugin));
    app.finish();
    app.cleanup();
    settle(&mut app);
    let bar = app
        .world_mut()
        .query_filtered::<Entity, With<TabBar>>()
        .single(app.world())
        .unwrap();
    app.world_mut()
        .run_system_once(
            move |mut selections: SelectionParam, items: Query<(Entity, &Item<String>)>| {
                let item = items
                    .iter()
                    .find(|(_, i)| i.data == "Scroll area")
                    .unwrap()
                    .0;
                selections.update_selection(bar, |s| s.set_selection([item]));
            },
        )
        .unwrap();
    settle(&mut app);
    settle(&mut app);
    let world = app.world_mut();
    let views = world.query::<&ItemView>().iter(world).count();
    assert_eq!(views, 40, "two lists of 20 rows");
    let shown = world
        .query::<(&bevy_pluim::scroll_area::ScrollBar, &Visibility)>()
        .iter(world)
        .filter(|(_, v)| **v != Visibility::Hidden)
        .count();
    assert_eq!(
        shown, 8,
        "the bars of the six areas that overflow: the two lists' and the squares' areas (the list areas' horizontal bar needs text layout)"
    );
}

/// Gallery groups with no touch scenario because they are not interactive, or
/// are built only from widgets whose own groups have one.
const GROUPS_WITHOUT_TOUCH: [(&str, &str); 11] = [
    (
        "ThemeEditor",
        "a card of steppers, sliders, combos and fields, each covered by its own group",
    ),
    (
        "Stack",
        "shows the child its selection names; a tab bar switches it (`TabBar`)",
    ),
    (
        "SettingRow",
        "display only: a title, description and control slot",
    ),
    ("Badge", "display only: a pill in the corner of a button"),
    (
        "LineBadge",
        "display only: text on a colored circle or pill",
    ),
    ("Toast", "display only: a timed message"),
    ("ProgressBar", "display only: how far a task is"),
    ("Callout", "display only: a text pinned to a point"),
    ("Spinner", "display only: a turning ring"),
    ("Theme", "colors and fonts, no input"),
    ("Accessibility", "the accessibility tree, not input"),
];

#[test]
fn every_interactive_gallery_group_has_a_touch_scenario() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    // `GROUPS` lives in the gallery example, which a test cannot import.
    let gallery = std::fs::read_to_string(root.join("examples/gallery.rs")).unwrap();
    let table = gallery
        .split("const GROUPS")
        .nth(1)
        .and_then(|rest| rest.split("];").next())
        .expect("examples/gallery.rs has a `const GROUPS` table");
    let groups: Vec<(&str, &str)> = table
        .lines()
        .filter_map(|line| {
            let mut quoted = line.split('"').skip(1).step_by(2);
            Some((quoted.next()?, quoted.next()?))
        })
        .collect();
    assert!(
        groups.len() > 20,
        "the GROUPS table was not read: {groups:?}"
    );

    let mut with_touch = std::collections::BTreeSet::new();
    for file in std::fs::read_dir(root.join("tests/ron")).unwrap() {
        let path = file.unwrap().path();
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        if path.extension().is_none_or(|e| e != "ron") || !stem.contains("_touch") {
            continue;
        }
        // The gallery's rule: the first prefix that matches picks the group.
        if let Some((_, group)) = groups.iter().find(|(prefix, _)| stem.starts_with(prefix)) {
            with_touch.insert(*group);
        }
    }

    let mut missing: Vec<&str> = groups
        .iter()
        .map(|(_, group)| *group)
        .filter(|group| {
            !with_touch.contains(group)
                && !GROUPS_WITHOUT_TOUCH
                    .iter()
                    .any(|(exempt, _)| exempt == group)
        })
        .collect();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "these gallery groups have no `*_touch*.ron` scenario in tests/ron: {missing:?}; add one \
         or, if the widget takes no input, list it in GROUPS_WITHOUT_TOUCH"
    );
    for (exempt, reason) in GROUPS_WITHOUT_TOUCH {
        assert!(
            groups.iter().any(|(_, group)| *group == exempt),
            "{exempt} ({reason}) is exempt but is not a gallery group"
        );
        assert!(
            !with_touch.contains(exempt),
            "{exempt} has a touch scenario now: take it off GROUPS_WITHOUT_TOUCH"
        );
    }
}

/// The ink of the laid-out text of a badge, as `(left, top, right, bottom)` in logical pixels
/// from the top left of the badge, and the badge's size.
fn line_badge_ink(
    text: &str,
    size: bevy_pluim::line_badge::LineBadgeSize,
) -> ((f32, f32, f32, f32), Vec2) {
    line_badge_ink_at(text, size, Color::BLACK, 1.0)
}

/// [`line_badge_ink`] for a fill, at a scale factor (`UiScale` multiplies the camera's).
fn line_badge_ink_at(
    text: &str,
    size: bevy_pluim::line_badge::LineBadgeSize,
    color: Color,
    scale_factor: f32,
) -> ((f32, f32, f32, f32), Vec2) {
    let mut app = widgets_app();
    app.insert_resource(UiScale(scale_factor));
    let root = spawn_camera_and_root(app.world_mut());
    let badge = app
        .world_mut()
        .spawn((
            bevy_pluim::line_badge::LineBadge::new(text, color).with_size(size),
            ChildOf(root),
        ))
        .id();
    for _ in 0..8 {
        app.update();
    }
    let computed = app.world().get::<ComputedNode>(badge).unwrap();
    let info = app
        .world()
        .get::<bevy::text::TextLayoutInfo>(badge)
        .unwrap();
    let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for glyph in &info.glyphs {
        let half = glyph.atlas_info.rect.size() / 2.0;
        left = left.min(glyph.position.x - half.x);
        right = right.max(glyph.position.x + half.x);
        top = top.min(glyph.position.y - half.y);
        bottom = bottom.max(glyph.position.y + half.y);
    }
    // Bevy draws the text block from the top left of the content box.
    let block_left = computed.padding.min_inset.x;
    let block_top = computed.padding.min_inset.y;
    let scale = computed.inverse_scale_factor();
    (
        (
            (block_left + left) * scale,
            (block_top + top) * scale,
            (block_left + right) * scale,
            (block_top + bottom) * scale,
        ),
        computed.size() * scale,
    )
}

#[test]
fn a_line_badge_centers_the_glyphs_not_the_line_box_in_the_circle() {
    use bevy_pluim::line_badge::LineBadgeSize;
    for size in [LineBadgeSize::Regular, LineBadgeSize::Small] {
        for text in ["L3", "7", "IC", "L10"] {
            let ((left, top, right, bottom), badge) = line_badge_ink(text, size);
            let offset = f32::midpoint(top, bottom) - badge.y / 2.0;
            assert!(
                offset.abs() <= 0.5,
                "{text} {size:?}: the glyphs are {offset} px off the middle"
            );
            if text.chars().count() <= 2 {
                let across = f32::midpoint(left, right) - badge.x / 2.0;
                assert!(
                    across.abs() <= 0.5,
                    "{text} {size:?}: the glyphs are {across} px off the middle across"
                );
            }
        }
    }
}

#[test]
fn a_line_badge_centers_its_ink_at_every_scale_factor() {
    use bevy_pluim::line_badge::LineBadgeSize;
    for scale in [1.0, 1.5, 2.0] {
        for size in [LineBadgeSize::Regular, LineBadgeSize::Small] {
            for text in ["7", "L3", "IC12"] {
                let ((left, top, right, bottom), badge) =
                    line_badge_ink_at(text, size, Color::BLACK, scale);
                let offset = f32::midpoint(top, bottom) - badge.y / 2.0;
                assert!(
                    offset.abs() <= 1.0,
                    "{text} {size:?} at {scale}x: the ink is {offset} px off the middle"
                );
                if text.chars().count() <= 2 {
                    let across = f32::midpoint(left, right) - badge.x / 2.0;
                    assert!(
                        across.abs() <= 1.0,
                        "{text} {size:?} at {scale}x: the ink is {across} px off across"
                    );
                }
            }
        }
    }
}

#[test]
fn a_line_badge_with_a_light_fill_keeps_its_dark_ink_inside_at_every_scale_factor() {
    use bevy::color::palettes::tailwind::YELLOW_300;
    use bevy_pluim::line_badge::LineBadgeSize;
    for scale in [1.0, 1.5, 2.0] {
        for size in [LineBadgeSize::Regular, LineBadgeSize::Small] {
            for text in ["S1", "IC2", "S3"] {
                let ((left, top, right, bottom), badge) =
                    line_badge_ink_at(text, size, YELLOW_300.into(), scale);
                assert!(
                    left >= 0.0 && top >= 0.0 && right <= badge.x && bottom <= badge.y,
                    "{text} {size:?} at {scale}x: the ink {left},{top},{right},{bottom} leaves \
                     the {badge} badge"
                );
            }
        }
    }
}

#[test]
fn a_line_badge_keeps_the_ink_of_its_text_inside_the_circle_or_pill_with_a_margin() {
    use bevy_pluim::line_badge::LineBadgeSize;
    for size in [LineBadgeSize::Regular, LineBadgeSize::Small] {
        for text in ["1", "L1", "L10", "AB9", "AB99", "WW", "MW", "W10", "WWW"] {
            let ((left, top, right, bottom), badge) = line_badge_ink(text, size);
            let radius = badge.y / 2.0;
            // The shape is a stadium: the points within `radius` of the segment between the
            // centers of its two end caps; a circle is a stadium with a segment of no length.
            let (first, last) = (radius, badge.x - radius);
            let margin = 0.05 * badge.y;
            for corner in [(left, top), (right, top), (left, bottom), (right, bottom)] {
                let along = corner.0.clamp(first, last);
                let distance = (corner.0 - along).hypot(corner.1 - radius);
                assert!(
                    distance <= radius - margin,
                    "{text} {size:?}: the ink corner {corner:?} is {distance} px from the \
                     middle of a {badge} badge, which needs at most {}",
                    radius - margin
                );
            }
        }
    }
}

#[test]
fn a_line_badge_leaves_the_padding_of_other_text_alone() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let text = app
        .world_mut()
        .spawn((Node::default(), Text::new("Some text"), ChildOf(root)))
        .id();
    for _ in 0..8 {
        app.update();
    }
    assert_eq!(
        app.world().get::<Node>(text).unwrap().padding,
        UiRect::default()
    );
}

#[derive(Copy, Clone, Debug)]
enum ComboKind {
    Plain,
    Filter,
    Palette,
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

/// A combo `top` pixels down the root, in a window `window_height` high.
struct ResizedCombo {
    app: App,
    combo: Entity,
    popup: Entity,
    button: Entity,
}

impl ResizedCombo {
    fn new(kind: ComboKind, window_height: f32, top: f32) -> Self {
        let mut app = widgets_app();
        let root = spawn_camera_and_root(app.world_mut());
        let names = (0..10).map(|i| Item {
            data: format!("City {i}"),
        });
        let mut combo = app.world_mut().spawn((
            Node {
                margin: UiRect::top(px(top)),
                width: px(200),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(root),
        ));
        match kind {
            ComboKind::Plain => {
                combo.insert((
                    Combo,
                    Selection::builder().zero_or_one().build_with_items(names),
                ));
            }
            ComboKind::Filter => {
                combo.insert((
                    FilterCombo::default(),
                    Selection::builder().zero_or_one().build_with_items(names),
                ));
            }
            ComboKind::Palette => {
                combo.insert((
                    ColorPaletteCombo,
                    Selection::builder()
                        .zero_or_one()
                        .build_with_items([Color::WHITE; 40].map(|data| Item { data })),
                ));
            }
        }
        let combo = combo.id();
        let mut scene = Self {
            app,
            combo,
            popup: Entity::PLACEHOLDER,
            button: Entity::PLACEHOLDER,
        };
        scene.resize(window_height, top);
        let world = scene.app.world();
        (scene.popup, scene.button) = match kind {
            ComboKind::Plain => {
                let refs = world.get::<ComboRefs>(combo).unwrap();
                (refs.list(), refs.button())
            }
            ComboKind::Filter => {
                let refs = world.get::<FilterComboRefs>(combo).unwrap();
                (refs.popup(), refs.button())
            }
            ComboKind::Palette => {
                let refs = world.get::<ColorPaletteComboRefs>(combo).unwrap();
                (refs.popup(), refs.button())
            }
        };
        scene
    }

    fn settle(&mut self) {
        for _ in 0..8 {
            self.app.update();
        }
    }

    fn resize(&mut self, window_height: f32, top: f32) {
        let world = self.app.world_mut();
        let (window, mut primary) = world
            .query_filtered::<(Entity, &mut Window), With<PrimaryWindow>>()
            .single_mut(world)
            .unwrap();
        primary.resolution.set(800.0, window_height);
        // The camera learns the new size of its window from this message.
        world.write_message(WindowResized {
            window,
            width: 800.0,
            height: window_height,
        });
        world.get_mut::<Node>(self.combo).unwrap().margin.top = px(top);
        self.settle();
    }

    fn window_height(&mut self) -> f32 {
        let world = self.app.world_mut();
        world
            .query_filtered::<&Window, With<PrimaryWindow>>()
            .single(world)
            .unwrap()
            .height()
    }

    fn scroll_to_end(&mut self) {
        let world = self.app.world();
        let list = world
            .get::<ComboRefs>(self.combo)
            .map(ComboRefs::list)
            .or_else(|| {
                world
                    .get::<FilterComboRefs>(self.combo)
                    .map(FilterComboRefs::list)
            })
            .unwrap();
        self.app
            .world_mut()
            .get_mut::<ScrollPosition>(list)
            .unwrap()
            .0
            .y = 10_000.0;
        self.settle();
    }

    fn set_state(&mut self, state: ComboState) {
        self.app.world_mut().entity_mut(self.combo).insert(state);
        self.settle();
    }

    /// The top and bottom of a node in logical pixels.
    fn edges(&self, node: Entity) -> (f32, f32) {
        let world = self.app.world();
        let computed = world.get::<ComputedNode>(node).unwrap();
        let center = world.get::<UiGlobalTransform>(node).unwrap().translation.y;
        let half = computed.size().y / 2.0;
        let scale = computed.inverse_scale_factor();
        ((center - half) * scale, (center + half) * scale)
    }

    fn assert_below(&self) {
        let (popup, button) = (self.edges(self.popup), self.edges(self.button));
        assert!(popup.0 >= button.1 - 1.0, "below: {popup:?} {button:?}");
    }

    fn assert_whole_above(&self, full_height: f32) {
        let (popup, button) = (self.edges(self.popup), self.edges(self.button));
        assert!(popup.1 <= button.0 + 1.0, "above: {popup:?} {button:?}");
        let height = popup.1 - popup.0;
        assert!(
            (height - full_height).abs() < 1.0,
            "whole: {height} of {full_height}"
        );
    }
}

/// The popup's height with room to spare.
fn full_popup_height(kind: ComboKind) -> f32 {
    let mut scene = ResizedCombo::new(kind, 2000.0, 20.0);
    scene.set_state(ComboState::Open);
    let (top, bottom) = scene.edges(scene.popup);
    bottom - top
}

/// A small window caps the popup below the button; in the large one the capped height would still
/// fit below, but the whole popup fits only above.
fn a_capped_popup_moves_above_once_it_fits_there(kind: ComboKind, close_between: bool) {
    let full = full_popup_height(kind);
    let button_top = full + 60.0;
    let mut scene = ResizedCombo::new(kind, 220.0, 0.0);
    scene.set_state(ComboState::Open);
    scene.assert_below();
    let (top, bottom) = scene.edges(scene.popup);
    assert!(bottom - top < full - 1.0, "capped: {top} {bottom} {full}");
    let capped = bottom - top;
    if close_between {
        scene.set_state(ComboState::Closed);
    }
    // Room below for the capped popup and a little more, not for the whole one.
    let window_height = button_top + 40.0 + capped + 30.0;
    scene.resize(window_height, button_top - 20.0);
    if close_between {
        scene.set_state(ComboState::Open);
    }
    scene.assert_whole_above(full);
}

#[test]
fn a_capped_combo_popup_moves_above_once_the_window_has_grown() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Plain, false);
}

#[test]
fn a_capped_filter_combo_popup_moves_above_once_the_window_has_grown() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Filter, false);
}

#[test]
fn a_capped_palette_combo_popup_moves_above_once_the_window_has_grown() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Palette, false);
}

#[test]
fn a_combo_popup_opens_above_after_being_capped_while_open_before() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Plain, true);
}

#[test]
fn a_filter_combo_popup_opens_above_after_being_capped_while_open_before() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Filter, true);
}

#[test]
fn a_palette_combo_popup_opens_above_after_being_capped_while_open_before() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Palette, true);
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

#[test]
fn the_default_entry_of_a_palette_taller_than_the_popup_stays_in_view() {
    let mut scene = ResizedCombo::new(ComboKind::Palette, 2000.0, 20.0);
    scene
        .app
        .world_mut()
        .entity_mut(scene.combo)
        .insert(ColorPaletteDefault::default());
    scene.set_state(ComboState::Open);
    let world = scene.app.world_mut();
    let entry = world
        .query_filtered::<Entity, With<ColorPaletteDefaultButton>>()
        .single(world)
        .unwrap();
    let in_view = |scene: &ResizedCombo| {
        let (popup, entry) = (scene.edges(scene.popup), scene.edges(entry));
        assert!(
            entry.0 >= popup.0 && entry.1 <= popup.1,
            "{entry:?} in {popup:?}"
        );
        assert!((popup.1 - popup.0 - 250.0).abs() < 1.0, "{popup:?}");
    };
    in_view(&scene);
    // Capped by a small window, it still shows.
    scene.resize(220.0, 0.0);
    let (popup, entry_edges) = (scene.edges(scene.popup), scene.edges(entry));
    assert!(popup.1 - popup.0 < 249.0, "capped: {popup:?}");
    assert!(
        entry_edges.0 >= popup.0 && entry_edges.1 <= popup.1,
        "{entry_edges:?} in {popup:?}"
    );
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

/// The top and bottom of a node in logical pixels.
fn edges(app: &App, node: Entity) -> (f32, f32) {
    let computed = app.world().get::<ComputedNode>(node).unwrap();
    let center = app
        .world()
        .get::<UiGlobalTransform>(node)
        .unwrap()
        .translation
        .y;
    let scale = computed.inverse_scale_factor();
    let half = computed.size().y / 2.0;
    ((center - half) * scale, (center + half) * scale)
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

fn item_views(app: &App, list: Entity) -> Vec<Entity> {
    app.world()
        .get::<Children>(list)
        .map_or_default(|children| {
            children
                .iter()
                .filter(|child| app.world().entity(*child).contains::<ItemView>())
                .collect()
        })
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

/// The rectangle of a laid-out node, in logical pixels.
fn laid_out(app: &App, entity: Entity) -> Rect {
    let computed = app.world().get::<ComputedNode>(entity).unwrap();
    let transform = app.world().get::<UiGlobalTransform>(entity).unwrap();
    let scale = computed.inverse_scale_factor();
    Rect::from_center_size(transform.translation * scale, computed.size() * scale)
}

#[test]
fn widgets_stack_their_parts_when_the_app_brings_a_node() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let wide = || Node {
        width: px(420.0),
        ..default()
    };
    let cities = || {
        Selection::builder()
            .one()
            .build_with_items(["Delft", "Leiden"].map(Item::new))
    };
    let world = app.world_mut();
    let rows = world.spawn((SettingRows, wide(), ChildOf(root))).id();
    let first = world
        .spawn((SettingRow::new("One", "The first"), wide(), ChildOf(rows)))
        .id();
    let second = world
        .spawn((SettingRow::new("Two", "The second"), ChildOf(rows)))
        .id();
    let top = world
        .spawn((CollapsibleCard::new(FoldEdge::Top), wide(), ChildOf(root)))
        .id();
    let bottom = world
        .spawn((
            CollapsibleCard::new(FoldEdge::Bottom),
            wide(),
            ChildOf(root),
        ))
        .id();
    let panel = world
        .spawn((Panel::new("Trains"), wide(), ChildOf(root)))
        .id();
    let editor = world.spawn((ThemeEditor, wide(), ChildOf(root))).id();
    let padded = world
        .spawn((
            ThemeEditor,
            Node {
                padding: UiRect::all(px(30.0)),
                row_gap: px(3.0),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let combo = world.spawn((Combo, wide(), cities(), ChildOf(root))).id();
    let filter = world
        .spawn((FilterCombo::default(), wide(), cities(), ChildOf(root)))
        .id();
    for card in [top, bottom] {
        let body = app.world().get::<CollapsibleCardRefs>(card).unwrap().body();
        app.world_mut().spawn((
            Node {
                height: px(40.0),
                ..default()
            },
            ChildOf(body),
        ));
    }
    for _ in 0..6 {
        app.update();
    }

    let child = |app: &App, entity: Entity, index: usize| {
        app.world().get::<Children>(entity).unwrap()[index]
    };
    let assert_above = |app: &App, name: &str, upper: Entity, lower: Entity| {
        let (upper, lower) = (laid_out(app, upper), laid_out(app, lower));
        assert!(
            upper.max.y <= lower.min.y + 0.5,
            "{name}: {upper:?} is not above {lower:?}"
        );
    };
    assert_above(&app, "SettingRows", first, second);
    assert_above(
        &app,
        "SettingRow",
        child(&app, first, 0),
        child(&app, first, 1),
    );
    for (name, card) in [("Top card", top), ("Bottom card", bottom)] {
        assert_above(&app, name, child(&app, card, 0), child(&app, card, 1));
    }
    let header = app
        .world()
        .get::<CollapsibleCardRefs>(top)
        .unwrap()
        .header();
    assert_eq!(header, child(&app, top, 0));
    let header = app
        .world()
        .get::<CollapsibleCardRefs>(bottom)
        .unwrap()
        .header();
    assert_eq!(header, child(&app, bottom, 1));
    let refs = *app.world().get::<PanelRefs>(panel).unwrap();
    assert_above(&app, "Panel", refs.header(), refs.scroll_area());
    let refs = *app.world().get::<ThemeEditorRefs>(editor).unwrap();
    assert_above(&app, "ThemeEditor", refs.mode_label(), refs.scroll_area());
    let node = app.world().get::<Node>(padded).unwrap();
    assert_eq!(node.padding, UiRect::all(px(30.0)));
    assert_eq!(node.row_gap, px(3.0));
    let button = app.world().get::<ComboRefs>(combo).unwrap().button();
    let filter_button = app.world().get::<FilterComboRefs>(filter).unwrap().button();
    assert_above(&app, "Combo", button, child(&app, combo, 1));
    for (name, button) in [("Combo", button), ("FilterCombo", filter_button)] {
        let width = laid_out(&app, button).width();
        assert!((width - 420.0).abs() < 0.5, "{name} button is {width} wide");
    }
}

/// The logical rectangle of a laid-out node.
fn node_rect(app: &App, entity: Entity) -> Rect {
    let node = app.world().get::<ComputedNode>(entity).unwrap();
    let scale = node.inverse_scale_factor();
    let center = app
        .world()
        .get::<UiGlobalTransform>(entity)
        .unwrap()
        .translation;
    Rect::from_center_size(center * scale, node.size() * scale)
}

#[test]
fn a_popover_stays_inside_the_window_beside_an_anchor_at_each_edge() {
    let mut app = widgets_app();
    WidgetsSetup::Popover.build(app.world_mut()).unwrap();
    for _ in 0..3 {
        app.update();
    }
    let window = app
        .world_mut()
        .query_filtered::<&Window, With<PrimaryWindow>>()
        .single(app.world())
        .map(|window| Vec2::new(window.width(), window.height()))
        .unwrap();
    let popovers: Vec<(Entity, Entity, String)> = app
        .world_mut()
        .query::<(Entity, &Popover, &Name)>()
        .iter(app.world())
        .map(|(entity, popover, name)| (entity, popover.anchor, name.to_string()))
        .collect();
    let mut checked = 0;
    for (popover, anchor, name) in popovers {
        if !name.starts_with("top") && !name.starts_with("bottom") {
            continue;
        }
        app.world_mut()
            .entity_mut(popover)
            .insert(PopoverState::Open);
        for _ in 0..3 {
            app.update();
        }
        let (popup, button) = (node_rect(&app, popover), node_rect(&app, anchor));
        let margin = 10.0;
        assert!(
            popup.min.cmpge(Vec2::splat(margin - 0.5)).all()
                && popup.max.cmple(window - Vec2::splat(margin - 0.5)).all(),
            "{name}: {popup:?} in {window}"
        );
        if name.starts_with("top") {
            assert!(popup.min.y >= button.max.y, "{name}: below, {popup:?}");
        } else {
            assert!(popup.max.y <= button.min.y, "{name}: above, {popup:?}");
        }
        app.world_mut()
            .entity_mut(popover)
            .insert(PopoverState::Closed);
        app.update();
        checked += 1;
    }
    assert_eq!(checked, 4);
}

#[test]
fn an_open_popover_follows_its_anchor() {
    let mut app = widgets_app();
    WidgetsSetup::Popover.build(app.world_mut()).unwrap();
    for _ in 0..3 {
        app.update();
    }
    let (popover, anchor) = app
        .world_mut()
        .query::<(Entity, &Popover, &Name)>()
        .iter(app.world())
        .find(|(.., name)| name.as_str() == "filters popover")
        .map(|(entity, popover, _)| (entity, popover.anchor))
        .unwrap();
    app.world_mut()
        .entity_mut(popover)
        .insert(PopoverState::Open);
    for _ in 0..3 {
        app.update();
    }
    let gap = |app: &App| node_rect(app, popover).center() - node_rect(app, anchor).center();
    let before = gap(&app);

    app.world_mut().get_mut::<Node>(anchor).unwrap().left = px(700);
    for _ in 0..3 {
        app.update();
    }

    assert!(gap(&app).abs_diff_eq(before, 0.5), "{} {before}", gap(&app));
}

/// The size and offset of `widget` and every node under it, popups aside, relative to its center.
fn layout_of(app: &App, widget: Entity) -> Vec<(Vec2, Vec2)> {
    let origin = laid_out(app, widget).center();
    let mut found = Vec::new();
    let mut open = vec![widget];
    while let Some(entity) = open.pop() {
        if app.world().get::<ComputedNode>(entity).is_some() {
            let rect = laid_out(app, entity);
            found.push((rect.size(), rect.center() - origin));
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            // A popup is placed against the window, not the widget.
            open.extend(
                children
                    .iter()
                    .filter(|child| app.world().get::<Float>(*child).is_none()),
            );
        }
    }
    found
}

/// Spawns one widget of each kind in a wrapper of its own, with `node` as its `Node` or with none,
/// and returns each with its wrapper and horizontal margin.
fn widgets_with_and_without_a_node(
    app: &mut App,
    with_node: bool,
) -> Vec<(&'static str, Entity, Entity)> {
    let root = spawn_camera_and_root(app.world_mut());
    let world = app.world_mut();
    let names = ["Delft", "Leiden", "Haarlem"];
    let strings = || {
        Selection::builder()
            .one()
            .build_with_items(names.map(Item::new))
    };
    let chips = Selection::builder().one().build_with_items(
        ["Intercity", "Sprinter", "Night train", "Freight"].map(|label| Item {
            data: Chip::new(label),
        }),
    );
    let cards =
        Selection::builder()
            .one()
            .build_with_items(
                [("Tram", "Rail"), ("Ferry", "Water")].map(|(label, group)| Item {
                    data: GalleryCard::new(Handle::default(), label, group),
                }),
            );
    let tools = Selection::builder()
        .one()
        .build_with_items(["Draw", "Erase"].map(|label| Item {
            data: Tool::new(Handle::default(), label),
        }));
    let mut spawned = Vec::new();
    let mut spawn = |world: &mut World, name: &'static str, width: f32, bundle: Box<dyn Spawn>| {
        // The wrapper leaves the widget the same room whatever its margin is.
        let margin = if with_node {
            8.0
        } else if name == "Link" {
            4.0
        } else {
            0.0
        };
        let wrapper = world
            .spawn((
                Node {
                    width: px(2.0f32.mul_add(margin, width)),
                    flex_shrink: 0.0,
                    align_items: AlignItems::FlexStart,
                    ..default()
                },
                ChildOf(root),
            ))
            .id();
        let node = with_node.then(|| Node {
            margin: UiRect::all(px(8.0)),
            // The default width of a theme editor is the app's to keep or replace.
            width: if name == "ThemeEditor" {
                px(width)
            } else {
                Val::Auto
            },
            ..default()
        });
        let widget = bundle.spawn(world, wrapper, node);
        spawned.push((name, wrapper, widget));
    };
    spawn(
        world,
        "SegmentedControl",
        300.0,
        boxed((SegmentedControl, strings())),
    );
    spawn(world, "TabBar", 300.0, boxed((TabBar, strings())));
    spawn(world, "LightDarkToggle", 300.0, boxed(LightDarkToggle));
    spawn(world, "FilterChips", 200.0, boxed((FilterChips, chips)));
    spawn(
        world,
        "Toolbar",
        300.0,
        boxed((Toolbar::new(ToolbarStyle::Filled), tools)),
    );
    spawn(world, "Gallery", 100.0, boxed((Gallery, cards)));
    spawn(world, "Link", 200.0, boxed(Link::new("Timetable")));
    spawn(world, "Pill", 200.0, boxed(Pill::new("Idle")));
    spawn(world, "Kbd", 200.0, boxed(Kbd::new("R")));
    spawn(
        world,
        "ProgressBar",
        300.0,
        boxed(ProgressBar::new("Loading")),
    );
    spawn(world, "Callout", 200.0, boxed(Callout::new("Hi")));
    spawn(world, "TextField", 200.0, boxed(TextField::new("Delft")));
    spawn(
        world,
        "VirtualList",
        200.0,
        boxed((
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            Selection::builder()
                .one()
                .build_with_items(names.map(Item::new)),
        )),
    );
    spawn(world, "ThemeEditor", 440.0, boxed(ThemeEditor));
    spawn(world, "ToastStack", 200.0, boxed(ToastStack));
    let stack = spawned.last().unwrap().2;
    for _ in 0..2 {
        app.world_mut().spawn((
            Node {
                width: px(50.0),
                height: px(20.0),
                ..default()
            },
            ChildOf(stack),
        ));
    }
    for _ in 0..8 {
        app.update();
    }
    spawned
}

/// A bundle that can be spawned with or without a `Node` next to it.
trait Spawn {
    fn spawn(self: Box<Self>, world: &mut World, parent: Entity, node: Option<Node>) -> Entity;
}

struct Boxed<B>(B);

impl<B: Bundle> Spawn for Boxed<B> {
    fn spawn(self: Box<Self>, world: &mut World, parent: Entity, node: Option<Node>) -> Entity {
        match node {
            Some(node) => world.spawn((self.0, node, ChildOf(parent))).id(),
            None => world.spawn((self.0, ChildOf(parent))).id(),
        }
    }
}

fn boxed<B: Bundle>(bundle: B) -> Box<dyn Spawn> {
    Box::new(Boxed(bundle))
}

#[test]
fn widgets_keep_their_padding_and_gaps_when_the_app_brings_a_node() {
    let mut bare_app = widgets_app();
    let bare = widgets_with_and_without_a_node(&mut bare_app, false);
    let mut noded_app = widgets_app();
    let noded = widgets_with_and_without_a_node(&mut noded_app, true);

    let mut differences = Vec::new();
    for ((name, _, plain), (_, wrapper, widget)) in bare.into_iter().zip(noded) {
        let (expected, actual) = (layout_of(&bare_app, plain), layout_of(&noded_app, widget));
        let same = expected.len() == actual.len()
            && expected
                .iter()
                .zip(&actual)
                .all(|(a, b)| a.0.abs_diff_eq(b.0, 0.5) && a.1.abs_diff_eq(b.1, 0.5));
        if !same {
            differences.push(format!("{name}: {expected:?}\n  with a Node: {actual:?}"));
        }
        let margin = noded_app.world().get::<Node>(widget).unwrap().margin;
        assert_eq!(margin, UiRect::all(px(8.0)), "{name}");
        // A callout and a toast stack place themselves.
        if name != "Callout" && name != "ToastStack" {
            let outer = laid_out(&noded_app, wrapper).min;
            let inner = laid_out(&noded_app, widget).min;
            assert!(
                inner.abs_diff_eq(outer + Vec2::splat(8.0), 0.5),
                "{name}: {inner:?} in {outer:?}"
            );
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn a_widget_keeps_the_padding_and_gaps_the_app_chose() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let chosen = || Node {
        padding: UiRect::all(px(30.0)),
        column_gap: px(7.0),
        ..default()
    };
    let control = app
        .world_mut()
        .spawn((SegmentedControl, chosen(), ChildOf(root)))
        .id();
    let pill = app
        .world_mut()
        .spawn((Pill::new("Idle"), chosen(), ChildOf(root)))
        .id();
    app.update();
    // Replacing an immutable widget leaves the Node alone.
    app.world_mut()
        .entity_mut(pill)
        .insert(Pill::new("Running"));
    app.update();

    for entity in [control, pill] {
        let node = app.world().get::<Node>(entity).unwrap();
        assert_eq!(node.padding, UiRect::all(px(30.0)));
        assert_eq!(node.column_gap, px(7.0));
    }
}

#[test]
fn a_toast_stack_the_app_anchors_on_the_right_stays_there() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let stacks = [px(300.0), Val::Auto].map(|width| {
        let stack = app
            .world_mut()
            .spawn((
                ToastStack,
                Node {
                    position_type: PositionType::Absolute,
                    right: px(16.0),
                    width,
                    ..default()
                },
                ChildOf(root),
            ))
            .id();
        let toast = app
            .world_mut()
            .spawn((
                Node {
                    width: px(50.0),
                    height: px(20.0),
                    ..default()
                },
                ChildOf(stack),
            ))
            .id();
        (stack, toast)
    });
    for _ in 0..3 {
        app.update();
    }

    let edge = laid_out(&app, root).max.x - 16.0;
    for (stack, _) in stacks {
        let right = laid_out(&app, stack).max.x;
        assert!(
            (right - edge).abs() < 0.5,
            "stack ends at {right}, not {edge}"
        );
    }
    // A stack as wide as its toasts ends where they do.
    let right = laid_out(&app, stacks[1].1).max.x;
    assert!(
        (right - edge).abs() < 0.5,
        "toast ends at {right}, not {edge}"
    );
}

#[derive(Resource, Default)]
struct NotesCommits(Vec<String>);

fn ten_lines() -> String {
    (1..=10)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A 120 pixel high scroll area holding a three-line field with ten lines of text, one with a
/// single line, and a filler that lets the area scroll.
fn notes_app() -> App {
    let mut app = widgets_app();
    app.init_resource::<NotesCommits>();
    let root = spawn_camera_and_root(app.world_mut());
    let frame = app
        .world_mut()
        .spawn((
            Node {
                width: px(360),
                height: px(180),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    app.world_mut().spawn((
        ScrollArea::bundle(
            |parent| {
                let mut column = parent.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    ..default()
                });
                column.with_children(|contents| {
                    contents
                        .spawn((
                            TextField::new(ten_lines()).with_lines(3),
                            Name::new("notes"),
                            Node {
                                flex_shrink: 0.0,
                                ..default()
                            },
                        ))
                        .observe(
                            |commit: On<TextFieldCommit>, mut commits: ResMut<NotesCommits>| {
                                commits.0.push(commit.value.clone());
                            },
                        );
                    contents.spawn((
                        TextField::new("short").with_lines(3),
                        Name::new("short"),
                        Node {
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ));
                    contents.spawn(Node {
                        height: px(300),
                        flex_shrink: 0.0,
                        ..default()
                    });
                });
            },
            true,
            false,
        ),
        ChildOf(frame),
    ));
    for _ in 0..6 {
        app.update();
    }
    app
}

fn run_notes(app: &mut App, steps: impl IntoIterator<Item = Step>) {
    let report = Scenario::new("a multi-line text field")
        .steps(steps)
        .run_in(app);
    assert!(report.passed(), "{:#?}", report.failures());
}

fn entity_named(app: &mut App, name: &str) -> Entity {
    let world = app.world_mut();
    world
        .query::<(Entity, &Name)>()
        .iter(world)
        .find(|(_, found)| found.as_str() == name)
        .unwrap()
        .0
}

/// The input of the field named `name`.
fn notes_input(app: &mut App, name: &str) -> Entity {
    let field = entity_named(app, name);
    app.world().get::<TextFieldRefs>(field).unwrap().input()
}

fn text_offset(app: &mut App, name: &str) -> f32 {
    let input = notes_input(app, name);
    app.world()
        .get::<EditableText>(input)
        .unwrap()
        .viewport
        .offset
        .y
}

fn area_offset(app: &mut App) -> f32 {
    let world = app.world_mut();
    world
        .query_filtered::<&ScrollPosition, With<ScrollContents>>()
        .single(world)
        .unwrap()
        .y
}

/// Presses `key` with its logical key, which a tapped key has none of but the editor reads.
fn press_named_key(app: &mut App, key_code: KeyCode, logical_key: Key, state: ButtonState) {
    let world = app.world_mut();
    let window = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
        .unwrap();
    world.write_message(KeyboardInput {
        key_code,
        logical_key,
        state,
        text: None,
        repeat: false,
        window,
    });
    for _ in 0..3 {
        app.update();
    }
}

fn line_height(app: &mut App) -> f32 {
    let input = notes_input(app, "notes");
    app.world()
        .get::<EditableText>(input)
        .unwrap()
        .viewport
        .size
        .y
        / 3.0
}

#[test]
fn a_text_field_of_three_lines_is_three_lines_high_and_one_with_a_short_text_does_not_scroll() {
    let mut app = notes_app();
    let single = spawn_icon_field(&mut app, TextField::new("one"));
    let single = app.world().get::<TextFieldRefs>(single).unwrap().input();
    let notes = notes_input(&mut app, "notes");
    let height = |app: &App, input| {
        app.world()
            .get::<ComputedNode>(input)
            .unwrap()
            .content_box()
            .height()
    };
    let one = height(&app, single);
    assert!(
        one.mul_add(-3.0, height(&app, notes)).abs() <= 2.0,
        "{} for {one}",
        height(&app, notes)
    );

    run_notes(
        &mut app,
        [
            Step::move_to(Target::name("short")),
            Step::wheel(0.0, -40.0),
            Step::wait(2),
        ],
    );
    assert_eq!(text_offset(&mut app, "short"), 0.0);
    assert!(
        area_offset(&mut app) > 0.0,
        "a text that fits leaves the wheel"
    );
}

#[test]
fn the_wheel_over_a_text_field_scrolls_its_text_and_not_the_area_around_it() {
    for scale in [1.0, 2.0] {
        wheel_over_notes(scale);
    }
}

fn wheel_over_notes(scale: f32) {
    let mut app = notes_app();
    app.insert_resource(UiScale(scale));
    for _ in 0..6 {
        app.update();
    }
    run_notes(
        &mut app,
        [
            Step::move_to(Target::name("notes")),
            Step::wheel(0.0, 1000.0),
            Step::wait(2),
        ],
    );
    assert_eq!(text_offset(&mut app, "notes"), 0.0, "stops at the start");
    assert_eq!(area_offset(&mut app), 0.0);

    run_notes(&mut app, [Step::wheel(0.0, -20.0), Step::wait(2)]);
    assert_eq!(text_offset(&mut app, "notes"), 20.0 * scale);

    run_notes(&mut app, [Step::wheel(0.0, -1000.0), Step::wait(2)]);
    let end = text_offset(&mut app, "notes");
    let line = line_height(&mut app);
    assert!(
        7.0f32.mul_add(line, -end).abs() < line / 2.0,
        "ten lines less three, not {end} at {line} a line"
    );
    run_notes(&mut app, [Step::wheel(0.0, -40.0), Step::wait(2)]);
    assert_eq!(text_offset(&mut app, "notes"), end);
    assert_eq!(area_offset(&mut app), 0.0, "nothing passes on at the limit");
}

#[test]
fn a_finger_scrolls_the_text_of_a_field_without_selecting_or_panning_the_area() {
    let mut app = notes_app();
    run_notes(
        &mut app,
        [
            Step::move_to(Target::name("notes")),
            Step::wheel(0.0, 1000.0),
            Step::wait(2),
        ],
    );
    let notes = entity_named(&mut app, "notes");
    let center = app
        .world()
        .get::<UiGlobalTransform>(notes)
        .unwrap()
        .translation;
    run_notes(
        &mut app,
        [
            Step::touch_drag(
                Target::screen(center),
                Target::screen(center - Vec2::new(0.0, 60.0)),
                6,
            ),
            Step::wait(3),
        ],
    );
    let scrolled = text_offset(&mut app, "notes");
    assert!((scrolled - 60.0).abs() <= 1.0, "{scrolled}");
    assert_eq!(area_offset(&mut app), 0.0);
    let input = notes_input(&mut app, "notes");
    let selected = app
        .world()
        .get::<EditableText>(input)
        .unwrap()
        .editor
        .selected_text()
        .map(str::to_owned);
    assert_eq!(selected, None);
}

#[test]
fn a_finger_on_a_field_whose_text_fits_pans_the_area_around_it() {
    let mut app = notes_app();
    let short = entity_named(&mut app, "short");
    let center = app
        .world()
        .get::<UiGlobalTransform>(short)
        .unwrap()
        .translation;
    run_notes(
        &mut app,
        [
            Step::touch_drag(
                Target::screen(center),
                Target::screen(center - Vec2::new(0.0, 40.0)),
                6,
            ),
            Step::wait(3),
        ],
    );
    assert!(area_offset(&mut app) > 0.0);
    assert_eq!(text_offset(&mut app, "short"), 0.0);
}

#[test]
fn the_caret_keys_move_and_scroll_a_text_field_of_several_lines() {
    let mut app = notes_app();
    let notes = notes_input(&mut app, "notes");
    let line = line_height(&mut app);
    let caret = move |app: &App| {
        app.world()
            .get::<EditableText>(notes)
            .unwrap()
            .editor
            .raw_selection()
            .focus()
            .index()
    };
    // Lines 1 to 9 are 7 bytes with their line break.
    run_notes(
        &mut app,
        [
            Step::move_to(Target::name("notes")),
            Step::wheel(0.0, 1000.0),
            Step::wait(2),
        ],
    );
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(notes, FocusCause::Navigated);
    let press = |app: &mut App, key_code, key| {
        press_named_key(app, key_code, key, ButtonState::Pressed);
    };
    press_named_key(
        &mut app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Pressed,
    );
    press(&mut app, KeyCode::Home, Key::Home);
    press_named_key(
        &mut app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Released,
    );
    assert_eq!(caret(&app), 0);
    assert_eq!(text_offset(&mut app, "notes"), 0.0);

    press(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(caret(&app), 7);
    press(&mut app, KeyCode::PageDown, Key::PageDown);
    assert_eq!(caret(&app), 28, "three lines down");
    assert!(text_offset(&mut app, "notes") >= line);
    press(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    assert_eq!(caret(&app), 21);
    press(&mut app, KeyCode::PageUp, Key::PageUp);
    assert_eq!(caret(&app), 0);
    assert_eq!(text_offset(&mut app, "notes"), 0.0);
    assert_eq!(area_offset(&mut app), 0.0);
    assert!(
        app.world()
            .get_resource::<NotesCommits>()
            .unwrap()
            .0
            .is_empty()
    );
}

#[test]
fn a_long_line_wraps_in_a_text_field_of_several_lines_only() {
    let text = "a long line of words ".repeat(8);
    let mut app = notes_app();
    let single = spawn_icon_field(&mut app, TextField::new(text.clone()));
    let multi = spawn_icon_field(&mut app, TextField::new(text).with_lines(3));
    let lines = |app: &App, field| {
        let input = app.world().get::<TextFieldRefs>(field).unwrap().input();
        app.world()
            .get::<EditableText>(input)
            .unwrap()
            .editor
            .try_layout()
            .unwrap()
            .len()
    };
    assert_eq!(lines(&app, single), 1);
    assert!(lines(&app, multi) > 1);
}

/// Drags a finger on the notes field and lifts or cancels it in the frame of its last move, past
/// the end of the text it scrolls, and returns what is selected.
fn swipe_and_lift(from_the_end: bool, end: PointerAction) -> Option<String> {
    let mut app = notes_app();
    let wheel = if from_the_end { -1000.0 } else { 1000.0 };
    run_notes(
        &mut app,
        [
            Step::move_to(Target::name("notes")),
            Step::wheel(0.0, wheel),
            Step::wait(2),
        ],
    );
    let notes = entity_named(&mut app, "notes");
    let center = app
        .world()
        .get::<UiGlobalTransform>(notes)
        .unwrap()
        .translation;
    let step = Vec2::new(0.0, if from_the_end { -25.0 } else { 25.0 });
    run_notes(
        &mut app,
        [
            Step::touch_down(Target::screen(center)),
            Step::wait(2),
            Step::touch_move(Target::screen(center + step)),
            Step::wait(2),
        ],
    );
    let world = app.world_mut();
    let (id, location) = world
        .query::<(&PointerId, &PointerLocation)>()
        .iter(world)
        .find_map(|(id, pointer)| {
            matches!(id, PointerId::Touch(_)).then(|| (*id, pointer.location.clone()))
        })
        .unwrap();
    let location = location.unwrap();
    let last = Location {
        position: center + step * 2.0,
        ..location.clone()
    };
    world.write_message(PointerInput::new(
        id,
        last.clone(),
        PointerAction::Move {
            delta: last.position - location.position,
        },
    ));
    world.write_message(PointerInput::new(id, last, end));
    for _ in 0..3 {
        app.update();
    }
    let input = notes_input(&mut app, "notes");
    app.world()
        .get::<EditableText>(input)
        .unwrap()
        .editor
        .selected_text()
        .map(str::to_owned)
}

#[test]
fn a_finger_that_lifts_in_the_frame_of_its_last_move_selects_nothing() {
    for from_the_end in [false, true] {
        for end in [
            PointerAction::Release(PointerButton::Primary),
            PointerAction::Cancel,
        ] {
            assert_eq!(
                swipe_and_lift(from_the_end, end),
                None,
                "from the end: {from_the_end}, {end:?}"
            );
        }
    }
}

#[test]
fn a_long_placeholder_and_the_icon_keep_to_the_lines_of_a_text_field() {
    let image: Handle<Image> = bevy::asset::uuid_handle!("3e9f4051-6273-4d84-8eb5-a0b6fc718b29");
    let mut app = widgets_app();
    let field = spawn_icon_field(
        &mut app,
        TextField::new("")
            .with_placeholder("a long placeholder ".repeat(12))
            .with_icon(image)
            .with_lines(3),
    );
    let world = app.world();
    let refs = *world.get::<TextFieldRefs>(field).unwrap();
    // The top and bottom of a node's content box, or of the whole node.
    let edges = |entity, content: bool| {
        let node = world.get::<ComputedNode>(entity).unwrap();
        let center = world
            .get::<UiGlobalTransform>(entity)
            .unwrap()
            .translation
            .y;
        let rect = if content {
            node.content_box()
        } else {
            node.border_box()
        };
        (center + rect.min.y, center + rect.max.y)
    };
    let (lines_top, lines_bottom) = edges(refs.input(), true);
    assert!(
        edges(refs.placeholder(), false).1 > lines_bottom,
        "the placeholder is longer than the field"
    );
    let frame = world.get::<ChildOf>(refs.placeholder()).unwrap().parent();
    let (top, bottom) = edges(frame, false);
    assert!((top - lines_top).abs() <= 1.0, "{top} {lines_top}");
    assert!(
        (bottom - lines_bottom).abs() <= 1.0,
        "{bottom} {lines_bottom}"
    );
    let clip = world.get::<CalculatedClip>(refs.placeholder());
    assert!(
        matches!(clip, Some(CalculatedClip::Rects(clips)) if clips
            .iter()
            .any(|clip| (clip.rect.height() - (bottom - top)).abs() <= 1.0)),
        "cut off at the frame: {clip:?}"
    );
    let icon = edges(refs.icon().unwrap(), false);
    assert!((icon.0 - lines_top).abs() <= 1.0, "{icon:?} {lines_top}");
}
