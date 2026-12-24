//! Scenario tests of `ScrollArea`.

use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_pluim::list::List;
use bevy_pluim::push_button::PushButton;
use bevy_pluim::scroll_area::{ScrollArea, ScrollContents};
use bevy_pluim::select::{Item, Selection};
use bevy_pluim::virtual_list::{RowHeight, VirtualList};
use bevy_stagecraft::{Scenario, Step, SyntheticInput, Target, resolve};

use crate::common::{spawn_camera_and_root, widgets_app};
use crate::widgets_setup::WidgetsSetup;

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

const INNER_HEIGHT: f32 = 150.0;

/// An outer area with a button and, below its view, an inner area that holds `contents`.
fn nested_areas(
    world: &mut World,
    contents: impl FnOnce(&mut ChildSpawner) + Send + Sync + 'static,
) {
    let root = spawn_camera_and_root(world);
    world.spawn((
        Node {
            width: px(240),
            height: px(200),
            ..default()
        },
        ScrollArea::bundle(
            move |contents_of_outer: &mut ChildSpawner| {
                let column = Node {
                    flex_direction: FlexDirection::Column,
                    flex_shrink: 0.0,
                    ..default()
                };
                contents_of_outer.spawn(column).with_children(|outer| {
                    outer.spawn(PushButton::from_label("First"));
                    outer.spawn(Node {
                        height: px(300),
                        ..default()
                    });
                    outer.spawn((
                        Node {
                            height: px(INNER_HEIGHT),
                            ..default()
                        },
                        ScrollArea::bundle(contents, true, false),
                    ));
                    outer.spawn(Node {
                        height: px(300),
                        ..default()
                    });
                });
            },
            true,
            false,
        ),
        ChildOf(root),
    ));
}

/// Asserts that the one node with a focus ring is inside the view of every area above it.
fn assert_the_ringed_node_is_in_view(app: &mut App, after: &str) {
    let world = app.world_mut();
    let ringed: Vec<Entity> = world
        .query::<(Entity, &Outline)>()
        .iter(world)
        .filter_map(|(entity, outline)| (outline.width != Val::ZERO).then_some(entity))
        .collect();
    assert_eq!(ringed.len(), 1, "after {after}: ringed nodes {ringed:?}");
    let ringed = ringed[0];
    let rect_of = |entity: Entity| {
        let computed = world.get::<ComputedNode>(entity).unwrap();
        let center = world.get::<UiGlobalTransform>(entity).unwrap().translation;
        Rect::from_center_size(center, computed.size())
    };
    let row = rect_of(ringed);
    let mut areas = 0;
    let mut current = ringed;
    while let Some(parent) = world.get::<ChildOf>(current) {
        current = parent.parent();
        if world.get::<ScrollContents>(current).is_none() {
            continue;
        }
        areas += 1;
        let view = rect_of(current);
        assert!(
            view.min.y <= row.min.y + 0.5 && row.max.y <= view.max.y + 0.5,
            "after {after}: {row:?} is not in the view {view:?} of area {areas}"
        );
    }
    assert_eq!(areas, 2, "after {after}");
}

fn press(app: &mut App, key: KeyCode) {
    let report = Scenario::new("press a key")
        .steps([Step::tap(key), Step::wait(3)])
        .run_in(app);
    assert!(report.passed(), "{:#?}", report.failures());
}

fn assert_keys_keep_the_row_in_view_of_both_areas(
    contents: impl FnOnce(&mut ChildSpawner) + Send + Sync + 'static,
) {
    let mut app = widgets_app();
    nested_areas(app.world_mut(), contents);
    for _ in 0..4 {
        app.update();
    }
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    assert_the_ringed_node_is_in_view(&mut app, "Tab to the list");
    for key in [KeyCode::End, KeyCode::Home, KeyCode::ArrowDown] {
        press(&mut app, key);
        assert_the_ringed_node_is_in_view(&mut app, &format!("{key:?}"));
    }
}

fn thirty_items() -> impl Bundle {
    Selection::builder()
        .zero_or_one()
        .build_with_items((0..30).map(|i| Item::new(i.to_string())))
}

#[test]
fn keys_in_a_list_in_a_nested_scroll_area_scroll_both_areas() {
    assert_keys_keep_the_row_in_view_of_both_areas(|inner| {
        inner.spawn((List, thirty_items()));
    });
}

#[test]
fn keys_in_a_virtual_list_in_a_nested_scroll_area_scroll_both_areas() {
    assert_keys_keep_the_row_in_view_of_both_areas(|inner| {
        inner.spawn((
            VirtualList::new(RowHeight::new(28.0).unwrap()),
            thirty_items(),
        ));
    });
}
