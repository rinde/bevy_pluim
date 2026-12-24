//! `Popover`: a [`Float`] beside an anchor node that holds whatever the app puts in it.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;

use crate::float::{Float, z_above};
use crate::focus::{AccessibilitySync, clear_label, sync_controls, sync_expanded, sync_label};
use crate::popup::{self, AtPoint, Beside, FocusReturn, PopupKind, PopupParts, PopupPhase};
use crate::scroll_area::popup_scroll_bar;
use crate::theme::{Theme, one_or_all};

/// Above a modal (900), below the popups (1000) a popover may hold.
const POPOVER_Z: i32 = 950;

/// The space around the contents, which also leaves room for their focus rings.
const PADDING: f32 = 8.0;

/// Registers the systems and observers of [`Popover`].
#[derive(Copy, Clone, Debug)]
pub struct PopoverPlugin;

impl Plugin for PopoverPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(release_anchor)
            .add_systems(PostUpdate, sync_accessibility.in_set(AccessibilitySync))
            .add_systems(
                Update,
                (|| None::<Entity>)
                    .pipe(theme_popovers)
                    .run_if(resource_changed::<Theme>),
            );
    }
}

/// A popup beside an anchor node, such as a button, for the app's own contents.
///
/// Spawn it under the app's UI root, inside a [`Modal`](crate::modal::Modal) for an anchor in
/// one, and inside the outer popover for an anchor in a popover; never inside the anchor. The
/// contents are its children. It opens below the anchor, or above it, stays inside the window,
/// scrolls when it is higher than the room and follows the anchor. The app opens and closes it
/// with [`PopoverState`], usually on the anchor's `Activate`.
///
/// Opening moves the focus into it and closing gives the focus back. It closes itself, and
/// triggers [`PopoverClosed`], on Escape, on a press outside it and its anchor, when the focus
/// leaves it, when an area around the anchor scrolls, and when the anchor is hidden or despawned.
///
/// Immutable: insert a new value to change the anchor or the name.
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::popover::Popover;
///
/// fn edit(mut popovers: Query<&mut Popover>) {}
/// ```
#[derive(Component, Clone, Debug, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert, on_add = Self::on_add)]
#[require(
    PopoverState,
    Float,
    GlobalZIndex(POPOVER_Z),
    Node = popover_node(),
    Visibility::Hidden,
    BackgroundColor,
    BorderColor,
    TabIndex,
    AccessibilityNode = AccessibilityNode::from(accesskit::Node::new(Role::Dialog)),
    Name::new("Popover"),
)]
pub struct Popover {
    /// The node it opens beside.
    pub anchor: Entity,
    /// Its accessible name.
    pub name: Option<String>,
}

fn popover_node() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(PADDING)),
        row_gap: Val::Px(PADDING),
        overflow: Overflow::scroll_y(),
        ..default()
    }
}

impl Popover {
    /// A popover beside `anchor`.
    #[must_use]
    pub const fn new(anchor: Entity) -> Self {
        Self { anchor, name: None }
    }

    /// The same popover with `name` as its accessible name.
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(
            world,
            context.entity,
            popover_node(),
            flex_direction,
            padding,
            row_gap,
            overflow
        );
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let popover = context.entity;
        let mut commands = world.commands();
        // Test for existing parts inside the command: two inserts before a flush build them once.
        commands.run_system_cached_with(setup, popover);
        commands.run_system_cached_with(sync_state, popover);
        commands.run_system_cached_with(theme_popovers, Some(popover));
    }
}

/// Whether a [`Popover`] is showing. A new popover is open.
#[derive(Component, Debug, Default, Copy, Clone, Eq, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert)]
pub enum PopoverState {
    /// The popover is showing and has the focus.
    #[default]
    Open,
    /// The popover is hidden.
    Closed,
}

impl PopoverState {
    /// The other state.
    #[must_use]
    pub const fn inverse(&self) -> Self {
        match self {
            Self::Open => Self::Closed,
            Self::Closed => Self::Open,
        }
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(sync_state, context.entity);
    }
}

/// On a popover that has just opened, until a menu in it has had the chance to take the focus.
#[derive(Component, Debug, Copy, Clone)]
pub(crate) struct JustOpened;

/// Triggered on a [`Popover`] when it has closed itself, not when the app closes or despawns it.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct PopoverClosed {
    /// The closed popover.
    pub entity: Entity,
}

/// Closes an open popover for the user, and tells the app.
pub(crate) fn dismiss(popover: In<Entity>, states: Query<&PopoverState>, mut commands: Commands) {
    let popover = popover.0;
    if states.get(popover) == Ok(&PopoverState::Open) {
        commands.entity(popover).insert(PopoverState::Closed);
        commands.trigger(PopoverClosed { entity: popover });
    }
}

fn setup(
    popover: In<Entity>,
    popovers: Query<(&Popover, Option<&PopupParts>)>,
    mut nodes: Query<&mut AccessibilityNode>,
    mut commands: Commands,
) {
    let popover = popover.0;
    let Ok((config, built)) = popovers.get(popover) else {
        return;
    };
    if let Ok(mut node) = nodes.get_mut(popover) {
        match &config.name {
            Some(name) => sync_label(&mut node, name),
            None => clear_label(&mut node),
        }
    }
    commands.entity(popover).insert(PopupParts {
        kind: PopupKind::Popover,
        button: config.anchor,
        popup: popover,
        focus: popover,
        list: popover,
        footer: None,
    });
    let Some(built) = built else {
        commands.spawn(popup_scroll_bar(popover));
        commands
            .entity(popover)
            .observe(popup::close_on_key(popover))
            .observe(popup::close_on_focus_lost(popover));
        return;
    };
    if built.button != config.anchor
        && let Ok(mut node) = nodes.get_mut(built.button)
    {
        forget(&mut node);
    }
}

/// Brings the popover in step with its [`PopoverState`].
fn sync_state(
    popover: In<Entity>,
    mut popovers: Query<(&PopoverState, &mut ScrollPosition, Has<FocusReturn>), With<PopupParts>>,
    mut configs: Query<(&Popover, &mut PopupParts, Has<AtPoint>)>,
    parents: Query<&ChildOf>,
    z_indices: Query<&GlobalZIndex>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let popover = popover.0;
    let Ok((&state, mut scroll, opened)) = popovers.get_mut(popover) else {
        return;
    };
    let Ok((config, mut parts, pointed)) = configs.get_mut(popover) else {
        return;
    };
    match state {
        PopoverState::Open => {
            // Also when already open: a context menu may have moved to another node.
            let anchor = parts.button;
            let around = parents
                .iter_ancestors(popover)
                .chain(std::iter::once(anchor))
                .chain(parents.iter_ancestors(anchor))
                .filter(|&entity| entity != popover);
            commands
                .entity(popover)
                .insert((z_above(POPOVER_Z, around, &z_indices), Beside(anchor)));
            if opened {
                return;
            }
            if scroll.0 != Vec2::ZERO {
                scroll.0 = Vec2::ZERO;
            }
            // Hidden until layout has sized it and it is placed.
            commands.entity(popover).insert((
                FocusReturn(focus.get()),
                Visibility::Hidden,
                PopupPhase::Placing,
                JustOpened,
            ));
            focus.set(popover, FocusCause::Navigated);
        }
        PopoverState::Closed => {
            if pointed {
                parts.button = config.anchor;
                commands.entity(popover).remove::<AtPoint>();
            }
            commands
                .entity(popover)
                .insert(Visibility::Hidden)
                .remove::<(FocusReturn, PopupPhase, JustOpened)>();
        }
    }
}

/// Takes back what the popover said about its anchor.
fn forget(node: &mut Mut<AccessibilityNode>) {
    if node.is_expanded().is_some() {
        node.clear_expanded();
    }
    if !node.controls().is_empty() {
        node.clear_controls();
    }
}

fn release_anchor(
    t: On<Remove<Popover>>,
    popovers: Query<&Popover>,
    mut nodes: Query<&mut AccessibilityNode>,
) {
    if let Ok(popover) = popovers.get(t.event().event_target())
        && let Ok(mut node) = nodes.get_mut(popover.anchor)
    {
        forget(&mut node);
    }
}

/// Says on each anchor whether a popover of it is open, and which one.
fn sync_accessibility(
    mut nodes: ParamSet<(
        Query<Entity, Changed<AccessibilityNode>>,
        Query<&mut AccessibilityNode>,
    )>,
    popovers: Query<(Entity, Ref<Popover>, Ref<PopoverState>, Has<AtPoint>)>,
) {
    if popovers.is_empty() {
        return;
    }
    let mut affected: EntityHashSet = nodes.p0().iter().collect();
    affected.extend(
        popovers
            .iter()
            .filter(|(_, popover, state, _)| popover.is_changed() || state.is_changed())
            .map(|(_, popover, ..)| popover.anchor),
    );
    if affected.is_empty() {
        return;
    }
    let mut nodes = nodes.p1();
    // One opened at a point is not open beside its anchor.
    let open = |state: &PopoverState, pointed: bool| *state == PopoverState::Open && !pointed;
    for (entity, popover, state, pointed) in &popovers {
        let anchor = popover.anchor;
        // An open popover speaks for its anchor; a closed one only when none is open.
        let outspoken = !open(&state, pointed)
            && popovers
                .iter()
                .any(|(_, other, state, pointed)| other.anchor == anchor && open(&state, pointed));
        if outspoken || !affected.contains(&anchor) {
            continue;
        }
        let Ok(mut node) = nodes.get_mut(anchor) else {
            continue;
        };
        sync_expanded(&mut node, open(&state, pointed));
        sync_controls(&mut node, entity);
    }
}

fn theme_popovers(
    popover: In<Option<Entity>>,
    theme: Res<Theme>,
    mut popovers: Query<(&mut Node, &mut BackgroundColor, &mut BorderColor), With<Popover>>,
) {
    for (mut node, mut background, mut border) in one_or_all(&mut popovers, popover.0) {
        let thickness = UiRect::all(theme.border_thickness);
        if node.border != thickness {
            node.border = thickness;
        }
        background.set_if_neq(BackgroundColor(theme.colors().card_surface));
        border.set_if_neq(BorderColor::all(theme.colors().border));
    }
}
