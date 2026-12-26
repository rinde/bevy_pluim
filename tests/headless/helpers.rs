//! Helpers that more than one module of the headless tests uses.

#![expect(
    unreachable_pub,
    reason = "`pub` is the only visibility clippy accepts in a private test module"
)]

use bevy::MinimalPlugins;
use bevy::a11y::AccessibilityNode;
use bevy::asset::AssetPlugin;
use bevy::camera::ClearColor;
use bevy::camera::NormalizedRenderTarget;
use bevy::camera::visibility::VisibilityPlugin;
use bevy::ecs::system::RunSystemOnce;
use bevy::input::InputPlugin;
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::mesh::MeshPlugin;
use bevy::picking::DefaultPickingPlugins;
use bevy::picking::backend::HitData;
use bevy::picking::events::{
    Pointer, PointerClick, PointerDrag, PointerOut, PointerOver, PointerPress, PointerRelease,
    PointerState,
};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::{
    Location, PointerAction, PointerButton, PointerId, PointerInput, PointerLocation,
};
use bevy::prelude::*;
use bevy::reflect::structs::Struct;
use bevy::ui::{ComputedNode, ComputedUiRenderTargetInfo, Selected};
use bevy::ui_widgets::{Activate, Button, Scrollbar, ScrollbarThumb, SliderDragState, SliderValue};
use bevy::window::{PrimaryWindow, Window, WindowPlugin};
use bevy_pluim::UiRoot;
use bevy_pluim::WidgetsPlugin;
use bevy_pluim::color_palette::ColorPalette;
use bevy_pluim::color_push_button::ColorSquareRef;
use bevy_pluim::combo::ComboState;
use bevy_pluim::combo::{Combo, ComboRefs};
use bevy_pluim::divider::Divider;
use bevy_pluim::filter_chips::{Chip, ChipView, FilterChips};
use bevy_pluim::gallery::{Gallery, GalleryCard};
use bevy_pluim::icon_button::{IconButton, IconButtonSize};
use bevy_pluim::list::{ItemView, ItemViewSpawner, List};
use bevy_pluim::numeric_stepper::{NumericStepper, Value};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::scroll_area::ScrollArea;
use bevy_pluim::segmented_control::{Segment, SegmentIndicator, SegmentedControl};
use bevy_pluim::select::{
    Item, ItemOf, ItemValues, ItemsRef, Selection, SelectionBuilder, SelectionBuilderWithValue,
    SelectionParam,
};
use bevy_pluim::slider::{Slider, SliderRefs};
use bevy_pluim::stack::{Stack, StackChildSpawner, StackItem};
use bevy_pluim::tab_bar::{TabBar, TabBarTab};
use bevy_pluim::theme::Theme;
use bevy_pluim::toast::Toast;
use bevy_pluim::toolbar::{Tool, Toolbar, ToolbarButton, ToolbarStyle};
use bevy_pluim::virtual_list::{RowHeight, VirtualList, VirtualListRow};

/// Inserts the resources the render, window and UI plugins would; the headless app has none of them.
pub fn headless_app() -> App {
    headless_app_with(|_| {})
}

pub fn headless_app_with(extra: impl FnOnce(&mut App)) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins((AssetPlugin::default(), MeshPlugin, VisibilityPlugin));
    app.add_plugins(WindowPlugin {
        primary_window: None,
        ..default()
    });
    app.add_plugins(InputPlugin);
    app.add_plugins(DefaultPickingPlugins);
    app.init_resource::<ClearColor>();
    app.init_resource::<UiScale>();
    extra(&mut app);
    app.add_plugins(WidgetsPlugin);
    app.finish();
    app.cleanup();
    app
}

#[derive(Component, Clone, Default)]
pub struct PanelA;

#[derive(Component, Clone, Default)]
pub struct PanelB;

pub fn spawn_panel_a(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn(&mut commands, PanelA);
}

pub fn spawn_panel_b(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn(&mut commands, PanelB);
}

pub fn app_with_stack_child(create: impl FnOnce(&mut World) -> StackItem) -> App {
    let mut app = headless_app_with(|app| {
        app.add_plugins(bevy::scene::ScenePlugin);
    });
    let item = create(app.world_mut());
    let selection_ref = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items([(Item::new("a"), item)]),
        )
        .id();
    let root = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .spawn((Node::default(), Stack { selection_ref }, ChildOf(root)));
    for _ in 0..4 {
        app.update();
    }
    app
}

pub fn item_entities_of(app: &App, owner: Entity) -> Vec<Entity> {
    app.world()
        .get::<ItemValues>(owner)
        .unwrap()
        .iter()
        .collect()
}

pub fn pointer_over_or_out(app: &mut App, target: Entity, over: bool) {
    let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
    if over {
        app.world_mut().trigger(PointerOver {
            entity: target,
            pointer: Pointer::new(PointerId::Mouse, pointer_location()),
            hit,
        });
    } else {
        app.world_mut().trigger(PointerOut {
            entity: target,
            pointer: Pointer::new(PointerId::Mouse, pointer_location()),
            hit,
        });
    }
    app.update();
}

#[derive(Resource, Default)]
pub struct Activations(pub u32);

pub fn spawn_push_button(app: &mut App) -> Entity {
    app.init_resource::<Activations>();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("Go"), ChildOf(root)))
        .observe(|_: On<Activate>, mut activations: ResMut<Activations>| activations.0 += 1)
        .id();
    app.update();
    app.update();
    button
}

pub const fn pointer_location() -> Location {
    Location {
        target: NormalizedRenderTarget::None {
            width: 1,
            height: 1,
        },
        position: Vec2::ZERO,
    }
}

pub fn press(app: &mut App, target: Entity) {
    press_with(app, target, PointerButton::Primary, PointerId::Mouse);
}

pub fn press_with(app: &mut App, target: Entity, button: PointerButton, pointer: PointerId) {
    app.world_mut().trigger(PointerPress {
        entity: target,
        pointer: Pointer::new(pointer, pointer_location()),
        count: 1,
        button,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.update();
}

/// A release with no `Click`, which activates nothing.
pub fn release(app: &mut App, target: Entity) {
    app.world_mut().trigger(PointerRelease {
        entity: target,
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.update();
}

/// Bevy's picking emits `Click` before `Release` when the button comes up.
pub fn click_and_release(app: &mut App, target: Entity) {
    app.world_mut().trigger(PointerClick {
        entity: target,
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        count: 1,
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: std::time::Duration::ZERO,
    });
    app.world_mut().trigger(PointerRelease {
        entity: target,
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.update();
}

pub fn background(app: &App, entity: Entity) -> Color {
    app.world()
        .entity(entity)
        .get::<BackgroundColor>()
        .unwrap()
        .0
}

/// Only `Update` runs: `PreUpdate`'s `update_is_hovered` would put the `Hovered` of
/// the headless app, which has no pointer over anything, back to false first.
pub fn hover_and_toggle_theme(app: &mut App, entity: Entity) {
    app.world_mut().entity_mut(entity).insert(Hovered(true));
    toggle_theme(app);
    app.world_mut().run_schedule(Update);
}

pub fn is_hovered(app: &App, entity: Entity) -> bool {
    app.world().get::<Hovered>(entity).is_some_and(Hovered::get)
}

/// The schedules of a frame that restyle, without the `PreUpdate` that clears a hand-set hover.
pub fn run_restyle_schedules(app: &mut App) {
    app.world_mut().run_schedule(Update);
    app.world_mut().run_schedule(PostUpdate);
    app.world_mut().run_schedule(Last);
}

pub fn expanded(app: &App, entity: Entity) -> Option<bool> {
    app.world()
        .entity(entity)
        .get::<AccessibilityNode>()
        .unwrap()
        .is_expanded()
}

pub fn click(app: &mut App, target: Entity) {
    press(app, target);
    click_and_release(app, target);
}

pub fn spawn_combo(app: &mut App) -> (Entity, Entity) {
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["a", "b"].map(|s| Item::new(s.to_string()))),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    let button = app
        .world()
        .entity(combo)
        .get::<ComboRefs>()
        .unwrap()
        .button();
    (combo, button)
}

pub fn controls(app: &App, entity: Entity) -> Vec<u64> {
    app.world()
        .get::<AccessibilityNode>(entity)
        .unwrap()
        .controls()
        .iter()
        .map(|id| id.0)
        .collect()
}

pub fn accessibility_changed_at(app: &App, entity: Entity) -> bevy::ecs::change_detection::Tick {
    app.world()
        .entity(entity)
        .get_ref::<AccessibilityNode>()
        .unwrap()
        .last_changed()
}

pub fn label(app: &App, entity: Entity) -> Option<&str> {
    app.world()
        .get::<AccessibilityNode>(entity)
        .unwrap()
        .label()
}

pub fn activate(app: &mut App, button: Entity) {
    app.world_mut().trigger(Activate { entity: button });
    app.update();
    app.update();
}

pub fn toggle_theme(app: &mut App) {
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .light_dark_toggle();
}

pub fn node_display(app: &App, entity: Entity) -> Display {
    app.world().entity(entity).get::<Node>().unwrap().display
}

pub fn single_entity_with<T: Component>(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<T>>();
    query.single(world).unwrap()
}

pub fn no_entity_with<T: Component>(app: &mut App) -> bool {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<T>>();
    query.iter(world).next().is_none()
}

pub fn item_views(app: &App, list: Entity) -> Vec<Entity> {
    app.world()
        .entity(list)
        .get::<Children>()
        .map_or_default(|children| {
            children
                .iter()
                .filter(|child| app.world().entity(*child).contains::<ItemView>())
                .collect()
        })
}

pub fn item_label(app: &App, item: Entity) -> String {
    app.world()
        .entity(item)
        .get::<Item<String>>()
        .unwrap()
        .data
        .clone()
}

pub fn selection_labels(app: &App, selection_ref: Entity) -> Vec<String> {
    let Selection::Value(selection) = app
        .world()
        .entity(selection_ref)
        .get::<Selection>()
        .unwrap()
    else {
        return Vec::new();
    };
    selection.iter().map(|item| item_label(app, item)).collect()
}

pub fn click_row(app: &mut App, row: Entity) {
    click_and_release(app, row);
    app.update();
}

pub const RED: Color = Color::srgb(1.0, 0.0, 0.0);
pub const GREEN: Color = Color::srgb(0.0, 1.0, 0.0);
pub const BLUE: Color = Color::srgb(0.0, 0.0, 1.0);

pub fn spawn_palette(
    app: &mut App,
    selection: SelectionBuilderWithValue,
) -> (Entity, Vec<Entity>, Entity) {
    let root = app.world_mut().spawn(Node::default()).id();
    let items: Vec<_> = [RED, GREEN, BLUE]
        .into_iter()
        .map(|data| Item { data })
        .collect();
    let selection_ref = app
        .world_mut()
        .spawn(selection.build_with_items(items))
        .id();
    let palette = spawn_palette_on(app, root, selection_ref);
    let swatches = item_views(app, palette);
    (palette, swatches, selection_ref)
}

pub fn spawn_palette_on(app: &mut App, root: Entity, selection_ref: Entity) -> Entity {
    let palette = app
        .world_mut()
        .spawn((
            ColorPalette,
            Selection::reference(selection_ref),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    palette
}

pub fn swatch_color(app: &App, swatch: Entity) -> Color {
    let item_ref = app.world().entity(swatch).get::<ItemView>().unwrap().item();
    app.world()
        .entity(item_ref)
        .get::<Item<Color>>()
        .unwrap()
        .data
}

pub fn selected_colors(app: &App, palette: Entity) -> Vec<Color> {
    item_views(app, palette)
        .into_iter()
        .filter(|swatch| app.world().entity(*swatch).contains::<Selected>())
        .map(|swatch| swatch_color(app, swatch))
        .collect()
}

pub fn selection_colors(app: &App, selection_ref: Entity) -> Vec<Color> {
    let Selection::Value(selection) = app
        .world()
        .entity(selection_ref)
        .get::<Selection>()
        .unwrap()
    else {
        return Vec::new();
    };
    selection
        .iter()
        .map(|item| app.world().entity(item).get::<Item<Color>>().unwrap().data)
        .collect()
}

#[derive(Resource, Default)]
pub struct CreatedViews(pub Vec<(Entity, Entity)>);

#[derive(Component)]
pub struct RowButton;

#[derive(Component)]
pub struct RowText;

pub fn spawn_row(
    spawner: In<ItemViewSpawner>,
    mut commands: Commands,
    mut created: ResMut<CreatedViews>,
) {
    let ItemViewSpawner { item, view } = *spawner;
    created.0.push((item, view));
    commands.entity(view).with_children(|parent| {
        parent.spawn((Text::new("row"), RowText));
        parent.spawn((Node::default(), Button, RowButton));
    });
}

pub fn segments_of(app: &App, control: Entity) -> Vec<Entity> {
    app.world()
        .entity(control)
        .get::<Children>()
        .unwrap()
        .iter()
        .filter(|c| app.world().entity(*c).contains::<Segment>())
        .collect()
}

pub fn segment_text(app: &App, segment: Entity) -> String {
    let label = app.world().entity(segment).get::<Children>().unwrap()[0];
    app.world().entity(label).get::<Text>().unwrap().0.clone()
}

pub fn selected_segments(app: &App, control: Entity) -> Vec<String> {
    segments_of(app, control)
        .into_iter()
        .filter(|s| app.world().entity(*s).contains::<Selected>())
        .map(|s| segment_text(app, s))
        .collect()
}

pub fn indicator_of(app: &App, control: Entity) -> Entity {
    app.world()
        .entity(control)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|c| app.world().entity(*c).contains::<SegmentIndicator>())
        .unwrap()
}

pub fn spawn_segmented_control(app: &mut App) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let control = app
        .world_mut()
        .spawn((
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["Auto", "Manual", "Off"].map(Item::new)),
            ChildOf(root),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    control
}

pub fn select_by_text(app: &mut App, selection: Entity, text: &'static str) {
    app.world_mut()
        .run_system_once(
            move |mut selections: SelectionParam, items: Query<(Entity, &Item<String>)>| {
                let item = items.iter().find(|(_, i)| i.data == text).unwrap().0;
                selections.update_selection(selection, |s| s.set_selection([item]));
            },
        )
        .unwrap();
    app.update();
    app.update();
}

pub fn tabs_of(app: &App, bar: Entity) -> Vec<Entity> {
    app.world()
        .entity(bar)
        .get::<Children>()
        .unwrap()
        .iter()
        .filter(|c| app.world().entity(*c).contains::<TabBarTab>())
        .collect()
}

pub fn spawn_tab_bar(app: &mut App, selection: impl Bundle) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let bar = app
        .world_mut()
        .spawn((TabBar, selection, ChildOf(root)))
        .id();
    for _ in 0..3 {
        app.update();
    }
    bar
}
pub fn spawn_chips(app: &mut App, chips: [Chip; 3]) -> (Entity, Entity) {
    let root = app.world_mut().spawn(Node::default()).id();
    let chips_entity = app
        .world_mut()
        .spawn((
            FilterChips,
            Selection::builder()
                .one()
                .build_with_items(chips.map(|data| Item { data })),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    app.update();
    (root, chips_entity)
}

pub fn chip_views(app: &App, chips: Entity) -> Vec<Entity> {
    app.world()
        .entity(chips)
        .get::<Children>()
        .map_or_default(|children| {
            children
                .iter()
                .filter(|c| app.world().entity(*c).contains::<ChipView>())
                .collect()
        })
}

pub fn three_chips() -> [Chip; 3] {
    [
        Chip::with_count("All", 4),
        Chip::with_count("Running", 2),
        Chip::new("Problems"),
    ]
}

pub fn tools() -> [Tool; 4] {
    [
        Tool::in_group(Handle::default(), "Select", 0),
        Tool::in_group(Handle::default(), "Rail", 1),
        Tool::in_group(Handle::default(), "Signal", 1),
        Tool::in_group(Handle::default(), "Train", 2),
    ]
}

pub fn toolbar_children(app: &App, toolbar: Entity) -> Vec<Entity> {
    app.world()
        .entity(toolbar)
        .get::<Children>()
        .map_or_default(|c| c.iter().collect())
}

pub fn toolbar_buttons(app: &App, toolbar: Entity) -> Vec<Entity> {
    toolbar_children(app, toolbar)
        .into_iter()
        .filter(|c| app.world().entity(*c).contains::<ToolbarButton>())
        .collect()
}

pub fn spawn_toolbar(
    app: &mut App,
    style: ToolbarStyle,
    builder: SelectionBuilderWithValue,
) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let toolbar = app
        .world_mut()
        .spawn((
            Toolbar::new(style),
            builder.build_with_items(tools().map(|data| Item { data })),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    app.update();
    toolbar
}

pub fn spawn_gallery(app: &mut App) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let cards = [
        ("Steam", "Locomotives"),
        ("Diesel", "Locomotives"),
        ("Electric", "Locomotives"),
        ("Passenger", "Wagons"),
        ("Box wagon", "Wagons"),
    ]
    .map(|(label, group)| Item {
        data: GalleryCard::new(Handle::default(), label, group),
    });
    let gallery = app
        .world_mut()
        .spawn((
            Gallery,
            Selection::builder().one().build_with_items(cards),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    app.update();
    gallery
}

pub fn children_of(app: &App, entity: Entity) -> Vec<Entity> {
    app.world()
        .entity(entity)
        .get::<Children>()
        .map_or_default(|children| children.iter().collect())
}

pub fn gallery_groups(app: &App, gallery: Entity) -> Vec<(String, Vec<Entity>)> {
    children_of(app, gallery)
        .into_iter()
        .filter(|child| !app.world().entity(*child).contains::<Divider>())
        .map(|group| {
            let parts = children_of(app, group);
            let heading = app
                .world()
                .entity(parts[0])
                .get::<Text>()
                .unwrap()
                .0
                .clone();
            (heading, children_of(app, parts[1]))
        })
        .collect()
}

#[derive(Component)]
pub struct AppOwnedChild;

pub fn border_top(app: &App, entity: Entity) -> Color {
    app.world().entity(entity).get::<BorderColor>().unwrap().top
}

/// Advances `Time` by 200 ms and runs `Update` only: `PreUpdate`'s `update_is_hovered` would
/// put the `Hovered` of the headless app, which has no pointer over anything, back to false.
pub fn tick(app: &mut App) {
    app.world_mut()
        .get_resource_mut::<Time>()
        .unwrap()
        .advance_by(std::time::Duration::from_millis(200));
    app.world_mut().run_schedule(Update);
}

pub fn tooltip_app() -> (App, Entity) {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((
            IconButton::new(Handle::default(), "Pause", IconButtonSize::Regular),
            ChildOf(root),
        ))
        .id();
    tick(&mut app);
    tick(&mut app);
    (app, button)
}

pub fn set_render_target(app: &mut App, node: Entity, physical: UVec2, scale_factor: f32) {
    let mut info = ComputedUiRenderTargetInfo::default();
    info.field_mut("physical_size").unwrap().apply(&physical);
    info.field_mut("scale_factor").unwrap().apply(&scale_factor);
    app.world_mut().entity_mut(node).insert(info);
}

pub fn settle(app: &mut App) {
    for _ in 0..3 {
        app.update();
    }
}

pub fn count_toasts(app: &mut App) -> usize {
    let world = app.world_mut();
    world
        .query_filtered::<(), With<Toast>>()
        .iter(world)
        .count()
}

pub fn ui_root_count(app: &mut App) -> usize {
    app.world_mut()
        .query_filtered::<(), With<UiRoot>>()
        .iter(app.world())
        .count()
}

pub fn text_of(app: &App, entity: Entity) -> String {
    app.world().entity(entity).get::<Text>().unwrap().0.clone()
}

pub fn accessible_label(app: &App, entity: Entity) -> Option<String> {
    app.world()
        .entity(entity)
        .get::<AccessibilityNode>()
        .unwrap()
        .label()
        .map(str::to_owned)
}

pub fn spawn_item_source(app: &mut App, texts: &[&'static str]) -> Entity {
    let source = app.world_mut().spawn_empty().id();
    for text in texts {
        app.world_mut().spawn((Item::new(*text), ItemOf(source)));
    }
    app.update();
    source
}

pub fn segment_texts(app: &App, control: Entity) -> Vec<String> {
    segments_of(app, control)
        .iter()
        .map(|s| segment_text(app, *s))
        .collect()
}

pub fn three_colors() -> Vec<Item<Color>> {
    use bevy::color::palettes::tailwind::{BLUE_500, GREEN_500, RED_500};
    [RED_500, BLUE_500, GREEN_500]
        .into_iter()
        .map(|data| Item { data: data.into() })
        .collect()
}

pub fn items_of(app: &App, selection_ref: Entity) -> Vec<Entity> {
    app.world()
        .entity(selection_ref)
        .get::<ItemValues>()
        .unwrap()
        .iter()
        .collect()
}

pub fn combo_square(app: &App, button: Entity) -> Color {
    let square = app.world().get::<ColorSquareRef>(button).unwrap().entity();
    app.world().get::<BackgroundColor>(square).unwrap().0
}

pub fn combo_value(app: &App, button: Entity) -> String {
    app.world()
        .get::<AccessibilityNode>(button)
        .unwrap()
        .value()
        .unwrap_or_default()
        .to_owned()
}

pub fn press_key_on(app: &mut App, key_code: KeyCode) {
    send_press(app, key_code, false);
}

/// Sends the repeated press of a held key.
pub fn hold_key_on(app: &mut App, key_code: KeyCode) {
    send_press(app, key_code, true);
}

fn send_press(app: &mut App, key_code: KeyCode, repeat: bool) {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .unwrap();
    app.world_mut().write_message(KeyboardInput {
        key_code,
        logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
        state: ButtonState::Pressed,
        text: None,
        repeat,
        window,
    });
    app.update();
    app.update();
}

pub fn selected_items(app: &App, list: Entity) -> Vec<Entity> {
    match app.world().get::<Selection>(list) {
        Some(Selection::Value(value)) => value.iter().collect(),
        _ => Vec::new(),
    }
}

pub fn click_with(app: &mut App, target: Entity, button: PointerButton, pointer: PointerId) {
    app.world_mut().trigger(PointerClick {
        entity: target,
        pointer: Pointer::new(pointer, pointer_location()),
        count: 1,
        button,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: std::time::Duration::ZERO,
    });
    app.update();
}

/// What picking records for a button that is down, which the events triggered here do not.
pub fn hold(app: &mut App, button: PointerButton, held: Entity) {
    let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
    app.world_mut()
        .get_resource_mut::<PointerState>()
        .unwrap()
        .get_mut(PointerId::Mouse, button)
        .pressing
        .insert(
            held,
            (
                pointer_location(),
                bevy::platform::time::Instant::now(),
                hit,
            ),
        );
}

pub fn release_with(app: &mut App, target: Entity, button: PointerButton, pointer: PointerId) {
    app.world_mut().trigger(PointerRelease {
        entity: target,
        pointer: Pointer::new(pointer, pointer_location()),
        button,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.update();
}

pub fn input_text(app: &App, input: Entity) -> String {
    app.world()
        .entity(input)
        .get::<bevy::text::EditableText>()
        .unwrap()
        .value()
        .to_string()
}

pub fn focus_text_input(app: &mut App, input: Entity) {
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(input, FocusCause::Navigated);
    for _ in 0..2 {
        app.update();
    }
}

pub fn press_text_key(
    app: &mut App,
    window: Entity,
    key_code: KeyCode,
    logical_key: bevy::input::keyboard::Key,
) {
    app.world_mut()
        .write_message(bevy::input::keyboard::KeyboardInput {
            key_code,
            logical_key,
            state: bevy::input::ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
    for _ in 0..3 {
        app.update();
    }
}

pub fn scrub_stepper_app(initial: u8) -> (App, Entity, Entity, Entity) {
    let mut app = headless_app_with(|app| {
        app.add_plugins((bevy::text::TextPlugin, bevy::ui_widgets::TextInputPlugin));
    });
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.world_mut().spawn(Camera2d);
    let root = app.world_mut().spawn(Node::default()).id();
    let stepper = app
        .world_mut()
        .spawn((
            NumericStepper::default(),
            Value::new_u8(initial, 0, 9, 1).unwrap(),
            ChildOf(root),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let label = app
        .world()
        .entity(stepper)
        .get::<Children>()
        .unwrap()
        .iter()
        .find(|kid| app.world().entity(*kid).contains::<Text>())
        .unwrap();
    (app, window, stepper, label)
}

pub fn give_width(app: &mut App, stepper: Entity) {
    app.world_mut().entity_mut(stepper).insert(ComputedNode {
        size: Vec2::new(100.0, 20.0),
        inverse_scale_factor: 1.0,
        ..default()
    });
}

pub fn press_and_drag(app: &mut App, target: Entity, button: PointerButton, dx: f32) {
    app.world_mut().trigger(PointerPress {
        entity: target,
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        count: 1,
        button,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
    });
    app.world_mut().trigger(PointerDrag {
        entity: target,
        pointer: Pointer::new(PointerId::Mouse, pointer_location()),
        button,
        distance: Vec2::new(dx, 0.0),
        delta: Vec2::new(dx, 0.0),
    });
    app.update();
}

pub fn access_of(
    app: &App,
    entity: Entity,
) -> (
    accesskit::Role,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    let node = app.world().get::<AccessibilityNode>(entity).unwrap();
    (
        node.role(),
        node.label().map(str::to_owned),
        node.value().map(str::to_owned),
        node.description().map(str::to_owned),
    )
}

pub fn reset_accessibility_node(app: &mut App, entity: Entity) {
    let mut node = app
        .world_mut()
        .get_mut::<AccessibilityNode>(entity)
        .unwrap();
    *node = AccessibilityNode(accesskit::Node::new(accesskit::Role::Button));
}

pub fn accessibility_node_of(app: &App, entity: Entity) -> &AccessibilityNode {
    app.world().get::<AccessibilityNode>(entity).unwrap()
}

/// Inserts `widget` on a selection that is already there, a frame later or in the same frame.
pub fn widgets_added_after_their_selection<W: Component + Default>(
    app: &mut App,
    frame_between: bool,
    texts: fn(&App, Entity) -> Vec<String>,
) {
    let root = app.world_mut().spawn(Node::default()).id();
    let source = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["a", "b"].map(Item::new)),
        )
        .id();
    app.update();
    let widget = app
        .world_mut()
        .spawn((Selection::reference(source), ChildOf(root)))
        .id();
    if frame_between {
        settle_frames(app);
    }
    app.world_mut().entity_mut(widget).insert(W::default());
    settle_frames(app);
    assert_eq!(texts(app, widget), ["a", "b"]);

    let together = app
        .world_mut()
        .spawn((W::default(), Selection::reference(source), ChildOf(root)))
        .id();
    settle_frames(app);
    assert_eq!(texts(app, together), ["a", "b"]);
}

pub fn swap_items(app: &mut App, source: Entity, removed: &[&str], added: &[&str]) {
    let doomed: Vec<Entity> = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Item<String>, &ItemOf)>();
        query
            .iter(world)
            .filter(|(_, item, of)| of.0 == source && removed.contains(&item.data.as_str()))
            .map(|(entity, ..)| entity)
            .collect()
    };
    for entity in doomed {
        app.world_mut().entity_mut(entity).despawn();
    }
    for name in added {
        app.world_mut().spawn((Item::new(*name), ItemOf(source)));
    }
    for _ in 0..3 {
        app.update();
    }
}

/// Entities the pointers are on, for [`wheel_app`]: the headless app has no picking backend, so
/// the hover map is written by hand after picking has rebuilt it, before picking reads it.
#[derive(Resource, Default)]
pub struct FakeHover(pub Vec<(PointerId, Entity)>);

pub fn write_fake_hover(
    fake: Res<FakeHover>,
    mut hover_map: ResMut<bevy::picking::hover::HoverMap>,
    mut inputs: MessageReader<PointerInput>,
) {
    // As picking's own map, which leaves out a pointer in the frame that cancels it.
    let canceled: Vec<_> = inputs
        .read()
        .filter(|input| matches!(input.action, PointerAction::Cancel))
        .map(|input| input.pointer_id)
        .collect();
    // Listed front to back.
    for (depth, (pointer, entity)) in (0u8..).zip(&fake.0) {
        if canceled.contains(pointer) {
            continue;
        }
        hover_map.entry(*pointer).or_default().insert(
            *entity,
            HitData::new(Entity::PLACEHOLDER, f32::from(depth), None, None),
        );
    }
}

pub fn wheel_app() -> App {
    let mut app = headless_app_with(|app| {
        app.init_resource::<FakeHover>();
        app.add_systems(
            PreUpdate,
            write_fake_hover
                .after(bevy::picking::hover::generate_hovermap)
                .before(bevy::picking::hover::update_interactions),
        );
    });
    app.update();
    app
}

pub fn hover(app: &mut App, pointers: &[(PointerId, Entity)]) {
    app.world_mut().get_resource_mut::<FakeHover>().unwrap().0 = pointers.to_vec();
}

/// Puts `pointer` on the nodes in `under`, and leaves every other pointer where it was.
pub fn move_hover(app: &mut App, pointer: PointerId, under: &[Entity]) {
    let mut fake = app.world_mut().get_resource_mut::<FakeHover>().unwrap();
    fake.0.retain(|&(other, _)| other != pointer);
    fake.0.extend(under.iter().map(|&entity| (pointer, entity)));
}

pub fn row_text(app: &App, view: Entity) -> String {
    app.world()
        .get::<Children>(view)
        .unwrap()
        .iter()
        .find_map(|child| app.world().get::<Text>(child).map(|text| text.0.clone()))
        .unwrap()
}

pub fn views_of_list(app: &mut App, list: Entity) -> Vec<Entity> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &ItemView)>();
    query
        .iter(world)
        .filter(|(_, view)| view.list() == list)
        .map(|(entity, _)| entity)
        .collect()
}

pub fn rename(app: &mut App, item: Entity, text: &str) {
    app.world_mut().get_mut::<Item<String>>(item).unwrap().data = text.to_string();
    for _ in 0..4 {
        app.update();
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Drawn {
    List,
    VirtualList,
    Segments,
    Tabs,
}

pub fn spawn_drawn(
    app: &mut App,
    kind: Drawn,
    source: Entity,
    selection: fn(SelectionBuilder) -> SelectionBuilderWithValue,
) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let selection = selection(Selection::builder()).build_with_items_ref(source);
    let widget = match kind {
        Drawn::List => app.world_mut().spawn((List, selection, ChildOf(root))).id(),
        Drawn::VirtualList => app
            .world_mut()
            .spawn((
                VirtualList::new(RowHeight::new(28.0).unwrap()),
                selection,
                ChildOf(root),
            ))
            .id(),
        Drawn::Segments => app
            .world_mut()
            .spawn((SegmentedControl, selection, ChildOf(root)))
            .id(),
        Drawn::Tabs => app
            .world_mut()
            .spawn((TabBar, selection, ChildOf(root)))
            .id(),
    };
    for _ in 0..3 {
        app.update();
    }
    widget
}

pub fn drawn_texts(app: &mut App, kind: Drawn, widget: Entity) -> Vec<String> {
    match kind {
        Drawn::List => item_views(app, widget)
            .into_iter()
            .map(|view| {
                let item = app.world().get::<ItemView>(view).unwrap().item();
                item_label(app, item)
            })
            .collect(),
        Drawn::VirtualList => {
            let mut rows = app.world_mut().query::<&VirtualListRow>();
            let shown: Vec<Entity> = rows
                .iter(app.world())
                .filter_map(|row| row.shown.map(|shown| shown.item))
                .collect();
            let mut texts: Vec<String> = shown.into_iter().map(|i| item_label(app, i)).collect();
            texts.sort();
            texts
        }
        Drawn::Segments => segment_texts(app, widget),
        Drawn::Tabs => tabs_of(app, widget)
            .into_iter()
            .map(|tab| {
                let item = app.world().get::<TabBarTab>(tab).unwrap().item();
                item_label(app, item)
            })
            .collect(),
    }
}

pub fn settle_frames(app: &mut App) {
    for _ in 0..4 {
        app.update();
    }
}

pub fn typed_source<T: Send + Sync + 'static>(
    app: &mut App,
    items: impl IntoIterator<Item = T>,
) -> Entity {
    let source = app.world_mut().spawn_empty().id();
    for data in items {
        app.world_mut().spawn((Item { data }, ItemOf(source)));
    }
    app.update();
    source
}

pub fn replaces_a_source_by_an_empty_one<T: Send + Sync + 'static>(
    name: &str,
    spawn: impl FnOnce(&mut App, Entity) -> Entity,
    items: [T; 5],
    shown: impl Fn(&App, Entity) -> usize,
) {
    let mut app = headless_app();
    let [a1, a2, a_later, b_first, b_again] = items;
    let a = typed_source(&mut app, [a1, a2]);
    let b = app.world_mut().spawn_empty().id();
    let widget = spawn(&mut app, a);
    let built = shown(&app, widget);
    assert!(built > 0, "{name}: built over a");

    app.world_mut().entity_mut(widget).insert(ItemsRef(b));
    settle_frames(&mut app);
    assert_eq!(shown(&app, widget), 0, "{name}: cleared by an empty source");

    app.world_mut().spawn((Item { data: a_later }, ItemOf(a)));
    settle_frames(&mut app);
    assert_eq!(
        shown(&app, widget),
        0,
        "{name}: the old source is not watched"
    );

    app.world_mut().spawn((Item { data: b_first }, ItemOf(b)));
    settle_frames(&mut app);
    assert!(shown(&app, widget) > 0, "{name}: first item of b appears");

    let only = app
        .world()
        .get::<ItemValues>(b)
        .unwrap()
        .iter()
        .next()
        .unwrap();
    app.world_mut().entity_mut(only).despawn();
    settle_frames(&mut app);
    assert!(app.world().get::<ItemValues>(b).is_none());
    assert_eq!(
        shown(&app, widget),
        0,
        "{name}: cleared by the last removal"
    );

    app.world_mut().spawn((Item { data: b_again }, ItemOf(b)));
    settle_frames(&mut app);
    assert!(shown(&app, widget) > 0, "{name}: b refilled");

    app.world_mut().entity_mut(widget).insert(ItemsRef(a));
    settle_frames(&mut app);
    assert!(shown(&app, widget) >= built, "{name}: back to a");
}

pub fn five<T>(make: impl Fn(&str) -> T) -> [T; 5] {
    ["p", "q", "r", "s", "t"].map(make)
}

#[derive(Resource, Default)]
pub struct NodeWrites(pub Vec<Entity>);

pub fn record_node_writes(changed: Query<Entity, Changed<Node>>, mut writes: ResMut<NodeWrites>) {
    writes.0.extend(&changed);
}

/// The entities whose `Node` is written while `run` runs; `record_node_writes` must be added.
pub fn node_writes(app: &mut App, run: impl FnOnce(&mut App)) -> Vec<Entity> {
    app.world_mut()
        .get_resource_mut::<NodeWrites>()
        .unwrap()
        .0
        .clear();
    run(app);
    std::mem::take(&mut app.world_mut().get_resource_mut::<NodeWrites>().unwrap().0)
}

pub fn despawns_the_source_of_a_widget<T: Send + Sync + 'static>(
    name: &str,
    spawn: impl FnOnce(&mut App, Entity) -> Entity,
    items: [T; 3],
    shown: impl Fn(&App, Entity) -> usize,
) {
    let mut app = headless_app();
    let [a1, a2, b1] = items;
    let a = typed_source(&mut app, [a1, a2]);
    let selection = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items_ref(a))
        .id();
    let widget = spawn(&mut app, selection);
    assert!(shown(&app, widget) > 0, "{name}: built over a");

    app.world_mut().entity_mut(a).despawn();
    settle_frames(&mut app);
    assert!(app.world().get_entity(selection).is_err());
    assert_eq!(shown(&app, widget), 0, "{name}: cleared by the despawn");

    let b = typed_source(&mut app, [b1]);
    let other = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items_ref(b))
        .id();
    app.world_mut()
        .entity_mut(widget)
        .insert(Selection::reference(other));
    settle_frames(&mut app);
    assert!(shown(&app, widget) > 0, "{name}: back over b");
}

pub fn points_a_live_selection_at_items_that_are_gone<T: Send + Sync + 'static>(
    name: &str,
    spawn: impl FnOnce(&mut App, Entity) -> Entity,
    items: [T; 4],
    shown: impl Fn(&App, Entity) -> usize,
) {
    let mut app = headless_app();
    let [a1, a2, b1, c1] = items;
    let a = typed_source(&mut app, [a1, a2]);
    let selection = app
        .world_mut()
        .spawn(Selection::builder().one().build_with_items_ref(a))
        .id();
    let widget = spawn(&mut app, selection);
    assert!(shown(&app, widget) > 0, "{name}: built over a");

    let gone = typed_source(&mut app, [b1]);
    app.world_mut().entity_mut(gone).despawn();
    app.world_mut().entity_mut(selection).insert(ItemsRef(gone));
    settle_frames(&mut app);
    assert_eq!(
        shown(&app, widget),
        0,
        "{name}: cleared by items that are gone"
    );

    let c = typed_source(&mut app, [c1]);
    app.world_mut().entity_mut(selection).insert(ItemsRef(c));
    settle_frames(&mut app);
    assert!(shown(&app, widget) > 0, "{name}: recovered over c");
}

pub fn shown_items(app: &App, list: Entity) -> Vec<Entity> {
    item_views(app, list)
        .into_iter()
        .map(|view| app.world().get::<ItemView>(view).unwrap().item())
        .collect()
}

/// Inserts an item at the front, then moves the last one there, and checks the views of `widget`.
pub fn assert_views_follow_item_order(app: &mut App, widget: Entity, new_item: Entity) {
    let before = item_views(app, widget);
    let items = shown_items(app, widget);
    let leading = app.world_mut().spawn(Node::default()).id();
    let trailing = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .entity_mut(widget)
        .insert_children(0, &[leading])
        .add_child(trailing);

    app.world_mut()
        .entity_mut(widget)
        .insert_related::<ItemOf>(0, &[new_item]);
    app.update();
    app.update();
    assert_eq!(
        shown_items(app, widget),
        [new_item, items[0], items[1], items[2]]
    );
    let inserted = item_views(app, widget);
    assert_eq!(inserted[1..], before[..]);

    app.world_mut()
        .entity_mut(widget)
        .insert_related::<ItemOf>(0, &[items[2]]);
    app.update();
    app.update();
    assert_eq!(
        shown_items(app, widget),
        [items[2], new_item, items[0], items[1]]
    );
    let children = app.world().get::<Children>(widget).unwrap();
    assert_eq!(children.first(), Some(&leading));
    assert_eq!(children.last(), Some(&trailing));
}

/// Changes a label without change detection: only a system that visits an unchanged node undoes it.
pub fn mislabel(app: &mut App, entity: Entity) {
    app.world_mut()
        .get_mut::<AccessibilityNode>(entity)
        .unwrap()
        .bypass_change_detection()
        .set_label("stale");
}

pub fn label_of(app: &App, entity: Entity) -> Option<&str> {
    accessibility_node_of(app, entity).label()
}

/// Sends `action` of `pointer` over `target` through picking; needs [`wheel_app`].
pub fn real_input(
    app: &mut App,
    pointer: PointerId,
    target: Entity,
    at: Vec2,
    action: PointerAction,
) {
    move_hover(app, pointer, &[target]);
    pointer_action(app, pointer, at, action);
}

/// A tap of `pointer` on `target`, over which the holder stays.
pub fn tap_beside(app: &mut App, target: Entity, pointer: PointerId) {
    for action in [
        PointerAction::Press(PointerButton::Primary),
        PointerAction::Release(PointerButton::Primary),
    ] {
        real_input(app, pointer, target, Vec2::ZERO, action);
    }
    move_hover(app, pointer, &[]);
    app.update();
}

/// Writes a press and a lift of `pointer`, which picking handles in one frame.
pub fn tap_in_one_frame(app: &mut App, pointer: PointerId) {
    for action in [
        PointerAction::Press(PointerButton::Primary),
        PointerAction::Release(PointerButton::Primary),
    ] {
        let input = PointerInput::new(pointer, pointer_location(), action);
        app.world_mut().write_message(input);
    }
    app.update();
}

/// Lays out `entity` by hand, centered on the origin: the headless app has no layout.
pub fn lay_out(app: &mut App, entity: Entity, size: Vec2, content: Vec2) {
    let mut computed = ComputedNode::DEFAULT;
    computed.size = size;
    computed.content_size = content;
    computed.inverse_scale_factor = 1.0;
    app.world_mut().entity_mut(entity).insert(computed);
}

/// Hides `panel` around the closed `combo` from code, both ways, with its popup open and checks
/// that the popup closes at once and stays closed, and that opening it while hidden does too.
pub fn check_that_hiding_a_panel_closes_the_combo(
    app: &mut App,
    panel: Entity,
    combo: Entity,
    button: Entity,
    popup: Entity,
) {
    let state = |app: &App| *app.world().get::<ComboState>(combo).unwrap();
    let visible = |app: &App| app.world().get::<InheritedVisibility>(popup).unwrap().get();
    let set_hidden = |app: &mut App, by_display: bool, hidden: bool| {
        let mut panel = app.world_mut().entity_mut(panel);
        if by_display {
            panel.get_mut::<Node>().unwrap().display =
                if hidden { Display::None } else { Display::Flex };
        } else {
            panel.insert(if hidden {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            });
        }
    };
    let elsewhere = app.world_mut().spawn_empty().id();
    // What the app does to the focus in the frame it hides the panel.
    let focus_changes = [None, Some(None), Some(Some(elsewhere))];
    for (by_display, focus_change) in [true, false]
        .into_iter()
        .flat_map(|by_display| focus_changes.map(|change| (by_display, change)))
    {
        click(app, button);
        settle_frames(app);
        assert_eq!(state(app), ComboState::Open);
        assert!(visible(app), "the open popup shows");

        set_hidden(app, by_display, true);
        if let Some(to) = focus_change {
            let mut focus = app.world_mut().get_resource_mut::<InputFocus>().unwrap();
            match to {
                Some(to) => focus.set(to, FocusCause::Navigated),
                None => focus.clear(),
            }
        }
        app.update();
        assert_eq!(state(app), ComboState::Closed);
        assert!(!visible(app), "the popup hides in the same frame");
        settle_frames(app);
        let focus = app
            .world()
            .get_resource::<InputFocus>()
            .and_then(InputFocus::get);
        assert_eq!(
            focus,
            focus_change.flatten(),
            "the hidden button does not get the focus"
        );

        set_hidden(app, by_display, false);
        settle_frames(app);
        assert_eq!(state(app), ComboState::Closed);
        assert!(!visible(app), "the popup does not come back");
    }

    // A popup that is still being placed stays hidden.
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    app.world_mut()
        .entity_mut(panel)
        .get_mut::<Node>()
        .unwrap()
        .display = Display::None;
    app.update();
    assert_eq!(state(app), ComboState::Closed);
    assert!(!visible(app), "the popup never shows");
    settle_frames(app);
    assert!(!visible(app), "the popup never shows");

    // Nor does one that is opened on a combo already hidden.
    set_hidden(app, true, false);
    for by_display in [true, false] {
        set_hidden(app, by_display, true);
        settle_frames(app);
        app.world_mut().entity_mut(combo).insert(ComboState::Open);
        app.update();
        assert_eq!(state(app), ComboState::Closed, "{by_display}");
        assert!(!visible(app), "the popup never shows");
        settle_frames(app);
        assert!(!visible(app), "the popup never shows");
        let focus = app
            .world()
            .get_resource::<InputFocus>()
            .and_then(InputFocus::get);
        assert_eq!(focus, None, "the popup does not keep the focus");
        set_hidden(app, by_display, false);
        settle_frames(app);
        assert_eq!(state(app), ComboState::Closed);
    }
}

/// Names, renames and unnames `combo`, whose button is `button` and had no name.
pub fn check_naming_a_combo(app: &mut App, combo: Entity, button: Entity) {
    let value = accessibility_node_of(app, button)
        .value()
        .map(str::to_string);
    assert_eq!(label_of(app, button), None);
    for name in ["Speed", "Volume"] {
        app.world_mut()
            .entity_mut(combo)
            .insert(AccessibleLabel::new(name));
        app.update();
        assert_eq!(label_of(app, button), Some(name));
        assert_eq!(accessibility_node_of(app, button).value(), value.as_deref());
        assert!(
            app.world().get::<AccessibilityNode>(combo).is_none(),
            "the name would be read twice"
        );
    }

    settle_frames(app);
    mislabel(app, button);
    app.update();
    assert_eq!(label_of(app, button), Some("stale"), "idle visit");

    reset_accessibility_node(app, button);
    app.update();
    assert_eq!(label_of(app, button), Some("Volume"));

    app.world_mut()
        .entity_mut(combo)
        .remove::<AccessibleLabel>();
    app.update();
    assert_eq!(label_of(app, button), None);
}

/// One frame of a real finger over the nodes in `under`, front to back.
pub fn finger(app: &mut App, under: &[Entity], at: Vec2, action: PointerAction) {
    numbered_finger(app, 1, under, at, action);
}

pub fn numbered_finger(app: &mut App, id: u64, under: &[Entity], at: Vec2, action: PointerAction) {
    let pointer = PointerId::Touch(id);
    move_hover(app, pointer, under);
    pointer_action(app, pointer, at, action);
}

/// The `TouchInput` of finger `id` and, from its start, the pointer picking would spawn for it;
/// picking despawns that pointer itself after the lift or cancel.
pub fn touch(app: &mut App, id: u64, at: Vec2, phase: TouchPhase) {
    let world = app.world_mut();
    let pointer = PointerId::Touch(id);
    let mut pointers = world.query::<&PointerId>();
    if phase == TouchPhase::Started && pointers.iter(world).all(|&other| other != pointer) {
        world.spawn((pointer, PointerLocation::new(pointer_location())));
    }
    world.write_message(TouchInput {
        phase,
        position: at,
        window: Entity::PLACEHOLDER,
        force: None,
        id,
    });
}

/// One frame of `action` from `pointer` over whatever [`hover`] holds; a finger brings its touch.
pub fn pointer_action(app: &mut App, pointer: PointerId, at: Vec2, action: PointerAction) {
    if let PointerId::Touch(id) = pointer {
        let phase = match action {
            PointerAction::Press(_) => TouchPhase::Started,
            PointerAction::Release(_) => TouchPhase::Ended,
            PointerAction::Cancel => TouchPhase::Canceled,
            _ => TouchPhase::Moved,
        };
        touch(app, id, at, phase);
    }
    let mut location = pointer_location();
    location.position = at;
    app.world_mut()
        .write_message(PointerInput::new(pointer, location, action));
    app.update();
}

/// Slides `pointer` onto `target`; a finger lands beside it first.
pub fn slide_on(app: &mut App, pointer: PointerId, target: Entity) {
    if matches!(pointer, PointerId::Touch(_)) {
        let press = PointerAction::Press(PointerButton::Primary);
        move_hover(app, pointer, &[]);
        pointer_action(app, pointer, Vec2::ZERO, press);
    }
    let still = PointerAction::Move { delta: Vec2::ZERO };
    real_input(app, pointer, target, Vec2::ZERO, still);
}

/// Slides `pointer` off what it is on; a finger then lifts.
pub fn slide_off(app: &mut App, pointer: PointerId) {
    let still = PointerAction::Move { delta: Vec2::ZERO };
    move_hover(app, pointer, &[]);
    pointer_action(app, pointer, Vec2::ZERO, still);
    if matches!(pointer, PointerId::Touch(_)) {
        let release = PointerAction::Release(PointerButton::Primary);
        pointer_action(app, pointer, Vec2::ZERO, release);
    }
}

pub fn slide_over(app: &mut App, pointer: PointerId, target: Entity) {
    slide_on(app, pointer, target);
    slide_off(app, pointer);
}

pub fn finger_down(app: &mut App, under: &[Entity], at: Vec2) {
    let press = PointerAction::Press(PointerButton::Primary);
    finger(app, under, at, press);
}

pub fn finger_moves(app: &mut App, under: &[Entity], from: Vec2, to: Vec2) {
    let action = PointerAction::Move { delta: to - from };
    finger(app, under, to, action);
}

pub fn finger_up(app: &mut App, under: &[Entity], at: Vec2) {
    let release = PointerAction::Release(PointerButton::Primary);
    finger(app, under, at, release);
}

/// [`wheel_app`] where a frame lasts a tenth of a second, so seven held frames are a long press.
pub fn long_press_app() -> App {
    let mut app = wheel_app();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(100),
    ));
    app
}

pub fn hold_still(app: &mut App) {
    for _ in 0..7 {
        app.update();
    }
}

/// A slider at 0 of 10, 200 px wide and centered on the origin, that applies its own changes.
pub fn touch_slider(app: &mut App, extra: impl Bundle) -> (Entity, Entity) {
    let slider = app
        .world_mut()
        .spawn((Slider::new(0.0, 0.0, 10.0).unwrap(), extra))
        .observe(bevy::ui_widgets::slider_self_update)
        .id();
    app.update();
    let thumb = app.world().get::<SliderRefs>(slider).unwrap().thumb();
    lay_out(app, slider, Vec2::new(200.0, 20.0), Vec2::ZERO);
    (slider, thumb)
}

pub fn value_of_slider(app: &App, slider: Entity) -> f32 {
    app.world().get::<SliderValue>(slider).unwrap().0
}

pub fn is_dragged(app: &App, slider: Entity) -> bool {
    app.world().get::<SliderDragState>(slider).unwrap().dragging
}

pub fn thumb_of(app: &App, bar: Entity) -> Entity {
    let world = app.world();
    world
        .get::<Children>(bar)
        .unwrap()
        .iter()
        .find(|child| world.get::<ScrollbarThumb>(*child).is_some())
        .unwrap()
}

/// The vertical bar of an area in an area of its own, its thumb, its contents at 100 of 300 and the area.
pub fn bar_behind(app: &mut App) -> (Entity, Entity, Entity, Entity) {
    let root = app.world_mut().spawn(Node::default()).id();
    let owner = app
        .world_mut()
        .spawn((
            Node::default(),
            ScrollArea::bundle(|_: &mut ChildSpawner| {}, true, false),
            ChildOf(root),
        ))
        .id();
    app.update();
    let (bar, contents) = app
        .world_mut()
        .query::<(Entity, &Scrollbar, &ChildOf)>()
        .iter(app.world())
        .find(|(_, _, parent)| parent.parent() == owner)
        .map(|(entity, bar, _)| (entity, bar.target))
        .unwrap();
    let thumb = thumb_of(app, bar);
    lay_out(app, bar, Vec2::new(10.0, 100.0), Vec2::ZERO);
    lay_out(
        app,
        contents,
        Vec2::new(100.0, 100.0),
        Vec2::new(100.0, 400.0),
    );
    app.world_mut()
        .get_mut::<ScrollPosition>(contents)
        .unwrap()
        .y = 100.0;
    (bar, thumb, contents, owner)
}

pub fn scroll_of(app: &App, area: Entity) -> Vec2 {
    app.world().get::<ScrollPosition>(area).unwrap().0
}
