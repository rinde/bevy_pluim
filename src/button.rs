//! What the buttons share: their state, the restyle on a marker and their accessibility node.

#![expect(clippy::redundant_pub_crate, reason = "pub would trip unreachable_pub")]

use bevy::a11y::AccessibilityNode;
use bevy::ecs::query::QueryFilter;
use bevy::prelude::*;
use bevy::ui::Pressed;

use crate::focus::{sync_label, sync_toggled};
use crate::icon_button::ToggleState;
use crate::{MouseEvent, MouseKind};

/// A button whose owner writes its accessibility node.
#[derive(Component, Debug, Copy, Clone, Default)]
pub(crate) struct OwnsAccessibility;

/// What the look of a button follows from.
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent facts of a button's state"
)]
#[derive(Debug, Copy, Clone)]
pub(crate) struct ButtonState {
    pub(crate) disabled: bool,
    pub(crate) pressed: bool,
    pub(crate) hovered: bool,
    pub(crate) on: bool,
}

impl ButtonState {
    /// `toggle` is `None` for a button that is no toggle.
    pub(crate) const fn new(
        disabled: bool,
        pressed: bool,
        hovered: bool,
        toggle: Option<&ToggleState>,
    ) -> Self {
        Self {
            disabled,
            pressed,
            hovered,
            on: matches!(toggle, Some(ToggleState(true))),
        }
    }
}

/// Whether a pointer event of this kind can change how a button looks.
pub(crate) const fn changes_look(kind: MouseKind) -> bool {
    // A drag or its end can arrive after `Out` and would bring the hover look back.
    !matches!(
        kind,
        MouseKind::Click(_) | MouseKind::Drag { .. } | MouseKind::DragEnd(_)
    )
}

/// Runs `theme` for a `W` when an `M` is inserted on it or removed from it.
pub(crate) fn restyle_on<W, M, S>(
    app: &mut App,
    theme: impl IntoSystem<In<Option<Entity>>, (), S> + Copy + Send + Sync + 'static,
) where
    W: Component,
    M: Component,
    S: 'static,
{
    app.add_observer(
        move |insert: On<Insert<M>>, widgets: Query<(), With<W>>, mut commands: Commands| {
            let target = insert.event().event_target();
            if widgets.contains(target) {
                commands.run_system_cached_with(theme, Some(target));
            }
        },
    )
    .add_observer(
        move |remove: On<Remove<M>>, widgets: Query<(), With<W>>, mut commands: Commands| {
            let target = remove.event().event_target();
            if widgets.contains(target) {
                commands.run_system_cached_with(theme, Some(target));
            }
        },
    );
}

/// Runs `restyle` for a held entity that passes `F` when a pointer slides on or off it: a finger
/// changes no `Hovered` doing so.
pub(crate) fn restyle_on_slide<F: QueryFilter + 'static>(
    app: &mut App,
    restyle: impl Fn(&mut Commands, Entity) + Send + Sync + 'static,
) {
    app.add_observer(
        move |event: On<MouseEvent>,
              held: Query<(), (F, With<Pressed>)>,
              mut commands: Commands| {
            let target = event.event().event_target();
            if matches!(event.event().kind, MouseKind::Over | MouseKind::Out)
                && held.contains(target)
            {
                restyle(&mut commands, target);
            }
        },
    );
}

/// Runs `restyle` for an entity that passes `F` when it loses `Pressed`, which a release off it
/// does with no event that repaints it.
pub(crate) fn restyle_on_release<F: QueryFilter + 'static>(
    app: &mut App,
    restyle: impl Fn(&mut Commands, Entity) + Send + Sync + 'static,
) {
    app.add_observer(
        move |remove: On<Remove<Pressed>>, widgets: Query<(), F>, mut commands: Commands| {
            let target = remove.event().event_target();
            if widgets.contains(target) {
                restyle(&mut commands, target);
            }
        },
    );
}

/// Writes a button's accessible name and toggled state, on a difference only.
pub(crate) fn sync_button(
    node: &mut Mut<AccessibilityNode>,
    name: &str,
    toggle: Option<&ToggleState>,
) {
    sync_label(node, name);
    sync_toggled(node, toggle.map(|toggle| toggle.0));
}

/// A button component that holds its accessible name.
pub(crate) trait ButtonName: Component {
    fn button_name(&self) -> &str;
}

/// Runs [`sync_button`] for the `W`s that pass `F` whose node, name or [`ToggleState`] changed.
pub(crate) fn sync_toggle_buttons<W: ButtonName, F: QueryFilter + 'static>(
    mut buttons: ParamSet<(
        Query<
            (&W, Option<&ToggleState>, &mut AccessibilityNode),
            (
                F,
                Or<(Changed<AccessibilityNode>, Changed<W>, Changed<ToggleState>)>,
            ),
        >,
        Query<(&W, Option<&ToggleState>, &mut AccessibilityNode), F>,
    )>,
    mut untoggled: RemovedComponents<ToggleState>,
) {
    for (button, toggle, mut node) in &mut buttons.p0() {
        sync_button(&mut node, button.button_name(), toggle);
    }
    let mut all = buttons.p1();
    for entity in untoggled.read() {
        if let Ok((button, toggle, mut node)) = all.get_mut(entity) {
            sync_button(&mut node, button.button_name(), toggle);
        }
    }
}
