//! Scenario tests: `bevy_stagecraft` drives this crate's widgets with
//! scripted pointer input in a headless app, and checks what they did.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "tests may abort loudly with a case-specific diagnostic"
)]

#[path = "../common/mod.rs"]
mod common;
#[path = "../widgets_check/mod.rs"]
mod widgets_check;
#[path = "../widgets_setup/mod.rs"]
mod widgets_setup;

mod accessibility;
mod badge;
mod callout;
mod color_palette;
mod color_palette_combo;
mod combo;
mod examples;
mod filter_chips;
mod filter_combo;
mod float;
mod focus;
mod gallery;
mod indicator;
mod kbd;
mod label;
mod light_dark_toggle;
mod line_badge;
mod list;
mod panel;
mod pill;
mod plugin;
mod popover;
mod push_button;
mod scroll_area;
mod segmented_control;
mod select;
mod switch;
mod tab_bar;
mod text_field;
mod toast;
mod toolbar;
mod tooltip;
mod virtual_list;

use bevy::ecs::schedule::{InternedScheduleLabel, ScheduleLabel, SingleThreadedExecutor};
use bevy::ecs::system::RunSystemOnce;

use bevy::a11y::AccessibilityNode;
use bevy::camera::{CameraUpdateSystems, NormalizedRenderTarget, RenderTarget};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input_focus::directional_navigation::{AutoNavigationConfig, DirectionalNavigationMap};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus, InputFocusVisible};
use bevy::math::CompassOctant;
use bevy::picking::input::PointerInputSettings;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::ui::auto_directional_navigation::{AutoDirectionalNavigation, AutoDirectionalNavigator};
use bevy::ui::{ComputedNode, IsDefaultUiCamera, UiGlobalTransform, UiSystems};
use bevy::ui_widgets::{ActiveDescendant, Button};
use bevy::window::{PrimaryWindow, WindowResized};
use bevy_pluim::badge::Badge;
use bevy_pluim::color_palette_combo::{ColorPaletteCombo, ColorPaletteComboRefs};
use bevy_pluim::combo::{Combo, ComboRefs, ComboState};
use bevy_pluim::filter_chips::{Chip, FilterChips};
use bevy_pluim::filter_combo::{FilterCombo, FilterComboRefs};
use bevy_pluim::gallery::{Gallery, GalleryCard};
use bevy_pluim::icon_button::{IconButton, IconButtonSize};
use bevy_pluim::kbd::Kbd;
use bevy_pluim::label::Label;
use bevy_pluim::list::ItemView;
use bevy_pluim::list::List;
use bevy_pluim::numeric_stepper::{NumericStepper, Value};
use bevy_pluim::pill::Pill;
use bevy_pluim::push_button::PushButton;
use bevy_pluim::segmented_control::SegmentedControl;
use bevy_pluim::select::{Item, ItemValues, Selection, SelectionParam, SelectionValue};
use bevy_pluim::toolbar::{Tool, Toolbar, ToolbarStyle};
use bevy_stagecraft::{
    AppCheck, Check, CheckResult, DEFAULT_WINDOW_SIZE, Probe, Registry, Scenario, ScenarioReport,
    Step, SyntheticInput, Target, load_ron_file,
};

use common::{spawn_camera_and_root, widgets_app};
use widgets_check::{AccessibleState, WidgetsCheck};

fn play(scenario: &Scenario) -> ScenarioReport {
    scenario.run_in(&mut widgets_app())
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

fn active_row(app: &App, list: Entity) -> Option<Entity> {
    app.world()
        .get::<ActiveDescendant>(list)
        .and_then(|active| active.0)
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

fn focus_of(app: &App) -> Option<Entity> {
    app.world().get_resource::<InputFocus>().unwrap().get()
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

const LETTERS: [&str; 3] = ["a", "b", "c"];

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

fn logical_width(app: &App, entity: Entity) -> f32 {
    let computed = app.world().get::<ComputedNode>(entity).unwrap();
    computed.size().x * computed.inverse_scale_factor()
}

#[path = "../../examples/overview/ui/mod.rs"]
#[expect(dead_code, reason = "the example's own `main` is not run by the test")]
mod overview;

#[derive(Copy, Clone, Debug)]
enum ComboKind {
    Plain,
    Filter,
    Palette,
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

/// The rectangle of a laid-out node, in logical pixels.
fn laid_out(app: &App, entity: Entity) -> Rect {
    let computed = app.world().get::<ComputedNode>(entity).unwrap();
    let transform = app.world().get::<UiGlobalTransform>(entity).unwrap();
    let scale = computed.inverse_scale_factor();
    Rect::from_center_size(transform.translation * scale, computed.size() * scale)
}
