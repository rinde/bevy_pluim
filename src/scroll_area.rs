//! `ScrollArea`: scrollable contents with vertical and/or horizontal scroll bars.
//!
//! Built on the `bevy_ui_widgets` [`Scrollbar`]s.

mod bar_drag;
mod keys;
mod pan;
mod popup_bar;

use std::collections::HashSet;
use std::sync::Arc;

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::spawn::SpawnWith;
use bevy::ecs::system::SystemParam;
use bevy::ecs::template::TemplateContext;
use bevy::ecs::world::DeferredWorld;
use bevy::input::mouse::{MouseScrollPixelsPerLine, MouseScrollUnit, MouseWheel};
use bevy::picking::PickingSystems;
use bevy::picking::events::pointer_events;
use bevy::picking::hover::{HoverMap, Hovered};
use bevy::picking::pointer::PointerInput;
use bevy::prelude::*;
use bevy::scene::EmptySceneEffect;
use bevy::ui::{FixedNode, Pressed, UiSystems};
use bevy::ui_widgets::{
    ControlOrientation, ScrollIntoView, Scrollbar, ScrollbarDragState, ScrollbarThumb,
};

use crate::focus::{FOCUS_RING_REACH, HiddenDirty};
use crate::primary_press::HidesHits;
use crate::text_field::TextScroller;
use crate::theme::{Theme, ThemeColors, one_or_all};
use crate::{HoverLock, MouseEvent, MouseKind};

use bar_drag::{drop_taken_bar_drag, forget_bar_presses, remember_bar_presses};
use keys::{scroll_with_keys, sync_scroll_stops};

pub(crate) use pan::{DragTaken, Fling, OwnsTouchDrag, PansAround, TouchPans, step_flings};
use pan::{
    catch_flings, close_presses, fling_on_lift, forget_pointer, pan_with_finger, send_taken_drags,
};
pub(crate) use popup_bar::{PopupScrollBar, overlay_scroll_bar, popup_scroll_bar, scroll_stand_in};
use popup_bar::{
    place_popup_scroll_bars, theme_new_overlay_scroll_bars, theme_overlay_scroll_bars,
};

/// The shortest a scroll thumb gets on a track at least this long, so it can still be grabbed.
const MIN_THUMB_LENGTH: f32 = 24.0;

/// Registers the systems and observers of [`ScrollArea`].
#[derive(Copy, Clone, Debug)]
pub struct ScrollAreaPlugin;

impl Plugin for ScrollAreaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TouchPans>()
            .add_observer(scroll_into_view)
            .add_observer(scroll_rect_into_view)
            .add_observer(pan_with_finger)
            .add_observer(scroll_with_keys)
            .add_observer(forget_pointer)
            .add_observer(drop_taken_bar_drag)
            .add_systems(First, close_presses)
            .add_systems(
                PreUpdate,
                remember_bar_presses
                    .in_set(HidesHits)
                    .run_if(resource_exists::<Messages<PointerInput>>),
            )
            .add_systems(
                Last,
                forget_bar_presses.run_if(resource_exists::<Messages<PointerInput>>),
            )
            .add_systems(
                PreUpdate,
                (
                    send_taken_drags,
                    fling_on_lift.run_if(resource_exists::<Messages<PointerInput>>),
                )
                    .after(pointer_events)
                    .in_set(PickingSystems::Hover),
            )
            .add_systems(Update, update_scroll_position)
            .add_systems(Update, step_flings.run_if(any_with_component::<Fling>))
            .add_systems(
                Update,
                catch_flings
                    .before(step_flings)
                    .run_if(|pans: Res<TouchPans>| !pans.on_fling.is_empty()),
            )
            .add_systems(
                PostUpdate,
                (
                    refresh_changed_scroll_bars.before(UiSystems::Layout),
                    show_scroll_bars,
                    restyle_thumbs_on_drag_change,
                    place_popup_scroll_bars.before(UiSystems::Layout),
                ),
            )
            .init_resource::<HiddenDirty>()
            .add_systems(
                PostUpdate,
                sync_scroll_stops
                    .after(UiSystems::PostLayout)
                    .after(crate::focus::SyncTabStops),
            )
            .add_systems(
                Update,
                (
                    (|| None::<Entity>)
                        .pipe(theme_overlay_scroll_bars)
                        .run_if(resource_changed::<Theme>),
                    theme_new_overlay_scroll_bars,
                ),
            )
            .add_systems(
                Update,
                (|| None::<Entity>)
                    .pipe(theme_scroll_area)
                    .run_if(resource_changed::<Theme>),
            )
            .add_systems(
                Update,
                (|| None::<Entity>)
                    .pipe(clear_of_corners)
                    .run_if(resource_changed::<Theme>),
            )
            .register_type::<ClearOfCorners>()
            .register_type::<ScrollBar>()
            .register_type::<ScrollAreaRefs>();
    }
}

/// A node with scroll bars. Build one with [`ScrollArea::bundle`], or with [`ScrollArea::scene`]
/// in a `bsn!` scene.
#[derive(Component, Clone, Copy, Debug, Reflect)]
#[reflect(Component)]
#[require(
    Node::default(),
    Name::new("ScrollArea"),
    AccessibilityNode = AccessibilityNode::from(accesskit::Node::new(Role::ScrollView)),
)]
#[component(on_insert=Self::on_insert)]
pub struct ScrollArea;

impl ScrollArea {
    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let mut entity = world.entity_mut(context.entity);
        let Some(mut node) = entity.get_mut::<Node>() else {
            return;
        };

        node.display = Display::Grid;
        node.grid_template_columns =
            vec![RepeatedGridTrack::flex(1, 1.), RepeatedGridTrack::auto(1)];
        node.grid_template_rows = vec![RepeatedGridTrack::flex(1, 1.), RepeatedGridTrack::auto(1)];
    }
}

/// Opt-in that gives a [`ScrollArea`] a bottom margin of the card's corner radius
/// (`Theme::panel_radius`), so its square clip stays inside a rounded
/// [`Card`](crate::card::Card).
#[derive(Component, Clone, Copy, Debug, Default, Reflect)]
#[reflect(Component)]
#[component(on_add=Self::on_add, on_remove=Self::on_remove)]
pub struct ClearOfCorners;

impl ClearOfCorners {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(clear_of_corners, Some(context.entity));
    }

    fn on_remove(mut world: DeferredWorld, context: HookContext) {
        if let Some(mut node) = world.get_mut::<Node>(context.entity) {
            node.margin.bottom = Val::ZERO;
        }
    }
}

fn clear_of_corners(
    area: In<Option<Entity>>,
    theme: Res<Theme>,
    mut areas: Query<&mut Node, With<ClearOfCorners>>,
) {
    for mut node in one_or_all(&mut areas, area.0) {
        if node.margin.bottom != theme.panel_radius {
            node.margin.bottom = theme.panel_radius;
        }
    }
}

/// Marks the node holding the scrolled contents of a [`ScrollArea`].
#[derive(Component, Clone, Copy, Debug, Reflect)]
#[reflect(Component)]
#[require(keys::Overflowed)]
pub struct ScrollContents;

#[derive(Component, Clone, Copy, Debug, Reflect)]
struct ScrollAreaRefs {
    v_scrollbar: Option<Entity>,
    h_scrollbar: Option<Entity>,
}

impl ScrollArea {
    /// A scroll area whose contents are spawned by `contents_spawner`.
    ///
    /// `v_scroll` and `h_scroll` enable scrolling (and a scroll bar) on that axis.
    pub fn bundle<F>(contents_spawner: F, v_scroll: bool, h_scroll: bool) -> impl Bundle
    where
        F: FnOnce(&mut ChildSpawner) + Send + Sync + 'static,
    {
        let overflow = Overflow {
            x: if h_scroll {
                OverflowAxis::Scroll
            } else {
                OverflowAxis::Hidden
            },
            y: if v_scroll {
                OverflowAxis::Scroll
            } else {
                OverflowAxis::Hidden
            },
        };
        (
            Self,
            Children::spawn(SpawnWith(move |s: &mut ChildSpawner| {
                let contents_ref = s
                    .spawn((
                        ScrollContents,
                        Children::spawn(SpawnWith(contents_spawner)),
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            overflow,
                            // Explicit: auto-placement misplaces a bar when the other is absent.
                            grid_row: GridPlacement::start(1),
                            grid_column: GridPlacement::start(1),
                            // Not `Stretch`: it leaves the maximum scroll 2 px short.
                            align_items: AlignItems::FlexStart,
                            // Room for the focus ring of an edge child.
                            padding: UiRect::all(Val::Px(FOCUS_RING_REACH)),
                            ..default()
                        },
                    ))
                    .id();

                let mut spawn_bar = |orientation| {
                    s.spawn((
                        ScrollBar,
                        Scrollbar::new(contents_ref, orientation, MIN_THUMB_LENGTH),
                    ))
                    .id()
                };
                let refs = ScrollAreaRefs {
                    v_scrollbar: v_scroll.then(|| spawn_bar(ControlOrientation::Vertical)),
                    h_scrollbar: h_scroll.then(|| spawn_bar(ControlOrientation::Horizontal)),
                };
                s.world_mut().entity_mut(contents_ref).insert(refs);
                s.world_mut()
                    .commands()
                    .run_system_cached_with(theme_scroll_area, Some(contents_ref));
            })),
        )
    }

    /// A scroll area for a `bsn!` scene, whose contents the scene list `contents()` makes.
    ///
    /// The factory runs for every build, so clone what the contents capture inside it:
    ///
    /// ```ignore
    /// ScrollArea::scene(move || bsn_list! { @squares(icon.clone()) }, true, false)
    /// ```
    pub fn scene<L: SceneList>(
        contents: impl Fn() -> L + Send + Sync + 'static,
        v_scroll: bool,
        h_scroll: bool,
    ) -> impl Scene {
        let contents = Arc::new(contents);
        bsn! {
            template(move |context| {
                let contents = Arc::clone(&contents);
                Ok(insert_after_scene(context, Self::bundle(
                    move |parent: &mut ChildSpawner| {
                        let target = parent.target_entity();
                        parent
                            .world_mut()
                            .entity_mut(target)
                            .queue_spawn_related_scenes::<Children>(contents());
                    },
                    v_scroll,
                    h_scroll,
                )))
            })
        }
    }
}

/// Inserts `bundle` once the scene has been applied, so the scene's own `Node` does not
/// overwrite what the area's hooks set.
fn insert_after_scene(context: &mut TemplateContext, bundle: impl Bundle) -> EmptySceneEffect {
    let entity = context.entity.id();
    context.entity.world_scope(|world| {
        world.commands().entity(entity).insert(bundle);
    });
    EmptySceneEffect
}

/// Marks a scroll bar of a [`ScrollArea`]. It needs a [`Scrollbar`] on the same entity, whose
/// `orientation` gives the axis.
#[derive(Component, Clone, Copy, Debug, Default, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert)]
#[require(
    Node::default(),
    Visibility::Inherited,
    Name::new("ScrollBar"),
    OwnsTouchDrag
)]
pub struct ScrollBar;

impl ScrollBar {
    /// Queues the thumb setup as one idempotent command: two inserts still leave one thumb.
    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let bar = context.entity;
        let orientation = world
            .get::<Scrollbar>(bar)
            .map(|scrollbar| scrollbar.orientation);
        if let (Some(orientation), Some(mut node)) = (orientation, world.get_mut::<Node>(bar)) {
            place(&mut node, orientation);
        }
        world.commands().queue(move |world: &mut World| {
            let has_thumb = world.get::<Children>(bar).is_some_and(|children| {
                children
                    .iter()
                    .any(|child| world.get::<ScrollThumb>(child).is_some())
            });
            if !has_thumb && world.get_entity(bar).is_ok() {
                world
                    .spawn((ScrollThumb, ChildOf(bar)))
                    .observe(handle_hover);
            }
        });
    }
}

/// Puts a bar in the grid cell of its axis: the vertical bar right of the contents, the
/// horizontal bar below them, whichever bars the area has.
fn place(node: &mut Node, orientation: ControlOrientation) {
    let (row, column) = match orientation {
        ControlOrientation::Horizontal => (2, 1),
        ControlOrientation::Vertical => (1, 2),
    };
    node.grid_row = GridPlacement::start(row);
    node.grid_column = GridPlacement::start(column);
}

/// Sets the thickness of a bar across its axis.
const fn size_bar(node: &mut Node, orientation: ControlOrientation, thickness: Val) {
    match orientation {
        ControlOrientation::Horizontal => {
            node.height = thickness;
            node.width = Val::Auto;
        }
        ControlOrientation::Vertical => {
            node.width = thickness;
            node.height = Val::Auto;
        }
    }
}

/// Places and sizes a bar again when its [`Scrollbar`]'s orientation was changed.
fn refresh_changed_scroll_bars(
    theme: Res<Theme>,
    mut bars: Query<(&Scrollbar, &mut Node), (With<ScrollBar>, Changed<Scrollbar>)>,
) {
    for (scrollbar, mut node) in &mut bars {
        let mut placed = node.clone();
        place(&mut placed, scrollbar.orientation);
        size_bar(&mut placed, scrollbar.orientation, theme.scroll_bar_width);
        node.set_if_neq(placed);
    }
}

/// The thumb of a [`ScrollBar`].
#[derive(Component, Clone, Copy, Debug)]
#[require(ScrollbarThumb, Hovered, Pickable::default(), Name::new("ScrollThumb"))]
struct ScrollThumb;

/// The thumb's background for a state; shared by the pointer handler, the drag restyle and the theme system.
const fn thumb_background(colors: &ThemeColors, hovered: bool, pressed: bool) -> Color {
    if pressed {
        colors.pressed_background
    } else if hovered {
        colors.hovered_item
    } else {
        colors.scroll_thumb_background
    }
}

fn handle_hover(
    trigger: On<MouseEvent>,
    mut query: Query<(
        &mut BackgroundColor,
        Option<&ScrollbarDragState>,
        Has<Pressed>,
        &Hovered,
    )>,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    mut commands: Commands,
) {
    let kind = trigger.event().kind;
    if matches!(
        kind,
        MouseKind::Click(_) | MouseKind::Drag { .. } | MouseKind::DragEnd(_)
    ) || kind.of_another_button()
    {
        return;
    }
    let thumb = trigger.event().event_target();
    let Ok((mut background, drag, held, &under_mouse)) = query.get_mut(thumb) else {
        return;
    };
    let hovered = trigger.event().hovered_over(&hover_lock, under_mouse);
    let dragging = drag.is_some_and(|drag| drag.dragging);
    // The event's own hover: a resting mouse must not keep a finger's thumb pressed.
    let returned = dragging && matches!(kind, MouseKind::Over) && trigger.event().hovered();
    let pressed = trigger.event().pressed_while(held) || returned;
    if pressed {
        commands.entity(thumb).insert(Pressed);
    } else {
        commands.entity(thumb).remove::<Pressed>();
    }
    *background = BackgroundColor(thumb_background(theme.colors(), hovered, pressed));
}

/// Restyles a thumb whose drag started or ended; a drag ending off the thumb sends it no release.
fn restyle_thumbs_on_drag_change(
    mut thumbs: Query<
        (
            &ScrollbarDragState,
            &Hovered,
            &mut BackgroundColor,
            Has<Pressed>,
        ),
        (With<ScrollThumb>, Changed<ScrollbarDragState>),
    >,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
) {
    for (drag, hovered, mut background, pressed) in &mut thumbs {
        let color = thumb_background(
            theme.colors(),
            hover_lock.hovered(*hovered),
            pressed || drag.dragging,
        );
        background.set_if_neq(BackgroundColor(color));
    }
}

/// Asks the areas around `entity` to show `rect`, in logical window pixels, as if it were a part
/// of `entity`: for something with no node of its own.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub(crate) struct ScrollRectIntoView {
    pub(crate) entity: Entity,
    pub(crate) rect: Rect,
}

/// The unclamped scroll position that shows `start..end` in a view `view` long, along one axis.
///
/// `None` while `scroll` can stay: `start..end` is inside the view or spans all of it. `pixel` is
/// the logical length of a physical pixel.
pub(crate) fn scroll_to_show(
    start: f32,
    end: f32,
    scroll: f32,
    view: f32,
    pixel: f32,
) -> Option<f32> {
    let view_end = scroll + view;
    // Layout rounds to physical pixels: an edge less than one inside the view still spans it.
    if start < scroll && end < view_end - pixel {
        Some(start.max(end - view))
    } else if start > scroll + pixel && end > view_end {
        Some(start.min(end - view))
    } else {
        None
    }
}

/// The nodes a scroll-into-view reads and moves.
#[derive(SystemParam)]
struct Scrollers<'w, 's> {
    nodes: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform)>,
    parents: Query<'w, 's, &'static ChildOf>,
    fixed_nodes: Query<'w, 's, (), With<FixedNode>>,
    contents: Query<
        'w,
        's,
        (&'static mut ScrollPosition, &'static Node),
        Or<(With<ScrollContents>, With<FixedNode>)>,
    >,
}

impl Scrollers<'_, '_> {
    /// The window rect of a laid-out `entity`, in logical pixels.
    fn rect_of(&self, entity: Entity) -> Option<Rect> {
        let (computed, transform) = self.nodes.get(entity).ok()?;
        let scale = computed.inverse_scale_factor();
        Some(Rect::from_center_size(
            transform.translation * scale,
            computed.size() * scale,
        ))
    }

    /// `rect` cut to what `area` shows of it, along the axes `area` scrolls.
    fn clip(&self, area: Entity, mut rect: Rect) -> Rect {
        let (Ok((_, node)), Some(view)) = (self.contents.get(area), self.rect_of(area)) else {
            return rect;
        };
        if node.overflow.x == OverflowAxis::Scroll {
            rect.min.x = rect.min.x.clamp(view.min.x, view.max.x);
            rect.max.x = rect.max.x.clamp(view.min.x, view.max.x);
        }
        if node.overflow.y == OverflowAxis::Scroll {
            rect.min.y = rect.min.y.clamp(view.min.y, view.max.y);
            rect.max.y = rect.max.y.clamp(view.min.y, view.max.y);
        }
        rect
    }

    /// Scrolls every area above `from`, innermost first, to show `rect`, up to the first
    /// [`FixedNode`]. Returns whether there was one to scroll.
    fn show(&mut self, from: Entity, mut rect: Rect) -> bool {
        let mut found = false;
        let mut current = from;
        while let Ok(area) = self.parents.get(current).map(ChildOf::parent) {
            current = area;
            if !self.contents.contains(area) {
                continue;
            }
            let (Some(view), Ok((computed, _))) = (self.rect_of(area), self.nodes.get(area)) else {
                break;
            };
            let max = max_scroll(computed);
            let pixel = computed.inverse_scale_factor();
            let fixed = self.fixed_nodes.contains(area);
            let Ok((mut scroll_position, node)) = self.contents.get_mut(area) else {
                break;
            };
            let scrolls_x = node.overflow.x == OverflowAxis::Scroll;
            let scrolls_y = node.overflow.y == OverflowAxis::Scroll;
            if fixed && !scrolls_x && !scrolls_y {
                break;
            }
            found = true;

            let before = scroll_position.0;
            // The rect's position already includes the current scroll position.
            let local_top_left = rect.min - view.min + before;
            let local_bottom_right = rect.max - view.min + before;
            let size = view.size();
            let mut after = before;
            if scrolls_x
                && let Some(x) = scroll_to_show(
                    local_top_left.x,
                    local_bottom_right.x,
                    before.x,
                    size.x,
                    pixel,
                )
            {
                after.x = x.clamp(0.0, max.x);
            }
            if scrolls_y
                && let Some(y) = scroll_to_show(
                    local_top_left.y,
                    local_bottom_right.y,
                    before.y,
                    size.y,
                    pixel,
                )
            {
                after.y = y.clamp(0.0, max.y);
            }
            // Write only a position that moves: a spurious change closes a combo in an ancestor.
            if after != before {
                scroll_position.0 = after;
                rect.min -= after - before;
                rect.max -= after - before;
            }
            // A popup is placed in the window, not in the contents of the areas around it.
            if fixed {
                break;
            }
            rect = self.clip(area, rect);
        }
        found
    }
}

/// Scrolls every [`ScrollContents`] around an entity just far enough to show it and its focus
/// ring.
///
/// Answers [`ScrollIntoView`]. An entity in a [`FixedNode`] scrolls that popup or nothing, never
/// the area around it.
fn scroll_into_view(mut event: On<ScrollIntoView>, mut scrollers: Scrollers) {
    let target = event.entity;
    // A popup is placed in the window, not in the contents of the area it is a child of.
    if scrollers.fixed_nodes.contains(target) {
        return;
    }
    let Some(rect) = scrollers.rect_of(target) else {
        return;
    };
    if scrollers.show(target, rect.inflate(FOCUS_RING_REACH)) {
        event.propagate(false);
    }
}

/// Answers [`ScrollRectIntoView`].
fn scroll_rect_into_view(event: On<ScrollRectIntoView>, mut scrollers: Scrollers) {
    if !scrollers.fixed_nodes.contains(event.entity) {
        scrollers.show(event.entity, event.rect);
    }
}

/// Scrolls the nodes under the pointer by the mouse wheel.
///
/// Moves any [`ScrollPosition`] under the pointer, not only a [`ScrollContents`], and the text of
/// a multi-line field that has more than it shows. Nested areas scroll only the innermost with
/// somewhere to scroll, even at its limit; fixed nodes stop the ancestor search.
pub(crate) fn update_scroll_position(
    mut mouse_wheel_events: MessageReader<MouseWheel>,
    pixels_per_line: Option<Res<MouseScrollPixelsPerLine>>,
    hover_map: Res<HoverMap>,
    mut scrolled_node_query: Query<(&mut ScrollPosition, &ComputedNode, &Node)>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    hierarchy: Query<(Option<&ChildOf>, Has<FixedNode>)>,
    flinging: Query<(), With<Fling>>,
    mut commands: Commands,
    mut scratch: Local<WheelScratch>,
    mut texts: TextScroller,
) {
    if mouse_wheel_events.is_empty() {
        return;
    }
    let WheelScratch {
        targets,
        outer_targets,
        resolved,
    } = &mut *scratch;
    resolved.clear();
    for pointer_map in hover_map.values() {
        targets.clear();
        for entity in pointer_map.keys() {
            let mut current = Some(*entity);
            while let Some(entity) = current {
                if texts.overflows(entity)
                    || scrolled_node_query
                        .get(entity)
                        .is_ok_and(|(_, computed, node)| scroll_room(node, computed).any())
                {
                    targets.insert(entity);
                    break;
                }
                let Ok((parent, fixed)) = hierarchy.get(entity) else {
                    break;
                };
                if fixed {
                    break;
                }
                current = parent.map(ChildOf::parent);
            }
        }
        outer_targets.clear();
        for &target in targets.iter() {
            let mut current = hierarchy.get(target).ok().and_then(|(parent, fixed)| {
                if fixed {
                    None
                } else {
                    parent.map(ChildOf::parent)
                }
            });
            while let Some(entity) = current {
                if targets.contains(&entity) {
                    outer_targets.insert(entity);
                }
                let Ok((parent, fixed)) = hierarchy.get(entity) else {
                    break;
                };
                if fixed {
                    break;
                }
                current = parent.map(ChildOf::parent);
            }
        }
        resolved.extend(targets.difference(outer_targets).copied());
    }

    let ctrl = keyboard_input.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let shift = keyboard_input.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let pixels_per_line = pixels_per_line.map_or_else(default, |pixels| *pixels);
    for mouse_wheel_event in mouse_wheel_events.read() {
        let (mut dx, mut dy) = match mouse_wheel_event.unit {
            MouseScrollUnit::Line => (
                mouse_wheel_event.x * pixels_per_line,
                mouse_wheel_event.y * pixels_per_line,
            ),
            MouseScrollUnit::Pixel => (mouse_wheel_event.x, mouse_wheel_event.y),
        };

        // macOS turns a Shift+wheel sideways itself: swapping that again would undo it.
        if ctrl || (shift && dx == 0.0) {
            std::mem::swap(&mut dx, &mut dy);
        }

        for entity in resolved.iter() {
            if texts.overflows(*entity) {
                if flinging.contains(*entity) {
                    commands.entity(*entity).try_remove::<Fling>();
                }
                texts.scroll(*entity, Vec2::new(0.0, -dy));
                continue;
            }
            let Ok((mut scroll_position, computed, node)) = scrolled_node_query.get_mut(*entity)
            else {
                continue;
            };
            // A mouse wheel only turns vertically: sideways-only areas take it as horizontal.
            let dx = if dx == 0.0 && node.overflow.y != OverflowAxis::Scroll {
                dy
            } else {
                dx
            };
            if flinging.contains(*entity) {
                commands.entity(*entity).try_remove::<Fling>();
            }
            scroll_by(&mut scroll_position, computed, node, dx, dy);
        }
    }
}

/// Scrolls `scroll_position` by `(-dx, -dy)` logical pixels along the axes `node` scrolls,
/// clamped to the overflow.
///
/// Write only a position that moves: a spurious change closes a combo in an ancestor.
fn scroll_by(
    scroll_position: &mut Mut<ScrollPosition>,
    computed: &ComputedNode,
    node: &Node,
    dx: f32,
    dy: f32,
) {
    let overflow = max_scroll(computed);
    let new_x = (node.overflow.x == OverflowAxis::Scroll)
        .then(|| (scroll_position.x - dx).clamp(0.0, overflow.x));
    let new_y = (node.overflow.y == OverflowAxis::Scroll)
        .then(|| (scroll_position.y - dy).clamp(0.0, overflow.y));
    if new_x.is_some_and(|x| x.to_bits() != scroll_position.x.to_bits())
        || new_y.is_some_and(|y| y.to_bits() != scroll_position.y.to_bits())
    {
        if let Some(x) = new_x {
            scroll_position.x = x;
        }
        if let Some(y) = new_y {
            scroll_position.y = y;
        }
    }
}

/// The axes `node` scrolls and has somewhere to go on. A node with none passes the wheel and
/// a finger on to the area around it.
fn scroll_room(node: &Node, computed: &ComputedNode) -> BVec2 {
    let scrolls = BVec2::new(
        node.overflow.x == OverflowAxis::Scroll,
        node.overflow.y == OverflowAxis::Scroll,
    );
    scrolls & max_scroll(computed).cmpgt(Vec2::ZERO)
}

/// The largest scroll position of `computed` that layout allows, in logical pixels.
// `content_size` omits the borders: dropping them here stops short of the end.
pub(crate) fn max_scroll(computed: &ComputedNode) -> Vec2 {
    (overflow(computed) * computed.inverse_scale_factor()).max(Vec2::ZERO)
}

/// How far the contents run past `computed` inside its borders, in physical pixels; negative
/// while they fit.
fn overflow(computed: &ComputedNode) -> Vec2 {
    let size = computed.size();
    let border = computed.border.min_inset + computed.border.max_inset;
    computed.content_size() + computed.scrollbar_size.min(size) + border - size
}

/// Buffers [`update_scroll_position`] keeps between frames.
#[derive(Default)]
pub(crate) struct WheelScratch {
    targets: HashSet<Entity>,
    outer_targets: HashSet<Entity>,
    resolved: Vec<Entity>,
}

/// Hides a scroll bar while the contents fit along its axis.
fn show_scroll_bars(
    scroll_contents: Query<(Ref<ComputedNode>, &ScrollAreaRefs)>,
    mut scroll_bars: Query<(Ref<Scrollbar>, &mut Visibility), With<ScrollBar>>,
) {
    for (contents, refs) in scroll_contents {
        let axis = |orientation| match orientation {
            ControlOrientation::Horizontal => (contents.size().x, contents.content_size().x),
            ControlOrientation::Vertical => (contents.size().y, contents.content_size().y),
        };
        // Plain `size()` matches the `Scrollbar`'s visible length: `scrollbar_size` is zero here.
        for bar in [refs.h_scrollbar, refs.v_scrollbar].into_iter().flatten() {
            let Ok((scrollbar, mut visibility)) = scroll_bars.get_mut(bar) else {
                continue;
            };
            if !contents.is_changed() && !scrollbar.is_changed() {
                continue;
            }
            let (visible_length, contents_length) = axis(scrollbar.orientation);
            if visible_length < f32::EPSILON {
                continue;
            }
            visibility.set_if_neq(if visible_length >= contents_length {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            });
        }
    }
}

fn theme_scroll_area(
    scroll_area_ref: In<Option<Entity>>,
    theme: Res<Theme>,
    mut scroll_contents: Query<(&mut BackgroundColor, &ScrollAreaRefs), With<ScrollContents>>,
    mut scroll_bars: Query<
        (
            &Scrollbar,
            &mut Node,
            &mut BackgroundColor,
            Option<&Children>,
        ),
        (With<ScrollBar>, Without<ScrollContents>),
    >,
    mut scroll_thumbs: Query<ThumbData, ThumbFilter>,
    hover_lock: Res<HoverLock>,
) {
    for (mut background_color, refs) in one_or_all(&mut scroll_contents, scroll_area_ref.0) {
        background_color.0 = theme.colors().background_primary;
        for entity in [refs.v_scrollbar, refs.h_scrollbar].into_iter().flatten() {
            let Ok((scrollbar, mut sb_node, mut sb_background_color, children)) =
                scroll_bars.get_mut(entity)
            else {
                continue;
            };

            theme_bar(
                &theme,
                scrollbar,
                &mut sb_node,
                &mut sb_background_color,
                children,
                &mut scroll_thumbs,
                &hover_lock,
            );
        }
    }
}

type ThumbData = (
    &'static mut ScrollbarThumb,
    &'static mut BackgroundColor,
    &'static mut BorderColor,
    &'static Hovered,
    Has<Pressed>,
    Option<&'static ScrollbarDragState>,
);
type ThumbFilter = (
    With<ScrollThumb>,
    Without<ScrollContents>,
    Without<ScrollBar>,
);

/// Themes one scroll bar and its marked thumb.
fn theme_bar(
    theme: &Theme,
    scrollbar: &Scrollbar,
    node: &mut Mut<Node>,
    background: &mut BackgroundColor,
    children: Option<&Children>,
    thumbs: &mut Query<ThumbData, ThumbFilter>,
    hover_lock: &HoverLock,
) {
    let mut wanted = node.clone();
    size_bar(&mut wanted, scrollbar.orientation, theme.scroll_bar_width);
    wanted.border_radius = BorderRadius::all(theme.control_radius);
    node.set_if_neq(wanted);
    background.0 = theme.colors().background_secondary;

    for thumb_entity in children.into_iter().flatten() {
        let Ok((mut thumb, mut thumb_color, mut thumb_border, hovered, pressed, drag)) =
            thumbs.get_mut(*thumb_entity)
        else {
            continue;
        };
        thumb_color.0 = thumb_background(
            theme.colors(),
            hover_lock.hovered(*hovered),
            pressed || drag.is_some_and(|drag| drag.dragging),
        );
        thumb.border_radius = BorderRadius::all(theme.control_radius);
        thumb_border.set_all(theme.colors().border);
    }
}

#[cfg(test)]
mod tests {
    use super::scroll_to_show;

    #[test]
    fn a_target_longer_than_the_view_is_aligned_by_its_nearest_edge() {
        for (start, end, wanted) in [
            (-50.0, 150.0, 50.0),
            (150.0, 450.0, 150.0),
            (-300.0, -100.0, -200.0),
            (300.0, 600.0, 300.0),
        ] {
            let position = scroll_to_show(start, end, 100.0, 100.0, 1.0);
            assert_eq!(position, Some(wanted), "{start}..{end}");
        }
    }
}
