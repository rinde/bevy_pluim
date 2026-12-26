//! The controller of the combo popups and the popover: the open state, placement, button look,
//! the ways a popup closes and what opening and closing does.

#![expect(
    clippy::redundant_pub_crate,
    reason = "the module is crate-private, while its items keep pub(crate) to say how far they reach (pub would trip unreachable_pub), as in focus.rs"
)]

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::camera::visibility::VisibilitySystems;
use bevy::ecs::entity::{EntityHashMap, EntityHashSet};
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::query::QueryData;
use bevy::ecs::system::SystemParam;
use bevy::ecs::world::DeferredWorld;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{
    FocusCause, FocusLost, FocusedInput, InputFocus, InputFocusSystems, InputFocusVisible,
};
use bevy::picking::backend::HitData;
use bevy::picking::hover::{HoverMap, Hovered, PreviousHoverMap};
use bevy::picking::pointer::{
    PointerAction, PointerButton, PointerId, PointerInput, PointerPressState,
};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::ui::{
    ComputedNode, InteractionDisabled, Pressed, Selected, UiGlobalTransform, UiSystems,
};
use bevy::ui_widgets::{Activate, ActiveDescendant};

use crate::HoverLock;
use crate::color_palette;
use crate::filter_combo;
use crate::float::{
    FLOAT_Z, Float, UiViewport, VerticalFit, WINDOW_MARGIN, fit_at_point, fit_vertically,
    keep_in_window_x, z_above,
};
use crate::focus::{
    FOCUS_RING_REACH, HiddenDirty, Unreachable, clear_label, collect_hidden_changes, is_hidden,
    sync_controls, sync_label, sync_role, sync_value,
};
use crate::list;
use crate::numeric_stepper::FinishEditors;
use crate::popover::{self, PopoverState};
use crate::primary_press::Holders;
use crate::scroll_area::{PopupScrollBar, TouchPans, step_flings, update_scroll_position};
use crate::select::{Selection, SelectionParam, SelectionValue};
use crate::theme::Theme;

/// The distance between a palette button and its popup.
const PALETTE_GAP: f32 = 3.0;

/// The distance between a popover and its anchor.
const POPOVER_GAP: f32 = 4.0;

/// The height a palette popup grows to with its content.
pub(crate) const PALETTE_MAX_HEIGHT: f32 = 250.0;

/// Registers the systems shared by the combos and the popover.
#[derive(Debug, Copy, Clone)]
pub(crate) struct PopupPlugin;

impl Plugin for PopupPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, close_on_outside_click)
            .add_systems(
                Update,
                close_on_ancestor_scroll
                    .after(update_scroll_position)
                    .after(step_flings),
            )
            // After every system that restyles or changes a button.
            .add_systems(Last, (style_buttons, sleep_closed_popups))
            .add_systems(PostUpdate, remove_root_nodes.before(UiSystems::PostLayout))
            // After a stepper has given its button the focus back.
            .add_systems(Last, refocus_popovers.after(FinishEditors))
            .add_systems(
                PostUpdate,
                (
                    (follow_open_popups, reveal_placed_popups)
                        .chain()
                        .before(UiSystems::Layout),
                    // Shown before visibility propagates, it would draw with the old layout.
                    place_opened_popups
                        .after(UiSystems::PostLayout)
                        .after(VisibilitySystems::VisibilityPropagate),
                ),
            )
            // Before the focus events: their observer needs fresh visibility, and would else
            // close the combo first, leaving its popup unhidden for a frame. Before the placing,
            // which drops the phase that marks a combo as just opened.
            .add_systems(
                PostUpdate,
                close_hidden_popups
                    .after(collect_hidden_changes)
                    .before(place_opened_popups)
                    .before(InputFocusSystems::FocusChangeEvents),
            )
            .add_observer(on_insert_state)
            .add_observer(on_disabled_added)
            .add_observer(on_disabled_inserted)
            .add_observer(on_disabled_removed)
            .add_observer(on_parts_inserted);
    }
}

/// Whether the popup of a [`Combo`](crate::combo::Combo), a
/// [`FilterCombo`](crate::filter_combo::FilterCombo) or a
/// [`ColorPaletteCombo`](crate::color_palette_combo::ColorPaletteCombo) is showing.
#[derive(Component, Debug, Copy, Clone, Eq, PartialEq, Reflect)]
#[reflect(Component)]
#[type_path = "bevy_pluim::combo"]
#[component(immutable, on_insert=Self::on_insert)]
pub enum ComboState {
    /// The popup is showing.
    Open,
    /// The popup is hidden.
    Closed,
}

impl ComboState {
    /// The other state.
    #[must_use]
    pub const fn inverse(&self) -> Self {
        match self {
            Self::Open => Self::Closed,
            Self::Closed => Self::Open,
        }
    }

    /// What opening and closing does to every kind of combo.
    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let entity = world.entity(context.entity);
        let (Some(&state), Some(&parts)) = (entity.get::<Self>(), entity.get::<PopupParts>())
        else {
            return;
        };
        let open = state == Self::Open;
        show_popup(&mut world.commands(), open, parts);
        // Closing takes the focus back from anything in the popup.
        let focus_to = if open {
            Some(parts.focus)
        } else {
            world
                .get_resource::<InputFocus>()
                .and_then(InputFocus::get)
                .filter(|&focused| is_within(&world, focused, parts.popup))
                .map(|_| parts.button)
        };
        if let Some(to) = focus_to
            && let Some(mut focus) = world.get_resource_mut::<InputFocus>()
        {
            focus.set(to, FocusCause::Navigated);
        }
        if let Some(mut node) = world.get_mut::<AccessibilityNode>(parts.button)
            && node.is_expanded() != Some(open)
        {
            node.set_expanded(open);
        }
    }
}

/// Which combo a popup belongs to, for where the three differ.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum PopupKind {
    List,
    Filter,
    Palette,
    Popover,
}

/// The parts of a combo or popover the controller works on, on the widget itself.
///
/// A popover's `button` is its anchor, and its `popup`, `focus` and `list` are the popover.
#[derive(Component, Debug, Copy, Clone)]
pub(crate) struct PopupParts {
    pub(crate) kind: PopupKind,
    pub(crate) button: Entity,
    /// The `Float` that shows and is placed.
    pub(crate) popup: Entity,
    /// Takes the focus, and is a tab stop only while open.
    pub(crate) focus: Entity,
    /// The options, whose scroll bar counts as part of the popup.
    pub(crate) list: Entity,
    /// A second control in the popup that takes the focus.
    pub(crate) footer: Option<Entity>,
}

/// A combo or popover as the controller sees it.
#[derive(QueryData)]
pub(crate) struct Popup {
    entity: Entity,
    parts: &'static PopupParts,
    combo: Option<Ref<'static, ComboState>>,
    popover: Option<Ref<'static, PopoverState>>,
}

impl PopupItem<'_, '_> {
    fn is_open(&self) -> bool {
        self.combo.as_deref() == Some(&ComboState::Open)
            || self.popover.as_deref() == Some(&PopoverState::Open)
    }

    /// Closes it for the user, which a popover tells the app about.
    fn close(&self, commands: &mut Commands) {
        if self.parts.kind == PopupKind::Popover {
            commands.run_system_cached_with(popover::dismiss, self.entity);
        } else {
            commands.entity(self.entity).insert(ComboState::Closed);
        }
    }
}

/// On an open popover or modal: where the focus goes when it closes.
#[derive(Component, Clone, Copy, Debug)]
#[component(immutable, on_remove = Self::on_remove)]
pub(crate) struct FocusReturn(pub(crate) Option<Entity>);

impl FocusReturn {
    fn on_remove(mut world: DeferredWorld, context: HookContext) {
        let owner = context.entity;
        let Some(&Self(to)) = world.get::<Self>(owner) else {
            return;
        };
        let Some(focused) = world.get_resource::<InputFocus>().map(InputFocus::get) else {
            return;
        };
        // Focus the app has moved elsewhere stays there.
        if focused.is_some_and(|focused| !is_within(&world, focused, owner)) {
            return;
        }
        let to = to.filter(|&entity| world.get_entity(entity).is_ok() && is_shown(&world, entity));
        if let Some(mut focus) = world.get_resource_mut::<InputFocus>() {
            match to {
                Some(entity) => focus.set(entity, FocusCause::Navigated),
                None => focus.clear(),
            }
        }
    }
}

/// Whether `entity` is `ancestor` or inside it, for a hook.
fn is_within(world: &DeferredWorld, entity: Entity, ancestor: Entity) -> bool {
    let mut current = Some(entity);
    while let Some(entity) = current
        && entity != ancestor
    {
        current = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }
    current.is_some()
}

/// [`is_hidden`] negated, for a hook.
fn is_shown(world: &DeferredWorld, entity: Entity) -> bool {
    if world
        .get::<InheritedVisibility>(entity)
        .is_some_and(|visibility| !visibility.get())
    {
        return false;
    }
    let mut current = Some(entity);
    while let Some(entity) = current {
        if world
            .get::<Node>(entity)
            .is_some_and(|node| node.display == Display::None)
        {
            return false;
        }
        current = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }
    true
}

/// What a popup that has just opened or closed still has to do, on the widget itself.
#[derive(Component, Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) enum PopupPhase {
    /// Open and hidden until layout has sized it.
    Placing,
    /// A list popup placed last frame, with its row still to reveal in the capped height.
    Revealing,
    /// Closed, with contents still to drop.
    Sleeping,
}

/// On a popover opened at a point rather than beside its anchor, until it closes: the point, in
/// UI coordinates. Its [`PopupParts::button`] is then the node it was opened on.
#[derive(Component, Debug, Copy, Clone)]
pub(crate) struct AtPoint(pub(crate) Vec2);

/// Gives a newly built combo its `refs` and `parts`, in the [`ComboState`] the app spawned it with,
/// else closed. A disabled combo is closed.
pub(crate) fn insert_parts(
    commands: &mut Commands,
    combo: Entity,
    refs: impl Bundle,
    parts: PopupParts,
) {
    commands
        .entity(combo)
        .queue(move |mut combo: EntityWorldMut| {
            let state = combo
                .get::<ComboState>()
                .copied()
                .filter(|_| !combo.contains::<InteractionDisabled>())
                .unwrap_or(ComboState::Closed);
            // Inserted together: `ComboState`'s hook needs the parts to open the popup.
            combo.insert((state, refs, parts));
        });
}

/// The node a popover last opened beside: the popover counts as inside whatever holds that node.
///
/// Stays after closing, for the press that closed it.
#[derive(Component, Debug, Copy, Clone)]
pub(crate) struct Beside(pub(crate) Entity);

/// Toggles `combo` when its button activates.
pub(crate) fn toggle_on_activate(
    combo: Entity,
) -> impl Fn(On<Activate>, Query<&ComboState>, Commands) {
    move |_, states, mut commands| {
        if let Ok(state) = states.get(combo) {
            commands.entity(combo).insert(state.inverse());
        }
    }
}

/// Closes `owner` on a key pressed on its focus target, see [`key_closes`].
pub(crate) fn close_on_key(
    owner: Entity,
) -> impl Fn(On<FocusedInput<KeyboardInput>>, Query<Popup>, SelectionParam, Commands) {
    move |mut input, popups, selections, mut commands| {
        let Ok(popup) = popups.get(owner) else {
            return;
        };
        if !popup.is_open() || !key_closes(&input.event().input, selections.get(owner)) {
            return;
        }
        let key = &input.event().input;
        let escape = key.key_code == KeyCode::Escape;
        // A held Escape that closed an inner popup must not go on to close the popover.
        let held = popup.parts.kind == PopupKind::Popover && key.repeat;
        // An Escape that closed the popup must not also close a modal around it.
        if escape {
            input.propagate(false);
        }
        if !held {
            popup.close(&mut commands);
        }
    }
}

/// Whether a key pressed in an open popup closes it: Escape, or a first press of Enter or Space
/// unless the selection allows many.
fn key_closes(input: &KeyboardInput, selection: Option<&SelectionValue>) -> bool {
    if !input.state.is_pressed() {
        return false;
    }
    match input.key_code {
        KeyCode::Escape => true,
        // `Button` stops only the first press, so a held one reaches here from a control in a row.
        KeyCode::Enter | KeyCode::Space => {
            !input.repeat && selection.is_some_and(|selection| !selection.allow_multiple())
        }
        _ => false,
    }
}

/// On a popover whose contents lost the focus to nothing, until the frame ends.
#[derive(Component, Debug, Copy, Clone)]
struct Unfocused;

/// Gives the focus nobody took to the innermost popover that lost it.
fn refocus_popovers(
    lost: Query<(Popup, &GlobalZIndex), With<Unfocused>>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    if focus.get().is_none()
        && let Some((popover, _)) = lost
            .iter()
            .filter(|(popover, _)| popover.is_open())
            .max_by_key(|(_, z)| z.0)
    {
        focus.set(popover.parts.focus, FocusCause::Navigated);
    }
    for (popover, _) in &lost {
        commands.entity(popover.entity).remove::<Unfocused>();
    }
}

/// Closes `combo` on Escape from the observed node or anything in it, but not from its focus
/// target, which handles its own keys.
pub(crate) fn close_on_escape(
    combo: Entity,
) -> impl Fn(On<FocusedInput<KeyboardInput>>, Query<(&ComboState, &PopupParts)>, Commands) {
    move |mut input, combos, mut commands| {
        let Ok((&ComboState::Open, parts)) = combos.get(combo) else {
            return;
        };
        let key = &input.event().input;
        if key.state.is_pressed()
            && key.key_code == KeyCode::Escape
            && input.original_event_target() != parts.focus
        {
            input.propagate(false);
            commands.entity(combo).insert(ComboState::Closed);
        }
    }
}

/// Closes `owner` when the focus leaves its popup from its focus target, its footer or a control
/// in it; observe it on [`PopupParts::popup`], which those focus losses bubble to.
///
/// A click inside the popup or a press on the button keeps it open and returns the focus; focus
/// nobody took otherwise goes back to the button, unless the widget is hidden. A popover stays open
/// on that and takes the focus itself. A resting pointer does not keep a popup open when the focus
/// moves elsewhere.
pub(crate) fn close_on_focus_lost(
    owner: Entity,
) -> impl Fn(
    On<FocusLost>,
    Query<Popup>,
    PopupPointers,
    Query<(Option<&Node>, Option<&InheritedVisibility>)>,
    Res<InputFocusVisible>,
    ResMut<InputFocus>,
    Commands,
) {
    move |_, popups, pointers, shown, focus_visible, mut focus, mut commands| {
        let Ok(popup) = popups.get(owner) else {
            return;
        };
        let parts = *popup.parts;
        let popover = parts.kind == PopupKind::Popover;
        let open = popup.is_open();
        // A popover that is opening is hidden itself, so what is around it counts.
        let hidden = if popover {
            is_hidden(parts.button, &shown, &pointers.parents)
                || pointers
                    .parents
                    .get(owner)
                    .is_ok_and(|parent| is_hidden(parent.parent(), &shown, &pointers.parents))
        } else {
            is_hidden(owner, &shown, &pointers.parents)
        };
        if hidden {
            if open {
                popup.close(&mut commands);
            }
            return;
        }
        if open {
            // The release on the button toggles the popup; closing here would reopen it.
            if !pointers.points.contains(parts.popup) && pointers.pressed_over(parts.button) {
                // A release elsewhere leaves it open, where Escape still has to reach it.
                if focus.get().is_none_or(|new| new == parts.button) {
                    focus.set(parts.focus, FocusCause::Navigated);
                }
                return;
            }
            // A field in a popover clears the focus on Enter and Escape: that is not leaving.
            if popover && focus.get().is_none() {
                commands.entity(owner).insert(Unfocused);
                return;
            }
            // Keep this above the hover check: a pointer resting on the popup must not hold it open.
            if focus.get() == Some(parts.button) {
                popup.close(&mut commands);
                return;
            }
            // Moving between the popup's own controls is not leaving it.
            if focus
                .get()
                .is_some_and(|new| pointers.inside(new, parts.popup))
            {
                return;
            }
            // A click in the popup clears the focus or hands it to what holds the popup.
            // A press can focus an ancestor, and so can Tab by wrapping, which shows the focus.
            if pointers.over(None, parts.popup)
                && focus.get().is_none_or(|new| {
                    !focus_visible.0
                        && std::iter::once(parts.popup)
                            .chain(pointers.parents.iter_ancestors(parts.popup))
                            .any(|around| around == new)
                })
            {
                if focus.get().is_none() {
                    focus.set(parts.focus, FocusCause::Navigated);
                }
                return;
            }
        }
        if !popover && focus.get().is_none() {
            focus.set(parts.button, FocusCause::Navigated);
        }
        if open {
            popup.close(&mut commands);
            // Tab out of a popover also leaves the popups it was opened from.
            if popover
                && focus_visible.0
                && let Some(new) = focus.get()
            {
                for outer in &popups {
                    if outer.entity != popup.entity
                        && outer.is_open()
                        && pointers.inside(parts.button, outer.parts.popup)
                        && !pointers.inside(new, outer.parts.popup)
                    {
                        outer.close(&mut commands);
                    }
                }
            }
        }
    }
}

/// How a combo's button is colored.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum ButtonLook {
    Resting,
    Highlighted,
    Disabled,
}

/// What the look of a combo's button follows from.
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent facts of a button's state"
)]
#[derive(Debug, Copy, Clone)]
struct ButtonState {
    open: bool,
    hovered: bool,
    pressed: bool,
    disabled: bool,
}

const fn button_look(state: ButtonState) -> ButtonLook {
    if state.disabled {
        ButtonLook::Disabled
    } else if state.open || state.hovered || state.pressed {
        ButtonLook::Highlighted
    } else {
        ButtonLook::Resting
    }
}

/// Colors the button of each combo for its state, writing only on a difference.
fn style_buttons(
    combos: Query<(&ComboState, &PopupParts)>,
    mut buttons: Query<(
        &Hovered,
        Has<Pressed>,
        Has<InteractionDisabled>,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    holders: Holders,
) {
    let colors = theme.colors();
    for (&state, parts) in &combos {
        let Ok((hovered, pressed, disabled, mut background_color, mut border_color)) =
            buttons.get_mut(parts.button)
        else {
            continue;
        };
        // A color button shows that it is disabled with its border.
        let disabled_border = if parts.kind == PopupKind::Palette {
            colors.text_disabled
        } else {
            colors.border
        };
        let (background, border) = match button_look(ButtonState {
            open: state == ComboState::Open,
            hovered: hover_lock.hovered(*hovered),
            pressed: holders.shows_press(parts.button, pressed),
            disabled,
        }) {
            ButtonLook::Highlighted => (colors.background_secondary, colors.border_highlight),
            ButtonLook::Resting => (colors.background_primary, colors.border),
            ButtonLook::Disabled => (colors.background_primary, disabled_border),
        };
        background_color.set_if_neq(BackgroundColor(background));
        border_color.set_if_neq(BorderColor::all(border));
    }
}

/// Marks a button whose [`InteractionDisabled`] comes from its combo, not from the app.
#[derive(Component, Debug, Copy, Clone)]
struct DisabledByCombo;

fn on_disabled_added(
    add: On<Add<InteractionDisabled>>,
    combos: Query<(), With<PopupParts>>,
    mut commands: Commands,
) {
    if combos.contains(add.entity) {
        commands.run_system_cached_with(sync_disabled, add.entity);
    }
}

/// An insert on a button the combo already disabled is the app's, which then owns it.
fn on_disabled_inserted(
    insert: On<Insert<InteractionDisabled>>,
    ours: Query<(), With<DisabledByCombo>>,
    mut commands: Commands,
) {
    if ours.contains(insert.entity) {
        commands
            .entity(insert.entity)
            .try_remove::<DisabledByCombo>();
    }
}

/// Also runs for a button, which stays disabled while its combo is.
fn on_disabled_removed(
    remove: On<Remove<InteractionDisabled>>,
    combos: Query<&PopupParts>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    let entity = remove.entity;
    let combo = if combos.contains(entity) {
        entity
    } else {
        let Ok(parent) = parents.get(entity) else {
            return;
        };
        let parent = parent.parent();
        if combos.get(parent).map(|parts| parts.button) != Ok(entity) {
            return;
        }
        parent
    };
    commands.run_system_cached_with(sync_disabled, combo);
}

fn on_parts_inserted(insert: On<Insert<PopupParts>>, mut commands: Commands) {
    commands.run_system_cached_with(sync_disabled, insert.entity);
}

/// Passes the combo's [`InteractionDisabled`] on to its button, and closes a disabled combo.
fn sync_disabled(
    combo: In<Entity>,
    combos: Query<(&PopupParts, Option<&ComboState>, Has<InteractionDisabled>)>,
    buttons: Query<(Has<InteractionDisabled>, Has<DisabledByCombo>)>,
    mut nodes: Query<&mut AccessibilityNode>,
    mut commands: Commands,
) {
    let Ok((parts, state, disabled)) = combos.get(combo.0) else {
        return;
    };
    // A popover's `button` is its anchor, which is not its to disable.
    if parts.kind == PopupKind::Popover {
        return;
    }
    let Ok((button_disabled, ours)) = buttons.get(parts.button) else {
        return;
    };
    if let Ok(mut node) = nodes.get_mut(parts.button) {
        let wanted = disabled || (button_disabled && !ours);
        if node.is_disabled() != wanted {
            if wanted {
                node.set_disabled();
            } else {
                node.clear_disabled();
            }
        }
    }
    let mut button = commands.entity(parts.button);
    if disabled {
        if !button_disabled {
            // The mark goes on last, or `on_disabled_inserted` takes the insert for the app's.
            button
                .remove::<DisabledByCombo>()
                .insert(InteractionDisabled)
                .insert(DisabledByCombo);
        }
        if state == Some(&ComboState::Open) {
            commands.entity(combo.0).insert(ComboState::Closed);
        }
    } else if ours {
        button.remove::<(DisabledByCombo, InteractionDisabled)>();
    }
}

/// What each pointer's primary button went down on, kept until it lifts.
type Presses = HashMap<PointerId, Vec<Entity>>;

/// A lift of a primary button or finger.
#[derive(Debug)]
struct Release {
    pointer: PointerId,
    pressed_on: Vec<Entity>,
}

/// The primary releases since the last call. Call it every run, so that no press is missed.
fn primary_releases(
    inputs: &mut MessageReader<PointerInput>,
    pointers: &PopupPointers,
    presses: &mut Presses,
) -> Vec<Release> {
    let mut releases = Vec::new();
    for input in inputs.read() {
        let pointer = input.pointer_id;
        match input.action {
            PointerAction::Press(PointerButton::Primary) => {
                presses.insert(pointer, pointers.hovered_by(pointer));
            }
            PointerAction::Release(PointerButton::Primary) => releases.push(Release {
                pointer,
                pressed_on: presses.remove(&pointer).unwrap_or_default(),
            }),
            PointerAction::Cancel => {
                presses.remove(&pointer);
            }
            _ => {}
        }
    }
    releases
}

/// Where the pointers are, fingers included, read from the hover map.
#[derive(SystemParam)]
pub(crate) struct PopupPointers<'w, 's> {
    hover_map: Res<'w, HoverMap>,
    previous: Res<'w, PreviousHoverMap>,
    pressing: Query<'w, 's, (&'static PointerId, &'static PointerPressState)>,
    parents: Query<'w, 's, &'static ChildOf>,
    bars: Query<'w, 's, &'static PopupScrollBar>,
    pans: Res<'w, TouchPans>,
    points: Query<'w, 's, (), With<AtPoint>>,
    beside: Query<'w, 's, &'static Beside>,
}

impl PopupPointers<'_, '_> {
    /// Whether the finger's last press was a scroll pan.
    fn panned(&self, pointer: PointerId) -> bool {
        self.pans.panned(pointer)
    }

    /// A finger that just lifted is gone from the hover map: look it up in the previous one.
    fn hit(&self, pointer: Option<PointerId>, test: impl Fn(Entity) -> bool) -> bool {
        let under = |hits: &EntityHashMap<HitData>| hits.keys().any(|&hit| self.within(hit, &test));
        pointer.map_or_else(
            || self.hover_map.values().any(under),
            |id| {
                self.hover_map
                    .get(&id)
                    .or_else(|| self.previous.get(&id))
                    .is_some_and(under)
            },
        )
    }

    fn hovered_by(&self, pointer: PointerId) -> Vec<Entity> {
        self.hover_map
            .get(&pointer)
            .map_or_else(Vec::new, |hits| hits.keys().copied().collect())
    }

    /// Whether `test` holds for `hit` or anything around it, a popover being around its contents
    /// and its anchor around the popover.
    fn within(&self, hit: Entity, test: &impl Fn(Entity) -> bool) -> bool {
        let mut seen = vec![hit];
        let mut next = 0;
        while let Some(&entity) = seen.get(next) {
            if test(entity) {
                return true;
            }
            next += 1;
            let parent = self.parents.get(entity).ok().map(ChildOf::parent);
            let anchor = self.beside.get(entity).ok().map(|beside| beside.0);
            for around in parent.into_iter().chain(anchor) {
                if !seen.contains(&around) {
                    seen.push(around);
                }
            }
        }
        false
    }

    /// Whether `entity` is `ancestor` or inside it.
    fn inside(&self, entity: Entity, ancestor: Entity) -> bool {
        self.within(entity, &|e| e == ancestor)
    }

    /// Whether the press or the lift of `release` was on `entity` or inside it.
    fn touched(&self, release: &Release, entity: Entity) -> bool {
        let is_entity = |hit| hit == entity;
        self.over(Some(release.pointer), entity)
            || release
                .pressed_on
                .iter()
                .any(|&hit| self.within(hit, &is_entity))
    }

    /// Whether the press or the lift of `release` was on the scroll bar of `list`.
    fn touched_scroll_bar(&self, release: &Release, list: Entity) -> bool {
        let is_bar = |hit| self.bars.get(hit).is_ok_and(|bar| bar.list() == list);
        self.over_scroll_bar(Some(release.pointer), list)
            || release
                .pressed_on
                .iter()
                .any(|&hit| self.within(hit, &is_bar))
    }

    fn over(&self, pointer: Option<PointerId>, entity: Entity) -> bool {
        self.hit(pointer, |hit| hit == entity)
    }

    fn over_scroll_bar(&self, pointer: Option<PointerId>, list: Entity) -> bool {
        self.hit(pointer, |hit| {
            self.bars.get(hit).is_ok_and(|bar| bar.list() == list)
        })
    }

    fn pressed_over(&self, entity: Entity) -> bool {
        self.pressing
            .iter()
            .any(|(&id, press)| press.is_primary_pressed() && self.over(Some(id), entity))
    }
}

/// Whether a primary release closes the popup: only if neither it nor its press was on the
/// button or the popup.
const fn closes_on_outside_release(open: bool, touched_button: bool, touched_popup: bool) -> bool {
    open && !touched_button && !touched_popup
}

/// Closes each open popup on a primary press and release outside its button and popup.
fn close_on_outside_click(
    mut inputs: MessageReader<PointerInput>,
    mut presses: Local<Presses>,
    pointers: PopupPointers,
    popups: Query<Popup>,
    mut commands: Commands,
) {
    for release in primary_releases(&mut inputs, &pointers, &mut presses) {
        if pointers.panned(release.pointer) {
            continue;
        }
        for popup in &popups {
            let parts = popup.parts;
            // A popover just opened was opened by this release, on whatever control did it.
            let just_opened = popup
                .popover
                .as_ref()
                .is_some_and(DetectChanges::is_changed);
            if !just_opened
                && closes_on_outside_release(
                    popup.is_open(),
                    // The node a context menu was opened on is no button of its.
                    !pointers.points.contains(parts.popup)
                        && pointers.touched(&release, parts.button),
                    pointers.touched(&release, parts.popup)
                        || pointers.touched_scroll_bar(&release, parts.list),
                )
            {
                popup.close(&mut commands);
            }
        }
    }
}

/// Closes the popups whose button is under a scroll area that scrolled.
fn close_on_ancestor_scroll(
    popups: Query<Popup>,
    parents: Query<&ChildOf>,
    scrolled: Query<Ref<ScrollPosition>>,
    mut commands: Commands,
) {
    // A new node's position counts as changed, and is no scroll.
    let moved = |entity| {
        scrolled
            .get(entity)
            .is_ok_and(|position| position.is_changed() && !position.is_added())
    };
    for popup in &popups {
        if popup.is_open() && parents.iter_ancestors(popup.parts.button).any(moved) {
            popup.close(&mut commands);
        }
    }
}

/// Closes the open popups that were just hidden, and the combos opened while hidden, leaving
/// their hidden buttons without the focus, and the popovers whose anchor is gone.
fn close_hidden_popups(
    dirty: Res<HiddenDirty>,
    combos: Query<Popup, With<ComboState>>,
    phases: Query<(Entity, &PopupPhase)>,
    popovers: Query<(Popup, Option<&ChildOf>), With<PopoverState>>,
    nodes: Query<(), With<Node>>,
    shown: Query<(Option<&Node>, Option<&InheritedVisibility>)>,
    parents: Query<&ChildOf>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let hidden = |entity| is_hidden(entity, &shown, &parents);
    let opened = phases
        .iter()
        .filter(|&(entity, &phase)| phase == PopupPhase::Placing && !dirty.contains(entity))
        .map(|(entity, _)| entity);
    for entity in dirty.iter().chain(opened) {
        let Ok(combo) = combos.get(entity) else {
            continue;
        };
        if !combo.is_open() || !hidden(entity) {
            continue;
        }
        let popup = combo.parts.popup;
        if focus.get().is_some_and(|focused| {
            focused == popup || parents.iter_ancestors(focused).any(|a| a == popup)
        }) {
            focus.clear();
        }
        combo.close(&mut commands);
        commands.run_system_cached_with(hide_at_once, combo.parts.popup);
    }
    for (popover, parent) in &popovers {
        if !popover.is_open() {
            continue;
        }
        let anchor = popover.parts.button;
        let around = parent.map(ChildOf::parent);
        // Opening counts too: an anchor already hidden then is in no later change.
        let changed = popover
            .popover
            .as_ref()
            .is_some_and(DetectChanges::is_changed)
            || dirty.contains(anchor)
            || around.is_some_and(|around| dirty.contains(around));
        if !nodes.contains(anchor) || (changed && (hidden(anchor) || around.is_some_and(hidden))) {
            popover.close(&mut commands);
            commands.run_system_cached_with(hide_at_once, popover.parts.popup);
        }
    }
}

/// Hides a closed popup in this frame: Bevy propagated visibility before the combo was closed.
fn hide_at_once(
    popup: In<Entity>,
    mut nodes: Query<(&Visibility, &mut InheritedVisibility)>,
    children: Query<&Children>,
) {
    let mut stack = vec![popup.0];
    while let Some(entity) = stack.pop() {
        if let Ok((&visibility, mut inherited)) = nodes.get_mut(entity) {
            if visibility == Visibility::Visible {
                continue;
            }
            inherited.set_if_neq(InheritedVisibility::HIDDEN);
        }
        if let Ok(children) = children.get(entity) {
            stack.extend(children.iter());
        }
    }
}

/// Places a popup under its button, or above it, in viewport coordinates.
#[derive(SystemParam)]
pub(crate) struct PopupPlacement<'w, 's> {
    viewport: UiViewport<'w, 's>,
    popups: Query<'w, 's, (&'static mut Node, &'static ComputedNode), With<Float>>,
    buttons: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform)>,
    rows: Query<'w, 's, RowData, Without<Float>>,
    children: Query<'w, 's, &'static Children>,
    parents: Query<'w, 's, &'static ChildOf>,
    scrolls: Query<'w, 's, &'static mut ScrollPosition>,
    points: Query<'w, 's, &'static AtPoint>,
}

type RowData = (
    &'static Node,
    &'static ComputedNode,
    &'static UiGlobalTransform,
);

impl PopupPlacement<'_, '_> {
    pub(crate) fn place(&mut self, parts: PopupParts) {
        let palette = parts.kind == PopupKind::Palette;
        let popover = parts.kind == PopupKind::Popover;
        let out_of_sight = match parts.kind {
            PopupKind::Palette => self.swatches_scrolled_away(parts.list),
            PopupKind::Popover => self.contents_scrolled_away(parts.popup),
            PopupKind::List | PopupKind::Filter => self.scrolled_away(parts.list),
        };
        let (Ok((button_computed, button_transform)), Ok((mut node, popup_computed))) = (
            self.buttons.get(parts.button),
            self.popups.get_mut(parts.popup),
        ) else {
            return;
        };
        let Some(target) = self.viewport.size_of(parts.button) else {
            return;
        };
        let scale = button_computed.inverse_scale_factor();
        let button_size = button_computed.size() * scale;
        let button_center = button_transform.translation * scale;
        let popup_size = popup_computed.size() * popup_computed.inverse_scale_factor();
        // The laid-out height is capped by the last placement, so it is not the one to fit.
        let mut full_height = popup_size.y + out_of_sight;
        if palette {
            full_height = full_height.min(PALETTE_MAX_HEIGHT);
        }
        // A palette popup and a popover are centered on their button, a list popup is aligned to its
        // left.
        let (width, gap) = match parts.kind {
            PopupKind::Palette => (popup_size.x, PALETTE_GAP),
            PopupKind::Popover => (popup_size.x, POPOVER_GAP),
            PopupKind::List | PopupKind::Filter => (button_size.x, 0.0),
        };
        let as_wide_as_button = matches!(parts.kind, PopupKind::List | PopupKind::Filter);
        let (left, fit) = if let Ok(&AtPoint(point)) = self.points.get(parts.popup) {
            let size = Vec2::new(popup_size.x, full_height);
            let fit = fit_at_point(point, Vec2::ZERO, size, target);
            (
                fit.left,
                VerticalFit {
                    top: fit.top,
                    max_height: fit.max_height,
                },
            )
        } else {
            // The layout that sized the popup may predate its `min_width`.
            let laid_out_width = if as_wide_as_button {
                popup_size.x.max(button_size.x)
            } else {
                popup_size.x
            };
            let left = keep_in_window_x(
                button_center.x - width / 2.0,
                laid_out_width,
                target.x,
                WINDOW_MARGIN,
            );
            let fit = fit_vertically(
                button_center.y - button_size.y / 2.0,
                button_center.y + button_size.y / 2.0,
                gap,
                full_height,
                target.y,
            );
            (left, fit)
        };
        let left = Val::Px(left);
        let top = Val::Px(fit.top);
        let max_height = Val::Px(if parts.kind == PopupKind::Palette {
            fit.max_height.min(PALETTE_MAX_HEIGHT)
        } else {
            fit.max_height
        });
        let min_width = if as_wide_as_button {
            Val::Px(button_size.x)
        } else {
            node.min_width
        };
        // The filter popup scrolls in its list.
        let overflow_y = if parts.kind == PopupKind::Filter {
            node.overflow.y
        } else {
            OverflowAxis::Scroll
        };
        let max_width = if popover {
            Val::Px(2.0f32.mul_add(-WINDOW_MARGIN, target.x).max(0.0))
        } else {
            node.max_width
        };
        // Compare first: a write through `Mut` marks the `Node` changed.
        if node.left != left
            || node.top != top
            || node.max_height != max_height
            || node.min_width != min_width
            || node.max_width != max_width
            || node.overflow.y != overflow_y
        {
            node.left = left;
            node.top = top;
            node.max_height = max_height;
            node.min_width = min_width;
            node.max_width = max_width;
            node.overflow.y = overflow_y;
        }
    }

    /// Scrolls the list of a list or filter popup just far enough to show a row, at its new
    /// height: the active one, or else the first selected one.
    fn reveal_row(&mut self, parts: PopupParts, rows: &RevealedRows) {
        let list = parts.list;
        let out_of_sight = self.scrolled_away(list);
        let (Ok((computed, transform)), Ok(children), Ok((node, popup_computed))) = (
            self.buttons.get(list),
            self.children.get(list),
            self.popups.get(parts.popup),
        ) else {
            return;
        };
        let active = rows
            .active
            .get(parts.focus)
            .ok()
            .and_then(|active| active.0);
        let room = if parts.kind == PopupKind::Filter {
            filter_combo::reveal_room()
        } else {
            FOCUS_RING_REACH
        };
        let first_selected = children
            .iter()
            .filter(|child| rows.selected.contains(*child));
        let Some((_, row, row_transform)) = active
            .into_iter()
            .chain(first_selected)
            .find_map(|child| self.rows.get(child).ok())
        else {
            return;
        };
        let scale = computed.inverse_scale_factor();
        let full = computed.size().y.mul_add(scale, out_of_sight);
        let popup_full = popup_computed
            .size()
            .y
            .mul_add(popup_computed.inverse_scale_factor(), out_of_sight);
        let view = match node.max_height {
            Val::Px(max) => full - (popup_full - max).max(0.0),
            _ => full,
        };
        let list_top = computed.size().y.mul_add(-0.5, transform.translation.y);
        let row_top = row.size().y.mul_add(-0.5, row_transform.translation.y);
        let top = (row_top - list_top + computed.scroll_position.y).mul_add(scale, -room);
        let bottom = row.size().y.mul_add(scale, 2.0f32.mul_add(room, top));
        let Ok(mut scroll) = self.scrolls.get_mut(list) else {
            return;
        };
        let wanted = scroll
            .y
            .max(bottom - view)
            .min(top)
            .clamp(0.0, (full - view).max(0.0));
        let wanted = Vec2::new(scroll.x, wanted);
        if scroll.0 != wanted {
            scroll.0 = wanted;
        }
    }

    /// The logical height by which a palette overflows the scroll contents around it.
    fn swatches_scrolled_away(&self, palette: Entity) -> f32 {
        let (Ok((swatches, _)), Ok(Ok((contents, _)))) = (
            self.buttons.get(palette),
            self.parents
                .get(palette)
                .map(|parent| self.buttons.get(parent.parent())),
        ) else {
            return 0.0;
        };
        let height =
            swatches.size().y + contents.padding.min_inset.y + contents.padding.max_inset.y;
        (height - contents.size().y).max(0.0) * contents.inverse_scale_factor()
    }

    /// The logical height by which a list's rows overflow it.
    // Not `content_size`: it omits the borders, and the list's scroll bar adds to it.
    fn scrolled_away(&self, list: Entity) -> f32 {
        let Ok(children) = self.children.get(list) else {
            return 0.0;
        };
        let lowest = children
            .iter()
            .rev()
            .find_map(|child| self.row_bottom(child));
        lowest.map_or(0.0, |bottom| self.overflow_below(list, bottom))
    }

    /// The same for a popover, whose contents the app lays out as it likes.
    fn contents_scrolled_away(&self, popover: Entity) -> f32 {
        let Ok(children) = self.children.get(popover) else {
            return 0.0;
        };
        let lowest = children
            .iter()
            .filter_map(|child| self.row_bottom(child))
            .reduce(f32::max);
        lowest.map_or(0.0, |bottom| self.overflow_below(popover, bottom))
    }

    /// The physical bottom of a child that takes part in the layout.
    fn row_bottom(&self, child: Entity) -> Option<f32> {
        self.rows
            .get(child)
            .ok()
            .filter(|(node, ..)| {
                node.display != Display::None && node.position_type != PositionType::Absolute
            })
            .map(|(_, row, transform)| row.size().y.mul_add(0.5, transform.translation.y))
    }

    fn overflow_below(&self, node: Entity, rows_bottom: f32) -> f32 {
        let Ok((computed, transform)) = self.buttons.get(node) else {
            return 0.0;
        };
        let top = computed.size().y.mul_add(-0.5, transform.translation.y);
        let height = rows_bottom - top
            + computed.scroll_position.y
            + computed.padding.max_inset.y
            + computed.border.max_inset.y;
        (height - computed.size().y).max(0.0) * computed.inverse_scale_factor()
    }
}

/// What says which row of a list popup to reveal.
#[derive(SystemParam)]
pub(crate) struct RevealedRows<'w, 's> {
    active: Query<'w, 's, &'static ActiveDescendant>,
    selected: Query<'w, 's, (), With<Selected>>,
}

/// Keeps the open popups at their buttons as those move.
fn follow_open_popups(popups: Query<(Popup, Option<&PopupPhase>)>, mut placement: PopupPlacement) {
    for (popup, phase) in &popups {
        if popup.is_open() && phase != Some(&PopupPhase::Placing) {
            placement.place(*popup.parts);
        }
    }
}

/// Builds the contents of a lazy popup as it opens, and marks them to go as it closes.
fn on_insert_state(
    t: On<Insert<ComboState>>,
    combos: Query<(&ComboState, &PopupParts)>,
    parents: Query<&ChildOf>,
    z_indices: Query<&GlobalZIndex>,
    mut commands: Commands,
) {
    let combo = t.event().event_target();
    let Ok((&state, parts)) = combos.get(combo) else {
        return;
    };
    if state == ComboState::Open {
        // Hide the popup until `place_opened_popups` has placed it.
        if parts.kind == PopupKind::Palette {
            commands.run_system_cached_with(color_palette::wake, parts.list);
        } else {
            commands.run_system_cached_with(list::wake, parts.list);
        }
        let z = z_above(FLOAT_Z, parents.iter_ancestors(parts.popup), &z_indices);
        commands.entity(parts.popup).insert((Visibility::Hidden, z));
        commands.entity(combo).insert(PopupPhase::Placing);
    } else {
        // Sleep at the end of the frame: the `ListBox` is still handling the pick that closed it.
        commands.entity(combo).insert(PopupPhase::Sleeping);
    }
}

fn sleep_closed_popups(combos: Query<(Entity, &PopupParts, &PopupPhase)>, mut commands: Commands) {
    for (combo, parts, &phase) in &combos {
        if phase == PopupPhase::Sleeping {
            if parts.kind == PopupKind::Palette {
                commands.run_system_cached_with(color_palette::sleep, parts.list);
            } else {
                commands.run_system_cached_with(list::sleep, parts.list);
            }
            commands.entity(combo).remove::<PopupPhase>();
        }
    }
}

/// Reveals the row again: a key in the frame after placing meets a list not yet capped, so
/// does not scroll to the row it makes active.
fn reveal_placed_popups(
    combos: Query<(Entity, &PopupParts, &PopupPhase)>,
    rows: RevealedRows,
    mut placement: PopupPlacement,
    mut commands: Commands,
) {
    for (combo, parts, &phase) in &combos {
        if phase == PopupPhase::Revealing {
            placement.reveal_row(*parts, &rows);
            commands.entity(combo).remove::<PopupPhase>();
        }
    }
}

/// Places the popups that just opened once layout has sized them, then shows them.
pub(crate) fn place_opened_popups(
    combos: Query<(Entity, &PopupParts, &PopupPhase)>,
    rows: RevealedRows,
    mut placement: PopupPlacement,
    mut commands: Commands,
) {
    for (combo, &parts, &phase) in &combos {
        if phase == PopupPhase::Placing {
            placement.place(parts);
            if matches!(parts.kind, PopupKind::List | PopupKind::Filter) {
                placement.reveal_row(parts, &rows);
                commands.entity(combo).insert(PopupPhase::Revealing);
            } else {
                commands.entity(combo).remove::<PopupPhase>();
            }
            commands.entity(parts.popup).insert(Visibility::Visible);
        }
    }
}

/// Shows or hides the popup; its focus target is a tab stop only while open.
fn show_popup(commands: &mut Commands, open: bool, parts: PopupParts) {
    commands.entity(parts.popup).insert(if open {
        Visibility::Visible
    } else {
        Visibility::Hidden
    });
    if open {
        commands.entity(parts.focus).remove::<Unreachable>();
    } else {
        commands.entity(parts.focus).insert(Unreachable);
    }
}

/// Names the combo a button belongs to.
#[derive(Component, Debug, Copy, Clone)]
pub(crate) struct ComboPartOf(pub(crate) Entity);

/// What can change the value a combo shows from the `T` of its selected items.
#[derive(SystemParam)]
pub(crate) struct ValueChanges<'w, 's, T: Component> {
    selections: Query<'w, 's, Entity, Changed<Selection>>,
    removed_selections: RemovedComponents<'w, 's, Selection>,
    removed_items: RemovedComponents<'w, 's, T>,
}

impl<T: Component> ValueChanges<'_, '_, T> {
    /// The `combos` whose selection changed, or a selected item is in `edited` or lost its `T`.
    pub(crate) fn affected(
        &mut self,
        combos: impl Iterator<Item = Entity>,
        selections: &SelectionParam,
        edited: impl Iterator<Item = Entity>,
    ) -> EntityHashSet {
        let mut sources: EntityHashSet = self.selections.iter().collect();
        sources.extend(self.removed_selections.read());
        let mut items: EntityHashSet = edited.collect();
        items.extend(self.removed_items.read());
        if sources.is_empty() && items.is_empty() {
            return EntityHashSet::default();
        }
        combos
            .filter(|&combo| {
                selections.is_changed(combo, |e| sources.contains(&e))
                    || (!items.is_empty()
                        && selections.get(combo).is_some_and(|selection| {
                            selection.iter().any(|item| items.contains(&item))
                        }))
            })
            .collect()
    }
}

/// The names an app gives combos with [`AccessibleLabel`] on their root.
#[derive(SystemParam)]
pub(crate) struct ComboNames<'w, 's> {
    labels: Query<'w, 's, &'static AccessibleLabel>,
    changed: Query<'w, 's, Entity, (Changed<AccessibleLabel>, With<PopupParts>)>,
    removed: RemovedComponents<'w, 's, AccessibleLabel>,
}

impl ComboNames<'_, '_> {
    /// The combos named or renamed, and every entity that lost its label.
    pub(crate) fn affected(&mut self) -> impl Iterator<Item = Entity> + '_ {
        self.changed.iter().chain(self.removed.read())
    }

    pub(crate) fn get(&self, combo: Entity) -> Option<&str> {
        self.labels.get(combo).ok().map(|label| label.0.as_str())
    }
}

/// Removes the node `AccessibleLabel` requires on a combo, which would read the name twice.
/// Run before Bevy places the nodes, or the button stays placed relative to it.
fn remove_root_nodes(
    combos: Query<
        (Entity, &AccessibilityNode),
        (
            With<PopupParts>,
            With<AccessibleLabel>,
            Or<(Changed<AccessibleLabel>, Changed<PopupParts>)>,
        ),
    >,
    mut commands: Commands,
) {
    for (combo, node) in &combos {
        if node.role() == Role::Unknown {
            commands.entity(combo).remove::<AccessibilityNode>();
        }
    }
}

pub(crate) fn sync_combo_box(
    node: &mut Mut<AccessibilityNode>,
    name: Option<&str>,
    value: &str,
    popup: Entity,
) {
    sync_role(node, Role::ComboBox);
    match name {
        Some(name) => sync_label(node, name),
        None => clear_label(node),
    }
    sync_value(node, value);
    sync_controls(node, popup);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_is_highlighted_while_open_hovered_or_pressed_unless_disabled() {
        for bits in 0..16_u8 {
            let [open, hovered, pressed, disabled] = [1, 2, 4, 8].map(|bit| bits & bit != 0);
            let expected = if disabled {
                ButtonLook::Disabled
            } else if bits == 0 {
                ButtonLook::Resting
            } else {
                ButtonLook::Highlighted
            };
            let state = ButtonState {
                open,
                hovered,
                pressed,
                disabled,
            };
            assert_eq!(button_look(state), expected, "{state:?}");
        }
    }

    #[test]
    fn only_an_open_popup_untouched_by_press_and_release_closes() {
        assert!(closes_on_outside_release(true, false, false));
        assert!(!closes_on_outside_release(false, false, false));
        assert!(!closes_on_outside_release(true, true, false));
        assert!(!closes_on_outside_release(true, false, true));
    }
}
