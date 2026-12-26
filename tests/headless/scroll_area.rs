//! `scroll_area` tests.

use crate::helpers::{
    background, bar_behind, finger_down, finger_moves, finger_up, give_width, headless_app, hold,
    hold_still, hover, is_dragged, is_hovered, item_views, lay_out, move_hover, numbered_finger,
    pointer_action, pointer_location, press, press_key_on, press_with, real_input, release_with,
    scroll_of, selected_items, settle_frames, slide_off, slide_on, slide_over, tabs_of, thumb_of,
    tick, touch_slider, value_of_slider, views_of_list, wheel_app,
};
use bevy::MinimalPlugins;
use bevy::asset::AssetPlugin;
use bevy::camera::ClearColor;
use bevy::ecs::event::PropagateEntityTrigger;
use bevy::input::InputPlugin;
use bevy::input::mouse::MouseScrollPixelsPerLine;
use bevy::input::touch::TouchPhase;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::DefaultPickingPlugins;
use bevy::picking::backend::HitData;
use bevy::picking::events::{
    Pointer, PointerClick, PointerDrag, PointerEnter, PointerLeave, PointerOut, PointerOver,
    PointerPress, PointerRelease,
};
use bevy::picking::hover::{Hovered, PointerCaptureMap};
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::sprite::BorderRect;
use bevy::ui::{ComputedNode, FixedNode, InteractionDisabled, Pressed, UiGlobalTransform};
use bevy::ui_widgets::{
    Activate, ControlOrientation, ScrollIntoView, Scrollbar, ScrollbarDragState, ScrollbarThumb,
    SliderDragState, SliderValue, ValueChange,
};
use bevy::window::{PrimaryWindow, Window, WindowPlugin};
use bevy_pluim::UiRoot;
use bevy_pluim::WidgetsPlugin;
use bevy_pluim::combo::{Combo, ComboRefs, ComboState};
use bevy_pluim::icon_button::{IconButton, IconButtonSize};
use bevy_pluim::list::List;
use bevy_pluim::numeric_stepper::{NumericStepper, Value, ValueChange as NumberChange};
use bevy_pluim::push_button::PushButton;
use bevy_pluim::scroll_area::{ClearOfCorners, ScrollArea, ScrollBar, ScrollContents};
use bevy_pluim::select::{Item, Selection};
use bevy_pluim::slider::{Slider, SliderRefs};
use bevy_pluim::tab_bar::TabBar;
use bevy_pluim::theme::{Theme, ThemeMode};
use bevy_pluim::tooltip::{Tooltip, TooltipPopup};
use bevy_pluim::virtual_list::{RowHeight, VirtualList, VirtualListRow};

#[test]
fn a_scroll_area_scene_has_its_contents_as_a_scene_and_both_scroll_bars() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(WindowPlugin {
        primary_window: None,
        ..default()
    });
    app.add_plugins(InputPlugin);
    app.add_plugins(DefaultPickingPlugins);
    app.add_plugins((AssetPlugin::default(), bevy::scene::ScenePlugin));
    app.init_resource::<ClearColor>();
    app.add_plugins(WidgetsPlugin);
    app.finish();
    app.cleanup();
    app.world_mut().spawn(Camera2d);
    app.world_mut()
        .spawn_scene(bsn! {
            Node
            Children [
                @ScrollArea::scene(
                    || {
                        bsn_list! {
                            Node
                            --
                            Node
                            --
                            Node
                        }
                    },
                    true,
                    true,
                )
            ]
        })
        .unwrap();
    for _ in 0..4 {
        app.update();
    }
    let world = app.world_mut();
    let (area, node) = world
        .query_filtered::<(Entity, &Node), With<ScrollArea>>()
        .single(world)
        .unwrap();
    assert_eq!(node.display, Display::Grid);
    assert!(world.get::<ChildOf>(area).is_some());
    let contents = world
        .query_filtered::<&Children, With<ScrollContents>>()
        .single(world)
        .unwrap();
    assert_eq!(contents.len(), 3);
    assert_eq!(world.query::<&ScrollBar>().iter(world).count(), 2);
    assert_eq!(ui_root_count_world(world), 1);
}

fn scene_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(WindowPlugin {
        primary_window: None,
        ..default()
    });
    app.add_plugins(InputPlugin);
    app.add_plugins(DefaultPickingPlugins);
    app.add_plugins((AssetPlugin::default(), bevy::scene::ScenePlugin));
    app.init_resource::<ClearColor>();
    app.init_resource::<Assets<Image>>();
    app.add_plugins(WidgetsPlugin);
    app.finish();
    app.cleanup();
    app.world_mut().spawn(Camera2d);
    app
}

fn scroll_areas_of(world: &mut World) -> Vec<(Entity, Vec<Entity>, Vec<Entity>)> {
    let areas: Vec<Entity> = world
        .query_filtered::<Entity, With<ScrollArea>>()
        .iter(world)
        .collect();
    areas
        .into_iter()
        .map(|area| {
            let contents = world
                .query_filtered::<(Entity, &ChildOf), With<ScrollContents>>()
                .iter(world)
                .find(|(_, parent)| parent.parent() == area)
                .map(|(entity, _)| entity)
                .unwrap();
            let children = world
                .get::<Children>(contents)
                .map_or_default(|children| children.iter().collect());
            let targets = world
                .query::<(&ChildOf, &Scrollbar)>()
                .iter(world)
                .filter(|(parent, _)| parent.parent() == area)
                .map(|(_, bar)| bar.target)
                .collect();
            (contents, children, targets)
        })
        .collect()
}

fn assert_two_distinct_areas(world: &mut World, children: usize) {
    let areas = scroll_areas_of(world);
    assert_eq!(areas.len(), 2);
    let (first, second) = (&areas[0], &areas[1]);
    assert_ne!(first.0, second.0);
    for (contents, kids, targets) in &areas {
        assert_eq!(kids.len(), children);
        assert_eq!(targets.len(), 2);
        assert!(targets.iter().all(|target| target == contents));
    }
    assert!(first.1.iter().all(|kid| !second.1.contains(kid)));
}

#[test]
fn a_scroll_area_scene_gives_every_build_its_own_fresh_contents() {
    let mut app = scene_app();
    let area = || {
        ScrollArea::scene(
            || {
                bsn_list! {
                    Node
                    --
                    Node
                    --
                    Node
                }
            },
            true,
            true,
        )
    };
    app.world_mut()
        .spawn_scene(bsn! { Node Children [ @area() -- @area() ] })
        .unwrap();
    for _ in 0..4 {
        app.update();
    }
    assert_two_distinct_areas(app.world_mut(), 3);
}

#[test]
fn a_cached_scroll_area_scene_builds_fresh_contents_each_time_it_is_spawned() {
    let mut app = scene_app();
    let server = app.world().get_resource::<AssetServer>().unwrap().clone();
    let mut patch = bevy::scene::ScenePatch::load(
        &server,
        bsn! {
            Node
            Children [
                @ScrollArea::scene(
                    || bsn_list! { Node -- Node },
                    true,
                    true,
                )
            ]
        },
    );
    patch
        .resolve(
            &server,
            app.world()
                .get_resource::<Assets<bevy::scene::ScenePatch>>()
                .unwrap(),
        )
        .unwrap();
    patch.spawn(app.world_mut()).unwrap();
    patch.spawn(app.world_mut()).unwrap();
    for _ in 0..4 {
        app.update();
    }
    assert_two_distinct_areas(app.world_mut(), 2);
}

#[test]
fn a_scroll_area_factory_with_a_captured_handle_builds_asset_scenes_again_and_again() {
    let mut app = scene_app();
    let icon = app
        .world_mut()
        .get_resource_mut::<Assets<Image>>()
        .unwrap()
        .add(Image::default());
    let area = move || {
        let icon = icon.clone();
        ScrollArea::scene(
            move || {
                bsn_list! {
                    IconButton { icon: {icon.clone()}, name: "Close", size: IconButtonSize::Regular }
                }
            },
            true,
            true,
        )
    };
    app.world_mut()
        .spawn_scene(bsn! { Node Children [ @area() -- @area() ] })
        .unwrap();
    for _ in 0..6 {
        app.update();
    }
    let world = app.world_mut();
    assert_two_distinct_areas(world, 1);
    let names: Vec<String> = world
        .query::<&IconButton>()
        .iter(world)
        .map(|button| button.name.clone())
        .collect();
    assert_eq!(names, ["Close", "Close"]);
}

fn ui_root_count_world(world: &mut World) -> usize {
    world
        .query_filtered::<(), With<UiRoot>>()
        .iter(world)
        .count()
}

fn two_axis_scroll_area(app: &mut App) -> (Entity, Entity) {
    app.world_mut().spawn((
        Node::default(),
        ScrollArea::bundle(|_: &mut ChildSpawner| {}, true, true),
    ));
    app.update();
    app.update();
    let bar = |app: &mut App, orientation| {
        let world = app.world_mut();
        world
            .query_filtered::<(Entity, &Scrollbar), With<ScrollBar>>()
            .iter(world)
            .find(|(_, scrollbar)| scrollbar.orientation == orientation)
            .map(|(entity, _)| entity)
            .unwrap()
    };
    let vertical = bar(app, ControlOrientation::Vertical);
    (vertical, bar(app, ControlOrientation::Horizontal))
}

fn thumbs_of(app: &mut App, bar: Entity) -> usize {
    let world = app.world_mut();
    world
        .get::<Children>(bar)
        .map_or_default(|children| children.iter().collect::<Vec<_>>())
        .into_iter()
        .filter(|child| world.get::<ScrollbarThumb>(*child).is_some())
        .count()
}

fn cell(app: &App, bar: Entity) -> (GridPlacement, GridPlacement) {
    let node = app.world().get::<Node>(bar).unwrap();
    (node.grid_row, node.grid_column)
}

#[test]
fn scroll_bars_sit_in_the_grid_cell_of_their_headless_orientation_with_one_thumb_each() {
    let mut app = headless_app();
    let (vertical, horizontal) = two_axis_scroll_area(&mut app);
    assert_eq!(
        cell(&app, vertical),
        (GridPlacement::start(1), GridPlacement::start(2))
    );
    assert_eq!(
        cell(&app, horizontal),
        (GridPlacement::start(2), GridPlacement::start(1))
    );
    assert_eq!(thumbs_of(&mut app, vertical), 1);
    assert_eq!(thumbs_of(&mut app, horizontal), 1);
}

#[test]
fn reinserting_the_scroll_bar_marker_keeps_exactly_one_thumb() {
    let mut app = headless_app();
    let (vertical, _) = two_axis_scroll_area(&mut app);

    app.world_mut().entity_mut(vertical).insert(ScrollBar);
    app.update();
    app.update();
    assert_eq!(thumbs_of(&mut app, vertical), 1);

    app.world_mut()
        .entity_mut(vertical)
        .insert(ScrollBar)
        .insert(ScrollBar);
    app.update();
    app.update();
    assert_eq!(thumbs_of(&mut app, vertical), 1);
    assert_eq!(app.world().get::<Children>(vertical).unwrap().len(), 1);
}

#[test]
fn a_bar_without_a_thumb_gets_exactly_one_when_the_marker_is_inserted_twice_at_once() {
    let mut app = headless_app();
    let target = app.world_mut().spawn(Node::default()).id();
    let bar = app
        .world_mut()
        .spawn(Scrollbar::new(target, ControlOrientation::Horizontal, 0.0))
        .id();
    app.world_mut()
        .entity_mut(bar)
        .insert(ScrollBar)
        .insert(ScrollBar);
    app.update();
    app.update();
    assert_eq!(thumbs_of(&mut app, bar), 1);
    assert_eq!(
        cell(&app, bar),
        (GridPlacement::start(2), GridPlacement::start(1))
    );
}

#[test]
fn changing_the_headless_orientation_moves_and_resizes_the_bar_and_keeps_its_thumb() {
    let mut app = headless_app();
    let (vertical, _) = two_axis_scroll_area(&mut app);
    let thickness = app
        .world()
        .get_resource::<Theme>()
        .unwrap()
        .scroll_bar_width;
    assert_eq!(app.world().get::<Node>(vertical).unwrap().width, thickness);

    app.world_mut()
        .get_mut::<Scrollbar>(vertical)
        .unwrap()
        .orientation = ControlOrientation::Horizontal;
    app.update();
    app.update();

    let node = app.world().get::<Node>(vertical).unwrap();
    assert_eq!(node.height, thickness);
    assert_eq!(node.width, Val::Auto);
    assert_eq!(
        cell(&app, vertical),
        (GridPlacement::start(2), GridPlacement::start(1))
    );
    assert_eq!(thumbs_of(&mut app, vertical), 1);
}

#[test]
fn a_scroll_area_gives_its_bottom_margin_back_when_it_stops_being_clear_of_corners() {
    let mut app = headless_app();
    let radius = app.world().get_resource::<Theme>().unwrap().panel_radius;
    let area = app
        .world_mut()
        .spawn((
            Node::default(),
            ScrollArea::bundle(|_: &mut ChildSpawner| {}, true, false),
            ClearOfCorners,
        ))
        .id();
    app.update();
    app.update();
    let margin = |app: &App| app.world().get::<Node>(area).unwrap().margin.bottom;
    assert_eq!(margin(&app), radius);

    app.world_mut().entity_mut(area).remove::<ClearOfCorners>();
    assert_eq!(margin(&app), Val::ZERO);
    app.update();
    assert_eq!(margin(&app), Val::ZERO);
}

fn scrolling_contents(
    app: &mut App,
    parent: Option<Entity>,
    overflow: Overflow,
    scroll: Vec2,
    scale: f32,
) -> Entity {
    let mut area = app.world_mut().spawn((
        Node {
            overflow,
            ..default()
        },
        ScrollContents,
        ScrollPosition(scroll),
        ComputedNode {
            size: Vec2::splat(100.0 * scale),
            content_size: Vec2::splat(400.0 * scale),
            inverse_scale_factor: 1.0 / scale,
            ..default()
        },
        UiGlobalTransform::from_translation(Vec2::splat(50.0 * scale)),
    ));
    if let Some(parent) = parent {
        area.insert(ChildOf(parent));
    }
    area.id()
}

fn target_at(app: &mut App, parent: Option<Entity>, visible: Vec2, scale: f32) -> Entity {
    let mut target = app.world_mut().spawn((
        Node::default(),
        ComputedNode {
            size: Vec2::splat(20.0 * scale),
            inverse_scale_factor: 1.0 / scale,
            ..default()
        },
        UiGlobalTransform::from_translation((visible + Vec2::splat(10.0)) * scale),
    ));
    if let Some(parent) = parent {
        target.insert(ChildOf(parent));
    }
    target.id()
}

fn scroll_to(app: &mut App, entity: Entity) {
    app.world_mut().trigger(ScrollIntoView { entity });
    tick(app);
}

const SCROLL_BOTH: Overflow = Overflow::scroll();
const SCROLL_X: Overflow = Overflow {
    x: OverflowAxis::Scroll,
    y: OverflowAxis::Visible,
};

#[test]
fn a_horizontal_area_scrolls_a_target_sideways_and_leaves_the_vertical_axis_alone() {
    let mut app = headless_app();
    let area = scrolling_contents(&mut app, None, SCROLL_X, Vec2::ZERO, 1.0);
    let target = target_at(&mut app, Some(area), Vec2::new(150.0, 150.0), 1.0);
    scroll_to(&mut app, target);
    assert_eq!(scroll_of(&app, area), Vec2::new(73.0, 0.0));
}

#[test]
fn a_vertical_area_leaves_the_horizontal_axis_alone() {
    let mut app = headless_app();
    let area = scrolling_contents(&mut app, None, Overflow::scroll_y(), Vec2::ZERO, 1.0);
    let target = target_at(&mut app, Some(area), Vec2::new(150.0, 150.0), 1.0);
    scroll_to(&mut app, target);
    assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 73.0));
}

#[test]
fn a_two_way_area_scrolls_both_axes_to_show_a_target_with_its_ring() {
    let mut app = headless_app();
    let area = scrolling_contents(&mut app, None, SCROLL_BOTH, Vec2::ZERO, 1.0);
    let target = target_at(&mut app, Some(area), Vec2::new(150.0, 150.0), 1.0);
    scroll_to(&mut app, target);
    assert_eq!(scroll_of(&app, area), Vec2::new(73.0, 73.0));
}

#[test]
fn a_target_scrolled_in_from_before_the_start_clamps_to_zero_not_below() {
    let mut app = headless_app();
    let area = scrolling_contents(&mut app, None, SCROLL_BOTH, Vec2::splat(200.0), 1.0);
    let target = target_at(&mut app, Some(area), Vec2::splat(-199.0), 1.0);
    scroll_to(&mut app, target);
    assert_eq!(scroll_of(&app, area), Vec2::ZERO);
}

#[test]
fn a_target_before_the_view_scrolls_back_to_show_its_ring() {
    let mut app = headless_app();
    let area = scrolling_contents(&mut app, None, SCROLL_BOTH, Vec2::splat(200.0), 1.0);
    let target = target_at(&mut app, Some(area), Vec2::splat(-150.0), 1.0);
    scroll_to(&mut app, target);
    assert_eq!(scroll_of(&app, area), Vec2::splat(47.0));
}

#[test]
fn a_target_already_in_view_does_not_move_the_area() {
    let mut app = headless_app();
    let area = scrolling_contents(&mut app, None, SCROLL_BOTH, Vec2::splat(30.0), 1.0);
    let target = target_at(&mut app, Some(area), Vec2::splat(40.0), 1.0);
    scroll_to(&mut app, target);
    assert_eq!(scroll_of(&app, area), Vec2::splat(30.0));
}

#[test]
fn an_axis_on_which_a_target_spans_the_view_keeps_its_scroll_position() {
    // The view is 100 px square at scroll 100: a 300 px side spans it, a 20 px side does not.
    for (size, visible, expected) in [
        (Vec2::splat(300.0), Vec2::splat(-50.0), Vec2::splat(100.0)),
        (
            Vec2::new(300.0, 20.0),
            Vec2::new(-50.0, 150.0),
            Vec2::new(100.0, 173.0),
        ),
        (
            Vec2::new(20.0, 300.0),
            Vec2::new(150.0, -50.0),
            Vec2::new(173.0, 100.0),
        ),
    ] {
        let mut app = headless_app();
        let area = scrolling_contents(&mut app, None, SCROLL_BOTH, Vec2::splat(100.0), 1.0);
        let target = target_at(&mut app, Some(area), Vec2::ZERO, 1.0);
        app.world_mut().entity_mut(target).insert((
            ComputedNode {
                size,
                inverse_scale_factor: 1.0,
                ..default()
            },
            UiGlobalTransform::from_translation(visible + size / 2.0),
        ));
        scroll_to(&mut app, target);
        assert_eq!(scroll_of(&app, area), expected, "size {size}");
    }
}

#[test]
fn a_spanning_target_with_an_edge_less_than_a_pixel_inside_the_view_keeps_the_scroll_position() {
    // Three quarters of a physical pixel, at scroll 100 in a 100 px view.
    for scale in [0.8, 1.0, 2.0] {
        let inset = 0.75 / scale;
        for (start, end) in [(-200.0, 100.0 - inset), (inset, 300.0)] {
            let mut app = headless_app();
            let area = scrolling_contents(&mut app, None, SCROLL_BOTH, Vec2::splat(100.0), scale);
            let target = target_at(&mut app, Some(area), Vec2::ZERO, scale);
            // `scroll_to` inflates the rect by the 3 px ring.
            let (start, end) = (start + 3.0, end - 3.0);
            app.world_mut().entity_mut(target).insert((
                ComputedNode {
                    size: Vec2::splat((end - start) * scale),
                    inverse_scale_factor: 1.0 / scale,
                    ..default()
                },
                UiGlobalTransform::from_translation(Vec2::splat(f32::midpoint(start, end) * scale)),
            ));
            scroll_to(&mut app, target);
            assert_eq!(
                scroll_of(&app, area),
                Vec2::splat(100.0),
                "scale {scale}, {start}..{end}"
            );
        }
    }
}

#[test]
fn a_longer_target_partly_in_view_moves_to_its_nearest_edge_on_both_axes_and_stays_there() {
    // A 100 px view at scroll 100; `start..end` includes the 3 px ring.
    for (start, end, wanted) in [(-50.0, 150.0, 50.0), (150.0, 450.0, 150.0)] {
        let mut app = headless_app();
        let area = scrolling_contents(&mut app, None, SCROLL_BOTH, Vec2::splat(100.0), 1.0);
        let target = target_at(&mut app, Some(area), Vec2::ZERO, 1.0);
        let size = Vec2::splat(end - start - 6.0);
        let center = Vec2::splat(f32::midpoint(start, end) - 100.0);
        app.world_mut().entity_mut(target).insert((
            ComputedNode {
                size,
                inverse_scale_factor: 1.0,
                ..default()
            },
            UiGlobalTransform::from_translation(center),
        ));
        scroll_to(&mut app, target);
        assert_eq!(scroll_of(&app, area), Vec2::splat(wanted), "{start}..{end}");

        // Lay the target out where the new scroll position puts it.
        app.world_mut()
            .entity_mut(target)
            .insert(UiGlobalTransform::from_translation(
                center - Vec2::splat(wanted - 100.0),
            ));
        scroll_to(&mut app, target);
        assert_eq!(scroll_of(&app, area), Vec2::splat(wanted), "{start}..{end}");
    }
}

#[test]
fn a_horizontal_area_scrolls_the_same_logical_distance_at_scale_factor_two() {
    let mut app = headless_app();
    let area = scrolling_contents(&mut app, None, SCROLL_X, Vec2::ZERO, 2.0);
    let target = target_at(&mut app, Some(area), Vec2::new(150.0, 150.0), 2.0);
    scroll_to(&mut app, target);
    assert_eq!(scroll_of(&app, area), Vec2::new(73.0, 0.0));
    let back = target_at(&mut app, Some(area), Vec2::new(-72.0, 0.0), 2.0);
    scroll_to(&mut app, back);
    assert_eq!(scroll_of(&app, area), Vec2::ZERO);
}

#[test]
fn a_target_outside_any_scroll_area_is_left_alone_without_a_panic() {
    let mut app = headless_app();
    let loose = target_at(&mut app, None, Vec2::splat(500.0), 1.0);
    scroll_to(&mut app, loose);
    let parent = app
        .world_mut()
        .spawn((
            Node {
                overflow: SCROLL_BOTH,
                ..default()
            },
            ScrollPosition(Vec2::splat(7.0)),
        ))
        .id();
    let child = target_at(&mut app, Some(parent), Vec2::splat(500.0), 1.0);
    scroll_to(&mut app, child);
    assert_eq!(scroll_of(&app, parent), Vec2::splat(7.0));
}

/// An outer area with an inner one 100 px down and right of its view.
fn nested_scroll_contents(app: &mut App) -> (Entity, Entity) {
    let outer = scrolling_contents(app, None, SCROLL_BOTH, Vec2::ZERO, 1.0);
    let inner = scrolling_contents(app, Some(outer), SCROLL_BOTH, Vec2::ZERO, 1.0);
    app.world_mut()
        .entity_mut(inner)
        .insert(UiGlobalTransform::from_translation(Vec2::splat(250.0)));
    (outer, inner)
}

#[test]
fn every_scroll_area_around_a_target_scrolls_to_show_it() {
    let mut app = headless_app();
    let (outer, inner) = nested_scroll_contents(&mut app);
    let target = target_at(&mut app, Some(inner), Vec2::splat(350.0), 1.0);
    scroll_to(&mut app, target);
    assert_eq!(scroll_of(&app, inner), Vec2::splat(73.0));
    // The inner area moved the target to 277..297.
    assert_eq!(scroll_of(&app, outer), Vec2::splat(200.0));
}

#[test]
fn an_outer_area_scrolls_for_a_target_the_inner_one_already_shows() {
    let mut app = headless_app();
    let (outer, inner) = nested_scroll_contents(&mut app);
    let target = target_at(&mut app, Some(inner), Vec2::splat(250.0), 1.0);
    scroll_to(&mut app, target);
    assert_eq!(scroll_of(&app, inner), Vec2::ZERO);
    assert_eq!(scroll_of(&app, outer), Vec2::splat(173.0));
}

#[test]
fn an_outer_area_shows_only_what_the_inner_one_shows_of_a_large_target() {
    let mut app = headless_app();
    let (outer, inner) = nested_scroll_contents(&mut app);
    let target = target_at(&mut app, Some(inner), Vec2::splat(200.0), 1.0);
    app.world_mut().entity_mut(target).insert((
        ComputedNode {
            size: Vec2::splat(300.0),
            inverse_scale_factor: 1.0,
            ..default()
        },
        UiGlobalTransform::from_translation(Vec2::splat(350.0)),
    ));
    scroll_to(&mut app, target);
    assert_eq!(scroll_of(&app, inner), Vec2::ZERO);
    assert_eq!(scroll_of(&app, outer), Vec2::splat(200.0));
}

#[test]
fn a_scroll_into_view_stops_at_a_popup_that_scrolls() {
    let mut app = headless_app();
    let (outer, popup) = nested_scroll_contents(&mut app);
    app.world_mut().entity_mut(popup).insert(FixedNode);
    let target = target_at(&mut app, Some(popup), Vec2::splat(350.0), 1.0);
    scroll_to(&mut app, target);
    assert_eq!(scroll_of(&app, popup), Vec2::splat(73.0));
    assert_eq!(scroll_of(&app, outer), Vec2::ZERO);
}

#[test]
fn a_scroll_into_view_that_propagates_is_answered_once() {
    // `World::trigger` runs the observers of the first hop only, so it cannot tell whether the
    // observer stops the event. Trigger it with propagation switched on, so it climbs from
    // the target to its areas unless `scroll_into_view` stops it.
    let mut app = headless_app();
    let (outer, inner) = nested_scroll_contents(&mut app);
    let target = target_at(&mut app, Some(inner), Vec2::splat(350.0), 1.0);
    let mut trigger = PropagateEntityTrigger::<false, ScrollIntoView, &ChildOf>::default();
    trigger.propagate = true;
    app.world_mut()
        .trigger_with(ScrollIntoView { entity: target }, trigger);
    tick(&mut app);
    assert_eq!(scroll_of(&app, inner), Vec2::splat(73.0));
    assert_eq!(scroll_of(&app, outer), Vec2::splat(200.0));
}

#[test]
fn a_target_at_the_end_of_the_contents_stops_at_the_last_scroll_position_at_any_scale() {
    // The target ends at 400, the contents' end; with its ring it would want 303, but 300 is the
    // most the 400 px contents scroll in a 100 px view. Physical sizes double at scale 2.
    for scale in [1.0, 2.0] {
        let mut app = headless_app();
        let area = scrolling_contents(&mut app, None, SCROLL_BOTH, Vec2::ZERO, scale);
        let target = target_at(&mut app, Some(area), Vec2::splat(380.0), scale);
        scroll_to(&mut app, target);
        assert_eq!(scroll_of(&app, area), Vec2::splat(300.0), "scale {scale}");
    }
}

fn lay_out_scroll_contents(app: &mut App, size: Vec2, content_size: Vec2) {
    let contents = {
        let world = app.world_mut();
        world
            .query_filtered::<Entity, With<ScrollContents>>()
            .single(world)
            .unwrap()
    };
    app.world_mut().entity_mut(contents).insert(ComputedNode {
        size,
        content_size,
        inverse_scale_factor: 1.0,
        ..default()
    });
}

fn bar_visibility(app: &App, bar: Entity) -> Visibility {
    *app.world().get::<Visibility>(bar).unwrap()
}

#[test]
fn a_popup_bar_shows_for_rows_that_overflow_by_no_more_than_the_borders() {
    let mut app = headless_app();
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items([Item::new("a".to_string())]),
        ))
        .id();
    app.update();
    let list = app.world().get::<ComboRefs>(combo).unwrap().list();
    let bar = app
        .world()
        .get::<Children>(list)
        .unwrap()
        .iter()
        .find(|child| app.world().get::<ScrollBar>(*child).is_some())
        .unwrap();
    for (height, expected) in [(99.0, Visibility::Inherited), (98.0, Visibility::Hidden)] {
        app.world_mut().entity_mut(list).insert(ComputedNode {
            size: Vec2::splat(100.0),
            content_size: Vec2::new(98.0, height),
            border: BorderRect::all(1.0),
            inverse_scale_factor: 1.0,
            ..default()
        });
        app.update();
        assert_eq!(bar_visibility(&app, bar), expected, "{height}");
    }
}

#[test]
fn changing_the_headless_orientation_shows_or_hides_the_bar_by_its_new_axis() {
    let mut app = headless_app();
    let (vertical, horizontal) = two_axis_scroll_area(&mut app);
    lay_out_scroll_contents(&mut app, Vec2::new(100.0, 100.0), Vec2::new(100.0, 300.0));
    app.update();
    app.update();
    assert_eq!(bar_visibility(&app, vertical), Visibility::Inherited);
    assert_eq!(bar_visibility(&app, horizontal), Visibility::Hidden);

    app.world_mut()
        .get_mut::<Scrollbar>(vertical)
        .unwrap()
        .orientation = ControlOrientation::Horizontal;
    app.world_mut()
        .get_mut::<Scrollbar>(horizontal)
        .unwrap()
        .orientation = ControlOrientation::Vertical;
    app.update();
    app.update();

    assert_eq!(
        bar_visibility(&app, vertical),
        Visibility::Hidden,
        "now horizontal, and the contents fit across"
    );
    assert_eq!(
        bar_visibility(&app, horizontal),
        Visibility::Inherited,
        "now vertical, and the contents overflow down"
    );
}

#[derive(Component)]
struct AppBarChild;

#[test]
fn an_app_owned_child_of_a_scroll_bar_survives_theming_and_reinserting_the_marker() {
    let mut app = headless_app();
    let (vertical, _) = two_axis_scroll_area(&mut app);
    let node = Node {
        width: px(7),
        ..default()
    };
    let child = app
        .world_mut()
        .spawn((
            AppBarChild,
            node.clone(),
            BackgroundColor(Color::WHITE),
            ChildOf(vertical),
        ))
        .id();
    app.update();

    let unchanged = |app: &App| {
        let world = app.world();
        assert!(
            world
                .get::<Children>(vertical)
                .unwrap()
                .iter()
                .any(|c| c == child),
            "the child is still under the bar"
        );
        assert_eq!(world.get::<Node>(child).unwrap(), &node);
        assert_eq!(world.get::<BackgroundColor>(child).unwrap().0, Color::WHITE);
        assert!(
            world
                .get::<ChildOf>(child)
                .is_some_and(|c| c.parent() == vertical)
        );
    };

    let mode = app.world().get_resource::<Theme>().unwrap().mode();
    let other = if mode == ThemeMode::Light {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(other);
    app.update();
    app.update();
    unchanged(&app);
    assert_eq!(thumbs_of(&mut app, vertical), 1);

    app.world_mut().entity_mut(vertical).insert(ScrollBar);
    app.update();
    app.update();
    unchanged(&app);
    assert_eq!(thumbs_of(&mut app, vertical), 1);
    assert_eq!(app.world().get::<Children>(vertical).unwrap().len(), 2);
}

fn wheel(app: &mut App, unit: bevy::input::mouse::MouseScrollUnit, x: f32, y: f32) {
    app.world_mut()
        .write_message(bevy::input::mouse::MouseWheel {
            unit,
            x,
            y,
            window: Entity::PLACEHOLDER,
            phase: TouchPhase::Moved,
        });
}

#[test]
fn many_wheel_messages_in_one_frame_are_applied_and_clamped_one_after_another() {
    use bevy::input::mouse::MouseScrollUnit::Pixel;
    // The area scrolls 300 px at most. Down 250, down 250 (clamped to 300), up 100: 200. A sum
    // (400 down) would give 300, so the order and the clamp in between show.
    let mut app = wheel_app();
    let area = scrolling_contents(&mut app, None, Overflow::scroll_y(), Vec2::ZERO, 1.0);
    hover(&mut app, &[(PointerId::Mouse, area)]);
    wheel(&mut app, Pixel, 0.0, -250.0);
    wheel(&mut app, Pixel, 0.0, -250.0);
    wheel(&mut app, Pixel, 0.0, 100.0);
    app.update();
    assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 200.0));
}

#[test]
fn a_wheel_line_is_bevys_default_of_100_pixels_and_control_swaps_the_axes() {
    use bevy::input::mouse::MouseScrollUnit::Line;
    let mut app = wheel_app();
    let area = scrolling_contents(&mut app, None, SCROLL_BOTH, Vec2::ZERO, 1.0);
    hover(&mut app, &[(PointerId::Mouse, area)]);
    wheel(&mut app, Line, 0.0, -2.0);
    app.update();
    assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 200.0));
    app.world_mut()
        .get_resource_mut::<ButtonInput<KeyCode>>()
        .unwrap()
        .press(KeyCode::ControlLeft);
    wheel(&mut app, Line, 0.0, -1.0);
    app.update();
    assert_eq!(scroll_of(&app, area), Vec2::new(100.0, 200.0));
}

/// Where `wheels` take an area that rests at (100, 100) while `keys` are held.
fn scrolled_with(keys: &[KeyCode], overflow: Overflow, wheels: &[(f32, f32)]) -> Vec2 {
    use bevy::input::mouse::MouseScrollUnit::Pixel;
    let mut app = wheel_app();
    let area = scrolling_contents(&mut app, None, overflow, Vec2::ZERO, 1.0);
    app.world_mut().get_mut::<ScrollPosition>(area).unwrap().0 = Vec2::splat(100.0);
    hover(&mut app, &[(PointerId::Mouse, area)]);
    let mut input = app
        .world_mut()
        .get_resource_mut::<ButtonInput<KeyCode>>()
        .unwrap();
    for &key in keys {
        input.press(key);
    }
    for &(x, y) in wheels {
        wheel(&mut app, Pixel, x, y);
    }
    app.update();
    scroll_of(&app, area)
}

#[test]
fn shift_or_control_turns_a_wheel_step_sideways() {
    for key in [
        KeyCode::ShiftLeft,
        KeyCode::ShiftRight,
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
    ] {
        assert_eq!(
            scrolled_with(&[key], SCROLL_BOTH, &[(0.0, -30.0)]),
            Vec2::new(130.0, 100.0),
            "{key:?}"
        );
    }
}

#[test]
fn shift_leaves_a_wheel_event_with_a_horizontal_part_as_it_is() {
    let shift = [KeyCode::ShiftLeft];
    assert_eq!(
        scrolled_with(&shift, SCROLL_BOTH, &[(-30.0, 0.0)]),
        Vec2::new(130.0, 100.0)
    );
    assert_eq!(
        scrolled_with(&shift, SCROLL_BOTH, &[(-30.0, -10.0)]),
        Vec2::new(130.0, 110.0)
    );
}

#[test]
fn control_swaps_both_parts_of_a_wheel_event_with_or_without_shift() {
    for keys in [
        &[KeyCode::ControlLeft][..],
        &[KeyCode::ControlLeft, KeyCode::ShiftLeft],
    ] {
        assert_eq!(
            scrolled_with(keys, SCROLL_BOTH, &[(-30.0, -10.0)]),
            Vec2::new(110.0, 130.0),
            "{keys:?}"
        );
    }
}

#[test]
fn a_shift_wheel_step_does_nothing_in_an_area_that_scrolls_only_up_and_down() {
    assert_eq!(
        scrolled_with(&[KeyCode::ShiftLeft], Overflow::scroll_y(), &[(0.0, -30.0)]),
        Vec2::splat(100.0)
    );
}

#[test]
fn an_area_that_scrolls_only_sideways_takes_a_wheel_step_with_or_without_shift() {
    for keys in [&[][..], &[KeyCode::ShiftLeft]] {
        assert_eq!(
            scrolled_with(keys, SCROLL_X, &[(0.0, -30.0)]),
            Vec2::new(130.0, 100.0),
            "{keys:?}"
        );
    }
}

#[test]
fn an_area_that_scrolls_sideways_alone_takes_a_vertical_turn_for_a_horizontal_one() {
    use bevy::input::mouse::MouseScrollUnit::Pixel;
    let mut app = wheel_app();
    let area = scrolling_contents(&mut app, None, SCROLL_X, Vec2::ZERO, 1.0);
    hover(&mut app, &[(PointerId::Mouse, area)]);
    wheel(&mut app, Pixel, 0.0, -30.0);
    wheel(&mut app, Pixel, 0.0, -30.0);
    app.update();
    assert_eq!(scroll_of(&app, area), Vec2::new(60.0, 0.0));
}

#[test]
fn only_the_innermost_hovered_scroll_area_takes_the_wheel_also_at_its_limit() {
    use bevy::input::mouse::MouseScrollUnit::Pixel;
    let mut app = wheel_app();
    let outer = scrolling_contents(&mut app, None, SCROLL_BOTH, Vec2::ZERO, 1.0);
    let inner = scrolling_contents(&mut app, Some(outer), SCROLL_BOTH, Vec2::ZERO, 1.0);
    let leaf = target_at(&mut app, Some(inner), Vec2::ZERO, 1.0);
    hover(
        &mut app,
        &[
            (PointerId::Mouse, leaf),
            (PointerId::Mouse, inner),
            (PointerId::Mouse, outer),
        ],
    );
    wheel(&mut app, Pixel, 0.0, -200.0);
    wheel(&mut app, Pixel, 0.0, -200.0);
    app.update();
    assert_eq!(scroll_of(&app, inner), Vec2::new(0.0, 300.0));
    assert_eq!(scroll_of(&app, outer), Vec2::ZERO);
}

#[derive(Resource, Default)]
struct ScrollChanges(usize);

fn count_scroll_changes(
    changed: Query<(), Changed<ScrollPosition>>,
    mut count: ResMut<ScrollChanges>,
) {
    count.0 += changed.iter().count();
}

fn scroll_changes_in(app: &mut App, wheels: &[(f32, f32)]) -> usize {
    use bevy::input::mouse::MouseScrollUnit::Pixel;
    app.update();
    app.world_mut()
        .get_resource_mut::<ScrollChanges>()
        .unwrap()
        .0 = 0;
    for &(x, y) in wheels {
        wheel(app, Pixel, x, y);
    }
    app.update();
    app.world().get_resource::<ScrollChanges>().unwrap().0
}

#[test]
fn a_wheel_that_cannot_move_a_scroll_area_does_not_mark_its_position_changed() {
    let mut app = wheel_app();
    app.init_resource::<ScrollChanges>();
    app.add_systems(Last, count_scroll_changes);
    let area = scrolling_contents(&mut app, None, SCROLL_BOTH, Vec2::ZERO, 1.0);
    hover(&mut app, &[(PointerId::Mouse, area)]);
    assert_eq!(scroll_changes_in(&mut app, &[(30.0, 30.0)]), 0);
    assert_eq!(scroll_changes_in(&mut app, &[(0.0, 0.0)]), 0);
    assert_eq!(
        scroll_changes_in(&mut app, &[(0.0, -50.0), (0.0, -50.0)]),
        1
    );
    assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 100.0));
    assert_eq!(scroll_changes_in(&mut app, &[(0.0, -1000.0)]), 1);
    assert_eq!(scroll_changes_in(&mut app, &[(0.0, -1000.0)]), 0);
    assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 300.0));
}

#[test]
fn a_wheel_at_the_limit_leaves_an_open_combo_in_the_scroll_area_open() {
    let mut app = wheel_app();
    let area = scrolling_contents(&mut app, None, Overflow::scroll_y(), Vec2::ZERO, 1.0);
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["a", "b"].map(|s| Item::new(s.to_string()))),
            ChildOf(area),
        ))
        .id();
    app.update();
    app.update();
    hover(&mut app, &[(PointerId::Mouse, area)]);
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    app.update();
    app.update();
    wheel(
        &mut app,
        bevy::input::mouse::MouseScrollUnit::Pixel,
        0.0,
        40.0,
    );
    app.update();
    assert_eq!(
        app.world().get::<ComboState>(combo),
        Some(&ComboState::Open)
    );
    wheel(
        &mut app,
        bevy::input::mouse::MouseScrollUnit::Pixel,
        0.0,
        -40.0,
    );
    app.update();
    app.update();
    assert_eq!(
        app.world().get::<ComboState>(combo),
        Some(&ComboState::Closed)
    );
}

#[test]
fn a_fixed_node_stops_the_search_for_a_scroll_area_above_it() {
    use bevy::input::mouse::MouseScrollUnit::Pixel;
    let mut app = wheel_app();
    let area = scrolling_contents(&mut app, None, Overflow::scroll_y(), Vec2::ZERO, 1.0);
    let popup = app
        .world_mut()
        .spawn((Node::default(), FixedNode, ChildOf(area)))
        .id();
    let item = target_at(&mut app, Some(popup), Vec2::ZERO, 1.0);
    hover(&mut app, &[(PointerId::Mouse, item)]);
    wheel(&mut app, Pixel, 0.0, -50.0);
    app.update();
    assert_eq!(scroll_of(&app, area), Vec2::ZERO);
}

#[test]
fn an_area_two_pointers_are_on_scrolls_once_for_each_pointer_and_message() {
    use bevy::input::mouse::MouseScrollUnit::Pixel;
    let mut app = wheel_app();
    let area = scrolling_contents(&mut app, None, Overflow::scroll_y(), Vec2::ZERO, 1.0);
    hover(
        &mut app,
        &[(PointerId::Mouse, area), (PointerId::Touch(0), area)],
    );
    wheel(&mut app, Pixel, 0.0, -10.0);
    wheel(&mut app, Pixel, 0.0, -10.0);
    app.update();
    assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 40.0));
}

fn touch_gesture(app: &mut App, target: Entity, moves: &[Vec2]) {
    let pointer = || Pointer::new(PointerId::Touch(1), pointer_location());
    let hit = || HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
    app.world_mut().trigger(PointerPress {
        entity: target,
        pointer: pointer(),
        count: 1,
        button: PointerButton::Primary,
        hit: hit(),
    });
    app.update();
    let mut last = Vec2::ZERO;
    for &distance in moves {
        app.world_mut().trigger(PointerDrag {
            entity: target,
            pointer: pointer(),
            button: PointerButton::Primary,
            distance,
            delta: distance - last,
        });
        last = distance;
        app.update();
    }
    app.world_mut().trigger(PointerClick {
        entity: target,
        pointer: pointer(),
        count: 1,
        button: PointerButton::Primary,
        hit: hit(),
        duration: std::time::Duration::ZERO,
    });
    app.world_mut().trigger(PointerRelease {
        entity: target,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit(),
    });
    app.update();
}

#[test]
fn a_finger_that_pans_from_a_tab_and_lifts_on_it_selects_nothing() {
    let (mut app, area, _) = fling_app();
    let bar = app
        .world_mut()
        .spawn((
            TabBar,
            Selection::builder()
                .one()
                .build_with_items(["First", "Second"].map(|s| Item::new(s.to_string()))),
            ChildOf(area),
        ))
        .id();
    app.update();
    app.update();
    let [first, second] = [0, 1].map(|n| tabs_of(&app, bar)[n]);
    let before = selected_items(&app, bar);

    touch_gesture(&mut app, second, &[]);
    let tapped = selected_items(&app, bar);
    assert_ne!(tapped, before, "a tap selects");
    touch_gesture(&mut app, first, &[Vec2::new(0.0, -20.0)]);
    assert_eq!(selected_items(&app, bar), tapped, "a pan does not");
}

#[expect(clippy::cast_sign_loss, reason = "a settle time is not negative")]
fn fling_gesture(app: &mut App, target: Entity, moves: &[Vec2], frames_per_move: u32, settle: f32) {
    let frame = std::time::Duration::from_secs_f64(1.0 / 60.0 / f64::from(frames_per_move));
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(frame));
    let pointer = || Pointer::new(PointerId::Touch(1), pointer_location());
    let hit = || HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
    let wait = |app: &mut App| {
        for _ in 0..frames_per_move {
            app.update();
        }
    };
    app.world_mut().trigger(PointerPress {
        entity: target,
        pointer: pointer(),
        count: 1,
        button: PointerButton::Primary,
        hit: hit(),
    });
    wait(app);
    let mut last = Vec2::ZERO;
    for &distance in moves {
        app.world_mut().trigger(PointerDrag {
            entity: target,
            pointer: pointer(),
            button: PointerButton::Primary,
            distance,
            delta: distance - last,
        });
        last = distance;
        wait(app);
    }
    app.world_mut().trigger(PointerClick {
        entity: target,
        pointer: pointer(),
        count: 1,
        button: PointerButton::Primary,
        hit: hit(),
        duration: std::time::Duration::ZERO,
    });
    app.world_mut().trigger(PointerRelease {
        entity: target,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit(),
    });
    // The fling starts from the input of the lift.
    let release = PointerAction::Release(PointerButton::Primary);
    let lift = PointerInput::new(PointerId::Touch(1), pointer_location(), release);
    app.world_mut().write_message(lift);
    // No time passes until the lift is read, so the finger does not rest before it.
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::ZERO,
    ));
    app.update();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(frame));
    for _ in 0..(settle * 60.0 * frames_per_move as f32) as u32 {
        app.update();
    }
}

fn steady_moves(count: u16, step: Vec2) -> Vec<Vec2> {
    (1..=count).map(|n| step * f32::from(n)).collect()
}

fn fling_app() -> (App, Entity, Entity) {
    let mut app = wheel_app();
    // A manual clock before any update, so no wall-clock time leaks into `Time`.
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0),
    ));
    let area = scrolling_contents(&mut app, None, Overflow::scroll_y(), Vec2::ZERO, 1.0);
    let target = target_at(&mut app, Some(area), Vec2::ZERO, 1.0);
    app.update();
    app.update();
    (app, area, target)
}

/// One finger press that lands on all of `under`, in that order, then a 20 px drag up.
fn press_and_pan(app: &mut App, under: &[Entity]) {
    let under: Vec<_> = under
        .iter()
        .map(|&entity| (entity, Entity::PLACEHOLDER, 0.0))
        .collect();
    press_hits_and_pan(app, &under);
}

/// [`press_and_pan`] with the camera and depth of each node's hit.
fn press_hits_and_pan(app: &mut App, under: &[(Entity, Entity, f32)]) {
    let pointer = || Pointer::new(PointerId::Touch(1), pointer_location());
    for &(entity, camera, depth) in under {
        app.world_mut().trigger(PointerPress {
            entity,
            pointer: pointer(),
            count: 1,
            button: PointerButton::Primary,
            hit: HitData::new(camera, depth, None, None),
        });
    }
    app.update();
    let distance = Vec2::new(0.0, -20.0);
    for &(entity, ..) in under {
        app.world_mut().trigger(PointerDrag {
            entity,
            pointer: pointer(),
            button: PointerButton::Primary,
            distance,
            delta: distance,
        });
    }
    app.update();
}

#[test]
fn a_press_pans_the_same_area_whatever_order_it_reaches_the_nodes_under_the_finger() {
    for reversed in [false, true] {
        let (mut app, area, row) = fling_app();
        let beside = target_at(&mut app, None, Vec2::ZERO, 1.0);
        app.update();
        let mut under = [row, beside];
        if reversed {
            under.reverse();
        }
        press_and_pan(&mut app, &under);
        assert_eq!(
            scroll_of(&app, area),
            Vec2::new(0.0, 20.0),
            "reversed: {reversed}"
        );
    }
}

#[test]
fn a_press_pans_the_innermost_of_nested_areas_under_the_finger() {
    for reversed in [false, true] {
        let (mut app, outer, beside) = fling_app();
        let inner =
            scrolling_contents(&mut app, Some(outer), Overflow::scroll_y(), Vec2::ZERO, 1.0);
        let row = target_at(&mut app, Some(inner), Vec2::ZERO, 1.0);
        app.update();
        let mut under = [row, beside];
        if reversed {
            under.reverse();
        }
        press_and_pan(&mut app, &under);
        assert_eq!(
            scroll_of(&app, inner),
            Vec2::new(0.0, 20.0),
            "reversed: {reversed}"
        );
        assert_eq!(scroll_of(&app, outer), Vec2::ZERO, "reversed: {reversed}");
    }
}

/// A scroll area beside any other, and a node inside it.
fn unrelated_area(app: &mut App) -> (Entity, Entity) {
    let area = scrolling_contents(app, None, Overflow::scroll_y(), Vec2::ZERO, 1.0);
    let row = target_at(app, Some(area), Vec2::ZERO, 1.0);
    app.update();
    (area, row)
}

#[test]
fn a_press_pans_the_front_most_of_unrelated_areas_under_the_finger() {
    for reversed in [false, true] {
        let (mut app, behind, behind_row) = fling_app();
        let (front, front_row) = unrelated_area(&mut app);
        let mut under = [
            (front_row, Entity::PLACEHOLDER, 0.0),
            (behind_row, Entity::PLACEHOLDER, 0.000_01),
        ];
        if reversed {
            under.reverse();
        }
        press_hits_and_pan(&mut app, &under);
        assert_eq!(
            scroll_of(&app, front),
            Vec2::new(0.0, 20.0),
            "reversed: {reversed}"
        );
        assert_eq!(scroll_of(&app, behind), Vec2::ZERO, "reversed: {reversed}");
    }
}

#[test]
fn a_hit_on_a_higher_camera_is_in_front_whatever_its_depth() {
    for reversed in [false, true] {
        let (mut app, behind, behind_row) = fling_app();
        let (front, front_row) = unrelated_area(&mut app);
        let low = app.world_mut().spawn(Camera::default()).id();
        let high = app
            .world_mut()
            .spawn(Camera {
                order: 1,
                ..default()
            })
            .id();
        let mut under = [(front_row, high, 0.000_01), (behind_row, low, 0.0)];
        if reversed {
            under.reverse();
        }
        press_hits_and_pan(&mut app, &under);
        assert_eq!(
            scroll_of(&app, front),
            Vec2::new(0.0, 20.0),
            "reversed: {reversed}"
        );
        assert_eq!(scroll_of(&app, behind), Vec2::ZERO, "reversed: {reversed}");
    }
}

#[test]
fn nesting_and_depth_pick_the_same_area_in_every_order_of_three() {
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let (mut app, outer, outer_row) = fling_app();
        let inner =
            scrolling_contents(&mut app, Some(outer), Overflow::scroll_y(), Vec2::ZERO, 1.0);
        let inner_row = target_at(&mut app, Some(inner), Vec2::ZERO, 1.0);
        let (_, unrelated_row) = unrelated_area(&mut app);
        let hits = [
            (outer_row, Entity::PLACEHOLDER, 0.0),
            (unrelated_row, Entity::PLACEHOLDER, 0.000_01),
            (inner_row, Entity::PLACEHOLDER, 0.000_02),
        ];
        press_hits_and_pan(&mut app, &order.map(|i| hits[i]));
        assert_eq!(
            scroll_of(&app, inner),
            Vec2::new(0.0, 20.0),
            "order: {order:?}"
        );
    }
}

#[test]
fn a_press_on_a_scroll_bar_pans_nothing_and_the_next_press_starts_over() {
    for reversed in [false, true] {
        let (mut app, area, row) = fling_app();
        let bar = app.world_mut().spawn((ScrollBar, ChildOf(area))).id();
        app.update();
        let mut under = [row, bar];
        if reversed {
            under.reverse();
        }
        press_and_pan(&mut app, &under);
        assert_eq!(scroll_of(&app, area), Vec2::ZERO, "reversed: {reversed}");

        press_and_pan(&mut app, &[row]);
        assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 20.0));

        let beside = target_at(&mut app, None, Vec2::ZERO, 1.0);
        press_and_pan(&mut app, &[beside]);
        assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 20.0));
    }
}

#[test]
fn a_finger_on_a_slider_or_a_numeric_stepper_pans_no_scroll_area() {
    let (mut app, area, _) = fling_app();
    let slider = app
        .world_mut()
        .spawn((Slider::new(0.0, 0.0, 1.0).unwrap(), ChildOf(area)))
        .id();
    let stepper = app
        .world_mut()
        .spawn((
            NumericStepper::default(),
            Value::new_f32(0.0, 0.0, 1.0, 0.1).unwrap(),
            ChildOf(area),
        ))
        .id();
    app.update();

    for control in [slider, stepper] {
        press_and_pan(&mut app, &[control]);
        assert_eq!(scroll_of(&app, area), Vec2::ZERO);
    }
}

/// A slider and a node of it, outside every scroll area.
fn lone_slider(app: &mut App) -> Entity {
    let slider = app
        .world_mut()
        .spawn(Slider::new(0.0, 0.0, 1.0).unwrap())
        .id();
    app.update();
    slider
}

#[test]
fn a_slider_behind_the_front_most_scroll_area_does_not_veto_the_pan() {
    for reversed in [false, true] {
        let (mut app, area, row) = fling_app();
        let slider = lone_slider(&mut app);
        let mut under = [
            (row, Entity::PLACEHOLDER, 0.0),
            (slider, Entity::PLACEHOLDER, 0.000_01),
        ];
        if reversed {
            under.reverse();
        }
        press_hits_and_pan(&mut app, &under);
        assert_eq!(
            scroll_of(&app, area),
            Vec2::new(0.0, 20.0),
            "reversed: {reversed}"
        );
    }
}

#[test]
fn a_slider_in_front_of_the_scroll_area_under_the_finger_vetoes_the_pan() {
    for reversed in [false, true] {
        let (mut app, area, row) = fling_app();
        let slider = lone_slider(&mut app);
        let mut under = [
            (slider, Entity::PLACEHOLDER, 0.0),
            (row, Entity::PLACEHOLDER, 0.000_01),
        ];
        if reversed {
            under.reverse();
        }
        press_hits_and_pan(&mut app, &under);
        assert_eq!(scroll_of(&app, area), Vec2::ZERO, "reversed: {reversed}");
    }
}

#[test]
fn a_slider_inside_the_panned_area_vetoes_the_pan_even_behind_its_other_nodes() {
    for reversed in [false, true] {
        let (mut app, area, row) = fling_app();
        let slider = app
            .world_mut()
            .spawn((Slider::new(0.0, 0.0, 1.0).unwrap(), ChildOf(area)))
            .id();
        app.update();
        let mut under = [
            (row, Entity::PLACEHOLDER, 0.0),
            (slider, Entity::PLACEHOLDER, 0.000_01),
        ];
        if reversed {
            under.reverse();
        }
        press_hits_and_pan(&mut app, &under);
        assert_eq!(scroll_of(&app, area), Vec2::ZERO, "reversed: {reversed}");
    }
}

#[test]
fn a_fast_pan_flings_on_after_the_finger_lifts_and_stops_inside_the_area() {
    let (mut app, area, target) = fling_app();
    fling_gesture(
        &mut app,
        target,
        &steady_moves(5, Vec2::new(0.0, -5.0)),
        1,
        0.0,
    );
    let lifted = scroll_of(&app, area).y;
    assert!(lifted >= 25.0, "{lifted}");
    fling_gesture_settle(&mut app, 4.0);
    let rested = scroll_of(&app, area).y;
    assert!(rested > lifted + 100.0 && rested < 300.0, "{rested}");
    fling_gesture_settle(&mut app, 1.0);
    assert_eq!(scroll_of(&app, area).y, rested);
}

#[expect(clippy::cast_sign_loss, reason = "a settle time is not negative")]
fn fling_gesture_settle(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * 60.0) as u32 {
        app.update();
    }
}

#[test]
fn a_fling_into_the_end_of_the_area_stops_at_the_end_without_overshoot() {
    let (mut app, area, target) = fling_app();
    fling_gesture(
        &mut app,
        target,
        &steady_moves(4, Vec2::new(0.0, -20.0)),
        1,
        3.0,
    );
    assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 300.0));
}

#[test]
fn a_slow_pan_does_not_fling() {
    let (mut app, area, target) = fling_app();
    fling_gesture(
        &mut app,
        target,
        &steady_moves(12, Vec2::new(0.0, -1.0)),
        1,
        2.0,
    );
    assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 12.0));
}

#[test]
fn a_pan_that_rests_before_the_finger_lifts_does_not_fling() {
    let (mut app, area, target) = fling_app();
    let mut moves = steady_moves(5, Vec2::new(0.0, -10.0));
    moves.extend([Vec2::new(0.0, -50.0); 8]);
    fling_gesture(&mut app, target, &moves, 1, 2.0);
    assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 50.0));
}

/// Pans `area` from `row` and ends the finger over `end_over`, or over nothing, with `end`.
/// Returns how far the area scrolled on after that.
fn pan_and_end_over(
    app: &mut App,
    area: Entity,
    row: Entity,
    end_over: Option<Entity>,
    end: PointerAction,
) -> f32 {
    let finger = PointerId::Touch(8);
    let at = |y| Vec2::new(0.0, y);
    let press = PointerAction::Press(PointerButton::Primary);
    real_input(app, finger, row, at(0.0), press);
    for y in [-20.0, -40.0, -60.0, -80.0] {
        let delta = at(-20.0);
        let target = end_over.unwrap_or(row);
        real_input(app, finger, target, at(y), PointerAction::Move { delta });
    }
    let mut location = pointer_location();
    location.position = at(-80.0);
    hover(
        app,
        &end_over
            .map(|over| (finger, over))
            .into_iter()
            .collect::<Vec<_>>(),
    );
    // The lift goes to what the finger was over the frame before.
    app.update();
    pointer_action(app, finger, location.position, end);
    let lifted = scroll_of(app, area).y;
    settle_frames(app);
    scroll_of(app, area).y - lifted
}

#[test]
fn a_pan_flings_wherever_the_finger_lifts() {
    let release = PointerAction::Release(PointerButton::Primary);
    let mut distances = Vec::new();
    for (over_slider, held) in [(true, false), (true, true), (false, false)] {
        for end in [release, PointerAction::Cancel] {
            let case = format!("over slider: {over_slider}, held: {held}, {end:?}");
            let (mut app, area, row) = fling_app();
            let slider = app
                .world_mut()
                .spawn(Slider::new(0.0, 0.0, 1.0).unwrap())
                .id();
            app.update();
            lay_out(&mut app, slider, Vec2::new(200.0, 20.0), Vec2::ZERO);
            if held {
                let press = PointerAction::Press(PointerButton::Primary);
                real_input(&mut app, PointerId::Touch(7), slider, Vec2::ZERO, press);
                assert!(app.world().entity(slider).contains::<Pressed>(), "{case}");
            }
            let value = app.world().get::<SliderValue>(slider).unwrap().0;

            let flung = pan_and_end_over(&mut app, area, row, over_slider.then_some(slider), end);

            if matches!(end, PointerAction::Release(_)) {
                assert!(flung > 30.0, "{case}: {flung}");
                distances.push(flung);
            } else {
                assert!(flung.abs() < f32::EPSILON, "{case}: {flung}");
            }
            let after = app.world().get::<SliderValue>(slider).unwrap().0;
            assert_eq!(after.to_bits(), value.to_bits(), "{case}");
            assert_eq!(
                app.world().entity(slider).contains::<Pressed>(),
                held,
                "{case}"
            );
        }
    }
    assert!(
        distances
            .iter()
            .all(|&flung| (flung - distances[0]).abs() < 0.1),
        "{distances:?}"
    );
}

#[test]
fn a_fling_travels_as_far_in_frames_of_a_quarter_the_length() {
    let moves = steady_moves(6, Vec2::new(0.0, -6.0));
    let (mut app, area, target) = fling_app();
    fling_gesture(&mut app, target, &moves, 1, 4.0);
    let at_sixty = scroll_of(&app, area).y;
    let (mut app, area, target) = fling_app();
    fling_gesture(&mut app, target, &moves, 4, 4.0);
    let at_two_forty = scroll_of(&app, area).y;
    assert!(at_sixty > 100.0, "{at_sixty}");
    assert!(
        (at_sixty - at_two_forty).abs() < 1.0,
        "{at_sixty} against {at_two_forty}"
    );
}

#[test]
fn a_sideways_only_area_flings_on_a_vertical_pan() {
    let mut app = wheel_app();
    let area = scrolling_contents(&mut app, None, SCROLL_X, Vec2::ZERO, 1.0);
    let target = target_at(&mut app, Some(area), Vec2::ZERO, 1.0);
    app.update();
    fling_gesture(
        &mut app,
        target,
        &steady_moves(5, Vec2::new(0.0, -5.0)),
        1,
        4.0,
    );
    let scrolled = scroll_of(&app, area);
    assert!(scrolled.x > 100.0 && scrolled.y == 0.0, "{scrolled}");
}

/// A [`fling_app`] with a sideways-only row, 300 px to scroll, around a button in its area.
/// Returns the area, the row and the button, which counts its activations in
/// [`PanActivations`].
fn row_in_list() -> (App, Entity, Entity, Entity) {
    let (mut app, list, _) = fling_app();
    app.init_resource::<PanActivations>();
    let row = scrolling_contents(&mut app, Some(list), SCROLL_X, Vec2::ZERO, 1.0);
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("tap me"), ChildOf(row)))
        .observe(|_: On<Activate>, mut count: ResMut<PanActivations>| count.0 += 1)
        .id();
    app.update();
    app.update();
    (app, list, row, button)
}

/// A pan that rests before the lift, so nothing flings.
fn rested_pan(app: &mut App, target: Entity, distance: Vec2) {
    fling_gesture(app, target, &[distance; 9], 1, 0.0);
}

#[test]
fn a_vertical_drag_on_a_row_in_a_list_pans_and_flings_the_list_not_the_row() {
    let (mut app, list, row, button) = row_in_list();
    fling_gesture(
        &mut app,
        button,
        &steady_moves(5, Vec2::new(-3.0, -5.0)),
        1,
        0.0,
    );
    let lifted = scroll_of(&app, list).y;
    fling_gesture_settle(&mut app, 4.0);
    assert!(scroll_of(&app, list).y > lifted + 100.0, "{lifted}");
    assert_eq!(scroll_of(&app, row), Vec2::ZERO);
    assert_eq!(app.world().get_resource::<PanActivations>().unwrap().0, 0);
}

#[test]
fn a_row_locked_drag_that_turns_vertical_moves_and_flings_nothing_more() {
    let (mut app, list, row, button) = row_in_list();
    let mut moves = steady_moves(4, Vec2::new(-10.0, 0.0));
    moves.extend((1..=5_u8).map(|n| Vec2::new(-40.0, -30.0 * f32::from(n))));
    fling_gesture(&mut app, button, &moves, 1, 0.0);
    fling_gesture_settle(&mut app, 4.0);
    // The horizontal travel is over 100 ms old by the lift, but for the samples at its edge.
    let rested = scroll_of(&app, row);
    assert!(rested.x >= 40.0 && rested.x < 60.0, "{rested}");
    assert_eq!(rested.y, 0.0);
    assert_eq!(scroll_of(&app, list), Vec2::ZERO);
    assert_eq!(app.world().get_resource::<PanActivations>().unwrap().0, 0);
}

#[test]
fn a_diagonal_drag_on_a_row_in_a_list_is_the_rows() {
    let (mut app, list, row, button) = row_in_list();
    rested_pan(&mut app, button, Vec2::new(-20.0, -20.0));
    assert_eq!(scroll_of(&app, row), Vec2::new(20.0, 0.0));
    assert_eq!(scroll_of(&app, list), Vec2::ZERO);
}

#[test]
fn a_row_takes_a_vertical_drag_sideways_when_no_area_around_it_can_scroll() {
    for case in ["the list fits", "the row is a popup"] {
        let (mut app, list, row, button) = row_in_list();
        if case == "the list fits" {
            app.world_mut().entity_mut(list).insert(ComputedNode {
                size: Vec2::splat(100.0),
                content_size: Vec2::splat(100.0),
                inverse_scale_factor: 1.0,
                ..default()
            });
        } else {
            app.world_mut().entity_mut(row).insert(FixedNode);
        }
        rested_pan(&mut app, button, Vec2::new(0.0, -20.0));
        assert_eq!(scroll_of(&app, row), Vec2::new(20.0, 0.0), "{case}");
        assert_eq!(scroll_of(&app, list), Vec2::ZERO, "{case}");
    }
}

#[test]
fn a_vertical_drag_on_a_row_pans_the_nearest_area_around_it_that_can_scroll() {
    let (mut app, list, _, _) = row_in_list();
    let fitting = scrolling_contents(&mut app, Some(list), Overflow::scroll_y(), Vec2::ZERO, 1.0);
    let popup = scrolling_contents(&mut app, Some(fitting), Overflow::scroll(), Vec2::ZERO, 1.0);
    let row = scrolling_contents(&mut app, Some(popup), SCROLL_X, Vec2::ZERO, 1.0);
    app.world_mut().entity_mut(popup).insert(FixedNode);
    let target = target_at(&mut app, Some(row), Vec2::ZERO, 1.0);
    app.update();
    rested_pan(&mut app, target, Vec2::new(-5.0, -20.0));
    assert_eq!(scroll_of(&app, popup), Vec2::new(5.0, 20.0));
    for still in [row, fitting, list] {
        assert_eq!(scroll_of(&app, still), Vec2::ZERO);
    }
}

#[test]
fn a_finger_that_stops_a_fling_on_a_row_still_pans_the_list_vertically() {
    let (mut app, list, row, button) = row_in_list();
    fling_gesture(
        &mut app,
        button,
        &steady_moves(5, Vec2::new(0.0, -5.0)),
        1,
        0.2,
    );
    let running = scroll_of(&app, list).y;
    touch_gesture(&mut app, button, &[Vec2::new(0.0, -20.0)]);
    assert!(scroll_of(&app, list).y >= running + 20.0, "{running}");
    assert_eq!(scroll_of(&app, row), Vec2::ZERO);
}

#[test]
fn a_new_touch_stops_a_fling_and_taps_nothing() {
    let (mut app, area, _) = fling_app();
    app.init_resource::<PanActivations>();
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("tap me"), ChildOf(area)))
        .observe(|_: On<Activate>, mut count: ResMut<PanActivations>| count.0 += 1)
        .id();
    app.update();
    app.update();
    fling_gesture(
        &mut app,
        button,
        &steady_moves(5, Vec2::new(0.0, -5.0)),
        1,
        0.2,
    );
    let running = scroll_of(&app, area).y;
    assert!(running > 25.0 && running < 150.0, "{running}");
    touch_gesture(&mut app, button, &[]);
    let caught = scroll_of(&app, area).y;
    fling_gesture_settle(&mut app, 3.0);
    assert_eq!(scroll_of(&app, area).y, caught, "the fling stopped");
    assert_eq!(
        app.world().get_resource::<PanActivations>().unwrap().0,
        0,
        "no tap"
    );
    touch_gesture(&mut app, button, &[]);
    assert_eq!(app.world().get_resource::<PanActivations>().unwrap().0, 1);
}

#[test]
fn a_finger_catches_only_the_fling_of_the_area_its_press_resolves_to() {
    for reversed in [false, true] {
        for flinging_is_front in [false, true] {
            let case = format!("reversed: {reversed}, flinging is front: {flinging_is_front}");
            let (mut app, flinging, row) = fling_app();
            app.init_resource::<PanActivations>();
            let (other, _) = unrelated_area(&mut app);
            let [in_flinging, in_other] = [flinging, other].map(|area| {
                app.world_mut()
                    .spawn((PushButton::from_label("tap me"), ChildOf(area)))
                    .id()
            });
            app.update();
            app.update();
            fling_gesture(
                &mut app,
                row,
                &steady_moves(5, Vec2::new(0.0, -5.0)),
                1,
                0.2,
            );
            let (front, back) = if flinging_is_front {
                (in_flinging, in_other)
            } else {
                (in_other, in_flinging)
            };
            app.world_mut()
                .entity_mut(front)
                .observe(|_: On<Activate>, mut count: ResMut<PanActivations>| count.0 += 1);
            let mut under = [(front, 0.0), (back, 0.000_01)];
            if reversed {
                under.reverse();
            }
            let before = scroll_of(&app, flinging).y;
            tap_hits(&mut app, &under);
            let after = scroll_of(&app, flinging).y;
            fling_gesture_settle(&mut app, 0.5);
            let moved_on = scroll_of(&app, flinging).y > after;
            let taps = app.world().get_resource::<PanActivations>().unwrap().0;
            if flinging_is_front {
                assert_eq!(after, before, "{case}");
                assert!(!moved_on, "{case}");
                assert_eq!(taps, 0, "{case}");
            } else {
                assert!(moved_on, "{case}");
                assert_eq!(taps, 1, "{case}");
            }
        }
    }
}

#[test]
fn a_finger_on_a_flinging_area_stops_it_unless_a_slider_is_in_front() {
    for reversed in [false, true] {
        for slider_in_front in [false, true] {
            let case = format!("reversed: {reversed}, slider in front: {slider_in_front}");
            let (mut app, area, row) = fling_app();
            let slider = lone_slider(&mut app);
            fling_gesture(
                &mut app,
                row,
                &steady_moves(5, Vec2::new(0.0, -5.0)),
                1,
                0.2,
            );
            let (front, back) = if slider_in_front {
                (slider, row)
            } else {
                (row, slider)
            };
            let mut under = [(front, 0.0), (back, 0.000_01)];
            if reversed {
                under.reverse();
            }
            tap_hits(&mut app, &under);
            let after = scroll_of(&app, area).y;
            fling_gesture_settle(&mut app, 0.5);
            let moved_on = scroll_of(&app, area).y > after;
            assert_eq!(moved_on, slider_in_front, "{case}");
        }
    }
}

#[test]
fn a_finger_on_a_slider_in_a_flinging_area_stops_it_and_leaves_the_value() {
    for drag in [false, true] {
        let case = format!("drag: {drag}");
        let (mut app, area, row) = fling_app();
        let (slider, thumb) = slider_behind(&mut app);
        app.world_mut().entity_mut(slider).insert(ChildOf(area));
        app.update();
        fling_gesture(
            &mut app,
            row,
            &steady_moves(5, Vec2::new(0.0, -5.0)),
            1,
            0.2,
        );
        let before = scroll_of(&app, area).y;
        let at = Vec2::new(50.0, 0.0);
        let under = [thumb];
        finger_down(&mut app, &under, at);
        let caught = scroll_of(&app, area).y;
        let mut to = at;
        if drag {
            to = at + Vec2::new(30.0, -40.0);
            finger_moves(&mut app, &under, at, to);
        }
        finger_up(&mut app, &under, to);
        let after = scroll_of(&app, area).y;
        fling_gesture_settle(&mut app, 0.5);
        assert!(caught >= before, "{case}");
        if drag {
            assert!(after > caught, "{case}: the drag pans the area");
        } else {
            assert_eq!(scroll_of(&app, area).y, caught, "{case}");
        }
        assert_eq!(slider_value(&app, slider).to_bits(), 0, "{case}");
        assert_at_rest(&app, slider, &case);
    }
}

#[test]
fn a_finger_on_a_stepper_in_a_flinging_area_stops_it_and_steps_nothing() {
    let (mut app, area, row) = fling_app();
    let stepper = app
        .world_mut()
        .spawn((
            NumericStepper::default(),
            Value::new_u8(3, 0, 9, 1).unwrap(),
            ChildOf(area),
        ))
        .id();
    app.update();
    app.update();
    give_width(&mut app, stepper);
    fling_gesture(
        &mut app,
        row,
        &steady_moves(5, Vec2::new(0.0, -5.0)),
        1,
        0.2,
    );
    let plus = *app
        .world()
        .get::<Children>(stepper)
        .unwrap()
        .last()
        .unwrap();
    finger_down(&mut app, &[plus], Vec2::ZERO);
    let caught = scroll_of(&app, area).y;
    finger_up(&mut app, &[plus], Vec2::ZERO);
    fling_gesture_settle(&mut app, 0.5);
    assert_eq!(scroll_of(&app, area).y, caught);
    let value = app.world().get::<Value>(stepper).unwrap();
    assert_eq!(value.to_string(), "3");
    assert!(!app.world().entity(plus).contains::<Pressed>());
}

#[test]
fn a_finger_on_a_scroll_bar_stops_the_fling_of_its_area_and_keeps_the_drag() {
    for nested in [false, true] {
        let case = format!("nested: {nested}");
        let (mut app, outer, row) = fling_app();
        let (_, thumb, contents, _) = bar_behind(&mut app);
        // Its own contents fling, or those of an area around the whole scroll area.
        let (flinging, row) = if nested {
            let owner = app.world().get::<ChildOf>(contents).unwrap().parent();
            app.world_mut().entity_mut(owner).insert(ChildOf(outer));
            (outer, row)
        } else {
            (
                contents,
                target_at(&mut app, Some(contents), Vec2::ZERO, 1.0),
            )
        };
        app.update();
        fling_gesture(
            &mut app,
            row,
            &steady_moves(5, Vec2::new(0.0, -5.0)),
            1,
            0.2,
        );
        let under = [thumb];
        finger_down(&mut app, &under, Vec2::new(0.0, 40.0));
        let caught = scroll_of(&app, flinging).y;
        fling_gesture_settle(&mut app, 0.5);
        assert_eq!(scroll_of(&app, flinging).y, caught, "{case}");
        assert!(app.world().entity(thumb).contains::<Pressed>(), "{case}");
        let before = scroll_of(&app, contents).y;
        let (from, to) = (Vec2::new(0.0, 40.0), Vec2::new(0.0, 60.0));
        finger_moves(&mut app, &under, from, to);
        // 20 px of a 100 px bar over 400 px of contents.
        assert_eq!(scroll_of(&app, contents).y, before + 80.0, "{case}");
        finger_up(&mut app, &under, to);
    }
}

#[test]
fn a_finger_on_a_scroll_bar_outside_a_flinging_area_leaves_it_running() {
    let (mut app, area, row) = fling_app();
    let (_, thumb, _, _) = bar_behind(&mut app);
    fling_gesture(
        &mut app,
        row,
        &steady_moves(5, Vec2::new(0.0, -5.0)),
        1,
        0.2,
    );
    finger_down(&mut app, &[thumb], Vec2::new(0.0, 40.0));
    let before = scroll_of(&app, area).y;
    fling_gesture_settle(&mut app, 0.5);
    assert!(scroll_of(&app, area).y > before);
    finger_up(&mut app, &[thumb], Vec2::new(0.0, 40.0));
}

#[test]
fn a_finger_on_an_area_nested_in_a_flinging_one_stops_it_and_taps_nothing() {
    for popup in [false, true] {
        let case = format!("popup: {popup}");
        let (mut app, outer, row) = fling_app();
        app.init_resource::<PanActivations>();
        let around = app
            .world_mut()
            .spawn((PushButton::from_label("around"), ChildOf(outer)))
            .observe(|_: On<Activate>, mut count: ResMut<PanActivations>| count.0 += 1)
            .id();
        let inner = scrolling_contents(
            &mut app,
            Some(around),
            Overflow::scroll_x(),
            Vec2::ZERO,
            1.0,
        );
        if popup {
            app.world_mut().entity_mut(inner).insert(FixedNode);
        }
        let button = app
            .world_mut()
            .spawn((PushButton::from_label("tap me"), ChildOf(inner)))
            .observe(|_: On<Activate>, mut count: ResMut<PanActivations>| count.0 += 1)
            .id();
        app.update();
        app.update();
        fling_gesture(
            &mut app,
            row,
            &steady_moves(5, Vec2::new(0.0, -5.0)),
            1,
            0.2,
        );
        // A popup blocks the pointer from what is below it.
        let under = [(button, 0.0), (around, 0.000_01)];
        tap_hits(&mut app, &under[..if popup { 1 } else { 2 }]);
        let caught = scroll_of(&app, outer).y;
        fling_gesture_settle(&mut app, 0.5);
        let taps = app.world().get_resource::<PanActivations>().unwrap().0;
        if popup {
            assert!(scroll_of(&app, outer).y > caught, "{case}");
            assert_eq!(taps, 1, "{case}");
        } else {
            assert_eq!(scroll_of(&app, outer).y, caught, "{case}");
            assert_eq!(taps, 0, "{case}");
            tap_hits(&mut app, &[(button, 0.0)]);
            let taps = app.world().get_resource::<PanActivations>().unwrap().0;
            assert_eq!(taps, 1, "{case}: the next tap taps");
        }
    }
}

/// A front scroll area over a `PushButton` outside it, one of: in another area, in none, or
/// around the area. Returns the front area, its row and the outside button, which counts its
/// activations in [`PanActivations`].
fn button_outside_the_front_area(app: &mut App, place: &str) -> (Entity, Entity, Entity) {
    app.init_resource::<PanActivations>();
    let button = app
        .world_mut()
        .spawn(PushButton::from_label("tap me"))
        .observe(|_: On<Activate>, mut count: ResMut<PanActivations>| count.0 += 1)
        .id();
    let parent = match place {
        "around" => Some(button),
        "in another area" => {
            let (other, _) = unrelated_area(app);
            app.world_mut().entity_mut(button).insert(ChildOf(other));
            None
        }
        _ => None,
    };
    let area = scrolling_contents(app, parent, Overflow::scroll_y(), Vec2::ZERO, 1.0);
    let row = target_at(app, Some(area), Vec2::ZERO, 1.0);
    app.update();
    app.update();
    (area, row, button)
}

const OUTSIDE_PLACES: [&str; 3] = ["in another area", "in no area", "around"];

#[test]
fn a_pan_activates_no_button_under_the_finger_outside_its_area() {
    for place in OUTSIDE_PLACES {
        for reversed in [false, true] {
            let case = format!("{place}, reversed: {reversed}");
            let (mut app, _, _) = fling_app();
            let (area, row, button) = button_outside_the_front_area(&mut app, place);
            let mut under = [
                (row, Entity::PLACEHOLDER, 0.0),
                (button, Entity::PLACEHOLDER, 0.000_01),
            ];
            if reversed {
                under.reverse();
            }
            press_hits_and_pan(&mut app, &under);
            click(&mut app, button);
            assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 20.0), "{case}");
            let taps = app.world().get_resource::<PanActivations>().unwrap().0;
            assert_eq!(taps, 0, "{case}");
        }
    }
}

#[test]
fn catching_a_fling_activates_no_button_under_the_finger_outside_its_area() {
    for place in OUTSIDE_PLACES {
        for reversed in [false, true] {
            let case = format!("{place}, reversed: {reversed}");
            let (mut app, _, _) = fling_app();
            let (area, row, button) = button_outside_the_front_area(&mut app, place);
            fling_gesture(
                &mut app,
                row,
                &steady_moves(5, Vec2::new(0.0, -5.0)),
                1,
                0.2,
            );
            let mut under = [(row, 0.0), (button, 0.000_01)];
            if reversed {
                under.reverse();
            }
            let before = scroll_of(&app, area).y;
            tap_hits(&mut app, &under);
            fling_gesture_settle(&mut app, 0.5);
            assert_eq!(scroll_of(&app, area).y, before, "{case}");
            let taps = app.world().get_resource::<PanActivations>().unwrap().0;
            assert_eq!(taps, 0, "{case}");
        }
    }
}

/// A finger's click on `entity`, as picking sends it before the release.
fn click(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: Pointer::new(PointerId::Touch(1), pointer_location()),
        count: 1,
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: std::time::Duration::ZERO,
    });
    app.update();
}

/// One finger tap that lands on all of `under` (node and hit depth), in that order.
fn tap_hits(app: &mut App, under: &[(Entity, f32)]) {
    let pointer = || Pointer::new(PointerId::Touch(1), pointer_location());
    let hit = |depth| HitData::new(Entity::PLACEHOLDER, depth, None, None);
    for &(entity, depth) in under {
        app.world_mut().trigger(PointerPress {
            entity,
            pointer: pointer(),
            count: 1,
            button: PointerButton::Primary,
            hit: hit(depth),
        });
    }
    app.update();
    for &(entity, depth) in under {
        app.world_mut().trigger(PointerClick {
            entity,
            pointer: pointer(),
            count: 1,
            button: PointerButton::Primary,
            hit: hit(depth),
            duration: std::time::Duration::ZERO,
        });
        app.world_mut().trigger(PointerRelease {
            entity,
            pointer: pointer(),
            button: PointerButton::Primary,
            hit: hit(depth),
        });
    }
    app.update();
}

#[test]
fn a_wheel_turn_stops_a_fling() {
    use bevy::input::mouse::MouseScrollUnit::Pixel;
    let (mut app, area, target) = fling_app();
    hover(&mut app, &[(PointerId::Mouse, area)]);
    fling_gesture(
        &mut app,
        target,
        &steady_moves(5, Vec2::new(0.0, -5.0)),
        1,
        0.2,
    );
    wheel(&mut app, Pixel, 0.0, -10.0);
    app.update();
    let after_wheel = scroll_of(&app, area).y;
    fling_gesture_settle(&mut app, 3.0);
    assert_eq!(scroll_of(&app, area).y, after_wheel);
}

#[test]
fn a_scrolling_key_stops_a_fling() {
    let (mut app, area, target) = fling_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let keyboard = app.world_mut().spawn((Node::default(), ScrollArea)).id();
    app.world_mut().entity_mut(area).insert(ChildOf(keyboard));
    app.update();
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(keyboard, FocusCause::Navigated);
    fling_gesture(
        &mut app,
        target,
        &steady_moves(5, Vec2::new(0.0, -5.0)),
        1,
        0.2,
    );

    press_key_on(&mut app, KeyCode::Home);
    fling_gesture_settle(&mut app, 3.0);

    assert_eq!(scroll_of(&app, area).y, 0.0);
}

#[test]
fn a_fling_that_moves_closes_a_combo_in_the_area_and_one_at_its_limit_marks_nothing_changed() {
    let (mut app, area, target) = fling_app();
    app.init_resource::<ScrollChanges>();
    app.add_systems(Last, count_scroll_changes);
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items(["a", "b"].map(|s| Item::new(s.to_string()))),
            ChildOf(area),
        ))
        .id();
    app.update();
    app.update();
    app.world_mut().get_mut::<ScrollPosition>(area).unwrap().0 = Vec2::new(0.0, 300.0);
    app.update();
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    app.update();
    app.update();
    app.world_mut()
        .get_resource_mut::<ScrollChanges>()
        .unwrap()
        .0 = 0;
    fling_gesture(
        &mut app,
        target,
        &steady_moves(5, Vec2::new(0.0, -5.0)),
        1,
        1.0,
    );
    assert_eq!(app.world().get_resource::<ScrollChanges>().unwrap().0, 0);
    assert_eq!(
        app.world().get::<ComboState>(combo),
        Some(&ComboState::Open)
    );
    app.world_mut().get_mut::<ScrollPosition>(area).unwrap().0 = Vec2::new(0.0, 150.0);
    app.update();
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    app.update();
    app.update();
    fling_gesture(
        &mut app,
        target,
        &steady_moves(5, Vec2::new(0.0, 5.0)),
        1,
        0.3,
    );
    assert!(scroll_of(&app, area).y < 150.0);
    assert_eq!(
        app.world().get::<ComboState>(combo),
        Some(&ComboState::Closed)
    );
}

#[derive(Resource, Default)]
struct PanActivations(usize);

#[test]
fn a_finger_that_moves_past_the_threshold_pans_and_activates_nothing_and_one_that_does_not_taps() {
    let mut app = wheel_app();
    app.init_resource::<PanActivations>();
    app.init_resource::<ScrollChanges>();
    app.add_systems(Last, count_scroll_changes);
    let area = scrolling_contents(&mut app, None, Overflow::scroll_y(), Vec2::ZERO, 1.0);
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("tap me"), ChildOf(area)))
        .observe(|_: On<Activate>, mut count: ResMut<PanActivations>| count.0 += 1)
        .id();
    app.update();
    app.update();

    touch_gesture(&mut app, button, &[Vec2::new(0.0, -2.0)]);
    assert_eq!(
        app.world().get_resource::<PanActivations>().unwrap().0,
        1,
        "a tap"
    );
    assert_eq!(scroll_of(&app, area), Vec2::ZERO);

    app.world_mut()
        .get_resource_mut::<ScrollChanges>()
        .unwrap()
        .0 = 0;
    // The finger rests before it lifts, so the content does not run on; frames are a
    // sixtieth of a second, so eight of them rest longer than the velocity window.
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0),
    ));
    let mut moves = vec![Vec2::new(0.0, -10.0)];
    moves.extend([Vec2::new(0.0, -50.0); 8]);
    touch_gesture(&mut app, button, &moves);
    assert_eq!(
        app.world().get_resource::<PanActivations>().unwrap().0,
        1,
        "a pan"
    );
    assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 50.0));
    assert!(!app.world().entity(button).contains::<Pressed>());

    touch_gesture(&mut app, button, &[]);
    assert_eq!(
        app.world().get_resource::<PanActivations>().unwrap().0,
        2,
        "a tap again"
    );

    touch_gesture(&mut app, button, &[Vec2::new(0.0, 100.0)]);
    assert_eq!(scroll_of(&app, area), Vec2::ZERO);
    app.world_mut()
        .get_resource_mut::<ScrollChanges>()
        .unwrap()
        .0 = 0;
    touch_gesture(&mut app, button, &[Vec2::new(0.0, 30.0)]);
    assert_eq!(app.world().get_resource::<ScrollChanges>().unwrap().0, 0);
    assert_eq!(
        app.world().get_resource::<PanActivations>().unwrap().0,
        2,
        "a pan"
    );
}

/// A laid out area with its vertical bar, the bar's thumb and its contents.
fn pointed_bar() -> (App, Entity, Entity, Entity) {
    let mut app = wheel_app();
    let root = app.world_mut().spawn(Node::default()).id();
    app.world_mut().spawn((
        Node::default(),
        ScrollArea::bundle(|_: &mut ChildSpawner| {}, true, false),
        ChildOf(root),
    ));
    app.update();
    let (bar, contents) = app
        .world_mut()
        .query::<(Entity, &Scrollbar)>()
        .iter(app.world())
        .find(|(_, bar)| bar.orientation == ControlOrientation::Vertical)
        .map(|(entity, bar)| (entity, bar.target))
        .unwrap();
    let thumb = app.world().get::<Children>(bar).unwrap()[0];
    lay_out(&mut app, bar, Vec2::new(10.0, 100.0), Vec2::ZERO);
    lay_out(
        &mut app,
        contents,
        Vec2::new(100.0, 100.0),
        Vec2::new(100.0, 400.0),
    );
    (app, bar, thumb, contents)
}

fn press_and_move(app: &mut App, target: Entity, button: PointerButton, pointer: PointerId) {
    let start = Vec2::new(0.0, 40.0);
    let end = start + Vec2::new(0.0, 10.0);
    real_input(app, pointer, target, start, PointerAction::Press(button));
    let delta = end - start;
    real_input(app, pointer, target, end, PointerAction::Move { delta });
    real_input(app, pointer, target, end, PointerAction::Release(button));
}

#[test]
fn only_a_primary_press_or_a_finger_drives_a_scroll_bar() {
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        let (mut app, bar, thumb, contents) = pointed_bar();
        press_and_move(&mut app, bar, button, PointerId::Mouse);
        assert_eq!(scroll_of(&app, contents), Vec2::ZERO, "track, {button:?}");
        press_and_move(&mut app, thumb, button, PointerId::Mouse);
        assert_eq!(scroll_of(&app, contents), Vec2::ZERO, "thumb, {button:?}");
        assert!(
            !app.world()
                .get::<ScrollbarDragState>(thumb)
                .unwrap()
                .dragging
        );
    }
    for pointer in [PointerId::Mouse, PointerId::Touch(1)] {
        let (mut app, bar, thumb, contents) = pointed_bar();
        press_and_move(&mut app, bar, PointerButton::Primary, pointer);
        let paged = scroll_of(&app, contents).y;
        assert!(paged > 0.0, "track, {pointer:?}");
        press_and_move(&mut app, thumb, PointerButton::Primary, pointer);
        assert!(scroll_of(&app, contents).y > paged, "thumb, {pointer:?}");
    }
}

#[test]
fn another_button_leaves_a_held_scroll_thumb_pressed() {
    let (mut app, _, thumb, _) = pointed_bar();
    press(&mut app, thumb);
    let held = background(&app, thumb);
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        press_with(&mut app, thumb, button, PointerId::Mouse);
        release_with(&mut app, thumb, button, PointerId::Mouse);
        assert!(app.world().get::<Pressed>(thumb).is_some(), "{button:?}");
        assert_eq!(background(&app, thumb), held, "{button:?}");
    }
    release_with(&mut app, thumb, PointerButton::Primary, PointerId::Mouse);
    assert!(app.world().get::<Pressed>(thumb).is_none(), "let go");
}

#[test]
fn a_primary_press_on_a_scroll_thumb_held_by_another_button_does_not_look_pressed() {
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        let (mut app, _, thumb, _) = pointed_bar();
        hold(&mut app, button, thumb);
        press(&mut app, thumb);
        assert!(app.world().get::<Pressed>(thumb).is_none(), "{button:?}");
    }
}

#[test]
fn a_mouse_drag_that_ends_on_a_scroll_thumb_leaves_it_hovered_and_not_pressed() {
    for left_and_returned in [false, true] {
        let (mut app, _, thumb, _) = pointed_bar();
        slide_on(&mut app, PointerId::Mouse, thumb);
        let hovered = background(&app, thumb);

        let press = PointerAction::Press(PointerButton::Primary);
        let moved = PointerAction::Move {
            delta: Vec2::new(0.0, 10.0),
        };
        real_input(&mut app, PointerId::Mouse, thumb, Vec2::ZERO, press);
        real_input(
            &mut app,
            PointerId::Mouse,
            thumb,
            Vec2::new(0.0, 10.0),
            moved,
        );
        if left_and_returned {
            slide_off(&mut app, PointerId::Mouse);
            slide_on(&mut app, PointerId::Mouse, thumb);
            assert!(app.world().get::<Pressed>(thumb).is_some(), "returned");
        }
        let release = PointerAction::Release(PointerButton::Primary);
        real_input(
            &mut app,
            PointerId::Mouse,
            thumb,
            Vec2::new(0.0, 10.0),
            release,
        );
        app.update();

        let case = format!("left and returned: {left_and_returned}");
        assert!(app.world().get::<Pressed>(thumb).is_none(), "{case}");
        assert_eq!(background(&app, thumb), hovered, "{case}");
    }
}

#[test]
fn a_tap_on_a_scroll_thumb_in_one_frame_leaves_it_not_pressed() {
    for pointer in [PointerId::Touch(1), PointerId::Mouse] {
        let (mut app, _, thumb, _) = pointed_bar();
        let rest = background(&app, thumb);
        slide_on(&mut app, PointerId::Mouse, thumb);
        let hovering = background(&app, thumb);
        slide_off(&mut app, PointerId::Mouse);

        // It was over nothing the frame before, so this release reaches no node.
        move_hover(&mut app, pointer, &[thumb]);
        for action in [
            PointerAction::Press(PointerButton::Primary),
            PointerAction::Release(PointerButton::Primary),
        ] {
            let input = PointerInput::new(pointer, pointer_location(), action);
            app.world_mut().write_message(input);
        }
        app.update();
        if pointer != PointerId::Mouse {
            hover(&mut app, &[]);
        }
        app.update();

        assert!(app.world().get::<Pressed>(thumb).is_none(), "{pointer:?}");
        let look = if pointer == PointerId::Mouse {
            hovering
        } else {
            rest
        };
        assert_eq!(background(&app, thumb), look, "{pointer:?}");
    }
}

#[test]
fn a_mouse_that_returns_to_a_dragged_scroll_thumb_and_releases_in_one_frame_lets_go() {
    let (mut app, _, thumb, _) = pointed_bar();
    slide_on(&mut app, PointerId::Mouse, thumb);
    let hovered = background(&app, thumb);
    let press = PointerAction::Press(PointerButton::Primary);
    let delta = Vec2::new(0.0, 10.0);
    real_input(&mut app, PointerId::Mouse, thumb, Vec2::ZERO, press);
    let moved = PointerAction::Move { delta };
    real_input(&mut app, PointerId::Mouse, thumb, delta, moved);
    slide_off(&mut app, PointerId::Mouse);

    let release = PointerAction::Release(PointerButton::Primary);
    real_input(&mut app, PointerId::Mouse, thumb, delta, release);
    app.update();

    assert!(app.world().get::<Pressed>(thumb).is_none());
    assert_eq!(background(&app, thumb), hovered);
}

#[test]
fn a_second_pointer_that_leaves_a_held_scroll_thumb_leaves_it_pressed() {
    let press = PointerAction::Press(PointerButton::Primary);
    let finger = PointerId::Touch(1);
    for (holder, other) in [(PointerId::Mouse, finger), (finger, PointerId::Mouse)] {
        let (mut app, _, thumb, _) = pointed_bar();
        real_input(&mut app, holder, thumb, Vec2::ZERO, press);
        let held = background(&app, thumb);

        slide_over(&mut app, other, thumb);
        assert!(app.world().get::<Pressed>(thumb).is_some(), "{holder:?}");
        assert_eq!(background(&app, thumb), held, "{holder:?}");
    }
}

#[test]
fn a_finger_on_a_scroll_thumb_under_a_resting_mouse_leaves_it_hovered_and_not_pressed() {
    let primary = PointerButton::Primary;
    let finger = PointerId::Touch(1);
    let (mut app, _, thumb, _) = pointed_bar();
    let rest = background(&app, thumb);
    slide_on(&mut app, PointerId::Mouse, thumb);
    let hovered = background(&app, thumb);
    assert_ne!(hovered, rest);

    slide_on(&mut app, finger, thumb);
    assert_eq!(background(&app, thumb), hovered, "arrived");
    slide_off(&mut app, finger);
    assert_eq!(background(&app, thumb), hovered, "left");

    press_and_move(&mut app, thumb, primary, finger);
    app.update();
    assert!(app.world().get::<Pressed>(thumb).is_none());
    assert_eq!(background(&app, thumb), hovered, "dragged");
}

#[test]
fn a_held_scroll_thumb_follows_only_the_pointer_that_started_the_drag() {
    let press = PointerAction::Press(PointerButton::Primary);
    let release = PointerAction::Release(PointerButton::Primary);
    let at = |y| Vec2::new(0.0, y);
    let moved = |delta| PointerAction::Move { delta: at(delta) };
    let finger = PointerId::Touch(1);
    for (first, second) in [
        (finger, PointerId::Mouse),
        (finger, PointerId::Touch(2)),
        (PointerId::Mouse, finger),
    ] {
        for end in [release, PointerAction::Cancel] {
            let case = format!("first: {first:?}, second: {second:?}, ends with {end:?}");
            let (mut app, _, thumb, contents) = pointed_bar();
            real_input(&mut app, first, thumb, at(0.0), press);
            real_input(&mut app, first, thumb, at(10.0), moved(10.0));
            let held = scroll_of(&app, contents).y;
            assert!(held > 0.0, "{case}");

            real_input(&mut app, second, thumb, at(10.0), press);
            real_input(&mut app, second, thumb, at(30.0), moved(20.0));
            assert_eq!(scroll_of(&app, contents).y, held, "{case}");
            real_input(&mut app, first, thumb, at(15.0), moved(5.0));
            let further = scroll_of(&app, contents).y;
            assert!(further > held && further < held * 2.0, "{case}");

            real_input(&mut app, second, thumb, at(30.0), end);
            real_input(&mut app, first, thumb, at(20.0), moved(5.0));
            assert_eq!(scroll_of(&app, contents).y, held * 2.0, "{case}");

            real_input(&mut app, first, thumb, at(20.0), end);
            real_input(&mut app, second, thumb, at(0.0), press);
            real_input(&mut app, second, thumb, at(10.0), moved(10.0));
            assert_eq!(scroll_of(&app, contents).y, held * 3.0, "{case}");
        }
    }
}

#[test]
fn another_button_held_on_a_scroll_thumb_before_a_finger_took_it_leaves_the_drag_alone() {
    let at = |y| Vec2::new(0.0, y);
    let moved = PointerAction::Move { delta: at(10.0) };
    let finger = PointerId::Touch(1);
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        for moved_first in [false, true] {
            let case = format!("{button:?}, moved first: {moved_first}");
            let (mut app, _, thumb, contents) = pointed_bar();
            let mouse = |app: &mut App, y, action| {
                real_input(app, PointerId::Mouse, thumb, at(y), action);
            };
            mouse(&mut app, 0.0, PointerAction::Press(button));
            if moved_first {
                mouse(&mut app, 10.0, moved);
            }
            let press = PointerAction::Press(PointerButton::Primary);
            real_input(&mut app, finger, thumb, at(0.0), press);
            real_input(&mut app, finger, thumb, at(10.0), moved);
            let held = scroll_of(&app, contents).y;
            assert!(held > 0.0, "{case}");

            mouse(&mut app, 30.0, moved);
            assert_eq!(scroll_of(&app, contents).y, held, "{case}");
            real_input(&mut app, finger, thumb, at(20.0), moved);
            assert_eq!(scroll_of(&app, contents).y, held * 2.0, "{case}");
            mouse(&mut app, 30.0, PointerAction::Release(button));
            real_input(&mut app, finger, thumb, at(30.0), moved);
            assert_eq!(scroll_of(&app, contents).y, held * 3.0, "{case}");
        }
    }
}

#[test]
fn a_tap_on_a_scroll_thumb_leaves_a_button_held_before_it_rejecting_a_primary_press() {
    let at = |y| Vec2::new(0.0, y);
    let press = PointerAction::Press(PointerButton::Primary);
    let release = PointerAction::Release(PointerButton::Primary);
    let finger = PointerId::Touch(1);
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        for moved_while_tapped in [false, true] {
            let case = format!("{button:?}, moved while tapped: {moved_while_tapped}");
            let (mut app, _, thumb, contents) = pointed_bar();
            let mouse = |app: &mut App, y, action| {
                real_input(app, PointerId::Mouse, thumb, at(y), action);
            };
            mouse(&mut app, 0.0, PointerAction::Press(button));
            real_input(&mut app, finger, thumb, at(0.0), press);
            if moved_while_tapped {
                mouse(&mut app, 10.0, PointerAction::Move { delta: at(10.0) });
            }
            real_input(&mut app, finger, thumb, at(0.0), release);

            mouse(&mut app, 10.0, press);
            assert!(app.world().get::<Pressed>(thumb).is_none(), "{case}");
            mouse(&mut app, 30.0, PointerAction::Move { delta: at(20.0) });
            assert_eq!(scroll_of(&app, contents), Vec2::ZERO, "{case}");
        }
    }
}

/// Ten thousand rows of 28 px.
const LONG_LIST_LENGTH: f32 = 280_000.0;

fn thumb_size(app: &App, bar: Entity) -> Vec2 {
    app.world()
        .get::<ComputedNode>(thumb_of(app, bar))
        .unwrap()
        .size()
}

#[test]
fn a_scroll_thumb_over_ten_thousand_rows_is_long_enough_to_grab() {
    let mut app = headless_app();
    let (vertical, horizontal) = two_axis_scroll_area(&mut app);
    lay_out_scroll_contents(&mut app, Vec2::splat(400.0), Vec2::splat(LONG_LIST_LENGTH));
    for (track, expected) in [(400.0, 24.0), (16.0, 16.0)] {
        lay_out(&mut app, vertical, Vec2::new(10.0, track), Vec2::ZERO);
        lay_out(&mut app, horizontal, Vec2::new(track, 10.0), Vec2::ZERO);
        app.update();
        assert_eq!(thumb_size(&app, vertical), Vec2::new(10.0, expected));
        assert_eq!(thumb_size(&app, horizontal), Vec2::new(expected, 10.0));
    }
}

#[test]
fn the_thumb_of_a_long_combo_popup_is_long_enough_to_grab() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items((0..1_000).map(|i| Item::new(i.to_string()))),
            ChildOf(root),
        ))
        .id();
    settle_frames(&mut app);
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    settle_frames(&mut app);
    let list = app.world().get::<ComboRefs>(combo).unwrap().list();
    let bar = popup_bar_of(&app, list);
    lay_out(
        &mut app,
        list,
        Vec2::new(100.0, 200.0),
        Vec2::new(100.0, 28_000.0),
    );
    lay_out(&mut app, bar, Vec2::new(10.0, 200.0), Vec2::ZERO);
    app.update();
    assert_eq!(thumb_size(&app, bar), Vec2::new(10.0, 24.0));
}

fn popup_bar_of(app: &App, list: Entity) -> Entity {
    let world = app.world();
    world
        .get::<Children>(list)
        .unwrap()
        .iter()
        .find(|child| world.get::<ScrollBar>(*child).is_some())
        .unwrap()
}

/// An open combo's list, laid out 100 px high with a 1 px border, with the bar and thumb of it.
fn bordered_popup(rows_height: f32) -> (App, Entity, Entity, Entity) {
    let mut app = wheel_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder()
                .zero_or_one()
                .build_with_items([Item::new("a".to_string())]),
            ChildOf(root),
        ))
        .id();
    settle_frames(&mut app);
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    settle_frames(&mut app);
    let list = app.world().get::<ComboRefs>(combo).unwrap().list();
    let bar = popup_bar_of(&app, list);
    let thumb = thumb_of(&app, bar);
    app.world_mut().entity_mut(list).insert(ComputedNode {
        size: Vec2::splat(100.0),
        content_size: Vec2::new(98.0, rows_height),
        border: BorderRect::all(1.0),
        inverse_scale_factor: 1.0,
        ..default()
    });
    lay_out(&mut app, bar, Vec2::new(10.0, 98.0), Vec2::ZERO);
    settle_frames(&mut app);
    (app, list, bar, thumb)
}

#[test]
fn dragging_the_thumb_of_a_bordered_popup_reaches_the_end() {
    for rows_height in [99.0, 300.0] {
        let (mut app, list, _, thumb) = bordered_popup(rows_height);
        let mouse = PointerId::Mouse;
        let primary = PointerButton::Primary;
        let end = Vec2::new(0.0, 500.0);
        real_input(
            &mut app,
            mouse,
            thumb,
            Vec2::ZERO,
            PointerAction::Press(primary),
        );
        real_input(
            &mut app,
            mouse,
            thumb,
            end,
            PointerAction::Move { delta: end },
        );
        real_input(&mut app, mouse, thumb, end, PointerAction::Release(primary));
        settle_frames(&mut app);

        // Rows, plus both borders, less the outer height.
        assert_eq!(scroll_of(&app, list).y, rows_height + 2.0 - 100.0);
    }
}

#[test]
fn a_track_click_of_a_bordered_popup_pages_to_the_end() {
    let (mut app, list, bar, _) = bordered_popup(150.0);
    // Near the lower end of the track, around the origin.
    real_input(
        &mut app,
        PointerId::Mouse,
        bar,
        Vec2::new(0.0, 45.0),
        PointerAction::Press(PointerButton::Primary),
    );
    settle_frames(&mut app);
    assert_eq!(scroll_of(&app, list).y, 52.0);
}

#[test]
fn the_thumb_of_a_popup_follows_a_list_scrolled_without_it() {
    let (mut app, list, bar, thumb) = bordered_popup(300.0);
    let top = app
        .world()
        .get::<UiGlobalTransform>(thumb)
        .unwrap()
        .translation;
    app.world_mut().get_mut::<ScrollPosition>(list).unwrap().y = 202.0;
    settle_frames(&mut app);
    let size = thumb_size(&app, bar);
    let bottom = app
        .world()
        .get::<UiGlobalTransform>(thumb)
        .unwrap()
        .translation;
    assert!(
        (bottom.y - top.y - (98.0 - size.y)).abs() < 0.01,
        "{bottom} {top}"
    );
}

#[test]
fn dragging_the_thumb_of_a_long_virtual_list_over_its_track_shows_the_last_row() {
    let mut app = wheel_app();
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let root = app.world_mut().spawn(Node::default()).id();
    app.world_mut().spawn((
        Node::default(),
        ScrollArea::bundle(
            |contents: &mut ChildSpawner| {
                contents.spawn((
                    VirtualList::new(RowHeight::new(28.0).unwrap()),
                    Selection::builder()
                        .zero_or_one()
                        .build_with_items((0..10_000).map(|i| Item::new(i.to_string()))),
                ));
            },
            true,
            false,
        ),
        ChildOf(root),
    ));
    app.update();
    let (bar, contents) = app
        .world_mut()
        .query::<(Entity, &Scrollbar)>()
        .iter(app.world())
        .map(|(entity, bar)| (entity, bar.target))
        .next()
        .unwrap();
    let list = app.world().get::<Children>(contents).unwrap()[0];
    let thumb = app.world().get::<Children>(bar).unwrap()[0];
    // The contents pad the list by 3 px on each side.
    let view = Vec2::new(100.0, 400.0);
    let list_size = Vec2::new(94.0, LONG_LIST_LENGTH);
    lay_out(&mut app, bar, Vec2::new(10.0, view.y), Vec2::ZERO);
    lay_out(&mut app, contents, view, list_size + Vec2::splat(6.0));
    lay_out(&mut app, list, list_size, list_size);
    app.world_mut()
        .entity_mut(list)
        .insert(UiGlobalTransform::from_translation(Vec2::new(
            0.0,
            (list_size.y - view.y).mul_add(0.5, 3.0),
        )));
    settle_frames(&mut app);

    let start = Vec2::ZERO;
    let end = Vec2::new(0.0, view.y);
    let mouse = PointerId::Mouse;
    let primary = PointerButton::Primary;
    real_input(&mut app, mouse, thumb, start, PointerAction::Press(primary));
    real_input(
        &mut app,
        mouse,
        thumb,
        end,
        PointerAction::Move { delta: end },
    );
    real_input(&mut app, mouse, thumb, end, PointerAction::Release(primary));
    settle_frames(&mut app);

    assert_eq!(scroll_of(&app, contents).y, LONG_LIST_LENGTH + 6.0 - view.y);
    let last_shown = app
        .world_mut()
        .query::<&VirtualListRow>()
        .iter(app.world())
        .filter_map(|row| row.shown.map(|shown| shown.index))
        .max();
    assert_eq!(last_shown, Some(9_999));
}

#[test]
fn a_row_of_a_disabled_list_still_scrolls_its_area_with_the_wheel_and_a_finger() {
    use bevy::input::mouse::MouseScrollUnit::Pixel;
    let (mut app, area, _) = fling_app();
    let list = app
        .world_mut()
        .spawn((
            List,
            Selection::builder()
                .zero_or_one()
                .build_with_items([Item::new("a")]),
            InteractionDisabled,
            ChildOf(area),
        ))
        .id();
    app.update();
    app.update();
    let row = item_views(&app, list)[0];

    hover(&mut app, &[(PointerId::Mouse, row)]);
    wheel(&mut app, Pixel, 0.0, -30.0);
    app.update();
    assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 30.0));

    hover(&mut app, &[]);
    press_and_pan(&mut app, &[row]);
    assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 50.0));
}

/// Turns the wheel one line over `row` and returns how far its scrolling ancestor moved.
fn wheel_one_line_over(app: &mut App, row: Entity) -> f32 {
    let mut area = row;
    while app.world().get::<Node>(area).unwrap().overflow.y != OverflowAxis::Scroll {
        area = app.world().get::<ChildOf>(area).unwrap().parent();
    }
    app.world_mut().entity_mut(area).insert(ComputedNode {
        size: Vec2::splat(100.0),
        content_size: Vec2::splat(400.0),
        inverse_scale_factor: 1.0,
        ..default()
    });
    hover(app, &[(PointerId::Mouse, row)]);
    let before = app.world().get::<ScrollPosition>(area).unwrap().y;
    wheel(app, bevy::input::mouse::MouseScrollUnit::Line, 0.0, -1.0);
    app.update();
    app.world().get::<ScrollPosition>(area).unwrap().y - before
}

#[test]
fn a_wheel_line_moves_areas_popup_lists_and_virtual_lists_by_bevys_pixels_per_line() {
    let mut app = wheel_app();
    let mut pixels = MouseScrollPixelsPerLine::default();
    *pixels = 40.0;
    app.insert_resource(pixels);
    app.world_mut().spawn((Window::default(), PrimaryWindow));

    let area = scrolling_contents(&mut app, None, Overflow::scroll_y(), Vec2::ZERO, 1.0);
    let in_area = app.world_mut().spawn((Node::default(), ChildOf(area))).id();
    let items = || ["a", "b"].map(|s| Item::new(s.to_string()));
    let combo = app
        .world_mut()
        .spawn((
            Combo,
            Selection::builder().zero_or_one().build_with_items(items()),
        ))
        .id();
    let virtual_area = scrolling_contents(&mut app, None, Overflow::scroll_y(), Vec2::ZERO, 1.0);
    app.world_mut().spawn((
        VirtualList::new(RowHeight::new(28.0).unwrap()),
        Selection::builder().zero_or_one().build_with_items(items()),
        ChildOf(virtual_area),
    ));
    app.update();
    app.world_mut().entity_mut(combo).insert(ComboState::Open);
    app.update();
    app.update();

    let list = app.world().get::<ComboRefs>(combo).unwrap().list();
    let popup_row = views_of_list(&mut app, list)[0];
    let virtual_row = app
        .world_mut()
        .query_filtered::<Entity, With<VirtualListRow>>()
        .iter(app.world())
        .next()
        .unwrap();

    for row in [in_area, popup_row, virtual_row] {
        assert_eq!(wheel_one_line_over(&mut app, row), 40.0);
    }
}

#[test]
fn a_wheel_line_is_bevys_default_in_an_app_without_pixels_per_line() {
    let mut app = wheel_app();
    app.world_mut()
        .remove_resource::<MouseScrollPixelsPerLine>();
    let area = scrolling_contents(&mut app, None, Overflow::scroll_y(), Vec2::ZERO, 1.0);
    hover(&mut app, &[(PointerId::Mouse, area)]);
    wheel(
        &mut app,
        bevy::input::mouse::MouseScrollUnit::Line,
        0.0,
        -1.0,
    );
    app.update();
    assert_eq!(scroll_of(&app, area), Vec2::new(0.0, 100.0));
}

const FINGER: PointerId = PointerId::Touch(1);

#[derive(Resource, Default)]
struct SliderChanges(Vec<(f32, bool)>);

/// A laid out slider at 0 of 10, outside every scroll area, with its thumb.
fn slider_behind(app: &mut App) -> (Entity, Entity) {
    app.init_resource::<SliderChanges>();
    let root = app.world_mut().spawn(Node::default()).id();
    let slider = app
        .world_mut()
        .spawn((Slider::new(0.0, 0.0, 10.0).unwrap(), ChildOf(root)))
        .observe(
            |change: On<ValueChange<f32>>, mut changes: ResMut<SliderChanges>| {
                changes.0.push((change.value, change.is_final));
            },
        )
        .id();
    app.update();
    let thumb = app.world().get::<SliderRefs>(slider).unwrap().thumb();
    lay_out(app, slider, Vec2::new(200.0, 20.0), Vec2::ZERO);
    (slider, thumb)
}

fn slider_value(app: &App, slider: Entity) -> f32 {
    app.world().get::<SliderValue>(slider).unwrap().0
}

fn assert_at_rest(app: &App, slider: Entity, case: &str) {
    let entity = app.world().entity(slider);
    assert!(!entity.contains::<Pressed>(), "{case}");
    assert!(!entity.get::<SliderDragState>().unwrap().dragging, "{case}");
}

#[test]
fn a_finger_that_pans_an_area_leaves_the_value_of_a_slider_seen_through_it() {
    let start = Vec2::new(50.0, 0.0);
    for on_thumb in [false, true] {
        for first in [Vec2::new(2.0, 0.0), Vec2::new(30.0, -40.0)] {
            let case = format!("on the thumb: {on_thumb}, first move: {first}");
            let (mut app, area, row) = fling_app();
            let (slider, thumb) = slider_behind(&mut app);
            let under = [row, if on_thumb { thumb } else { slider }];
            finger_down(&mut app, &under, start);
            finger_moves(&mut app, &under, start, start + first);
            let end = start + Vec2::new(60.0, -40.0);
            finger_moves(&mut app, &under, start + first, end);
            assert!(scroll_of(&app, area).y > 0.0, "{case}");
            assert_eq!(slider_value(&app, slider).to_bits(), 0, "{case}");
            assert_at_rest(&app, slider, &case);
            let captures = app.world().get_resource::<PointerCaptureMap>().unwrap();
            assert!(!captures.0.contains_key(&FINGER), "{case}");

            finger_up(&mut app, &under, end);
            assert_eq!(slider_value(&app, slider).to_bits(), 0, "{case}");
            let changes = &app.world().get_resource::<SliderChanges>().unwrap().0;
            if let Some(&last) = changes.last() {
                assert_eq!(last, (0.0, true), "{case}: {changes:?}");
            }
        }
    }
}

#[test]
fn a_finger_that_taps_an_area_still_reaches_a_slider_seen_through_it() {
    let (mut app, _, row) = fling_app();
    let (slider, _) = slider_behind(&mut app);
    let at = Vec2::new(50.0, 0.0);
    finger_down(&mut app, &[row, slider], at);
    finger_up(&mut app, &[row, slider], at);
    assert!(slider_value(&app, slider) > 0.0);
}

#[test]
fn a_finger_that_stops_a_fling_leaves_the_value_of_a_slider_seen_through_it() {
    for wobble in [Vec2::ZERO, Vec2::new(2.0, 0.0), Vec2::new(30.0, 0.0)] {
        let case = format!("wobble: {wobble}");
        let (mut app, _, row) = fling_app();
        let (slider, _) = slider_behind(&mut app);
        fling_gesture(
            &mut app,
            row,
            &steady_moves(5, Vec2::new(0.0, -5.0)),
            1,
            0.2,
        );
        let at = Vec2::new(50.0, 0.0);
        let under = [row, slider];
        finger_down(&mut app, &under, at);
        if wobble != Vec2::ZERO {
            finger_moves(&mut app, &under, at, at + wobble);
        }
        finger_up(&mut app, &under, at + wobble);
        assert_eq!(slider_value(&app, slider).to_bits(), 0, "{case}");
        assert_at_rest(&app, slider, &case);
    }
}

#[test]
fn a_finger_that_pans_an_area_leaves_the_value_of_a_stepper_seen_through_it() {
    let start = Vec2::ZERO;
    for first in [Vec2::new(20.0, 0.0), Vec2::new(40.0, -40.0)] {
        let case = format!("first move: {first}");
        let (mut app, area, row) = fling_app();
        app.init_resource::<NumberChanges>();
        let stepper = app
            .world_mut()
            .spawn((
                NumericStepper::default(),
                Value::new_u8(3, 0, 9, 1).unwrap(),
            ))
            .observe(
                |change: On<NumberChange>, mut changes: ResMut<NumberChanges>| {
                    changes.0.push(change.value.fraction());
                },
            )
            .id();
        app.update();
        app.update();
        give_width(&mut app, stepper);
        let under = [row, stepper];
        finger_down(&mut app, &under, start);
        finger_moves(&mut app, &under, start, first);
        finger_moves(&mut app, &under, first, Vec2::new(50.0, -40.0));
        finger_moves(
            &mut app,
            &under,
            Vec2::new(50.0, -40.0),
            Vec2::new(70.0, -60.0),
        );
        assert!(scroll_of(&app, area).y > 0.0, "{case}");
        finger_up(&mut app, &under, Vec2::new(70.0, -60.0));
        let value = app.world().get::<Value>(stepper).unwrap();
        assert_eq!(value.to_string(), "3", "{case}");
        let changes = &app.world().get_resource::<NumberChanges>().unwrap().0;
        if let Some(&last) = changes.last() {
            assert_eq!(last.to_bits(), value.fraction().to_bits(), "{case}");
        }
    }
}

#[derive(Resource, Default)]
struct NumberChanges(Vec<f64>);

#[test]
fn a_pan_over_a_disabled_slider_leaves_the_value_the_app_set() {
    for disabled_while_held in [false, true] {
        let case = format!("disabled while held: {disabled_while_held}");
        let (mut app, _, row) = fling_app();
        let (slider, _) = slider_behind(&mut app);
        let start = Vec2::new(50.0, 0.0);
        let under = [row, slider];
        finger_down(&mut app, &under, start);
        if !disabled_while_held {
            finger_up(&mut app, &under, start);
        }
        app.world_mut()
            .entity_mut(slider)
            .insert((InteractionDisabled, SliderValue(8.0)));
        app.update();
        if disabled_while_held {
            finger_up(&mut app, &under, start);
        }
        app.world_mut()
            .get_resource_mut::<SliderChanges>()
            .unwrap()
            .0
            .clear();

        let end = start + Vec2::new(0.0, -40.0);
        finger_down(&mut app, &under, start);
        finger_moves(&mut app, &under, start, end);
        finger_up(&mut app, &under, end);
        assert_eq!(
            slider_value(&app, slider).to_bits(),
            8_f32.to_bits(),
            "{case}"
        );
        let changes = &app.world().get_resource::<SliderChanges>().unwrap().0;
        assert!(changes.is_empty(), "{case}: {changes:?}");
    }
}

#[test]
fn a_second_finger_that_pans_an_area_leaves_the_drag_of_a_slider_to_the_first() {
    let start = Vec2::new(50.0, 0.0);
    let held = start + Vec2::new(30.0, 0.0);
    let end = held + Vec2::new(0.0, -40.0);
    let press = PointerAction::Press(PointerButton::Primary);
    for on_thumb in [false, true] {
        let case = format!("second finger on the thumb: {on_thumb}");
        let (mut app, area, row) = fling_app();
        let (slider, thumb) = slider_behind(&mut app);
        finger_down(&mut app, &[slider], start);
        finger_moves(&mut app, &[slider], start, held);
        let under = [row, if on_thumb { thumb } else { slider }];
        numbered_finger(&mut app, 8, &under, held, press);
        let before = slider_value(&app, slider);
        let action = PointerAction::Move { delta: end - held };
        numbered_finger(&mut app, 8, &under, end, action);

        assert!(scroll_of(&app, area).y > 0.0, "{case}");
        assert_eq!(
            slider_value(&app, slider).to_bits(),
            before.to_bits(),
            "{case}"
        );
        let entity = app.world().entity(slider);
        assert!(entity.contains::<Pressed>(), "{case}");
        assert!(entity.get::<SliderDragState>().unwrap().dragging, "{case}");
        let captures = app.world().get_resource::<PointerCaptureMap>().unwrap();
        assert!(!captures.0.contains_key(&PointerId::Touch(8)), "{case}");

        finger_moves(&mut app, &[slider], held, start - Vec2::new(30.0, 0.0));
        assert!(slider_value(&app, slider) < before, "{case}");
    }
}

#[test]
fn a_second_finger_that_pans_an_area_leaves_the_scrub_of_a_stepper_to_the_first() {
    let (mut app, area, row) = fling_app();
    let stepper = app
        .world_mut()
        .spawn((
            NumericStepper::default(),
            Value::new_u8(3, 0, 9, 1).unwrap(),
        ))
        .id();
    app.update();
    app.update();
    give_width(&mut app, stepper);
    let held = Vec2::new(20.0, 0.0);
    finger_down(&mut app, &[stepper], Vec2::ZERO);
    finger_moves(&mut app, &[stepper], Vec2::ZERO, held);
    let value = |app: &App| app.world().get::<Value>(stepper).unwrap().to_string();
    let before = value(&app);

    let under = [row, stepper];
    let press = PointerAction::Press(PointerButton::Primary);
    numbered_finger(&mut app, 8, &under, held, press);
    let end = held + Vec2::new(0.0, -40.0);
    let action = PointerAction::Move { delta: end - held };
    numbered_finger(&mut app, 8, &under, end, action);
    assert!(scroll_of(&app, area).y > 0.0);
    assert_eq!(value(&app), before);

    finger_moves(&mut app, &[stepper], held, Vec2::new(60.0, 0.0));
    assert_eq!(value(&app), "8");
}

#[test]
fn a_second_finger_on_a_button_of_a_held_stepper_steps_nothing() {
    // The stepper's children by index: 1 is -, 2 the value and 3 is +.
    for (first, second, pans) in [(2, 3, true), (1, 3, true), (3, 3, true), (3, 3, false)] {
        let case = format!("first on {first}, second on {second}, pans: {pans}");
        let (mut app, area, row) = fling_app();
        let stepper = app
            .world_mut()
            .spawn((
                NumericStepper::default(),
                Value::new_u8(3, 0, 99, 1).unwrap(),
            ))
            .id();
        app.update();
        app.update();
        give_width(&mut app, stepper);
        let parts = app.world().get::<Children>(stepper).unwrap();
        let (first_part, second_part) = (parts[first], parts[second]);
        let value = |app: &App| app.world().get::<Value>(stepper).unwrap().to_string();

        finger_down(&mut app, &[first_part], Vec2::ZERO);
        let under = if pans {
            vec![row, second_part]
        } else {
            vec![second_part]
        };
        let press = PointerAction::Press(PointerButton::Primary);
        numbered_finger(&mut app, 8, &under, Vec2::ZERO, press);
        let mut end = Vec2::ZERO;
        if pans {
            end.y = -40.0;
            let action = PointerAction::Move { delta: end };
            numbered_finger(&mut app, 8, &under, end, action);
            assert!(scroll_of(&app, area).y > 0.0, "{case}");
        }
        let release = PointerAction::Release(PointerButton::Primary);
        numbered_finger(&mut app, 8, &under, end, release);
        assert_eq!(value(&app), "3", "{case}");

        // The first finger holds on: a button goes on to repeat.
        if first != 2 {
            assert!(app.world().get::<Pressed>(first_part).is_some(), "{case}");
            for _ in 0..30 {
                app.update();
            }
            assert_ne!(value(&app), "3", "{case}");
        }
    }
}

fn assert_bar_at_rest(app: &App, thumb: Entity, case: &str) {
    let entity = app.world().entity(thumb);
    assert!(!entity.contains::<Pressed>(), "{case}");
    assert!(
        !entity.get::<ScrollbarDragState>().unwrap().dragging,
        "{case}"
    );
    let resting = app
        .world()
        .get_resource::<Theme>()
        .unwrap()
        .colors()
        .scroll_thumb_background;
    assert_eq!(background(app, thumb), resting, "{case}");
}

#[test]
fn a_finger_that_pans_an_area_puts_back_the_target_of_a_scroll_bar_seen_through_it() {
    let start = Vec2::new(0.0, 40.0);
    for on_thumb in [false, true] {
        for first in [Vec2::new(0.0, 2.0), Vec2::new(0.0, -40.0)] {
            let case = format!("on the thumb: {on_thumb}, first move: {first}");
            let (mut app, area, row) = fling_app();
            let (bar, thumb, contents, _) = bar_behind(&mut app);
            let under = [row, if on_thumb { thumb } else { bar }];
            finger_down(&mut app, &under, start);
            finger_moves(&mut app, &under, start, start + first);
            let end = start + Vec2::new(0.0, -40.0);
            finger_moves(&mut app, &under, start + first, end);
            assert!(scroll_of(&app, area).y > 0.0, "{case}");
            assert_eq!(scroll_of(&app, contents).y, 100.0, "{case}");
            assert_bar_at_rest(&app, thumb, &case);

            let further = end + Vec2::new(0.0, -20.0);
            finger_moves(&mut app, &under, end, further);
            finger_up(&mut app, &under, further);
            assert_eq!(scroll_of(&app, contents).y, 100.0, "{case}");
        }
    }
}

#[test]
fn a_finger_that_taps_an_area_still_pages_a_scroll_bar_seen_through_it() {
    let (mut app, _, row) = fling_app();
    let (bar, _, contents, _) = bar_behind(&mut app);
    let at = Vec2::new(0.0, 40.0);
    finger_down(&mut app, &[row, bar], at);
    finger_up(&mut app, &[row, bar], at);
    assert!(scroll_of(&app, contents).y > 100.0);
}

#[test]
fn a_finger_that_stops_a_fling_leaves_a_scroll_bar_seen_through_it() {
    for on_thumb in [false, true] {
        for wobble in [Vec2::ZERO, Vec2::new(0.0, 2.0), Vec2::new(0.0, 30.0)] {
            let case = format!("on the thumb: {on_thumb}, wobble: {wobble}");
            let (mut app, _, row) = fling_app();
            let (bar, thumb, contents, _) = bar_behind(&mut app);
            fling_gesture(
                &mut app,
                row,
                &steady_moves(5, Vec2::new(0.0, -5.0)),
                1,
                0.2,
            );
            let at = Vec2::new(0.0, 40.0);
            let under = [row, if on_thumb { thumb } else { bar }];
            finger_down(&mut app, &under, at);
            if wobble != Vec2::ZERO {
                finger_moves(&mut app, &under, at, at + wobble);
            }
            finger_up(&mut app, &under, at + wobble);
            assert_eq!(scroll_of(&app, contents).y, 100.0, "{case}");
            assert_bar_at_rest(&app, thumb, &case);
        }
    }
}

#[test]
fn a_second_finger_that_pans_an_area_leaves_the_drag_of_a_scroll_thumb_to_the_first() {
    let (mut app, area, row) = fling_app();
    let (bar, thumb, contents, _) = bar_behind(&mut app);
    let start = Vec2::ZERO;
    let held = Vec2::new(0.0, 10.0);
    finger_down(&mut app, &[thumb], start);
    finger_moves(&mut app, &[thumb], start, held);
    let before = scroll_of(&app, contents).y;
    assert!(before > 100.0);

    let under = [row, bar];
    let press = PointerAction::Press(PointerButton::Primary);
    numbered_finger(&mut app, 8, &under, held, press);
    assert_eq!(scroll_of(&app, contents).y, before);
    let end = held + Vec2::new(0.0, -40.0);
    let action = PointerAction::Move { delta: end - held };
    numbered_finger(&mut app, 8, &under, end, action);
    assert!(scroll_of(&app, area).y > 0.0);
    assert_eq!(scroll_of(&app, contents).y, before);
    let drag = app.world().get::<ScrollbarDragState>(thumb).unwrap();
    assert!(drag.dragging);
    assert!(app.world().get::<Pressed>(thumb).is_some());

    finger_moves(&mut app, &[thumb], held, Vec2::new(0.0, 20.0));
    assert!(scroll_of(&app, contents).y > before);
}

#[test]
fn a_second_finger_pages_no_track_of_a_bar_until_its_thumb_is_let_go() {
    let (mut app, _, row) = fling_app();
    let (bar, thumb, contents, _) = bar_behind(&mut app);
    let held = Vec2::new(0.0, 10.0);
    finger_down(&mut app, &[thumb], Vec2::ZERO);
    finger_moves(&mut app, &[thumb], Vec2::ZERO, held);
    let before = scroll_of(&app, contents).y;

    let at = Vec2::new(0.0, 40.0);
    let under = [row, bar];
    let press = PointerAction::Press(PointerButton::Primary);
    let release = PointerAction::Release(PointerButton::Primary);
    numbered_finger(&mut app, 8, &under, at, press);
    numbered_finger(&mut app, 8, &under, at, release);
    assert_eq!(scroll_of(&app, contents).y, before);

    finger_up(&mut app, &[thumb], held);
    numbered_finger(&mut app, 9, &under, at, press);
    assert!(scroll_of(&app, contents).y > before);
}

#[test]
fn a_slider_taken_by_a_fling_catch_stays_taken_after_a_tooltips_long_press() {
    for held in [false, true] {
        let case = format!("held for the tooltip: {held}");
        let (mut app, _, row) = fling_app();
        let (slider, _) = touch_slider(&mut app, Tooltip::new("tip"));
        fling_gesture(
            &mut app,
            row,
            &steady_moves(5, Vec2::new(0.0, -5.0)),
            1,
            0.2,
        );
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(100),
        ));
        let under = [row, slider];
        let at = Vec2::new(50.0, 0.0);
        finger_down(&mut app, &under, at);
        if held {
            hold_still(&mut app);
            assert_eq!(
                app.world_mut()
                    .query::<&TooltipPopup>()
                    .iter(app.world())
                    .count(),
                1
            );
        }
        let to = Vec2::new(-50.0, 0.0);
        finger_moves(&mut app, &under, at, to);
        assert_eq!(value_of_slider(&app, slider).to_bits(), 0, "{case}");
        assert!(!is_dragged(&app, slider), "{case}");
    }
}

/// A node whose contents fit, so it has nothing to scroll on any axis of `overflow`.
fn fitting_contents(app: &mut App, parent: Entity, overflow: Overflow) -> Entity {
    let area = scrolling_contents(app, Some(parent), overflow, Vec2::ZERO, 1.0);
    app.world_mut()
        .get_mut::<ComputedNode>(area)
        .unwrap()
        .content_size = Vec2::splat(100.0);
    area
}

#[test]
fn a_wheel_over_an_area_with_nothing_to_scroll_scrolls_the_area_around_it() {
    use bevy::input::mouse::MouseScrollUnit::Pixel;
    for overflow in [Overflow::scroll_y(), SCROLL_X, SCROLL_BOTH] {
        let mut app = wheel_app();
        let outer = scrolling_contents(&mut app, None, Overflow::scroll_y(), Vec2::ZERO, 1.0);
        let inner = fitting_contents(&mut app, outer, overflow);
        let target = target_at(&mut app, Some(inner), Vec2::ZERO, 1.0);
        hover(&mut app, &[(PointerId::Mouse, target)]);
        wheel(&mut app, Pixel, 0.0, -30.0);
        app.update();
        assert_eq!(scroll_of(&app, outer), Vec2::new(0.0, 30.0), "{overflow:?}");
        assert_eq!(scroll_of(&app, inner), Vec2::ZERO, "{overflow:?}");
    }
}

#[test]
fn an_overflowing_area_at_its_limit_keeps_the_wheel() {
    use bevy::input::mouse::MouseScrollUnit::Pixel;
    let mut app = wheel_app();
    let outer = scrolling_contents(&mut app, None, Overflow::scroll_y(), Vec2::ZERO, 1.0);
    let inner = scrolling_contents(
        &mut app,
        Some(outer),
        Overflow::scroll_y(),
        Vec2::new(0.0, 300.0),
        1.0,
    );
    hover(&mut app, &[(PointerId::Mouse, inner)]);
    wheel(&mut app, Pixel, 0.0, -30.0);
    app.update();
    assert_eq!(scroll_of(&app, inner), Vec2::new(0.0, 300.0));
    assert_eq!(scroll_of(&app, outer), Vec2::ZERO);
}

#[test]
fn a_finger_drag_over_an_area_with_nothing_to_scroll_pans_the_area_around_it() {
    for overflow in [Overflow::scroll_y(), SCROLL_X, SCROLL_BOTH] {
        let (mut app, outer, _) = fling_app();
        let inner = fitting_contents(&mut app, outer, overflow);
        let row = target_at(&mut app, Some(inner), Vec2::ZERO, 1.0);
        app.update();
        press_and_pan(&mut app, &[row]);
        assert_eq!(scroll_of(&app, outer), Vec2::new(0.0, 20.0), "{overflow:?}");
        assert_eq!(scroll_of(&app, inner), Vec2::ZERO, "{overflow:?}");
    }
}

#[test]
fn an_overflowing_area_at_its_limit_keeps_a_finger_drag() {
    let (mut app, outer, _) = fling_app();
    let inner = scrolling_contents(
        &mut app,
        Some(outer),
        Overflow::scroll_y(),
        Vec2::new(0.0, 300.0),
        1.0,
    );
    let row = target_at(&mut app, Some(inner), Vec2::ZERO, 1.0);
    app.update();
    press_and_pan(&mut app, &[row]);
    assert_eq!(scroll_of(&app, inner), Vec2::new(0.0, 300.0));
    assert_eq!(scroll_of(&app, outer), Vec2::ZERO);
}

#[derive(Resource, Default)]
struct LeftEvents(Vec<&'static str>);

fn left(app: &App) -> &[&'static str] {
    &app.world().get_resource::<LeftEvents>().unwrap().0
}

#[test]
fn a_mouse_resting_on_the_track_of_a_held_bar_stays_on_it_through_a_press() {
    let (mut app, _, _) = fling_app();
    let (bar, thumb, contents, _) = bar_behind(&mut app);
    app.init_resource::<LeftEvents>();
    app.world_mut()
        .entity_mut(bar)
        .insert(Hovered(false))
        .observe(|_: On<PointerOut>, mut left: ResMut<LeftEvents>| left.0.push("out"))
        .observe(|_: On<PointerLeave>, mut left: ResMut<LeftEvents>| left.0.push("leave"));
    let held = Vec2::new(0.0, 10.0);
    finger_down(&mut app, &[thumb], Vec2::ZERO);
    finger_moves(&mut app, &[thumb], Vec2::ZERO, held);

    let mouse = PointerId::Mouse;
    let at = Vec2::new(0.0, 40.0);
    let rest = PointerAction::Move { delta: Vec2::ZERO };
    real_input(&mut app, mouse, bar, at, rest);
    app.update();
    assert!(is_hovered(&app, bar));
    let before = scroll_of(&app, contents).y;

    let press = PointerAction::Press(PointerButton::Primary);
    real_input(&mut app, mouse, bar, at, press);
    assert_eq!(scroll_of(&app, contents).y, before);
    assert!(left(&app).is_empty());
    assert!(is_hovered(&app, bar));

    move_hover(&mut app, PointerId::Mouse, &[]);
    app.update();
    assert_eq!(left(&app), ["out", "leave"]);
}

#[test]
fn a_mouse_that_jumps_onto_the_track_of_a_held_bar_is_over_it_a_frame_later() {
    let (mut app, _, _) = fling_app();
    let (bar, thumb, contents, _) = bar_behind(&mut app);
    app.init_resource::<LeftEvents>();
    app.world_mut()
        .entity_mut(bar)
        .observe(|_: On<PointerOver>, mut seen: ResMut<LeftEvents>| seen.0.push("over"))
        .observe(|_: On<PointerEnter>, mut seen: ResMut<LeftEvents>| seen.0.push("enter"));
    finger_down(&mut app, &[thumb], Vec2::ZERO);
    finger_moves(&mut app, &[thumb], Vec2::ZERO, Vec2::new(0.0, 10.0));
    // The finger is over the bar already.
    app.world_mut()
        .get_resource_mut::<LeftEvents>()
        .unwrap()
        .0
        .clear();

    let mouse = PointerId::Mouse;
    let at = Vec2::new(0.0, 40.0);
    let rest = PointerAction::Move { delta: Vec2::ZERO };
    real_input(&mut app, mouse, contents, at, rest);
    let mut location = pointer_location();
    location.position = at;
    app.world_mut()
        .write_message(PointerInput::new(mouse, location, rest));
    let press = PointerAction::Press(PointerButton::Primary);
    real_input(&mut app, mouse, bar, at, press);
    assert!(left(&app).is_empty());
    app.update();
    assert_eq!(left(&app), ["enter", "over"]);
}

#[test]
fn a_held_scroll_thumb_stays_pressed_when_a_second_pointer_presses_it() {
    let finger = PointerId::Touch(1);
    for second in [PointerId::Touch(2), PointerId::Mouse] {
        let (mut app, _, thumb, _) = pointed_bar();
        let press = PointerAction::Press(PointerButton::Primary);
        let stay = PointerAction::Move { delta: Vec2::ZERO };
        let input = |app: &mut App, under: &[PointerId], pointer, action| {
            let under: Vec<_> = under.iter().map(|&under| (under, thumb)).collect();
            hover(app, &under);
            pointer_action(app, pointer, Vec2::ZERO, action);
        };
        input(&mut app, &[finger], finger, press);
        let held = background(&app, thumb);

        input(&mut app, &[finger, second], second, press);
        input(&mut app, &[finger, second], second, stay);
        assert_eq!(background(&app, thumb), held, "{second:?}");
        assert!(app.world().get::<Pressed>(thumb).is_some(), "{second:?}");
    }
}
