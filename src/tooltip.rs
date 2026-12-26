//! `Tooltip`: a small popup with a short text on a node that is hovered or held, or has the
//! keyboard focus in it.

use accesskit::Role;
use bevy::a11y::{AccessibilityNode, AccessibilitySystems};
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::system::SystemParam;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::ui::{CalculatedClip, ComputedNode, Pressed, UiGlobalTransform, UiSystems};
use bevy::ui_widgets::Activate;

use crate::context_menu::ContextNodes;
use crate::float::{Float, UiViewport, below_or_above, keep_in_window_x, z_above};
use crate::focus::{AccessibilitySync, FocusNode, FocusNodeOf};
use crate::primary_press::FingerLifted;
use crate::scroll_area::TouchPans;
use crate::theme::Theme;
use crate::{CancelCause, DRAG_THRESHOLD, HoverLock, MouseEvent, MouseKind};

/// Seconds a [`Tooltip`] node must be hovered, held or keyboard-focused before the popup shows.
pub const TOOLTIP_DELAY_SECS: f32 = 0.5;

const MAX_WIDTH: f32 = 320.0;
const MARGIN: f32 = 6.0;
const GAP: f32 = 6.0;
/// Above the toasts (1100), which hold buttons with tooltips.
const TOOLTIP_Z: i32 = 1150;

/// Marks a [`Tooltip`] a widget added, holding its text; a tooltip with other text is the app's.
#[derive(Component, Debug, Clone)]
pub(crate) struct OwnedTooltip(pub String);

/// Keeps a long press from showing the [`Tooltip`]: the node uses the hold itself.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct NoLongPress;

/// Registers the systems and observers of [`Tooltip`].
#[derive(Copy, Clone, Debug)]
pub struct TooltipPlugin;

impl Plugin for TooltipPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TooltipClaims>()
            .init_resource::<TouchPans>()
            .add_observer(despawn_popup_with_owner)
            .add_observer(track_touch)
            .add_observer(end_lifted_touch)
            .add_observer(dismiss_on_activate)
            .add_systems(
                Update,
                (
                    track_active_tooltips,
                    update_tooltips,
                    place_popups,
                    restyle_popups.run_if(resource_changed::<Theme>),
                )
                    .chain(),
            )
            // After the widgets' labels, which decide whether the text says anything new.
            .add_systems(
                PostUpdate,
                sync_accessibility
                    .after(UiSystems::PostLayout)
                    .after(AccessibilitySync)
                    .before(AccessibilitySystems::Update),
            );
    }
}

/// A short text shown in a popup after the pointer rests on the node for [`TOOLTIP_DELAY_SECS`],
/// a finger is held on it that long without moving, or it has had the keyboard focus that long.
///
/// A node has the keyboard focus also while a descendant has it, unless a `Tooltip` or a popup
/// lies in between.
///
/// One shows at a time: that of the node hovered, held or focused last. A long press cancels the
/// press: the lift activates nothing (a stepper's - and + repeat instead). Empty text shows no
/// popup. Insert a `Tooltip` again to change the text.
///
/// The text is also the description of the node's accessibility node, unless it repeats the label
/// (or the value of a `Role::Label` node) or something else has described the node. On a widget
/// that takes the focus on a part of its own, such as a `Combo` or a `TextField`, it describes that
/// part.
#[derive(Component, Clone, Debug, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[require(Hovered, TooltipClock)]
pub struct Tooltip {
    /// The text of the popup.
    pub text: String,
}

impl Tooltip {
    /// A tooltip showing `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

/// The description [`sync_accessibility`] wrote; any other one is not ours to change.
#[derive(Component, Debug)]
pub(crate) struct TooltipDescription(pub String);

#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct TooltipClock {
    elapsed: f32,
    suppressed: bool,
    touch: Option<TouchPress>,
    hovering: bool,
    claim: u64,
}

impl TooltipClock {
    /// Puts this node ahead of those hovered, held or focused before.
    const fn claim(&mut self, claims: &mut TooltipClaims) {
        claims.0 += 1;
        self.claim = claims.0;
        self.suppressed = false;
    }
}

/// The number of the newest claim on the one showing tooltip.
#[derive(Resource, Debug, Default)]
struct TooltipClaims(u64);

/// The node whose [`Tooltip`] the keyboard focus asks for.
#[derive(SystemParam)]
struct KeyboardFocus<'w, 's> {
    focus: Option<Res<'w, InputFocus>>,
    visible: Option<Res<'w, InputFocusVisible>>,
    parents: Query<'w, 's, &'static ChildOf>,
    nodes: Query<'w, 's, (Has<Tooltip>, Has<Float>)>,
}

impl KeyboardFocus<'_, '_> {
    /// The focused entity while the keyboard's focus indicator is on.
    fn entity(&self) -> Option<Entity> {
        self.visible
            .as_deref()
            .is_some_and(|visible| visible.0)
            .then(|| self.focus.as_deref().and_then(InputFocus::get))
            .flatten()
    }

    /// The nearest [`Tooltip`] node at or around the focused one, not looking out of a [`Float`].
    fn node(&self) -> Option<Entity> {
        let focused = self.entity()?;
        for entity in std::iter::once(focused).chain(self.parents.iter_ancestors(focused)) {
            let (tooltip, float) = self.nodes.get(entity).unwrap_or_default();
            if tooltip {
                return Some(entity);
            }
            if float {
                break;
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TouchPress {
    pointer: PointerId,
    target: Entity,
    elapsed: f32,
}

/// Marks a [`Tooltip`] node `update_tooltips` must visit, so a quiet frame visits none.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct TooltipActive;

/// The popup of a [`Tooltip`] node.
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq, Reflect)]
#[reflect(Component)]
pub struct TooltipPopup {
    owner: Entity,
}

impl TooltipPopup {
    /// The node the popup belongs to.
    #[must_use]
    pub const fn owner(&self) -> Entity {
        self.owner
    }
}

#[derive(Component, Clone, Copy, Debug)]
struct TooltipText;

/// Marks the popup of a long press.
#[derive(Component, Clone, Copy, Debug)]
struct TouchPopup;

#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
struct TooltipRef(Entity);

fn popup_node(theme: &Theme) -> Node {
    Node {
        position_type: PositionType::Absolute,
        max_width: Val::Px(MAX_WIDTH),
        padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
        border: UiRect::all(theme.border_thickness),
        ..default()
    }
}

fn text_font(theme: &Theme) -> TextFont {
    TextFont {
        font: theme.body_font.clone().into(),
        font_size: Theme::font_size(theme.font_size_small),
        ..default()
    }
}

fn track_active_tooltips(
    changed: Query<Entity, (With<Tooltip>, Or<(Changed<Hovered>, Changed<Tooltip>)>)>,
    fresh: Query<(), (Changed<Tooltip>, Without<TooltipActive>)>,
    mut nodes: Query<(&Hovered, &mut TooltipClock), With<Tooltip>>,
    parents: Query<&ChildOf>,
    focus: KeyboardFocus,
    mut claims: ResMut<TooltipClaims>,
    mut last_focus: Local<Option<Entity>>,
    mut commands: Commands,
) {
    let mut entered: Vec<Entity> = changed
        .iter()
        .filter(|&entity| {
            nodes
                .get(entity)
                .is_ok_and(|(hovered, clock)| hovered.get() && !clock.hovering)
        })
        .collect();
    // The pointer enters a node and one inside it at once: the inner one claims last.
    entered.sort_by_cached_key(|&entity| parents.iter_ancestors(entity).count());
    for entity in entered {
        if let Ok((_, mut clock)) = nodes.get_mut(entity) {
            clock.hovering = true;
            clock.claim(&mut claims);
            commands.entity(entity).insert(TooltipActive);
        }
    }
    let focused = focus.node();
    let moved = *last_focus != focused;
    *last_focus = focused;
    if let Some(entity) = focused.filter(|&entity| moved || fresh.contains(entity))
        && let Ok((_, mut clock)) = nodes.get_mut(entity)
    {
        clock.claim(&mut claims);
        commands.entity(entity).insert(TooltipActive);
    }
}

/// Hides the tooltips at and around a node until it is hovered or focused anew.
pub(crate) fn dismiss_at(
    target: In<Entity>,
    parents: Query<&ChildOf>,
    mut nodes: Query<&mut TooltipClock, With<TooltipActive>>,
) {
    let chain = std::iter::once(target.0).chain(parents.iter_ancestors(target.0));
    for entity in chain {
        if let Ok(mut clock) = nodes.get_mut(entity) {
            clock.suppressed = true;
            clock.elapsed = 0.0;
        }
    }
}

/// Hides the tooltip of an activated node, or of the node around an activated focused one, until
/// it is hovered or focused anew.
fn dismiss_on_activate(
    t: On<Activate>,
    focus: KeyboardFocus,
    mut nodes: Query<&mut TooltipClock, With<TooltipActive>>,
) {
    let activated = t.event().entity;
    let node = focus
        .node()
        .filter(|_| focus.entity() == Some(activated))
        .unwrap_or(activated);
    if let Ok(mut clock) = nodes.get_mut(node) {
        clock.suppressed = true;
        clock.elapsed = 0.0;
    }
}

fn track_touch(
    t: On<MouseEvent>,
    parents: Query<&ChildOf>,
    tooltips: Query<Has<NoLongPress>, With<Tooltip>>,
    mut clocks: ParamSet<(
        Query<&mut TooltipClock>,
        Query<(&mut TooltipClock, Has<TooltipRef>), With<TooltipActive>>,
    )>,
    mut claims: ResMut<TooltipClaims>,
    contexts: ContextNodes,
    mut commands: Commands,
) {
    let event = t.event();
    if !event.touch() {
        return;
    }
    if matches!(event.kind, MouseKind::Pressed(_)) {
        // A long press there opens the context menu instead.
        if contexts.at(event.entity).is_some() {
            return;
        }
        let node = std::iter::successors(Some(event.entity), |e| {
            parents.get(*e).ok().map(ChildOf::parent)
        })
        .find(|e| tooltips.contains(*e));
        if let Some(node) = node
            && !tooltips.get(node).unwrap_or_default()
            && let Ok(mut clock) = clocks.p0().get_mut(node)
            && clock.touch.is_none()
        {
            clock.touch = Some(TouchPress {
                pointer: event.pointer,
                target: event.entity,
                elapsed: 0.0,
            });
            clock.claim(&mut claims);
            commands.entity(node).insert(TooltipActive);
        }
        return;
    }
    for (mut clock, shown) in &mut clocks.p1() {
        let Some(touch) = clock.touch else {
            continue;
        };
        if touch.pointer != event.pointer {
            continue;
        }
        let ends = match event.kind {
            MouseKind::Released(_) | MouseKind::Cancel(CancelCause::System) => true,
            MouseKind::Out => event.entity == touch.target,
            MouseKind::Drag { distance, .. } => !shown && distance.length() > DRAG_THRESHOLD,
            _ => false,
        };
        if ends {
            clock.touch = None;
        }
    }
}

fn end_lifted_touch(
    lifted: On<FingerLifted>,
    mut clocks: Query<&mut TooltipClock, With<TooltipActive>>,
) {
    for mut clock in &mut clocks {
        if clock.touch.is_some_and(|touch| touch.pointer == lifted.0) {
            clock.touch = None;
        }
    }
}

fn update_tooltips(
    time: Res<Time>,
    mut nodes: Query<
        (
            Entity,
            &Tooltip,
            &Hovered,
            Has<Pressed>,
            &mut TooltipClock,
            Option<&TooltipRef>,
        ),
        With<TooltipActive>,
    >,
    mut popup_texts: Query<&mut Text, With<TooltipText>>,
    popups: Query<&Children, With<TooltipPopup>>,
    theme: Res<Theme>,
    hover_lock: Option<Res<HoverLock>>,
    parents: Query<&ChildOf>,
    z_indices: Query<&GlobalZIndex>,
    focus: KeyboardFocus,
    mut pans: ResMut<TouchPans>,
    mut commands: Commands,
) {
    let locked = hover_lock.is_some_and(|lock| lock.0);
    let focused = focus.node();
    let latest = nodes
        .iter()
        .filter(|(entity, tooltip, hovered, _, clock, _)| {
            !tooltip.text.is_empty()
                && (hovered.get() || focused == Some(*entity) || clock.touch.is_some())
        })
        .map(|(_, _, _, _, clock, _)| clock.claim)
        .max();
    for (entity, tooltip, hovered, pressed, mut clock, popup) in &mut nodes {
        let focused = focused == Some(entity);
        let engaged = hovered.get() || focused;
        let superseded = latest.is_some_and(|latest| clock.claim < latest);
        if !hovered.get() && clock.hovering {
            clock.hovering = false;
        }
        if !engaged {
            if clock.elapsed != 0.0 || clock.suppressed {
                clock.elapsed = 0.0;
                clock.suppressed = false;
            }
        } else if locked {
            clock.elapsed = 0.0;
        } else if pressed {
            clock.suppressed = true;
            clock.elapsed = 0.0;
        } else if superseded {
            if clock.elapsed != 0.0 {
                clock.elapsed = 0.0;
            }
        } else if !clock.suppressed {
            clock.elapsed += time.delta_secs();
        }
        if let Some(touch) = clock.touch.as_mut() {
            touch.elapsed = if locked || superseded {
                0.0
            } else {
                touch.elapsed + time.delta_secs()
            };
        }
        let touched = clock
            .touch
            .is_some_and(|touch| touch.elapsed >= TOOLTIP_DELAY_SECS);
        let wanted = !locked
            && !superseded
            && !tooltip.text.is_empty()
            && (touched || (engaged && !clock.suppressed && clock.elapsed >= TOOLTIP_DELAY_SECS));
        match (wanted, popup) {
            (true, None) => {
                let around = std::iter::once(entity).chain(parents.iter_ancestors(entity));
                let z = z_above(TOOLTIP_Z, around, &z_indices);
                let popup = spawn_popup(&mut commands, &theme, entity, &tooltip.text, z);
                commands.entity(entity).insert(TooltipRef(popup));
                if let Some(touch) = clock.touch.filter(|_| touched) {
                    commands.entity(popup).insert(TouchPopup);
                    let within = |node, outer| {
                        node == outer || parents.iter_ancestors(node).any(|a| a == outer)
                    };
                    pans.claim(
                        &mut commands,
                        touch.pointer,
                        touch.target,
                        |child| parents.get(child).ok().map(ChildOf::parent),
                        |widget| within(widget, entity) || within(entity, widget),
                    );
                }
            }
            (true, Some(TooltipRef(popup))) => {
                if let Ok(children) = popups.get(*popup) {
                    for child in children {
                        if let Ok(mut text) = popup_texts.get_mut(*child)
                            && text.0 != tooltip.text
                        {
                            text.0.clone_from(&tooltip.text);
                        }
                    }
                }
            }
            (false, Some(TooltipRef(popup))) => {
                commands.entity(*popup).despawn();
                commands.entity(entity).remove::<TooltipRef>();
            }
            (false, None) => {}
        }
        if !engaged && clock.touch.is_none() && !wanted && popup.is_none() {
            commands.entity(entity).remove::<TooltipActive>();
        }
    }
}

fn spawn_popup(
    commands: &mut Commands,
    theme: &Theme,
    owner: Entity,
    text: &str,
    z: GlobalZIndex,
) -> Entity {
    let popup = commands
        .spawn((
            Name::new("Tooltip popup"),
            TooltipPopup { owner },
            Float,
            z,
            popup_node(theme),
            BackgroundColor(theme.colors().card_surface),
            BorderColor::all(theme.colors().border),
            Visibility::Hidden,
            Pickable::IGNORE,
            ChildOf(owner),
        ))
        .id();
    commands.spawn((
        TooltipText,
        Text::new(text),
        TextLayout::linebreak(LineBreak::WordOrCharacter),
        text_font(theme),
        TextColor(theme.colors().text_primary),
        Pickable::IGNORE,
        ChildOf(popup),
    ));
    popup
}

fn despawn_popup_with_owner(
    t: On<Remove<Tooltip>>,
    refs: Query<&TooltipRef>,
    mut commands: Commands,
) {
    let node = t.event().event_target();
    if let Ok(TooltipRef(popup)) = refs.get(node) {
        commands.entity(*popup).try_despawn();
    }
    // A stale ref would stop the popup showing once a `Tooltip` is inserted again.
    commands
        .entity(node)
        .try_remove::<(TooltipRef, TooltipActive)>()
        .try_insert(TooltipClock::default());
}

/// Whether nothing of the node's box is inside all of what clips it.
fn clipped_out(node: &ComputedNode, transform: &UiGlobalTransform, clip: &CalculatedClip) -> bool {
    let Some(rects) = clip.rects() else {
        return true;
    };
    let half = node.size() / 2.0;
    // In world space: the clip rects need not share axes.
    let mut visible: Vec<Vec2> = [
        -half,
        Vec2::new(half.x, -half.y),
        half,
        Vec2::new(-half.x, half.y),
    ]
    .map(|corner| transform.transform_point2(corner))
    .to_vec();
    for clip in rects {
        let local = |point| clip.world_to_clip_local.transform_point2(point);
        visible = cut(&visible, |point| local(point).x - clip.rect.min.x);
        visible = cut(&visible, |point| clip.rect.max.x - local(point).x);
        visible = cut(&visible, |point| local(point).y - clip.rect.min.y);
        visible = cut(&visible, |point| clip.rect.max.y - local(point).y);
    }
    visible.is_empty()
}

/// The part of a convex polygon where `depth`, an affine function, is positive.
fn cut(polygon: &[Vec2], depth: impl Fn(Vec2) -> f32) -> Vec<Vec2> {
    let mut kept = Vec::with_capacity(polygon.len() + 1);
    for (&from, &to) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let (from_depth, to_depth) = (depth(from), depth(to));
        if from_depth > 0.0 {
            kept.push(from);
        }
        if (from_depth > 0.0) != (to_depth > 0.0) {
            kept.push(from.lerp(to, from_depth / (from_depth - to_depth)));
        }
    }
    kept
}

fn place_popups(
    viewport: UiViewport,
    mut popups: Query<(
        &TooltipPopup,
        &ComputedNode,
        &mut Node,
        &mut Visibility,
        Has<TouchPopup>,
    )>,
    owners: Query<
        (&ComputedNode, &UiGlobalTransform, Option<&CalculatedClip>),
        Without<TooltipPopup>,
    >,
) {
    for (popup, popup_computed, mut node, mut visibility, touch) in &mut popups {
        let Ok((owner_computed, owner_transform, clip)) = owners.get(popup.owner()) else {
            continue;
        };
        // A `Float` escapes clipping, so it would stay over whatever took the node's place.
        if clip.is_some_and(|clip| clipped_out(owner_computed, owner_transform, clip)) {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        let scale = owner_computed.inverse_scale_factor();
        let owner_size = owner_computed.size() * scale;
        let popup_size = popup_computed.size() * popup_computed.inverse_scale_factor();
        if popup_size == Vec2::ZERO {
            continue;
        }
        let target = viewport.size_of(popup.owner());
        let max_width = Val::Px(target.map_or(MAX_WIDTH, |target| {
            MAX_WIDTH.min(2.0f32.mul_add(-MARGIN, target.x).max(0.0))
        }));
        // The size is of the old width: place it once laid out at the new one.
        if node.max_width != max_width {
            node.max_width = max_width;
            continue;
        }
        let center = owner_transform.translation * scale;
        let mut left = center.x - popup_size.x / 2.0;
        if let Some(target) = target {
            left = keep_in_window_x(left, popup_size.x, target.x, MARGIN);
        }
        let top = below_or_above(
            center.y - owner_size.y / 2.0,
            center.y + owner_size.y / 2.0,
            GAP,
            popup_size.y,
            target.map(|target| target.y),
            MARGIN,
            touch,
        );
        // Compare first: a write through `Mut` marks the `Node` changed.
        if node.left != Val::Px(left) || node.top != Val::Px(top) {
            node.left = Val::Px(left);
            node.top = Val::Px(top);
        }
        if *visibility != Visibility::Inherited {
            *visibility = Visibility::Inherited;
        }
    }
}

fn restyle_popups(
    theme: Res<Theme>,
    mut popups: Query<
        (&mut Node, &mut BackgroundColor, &mut BorderColor, &Children),
        With<TooltipPopup>,
    >,
    mut texts: Query<(&mut TextFont, &mut TextColor), With<TooltipText>>,
) {
    for (mut node, mut background, mut border, children) in &mut popups {
        let thickness = UiRect::all(theme.border_thickness);
        if node.border != thickness {
            node.border = thickness;
        }
        background.0 = theme.colors().card_surface;
        *border = BorderColor::all(theme.colors().border);
        for child in children {
            if let Ok((mut font, mut color)) = texts.get_mut(*child) {
                font.set_if_neq(text_font(&theme));
                color.set_if_neq(TextColor(theme.colors().text_primary));
            }
        }
    }
}

fn sync_accessibility(
    mut removed: RemovedComponents<Tooltip>,
    tooltips: Query<&Tooltip>,
    parts: Query<&FocusNode>,
    mut nodes: ParamSet<(
        Query<
            (Entity, Option<&FocusNode>),
            (
                Or<(With<Tooltip>, With<FocusNodeOf>)>,
                Or<(Changed<Tooltip>, Changed<AccessibilityNode>)>,
            ),
        >,
        Query<(
            Option<&FocusNodeOf>,
            Option<&TooltipDescription>,
            &mut AccessibilityNode,
        )>,
    )>,
    mut commands: Commands,
) {
    let mut affected = EntityHashSet::default();
    for entity in removed.read() {
        affected.insert(entity);
        affected.extend(parts.get(entity).map(FocusNode::get));
    }
    for (entity, part) in &nodes.p0() {
        affected.insert(entity);
        affected.extend(part.map(FocusNode::get));
    }
    let mut nodes = nodes.p1();
    for entity in affected {
        let Ok((owner, written, mut node)) = nodes.get_mut(entity) else {
            continue;
        };
        // A part's own tooltip wins over its widget's.
        let tooltip = tooltips
            .get(entity)
            .ok()
            .or_else(|| owner.and_then(|owner| tooltips.get(owner.0).ok()));
        let current = node.description();
        let ours = written.is_some_and(|written| current == Some(written.0.as_str()));
        let wanted = tooltip
            .map(|tooltip| tooltip.text.as_str())
            .filter(|&text| {
                // A text node carries its text as the value, in upper case for an overline.
                let repeats = node.label() == Some(text)
                    || node.role() == Role::Label
                        && node
                            .value()
                            .is_some_and(|value| value == text || value == text.to_uppercase());
                !text.is_empty() && !repeats
            });
        match wanted {
            Some(text) if current.is_none() || ours => {
                if current != Some(text) {
                    node.set_description(text);
                }
                if written.is_none_or(|written| written.0 != text) {
                    commands
                        .entity(entity)
                        .insert(TooltipDescription(text.to_owned()));
                }
            }
            _ => {
                if wanted.is_none() && ours {
                    node.clear_description();
                }
                if written.is_some() {
                    commands.entity(entity).remove::<TooltipDescription>();
                }
            }
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    reason = "tests may abort loudly"
)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Theme>()
            .init_resource::<TooltipClaims>()
            .init_resource::<TouchPans>()
            .add_observer(despawn_popup_with_owner)
            .add_observer(track_touch)
            .add_systems(Update, (track_active_tooltips, update_tooltips).chain());
        app.finish();
        app
    }

    fn tick(app: &mut App) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(200));
        app.world_mut().run_schedule(Update);
    }

    fn active(app: &mut App) -> usize {
        let world = app.world_mut();
        world
            .query_filtered::<(), With<TooltipActive>>()
            .iter(world)
            .count()
    }

    #[test]
    fn only_a_hovered_or_showing_tooltip_is_visited() {
        let mut app = app();
        let nodes: Vec<Entity> = (0..10)
            .map(|_| app.world_mut().spawn(Tooltip::new("Tip")).id())
            .collect();
        for _ in 0..3 {
            tick(&mut app);
        }
        assert_eq!(active(&mut app), 0, "idle tooltips are visited");

        let hovered = *nodes.first().unwrap();
        app.world_mut().entity_mut(hovered).insert(Hovered(true));
        tick(&mut app);
        assert_eq!(active(&mut app), 1, "only the hovered tooltip is marked");
        for _ in 0..4 {
            tick(&mut app);
        }
        assert!(app.world().get::<TooltipRef>(hovered).is_some());

        app.world_mut().entity_mut(hovered).insert(Hovered(false));
        tick(&mut app);
        tick(&mut app);
        assert!(app.world().get::<TooltipRef>(hovered).is_none());
        assert_eq!(active(&mut app), 0, "the marker outlives the pointer");
    }

    /// The stale clock would be reset by a visit, so a visit shows as a write.
    #[test]
    fn an_unmarked_tooltip_is_not_visited_in_a_quiet_frame() {
        let mut app = app();
        let stale = TooltipClock {
            elapsed: 0.3,
            suppressed: true,
            ..default()
        };
        let node = app.world_mut().spawn((Tooltip::new("Tip"), stale)).id();
        tick(&mut app);
        let written = |app: &App| {
            app.world()
                .entity(node)
                .get_ref::<TooltipClock>()
                .unwrap()
                .last_changed()
        };
        let before = written(&app);
        for _ in 0..3 {
            tick(&mut app);
        }
        assert_eq!(
            app.world().get::<TooltipClock>(node),
            Some(&stale),
            "an idle tooltip was visited"
        );
        assert_eq!(written(&app), before, "an idle tooltip's clock was written");
    }

    const PRESSED: MouseKind = MouseKind::Pressed(PointerButton::Primary);
    const RELEASED: MouseKind = MouseKind::Released(PointerButton::Primary);
    const SYSTEM_CANCEL: MouseKind = MouseKind::Cancel(CancelCause::System);
    const WIDGET_CANCEL: MouseKind = MouseKind::Cancel(CancelCause::Widget);

    const fn drag(x: f32) -> MouseKind {
        MouseKind::Drag {
            button: PointerButton::Primary,
            distance: Vec2::new(x, 0.0),
        }
    }

    fn touch_event(app: &mut App, entity: Entity, kind: MouseKind) {
        app.world_mut().trigger(MouseEvent {
            entity,
            kind,
            pointer: PointerId::Touch(0),
            press_hit: None,
            position: Vec2::ZERO,
            rejected: false,
            other_pointer_holds: false,
        });
        app.world_mut().flush();
    }

    #[test]
    fn a_touch_is_visited_only_while_it_is_down_or_its_popup_shows() {
        let mut app = app();
        let nodes: Vec<Entity> = (0..5)
            .map(|_| app.world_mut().spawn(Tooltip::new("Tip")).id())
            .collect();
        let node = *nodes.first().unwrap();
        tick(&mut app);
        assert_eq!(active(&mut app), 0);

        touch_event(&mut app, node, PRESSED);
        assert_eq!(active(&mut app), 1, "only the touched tooltip is marked");
        tick(&mut app);
        assert!(app.world().get::<TooltipRef>(node).is_none());
        for _ in 0..2 {
            tick(&mut app);
        }
        assert!(
            app.world().get::<TooltipRef>(node).is_some(),
            "no long press popup"
        );

        touch_event(&mut app, node, RELEASED);
        tick(&mut app);
        tick(&mut app);
        assert!(app.world().get::<TooltipRef>(node).is_none());
        assert_eq!(active(&mut app), 0, "the marker outlives the touch");
    }

    #[test]
    fn a_short_tap_or_a_moving_touch_shows_no_popup() {
        let mut app = app();
        let node = app.world_mut().spawn(Tooltip::new("Tip")).id();
        touch_event(&mut app, node, PRESSED);
        tick(&mut app);
        touch_event(&mut app, node, RELEASED);
        for _ in 0..4 {
            tick(&mut app);
        }
        assert!(app.world().get::<TooltipRef>(node).is_none(), "a short tap");
        assert_eq!(active(&mut app), 0);

        touch_event(&mut app, node, PRESSED);
        tick(&mut app);
        touch_event(&mut app, node, drag(2.0));
        touch_event(&mut app, node, drag(4.0));
        for _ in 0..4 {
            tick(&mut app);
        }
        assert!(
            app.world().get::<TooltipRef>(node).is_none(),
            "a moving finger"
        );
        assert_eq!(active(&mut app), 0);
    }

    #[test]
    fn only_the_first_finger_counts_and_a_cancel_ends_it() {
        let mut app = app();
        let node = app.world_mut().spawn(Tooltip::new("Tip")).id();
        touch_event(&mut app, node, PRESSED);
        app.world_mut().trigger(MouseEvent {
            entity: node,
            kind: RELEASED,
            pointer: PointerId::Touch(1),
            press_hit: None,
            position: Vec2::ZERO,
            rejected: false,
            other_pointer_holds: false,
        });
        for _ in 0..4 {
            tick(&mut app);
        }
        assert!(app.world().get::<TooltipRef>(node).is_some());
        touch_event(&mut app, node, WIDGET_CANCEL);
        tick(&mut app);
        tick(&mut app);
        assert!(
            app.world().get::<TooltipRef>(node).is_some(),
            "a widget's cancel ended the touch"
        );
        touch_event(&mut app, node, SYSTEM_CANCEL);
        tick(&mut app);
        tick(&mut app);
        assert!(app.world().get::<TooltipRef>(node).is_none());
        assert_eq!(active(&mut app), 0);
    }
}
