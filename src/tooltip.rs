//! `Tooltip`: a small popup with a short text after the pointer rests on a node.

use bevy::a11y::{AccessibilityNode, AccessibilitySystems};
use bevy::ecs::entity::EntityHashSet;
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, Pressed, UiGlobalTransform, UiSystems};

use crate::float::{Float, UiViewport, below_or_above, keep_in_window_x};
use crate::focus::AccessibilitySync;
use crate::theme::Theme;
use crate::{CancelCause, DRAG_THRESHOLD, HoverLock, MouseEvent, MouseKind, end_press};

/// Seconds the pointer must rest on a [`Tooltip`] node before the popup shows.
pub const TOOLTIP_DELAY_SECS: f32 = 0.5;

const MARGIN: f32 = 6.0;
const GAP: f32 = 6.0;

/// Marks a [`Tooltip`] a widget added, holding its text; a tooltip with other text is the app's.
#[derive(Component, Debug, Clone)]
pub(crate) struct OwnedTooltip(pub String);

/// Registers the systems and observers of [`Tooltip`].
#[derive(Copy, Clone, Debug)]
pub struct TooltipPlugin;

impl Plugin for TooltipPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(despawn_popup_with_owner)
            .add_observer(track_touch)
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
/// or a finger is held on it that long without moving.
///
/// A long press cancels the press: the lift activates nothing. Empty text shows no popup. Insert
/// a `Tooltip` again to change the text.
///
/// The text is also the description of the node's accessibility node, unless it repeats the label
/// or something else has described the node.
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
struct TooltipDescription(String);

#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
struct TooltipClock {
    elapsed: f32,
    suppressed: bool,
    touch: Option<TouchPress>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TouchPress {
    pointer: PointerId,
    target: Entity,
    elapsed: f32,
}

/// Marks a [`Tooltip`] node `update_tooltips` must visit, so a quiet frame visits none.
#[derive(Component, Clone, Copy, Debug)]
struct TooltipActive;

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
    changed: Query<
        (Entity, &Hovered),
        (
            With<Tooltip>,
            Without<TooltipActive>,
            Or<(Changed<Hovered>, Changed<Tooltip>)>,
        ),
    >,
    mut commands: Commands,
) {
    for (entity, hovered) in &changed {
        if hovered.get() {
            commands.entity(entity).insert(TooltipActive);
        }
    }
}

fn track_touch(
    t: On<MouseEvent>,
    parents: Query<&ChildOf>,
    tooltips: Query<(), With<Tooltip>>,
    mut clocks: ParamSet<(
        Query<&mut TooltipClock>,
        Query<(&mut TooltipClock, Has<TooltipRef>), With<TooltipActive>>,
    )>,
    mut commands: Commands,
) {
    let event = t.event();
    if !event.touch() {
        return;
    }
    if matches!(event.kind, MouseKind::Pressed(_)) {
        let node = std::iter::successors(Some(event.entity), |e| {
            parents.get(*e).ok().map(ChildOf::parent)
        })
        .find(|e| tooltips.contains(*e));
        if let Some(node) = node
            && let Ok(mut clock) = clocks.p0().get_mut(node)
            && clock.touch.is_none()
        {
            clock.touch = Some(TouchPress {
                pointer: event.pointer,
                target: event.entity,
                elapsed: 0.0,
            });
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
    mut commands: Commands,
) {
    let locked = hover_lock.is_some_and(|lock| lock.0);
    for (entity, tooltip, hovered, pressed, mut clock, popup) in &mut nodes {
        if !hovered.get() {
            if clock.elapsed != 0.0 || clock.suppressed {
                clock.elapsed = 0.0;
                clock.suppressed = false;
            }
        } else if locked {
            clock.elapsed = 0.0;
        } else if pressed {
            clock.suppressed = true;
            clock.elapsed = 0.0;
        } else if !clock.suppressed {
            clock.elapsed += time.delta_secs();
        }
        if let Some(touch) = clock.touch.as_mut() {
            touch.elapsed = if locked {
                0.0
            } else {
                touch.elapsed + time.delta_secs()
            };
        }
        let touched = clock
            .touch
            .is_some_and(|touch| touch.elapsed >= TOOLTIP_DELAY_SECS);
        let wanted = !locked
            && !tooltip.text.is_empty()
            && (touched
                || (hovered.get() && !clock.suppressed && clock.elapsed >= TOOLTIP_DELAY_SECS));
        match (wanted, popup) {
            (true, None) => {
                let popup = spawn_popup(&mut commands, &theme, entity, &tooltip.text);
                commands.entity(entity).insert(TooltipRef(popup));
                if let Some(touch) = clock.touch.filter(|_| touched) {
                    commands.entity(popup).insert(TouchPopup);
                    end_press(
                        &mut commands,
                        touch.pointer,
                        touch.target,
                        entity,
                        |child| parents.get(child).ok().map(ChildOf::parent),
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
        if !hovered.get() && clock.touch.is_none() && !wanted && popup.is_none() {
            commands.entity(entity).remove::<TooltipActive>();
        }
    }
}

fn spawn_popup(commands: &mut Commands, theme: &Theme, owner: Entity, text: &str) -> Entity {
    let popup = commands
        .spawn((
            Name::new("Tooltip popup"),
            TooltipPopup { owner },
            Float,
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

fn place_popups(
    viewport: UiViewport,
    mut popups: Query<(
        &TooltipPopup,
        &ComputedNode,
        &mut Node,
        &mut Visibility,
        Has<TouchPopup>,
    )>,
    owners: Query<(&ComputedNode, &UiGlobalTransform), Without<TooltipPopup>>,
) {
    for (popup, popup_computed, mut node, mut visibility, touch) in &mut popups {
        let Ok((owner_computed, owner_transform)) = owners.get(popup.owner()) else {
            continue;
        };
        let scale = owner_computed.inverse_scale_factor();
        let owner_size = owner_computed.size() * scale;
        let popup_size = popup_computed.size() * popup_computed.inverse_scale_factor();
        if popup_size == Vec2::ZERO {
            continue;
        }
        let center = owner_transform.translation * scale;
        let mut left = center.x - popup_size.x / 2.0;
        let target = viewport.size_of(popup.owner());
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
    mut nodes: ParamSet<(
        Query<
            Entity,
            (
                With<Tooltip>,
                Or<(Changed<Tooltip>, Changed<AccessibilityNode>)>,
            ),
        >,
        Query<(
            Option<&Tooltip>,
            Option<&TooltipDescription>,
            &mut AccessibilityNode,
        )>,
    )>,
    mut commands: Commands,
) {
    let mut affected: EntityHashSet = removed.read().collect();
    affected.extend(nodes.p0().iter());
    let mut nodes = nodes.p1();
    for entity in affected {
        let Ok((tooltip, written, mut node)) = nodes.get_mut(entity) else {
            continue;
        };
        let current = node.description();
        let ours = written.is_some_and(|written| current == Some(written.0.as_str()));
        let wanted = tooltip
            .map(|tooltip| tooltip.text.as_str())
            .filter(|text| !text.is_empty() && node.label() != Some(*text));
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
            touch: None,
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
