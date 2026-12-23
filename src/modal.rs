//! `Modal`: a `Panel` on a dimmed backdrop that covers the window and keeps input in the dialog.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::input_focus::{AcquireFocus, FocusCause, FocusedInput, InputFocus, InputFocusSystems};
use bevy::prelude::*;
use bevy::ui::FixedNode;
use itertools::Either;

use crate::combo::ComboState;
use crate::float::{Float, WINDOW_MARGIN};
use crate::focus::is_hidden;
use crate::panel::{PANEL_WIDTH_PX, Panel, PanelClosed};
use crate::theme::Theme;

/// Above the app's UI, below the popups (1000) a modal may hold.
const MODAL_Z: i32 = 900;

/// Registers the systems and observers of [`Modal`].
#[derive(Copy, Clone, Debug)]
pub struct ModalPlugin;

impl Plugin for ModalPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(close_on_escape)
            .add_observer(keep_focus_on_press)
            .add_systems(
                PreUpdate,
                keep_focus_in_modal.before(InputFocusSystems::Dispatch),
            )
            .add_systems(
                Update,
                (|| None::<Entity>)
                    .pipe(theme_modals)
                    .run_if(resource_changed::<Theme>),
            );
    }
}

/// A dialog: a [`Panel`] centered on a backdrop that covers the window.
///
/// Spawn it as a child of the app's UI root. While it is open, the backdrop takes all pointer
/// and touch input and Tab stays inside. Escape and the panel's close button close it and
/// trigger [`ModalClosed`]; a click on the backdrop does not. The app spawns contents into the
/// panel named by [`ModalRefs`], and opens or closes it with [`ModalState`].
///
/// Immutable: insert a new value to change the panel.
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::modal::Modal;
///
/// fn edit(mut modals: Query<&mut Modal>) {}
/// ```
#[derive(Component, Clone, Debug, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert)]
#[require(
    ModalState,
    Node = backdrop_node(),
    FixedNode,
    GlobalZIndex(MODAL_Z),
    BackgroundColor,
    TabGroup = TabGroup::modal(),
    Name::new("Modal"),
)]
pub struct Modal {
    /// The dialog itself; its title names the modal.
    pub panel: Panel,
}

fn backdrop_node() -> Node {
    Node {
        display: Display::None,
        position_type: PositionType::Absolute,
        left: Val::ZERO,
        top: Val::ZERO,
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        padding: UiRect::all(Val::Px(WINDOW_MARGIN)),
        ..default()
    }
}

impl Modal {
    /// A modal showing `panel`.
    #[must_use]
    pub const fn new(panel: Panel) -> Self {
        Self { panel }
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let modal = context.entity;
        let mut commands = world.commands();
        // Test for existing parts inside the command: two inserts before a flush build them once.
        commands.run_system_cached_with(spawn_missing_panel, modal);
        commands.run_system_cached_with(sync_state, modal);
        commands.run_system_cached_with(theme_modals, Some(modal));
    }
}

/// Whether a [`Modal`] is showing. A new modal is open.
#[derive(Component, Debug, Default, Copy, Clone, Eq, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert)]
pub enum ModalState {
    /// The modal is showing and has the focus.
    #[default]
    Open,
    /// The modal is hidden.
    Closed,
}

impl ModalState {
    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(sync_state, context.entity);
    }
}

/// The entities of a [`Modal`].
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::modal::ModalRefs;
///
/// fn edit(mut refs: Query<&mut ModalRefs>) {}
/// ```
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct ModalRefs {
    panel: Entity,
}

impl ModalRefs {
    /// The [`Panel`]; its [`PanelRefs`](crate::panel::PanelRefs) name the body and footer.
    #[must_use]
    pub const fn panel(&self) -> Entity {
        self.panel
    }
}

/// Triggered on a [`Modal`] when Escape or its close button has closed it.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct ModalClosed {
    /// The closed modal.
    pub entity: Entity,
}

/// On a modal that is open: where the focus goes when it closes.
#[derive(Component, Clone, Copy, Debug)]
#[component(immutable, on_remove = Self::on_remove)]
struct FocusReturn(Option<Entity>);

impl FocusReturn {
    fn on_remove(mut world: DeferredWorld, context: HookContext) {
        let modal = context.entity;
        let Some(&Self(to)) = world.get::<Self>(modal) else {
            return;
        };
        let Some(focused) = world.get_resource::<InputFocus>().map(InputFocus::get) else {
            return;
        };
        // Focus the app has moved elsewhere stays there.
        let mut current = focused;
        while let Some(entity) = current
            && entity != modal
        {
            current = world.get::<ChildOf>(entity).map(ChildOf::parent);
        }
        if focused.is_some() && current.is_none() {
            return;
        }
        let to = to.filter(|&entity| world.get_entity(entity).is_ok());
        if let Some(mut focus) = world.get_resource_mut::<InputFocus>() {
            match to {
                Some(entity) => focus.set(entity, FocusCause::Navigated),
                None => focus.clear(),
            }
        }
    }
}

fn spawn_missing_panel(
    modal: In<Entity>,
    modals: Query<(&Modal, Option<&ModalRefs>)>,
    mut commands: Commands,
) {
    let modal = modal.0;
    let Ok((config, refs)) = modals.get(modal) else {
        return;
    };
    if let Some(refs) = refs {
        commands.entity(refs.panel).insert(config.panel.clone());
        return;
    }
    let mut dialog = accesskit::Node::new(Role::Dialog);
    dialog.set_modal();
    let panel = commands
        .spawn((
            config.panel.clone(),
            Node {
                flex_direction: FlexDirection::Column,
                width: Val::Px(PANEL_WIDTH_PX),
                max_width: Val::Percent(100.0),
                max_height: Val::Percent(100.0),
                ..default()
            },
            AccessibilityNode::from(dialog),
            ChildOf(modal),
        ))
        .observe(move |_: On<PanelClosed>, mut commands: Commands| {
            commands.run_system_cached_with(dismiss, modal);
        })
        .id();
    commands.entity(modal).insert(ModalRefs { panel });
}

/// Closes an open modal for the user, and tells the app.
fn dismiss(modal: In<Entity>, states: Query<&ModalState>, mut commands: Commands) {
    let modal = modal.0;
    if states.get(modal) == Ok(&ModalState::Open) {
        commands.entity(modal).insert(ModalState::Closed);
        commands.trigger(ModalClosed { entity: modal });
    }
}

/// Brings the modal in step with its [`ModalState`].
fn sync_state(
    modal: In<Entity>,
    mut modals: Query<(&ModalState, &mut Node, Has<FocusReturn>), With<Modal>>,
    combos: Query<(Entity, &ComboState)>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    let modal = modal.0;
    let Ok((&state, mut node, opened)) = modals.get_mut(modal) else {
        return;
    };
    let display = match state {
        ModalState::Open => Display::Flex,
        ModalState::Closed => Display::None,
    };
    if node.display != display {
        node.display = display;
    }
    match state {
        ModalState::Open if !opened => {
            // A popup left open behind would sit above the backdrop.
            for combo in open_combos(&combos, &parents, modal, false) {
                commands.entity(combo).insert(ComboState::Closed);
            }
            commands.run_system_cached_with(take_focus, modal);
        }
        ModalState::Closed if opened => {
            // A popup is a `FixedNode`: hiding the modal does not hide it.
            for combo in open_combos(&combos, &parents, modal, true) {
                commands.entity(combo).insert(ComboState::Closed);
            }
            commands.entity(modal).remove::<FocusReturn>();
        }
        _ => {}
    }
}

/// The combos with an open popup that are `inside` the modal, or else outside it.
fn open_combos(
    combos: &Query<(Entity, &ComboState)>,
    parents: &Query<&ChildOf>,
    modal: Entity,
    inside: bool,
) -> impl Iterator<Item = Entity> {
    combos.iter().filter_map(move |(combo, &state)| {
        let within = parents.iter_ancestors(combo).any(|a| a == modal);
        (state == ComboState::Open && within == inside).then_some(combo)
    })
}

/// Stacks a newly opened modal above the open ones and moves the focus to its dialog.
fn take_focus(
    modal: In<Entity>,
    refs: Query<&ModalRefs, Without<FocusReturn>>,
    open: Query<&GlobalZIndex, With<FocusReturn>>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let modal = modal.0;
    let Ok(refs) = refs.get(modal) else {
        return;
    };
    let z = open.iter().map(|z| z.0 + 1).max().unwrap_or(MODAL_Z);
    commands
        .entity(modal)
        .insert((FocusReturn(focus.get()), GlobalZIndex(z)));
    focus.set(refs.panel, FocusCause::Navigated);
}

/// Returns a focus that was cleared or has left the top modal, so Tab cannot reach behind it.
fn keep_focus_in_modal(
    open: Query<(Entity, &GlobalZIndex, &ModalRefs), With<FocusReturn>>,
    shown: Query<(Option<&Node>, Option<&InheritedVisibility>)>,
    parents: Query<&ChildOf>,
    mut focus: ResMut<InputFocus>,
) {
    let Some((modal, _, refs)) = open
        .iter()
        .filter(|(modal, ..)| !is_hidden(*modal, &shown, &parents))
        .max_by_key(|(_, z, _)| z.0)
    else {
        return;
    };
    let inside = focus.get().is_some_and(|focused| {
        focused == modal || parents.iter_ancestors(focused).any(|a| a == modal)
    });
    if !inside {
        focus.set(refs.panel, FocusCause::Navigated);
    }
}

/// A press on nothing focusable inside a modal focuses its dialog instead of clearing the focus.
fn keep_focus_on_press(
    mut acquire: On<AcquireFocus>,
    modals: Query<&ModalRefs, With<Modal>>,
    floats: Query<(), With<Float>>,
    parents: Query<&ChildOf>,
    mut focus: ResMut<InputFocus>,
) {
    let Ok(refs) = modals.get(acquire.focused_entity) else {
        return;
    };
    acquire.propagate(false);
    // A press in a popup leaves the focus on its list, or the popup would close.
    let pressed = acquire.original_event_target();
    let in_popup = std::iter::once(pressed)
        .chain(parents.iter_ancestors(pressed))
        .any(|entity| floats.contains(entity));
    if !in_popup && focus.get() != Some(refs.panel) {
        focus.set(refs.panel, FocusCause::Navigated);
    }
}

fn close_on_escape(
    mut input: On<FocusedInput<KeyboardInput>>,
    modals: Query<&ModalState, With<Modal>>,
    combos: Query<(Entity, &ComboState)>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    let modal = input.event_target();
    let Ok(&ModalState::Open) = modals.get(modal) else {
        return;
    };
    let key = &input.event().input;
    if key.key_code != KeyCode::Escape {
        return;
    }
    let close = key.state.is_pressed() && !key.repeat;
    input.propagate(false);
    if !close {
        return;
    }
    // An open popup goes first, also when the focus has left it, as after a
    // Tab away with the pointer on it.
    let mut popup_closed = false;
    for combo in open_combos(&combos, &parents, modal, true) {
        commands.entity(combo).insert(ComboState::Closed);
        popup_closed = true;
    }
    if !popup_closed {
        commands.run_system_cached_with(dismiss, modal);
    }
}

fn theme_modals(
    modal: In<Option<Entity>>,
    theme: Res<Theme>,
    mut modals: Query<&mut BackgroundColor, With<Modal>>,
) {
    let iter = if let Some(modal) = modal.0 {
        Either::Left(modals.get_mut(modal).into_iter())
    } else {
        Either::Right(modals.iter_mut())
    };
    for mut background in iter {
        background.set_if_neq(BackgroundColor(theme.colors().backdrop));
    }
}
