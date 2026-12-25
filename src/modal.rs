//! `Modal`: a `Panel` on a dimmed backdrop that covers the window and keeps input in the dialog.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::system::SystemParam;
use bevy::ecs::world::DeferredWorld;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::tab_navigation::{NavAction, TabGroup, TabIndex, TabNavigation};
use bevy::input_focus::{
    AcquireFocus, FocusCause, FocusedInput, InputFocus, InputFocusSystems, InputFocusVisible,
};
use bevy::prelude::*;
use bevy::ui::FixedNode;

use crate::combo::ComboState;
use crate::float::{Float, WINDOW_MARGIN};
use crate::focus::is_hidden;
use crate::panel::{PANEL_WIDTH_PX, Panel, PanelClosed};
use crate::popup::FocusReturn;
use crate::theme::{Theme, one_or_all};
use crate::toast::ToastButtons;

/// Above the app's UI, below the popups (1000) a modal may hold.
const MODAL_Z: i32 = 900;

/// Registers the systems and observers of [`Modal`].
#[derive(Copy, Clone, Debug)]
pub struct ModalPlugin;

impl Plugin for ModalPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(close_on_escape)
            .add_observer(keep_focus_on_press)
            .add_observer(tab_through_toasts)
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

/// Where an opening modal puts the focus instead of its dialog, which it then keeps in its
/// contents: a press on nothing leaves the focus where it is.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct InitialFocus(pub(crate) Entity);

/// A dialog: a [`Panel`] centered on a backdrop that covers the window.
///
/// Spawn it as a child of the app's UI root. While it is open, the backdrop takes all pointer
/// and touch input and Tab stays inside, except that it also reaches the buttons of the showing
/// [`Toast`](crate::toast::Toast)s. Escape and the panel's close button close it and
/// trigger [`ModalClosed`]; a click on the backdrop does not. The app spawns contents into the
/// panel named by [`ModalRefs`], and opens or closes it with [`ModalState`].
///
/// A [`TabGroup`] of the app inside a modal is not supported: leave it out, and its controls are
/// in the modal's Tab order.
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
#[component(immutable, on_insert = Self::on_insert, on_add = Self::on_add)]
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

    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(
            world,
            context.entity,
            backdrop_node(),
            position_type,
            left,
            top,
            width,
            height,
            justify_content,
            align_items,
            padding
        );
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
    refs: Query<(&ModalRefs, Option<&InitialFocus>), Without<FocusReturn>>,
    open: Query<&GlobalZIndex, (With<FocusReturn>, With<ModalRefs>)>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let modal = modal.0;
    let Ok((refs, initial)) = refs.get(modal) else {
        return;
    };
    let z = open.iter().map(|z| z.0 + 1).max().unwrap_or(MODAL_Z);
    commands
        .entity(modal)
        .insert((FocusReturn(focus.get()), GlobalZIndex(z)));
    focus.set(home(*refs, initial), FocusCause::Navigated);
}

/// Where the focus of a modal goes when nothing in it has it.
fn home(refs: ModalRefs, initial: Option<&InitialFocus>) -> Entity {
    initial.map_or(refs.panel, |initial| initial.0)
}

/// The open modals, with what is needed to pick the top one.
#[derive(SystemParam)]
struct OpenModals<'w, 's> {
    open: Query<
        'w,
        's,
        (
            Entity,
            &'static GlobalZIndex,
            &'static ModalRefs,
            Option<&'static InitialFocus>,
        ),
        With<FocusReturn>,
    >,
    shown: Query<'w, 's, (Option<&'static Node>, Option<&'static InheritedVisibility>)>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl OpenModals<'_, '_> {
    fn top(&self) -> Option<(Entity, ModalRefs, Option<&InitialFocus>)> {
        self.open
            .iter()
            .filter(|(modal, ..)| !is_hidden(*modal, &self.shown, &self.parents))
            .max_by_key(|(_, z, ..)| z.0)
            .map(|(modal, _, refs, initial)| (modal, *refs, initial))
    }
}

/// Returns a focus that was cleared or has left the top modal and the toasts beside it, so Tab
/// cannot reach behind it.
fn keep_focus_in_modal(
    modals: OpenModals,
    toasts: ToastButtons,
    parents: Query<&ChildOf>,
    mut focus: ResMut<InputFocus>,
) {
    let Some((modal, refs, initial)) = modals.top() else {
        return;
    };
    let allowed = focus.get().is_some_and(|focused| {
        focused == modal
            || parents.iter_ancestors(focused).any(|a| a == modal)
            || toasts.contains(focused, modal)
    });
    if !allowed {
        focus.set(home(refs, initial), FocusCause::Navigated);
    }
}

/// Joins the toasts' buttons to the Tab cycle of the top modal, after the dialog's own stops.
///
/// Takes Tab only where it would leave one of the two; Bevy moves it otherwise.
fn tab_through_toasts(
    mut input: On<FocusedInput<KeyboardInput>>,
    modals: OpenModals,
    toasts: ToastButtons,
    navigation: TabNavigation,
    stops: Query<&TabIndex>,
    keys: Res<ButtonInput<KeyCode>>,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
) {
    let key = &input.input;
    if key.key_code != KeyCode::Tab || !key.state.is_pressed() || key.repeat {
        return;
    }
    let Some((modal, refs, _)) = modals.top() else {
        return;
    };
    let target = input.event_target();
    if target != modal && !toasts.is_toast(target) {
        return;
    }
    let buttons = toasts.beside(modal);
    if buttons.is_empty() {
        return;
    }
    let focused = input.original_event_target();
    let back = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let first = navigation.initialize(modal, NavAction::First).ok();
    let last = navigation.initialize(modal, NavAction::Last).ok();
    let next = match buttons.iter().position(|&button| button == focused) {
        Some(at) => {
            let neighbor = if back {
                at.checked_sub(1)
            } else {
                at.checked_add(1)
            };
            let dialog = if back { last } else { first };
            neighbor
                .and_then(|at| buttons.get(at).copied())
                .or_else(|| Some(dialog.unwrap_or(refs.panel)))
        }
        None if target != modal => None,
        None if back => {
            let is_stop = stops.get(focused).is_ok_and(|index| index.0 >= 0);
            (!is_stop || first == Some(focused))
                .then(|| buttons.last().copied())
                .flatten()
        }
        None => (first.is_none() || last == Some(focused))
            .then(|| buttons.first().copied())
            .flatten(),
    };
    let Some(next) = next else {
        return;
    };
    input.propagate(false);
    focus.set(next, FocusCause::Navigated);
    visible.0 = true;
}

/// A press on nothing focusable inside a modal focuses its dialog instead of clearing the focus.
fn keep_focus_on_press(
    mut acquire: On<AcquireFocus>,
    modals: Query<(&ModalRefs, Option<&InitialFocus>), With<Modal>>,
    floats: Query<(), With<Float>>,
    parents: Query<&ChildOf>,
    mut focus: ResMut<InputFocus>,
) {
    let modal = acquire.focused_entity;
    let Ok((refs, initial)) = modals.get(modal) else {
        return;
    };
    acquire.propagate(false);
    let inside = focus
        .get()
        .is_some_and(|focused| parents.iter_ancestors(focused).any(|a| a == modal));
    if initial.is_some() && inside {
        return;
    }
    // A press in a popup leaves the focus on its list, or the popup would close.
    let pressed = acquire.original_event_target();
    let in_popup = std::iter::once(pressed)
        .chain(parents.iter_ancestors(pressed))
        .any(|entity| floats.contains(entity));
    let home = home(*refs, initial);
    if !in_popup && focus.get() != Some(home) {
        focus.set(home, FocusCause::Navigated);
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
    // An open popup goes first, also when the focus has left it.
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
    for mut background in one_or_all(&mut modals, modal.0) {
        background.set_if_neq(BackgroundColor(theme.colors().backdrop));
    }
}
