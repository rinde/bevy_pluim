//! What the buttons share: their state, the restyle on a marker and their accessibility node.

#![expect(clippy::redundant_pub_crate, reason = "pub would trip unreachable_pub")]

use bevy::a11y::AccessibilityNode;
use bevy::ecs::query::QueryFilter;
use bevy::picking::events::PointerState;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::Button;

use crate::MouseKind;
use crate::focus::{sync_label, sync_toggled};
use crate::icon_button::ToggleState;

/// Lets only a primary button or a finger activate a headless [`Button`], which takes any.
#[derive(Debug, Copy, Clone)]
pub(crate) struct PrimaryPressPlugin;

impl Plugin for PrimaryPressPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RejectedPress>()
            .add_observer(reject_other_presses)
            .add_observer(drop_rejected_press);
    }
}

/// The button that is about to get a [`Pressed`] it must not keep.
#[derive(Resource, Debug, Default)]
struct RejectedPress(Option<Entity>);

// Bevy's observer only queues its `Pressed`, so this runs first whatever their order.
fn reject_other_presses(
    press: On<PointerPress>,
    buttons: Query<(Has<Pressed>, Has<InteractionDisabled>), With<Button>>,
    pointers: Option<Res<PointerState>>,
    parents: Query<&ChildOf>,
    mut rejected: ResMut<RejectedPress>,
    mut commands: Commands,
) {
    let Ok((pressed, disabled)) = buttons.get(press.entity) else {
        return;
    };
    let pointer = press.pointer.id;
    let other_held = pointers.is_some_and(|pointers| {
        [PointerButton::Secondary, PointerButton::Middle]
            .into_iter()
            .filter_map(|button| pointers.get(pointer, button))
            .flat_map(|held| held.pressing.keys())
            // Picking records the hovered node, which may be a child of the button.
            .any(|&held| {
                held == press.entity || parents.iter_ancestors(held).any(|a| a == press.entity)
            })
    });
    if press.button == PointerButton::Primary && !other_held {
        rejected.0 = None;
    } else if pressed {
        // Bevy would activate on the click of any button while the primary one holds it.
        commands.entity(press.entity).try_remove::<Pressed>();
    } else if !disabled {
        rejected.0 = Some(press.entity);
    }
}

fn drop_rejected_press(
    add: On<Add<Pressed>>,
    mut rejected: ResMut<RejectedPress>,
    mut commands: Commands,
) {
    let entity = add.event().event_target();
    if rejected.0 == Some(entity) {
        rejected.0 = None;
        commands.entity(entity).try_remove::<Pressed>();
    }
}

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
    // A `Drag` can arrive after `Out` and would bring the hover look back.
    !matches!(kind, MouseKind::Click(_) | MouseKind::Drag { .. })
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
