//! `Slider`: a horizontal range control over Bevy's headless slider.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::system::SystemParam;
use bevy::ecs::world::DeferredWorld;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{FocusedInput, InputFocus};
use bevy::picking::PickingSystems;
use bevy::picking::backend::HitData;
use bevy::picking::events::pointer_events;
use bevy::picking::hover::{
    HoverMap, Hovered, PointerCaptureMap, PreviousHoverMap, update_interactions,
};
use bevy::picking::pointer::{PointerAction, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::{
    Slider as HeadlessSlider, SliderDragState, SliderOrientation, SliderRange, SliderStep,
    SliderThumb, SliderValue, TrackClick, ValueChange,
};

use crate::focus::{
    AccessibilitySync, TabStop, clear_label, clear_value, sync_label, sync_role, sync_value,
};
use crate::scroll_area::{DragTaken, OwnsTouchDrag};
use crate::step_range::{RangeError, StepRange};
use crate::theme::{Theme, ThemeColors, one_or_all};
use crate::{HoverLock, end_press};

/// Registers the systems and observers of [`Slider`].
#[derive(Copy, Clone, Debug)]
pub struct SliderPlugin;

impl Plugin for SliderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Reinserting>()
            .init_resource::<SetAside>()
            .add_observer(on_value_change)
            .add_observer(on_insert_value)
            .add_observer(keep_navigation_keys)
            .add_observer(drop_taken_drag)
            .add_systems(
                PreUpdate,
                (
                    (remember_presses, set_aside_other_pointers)
                        .chain()
                        .after(update_interactions)
                        .before(pointer_events)
                        .run_if(resource_exists::<Messages<PointerInput>>),
                    put_hits_back.after(pointer_events),
                )
                    .in_set(PickingSystems::Hover),
            )
            .add_systems(
                Last,
                forget_presses.run_if(resource_exists::<Messages<PointerInput>>),
            )
            .add_systems(
                Update,
                (
                    restyle_sliders,
                    end_canceled_presses.run_if(a_touch_was_canceled),
                    (|| None::<Entity>)
                        .pipe(theme_sliders)
                        .run_if(resource_changed::<Theme>),
                ),
            )
            .add_systems(PostUpdate, sync_accessibility.in_set(AccessibilitySync));
    }
}

/// How a [`Slider`] shows its value.
pub type SliderFormat = fn(f32) -> String;

/// Why a [`Slider`] could not be built.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum SliderError {
    /// The initial value is NaN or infinite.
    NonFiniteValue,
    /// The minimum or the maximum is NaN or infinite.
    NonFiniteBound,
    /// The minimum is greater than the maximum.
    ReversedBounds,
    /// The distance between the bounds is not a finite `f32`.
    RangeTooWide,
    /// The step is not positive and finite.
    InvalidStep,
}

impl std::fmt::Display for SliderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NonFiniteValue => "the slider value must be finite",
            Self::NonFiniteBound => "the slider bounds must be finite",
            Self::ReversedBounds => "the slider minimum must not exceed its maximum",
            Self::RangeTooWide => "the distance between the slider bounds must fit an f32",
            Self::InvalidStep => "the slider step must be positive and finite",
        })
    }
}

impl std::error::Error for SliderError {}

impl From<RangeError> for SliderError {
    fn from(error: RangeError) -> Self {
        match error {
            RangeError::NonFiniteBound => Self::NonFiniteBound,
            RangeError::ReversedBounds => Self::ReversedBounds,
            RangeError::InvalidStep => Self::InvalidStep,
        }
    }
}

/// The default minimum width of the value label, in logical pixels.
pub const DEFAULT_LABEL_MIN_WIDTH_PX: f32 = 54.0;

/// The width of a slider whose `Node` leaves it `Auto`, in logical pixels.
pub const DEFAULT_WIDTH_PX: f32 = 200.0;

const HEIGHT_PX: f32 = 20.0;
const THUMB_PX: f32 = 16.0;
const TRACK_PX: f32 = 4.0;
const LABEL_GAP_PX: f32 = 12.0;

/// A horizontal slider over Bevy's headless `bevy::ui_widgets::Slider`.
///
/// Observe `ValueChange<f32>` on it for the value rounded to `step`; insert a `SliderValue` to set
/// it, which is replaced by its [`snap`](Self::snap) when it differs. A slider with a `format` owns
/// the `margin.right` of its `Node`.
///
/// The component is immutable; insert a new value to change it. A `&mut` query does not compile:
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::slider::Slider;
///
/// fn edit(mut widgets: Query<&mut Slider>) {
///     for mut widget in &mut widgets {
///         let _ = &mut *widget;
///     }
/// }
/// ```
#[derive(Component, Clone, Debug, Reflect)]
#[reflect(Component, from_reflect = false)]
#[component(immutable, on_insert = Self::on_insert)]
#[require(
    Node,
    Name::new("Slider"),
    HeadlessSlider {
        track_click: TrackClick::Snap,
        orientation: SliderOrientation::Horizontal,
    },
    Hovered,
    TabStop,
    OwnsTouchDrag
)]
pub struct Slider {
    value: f32,
    min: f32,
    max: f32,
    step: Option<f32>,
    /// Turns the value into the text beside the track; `None` for no text.
    #[reflect(ignore)]
    pub format: Option<SliderFormat>,
    /// The minimum width of the value label, in logical pixels.
    pub label_min_width: f32,
    /// The accessible name of the slider; a slider without one has no label.
    pub name: Option<String>,
}

impl Slider {
    /// A continuous slider at `value` between `min` and `max`, without a label.
    ///
    /// A finite `value` outside the range is clamped into it.
    ///
    /// # Errors
    ///
    /// [`SliderError::NonFiniteBound`] when a bound is NaN or infinite,
    /// [`SliderError::ReversedBounds`] when `min > max`,
    /// [`SliderError::RangeTooWide`] when `max - min` overflows an `f32` and
    /// [`SliderError::NonFiniteValue`] when `value` is NaN or infinite.
    pub fn new(value: f32, min: f32, max: f32) -> Result<Self, SliderError> {
        StepRange::new(min, max)?;
        if !(max - min).is_finite() {
            return Err(SliderError::RangeTooWide);
        }
        if !value.is_finite() {
            return Err(SliderError::NonFiniteValue);
        }
        Ok(Self {
            value: value.clamp(min, max),
            min,
            max,
            step: None,
            format: None,
            label_min_width: DEFAULT_LABEL_MIN_WIDTH_PX,
            name: None,
        })
    }

    /// The value it starts at.
    #[must_use]
    pub const fn value(&self) -> f32 {
        self.value
    }

    /// The value at the left end.
    #[must_use]
    pub const fn min(&self) -> f32 {
        self.min
    }

    /// The value at the right end.
    #[must_use]
    pub const fn max(&self) -> f32 {
        self.max
    }

    /// The distance between the values it can take; `None` for any value.
    #[must_use]
    pub const fn step(&self) -> Option<f32> {
        self.step
    }

    /// The slider moving in steps of `step` from `min`. A step larger than the
    /// range is valid: only the minimum can then be picked.
    ///
    /// # Errors
    ///
    /// [`SliderError::InvalidStep`] unless `step` is positive and finite.
    pub fn with_step(mut self, step: f32) -> Result<Self, SliderError> {
        StepRange::new(self.min, self.max)?.with_step(step)?;
        self.step = Some(step);
        Ok(self)
    }

    /// The slider showing its value as `format` gives it, beside the track.
    #[must_use]
    pub const fn with_format(mut self, format: SliderFormat) -> Self {
        self.format = Some(format);
        self
    }

    /// The slider with `name` as its accessible name.
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The slider with a value label at least `width` logical pixels wide.
    #[must_use]
    pub const fn with_label_min_width(mut self, width: f32) -> Self {
        self.label_min_width = width;
        self
    }

    /// `value` within the range, on a step when the slider has one; the minimum
    /// for a NaN or infinite `value`.
    #[must_use]
    pub fn snap(&self, value: f32) -> f32 {
        self.range().map_or(self.min, |range| range.snap(value))
    }

    fn range(&self) -> Result<StepRange, RangeError> {
        let range = StepRange::new(self.min, self.max)?;
        self.step.map_or(Ok(range), |step| range.with_step(step))
    }

    fn key_step(&self) -> f32 {
        let step = self
            .step
            .unwrap_or_else(|| ((self.max - self.min) / 100.0).max(f32::EPSILON));
        // A step wider than the range moves nothing but must stay finite.
        step.min(f32::MAX)
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let entity = context.entity;
        // Look for old parts in a command: a hook runs before an earlier batched insert has built.
        world
            .commands()
            .queue(move |world: &mut World| Self::rebuild(world.into(), entity));
    }

    fn rebuild(mut world: DeferredWorld, entity: Entity) {
        let Some(slider) = world.get::<Self>(entity).cloned() else {
            return;
        };
        let old_parts = world.entity(entity).get::<SliderRefs>().copied();
        let margin = match (slider.format, old_parts.and_then(|old| old.label)) {
            (Some(_), _) => Some(Val::Px(slider.label_min_width + LABEL_GAP_PX)),
            (None, Some(_)) => Some(Val::Px(0.0)),
            (None, None) => None,
        };
        if let (Some(margin), Some(mut node)) = (margin, world.get_mut::<Node>(entity)) {
            node.margin.right = margin;
        }
        let mut commands = world.commands();
        if let Some(old) = old_parts {
            for part in [Some(old.track), Some(old.fill), Some(old.travel), old.label]
                .into_iter()
                .flatten()
            {
                commands.entity(part).despawn();
            }
        }

        let value = slider.snap(slider.value);
        commands.entity(entity).insert((
            SliderValue(value),
            SliderRange::new(slider.min, slider.max),
            SliderStep(slider.key_step()),
        ));

        let ignore = Pickable::IGNORE;
        let bar = |left: Val, width: Val, right: Val| Node {
            position_type: PositionType::Absolute,
            left,
            right,
            width,
            top: Val::Px((HEIGHT_PX - TRACK_PX) / 2.0),
            height: Val::Px(TRACK_PX),
            border_radius: BorderRadius::all(Val::Px(TRACK_PX / 2.0)),
            ..default()
        };
        let track = commands
            .spawn((
                Name::new("SliderTrack"),
                bar(Val::Px(0.0), Val::Auto, Val::Px(0.0)),
                BackgroundColor::default(),
                ignore,
                ChildOf(entity),
            ))
            .id();
        let fill = commands
            .spawn((
                Name::new("SliderFill"),
                bar(Val::Px(0.0), Val::Percent(0.0), Val::Auto),
                BackgroundColor::default(),
                ignore,
                ChildOf(entity),
            ))
            .id();
        // The thumb's left edge moves over the slider's width less its own, as the
        // headless slider's pointer math assume.
        let travel = commands
            .spawn((
                Name::new("SliderTravel"),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    right: Val::Px(THUMB_PX),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    ..default()
                },
                ignore,
                ChildOf(entity),
            ))
            .id();
        let thumb = commands
            .spawn((
                Name::new("SliderThumb"),
                SliderThumb,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(0.0),
                    top: Val::Px((HEIGHT_PX - THUMB_PX) / 2.0),
                    width: Val::Px(THUMB_PX),
                    height: Val::Px(THUMB_PX),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor::default(),
                BorderColor::default(),
                BoxShadow::default(),
                ChildOf(travel),
            ))
            .id();
        let label = slider.format.map(|_| {
            let label = commands
                .spawn((
                    Name::new("SliderLabel"),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(100.0),
                        top: Val::Px(0.0),
                        bottom: Val::Px(0.0),
                        margin: UiRect::left(Val::Px(LABEL_GAP_PX)),
                        min_width: Val::Px(slider.label_min_width),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    ignore,
                    ChildOf(entity),
                ))
                .id();
            commands.spawn((
                Text::default(),
                TextLayout::default().with_justify(Justify::Center),
                ignore,
                ChildOf(label),
            ));
            label
        });
        commands.entity(entity).insert(SliderRefs {
            track,
            fill,
            travel,
            thumb,
            label,
        });
        commands.run_system_cached_with(theme_sliders, Some(entity));
    }
}

/// The parts of a [`Slider`], for reading.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::slider::SliderRefs;
/// # let e = Entity::PLACEHOLDER;
/// let _ = SliderRefs { track: e, fill: e, travel: e, thumb: e, label: None };
/// ```
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::slider::SliderRefs;
/// fn change(mut q: Query<&mut SliderRefs>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct SliderRefs {
    track: Entity,
    fill: Entity,
    travel: Entity,
    thumb: Entity,
    label: Option<Entity>,
}

impl SliderRefs {
    /// The track, the full width of the slider.
    #[must_use]
    pub const fn track(&self) -> Entity {
        self.track
    }

    /// The fill over the track, from the left end to the thumb.
    #[must_use]
    pub const fn fill(&self) -> Entity {
        self.fill
    }

    /// The node the thumb moves along.
    #[must_use]
    pub const fn travel(&self) -> Entity {
        self.travel
    }

    /// The thumb, a `SliderThumb`.
    #[must_use]
    pub const fn thumb(&self) -> Entity {
        self.thumb
    }

    /// The node of the value label, when the slider has a `format`.
    #[must_use]
    pub const fn label(&self) -> Option<Entity> {
        self.label
    }
}

struct Look {
    thumb: Color,
    ink: Color,
    track: Color,
    text: Color,
}

const fn look(colors: &ThemeColors, disabled: bool, pressed: bool, hovered: bool) -> Look {
    let thumb = if disabled {
        colors.card_surface
    } else if pressed {
        colors.accent
    } else if hovered {
        colors.accent_subtle
    } else {
        colors.card_surface
    };
    Look {
        thumb,
        ink: if disabled {
            colors.text_disabled
        } else {
            colors.slider_fill
        },
        track: colors.slider_track,
        text: if disabled {
            colors.text_disabled
        } else {
            colors.text_primary
        },
    }
}

#[derive(SystemParam)]
struct SliderStyler<'w, 's> {
    hover_lock: Res<'w, HoverLock>,
    theme: Res<'w, Theme>,
    nodes: Query<'w, 's, &'static mut Node, Without<Slider>>,
    backgrounds: Query<'w, 's, &'static mut BackgroundColor>,
    borders: Query<'w, 's, &'static mut BorderColor>,
    shadows: Query<'w, 's, &'static mut BoxShadow>,
    children: Query<'w, 's, &'static Children>,
    texts: Query<
        'w,
        's,
        (
            &'static mut Text,
            &'static mut TextColor,
            &'static mut TextFont,
        ),
    >,
}

type SliderState = (
    Entity,
    &'static Slider,
    &'static SliderRefs,
    &'static SliderValue,
    &'static SliderRange,
    &'static Hovered,
    &'static SliderDragState,
    Has<Pressed>,
    Has<InteractionDisabled>,
);

impl SliderStyler<'_, '_> {
    fn style(
        &mut self,
        (_, slider, refs, value, range, hovered, drag, pressed, disabled): <SliderState as bevy::ecs::query::QueryData>::Item<'_, '_>,
    ) {
        let look = look(
            self.theme.colors(),
            disabled,
            pressed || drag.dragging,
            self.hover_lock.hovered(*hovered),
        );
        let position = range.thumb_position(value.0) * 100.0;
        let at = Val::Percent(position);
        if let Ok(mut node) = self.nodes.get_mut(refs.thumb)
            && node.left != at
        {
            node.left = at;
        }
        if let Ok(mut node) = self.nodes.get_mut(refs.fill)
            && node.width != at
        {
            node.width = at;
        }
        for (part, color) in [
            (refs.track, look.track),
            (refs.fill, look.ink),
            (refs.thumb, look.thumb),
        ] {
            if let Ok(mut background) = self.backgrounds.get_mut(part) {
                background.0 = color;
            }
        }
        if let Ok(mut border) = self.borders.get_mut(refs.thumb) {
            border.set_all(look.ink);
        }
        let (Some(label), Some(format)) = (refs.label, slider.format) else {
            return;
        };
        let Some(text_entity) = self
            .children
            .get(label)
            .ok()
            .and_then(|children| children.first().copied())
        else {
            return;
        };
        if let Ok((mut text, mut color, _)) = self.texts.get_mut(text_entity) {
            let shown = format(value.0);
            if text.0 != shown {
                text.0 = shown;
            }
            color.set_if_neq(TextColor(look.text));
        }
    }

    fn set_radius(&mut self, refs: &SliderRefs) {
        let radius = BorderRadius::all(self.theme.control_radius);
        if let Ok(mut node) = self.nodes.get_mut(refs.thumb)
            && node.border_radius != radius
        {
            node.border_radius = radius;
        }
    }

    fn set_shadow(&mut self, refs: &SliderRefs) {
        if let Ok(mut shadow) = self.shadows.get_mut(refs.thumb) {
            *shadow = self.theme.small_shadow().into();
        }
    }

    fn set_font(&mut self, refs: &SliderRefs) {
        let Some(text_entity) = refs
            .label
            .and_then(|label| self.children.get(label).ok())
            .and_then(|children| children.first().copied())
        else {
            return;
        };
        if let Ok((_, _, mut font)) = self.texts.get_mut(text_entity) {
            font.set_if_neq(TextFont {
                font: self.theme.body_font.clone().into(),
                font_size: Theme::font_size(self.theme.font_size_secondary),
                ..default()
            });
        }
    }
}

fn theme_sliders(
    slider_ref: In<Option<Entity>>,
    mut sliders: Query<(SliderState, &mut Node)>,
    mut styler: SliderStyler,
) {
    for (state, mut node) in one_or_all(&mut sliders, slider_ref.0) {
        if node.width == Val::Auto {
            node.width = Val::Px(DEFAULT_WIDTH_PX);
        }
        if node.height != Val::Px(HEIGHT_PX) {
            node.height = Val::Px(HEIGHT_PX);
        }
        styler.set_font(state.2);
        styler.set_shadow(state.2);
        styler.set_radius(state.2);
        styler.style(state);
    }
}

type SliderStyleChange = Or<(
    Changed<Hovered>,
    Changed<SliderValue>,
    Changed<SliderDragState>,
    Added<Pressed>,
    Added<InteractionDisabled>,
)>;

fn restyle_sliders(
    changed: Query<SliderState, SliderStyleChange>,
    sliders: Query<SliderState>,
    changed_ids: Query<(), SliderStyleChange>,
    mut released: RemovedComponents<Pressed>,
    mut enabled: RemovedComponents<InteractionDisabled>,
    mut removed: Local<Vec<Entity>>,
    mut styler: SliderStyler,
) {
    for state in &changed {
        styler.style(state);
    }
    removed.clear();
    removed.extend(released.read().chain(enabled.read()));
    removed.sort_unstable();
    removed.dedup();
    for &entity in &*removed {
        if changed_ids.contains(entity) {
            continue;
        }
        if let Ok(state) = sliders.get(entity) {
            styler.style(state);
        }
    }
}

/// Runs before the app's observers on the slider, so they see the rounded value.
fn on_value_change(
    mut change: On<ValueChange<f32>>,
    sliders: Query<(&Slider, &SliderValue)>,
    mut commands: Commands,
) {
    let source = change.event().source;
    let Ok((slider, current)) = sliders.get(source) else {
        return;
    };
    let value = slider.snap(change.event().value);
    change.event_mut().value = value;
    if current.0.to_bits() != value.to_bits() {
        commands.entity(source).insert(SliderValue(value));
    }
}

/// The slider whose `SliderValue` [`snap_value`] is inserting.
#[derive(Resource, Default)]
struct Reinserting(Option<Entity>);

fn on_insert_value(
    insert: On<Insert<SliderValue>>,
    sliders: Query<(), With<Slider>>,
    mut reinserting: ResMut<Reinserting>,
    mut commands: Commands,
) {
    let entity = insert.entity;
    // Do not snap our own reinsert: a `snap` that moved its own result would loop here.
    if reinserting.0 == Some(entity) {
        reinserting.0 = None;
    } else if sliders.contains(entity) {
        // Read the value when the command runs: a later write must not be overwritten.
        commands.queue(move |world: &mut World| snap_value(world, entity));
    }
}

fn snap_value(world: &mut World, entity: Entity) {
    let (Some(slider), Some(current)) = (
        world.get::<Slider>(entity),
        world.get::<SliderValue>(entity),
    ) else {
        return;
    };
    let value = slider.snap(current.0);
    if current.0.to_bits() == value.to_bits() {
        return;
    }
    let Some(mut reinserting) = world.get_resource_mut::<Reinserting>() else {
        return;
    };
    reinserting.0 = Some(entity);
    world.entity_mut(entity).insert(SliderValue(value));
}

/// The finger or mouse holding a slider, and the value from before its press.
#[derive(Component, Debug, Copy, Clone)]
struct BeforePress {
    pointer: PointerId,
    value: f32,
}

type PressedSliders<'w, 's> = Query<
    'w,
    's,
    (
        &'static SliderValue,
        &'static SliderDragState,
        Option<&'static BeforePress>,
        Has<Pressed>,
    ),
    (With<Slider>, Without<InteractionDisabled>),
>;

// Read before the press is sent: a track press moves the value, and a thumb press sends no
// `Pressed`.
fn remember_presses(
    mut inputs: MessageReader<PointerInput>,
    hover_map: Option<Res<HoverMap>>,
    parents: Query<&ChildOf>,
    sliders: PressedSliders,
    mut commands: Commands,
) {
    // The commands below are not applied yet for a second press of the same frame.
    let mut taken = EntityHashSet::default();
    for input in inputs.read() {
        if !matches!(input.action, PointerAction::Press(PointerButton::Primary)) {
            continue;
        }
        let Some(hits) = hover_map
            .as_ref()
            .and_then(|map| map.get(&input.pointer_id))
        else {
            continue;
        };
        for &hit in hits.keys() {
            let slider = std::iter::once(hit)
                .chain(parents.iter_ancestors(hit))
                .find_map(|entity| Some((entity, sliders.get(entity).ok()?)));
            let Some((entity, (value, _, before, _))) = slider else {
                continue;
            };
            // Another pointer's until it lifts, even while it only rests on the thumb.
            if before.is_none_or(|before| before.pointer == input.pointer_id)
                && taken.insert(entity)
            {
                commands.entity(entity).try_insert(BeforePress {
                    pointer: input.pointer_id,
                    value: value.0,
                });
            }
        }
    }
}

/// The hits kept from picking while it sends its events: the pointer, whether from the previous
/// hover map, and the hit.
#[derive(Resource, Default)]
struct SetAside(Vec<(PointerId, bool, Entity, HitData)>);

// A button event of any other pointer reaches Bevy's slider, which takes it, so hide the held
// slider from that pointer.
fn set_aside_other_pointers(
    mut inputs: MessageReader<PointerInput>,
    hover_map: Option<ResMut<HoverMap>>,
    previous: Option<ResMut<PreviousHoverMap>>,
    held: Query<(Entity, &BeforePress)>,
    parents: Query<&ChildOf>,
    mut aside: ResMut<SetAside>,
) {
    let (Some(mut hover_map), Some(mut previous)) = (hover_map, previous) else {
        return;
    };
    for input in inputs.read() {
        if !matches!(
            input.action,
            PointerAction::Press(_) | PointerAction::Release(_) | PointerAction::Cancel
        ) {
            continue;
        }
        let pointer = input.pointer_id;
        let on_held = |hit: Entity| {
            held.iter().any(|(slider, before)| {
                before.pointer != pointer
                    && (hit == slider || parents.iter_ancestors(hit).any(|a| a == slider))
            })
        };
        // A release is sent to what the pointer was over the frame before.
        for (from_previous, map) in [(false, &mut **hover_map), (true, &mut **previous)] {
            let Some(hits) = map.get_mut(&pointer) else {
                continue;
            };
            hits.retain(|&hit, data| {
                let keep = !on_held(hit);
                if !keep {
                    aside.0.push((pointer, from_previous, hit, data.clone()));
                }
                keep
            });
        }
    }
}

// Everything else still needs to know where the pointer is: a popup closes on a lift outside it.
fn put_hits_back(
    mut aside: ResMut<SetAside>,
    hover_map: Option<ResMut<HoverMap>>,
    previous: Option<ResMut<PreviousHoverMap>>,
) {
    if aside.0.is_empty() {
        return;
    }
    let (Some(mut hover_map), Some(mut previous)) = (hover_map, previous) else {
        return;
    };
    for (pointer, from_previous, hit, data) in aside.0.drain(..) {
        let map = if from_previous {
            &mut **previous
        } else {
            &mut **hover_map
        };
        map.entry(pointer).or_default().insert(hit, data);
    }
}

// In `Last`, so a fling caught in the frame of the lift still finds it.
fn forget_presses(
    mut inputs: MessageReader<PointerInput>,
    sliders: Query<(Entity, &BeforePress)>,
    mut commands: Commands,
) {
    for input in inputs.read() {
        if !matches!(
            input.action,
            PointerAction::Release(PointerButton::Primary) | PointerAction::Cancel
        ) {
            continue;
        }
        for (entity, before) in &sliders {
            if before.pointer == input.pointer_id {
                commands.entity(entity).try_remove::<BeforePress>();
            }
        }
    }
}

fn drop_taken_drag(
    taken: On<DragTaken>,
    mut sliders: Query<(
        &mut SliderDragState,
        &SliderValue,
        Option<&BeforePress>,
        Has<Pressed>,
        Has<InteractionDisabled>,
    )>,
    captures: Option<ResMut<PointerCaptureMap>>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    let entity = taken.entity;
    let Ok((mut drag, value, before, pressed, disabled)) = sliders.get_mut(entity) else {
        return;
    };
    // Or the release reaches the slider only, and the area in front does not fling.
    if let Some(mut captures) = captures
        && captures
            .get(&taken.pointer)
            .is_some_and(|(held, _)| held == entity)
    {
        captures.release(taken.pointer);
    }
    let Some(before) = before.filter(|before| before.pointer == taken.pointer) else {
        return;
    };
    let dragging = drag.dragging;
    if dragging {
        drag.dragging = false;
    }
    end_press(&mut commands, taken.pointer, taken.node, entity, |child| {
        parents.get(child).ok().map(ChildOf::parent)
    });
    let moved = value.0.to_bits() != before.value.to_bits();
    if !disabled && (pressed || dragging || moved) {
        commands.trigger(ValueChange {
            source: entity,
            value: before.value,
            is_final: true,
        });
    }
}

fn a_touch_was_canceled(touches: Option<Res<Touches>>) -> bool {
    touches.is_some_and(|touches| touches.iter_just_canceled().next().is_some())
}

/// Bevy's headless slider ends a press on a release only: a canceled touch must let go of the
/// sliders it holds, and of those with no known holder.
fn end_canceled_presses(
    touches: Res<Touches>,
    mut sliders: Query<
        (
            Entity,
            &mut SliderDragState,
            Has<Pressed>,
            Option<&BeforePress>,
        ),
        With<HeadlessSlider>,
    >,
    mut commands: Commands,
) {
    for (slider, mut drag, pressed, before) in &mut sliders {
        if let Some(before) = before {
            let canceled = touches
                .iter_just_canceled()
                .any(|touch| before.pointer == PointerId::Touch(touch.id()));
            if !canceled {
                continue;
            }
            commands.entity(slider).try_remove::<BeforePress>();
        }
        if drag.dragging {
            drag.dragging = false;
        }
        if pressed {
            commands.entity(slider).remove::<Pressed>();
        }
    }
}

fn keep_navigation_keys(
    mut input: On<FocusedInput<KeyboardInput>>,
    sliders: Query<(), With<Slider>>,
    focus: Res<InputFocus>,
) {
    // `focused_entity` follows the event up the tree, so the focus itself is read.
    let slider = input.event_target();
    if focus.get() != Some(slider) || !sliders.contains(slider) {
        return;
    }
    if matches!(
        input.event().input.key_code,
        KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::Home | KeyCode::End
    ) {
        input.propagate(false);
    }
}

fn sync_accessibility(
    mut sliders: Query<
        (&Slider, &SliderValue, &mut AccessibilityNode),
        Or<(Changed<Slider>, Changed<SliderValue>)>,
    >,
) {
    for (slider, value, mut node) in &mut sliders {
        sync_role(&mut node, Role::Slider);
        match &slider.name {
            Some(name) => sync_label(&mut node, name),
            None => clear_label(&mut node),
        }
        match slider.format {
            Some(format) => sync_value(&mut node, &format(value.0)),
            None => clear_value(&mut node),
        }
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests may abort loudly")]
mod tests {
    use super::*;

    const NAN: f32 = f32::NAN;
    const INF: f32 = f32::INFINITY;

    fn slider(value: f32, min: f32, max: f32) -> Slider {
        Slider::new(value, min, max).unwrap()
    }

    fn stepped(value: f32, min: f32, max: f32, step: f32) -> Slider {
        slider(value, min, max).with_step(step).unwrap()
    }

    #[test]
    fn a_continuous_slider_only_clamps() {
        let slider = slider(0.0, 0.0, 1.0);
        assert!((slider.snap(0.123_4) - 0.123_4).abs() < f32::EPSILON);
        assert!((slider.snap(-1.0) - 0.0).abs() < f32::EPSILON);
        assert!((slider.snap(2.0) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_stepped_slider_rounds_to_the_nearest_step_from_its_minimum() {
        let slider = stepped(1.0, 1.0, 11.0, 2.0);
        assert!((slider.snap(4.2) - 5.0).abs() < f32::EPSILON);
        assert!((slider.snap(3.9) - 3.0).abs() < f32::EPSILON);
        assert!((slider.snap(100.0) - 11.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_decimal_step_gives_round_values() {
        let slider = stepped(0.0, 0.0, 1.0, 0.1);
        assert!((slider.snap(0.299_999) - 0.3).abs() < f32::EPSILON);
    }

    #[test]
    fn a_fractional_step_snaps_from_a_fractional_minimum() {
        let slider = stepped(0.5, 0.5, 2.0, 0.25);
        assert!((slider.snap(0.8) - 0.75).abs() < f32::EPSILON);
        assert!((slider.snap(1.9) - 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn reversed_bounds_are_rejected_not_swapped() {
        assert_eq!(
            Slider::new(0.5, 1.0, 0.0).err(),
            Some(SliderError::ReversedBounds)
        );
    }

    #[test]
    fn non_finite_numbers_are_rejected_in_every_argument() {
        for bad in [NAN, INF, -INF] {
            assert_eq!(
                Slider::new(bad, 0.0, 1.0).err(),
                Some(SliderError::NonFiniteValue)
            );
            assert_eq!(
                Slider::new(0.5, bad, 1.0).err(),
                Some(SliderError::NonFiniteBound)
            );
            assert_eq!(
                Slider::new(0.5, 0.0, bad).err(),
                Some(SliderError::NonFiniteBound)
            );
        }
    }

    #[test]
    fn invalid_steps_are_rejected() {
        for bad in [0.0, -1.0, -0.0, NAN, INF, -INF] {
            assert_eq!(
                slider(0.0, 0.0, 1.0).with_step(bad).err(),
                Some(SliderError::InvalidStep),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_finite_initial_value_is_clamped_into_the_range() {
        assert!((slider(5.0, 0.0, 1.0).value() - 1.0).abs() < f32::EPSILON);
        assert!((slider(-5.0, 0.0, 1.0).value() - 0.0).abs() < f32::EPSILON);
        assert!((slider(f32::MAX, 0.0, 1.0).value() - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn getters_return_what_was_configured() {
        let stepped_slider = stepped(2.0, 1.0, 3.0, 0.5);
        assert!((stepped_slider.value() - 2.0).abs() < f32::EPSILON);
        assert!((stepped_slider.min() - 1.0).abs() < f32::EPSILON);
        assert!((stepped_slider.max() - 3.0).abs() < f32::EPSILON);
        assert_eq!(stepped_slider.step(), Some(0.5));
        assert_eq!(slider(2.0, 1.0, 3.0).step(), None);
    }

    #[test]
    fn equal_bounds_are_valid_and_hold_the_bound() {
        for slider in [slider(7.0, 3.0, 3.0), stepped(7.0, 3.0, 3.0, 1.0)] {
            assert!((slider.value() - 3.0).abs() < f32::EPSILON);
            assert!((slider.snap(100.0) - 3.0).abs() < f32::EPSILON);
            assert!((slider.snap(-100.0) - 3.0).abs() < f32::EPSILON);
            assert!(slider.key_step().is_finite() && slider.key_step() > 0.0);
        }
    }

    #[test]
    fn extreme_finite_bounds_are_valid_when_their_span_fits() {
        let half = f32::MAX / 2.0;
        let wide = slider(0.0, -half, half);
        assert!(wide.key_step().is_finite());
        assert!((wide.snap(f32::MAX) - half).abs() <= f32::EPSILON * half);
        let whole = slider(0.0, f32::MAX, f32::MAX);
        assert!((whole.snap(0.0) - f32::MAX).abs() < f32::EPSILON);
    }

    #[test]
    fn a_range_whose_span_overflows_is_rejected() {
        assert_eq!(
            Slider::new(0.0, f32::MIN, f32::MAX).err(),
            Some(SliderError::RangeTooWide)
        );
    }

    #[test]
    fn a_step_larger_than_the_range_only_allows_the_minimum() {
        let slider = stepped(0.5, 0.0, 1.0, 10.0);
        assert!((slider.snap(0.9) - 0.0).abs() < f32::EPSILON);
        assert!(slider.key_step().is_finite());
    }

    #[test]
    fn a_tiny_step_over_a_huge_range_snaps_to_a_finite_value() {
        let half = f32::MAX / 2.0;
        let slider = stepped(0.0, -half, half, f32::from_bits(1));
        for value in [-half, 0.0, 1.0, half] {
            assert!(slider.snap(value).is_finite());
        }
    }

    #[test]
    fn snapping_a_non_finite_value_gives_the_minimum() {
        let slider = stepped(0.0, 1.0, 5.0, 1.0);
        for bad in [NAN, INF, -INF] {
            assert!((slider.snap(bad) - 1.0).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn the_keys_move_a_stepped_slider_by_its_step() {
        assert!((stepped(0.0, 0.0, 10.0, 2.5).key_step() - 2.5).abs() < f32::EPSILON);
    }

    #[test]
    fn the_keys_move_a_continuous_slider_by_a_hundredth_of_its_range() {
        assert!((slider(0.0, 0.0, 1.0).key_step() - 0.01).abs() < 1e-6);
        assert!((slider(0.0, -50.0, 150.0).key_step() - 2.0).abs() < 1e-5);
    }

    #[test]
    fn the_keys_of_a_zero_width_continuous_slider_step_by_epsilon() {
        assert!((slider(3.0, 3.0, 3.0).key_step() - f32::EPSILON).abs() < f32::EPSILON);
    }

    #[test]
    fn the_keys_of_a_step_larger_than_the_range_use_the_step() {
        assert!((stepped(0.0, 0.0, 1.0, 10.0).key_step() - 10.0).abs() < f32::EPSILON);
        assert!((stepped(0.0, 0.0, 1.0, f32::MAX).key_step() - f32::MAX).abs() < f32::EPSILON);
    }

    #[test]
    fn snapping_nan_gives_the_minimum_with_or_without_a_step() {
        assert!((slider(0.5, 2.0, 4.0).snap(NAN) - 2.0).abs() < f32::EPSILON);
        assert!((stepped(2.0, 2.0, 4.0, 0.5).snap(NAN) - 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn errors_display_and_are_errors() {
        let error: Box<dyn std::error::Error> = Box::new(SliderError::InvalidStep);
        assert!(error.to_string().contains("step"));
    }
}
