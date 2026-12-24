//! Scenario tests of `ScrollArea`.

use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, InteractionDisabled, UiGlobalTransform};
use bevy_pluim::label::Label;
use bevy_pluim::list::List;
use bevy_pluim::modal::{Modal, ModalRefs};
use bevy_pluim::panel::{Panel, PanelRefs};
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

fn focused(app: &App) -> Option<Entity> {
    app.world().get_resource::<InputFocus>().unwrap().get()
}

/// A panel whose body, `rows` rows of 50 px, is at most 200 px high.
fn keyboard_panel(rows: usize) -> (App, PanelRefs) {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let panel = app
        .world_mut()
        .spawn((
            Panel::new("Terms").with_max_body_height(200.0).unwrap(),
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
    settle(&mut app);
    (app, refs)
}

fn settle(app: &mut App) {
    for _ in 0..6 {
        app.update();
    }
}

fn scroll_of(app: &App, area: Entity) -> Vec2 {
    let contents = app.world().get::<Children>(area).unwrap()[0];
    app.world().get::<ScrollPosition>(contents).unwrap().0
}

#[test]
fn tab_reaches_a_panel_body_with_nothing_focusable_and_the_keys_scroll_it() {
    let (mut app, refs) = keyboard_panel(10);
    let area = refs.scroll_area();

    press(&mut app, KeyCode::Tab);

    assert_eq!(focused(&app), Some(area));
    assert!(app.world().get::<Outline>(area).is_some(), "no focus ring");

    press(&mut app, KeyCode::ArrowDown);
    assert!((scroll_of(&app, area).y - 100.0).abs() < 0.5);
    press(&mut app, KeyCode::ArrowUp);
    assert!(scroll_of(&app, area).y.abs() < 0.5);
    press(&mut app, KeyCode::PageDown);
    assert!((scroll_of(&app, area).y - 200.0).abs() < 1.5);
    press(&mut app, KeyCode::PageUp);
    assert!(scroll_of(&app, area).y.abs() < 0.5);
    press(&mut app, KeyCode::End);
    assert!((scroll_of(&app, area).y - 306.0).abs() < 1.5);
    press(&mut app, KeyCode::Home);
    assert!(scroll_of(&app, area).y.abs() < 0.5);
}

#[test]
fn a_panel_body_that_fits_or_holds_something_focusable_is_no_tab_stop() {
    let (app, refs) = keyboard_panel(2);
    assert!(app.world().get::<TabIndex>(refs.scroll_area()).is_none());

    let (mut app, refs) = keyboard_panel(10);
    assert!(app.world().get::<TabIndex>(refs.scroll_area()).is_some());
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("Accept"), ChildOf(refs.body())))
        .id();
    settle(&mut app);
    assert!(app.world().get::<TabIndex>(refs.scroll_area()).is_none());

    app.world_mut()
        .entity_mut(button)
        .insert(InteractionDisabled);
    settle(&mut app);
    assert!(app.world().get::<TabIndex>(refs.scroll_area()).is_some());

    app.world_mut()
        .entity_mut(button)
        .remove::<InteractionDisabled>();
    settle(&mut app);
    assert!(app.world().get::<TabIndex>(refs.scroll_area()).is_none());

    app.world_mut().entity_mut(button).despawn();
    settle(&mut app);
    assert!(app.world().get::<TabIndex>(refs.scroll_area()).is_some());
}

#[test]
fn a_disabled_overflowing_body_is_not_made_a_tab_stop_over_and_over() {
    #[derive(Resource, Default)]
    struct Added(usize);

    let (mut app, refs) = keyboard_panel(10);
    let area = refs.scroll_area();
    app.init_resource::<Added>();
    app.world_mut()
        .entity_mut(area)
        .observe(|_: On<Add<TabIndex>>, mut added: ResMut<Added>| added.0 += 1)
        .insert(InteractionDisabled);
    settle(&mut app);

    assert!(app.world().get::<TabIndex>(area).is_none());
    assert_eq!(app.world().get_resource::<Added>().unwrap().0, 0);
}

#[test]
fn a_focused_area_that_stops_overflowing_is_a_stop_until_the_focus_leaves() {
    let (mut app, refs) = keyboard_panel(10);
    let area = refs.scroll_area();
    press(&mut app, KeyCode::Tab);
    let rows: Vec<Entity> = app.world().get::<Children>(refs.body()).unwrap().to_vec();
    for row in rows.into_iter().skip(1) {
        app.world_mut().entity_mut(row).despawn();
    }
    settle(&mut app);
    assert!(app.world().get::<TabIndex>(area).is_some());

    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .clear();
    settle(&mut app);

    assert!(app.world().get::<TabIndex>(area).is_none());
    assert!(app.world().get::<Outline>(area).is_none());
}

#[test]
fn the_keys_scroll_the_body_of_a_modal_that_holds_only_text() {
    let mut app = widgets_app();
    let root = spawn_camera_and_root(app.world_mut());
    let panel = Panel::new("Terms").with_max_body_height(100.0).unwrap();
    let modal = app
        .world_mut()
        .spawn((Modal::new(panel), ChildOf(root)))
        .id();
    settle(&mut app);
    let panel = app.world().get::<ModalRefs>(modal).unwrap().panel();
    let refs = *app.world().get::<PanelRefs>(panel).unwrap();
    app.world_mut().spawn((
        Label::regular("A line of text.\n".repeat(20)),
        ChildOf(refs.body()),
    ));
    settle(&mut app);

    press(&mut app, KeyCode::Tab);
    assert_eq!(focused(&app), Some(refs.scroll_area()));
    press(&mut app, KeyCode::End);

    assert!(scroll_of(&app, refs.scroll_area()).y > 100.0);
}

#[test]
fn scrolling_alone_does_not_look_inside_an_area_again() {
    let (mut app, refs) = keyboard_panel(10);
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("Accept"), ChildOf(refs.body())))
        .id();
    settle(&mut app);
    assert!(app.world().get::<TabIndex>(refs.scroll_area()).is_none());
    // Unseen by change detection, so only another look inside would find it.
    app.world_mut()
        .get_mut::<TabIndex>(button)
        .unwrap()
        .bypass_change_detection()
        .0 = -1;

    let contents = app.world().get::<Children>(refs.scroll_area()).unwrap()[0];
    app.world_mut()
        .get_mut::<ScrollPosition>(contents)
        .unwrap()
        .0
        .y = 50.0;
    settle(&mut app);

    assert!(app.world().get::<TabIndex>(refs.scroll_area()).is_none());
}

#[test]
fn a_key_keeps_the_sideways_scroll_of_a_wider_virtual_list_at_a_fractional_ui_scale() {
    // Rounding leaves the list's edge inside the view: its end at 1.1, its start at 1.5.
    for scale in [1.1, 1.5] {
        let mut app = widgets_app();
        app.insert_resource(UiScale(scale));
        let root = spawn_camera_and_root(app.world_mut());
        let holder = app
            .world_mut()
            .spawn((
                Node {
                    width: px(200),
                    height: px(150),
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                ChildOf(root),
            ))
            .id();
        let area = app
            .world_mut()
            .spawn((
                ScrollArea::bundle(
                    |contents: &mut ChildSpawner| {
                        contents
                            .spawn(Node {
                                width: px(600),
                                flex_shrink: 0.0,
                                flex_direction: FlexDirection::Column,
                                ..default()
                            })
                            .with_child((
                                VirtualList::new(RowHeight::new(28.0).unwrap()),
                                thirty_items(),
                            ));
                    },
                    true,
                    true,
                ),
                ChildOf(holder),
            ))
            .id();
        settle(&mut app);
        press(&mut app, KeyCode::Tab);
        let contents = app.world().get::<Children>(area).unwrap()[0];
        let node = app.world().get::<ComputedNode>(contents).unwrap();
        let end = (node.content_size().x - node.size().x) * node.inverse_scale_factor();
        assert!(end > 300.0, "scale {scale}: nothing to scroll sideways");
        for x in [0.0, end] {
            app.world_mut()
                .get_mut::<ScrollPosition>(contents)
                .unwrap()
                .0
                .x = x;
            settle(&mut app);
            press(&mut app, KeyCode::ArrowDown);
            assert_eq!(scroll_of(&app, area).x, x, "scale {scale}");
        }
    }
}
