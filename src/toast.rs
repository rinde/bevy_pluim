//! `Toast`: a transient status message at the bottom center of the window, with an optional
//! action and close button.

use accesskit::{Live, Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::system::SystemParam;
use bevy::ecs::world::DeferredWorld;
use bevy::input_focus::{AcquireFocus, InputFocus};
use bevy::picking::hover::HoverMap;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui_widgets::Activate;
use itertools::Either;

use crate::card::Card;
use crate::glyph_images::{GlyphKey, shared};
use crate::icon_button::{IconButton, IconButtonSize};
use crate::popup::FocusReturn;
use crate::push_button::{ButtonSize, PushButton};
use crate::theme::Theme;

const DEFAULT_DURATION_SECS: f32 = 3.0;
/// One day: `Duration` cannot hold longer or infinite values, so durations are capped to it.
const MAX_DURATION_SECS: f32 = 86_400.0;
const MAX_WIDTH: f32 = 480.0;
const GAP: f32 = 8.0;
const PART_GAP: f32 = 12.0;

/// Registers the systems of [`Toast`].
#[derive(Copy, Clone, Debug)]
pub struct ToastPlugin;

impl Plugin for ToastPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ToastPlacement>()
            .init_resource::<FocusOrigin>()
            .add_observer(keep_focus_on_press)
            .add_systems(
                Update,
                (
                    (|| None::<Entity>)
                        .pipe(theme_toasts)
                        .run_if(resource_changed::<Theme>),
                    (
                        place_toasts.run_if(any_fresh_toast),
                        place_stack.run_if(placement_needs_applying),
                        track_focus.run_if(resource_exists_and_changed::<InputFocus>),
                        tick_toasts,
                    )
                        .chain(),
                ),
            );
    }
}

/// Where the stack of toasts sits, as a distance from the bottom of the window.
#[derive(Resource, Copy, Clone, Debug, PartialEq, Reflect)]
#[reflect(Resource)]
pub struct ToastPlacement {
    /// The distance from the bottom of the window.
    pub bottom: Val,
}

impl Default for ToastPlacement {
    fn default() -> Self {
        Self { bottom: px(24) }
    }
}

/// A transient message shown bottom center for `duration` seconds, then despawned.
///
/// Spawn it as a child of the UI root: it moves into that parent's [`ToastStack`], and a toast
/// with the same text and close button restarts the one showing; one with an action never merges.
/// Without a parent it is logged and despawned.
///
/// A plain toast takes no pointer and no focus. With an [action](Toast::with_action) or a
/// [close button](Toast::dismissible) its time stops while a pointer is on it or the focus is in
/// it, and the focus goes back to where it was when it goes. The pointer still reaches what lies
/// beneath, except through the buttons.
///
/// Insert a new `Toast` on a live entity to change it. The component is immutable, so it cannot
/// be queried mutably:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::toast::Toast;
/// fn edit(mut widgets: Query<&mut Toast>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Clone, Debug, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert=Self::on_insert)]
#[require(
    Name::new("Toast"),
    Card = Card,
    Node {
        padding: UiRect::axes(px(16), px(10)),
        max_width: px(MAX_WIDTH),
        align_items: AlignItems::Center,
        column_gap: px(PART_GAP),
        ..default()
    },
    ToastTimer,
    Pickable::IGNORE,
)]
pub struct Toast {
    /// The message.
    pub text: String,
    /// How long it shows, in seconds. Negative and NaN mean zero; above one day is capped.
    pub duration: f32,
    /// The label of the action button; with `None` the toast has no action.
    pub action: Option<String>,
    /// Whether the toast has a close button.
    pub dismissible: bool,
    /// The accessible name (and tooltip) of the close button, `"Close"` by default.
    pub close_name: String,
}

/// Triggered on a [`Toast`] when its action button is activated, just before it despawns.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct ToastAction {
    /// The answered toast.
    pub entity: Entity,
}

/// The entities of a [`Toast`], for reading. The refs exist once the commands are applied.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::toast::ToastRefs;
/// fn edit(mut refs: Query<&mut ToastRefs>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
#[component(immutable)]
pub struct ToastRefs {
    label: Entity,
    action: Option<Entity>,
    close: Option<Entity>,
}

impl ToastRefs {
    /// The message text.
    #[must_use]
    pub const fn label(&self) -> Entity {
        self.label
    }

    /// The action [`PushButton`], if the toast has an action.
    #[must_use]
    pub const fn action(&self) -> Option<Entity> {
        self.action
    }

    /// The close [`IconButton`], if the toast is dismissible.
    #[must_use]
    pub const fn close(&self) -> Option<Entity> {
        self.close
    }
}

/// Marks the message text of a [`Toast`].
#[derive(Component, Clone, Copy, Debug)]
struct ToastLabel;

/// Marks a [`Toast`] with a button.
#[derive(Component, Clone, Copy, Debug)]
struct Answerable;

/// Where the focus last was outside every answerable toast.
#[derive(Resource, Default, Debug)]
struct FocusOrigin(Option<Entity>);

impl Toast {
    /// A toast showing `text` for three seconds.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            duration: DEFAULT_DURATION_SECS,
            action: None,
            dismissible: false,
            close_name: "Close".to_owned(),
        }
    }

    /// The same toast with a button labeled `label`, which triggers [`ToastAction`] and closes it.
    #[must_use]
    pub fn with_action(mut self, label: impl Into<String>) -> Self {
        self.action = Some(label.into());
        self
    }

    /// The same toast with a close button.
    #[must_use]
    pub const fn dismissible(mut self) -> Self {
        self.dismissible = true;
        self
    }

    /// The same toast with `name` for its close button, see [`Toast::close_name`].
    #[must_use]
    pub fn with_close_name(mut self, name: impl Into<String>) -> Self {
        self.close_name = name.into();
        self
    }

    /// Whether raising `self` may just restart `other`: an action belongs to its own toast.
    fn repeats(&self, other: &Self) -> bool {
        self.action.is_none()
            && other.action.is_none()
            && self.text == other.text
            && self.dismissible == other.dismissible
            && (!self.dismissible || self.close_name == other.close_name)
    }

    /// The same toast shown for `seconds`, see [`Toast::duration`].
    #[must_use]
    pub const fn with_duration(mut self, seconds: f32) -> Self {
        self.duration = seconds;
        self
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let entity = context.entity;
        let Some(this) = world.get::<Self>(entity).cloned() else {
            return;
        };
        let timer = ToastTimer::for_duration(this.duration);
        let mut node = AccessNode::new(Role::Status);
        node.set_label(this.text.as_str());
        node.set_live(Live::Polite);
        let cross = this
            .dismissible
            .then(|| shared(&mut world, GlyphKey::Cross, cross_image));
        let answerable = this.action.is_some() || this.dismissible;
        let mut commands = world.commands();
        let mut toast = commands.entity(entity);
        toast.insert((AccessibilityNode::from(node), timer));
        if answerable {
            // Hovered, to stop the time, without blocking what lies beneath.
            toast.insert((
                Answerable,
                Pickable {
                    should_block_lower: false,
                    is_hoverable: true,
                },
            ));
        } else {
            toast.remove::<Answerable>().insert(Pickable::IGNORE);
        }
        commands.queue(move |world: &mut World| sync_parts(world, entity, &this, cross));
        commands.run_system_cached_with(theme_toasts, Some(entity));
    }
}

/// Builds the children of a toast, or brings them in step with `config`.
fn sync_parts(world: &mut World, toast: Entity, config: &Toast, cross: Option<Handle<Image>>) {
    if world.get_entity(toast).is_err() {
        return;
    }
    // Looked up here: two inserts before a flush build one set of parts.
    let refs = world.get::<ToastRefs>(toast).copied();
    let label = refs.map_or_else(
        || {
            world
                .spawn((
                    ToastLabel,
                    Text::default(),
                    Pickable::IGNORE,
                    ChildOf(toast),
                ))
                .id()
        },
        |refs| refs.label,
    );
    if let Some(mut text) = world.get_mut::<Text>(label)
        && text.0 != config.text
    {
        text.0.clone_from(&config.text);
    }

    let action = match (refs.and_then(|refs| refs.action), &config.action) {
        (Some(button), Some(name)) => {
            world
                .entity_mut(button)
                .insert(PushButton::from_label(name.clone()));
            Some(button)
        }
        (Some(button), None) => {
            drop_button(world, toast, button);
            None
        }
        (None, Some(name)) => Some(
            world
                .spawn((
                    PushButton::from_label(name.clone()),
                    ButtonSize::Compact,
                    ChildOf(toast),
                ))
                .observe(move |_: On<Activate>, mut commands: Commands| {
                    commands.queue(move |world: &mut World| close(world, toast, true));
                })
                .id(),
        ),
        (None, None) => None,
    };

    let close_button = match (refs.and_then(|refs| refs.close), cross) {
        (Some(button), Some(cross)) => {
            world.entity_mut(button).insert(IconButton::new(
                cross,
                config.close_name.clone(),
                IconButtonSize::Small,
            ));
            Some(button)
        }
        (Some(button), None) => {
            drop_button(world, toast, button);
            None
        }
        (None, Some(cross)) => Some(
            world
                .spawn((
                    IconButton::new(cross, config.close_name.clone(), IconButtonSize::Small),
                    ChildOf(toast),
                ))
                .observe(move |_: On<Activate>, mut commands: Commands| {
                    commands.queue(move |world: &mut World| close(world, toast, false));
                })
                .id(),
        ),
        (None, None) => None,
    };

    if !world.entity(toast).contains::<Answerable>() {
        world.entity_mut(toast).remove::<FocusReturn>();
    }

    let wanted = ToastRefs {
        label,
        action,
        close: close_button,
    };
    if refs != Some(wanted) {
        world.entity_mut(toast).insert(wanted);
        // The action goes before the close button, also when it was added later.
        let parts: Vec<Entity> = [Some(label), action, close_button]
            .into_iter()
            .flatten()
            .collect();
        world.entity_mut(toast).insert_children(0, &parts);
    }
}

/// Despawns a button the toast no longer has, giving back a focus it held.
fn drop_button(world: &mut World, toast: Entity, button: Entity) {
    if world.get_resource::<InputFocus>().and_then(InputFocus::get) == Some(button) {
        world.entity_mut(toast).remove::<FocusReturn>();
    }
    world.despawn(button);
}

/// Closes a toast for the user, telling the app first when its action was taken.
fn close(world: &mut World, toast: Entity, action: bool) {
    if world.get::<Toast>(toast).is_none() {
        return;
    }
    keep_way_back(world, toast);
    if action {
        world.trigger(ToastAction { entity: toast });
    }
    if let Ok(toast) = world.get_entity_mut(toast) {
        toast.despawn();
    }
}

/// Covers a focus that entered the toast in this frame, before [`track_focus`] saw it.
fn keep_way_back(world: &mut World, toast: Entity) {
    let mut current = world.get_resource::<InputFocus>().and_then(InputFocus::get);
    while let Some(entity) = current
        && entity != toast
    {
        current = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }
    if current.is_some()
        && !world.entity(toast).contains::<FocusReturn>()
        && let Some(&FocusOrigin(origin)) = world.get_resource::<FocusOrigin>()
    {
        world.entity_mut(toast).insert(FocusReturn(origin));
    }
}

/// The answerable toast that `entity` is, or is in.
#[derive(SystemParam)]
struct ToastOf<'w, 's> {
    answerable: Query<'w, 's, (), With<Answerable>>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl ToastOf<'_, '_> {
    fn of(&self, entity: Entity) -> Option<Entity> {
        std::iter::once(entity)
            .chain(self.parents.iter_ancestors(entity))
            .find(|&entity| self.answerable.contains(entity))
    }
}

/// Remembers on a toast that gets the focus where it was before.
fn track_focus(
    focus: Res<InputFocus>,
    toast_of: ToastOf,
    returning: Query<(Entity, &FocusReturn), With<Answerable>>,
    mut origin: ResMut<FocusOrigin>,
    mut within: Local<Option<Entity>>,
    mut commands: Commands,
) {
    let focused = focus.get();
    let toast = focused.and_then(|entity| toast_of.of(entity));
    if let Some(toast) = toast {
        if *within != Some(toast) {
            commands.entity(toast).try_insert(FocusReturn(origin.0));
        }
    } else {
        origin.0 = focused;
        // Focus cleared after it left a toast stays cleared when that toast goes.
        if focused.is_none() {
            for (toast, back) in &returning {
                if back.0.is_some() {
                    commands.entity(toast).try_insert(FocusReturn(None));
                }
            }
        }
    }
    *within = toast;
}

/// A press on the message of a toast leaves the focus where it is.
fn keep_focus_on_press(mut acquire: On<AcquireFocus>, toasts: Query<(), With<Answerable>>) {
    if toasts.contains(acquire.focused_entity) {
        acquire.propagate(false);
    }
}

fn stack_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(0),
        right: px(0),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: px(GAP),
        ..default()
    }
}

/// The column the [`Toast`]s of a window are stacked in.
#[derive(Component, Copy, Clone, Debug, Default, Reflect)]
#[reflect(Component)]
#[component(on_add = Self::on_add)]
#[require(
    Name::new("ToastStack"),
    Node = stack_node(),
    GlobalZIndex(1100),
    Pickable::IGNORE,
)]
pub struct ToastStack;

impl ToastStack {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(
            world,
            context.entity,
            stack_node(),
            position_type,
            flex_direction,
            align_items,
            row_gap
        );
        // Fill both sides or neither: a filled `left` overrides the app's `right`.
        if let Some(node) = world.get::<Node>(context.entity)
            && node.left == Val::Auto
            && node.right == Val::Auto
        {
            fill_unset_node!(world, context.entity, stack_node(), left, right);
        }
    }
}

#[derive(Component, Clone, Debug, Default, Reflect)]
#[reflect(Component)]
struct ToastTimer(Timer);

impl ToastTimer {
    fn for_duration(seconds: f32) -> Self {
        let seconds = if seconds.is_nan() {
            0.0
        } else {
            seconds.clamp(0.0, MAX_DURATION_SECS)
        };
        Self(Timer::from_seconds(seconds, TimerMode::Once))
    }
}

#[derive(Component, Copy, Clone, Debug, Reflect)]
#[reflect(Component)]
struct ToastShown;

fn any_fresh_toast(fresh: Query<(), (With<Toast>, Without<ToastShown>)>) -> bool {
    !fresh.is_empty()
}

fn placement_needs_applying(
    placement: Res<ToastPlacement>,
    added: Query<(), Added<ToastStack>>,
) -> bool {
    placement.is_changed() || !added.is_empty()
}

fn place_toasts(
    mut commands: Commands,
    stacks: Query<(Entity, &ChildOf), With<ToastStack>>,
    mut fresh: Query<(Entity, &Toast, &mut ToastTimer, Option<&ChildOf>), Without<ToastShown>>,
    mut shown: Query<(&ChildOf, &Toast, &mut ToastTimer), With<ToastShown>>,
) {
    let mut known: HashMap<Entity, Entity> = stacks
        .iter()
        .map(|(stack, parent)| (parent.parent(), stack))
        .collect();
    let mut kept: Vec<(Entity, &Toast, Entity)> = Vec::new();
    for (entity, toast, mut timer, parent) in &mut fresh {
        let Some(parent) = parent.map(ChildOf::parent) else {
            error!(
                "a Toast ({:?}) has no parent, so it has no ToastStack to join: spawn it as a child of the UI root; despawning it",
                toast.text
            );
            commands.entity(entity).despawn();
            continue;
        };
        let target = *known
            .entry(parent)
            .or_insert_with(|| commands.spawn((ToastStack, ChildOf(parent))).id());
        let existing = shown
            .iter_mut()
            .find(|(of, other, _)| of.parent() == target && toast.repeats(other));
        if let Some((_, _, mut other_timer)) = existing {
            *other_timer = ToastTimer::for_duration(toast.duration);
            commands.entity(entity).despawn();
            continue;
        }
        if let Some((_, _, first)) = kept
            .iter()
            .find(|(s, other, _)| *s == target && toast.repeats(other))
        {
            commands
                .entity(*first)
                .insert(ToastTimer::for_duration(toast.duration));
            commands.entity(entity).despawn();
            continue;
        }
        *timer = ToastTimer::for_duration(toast.duration);
        kept.push((target, toast, entity));
        commands
            .entity(entity)
            .insert((ToastShown, ChildOf(target)));
    }
}

fn place_stack(placement: Res<ToastPlacement>, mut stacks: Query<&mut Node, With<ToastStack>>) {
    for mut node in &mut stacks {
        if node.bottom != placement.bottom {
            node.bottom = placement.bottom;
        }
    }
}

fn tick_toasts(
    mut commands: Commands,
    time: Res<Time>,
    hover_map: Option<Res<HoverMap>>,
    focus: Option<Res<InputFocus>>,
    toast_of: ToastOf,
    mut toasts: Query<(Entity, &mut ToastTimer), With<ToastShown>>,
) {
    if toasts.is_empty() {
        return;
    }
    let held: EntityHashSet = hover_map
        .iter()
        .flat_map(|map| map.values())
        .flat_map(|hits| hits.keys().copied())
        .chain(focus.and_then(|focus| focus.get()))
        .filter_map(|entity| toast_of.of(entity))
        .collect();
    for (entity, mut timer) in &mut toasts {
        if !held.contains(&entity) && timer.0.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

fn theme_toasts(
    toast: In<Option<Entity>>,
    theme: Res<Theme>,
    toasts: Query<&ToastRefs>,
    mut labels: Query<(&mut TextColor, &mut TextFont), With<ToastLabel>>,
) {
    let iter = toast.0.map_or_else(
        || Either::Right(toasts.iter()),
        |toast| Either::Left(toasts.get(toast).into_iter()),
    );

    for refs in iter {
        let Ok((mut color, mut font)) = labels.get_mut(refs.label) else {
            continue;
        };
        color.set_if_neq(TextColor(theme.colors().text_primary));
        font.set_if_neq(TextFont {
            font: theme.body_font.clone().into(),
            font_size: Theme::font_size(theme.font_size_body),
            ..default()
        });
    }
}

/// The diagonal cross of the close button, white on transparent.
fn cross_image() -> Image {
    const SIZE: u32 = 16;
    let mut data = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = Vec2::new(x as f32, y as f32) + 0.5 - SIZE as f32 / 2.0;
            // The distance to the nearer diagonal, and along it from the center.
            let across = (p.x.abs() - p.y.abs()).abs() * std::f32::consts::FRAC_1_SQRT_2;
            let along = p.x.abs().max(p.y.abs());
            let coverage = (1.5 - across).clamp(0.0, 1.0) * (5.5 - along).clamp(0.0, 1.0);
            let at = ((y * SIZE + x) * 4) as usize;
            if let Some(pixel) = data.get_mut(at..at + 4) {
                #[expect(
                    clippy::cast_sign_loss,
                    reason = "coverage is clamped to 0..=1, so the alpha is 0..=255"
                )]
                let alpha = (coverage * 255.0).round() as u8;
                pixel.copy_from_slice(&[255, 255, 255, alpha]);
            }
        }
    }
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
