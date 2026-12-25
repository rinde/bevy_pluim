//! `Toast`: a transient message with a tone at the bottom center of the window, with an optional
//! action and close button.

use accesskit::{Live, Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::system::SystemParam;
use bevy::ecs::world::DeferredWorld;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{AcquireFocus, InputFocus};
use bevy::picking::hover::HoverMap;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::text::LineBreak;
use bevy::ui::UiSystems;
use bevy::ui_widgets::Activate;

use crate::card::Card;
use crate::focus::is_hidden;
use crate::glyph_images::{self, GLYPH_SIZE, GlyphKey, from_distance};
use crate::icon::{Icon, IconColor};
use crate::icon_button::{IconButton, IconButtonSize};
use crate::modal::Modal;
use crate::popup::FocusReturn;
use crate::push_button::{ButtonSize, GrowsWithLabel, PushButton, PushButtonRefs};
use crate::theme::{Theme, ThemeColors, one_or_all};

const DEFAULT_DURATION_SECS: f32 = 3.0;
/// One day: `Duration` cannot hold longer or infinite values, so durations are capped to it.
const MAX_DURATION_SECS: f32 = 86_400.0;
const MAX_WIDTH: f32 = 480.0;
const GAP: f32 = 8.0;
/// A wider action label wraps, to leave the message room.
const MAX_ACTION_WIDTH: f32 = 200.0;
/// An action that would leave the message less than this goes below it.
const MIN_MESSAGE_WIDTH: f32 = 120.0;
const DEFAULT_LIMIT: usize = 5;
const ICON_SIZE: f32 = 16.0;

/// Registers the systems of [`Toast`].
#[derive(Copy, Clone, Debug)]
pub struct ToastPlugin;

impl Plugin for ToastPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ToastPlacement>()
            .init_resource::<ToastLimit>()
            .init_resource::<ToastArrivals>()
            .init_resource::<FocusOrigin>()
            .add_observer(keep_focus_on_press)
            .add_observer(keep_way_back_past_modal)
            .add_observer(keep_way_back_past_toast)
            .add_observer(pass_on_layout)
            .add_observer(reset_layout)
            .add_systems(
                PostUpdate,
                (
                    keep_action_words_whole.before(UiSystems::Content),
                    break_long_action_words.after(UiSystems::PostLayout),
                    stack_squeezing_actions.after(UiSystems::PostLayout),
                ),
            )
            .add_systems(
                Update,
                (
                    (|| None::<Entity>)
                        .pipe(theme_toasts)
                        .run_if(resource_changed::<Theme>),
                    (
                        place_toasts.run_if(any_fresh_toast),
                        show_toasts.run_if(a_place_may_be_free),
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

/// How many [`Toast`]s one [`ToastStack`] shows at once, five by default.
///
/// The others wait, hidden, in the order they came. Lowering it takes no showing toast away, and
/// zero makes them all wait.
#[derive(Resource, Copy, Clone, Debug, PartialEq, Eq, Reflect)]
#[reflect(Resource)]
pub struct ToastLimit(pub usize);

impl Default for ToastLimit {
    fn default() -> Self {
        Self(DEFAULT_LIMIT)
    }
}

/// What a [`Toast`] says: each tone but `Neutral` colors the border and adds an icon of its own shape.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Reflect)]
pub enum ToastTone {
    /// Nothing in particular.
    #[default]
    Neutral,
    /// Information, shown with a circle.
    Info,
    /// A warning, shown with a triangle and announced at once.
    Warning,
    /// Something is wrong, shown with an octagon and announced at once.
    Problem,
}

impl ToastTone {
    /// The color of the icon and border, none for `Neutral`.
    pub(crate) const fn accent(self) -> Option<IconColor> {
        match self {
            Self::Neutral => None,
            Self::Info => Some(IconColor::InfoText),
            Self::Warning => Some(IconColor::WaitText),
            Self::Problem => Some(IconColor::WarningText),
        }
    }

    fn border(self, colors: &ThemeColors) -> Color {
        self.accent()
            .map_or(colors.border, |accent| accent.color(colors))
    }

    const fn glyph(self) -> Option<GlyphKey> {
        match self {
            Self::Neutral => None,
            Self::Info => Some(GlyphKey::ToastInfo),
            Self::Warning => Some(GlyphKey::ToastWarning),
            Self::Problem => Some(GlyphKey::ToastProblem),
        }
    }

    fn access_node(self, text: &str) -> AccessNode {
        let (role, live) = match self {
            Self::Neutral | Self::Info => (Role::Status, Live::Polite),
            Self::Warning | Self::Problem => (Role::Alert, Live::Assertive),
        };
        let mut node = AccessNode::new(role);
        node.set_label(text);
        node.set_live(live);
        node
    }
}

/// The children of a [`Toast`], for reading.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::toast::ToastRefs;
/// let _ = ToastRefs { text: Entity::PLACEHOLDER, icon: None, action: None, close: None };
/// ```
#[derive(Component, Copy, Clone, Debug, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct ToastRefs {
    text: Entity,
    icon: Option<Entity>,
    action: Option<Entity>,
    close: Option<Entity>,
}

impl ToastRefs {
    /// The message text.
    #[must_use]
    pub const fn text(&self) -> Entity {
        self.text
    }

    /// The icon, if the tone has one.
    #[must_use]
    pub const fn icon(&self) -> Option<Entity> {
        self.icon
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

/// Triggered on a [`Toast`] when its action button is activated, just before it despawns.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct ToastAction {
    /// The answered toast.
    pub entity: Entity,
}

/// A grid: a flex row takes its content's width up to `max_width`, past a narrower parent.
fn toast_node() -> Node {
    Node {
        display: Display::Grid,
        grid_auto_flow: GridAutoFlow::Column,
        justify_content: JustifyContent::Start,
        padding: UiRect::axes(px(16), px(10)),
        max_width: px(MAX_WIDTH),
        column_gap: px(GAP),
        align_items: AlignItems::Center,
        ..default()
    }
}

/// A transient message shown bottom center for `duration` seconds, then despawned.
///
/// Spawn it as a child of the UI root: it moves into that parent's [`ToastStack`], and a toast
/// with the same text, tone and close button restarts the one showing or waiting; one with an
/// action never merges. A stack that already shows [`ToastLimit`] toasts makes it wait, and its
/// `duration` starts when it shows. Without a parent it is logged and despawned. The message, icon
/// and buttons are its children, see [`ToastRefs`].
///
/// A toast without buttons takes no pointer and no focus. With an [action](Toast::with_action) or
/// a [close button](Toast::dismissible) its time stops while a pointer is on it or the focus is in
/// it, and the focus goes back to where it was when it goes. The pointer still reaches what lies
/// beneath, except through the buttons.
///
/// A [`TextLayout`] on the toast is passed on to the message: insert a new one to change it, as
/// a mutation in place is not seen.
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
#[component(immutable, on_add=Self::on_add, on_insert=Self::on_insert)]
#[require(
    Name::new("Toast"),
    Card = Card,
    Node = toast_node(),
    ToastTimer,
    ToastArrival,
    Pickable::IGNORE,
)]
pub struct Toast {
    /// The message.
    pub text: String,
    /// How long it shows, in seconds. Negative and NaN mean zero; above one day is capped.
    pub duration: f32,
    /// What the message is about.
    pub tone: ToastTone,
    /// The label of the action button; with `None` the toast has no action.
    pub action: Option<String>,
    /// Whether the toast has a close button.
    pub dismissible: bool,
    /// The accessible name (and tooltip) of the close button, `"Close"` by default.
    pub close_name: String,
}

/// Marks the label of a toast's action button.
#[derive(Component, Clone, Copy, Debug)]
struct ActionLabel;

/// Marks a [`Toast`] with a button.
#[derive(Component, Clone, Copy, Debug)]
struct Answerable;

/// Where the focus last was outside every answerable toast.
#[derive(Resource, Default, Debug)]
struct FocusOrigin {
    to: Option<Entity>,
    way: WayInto,
}

/// The modals a way back leads into, noted while its target is alive: a dead one has no ancestors.
#[derive(Component, Clone, Default, Debug)]
struct WayInto(Vec<Entity>);

/// A toast's way back from before a modal that opened from it, while its `FocusReturn` is a stop
/// of that modal.
#[derive(Component, Clone, Debug)]
struct EarlierWay {
    to: Option<Entity>,
    way: WayInto,
}

impl WayInto {
    fn of(
        to: Option<Entity>,
        parent: impl Fn(Entity) -> Option<Entity>,
        is_modal: impl Fn(Entity) -> bool,
    ) -> Self {
        Self(
            std::iter::successors(to, |&entity| parent(entity))
                .filter(|&entity| is_modal(entity))
                .collect(),
        )
    }
}

impl Toast {
    /// A neutral toast showing `text` for three seconds.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            duration: DEFAULT_DURATION_SECS,
            tone: ToastTone::Neutral,
            action: None,
            dismissible: false,
            close_name: "Close".to_owned(),
        }
    }

    /// The same toast shown for `seconds`, see [`Toast::duration`].
    #[must_use]
    pub const fn with_duration(mut self, seconds: f32) -> Self {
        self.duration = seconds;
        self
    }

    /// The same toast with `tone`.
    #[must_use]
    pub const fn with_tone(mut self, tone: ToastTone) -> Self {
        self.tone = tone;
        self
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
            && self.tone == other.tone
            && self.dismissible == other.dismissible
            && (!self.dismissible || self.close_name == other.close_name)
    }

    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(
            world,
            context.entity,
            toast_node(),
            display,
            grid_auto_flow,
            justify_content,
            padding,
            max_width,
            column_gap,
            align_items
        );
        let Some(mut arrivals) = world.get_resource_mut::<ToastArrivals>() else {
            return;
        };
        arrivals.0 += 1;
        let number = arrivals.0;
        if let Some(mut arrival) = world.get_mut::<ToastArrival>(context.entity) {
            arrival.0 = number;
        }
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let entity = context.entity;
        let Some(this) = world.entity(entity).get::<Self>() else {
            return;
        };
        let timer = ToastTimer::for_duration(this.duration);
        let node = this.tone.access_node(&this.text);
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
        commands.queue(move |world: &mut World| build_parts(world, entity));
        commands.run_system_cached_with(theme_toasts, Some(entity));
    }
}

/// The message's layout while the toast has no [`TextLayout`].
fn message_layout() -> TextLayout {
    TextLayout::linebreak(LineBreak::WordOrCharacter)
}

/// Spawns the children of a toast, or updates the ones it has.
fn build_parts(world: &mut World, toast: Entity) {
    let Some((config, refs, layout)) = world.get_entity(toast).ok().and_then(|entity| {
        let this = entity.get::<Toast>()?;
        Some((
            this.clone(),
            entity.get::<ToastRefs>().copied(),
            entity.get::<TextLayout>().copied(),
        ))
    }) else {
        return;
    };
    if let Some(refs) = refs {
        let dropped = [
            refs.action.filter(|_| config.action.is_none()),
            refs.close.filter(|_| !config.dismissible),
        ];
        // Before either goes: dropping a focused one forgets where the toast leads.
        if dropped.iter().any(Option::is_some)
            && let Err(err) =
                world.run_system_cached_with(keep_way_back_past_buttons, (toast, dropped))
        {
            error!("could not keep the way back past a toast's button: {err}");
        }
    }
    let text = refs.map_or_else(
        || {
            world
                .spawn((
                    Name::new("ToastText"),
                    message_layout(),
                    Pickable::IGNORE,
                    ChildOf(toast),
                ))
                .id()
        },
        |refs| refs.text,
    );
    if let Ok(mut entity) = world.get_entity_mut(text) {
        entity.insert(Text(config.text));
        // Without one, keep what the app set on the message itself.
        if let Some(layout) = layout {
            entity.insert(layout);
        }
    }

    let wanted = ToastRefs {
        text,
        icon: sync_icon(world, config.tone, refs.and_then(|refs| refs.icon)),
        action: sync_action(
            world,
            toast,
            config.action,
            refs.and_then(|refs| refs.action),
        ),
        close: sync_close(
            world,
            toast,
            config.dismissible.then_some(config.close_name),
            refs.and_then(|refs| refs.close),
        ),
    };
    if !world.entity(toast).contains::<Answerable>() {
        world
            .entity_mut(toast)
            .remove::<(FocusReturn, EarlierWay)>();
    }
    if refs != Some(wanted) {
        // A part added later still takes its place.
        let parts: Vec<Entity> = [wanted.icon, Some(text), wanted.action, wanted.close]
            .into_iter()
            .flatten()
            .collect();
        world
            .entity_mut(toast)
            .insert_children(0, &parts)
            .insert(wanted);
    }
}

fn pass_on_layout(
    insert: On<Insert<TextLayout>>,
    toasts: Query<(&TextLayout, &ToastRefs), With<Toast>>,
    mut commands: Commands,
) {
    if let Ok((&layout, refs)) = toasts.get(insert.entity) {
        commands.entity(refs.text).try_insert(layout);
    }
}

fn reset_layout(
    remove: On<Remove<TextLayout>>,
    toasts: Query<&ToastRefs, With<Toast>>,
    mut commands: Commands,
) {
    if let Ok(refs) = toasts.get(remove.entity) {
        commands.entity(refs.text).try_insert(message_layout());
    }
}

fn sync_icon(world: &mut World, tone: ToastTone, icon: Option<Entity>) -> Option<Entity> {
    let (Some(key), Some(accent)) = (tone.glyph(), tone.accent()) else {
        if let Some(icon) = icon {
            world.despawn(icon);
        }
        return None;
    };
    let image = glyph_images::shared(&mut DeferredWorld::from(&mut *world), key, || {
        tone_image(tone)
    });
    let bundle = Icon::bundle_with_color(image, ICON_SIZE, accent);
    if let Some(icon) = icon
        && let Ok(mut entity) = world.get_entity_mut(icon)
    {
        entity.insert(bundle);
        return Some(icon);
    }
    Some(
        world
            .spawn((bundle, Name::new("ToastIcon"), Pickable::IGNORE))
            .id(),
    )
}

fn sync_action(
    world: &mut World,
    toast: Entity,
    label: Option<String>,
    button: Option<Entity>,
) -> Option<Entity> {
    let Some(label) = label else {
        if let Some(button) = button {
            drop_button(world, toast, button);
        }
        return None;
    };
    let config = PushButton::from_label(label);
    if let Some(button) = button {
        world.entity_mut(button).insert(config);
        return Some(button);
    }
    let button = world
        .spawn((config, ButtonSize::Compact, GrowsWithLabel, ChildOf(toast)))
        .observe(move |_: On<Activate>, mut commands: Commands| {
            commands.queue(move |world: &mut World| close(world, toast, true));
        })
        .id();
    if let Some(mut node) = world.get_mut::<Node>(button) {
        node.max_width = px(MAX_ACTION_WIDTH);
        // Unlike a flex button, a grid one that is not stretched is held to its column.
        node.display = Display::Grid;
    }
    if let Some(label) = world
        .get::<PushButtonRefs>(button)
        .map(PushButtonRefs::label)
        && let Ok(mut entity) = world.get_entity_mut(label)
    {
        entity.insert(ActionLabel);
    }
    Some(button)
}

/// A new label or font may fit whole.
fn keep_action_words_whole(
    mut labels: Query<&mut TextLayout, (With<ActionLabel>, Or<(Changed<Text>, Changed<TextFont>)>)>,
) {
    for mut layout in &mut labels {
        if layout.linebreak != LineBreak::WordBoundary {
            layout.linebreak = LineBreak::WordBoundary;
        }
    }
}

/// Breaks between characters only once a word is wider than the button: `WordOrCharacter` from
/// the start lets a narrow parent squeeze the button and split short words.
fn break_long_action_words(
    mut labels: Query<
        (&ComputedNode, &ChildOf, &mut TextLayout),
        (With<ActionLabel>, Changed<ComputedNode>),
    >,
    buttons: Query<&ComputedNode>,
) {
    for (label, child_of, mut layout) in &mut labels {
        if layout.linebreak == LineBreak::WordBoundary
            && let Ok(button) = buttons.get(child_of.parent())
            && label.size.x > button.content_box().width() + 0.5
        {
            layout.linebreak = LineBreak::WordOrCharacter;
        }
    }
}

/// Puts the action on a row of its own when beside the message it would squeeze it.
fn stack_squeezing_actions(
    toasts: Query<(Ref<ComputedNode>, Ref<ToastRefs>, &Node, &ChildOf), With<Toast>>,
    stacks: Query<&ChildOf, With<ToastStack>>,
    computed: Query<Ref<ComputedNode>>,
    mut parts: Query<&mut Node, Without<Toast>>,
) {
    for (toast, refs, node, in_stack) in &toasts {
        let Some(action) = refs.action else {
            continue;
        };
        let Ok(button) = computed.get(action) else {
            continue;
        };
        let Ok(parent) = stacks
            .get(in_stack.parent())
            .and_then(|stack| computed.get(stack.parent()))
        else {
            continue;
        };
        let changed =
            toast.is_changed() || refs.is_changed() || button.is_changed() || parent.is_changed();
        // Not laid out, such as while waiting.
        if !changed || toast.size.x <= 0.0 {
            continue;
        }
        let physical = |val| match val {
            Val::Px(px) => Some(px / toast.inverse_scale_factor),
            _ => None,
        };
        let gap = physical(node.column_gap).unwrap_or_default();
        let width = physical(node.max_width).map_or(parent.size.x, |max| max.min(parent.size.x));
        let part_width = |part: Option<Entity>| {
            part.and_then(|part| computed.get(part).ok())
                .map_or(0.0, |part| part.size.x + gap)
        };
        let close = part_width(refs.close);
        let chrome = toast.size.x - toast.content_box().width();
        let column = width - chrome - part_width(refs.icon) - close;
        let stacked = column - gap - button.size.x < MIN_MESSAGE_WIDTH / toast.inverse_scale_factor;
        // Rows are set on every part: column flow would otherwise fill the second row.
        let first_row = if stacked {
            GridPlacement::start(1)
        } else {
            GridPlacement::default()
        };
        for part in [refs.icon, Some(refs.text), refs.close]
            .into_iter()
            .flatten()
        {
            if let Ok(mut node) = parts.get_mut(part)
                && node.grid_row != first_row
            {
                node.grid_row = first_row;
            }
        }
        let (row, grid_column, justify, top) = if stacked {
            let first = if refs.icon.is_some() { 2 } else { 1 };
            let span = if refs.close.is_some() { 2 } else { 1 };
            (
                GridPlacement::start(2),
                GridPlacement::start_span(first, span),
                JustifySelf::End,
                px(GAP),
            )
        } else {
            (default(), default(), default(), Val::ZERO)
        };
        if let Ok(mut node) = parts.get_mut(action)
            && (node.grid_row != row || node.grid_column != grid_column)
        {
            node.grid_row = row;
            node.grid_column = grid_column;
            node.justify_self = justify;
            node.margin.top = top;
        }
    }
}

/// `name` is `None` for a toast without a close button.
fn sync_close(
    world: &mut World,
    toast: Entity,
    name: Option<String>,
    button: Option<Entity>,
) -> Option<Entity> {
    let Some(name) = name else {
        if let Some(button) = button {
            drop_button(world, toast, button);
        }
        return None;
    };
    let cross = glyph_images::shared(
        &mut DeferredWorld::from(&mut *world),
        GlyphKey::Cross,
        cross_image,
    );
    let config = IconButton::new(cross, name, IconButtonSize::Small);
    if let Some(button) = button {
        world.entity_mut(button).insert(config);
        return Some(button);
    }
    Some(
        world
            .spawn((config, ChildOf(toast)))
            .observe(move |_: On<Activate>, mut commands: Commands| {
                commands.queue(move |world: &mut World| close(world, toast, false));
            })
            .id(),
    )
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
        // Apply what the observers queued first: closing a modal redirects the way back.
        world.flush();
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
        && let Some(origin) = world.get_resource::<FocusOrigin>()
    {
        let back = (FocusReturn(origin.to), origin.way.clone());
        world.entity_mut(toast).insert(back);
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

/// Whether following the ways back from `from`, through toasts and modals, comes to `toast`.
fn comes_to(
    toast: Entity,
    from: (Option<Entity>, WayInto),
    toast_of: &ToastOf,
    way_of_toast: impl Fn(Entity) -> Option<(Option<Entity>, WayInto)>,
    way_of_modal: impl Fn(Entity) -> Option<(Option<Entity>, WayInto)>,
) -> bool {
    let (mut to, mut way) = from;
    let mut seen = EntityHashSet::default();
    loop {
        let next = match to.and_then(|to| toast_of.of(to)) {
            Some(holder) if holder == toast => return true,
            Some(holder) => seen.insert(holder).then(|| way_of_toast(holder)),
            None => way
                .0
                .first()
                .and_then(|&modal| seen.insert(modal).then(|| way_of_modal(modal))),
        };
        let Some(next) = next.flatten() else {
            return false;
        };
        (to, way) = next;
    }
}

/// Remembers on a toast that gets the focus where it was before.
///
/// Coming back from a modal that opened from the toast, keeps the way back from before it too.
fn track_focus(
    focus: Res<InputFocus>,
    toast_of: ToastOf,
    returning: Query<(Entity, &FocusReturn, &WayInto, Option<&EarlierWay>), With<Answerable>>,
    modals: Query<(), With<Modal>>,
    returns: Query<&FocusReturn, With<Modal>>,
    mut origin: ResMut<FocusOrigin>,
    mut within: Local<Option<Entity>>,
    mut commands: Commands,
) {
    let focused = focus.get();
    let toast = focused.and_then(|entity| toast_of.of(entity));
    let way_of = |to| {
        WayInto::of(
            to,
            |entity| toast_of.parents.get(entity).ok().map(ChildOf::parent),
            |entity| modals.contains(entity),
        )
    };
    if let Some(toast) = toast {
        if *within != Some(toast) {
            // Whether the modals around the origin were opened, one from the next, from here.
            let opened_here = comes_to(
                toast,
                (origin.to, origin.way.clone()),
                &toast_of,
                |holder| {
                    let (_, back, way, earlier) = returning.get(holder).ok()?;
                    Some(leads_to(back.0, way, earlier))
                },
                |modal| returns.get(modal).ok().map(|back| (back.0, way_of(back.0))),
            );
            // A closed modal can leave the origin on a toast that leads here.
            if !(opened_here && origin.to.and_then(|to| toast_of.of(to)).is_some()) {
                let mut entity = commands.entity(toast);
                if !opened_here {
                    entity.try_remove::<EarlierWay>();
                } else if let Ok((_, &FocusReturn(to), way, None)) = returning.get(toast) {
                    entity.try_insert(EarlierWay {
                        to,
                        way: way.clone(),
                    });
                }
                entity.try_insert((FocusReturn(origin.to), origin.way.clone()));
            }
        }
    } else {
        origin.to = focused;
        origin.way = way_of(focused);
        // Focus cleared after it left a toast stays cleared when that toast goes.
        if focused.is_none() {
            for (toast, back, ..) in &returning {
                if back.0.is_some() {
                    commands
                        .entity(toast)
                        .try_insert((FocusReturn(None), WayInto::default()))
                        .try_remove::<EarlierWay>();
                }
            }
        }
    }
    *within = toast;
}

/// Sends a way back that leads into a closing modal to where the modal returns the focus, or, for
/// a toast that would then lead back to itself, to where it led before.
fn keep_way_back_past_modal(
    remove: On<Remove<FocusReturn>>,
    modals: Query<(), With<Modal>>,
    returns: Query<&FocusReturn>,
    returning: Query<(Entity, &WayInto, Option<&EarlierWay>), With<Answerable>>,
    toast_of: ToastOf,
    mut origin: ResMut<FocusOrigin>,
    mut commands: Commands,
) {
    let modal = remove.entity;
    let Ok(&FocusReturn(to)) = returns.get(modal) else {
        return;
    };
    if !modals.contains(modal) {
        return;
    }
    let way_of = |to| {
        WayInto::of(
            to,
            |entity| toast_of.parents.get(entity).ok().map(ChildOf::parent),
            |entity| modals.contains(entity),
        )
    };
    let way = way_of(to);
    let opener = to.and_then(|to| toast_of.of(to));
    let mut past_opener = None;
    for (toast, into, earlier) in &returning {
        let earlier = earlier.map(|earlier| (earlier.to, earlier.way.clone()));
        let leads_in = into.0.contains(&modal) && returns.contains(toast);
        // The modal returns into this toast, or to one that leads to it: it must not lead to
        // itself.
        let circles = leads_in
            && earlier.is_some()
            && comes_to(
                toast,
                (to, way.clone()),
                &toast_of,
                |holder| {
                    let back = returns.get(holder).ok()?;
                    let (_, into, earlier) = returning.get(holder).ok()?;
                    Some(leads_to(back.0, into, earlier))
                },
                |modal| {
                    let back = returns.get(modal).ok()?;
                    Some((back.0, way_of(back.0)))
                },
            );
        if opener == Some(toast) || circles {
            if leads_in && let Some((to, way)) = earlier.clone() {
                commands
                    .entity(toast)
                    .try_insert((FocusReturn(to), way))
                    .try_remove::<EarlierWay>();
            }
            if opener == Some(toast) {
                past_opener =
                    earlier.or_else(|| returns.get(toast).ok().map(|back| (back.0, into.clone())));
            }
            continue;
        }
        if earlier.is_some_and(|(_, earlier)| earlier.0.contains(&modal)) {
            commands.entity(toast).try_insert(EarlierWay {
                to,
                way: way.clone(),
            });
        }
        if leads_in {
            commands
                .entity(toast)
                .try_insert((FocusReturn(to), way.clone()));
        }
    }
    if origin.way.0.contains(&modal) {
        let (to, way) = past_opener.unwrap_or((to, way));
        *origin = FocusOrigin { to, way };
    }
}

/// Sends every way back that leads into a despawning toast to where the toast leads.
fn keep_way_back_past_toast(
    despawn: On<Despawn<Answerable>>,
    toasts: Query<(&FocusReturn, &WayInto, Option<&EarlierWay>), With<Answerable>>,
    answerable: Query<(), With<Answerable>>,
    returns: Query<(Entity, &FocusReturn)>,
    kept: Query<(Entity, &EarlierWay)>,
    toast_of: ToastOf,
    mut commands: Commands,
) {
    let gone = despawn.entity;
    let Ok((back, way, earlier)) = toasts.get(gone) else {
        return;
    };
    redirect_ways_back(
        |holder, held| holder != gone && toast_of.of(held) == Some(gone),
        leads_to(back.0, way, earlier),
        &returns,
        &kept,
        &answerable,
        &mut commands,
    );
}

/// Sends every way back to a button that `toast` is about to drop to where the toast leads.
fn keep_way_back_past_buttons(
    input: In<(Entity, [Option<Entity>; 2])>,
    toasts: Query<(&FocusReturn, &WayInto, Option<&EarlierWay>)>,
    answerable: Query<(), With<Answerable>>,
    returns: Query<(Entity, &FocusReturn)>,
    kept: Query<(Entity, &EarlierWay)>,
    mut commands: Commands,
) {
    let (toast, dropped) = input.0;
    let Ok((back, way, earlier)) = toasts.get(toast) else {
        return;
    };
    redirect_ways_back(
        |_, held| dropped.contains(&Some(held)),
        leads_to(back.0, way, earlier),
        &returns,
        &kept,
        &answerable,
        &mut commands,
    );
}

/// Where a toast leads once it, or the part of it that was left from, is gone.
fn leads_to(
    to: Option<Entity>,
    way: &WayInto,
    earlier: Option<&EarlierWay>,
) -> (Option<Entity>, WayInto) {
    earlier.map_or_else(
        || (to, way.clone()),
        |earlier| (earlier.to, earlier.way.clone()),
    )
}

/// Points at `to` every way back, current or earlier, whose holder and target `leads_out` picks.
fn redirect_ways_back(
    leads_out: impl Fn(Entity, Entity) -> bool,
    (to, way): (Option<Entity>, WayInto),
    returns: &Query<(Entity, &FocusReturn)>,
    kept: &Query<(Entity, &EarlierWay)>,
    answerable: &Query<(), With<Answerable>>,
    commands: &mut Commands,
) {
    for (holder, held) in returns {
        if held.0.is_some_and(|held| leads_out(holder, held)) {
            let mut entity = commands.entity(holder);
            entity.try_insert(FocusReturn(to));
            if answerable.contains(holder) {
                entity.try_insert(way.clone());
            }
        }
    }
    for (holder, earlier) in kept {
        if earlier.to.is_some_and(|held| leads_out(holder, held)) {
            commands.entity(holder).try_insert(EarlierWay {
                to,
                way: way.clone(),
            });
        }
    }
}

/// The buttons of the showing toasts beside a modal, which share its Tab cycle.
#[derive(SystemParam)]
pub(crate) struct ToastButtons<'w, 's> {
    showing: Query<
        'w,
        's,
        (Entity, &'static ToastRefs),
        (With<Answerable>, With<ToastPlaced>, Without<ToastWaiting>),
    >,
    modals: Query<'w, 's, (), With<Modal>>,
    stops: Query<'w, 's, &'static TabIndex>,
    shown: Query<'w, 's, (Option<&'static Node>, Option<&'static InheritedVisibility>)>,
    parents: Query<'w, 's, &'static ChildOf>,
    children: Query<'w, 's, &'static Children>,
}

impl ToastButtons<'_, '_> {
    /// Oldest toast first in tree order, in each the action before the close button.
    pub(crate) fn beside(&self, modal: Entity) -> Vec<Entity> {
        let mut toasts: Vec<(Vec<usize>, ToastRefs)> = self
            .showing
            .iter()
            .filter(|&(toast, _)| self.is_beside(toast, modal))
            .map(|(toast, refs)| (self.tree_position(toast), *refs))
            .collect();
        toasts.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
        toasts
            .into_iter()
            .flat_map(|(_, refs)| [refs.action, refs.close])
            .flatten()
            .filter(|&button| self.takes_focus(button))
            .collect()
    }

    /// Whether `entity` is one of the buttons of [`Self::beside`], without listing them.
    pub(crate) fn contains(&self, entity: Entity, modal: Entity) -> bool {
        let Ok(parent) = self.parents.get(entity) else {
            return false;
        };
        self.showing
            .get(parent.parent())
            .is_ok_and(|(toast, refs)| {
                [refs.action, refs.close].contains(&Some(entity))
                    && self.is_beside(toast, modal)
                    && self.takes_focus(entity)
            })
    }

    /// Whether `entity` is a showing toast with a button.
    pub(crate) fn is_toast(&self, entity: Entity) -> bool {
        self.showing.contains(entity)
    }

    fn takes_focus(&self, button: Entity) -> bool {
        self.stops.get(button).is_ok_and(|index| index.0 >= 0)
            && !is_hidden(button, &self.shown, &self.parents)
    }

    /// In the UI tree of `modal`, and in no modal.
    fn is_beside(&self, toast: Entity, modal: Entity) -> bool {
        let root = |entity| self.parents.iter_ancestors(entity).last().unwrap_or(entity);
        root(toast) == root(modal)
            && !self
                .parents
                .iter_ancestors(toast)
                .any(|ancestor| self.modals.contains(ancestor))
    }

    /// The child indices from the root down to `entity`.
    fn tree_position(&self, entity: Entity) -> Vec<usize> {
        let mut path = Vec::new();
        let mut child = entity;
        for parent in self.parents.iter_ancestors(entity) {
            let index = self
                .children
                .get(parent)
                .ok()
                .and_then(|children| children.iter().position(|c| c == child));
            path.push(index.unwrap_or_default());
            child = parent;
        }
        path.reverse();
        path
    }
}

/// Keeps a press on a toast from clearing the focus by itself; what lies beneath handles the press
/// as usual.
fn keep_focus_on_press(mut acquire: On<AcquireFocus>, toasts: Query<(), With<Answerable>>) {
    if toasts.contains(acquire.focused_entity) {
        acquire.propagate(false);
    }
}

/// A white shape on transparent with its mark cut out: an "i" in a circle, a "!" in a triangle
/// or a cross in an octagon.
#[expect(
    clippy::cast_sign_loss,
    reason = "the covered share is between 0 and 1"
)]
fn tone_image(tone: ToastTone) -> Image {
    const SIZE: u16 = 32;
    const SAMPLES: u16 = 4;
    let covered = |p: Vec2| {
        // Relative to the center, y down.
        let p = p - Vec2::splat(f32::from(SIZE) / 2.0);
        let a = p.abs();
        let stem = |top: f32, bottom: f32| a.x <= 2.0 && p.y >= top && p.y <= bottom;
        match tone {
            ToastTone::Neutral => false,
            ToastTone::Info => {
                p.length() <= 15.0 && !stem(-2.0, 9.0) && p.distance(vec2(0.0, -7.0)) > 2.5
            }
            ToastTone::Warning => {
                p.y <= 13.0
                    && a.x <= (p.y + 15.0) * 0.57
                    && !stem(-5.0, 4.0)
                    && p.distance(vec2(0.0, 8.5)) > 2.3
            }
            ToastTone::Problem => {
                let cross = a.max_element() <= 7.0 && (a.x - a.y).abs() <= 2.8;
                a.max_element() <= 15.0 && a.x + a.y <= 21.0 && !cross
            }
        }
    };
    let mut data = Vec::with_capacity(usize::from(SIZE) * usize::from(SIZE) * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut hits = 0u16;
            for (i, j) in (0..SAMPLES).flat_map(|i| (0..SAMPLES).map(move |j| (i, j))) {
                let offset = (vec2(f32::from(i), f32::from(j)) + 0.5) / f32::from(SAMPLES);
                hits += u16::from(covered(vec2(f32::from(x), f32::from(y)) + offset));
            }
            let alpha = f32::from(hits) / f32::from(SAMPLES * SAMPLES);
            data.extend([255, 255, 255, (alpha * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: u32::from(SIZE),
            height: u32::from(SIZE),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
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

/// The toasts added so far, to number each [`ToastArrival`].
#[derive(Resource, Debug, Default)]
struct ToastArrivals(u64);

/// Query order is not spawn order, so this keeps the order toasts came in.
#[derive(Component, Copy, Clone, Debug, Default, Reflect)]
#[reflect(Component)]
struct ToastArrival(u64);

/// Marks a toast that is in its stack, showing or waiting.
#[derive(Component, Copy, Clone, Debug, Reflect)]
#[reflect(Component)]
struct ToastPlaced;

/// Marks a toast that waits for a place, with the `display` to give back to its `Node`.
#[derive(Component, Copy, Clone, Debug, Reflect)]
#[reflect(Component)]
struct ToastWaiting(Display);

fn any_fresh_toast(fresh: Query<(), (With<Toast>, Without<ToastPlaced>)>) -> bool {
    !fresh.is_empty()
}

fn a_place_may_be_free(
    limit: Res<ToastLimit>,
    changed: Query<(), (With<ToastStack>, Changed<Children>)>,
) -> bool {
    limit.is_changed() || !changed.is_empty()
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
    mut fresh: Query<(&Toast, &mut ToastTimer, &mut Node, Option<&ChildOf>), Without<ToastPlaced>>,
    arrivals: Query<(Entity, &ToastArrival), (With<Toast>, Without<ToastPlaced>)>,
    mut placed: Query<(&ChildOf, &Toast, &mut ToastTimer), With<ToastPlaced>>,
) {
    let mut known: HashMap<Entity, Entity> = stacks
        .iter()
        .map(|(stack, parent)| (parent.parent(), stack))
        .collect();
    let mut kept: Vec<(Entity, Toast, Entity)> = Vec::new();
    let mut order: Vec<(u64, Entity)> = arrivals
        .iter()
        .map(|(entity, arrival)| (arrival.0, entity))
        .collect();
    order.sort_unstable();
    for (_, entity) in order {
        let Ok((toast, mut timer, mut node, parent)) = fresh.get_mut(entity) else {
            continue;
        };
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
        let existing = placed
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
        kept.push((target, toast.clone(), entity));
        commands
            .entity(entity)
            .insert((ToastPlaced, ToastWaiting(node.display), ChildOf(target)));
        node.display = Display::None;
    }
}

fn show_toasts(
    mut commands: Commands,
    limit: Res<ToastLimit>,
    stacks: Query<&Children, With<ToastStack>>,
    showing: Query<(), (With<Toast>, With<ToastPlaced>, Without<ToastWaiting>)>,
    mut waiting: Query<(&mut Node, &ToastWaiting), With<Toast>>,
) {
    for children in &stacks {
        let taken = children
            .iter()
            .filter(|&child| showing.contains(child))
            .count();
        let mut free = limit.0.saturating_sub(taken);
        for child in children.iter() {
            if free == 0 {
                break;
            }
            let Ok((mut node, &ToastWaiting(display))) = waiting.get_mut(child) else {
                continue;
            };
            node.display = display;
            commands.entity(child).remove::<ToastWaiting>();
            free -= 1;
        }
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
    mut toasts: Query<(Entity, &mut ToastTimer), (With<ToastPlaced>, Without<ToastWaiting>)>,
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
    mut toasts: Query<(&Toast, &ToastRefs, &mut BorderColor)>,
    mut texts: Query<(&mut TextColor, &mut TextFont)>,
) {
    for (toast, refs, mut border) in one_or_all(&mut toasts, toast.0) {
        border.set_if_neq(BorderColor::all(toast.tone.border(theme.colors())));
        let Ok((mut color, mut font)) = texts.get_mut(refs.text) else {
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

/// The diagonal cross of the close button.
fn cross_image() -> Image {
    from_distance(|p| {
        let p = p - Vec2::splat(GLYPH_SIZE / 2.0);
        // Across the nearer diagonal, and along the longer axis from the center.
        let across = (p.x.abs() - p.y.abs()).abs() * std::f32::consts::FRAC_1_SQRT_2;
        (across - 1.0).max(p.abs().max_element() - 5.0)
    })
}
