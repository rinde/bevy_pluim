//! `NumericStepper`: a value with a decrease and an increase button.

use accesskit::{Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::asset::HandleTemplate;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::template::{SpecializeFromTemplate, Template, TemplateContext};
use bevy::ecs::world::DeferredWorld;
use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{FocusCause, FocusLost, FocusedInput, InputFocus};
use bevy::picking::cursor::{EntityCursor, OverrideCursor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Activate;
use bevy::window::SystemCursorIcon;
use itertools::Either;

use crate::glyph_images::{GlyphKey, shared};
use crate::icon_button::{IconButton, IconButtonSize};
use crate::scroll_area::OwnsTouchDrag;
use crate::step_range::{RangeError, StepRange};
use crate::text_field::{TextField, TextFieldCommit, TextFieldRefs};
use crate::theme::Theme;
use bevy::picking::pointer::PointerId;

use crate::{HoverLock, MouseEvent, MouseKind};

/// Registers the systems and observers of [`NumericStepper`].
#[derive(Copy, Clone, Debug)]
pub struct NumericStepperPlugin;

impl Plugin for NumericStepperPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_activate)
            .add_observer(on_key_input)
            .add_observer(on_mouse)
            .add_observer(on_editor_commit)
            .add_observer(on_editor_focus_lost)
            .add_observer(on_value_source_insert)
            .add_observer(on_disabled)
            .add_observer(on_enabled)
            .add_systems(Last, (finish_editors, end_scrub))
            .add_systems(
                Update,
                (
                    focus_new_editors,
                    on_change,
                    (|| None::<Entity>)
                        .pipe(theme_numeric_stepper)
                        .run_if(resource_changed::<Theme>),
                ),
            );
    }
}

/// How a [`NumericStepper`] shows its [`Value`].
pub type ValueFormat = fn(&Value) -> String;

/// The default width of the value label, in logical pixels.
pub use crate::slider::DEFAULT_LABEL_MIN_WIDTH_PX;

/// A [`Value`] with a decrease and an increase button.
///
/// The value is on the same entity or, through [`ValueRef`], on another one. With both, the
/// stepper's own [`Value`] wins and the [`ValueRef`] is removed. A [`ValueChange`] fires
/// on it when the user steps it, not when the app sets it. Insert [`InteractionDisabled`] on the
/// stepper to disable it. The buttons are [`InteractionDisabled`] then and at a bound; the stepper
/// owns that component on them.
///
/// The component is immutable; insert a new value to change it. A `&mut` query does not compile:
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::numeric_stepper::NumericStepper;
///
/// fn edit(mut widgets: Query<&mut NumericStepper>) {
///     for mut widget in &mut widgets {
///         let _ = &mut *widget;
///     }
/// }
/// ```
#[derive(Component, Clone, Debug, Reflect)]
#[reflect(Component, from_reflect = false)]
#[component(immutable, on_insert = Self::on_insert)]
#[require(Node::default(), Scrub, OwnsTouchDrag)]
pub struct NumericStepper {
    /// Turns the value into the text between the buttons.
    #[reflect(ignore)]
    pub format: ValueFormat,
    /// The icon of the decrease button, white on transparent.
    pub decrease_icon: Handle<Image>,
    /// The icon of the increase button.
    pub increase_icon: Handle<Image>,
    /// The accessible name of the decrease button, also its `Name`.
    pub decrease_name: String,
    /// The accessible name of the increase button, also its `Name`.
    pub increase_name: String,
    /// The minimum width of the value label, in logical pixels.
    pub label_min_width: f32,
    /// The accessible name of the stepper itself; a stepper without one has no label.
    pub name: Option<String>,
}

fn default_format(value: &Value) -> String {
    value.to_string()
}

impl Default for NumericStepper {
    fn default() -> Self {
        Self {
            format: default_format,
            decrease_icon: Handle::default(),
            increase_icon: Handle::default(),
            decrease_name: "Decrease".into(),
            increase_name: "Increase".into(),
            label_min_width: DEFAULT_LABEL_MIN_WIDTH_PX,
            name: None,
        }
    }
}

/// What `bsn!` patches when a scene writes `NumericStepper { .. }`.
pub struct NumericStepperTemplate {
    /// See [`NumericStepper::format`].
    pub format: ValueFormat,
    /// See [`NumericStepper::decrease_icon`].
    pub decrease_icon: HandleTemplate<Image>,
    /// See [`NumericStepper::increase_icon`].
    pub increase_icon: HandleTemplate<Image>,
    /// See [`NumericStepper::decrease_name`].
    pub decrease_name: String,
    /// See [`NumericStepper::increase_name`].
    pub increase_name: String,
    /// See [`NumericStepper::label_min_width`].
    pub label_min_width: f32,
    /// See [`NumericStepper::name`].
    pub name: Option<String>,
}

impl core::fmt::Debug for NumericStepperTemplate {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("NumericStepperTemplate")
            .finish_non_exhaustive()
    }
}

impl Default for NumericStepperTemplate {
    fn default() -> Self {
        let stepper = NumericStepper::default();
        Self {
            format: stepper.format,
            decrease_icon: HandleTemplate::Handle(stepper.decrease_icon),
            increase_icon: HandleTemplate::Handle(stepper.increase_icon),
            decrease_name: stepper.decrease_name,
            increase_name: stepper.increase_name,
            label_min_width: stepper.label_min_width,
            name: stepper.name,
        }
    }
}

impl Template for NumericStepperTemplate {
    type Output = NumericStepper;

    fn build_template(&self, context: &mut TemplateContext) -> Result<NumericStepper> {
        Ok(NumericStepper {
            format: self.format,
            decrease_icon: self.decrease_icon.build_template(context)?,
            increase_icon: self.increase_icon.build_template(context)?,
            decrease_name: self.decrease_name.clone(),
            increase_name: self.increase_name.clone(),
            label_min_width: self.label_min_width,
            name: self.name.clone(),
        })
    }

    fn clone_template(&self) -> Self {
        Self {
            format: self.format,
            decrease_icon: self.decrease_icon.clone_template(),
            increase_icon: self.increase_icon.clone_template(),
            decrease_name: self.decrease_name.clone(),
            increase_name: self.increase_name.clone(),
            label_min_width: self.label_min_width,
            name: self.name.clone(),
        }
    }
}

// Keeps the blanket `FromTemplate` for `Default + Clone` types from conflicting with the impl below.
#[expect(
    unused_lifetimes,
    reason = "the higher-ranked bound is what keeps this impl from applying generally"
)]
impl Unpin for NumericStepper where for<'a> [()]: SpecializeFromTemplate {}

impl FromTemplate for NumericStepper {
    type Template = NumericStepperTemplate;
}

fn glyph(plus: bool) -> Image {
    const SIZE: u32 = 16;
    let mut data = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let horizontal = (7..9).contains(&y) && (2..14).contains(&x);
            let vertical = plus && (7..9).contains(&x) && (2..14).contains(&y);
            if horizontal || vertical {
                let at = ((y * SIZE + x) * 4) as usize;
                if let Some(pixel) = data.get_mut(at..at + 4) {
                    pixel.copy_from_slice(&[255; 4]);
                }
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

impl NumericStepper {
    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let entity = context.entity;
        // Look for old parts in a command: a hook runs before an earlier batched insert has built.
        world
            .commands()
            .queue(move |world: &mut World| Self::rebuild(world.into(), entity));
    }

    fn rebuild(mut world: DeferredWorld, entity: Entity) {
        let Some(stepper) = world.get::<Self>(entity).cloned() else {
            return;
        };
        let own = world.entity(entity);
        let has_own = own.contains::<Value>();
        let value_ref = own.get::<ValueRef>().copied();
        let source = ValueRef(value_entity(entity, has_own, value_ref.as_ref()));
        let Some(value) = world.get::<Value>(source.0).copied() else {
            if value_ref.is_some() {
                error!(
                    "NumericStepper {} points to {} through ValueRef, which has no Value",
                    entity, source.0
                );
            } else {
                error!(
                    "NumericStepper {} has neither a Value nor a ValueRef; insert one with the stepper",
                    entity
                );
            }
            return;
        };
        if !has_own {
            world.commands().entity(entity).insert(source);
        }

        let mut decrease_icon = stepper.decrease_icon.clone();
        let mut increase_icon = stepper.increase_icon.clone();
        if decrease_icon == Handle::default() {
            decrease_icon = shared(&mut world, GlyphKey::Minus, || glyph(false));
        }
        if increase_icon == Handle::default() {
            increase_icon = shared(&mut world, GlyphKey::Plus, || glyph(true));
        }
        let stepper_entity = entity;
        let access_node = spin_button(&stepper, &value);
        world.commands().entity(entity).insert((
            AccessibilityNode::from(access_node),
            EntityCursor::System(SystemCursorIcon::ColResize),
        ));

        let old_parts: Vec<Entity> =
            world
                .entity(entity)
                .get::<Children>()
                .map_or_default(|children| {
                    children
                        .iter()
                        .filter(|child| {
                            let child = world.entity(*child);
                            child
                                .get::<StepperPart>()
                                .is_some_and(|part| part.0 == entity)
                                || child
                                    .get::<ScrubEditor>()
                                    .is_some_and(|editor| editor.stepper == entity)
                        })
                        .collect()
                });
        for part in old_parts {
            world.commands().entity(part).despawn();
        }
        world
            .commands()
            .entity(entity)
            .with_children(move |spawner| {
                spawner
                    .spawn((
                        Name::new("ScrubTrack"),
                        StepperPart(stepper_entity),
                        Pickable::IGNORE,
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(BUTTON_WIDTH_PX),
                            right: Val::Px(BUTTON_WIDTH_PX),
                            top: Val::Px(0.0),
                            bottom: Val::Px(0.0),
                            ..default()
                        },
                    ))
                    .with_child((
                        Name::new("ScrubFill"),
                        ScrubFill(stepper_entity),
                        Pickable::IGNORE,
                        Node {
                            height: Val::Percent(100.0),
                            width: Val::Percent(fraction_percent(&value)),
                            ..default()
                        },
                        source,
                    ));
                let mut decrease = spawner.spawn((
                    IconButton::new(
                        decrease_icon,
                        stepper.decrease_name.clone(),
                        IconButtonSize::Small,
                    ),
                    Name::new(stepper.decrease_name.clone()),
                    StepperPart(stepper_entity),
                    Decrease,
                    EntityCursor::default(),
                    source,
                ));
                if !value.can_decrement() {
                    decrease.insert(InteractionDisabled);
                }
                spawner.spawn((
                    Name::new("Value"),
                    StepperPart(stepper_entity),
                    Text((stepper.format)(&value)),
                    EntityCursor::System(SystemCursorIcon::Text),
                    Pickable::default(),
                    Node {
                        min_width: Val::Px(stepper.label_min_width),
                        flex_grow: 1.0,
                        justify_content: JustifyContent::Center,
                        align_self: AlignSelf::Center,
                        ..default()
                    },
                    TextLayout::default().with_justify(Justify::Center),
                    NumericStepperLabel(stepper_entity),
                    source,
                ));
                let mut increase = spawner.spawn((
                    IconButton::new(
                        increase_icon,
                        stepper.increase_name.clone(),
                        IconButtonSize::Small,
                    ),
                    Name::new(stepper.increase_name.clone()),
                    StepperPart(stepper_entity),
                    Increase,
                    EntityCursor::default(),
                    source,
                ));
                if !value.can_increment() {
                    increase.insert(InteractionDisabled);
                }
            });

        world
            .commands()
            .run_system_cached_with(theme_numeric_stepper, Some(entity));
        world
            .commands()
            .run_system_cached_with(apply_disabled, entity);
    }
}

/// The entity whose [`Value`] a stepper changes: itself if it holds one, else its [`ValueRef`]'s.
const fn value_entity(stepper: Entity, has_own: bool, value_ref: Option<&ValueRef>) -> Entity {
    match value_ref {
        Some(value_ref) if !has_own => value_ref.0,
        _ => stepper,
    }
}

fn on_value_source_insert(
    trigger: On<Insert<(NumericStepper, Value, ValueRef)>>,
    steppers: Query<(Has<Value>, Has<ValueRef>), With<NumericStepper>>,
    mut commands: Commands,
) {
    let Ok((has_own, has_ref)) = steppers.get(trigger.entity) else {
        return;
    };
    if has_own && has_ref {
        commands.entity(trigger.entity).queue(drop_value_ref);
    }
    commands.run_system_cached_with(retarget_parts, trigger.entity);
}

fn drop_value_ref(mut entity: EntityWorldMut) {
    // Checked here, so one conflict queued twice is logged once.
    if !(entity.contains::<Value>() && entity.contains::<ValueRef>()) {
        return;
    }
    error!(
        "NumericStepper {} has both a Value and a ValueRef; its own Value wins and the ValueRef is removed",
        entity.id()
    );
    entity.remove::<ValueRef>();
}

/// Points the built parts at the stepper's current value. Does not rebuild them: a button keeps
/// the focus.
fn retarget_parts(
    stepper: In<Entity>,
    mut steppers: Query<(
        &NumericStepper,
        Option<&ValueRef>,
        &mut AccessibilityNode,
        &mut Scrub,
    )>,
    values: Query<&Value>,
    children: Query<&Children>,
    parts: Query<&StepperPart>,
    views: Query<
        Option<&ValueRef>,
        Or<(
            With<Decrease>,
            With<Increase>,
            With<NumericStepperLabel>,
            With<ScrubFill>,
        )>,
    >,
    editors: Query<&ScrubEditor>,
    mut labels: Query<&mut Text, With<NumericStepperLabel>>,
    mut fills: Query<&mut Node, With<ScrubFill>>,
    mut commands: Commands,
) {
    let Ok((config, value_ref, mut node, mut scrub)) = steppers.get_mut(stepper.0) else {
        return;
    };
    let Ok(kids) = children.get(stepper.0) else {
        return;
    };
    let target = value_entity(stepper.0, values.contains(stepper.0), value_ref);
    let stale: Vec<Entity> = kids
        .iter()
        .filter(|kid| parts.get(*kid).is_ok_and(|part| part.0 == stepper.0))
        .flat_map(|part| std::iter::once(part).chain(children.iter_descendants(part)))
        // Despawning a target takes the `ValueRef` off every part.
        .filter(|view| {
            views
                .get(*view)
                .is_ok_and(|shown| shown.is_none_or(|shown| shown.0 != target))
        })
        .collect();
    if stale.is_empty() {
        return;
    }
    for &view in &stale {
        commands.entity(view).insert(ValueRef(target));
    }
    // What was typed or dragged so far belongs to the old value.
    scrub.start = None;
    for &kid in kids {
        if editors.get(kid).is_ok_and(|e| e.stepper == stepper.0) {
            commands.entity(kid).insert(EditorDone);
        }
    }
    let Ok(value) = values.get(target) else {
        error!(
            "NumericStepper {} points to {target} through ValueRef, which has no Value",
            stepper.0
        );
        return;
    };
    for &view in &stale {
        if let Ok(mut text) = labels.get_mut(view) {
            text.set_if_neq(Text((config.format)(value)));
        }
        if let Ok(mut fill) = fills.get_mut(view) {
            fill.width = Val::Percent(fraction_percent(value));
        }
    }
    set_spin_value(&mut node, config.format, value);
    commands.run_system_cached_with(apply_disabled, stepper.0);
}

fn spin_button(stepper: &NumericStepper, value: &Value) -> AccessNode {
    let mut node = AccessNode::new(Role::SpinButton);
    if let Some(name) = &stepper.name {
        node.set_label(name.as_str());
    }
    set_spin_value(&mut node, stepper.format, value);
    node
}

fn set_spin_value(node: &mut AccessNode, format: ValueFormat, value: &Value) {
    let (now, min, max, step) = value.numbers();
    node.set_numeric_value(now);
    node.set_min_numeric_value(min);
    node.set_max_numeric_value(max);
    node.set_numeric_value_step(step);
    node.set_value(format(value));
}

/// Points a [`NumericStepper`] to the entity holding its [`Value`].
#[derive(Component, Clone, Copy, Debug, Reflect)]
#[component(immutable)]
#[relationship(relationship_target = ValueReferrers)]
#[reflect(Component)]
pub struct ValueRef(pub Entity);

/// The entities that refer to a [`Value`] through a [`ValueRef`].
#[derive(Component, Debug, Default, Reflect)]
#[relationship_target(relationship = ValueRef)]
#[reflect(Component)]
pub struct ValueReferrers(Vec<Entity>);

/// Why a [`Value`], [`UIntValue`] or [`FloatValue`] could not be built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueError {
    /// The minimum is above the maximum.
    MinAboveMax,
    /// An integer step is zero.
    ZeroStep,
    /// A float step is not finite or not greater than zero.
    InvalidStep,
    /// A float initial value, minimum or maximum is NaN or infinite.
    NotFinite,
}

impl std::fmt::Display for ValueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::MinAboveMax => "the minimum is above the maximum",
            Self::ZeroStep => "the step is zero",
            Self::InvalidStep => "the step is not a finite number above zero",
            Self::NotFinite => "the value or a bound is not finite",
        })
    }
}

impl std::error::Error for ValueError {}

impl From<RangeError> for ValueError {
    fn from(error: RangeError) -> Self {
        match error {
            RangeError::NonFiniteBound => Self::NotFinite,
            RangeError::ReversedBounds => Self::MinAboveMax,
            RangeError::InvalidStep => Self::InvalidStep,
        }
    }
}

/// A number with bounds and a step size.
#[derive(Component, Clone, Copy, Debug, Reflect)]
#[reflect(Component)]
pub enum Value {
    /// A floating point value.
    F32(FloatValue),
    /// An unsigned 8-bit value.
    U8(UIntValue<u8>),
    /// An unsigned 16-bit value.
    U16(UIntValue<u16>),
    /// An unsigned 32-bit value.
    U32(UIntValue<u32>),
}

impl Value {
    /// A `u8` value starting at `initial_value` (clamped to the range), between `min` and `max`,
    /// moving by `step`.
    ///
    /// # Errors
    /// [`ValueError::MinAboveMax`] if `min > max`, [`ValueError::ZeroStep`] if `step` is zero.
    pub fn new_u8(initial_value: u8, min: u8, max: u8, step: u8) -> Result<Self, ValueError> {
        UIntValue::new(initial_value, min, max, step).map(Self::U8)
    }

    /// A `u16` value starting at `initial_value` (clamped to the range), between `min` and `max`,
    /// moving by `step`.
    ///
    /// # Errors
    /// [`ValueError::MinAboveMax`] if `min > max`, [`ValueError::ZeroStep`] if `step` is zero.
    pub fn new_u16(initial_value: u16, min: u16, max: u16, step: u16) -> Result<Self, ValueError> {
        UIntValue::new(initial_value, min, max, step).map(Self::U16)
    }

    /// A `u32` value starting at `initial_value` (clamped to the range), between `min` and `max`,
    /// moving by `step`.
    ///
    /// # Errors
    /// [`ValueError::MinAboveMax`] if `min > max`, [`ValueError::ZeroStep`] if `step` is zero.
    pub fn new_u32(initial_value: u32, min: u32, max: u32, step: u32) -> Result<Self, ValueError> {
        UIntValue::new(initial_value, min, max, step).map(Self::U32)
    }

    /// An `f32` value starting at `initial_value` (clamped to the range), between `min` and `max`,
    /// moving by `step`.
    ///
    /// # Errors
    /// [`ValueError::NotFinite`] if the value or a bound is NaN or infinite,
    /// [`ValueError::MinAboveMax`] if `min > max`, [`ValueError::InvalidStep`] if `step` is not
    /// finite and above zero.
    pub fn new_f32(initial_value: f32, min: f32, max: f32, step: f32) -> Result<Self, ValueError> {
        FloatValue::new(initial_value, min, max, step).map(Self::F32)
    }

    /// Adds one step. Returns `false`, leaving the value as it is, if that would pass the
    /// maximum, overflow, or (for a float) not change the value. A float on a step from the
    /// minimum moves to the next one, free of accumulated rounding error.
    pub fn increment(&mut self) -> bool {
        match self {
            Self::F32(float_value) => float_value.increment(),
            Self::U8(uint_value) => uint_value.increment(),
            Self::U16(uint_value) => uint_value.increment(),
            Self::U32(uint_value) => uint_value.increment(),
        }
    }

    /// Subtracts one step. Returns `false`, leaving the value as it is, if that would pass the
    /// minimum, overflow, or (for a float) not change the value.
    pub fn decrement(&mut self) -> bool {
        match self {
            Self::F32(float_value) => float_value.decrement(),
            Self::U8(uint_value) => uint_value.decrement(),
            Self::U16(uint_value) => uint_value.decrement(),
            Self::U32(uint_value) => uint_value.decrement(),
        }
    }

    /// Whether [`Self::increment`] would change the value.
    #[must_use]
    pub fn can_increment(&self) -> bool {
        let mut stepped = *self;
        stepped.increment()
    }

    /// Whether [`Self::decrement`] would change the value.
    #[must_use]
    pub fn can_decrement(&self) -> bool {
        let mut stepped = *self;
        stepped.decrement()
    }

    /// How far the value is between its bounds: 0 at the minimum, 1 at the maximum (0 when the
    /// bounds are equal).
    #[must_use]
    pub fn fraction(&self) -> f64 {
        let (now, min, max, _) = self.numbers();
        if max > min {
            ((now - min) / (max - min)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Moves the value to `fraction` of the way between its bounds, snapped to the step from the
    /// minimum. Returns whether the value changed.
    fn set_fraction(&mut self, fraction: f64) -> bool {
        let (_, min, max, _) = self.numbers();
        self.set_number(fraction.clamp(0.0, 1.0).mul_add(max - min, min), true)
    }

    /// Sets the value to `number`, clamped to the bounds, rounded for an integer and, with
    /// `snap`, moved to the nearest step from the minimum. Returns whether the value changed.
    #[expect(
        clippy::cast_sign_loss,
        reason = "the number is clamped to the bounds, which an unsigned integer keeps at or above 0"
    )]
    fn set_number(&mut self, number: f64, snap: bool) -> bool {
        let (_, min, max, step) = self.numbers();
        if !number.is_finite() {
            return false;
        }
        let mut number = number.clamp(min, max);
        // A float snaps through its `StepRange`.
        if snap && !matches!(self, Self::F32(_)) {
            number = ((number - min) / step)
                .round()
                .mul_add(step, min)
                .clamp(min, max);
        }
        macro_rules! set_uint {
            ($v:expr, $ty:ty) => {{
                let new = (number.round() as $ty).clamp($v.min, $v.max);
                let changed = new != $v.value;
                $v.value = new;
                changed
            }};
        }
        match self {
            Self::F32(v) => {
                let new = if snap {
                    v.range().map_or(v.value, |range| range.snap(number as f32))
                } else {
                    (number as f32).clamp(v.min, v.max)
                };
                let changed = new.total_cmp(&v.value).is_ne();
                v.value = new;
                changed
            }
            Self::U8(v) => set_uint!(v, u8),
            Self::U16(v) => set_uint!(v, u16),
            Self::U32(v) => set_uint!(v, u32),
        }
    }

    /// The value as the number typed into the editor shows it: every digit, no unit.
    fn edit_text(&self) -> String {
        match self {
            Self::F32(v) => v.value.to_string(),
            Self::U8(v) => v.value.to_string(),
            Self::U16(v) => v.value.to_string(),
            Self::U32(v) => v.value.to_string(),
        }
    }

    /// The value, minimum, maximum and step as `f64`s.
    fn numbers(&self) -> (f64, f64, f64, f64) {
        match self {
            Self::F32(v) => (
                f64::from(v.value),
                f64::from(v.min),
                f64::from(v.max),
                f64::from(v.step),
            ),
            Self::U8(v) => (
                f64::from(v.value),
                f64::from(v.min),
                f64::from(v.max),
                f64::from(v.step),
            ),
            Self::U16(v) => (
                f64::from(v.value),
                f64::from(v.min),
                f64::from(v.max),
                f64::from(v.step),
            ),
            Self::U32(v) => (
                f64::from(v.value),
                f64::from(v.min),
                f64::from(v.max),
                f64::from(v.step),
            ),
        }
    }

    /// The value as an `f32`, if it is one.
    #[must_use]
    pub const fn as_f32(&self) -> Option<f32> {
        match self {
            Self::F32(float_value) => Some(float_value.value),
            _ => None,
        }
    }

    /// The value as an `u8`, if it is one.
    #[must_use]
    pub const fn as_u8(&self) -> Option<u8> {
        match self {
            Self::U8(uint_value) => Some(uint_value.value),
            _ => None,
        }
    }

    /// The value as an `u16`, if it is one.
    #[must_use]
    pub const fn as_u16(&self) -> Option<u16> {
        match self {
            Self::U16(uint_value) => Some(uint_value.value),
            _ => None,
        }
    }

    /// The value as an `u32`, if it is one.
    #[must_use]
    pub const fn as_u32(&self) -> Option<u32> {
        match self {
            Self::U32(uint_value) => Some(uint_value.value),
            _ => None,
        }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::F32(float_value) => write!(f, "{:.1}", float_value.value),
            Self::U8(uint_value) => write!(f, "{}", uint_value.value),
            Self::U16(uint_value) => write!(f, "{}", uint_value.value),
            Self::U32(uint_value) => write!(f, "{}", uint_value.value),
        }
    }
}

#[derive(Component, Clone, Copy, Debug)]
struct Increase;

#[derive(Component)]
struct StepperPart(Entity);
#[derive(Component, Clone, Copy, Debug)]
struct Decrease;
#[derive(Component, Clone, Copy, Debug)]
struct ScrubFill(Entity);
#[derive(Component, Clone, Copy, Debug, Default)]
struct Scrub {
    start: Option<f64>,
    dragged: bool,
    pointer: Option<PointerId>,
}
#[derive(Component, Clone, Copy, Debug)]
struct ScrubEditor {
    stepper: Entity,
    restore_focus: Option<Entity>,
}
#[derive(Component, Clone, Copy, Debug)]
struct EditorDone;
#[derive(Component, Clone, Copy, Debug)]
struct NumericStepperLabel(Entity);

const FILL_ALPHA: f32 = 0.25;
const SCRUB_CURSOR: EntityCursor = EntityCursor::System(SystemCursorIcon::ColResize);
const BUTTON_WIDTH_PX: f32 = 30.0;

type DisabledSteppers<'w, 's> =
    Query<'w, 's, (), (With<NumericStepper>, With<InteractionDisabled>)>;

fn on_disabled(
    trigger: On<Add<InteractionDisabled>>,
    steppers: Query<(), With<NumericStepper>>,
    mut commands: Commands,
) {
    if steppers.contains(trigger.entity) {
        commands.run_system_cached_with(apply_disabled, trigger.entity);
        commands.run_system_cached_with(theme_numeric_stepper, Some(trigger.entity));
    }
}

/// Runs before the component is gone, so the queued system is what sees it removed.
fn on_enabled(
    trigger: On<Remove<InteractionDisabled>>,
    steppers: Query<(), With<NumericStepper>>,
    mut commands: Commands,
) {
    if steppers.contains(trigger.entity) {
        commands.run_system_cached_with(apply_disabled, trigger.entity);
        commands.run_system_cached_with(theme_numeric_stepper, Some(trigger.entity));
    }
}

/// Brings everything that depends on [`InteractionDisabled`] on the stepper up to date.
fn apply_disabled(
    stepper: In<Entity>,
    mut steppers: Query<
        (
            Has<InteractionDisabled>,
            &Children,
            Option<&ValueRef>,
            &mut AccessibilityNode,
            &mut Scrub,
        ),
        With<NumericStepper>,
    >,
    values: Query<&Value>,
    parts: Query<(Has<Decrease>, Has<Increase>, Has<InteractionDisabled>), With<StepperPart>>,
    labels: Query<(), With<NumericStepperLabel>>,
    editors: Query<&ScrubEditor>,
    mut cursor_override: Option<ResMut<OverrideCursor>>,
    mut hover_lock: Option<ResMut<HoverLock>>,
    mut commands: Commands,
) {
    let Ok((disabled, children, value_ref, mut node, mut scrub)) = steppers.get_mut(stepper.0)
    else {
        return;
    };
    let value_entity = value_entity(stepper.0, values.contains(stepper.0), value_ref);
    let Ok(value) = values.get(value_entity) else {
        return;
    };
    if node.is_disabled() != disabled {
        if disabled {
            node.set_disabled();
        } else {
            node.clear_disabled();
        }
    }
    let (track_cursor, text_cursor) = if disabled {
        (EntityCursor::default(), EntityCursor::default())
    } else {
        (SCRUB_CURSOR, EntityCursor::System(SystemCursorIcon::Text))
    };
    commands.entity(stepper.0).insert(track_cursor);
    for &child in children {
        if labels.contains(child) {
            commands.entity(child).insert(text_cursor.clone());
        }
        if let Ok((decrease, increase, is_disabled)) = parts.get(child)
            && (decrease || increase)
        {
            let can_step = if decrease {
                value.can_decrement()
            } else {
                value.can_increment()
            };
            set_disabled(&mut commands, child, is_disabled, disabled || !can_step);
        }
        if disabled && editors.contains(child) {
            commands.entity(child).insert(EditorDone);
        }
    }
    if !disabled {
        return;
    }
    // `dragged` stays, so a release over a button does not step.
    scrub.start = None;
    if scrub.dragged {
        if let Some(cursor) = cursor_override.as_deref_mut()
            && cursor.0 == Some(SCRUB_CURSOR)
        {
            cursor.0 = None;
        }
        if let Some(lock) = hover_lock.as_deref_mut() {
            lock.0 = false;
        }
    }
}

fn theme_numeric_stepper(
    numeric_stepper_ref: In<Option<Entity>>,
    mut numeric_steppers: Query<(&mut Node, &mut BorderColor), With<NumericStepper>>,
    mut value_texts: Query<(&NumericStepperLabel, &mut TextColor, &mut TextFont)>,
    mut fills: Query<(&ScrubFill, &mut BackgroundColor)>,
    disabled: DisabledSteppers,
    theme: Res<Theme>,
) {
    for (fill, mut background) in &mut fills {
        if numeric_stepper_ref.is_some_and(|stepper| stepper != fill.0) {
            continue;
        }
        let color = if disabled.contains(fill.0) {
            theme.colors().text_disabled
        } else {
            theme.colors().slider_fill
        };
        background.0 = color.with_alpha(FILL_ALPHA);
    }

    for (label, mut text_color, mut text_font) in &mut value_texts {
        if numeric_stepper_ref.is_some_and(|stepper| stepper != label.0) {
            continue;
        }
        let color = if disabled.contains(label.0) {
            theme.colors().text_disabled
        } else {
            theme.colors().text_primary
        };
        text_color.set_if_neq(TextColor(color));
        text_font.set_if_neq(TextFont {
            font: theme.body_font.clone().into(),
            font_size: Theme::font_size(theme.font_size_secondary),
            ..default()
        });
    }

    let it = if let Some(numeric_stepper_ref) = numeric_stepper_ref.as_ref() {
        Either::Left(numeric_steppers.get_mut(*numeric_stepper_ref).into_iter())
    } else {
        Either::Right(numeric_steppers.iter_mut())
    };

    for (mut node, mut border_color) in it {
        let mut wanted = node.clone();
        wanted.column_gap = Val::Px(10.0);
        wanted.border = UiRect::all(theme.border_thickness);
        wanted.border_radius = BorderRadius::all(theme.control_radius);
        node.set_if_neq(wanted);
        border_color.set_all(theme.colors().border);
    }
}
fn on_activate(
    trigger: On<Activate>,
    decrease: Query<&ValueRef, With<Decrease>>,
    increase: Query<&ValueRef, With<Increase>>,
    mut values: Query<&mut Value>,
    parents: Query<&ChildOf>,
    scrubs: Query<&Scrub>,
    disabled: DisabledSteppers,
    mut commands: Commands,
) {
    let button = trigger.event().event_target();
    if let Ok(parent) = parents.get(button)
        && (disabled.contains(parent.parent())
            || scrubs.get(parent.parent()).is_ok_and(|scrub| scrub.dragged))
    {
        return;
    }
    if let Ok(vr) = decrease.get(button) {
        let Ok(mut value) = values.get_mut(vr.0) else {
            return;
        };
        if value.can_decrement() {
            value.decrement();
            commands.trigger(ValueChange {
                entity: vr.0,
                value: *value,
            });
        }
    } else if let Ok(vr) = increase.get(button) {
        let Ok(mut value) = values.get_mut(vr.0) else {
            return;
        };
        if value.can_increment() {
            value.increment();
            commands.trigger(ValueChange {
                entity: vr.0,
                value: *value,
            });
        }
    }
}

/// Stops the arrow keys while a button of the stepper has the focus, so directional navigation
/// never sees them.
fn on_key_input(
    mut trigger: On<FocusedInput<KeyboardInput>>,
    steppers: Query<(), With<NumericStepper>>,
    editors: Query<&ScrubEditor>,
    value_refs: Query<&ValueRef>,
    mut values: Query<&mut Value>,
    labels: Query<(Entity, &NumericStepperLabel)>,
    children: Query<&Children>,
    mut nodes: Query<&mut Node>,
    disabled: DisabledSteppers,
    focus: Res<InputFocus>,
    mut commands: Commands,
) {
    let stepper = trigger.event_target();
    if !steppers.contains(stepper) {
        return;
    }
    // The arrow keys of the number being typed belong to its text field.
    if editors.iter().any(|editor| editor.stepper == stepper) {
        return;
    }
    let input = &trigger.event().input;
    // F2 opens the editor; Enter stays the focused button's own.
    if input.key_code == KeyCode::F2 {
        let opens = input.state == ButtonState::Pressed && !input.repeat;
        trigger.propagate(false);
        if opens && !disabled.contains(stepper) {
            let value_entity = value_entity(
                stepper,
                values.contains(stepper),
                value_refs.get(stepper).ok(),
            );
            if let Some((label, _)) = labels.iter().find(|(_, label)| label.0 == stepper) {
                open_editor(
                    stepper,
                    label,
                    focus.get(),
                    value_entity,
                    &children,
                    &values,
                    &mut nodes,
                    &mut commands,
                );
            }
        }
        return;
    }
    let up = match input.key_code {
        KeyCode::ArrowUp | KeyCode::ArrowRight => true,
        KeyCode::ArrowDown | KeyCode::ArrowLeft => false,
        _ => return,
    };
    let pressed = input.state == ButtonState::Pressed;
    trigger.propagate(false);
    if !pressed || disabled.contains(stepper) {
        return;
    }
    let value_entity = value_entity(
        stepper,
        values.contains(stepper),
        value_refs.get(stepper).ok(),
    );
    let Ok(mut value) = values.get_mut(value_entity) else {
        return;
    };
    if up && value.can_increment() {
        value.increment();
    } else if !up && value.can_decrement() {
        value.decrement();
    } else {
        return;
    }
    commands.trigger(ValueChange {
        entity: value_entity,
        value: *value,
    });
}

fn stepper_of(
    entity: Entity,
    parents: &Query<&ChildOf>,
    steppers: &Query<(), With<NumericStepper>>,
) -> Option<Entity> {
    let mut at = entity;
    for _ in 0..8 {
        if steppers.contains(at) {
            return Some(at);
        }
        at = parents.get(at).ok()?.parent();
    }
    None
}

fn on_mouse(
    trigger: On<MouseEvent>,
    parents: Query<&ChildOf>,
    steppers: Query<(), With<NumericStepper>>,
    disabled: DisabledSteppers,
    computed: Query<(&ComputedNode, Option<&ValueRef>)>,
    mut scrubs: Query<&mut Scrub>,
    labels: Query<&NumericStepperLabel>,
    editors: Query<&ScrubEditor>,
    children: Query<&Children>,
    mut values: Query<&mut Value>,
    mut nodes: Query<&mut Node>,
    mut commands: Commands,
    mut cursor_override: Option<ResMut<OverrideCursor>>,
    mut hover_lock: Option<ResMut<HoverLock>>,
) {
    let event = *trigger.event();
    let (MouseKind::Pressed(PointerButton::Primary)
    | MouseKind::Click(PointerButton::Primary)
    | MouseKind::Drag {
        button: PointerButton::Primary,
        ..
    }) = event.kind
    else {
        return;
    };
    let Some(stepper) = stepper_of(event.entity, &parents, &steppers) else {
        return;
    };
    if disabled.contains(stepper) || editors.iter().any(|editor| editor.stepper == stepper) {
        return;
    }
    let Ok((computed_node, value_ref)) = computed.get(stepper) else {
        return;
    };
    let value_entity = value_entity(stepper, values.contains(stepper), value_ref);
    let Ok(mut scrub) = scrubs.get_mut(stepper) else {
        return;
    };
    match event.kind {
        MouseKind::Pressed(_) => {
            if scrub.start.is_some() && scrub.pointer != Some(event.pointer) {
                return;
            }
            scrub.dragged = false;
            scrub.pointer = Some(event.pointer);
            scrub.start = values.get(value_entity).ok().map(Value::fraction);
        }
        MouseKind::Drag { distance, .. } => {
            let Some(start) = scrub.start else {
                return;
            };
            if scrub.pointer != Some(event.pointer) {
                return;
            }
            if !scrub.dragged && distance.x.abs() < crate::DRAG_THRESHOLD {
                return;
            }
            if !scrub.dragged {
                // The drag owns the cursor; the other controls ignore the pointer.
                if let Some(cursor) = cursor_override.as_deref_mut() {
                    cursor.0 = Some(SCRUB_CURSOR);
                }
                if let Some(lock) = hover_lock.as_deref_mut() {
                    lock.0 = true;
                }
            }
            scrub.dragged = true;
            let width = f64::from(computed_node.size().x * computed_node.inverse_scale_factor());
            if width <= 0.0 {
                return;
            }
            let Ok(mut value) = values.get_mut(value_entity) else {
                return;
            };
            let target = start + f64::from(distance.x) / width;
            // Look first, so a drag that does not move the value does not mark it changed.
            let mut moved = *value;
            if moved.set_fraction(target) {
                *value = moved;
                commands.trigger(ValueChange {
                    entity: value_entity,
                    value: moved,
                });
            }
        }
        _ => {
            if scrub.dragged {
                return;
            }
            let Ok(label) = labels.get(event.entity) else {
                return;
            };
            open_editor(
                label.0,
                event.entity,
                None,
                value_entity,
                &children,
                &values,
                &mut nodes,
                &mut commands,
            );
        }
    }
}

fn open_editor(
    stepper: Entity,
    label: Entity,
    restore_focus: Option<Entity>,
    value_entity: Entity,
    children: &Query<&Children>,
    values: &Query<&mut Value>,
    nodes: &mut Query<&mut Node>,
    commands: &mut Commands,
) {
    let Ok(value) = values.get(value_entity) else {
        return;
    };
    let Some(index) = children
        .get(stepper)
        .ok()
        .and_then(|kids| kids.iter().position(|kid| kid == label))
    else {
        return;
    };
    let Ok(mut label_node) = nodes.get_mut(label) else {
        return;
    };
    let width = match label_node.min_width {
        Val::Px(px) => Val::Px(px),
        _ => Val::Px(DEFAULT_LABEL_MIN_WIDTH_PX),
    };
    label_node.display = Display::None;
    let editor = commands
        .spawn((
            TextField::new("")
                .with_placeholder(value.edit_text())
                .with_name("Value")
                .with_min_width(width)
                .with_max_width(width),
            ScrubEditor {
                stepper,
                restore_focus,
            },
            EntityCursor::System(SystemCursorIcon::Text),
        ))
        .id();
    commands.entity(stepper).insert_children(index, &[editor]);
}

fn on_editor_commit(
    trigger: On<TextFieldCommit>,
    editors: Query<&ScrubEditor>,
    value_refs: Query<&ValueRef>,
    mut values: Query<&mut Value>,
    disabled: DisabledSteppers,
    mut commands: Commands,
) {
    let Ok(editor) = editors.get(trigger.event().entity) else {
        return;
    };
    if disabled.contains(editor.stepper) {
        return;
    }
    let Some(number) = parse_number(&trigger.event().value) else {
        return;
    };
    let value_entity = value_entity(
        editor.stepper,
        values.contains(editor.stepper),
        value_refs.get(editor.stepper).ok(),
    );
    let Ok(mut value) = values.get_mut(value_entity) else {
        return;
    };
    let mut typed = *value;
    if typed.set_number(number, false) {
        *value = typed;
        commands.trigger(ValueChange {
            entity: value_entity,
            value: typed,
        });
    }
}

/// Closed in `Last`, after the commit that comes with the same focus loss.
fn on_editor_focus_lost(
    trigger: On<FocusLost>,
    editors: Query<(Entity, &TextFieldRefs), With<ScrubEditor>>,
    mut commands: Commands,
) {
    for (editor, refs) in &editors {
        if refs.input() == trigger.event_target() {
            commands.entity(editor).insert(EditorDone);
        }
    }
}

fn focus_new_editors(
    new: Query<&TextFieldRefs, (Added<TextFieldRefs>, With<ScrubEditor>)>,
    mut focus: ResMut<InputFocus>,
) {
    for refs in &new {
        focus.set(refs.input(), FocusCause::Navigated);
    }
}

fn finish_editors(
    done: Query<(Entity, &ScrubEditor), With<EditorDone>>,
    mut labels: Query<(&NumericStepperLabel, &mut Node)>,
    buttons: Query<(), (With<bevy::ui_widgets::Button>, Without<InteractionDisabled>)>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    for (editor, scrub_editor) in &done {
        commands.entity(editor).despawn();
        if let Some(back) = scrub_editor.restore_focus
            && focus.get().is_none()
            && buttons.contains(back)
        {
            focus.set(back, FocusCause::Navigated);
        }
        for (label, mut node) in &mut labels {
            if label.0 == scrub_editor.stepper {
                node.display = Display::DEFAULT;
            }
        }
    }
}

/// A stale press must not swallow a later keyboard `Activate`.
fn end_scrub(
    buttons: Res<ButtonInput<MouseButton>>,
    touches: Option<Res<Touches>>,
    mut scrubs: Query<&mut Scrub>,
    mut cursor_override: Option<ResMut<OverrideCursor>>,
    mut hover_lock: Option<ResMut<HoverLock>>,
) {
    if buttons.pressed(MouseButton::Left)
        || touches.is_some_and(|touches| touches.iter().next().is_some())
    {
        return;
    }
    for mut scrub in &mut scrubs {
        if scrub.start.is_some() || scrub.dragged {
            *scrub = Scrub::default();
        }
    }
    if let Some(cursor) = cursor_override.as_deref_mut()
        && cursor.0 == Some(SCRUB_CURSOR)
    {
        cursor.0 = None;
    }
    if let Some(lock) = hover_lock.as_deref_mut()
        && lock.0
    {
        lock.0 = false;
    }
}

/// The leading number of `text`: the longest start of it that is a finite number.
fn parse_number(text: &str) -> Option<f64> {
    let text = text.trim();
    let bytes = text.as_bytes();
    let digits_from = |from: usize| {
        bytes.get(from..).map_or(0, |rest| {
            rest.iter().take_while(|b| b.is_ascii_digit()).count()
        })
    };
    let finite = |end: usize| {
        text.get(..end)
            .and_then(|prefix| prefix.parse::<f64>().ok())
            .filter(|number| number.is_finite())
    };

    let mut at = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let int_digits = digits_from(at);
    at += int_digits;
    let mut frac_digits = 0;
    if bytes.get(at) == Some(&b'.') {
        frac_digits = digits_from(at + 1);
        at += 1 + frac_digits;
    }
    if int_digits + frac_digits == 0 {
        return None;
    }
    let mantissa_end = at;

    let mut exponent = None;
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let sign_at = at + 1;
        let negative = bytes.get(sign_at) == Some(&b'-');
        let digits_at = sign_at + usize::from(matches!(bytes.get(sign_at), Some(b'+' | b'-')));
        let count = digits_from(digits_at);
        if count > 0 {
            exponent = Some((digits_at, count, negative));
        }
    }

    if let Some((digits_at, count, negative)) = exponent {
        let full = digits_at + count;
        if let Some(number) = finite(full) {
            return Some(number);
        }
        if !negative {
            let (mut low, mut high) = (0, count);
            while low + 1 < high {
                let mid = usize::midpoint(low, high);
                if finite(digits_at + mid).is_some() {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            if low > 0 {
                return finite(digits_at + low);
            }
        }
    }
    if let Some(number) = finite(mantissa_end) {
        return Some(number);
    }
    let first_digit = bytes.iter().position(u8::is_ascii_digit)?;
    let (mut low, mut high) = (first_digit + 1, mantissa_end);
    while low + 1 < high {
        let mid = usize::midpoint(low, high);
        if finite(mid).is_some() {
            low = mid;
        } else {
            high = mid;
        }
    }
    finite(low)
}

fn fraction_percent(value: &Value) -> f32 {
    (value.fraction() * 100.0) as f32
}

fn on_change(
    changed_values: Query<(Entity, &Value, Option<&ValueReferrers>), Changed<Value>>,
    mut labels: Query<(&NumericStepperLabel, &mut Text)>,
    steppers: Query<&NumericStepper>,
    mut spin_buttons: Query<(&NumericStepper, &mut AccessibilityNode)>,
    own_value_steppers: Query<(), (With<NumericStepper>, Without<ValueRef>)>,
    decrease: Query<(&StepperPart, Has<InteractionDisabled>), With<Decrease>>,
    increase: Query<(&StepperPart, Has<InteractionDisabled>), With<Increase>>,
    disabled: DisabledSteppers,
    mut fills: Query<&mut Node, (With<ScrubFill>, Without<NumericStepper>)>,
    mut commands: Commands,
) {
    for (value_entity, value, referrers) in &changed_values {
        // A stepper holding its own value has no `ValueRef`.
        if own_value_steppers.contains(value_entity)
            && let Ok((stepper, mut node)) = spin_buttons.get_mut(value_entity)
        {
            set_spin_value(&mut node, stepper.format, value);
        }
        for &view in referrers.map_or(&[][..], |referrers| &referrers.0[..]) {
            if let Ok(mut node) = fills.get_mut(view) {
                let width = Val::Percent(fraction_percent(value));
                if node.width != width {
                    node.width = width;
                }
            }
            if let Ok((label, mut text)) = labels.get_mut(view) {
                let format = steppers
                    .get(label.0)
                    .map_or(default_format as ValueFormat, |s| s.format);
                let shown = format(value);
                if text.0 != shown {
                    text.0 = shown;
                }
            }
            if let Ok((stepper, mut node)) = spin_buttons.get_mut(view) {
                set_spin_value(&mut node, stepper.format, value);
            }
            if let Ok((part, is_disabled)) = decrease.get(view) {
                let should_be = disabled.contains(part.0) || !value.can_decrement();
                set_disabled(&mut commands, view, is_disabled, should_be);
            }
            if let Ok((part, is_disabled)) = increase.get(view) {
                let should_be = disabled.contains(part.0) || !value.can_increment();
                set_disabled(&mut commands, view, is_disabled, should_be);
            }
        }
    }
}

fn set_disabled(commands: &mut Commands, button: Entity, is_disabled: bool, should_be: bool) {
    if should_be && !is_disabled {
        commands.entity(button).insert(InteractionDisabled);
    } else if !should_be && is_disabled {
        commands.entity(button).remove::<InteractionDisabled>();
    }
}

/// Triggered on the entity holding a [`Value`] after the user stepped it with a stepper button or
/// an arrow key. Not triggered when the stepper spawns or the app sets the value.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct ValueChange {
    /// The entity holding the [`Value`].
    pub entity: Entity,
    /// The new value.
    pub value: Value,
}

/// A float with bounds and a step size, built only by [`Self::new`].
#[derive(Debug, Clone, Copy, Reflect)]
pub struct FloatValue {
    value: f32,
    min: f32,
    max: f32,
    step: f32,
}

impl FloatValue {
    /// A float starting at `initial_value` (clamped to the range), between `min` and `max`,
    /// moving by `step`.
    ///
    /// # Errors
    /// [`ValueError::NotFinite`] if the value or a bound is NaN or infinite,
    /// [`ValueError::MinAboveMax`] if `min > max`, [`ValueError::InvalidStep`] if `step` is not
    /// finite and above zero.
    pub fn new(initial_value: f32, min: f32, max: f32, step: f32) -> Result<Self, ValueError> {
        if !initial_value.is_finite() {
            return Err(ValueError::NotFinite);
        }
        StepRange::new(min, max)?.with_step(step)?;
        Ok(Self {
            value: initial_value.clamp(min, max),
            min,
            max,
            step,
        })
    }

    /// The current value.
    #[must_use]
    pub const fn value(&self) -> f32 {
        self.value
    }

    /// The lowest value.
    #[must_use]
    pub const fn min(&self) -> f32 {
        self.min
    }

    /// The highest value.
    #[must_use]
    pub const fn max(&self) -> f32 {
        self.max
    }

    /// The amount one press adds or subtracts.
    #[must_use]
    pub const fn step(&self) -> f32 {
        self.step
    }

    fn range(&self) -> Result<StepRange, RangeError> {
        StepRange::new(self.min, self.max)?.with_step(self.step)
    }

    fn increment(&mut self) -> bool {
        self.move_to(
            self.range()
                .ok()
                .and_then(|range| range.step_up(self.value)),
        )
    }

    fn decrement(&mut self) -> bool {
        self.move_to(
            self.range()
                .ok()
                .and_then(|range| range.step_down(self.value)),
        )
    }

    const fn move_to(&mut self, value: Option<f32>) -> bool {
        let Some(value) = value else {
            return false;
        };
        self.value = value;
        true
    }
}

/// An unsigned integer with bounds and a step size, built only by [`Self::new`].
#[derive(Debug, Clone, Copy, Reflect)]
pub struct UIntValue<T> {
    value: T,
    min: T,
    max: T,
    step: T,
}

impl<T: UInt> UIntValue<T> {
    /// An integer starting at `initial_value` (clamped to the range), between `min` and `max`,
    /// moving by `step`.
    ///
    /// # Errors
    /// [`ValueError::MinAboveMax`] if `min > max`, [`ValueError::ZeroStep`] if `step` is zero.
    pub fn new(initial_value: T, min: T, max: T, step: T) -> Result<Self, ValueError> {
        if min > max {
            return Err(ValueError::MinAboveMax);
        }
        if step.is_zero() {
            return Err(ValueError::ZeroStep);
        }
        Ok(Self {
            value: initial_value.clamp(min, max),
            min,
            max,
            step,
        })
    }

    /// The current value.
    #[must_use]
    pub const fn value(&self) -> T {
        self.value
    }

    /// The lowest value.
    #[must_use]
    pub const fn min(&self) -> T {
        self.min
    }

    /// The highest value.
    #[must_use]
    pub const fn max(&self) -> T {
        self.max
    }

    /// The amount one press adds or subtracts.
    #[must_use]
    pub const fn step(&self) -> T {
        self.step
    }

    fn increment(&mut self) -> bool {
        let new_value = self.value.checked_add(self.step);
        if let Some(new_value) = new_value
            && new_value <= self.max
        {
            self.value = new_value;
            return true;
        }
        false
    }

    fn decrement(&mut self) -> bool {
        let new_value = self.value.checked_sub(self.step);
        if let Some(new_value) = new_value
            && new_value >= self.min
        {
            self.value = new_value;
            return true;
        }
        false
    }
}

/// An unsigned integer type usable in a [`UIntValue`].
pub trait UInt: Sized + Ord + Copy {
    /// Whether this is zero.
    fn is_zero(self) -> bool;
    /// Adds, or `None` on overflow.
    fn checked_add(self, rhs: Self) -> Option<Self>;
    /// Subtracts, or `None` on underflow.
    fn checked_sub(self, rhs: Self) -> Option<Self>;
}

macro_rules! impl_uint {
    ($($i:ty),+ $(,)?) => {
        $(
            impl UInt for $i {
                fn is_zero(self) -> bool {
                    self == 0
                }
                fn checked_add(self, rhs: Self) -> Option<Self> {
                    self.checked_add(rhs)
                }
                fn checked_sub(self, rhs: Self) -> Option<Self> {
                    self.checked_sub(rhs)
                }
            }

        )+
    };
}
impl_uint!(u8, u16, u32, u64);

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests may abort loudly")]
mod tests {
    use super::*;

    macro_rules! integer_tests {
        ($($name:ident: $ty:ty, $new:ident, $as:ident;)+) => {
            $(
                #[test]
                fn $name() {
                    assert_eq!(Value::$new(1, 5, 4, 1).unwrap_err(), ValueError::MinAboveMax);
                    assert_eq!(Value::$new(1, 0, 4, 0).unwrap_err(), ValueError::ZeroStep);
                    assert_eq!(Value::$new(1, 5, 4, 0).unwrap_err(), ValueError::MinAboveMax);
                    assert_eq!(Value::$new(0, 2, 4, 1).unwrap().$as(), Some(2));
                    assert_eq!(Value::$new(9, 2, 4, 1).unwrap().$as(), Some(4));
                    for value in [Value::$new(3, 3, 3, 1).unwrap(), Value::$new(1, 0, 2, 5).unwrap()] {
                        assert!(!value.can_increment() && !value.can_decrement());
                        let mut stepped = value;
                        assert!(!stepped.increment() && !stepped.decrement());
                        assert_eq!(stepped.$as(), value.$as());
                    }
                    let mut top = Value::$new(<$ty>::MAX, 0, <$ty>::MAX, 2).unwrap();
                    assert!(!top.increment() && top.$as() == Some(<$ty>::MAX));
                    assert!(top.decrement() && top.$as() == Some(<$ty>::MAX - 2));
                    let mut bottom = Value::$new(1, 0, <$ty>::MAX, 2).unwrap();
                    assert!(!bottom.decrement() && bottom.$as() == Some(1));
                }
            )+
        };
    }

    integer_tests! {
        a_u8_value_is_validated_clamped_and_steps_checked: u8, new_u8, as_u8;
        a_u16_value_is_validated_clamped_and_steps_checked: u16, new_u16, as_u16;
        a_u32_value_is_validated_clamped_and_steps_checked: u32, new_u32, as_u32;
    }

    #[test]
    fn a_float_value_rejects_non_finite_numbers_and_bad_steps() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(
                Value::new_f32(bad, 0.0, 1.0, 0.1).unwrap_err(),
                ValueError::NotFinite
            );
            assert_eq!(
                Value::new_f32(0.5, bad, 1.0, 0.1).unwrap_err(),
                ValueError::NotFinite
            );
            assert_eq!(
                Value::new_f32(0.5, 0.0, bad, 0.1).unwrap_err(),
                ValueError::NotFinite
            );
            assert_eq!(
                Value::new_f32(0.5, 0.0, 1.0, bad).unwrap_err(),
                ValueError::InvalidStep
            );
        }
        for step in [0.0, -0.0, -1.0] {
            assert_eq!(
                Value::new_f32(0.5, 0.0, 1.0, step).unwrap_err(),
                ValueError::InvalidStep
            );
        }
        assert_eq!(
            Value::new_f32(0.5, 2.0, 1.0, 0.1).unwrap_err(),
            ValueError::MinAboveMax
        );
        assert!(FloatValue::new(0.5, 0.0, 1.0, f32::MIN_POSITIVE).is_ok());
    }

    #[test]
    fn a_float_value_is_clamped_and_equal_or_oversized_ranges_cannot_step() {
        assert_eq!(
            Value::new_f32(-3.0, 0.0, 1.0, 0.5).unwrap().as_f32(),
            Some(0.0)
        );
        assert_eq!(
            Value::new_f32(3.0, 0.0, 1.0, 0.5).unwrap().as_f32(),
            Some(1.0)
        );
        for value in [
            Value::new_f32(2.0, 2.0, 2.0, 0.5).unwrap(),
            Value::new_f32(0.5, 0.0, 1.0, 4.0).unwrap(),
        ] {
            assert!(!value.can_increment() && !value.can_decrement());
        }
        let mut value = Value::new_f32(0.0, 0.0, 1.0, 0.5).unwrap();
        assert!(value.increment() && value.increment() && !value.increment());
        assert_eq!(value.as_f32(), Some(1.0));
        assert!(value.decrement());
        assert_eq!(value.as_f32(), Some(0.5));
    }

    #[test]
    fn a_float_step_that_rounds_to_the_same_value_is_not_a_step() {
        // 1e8 + 1 is 1e8 in f32, so the step changes nothing in either direction.
        let value = Value::new_f32(1.0e8, 0.0, 2.0e8, 1.0).unwrap();
        assert!(!value.can_increment() && !value.can_decrement());
        let mut stepped = value;
        assert!(!stepped.increment() && !stepped.decrement());
        assert_eq!(stepped.as_f32(), Some(1.0e8));
    }

    #[test]
    fn a_float_step_that_overflows_is_not_a_step() {
        let mut value = Value::new_f32(f32::MAX, -f32::MAX, f32::MAX, f32::MAX).unwrap();
        assert!(!value.increment());
        assert_eq!(value.as_f32(), Some(f32::MAX));
        assert!(value.decrement());
        assert_eq!(value.as_f32(), Some(0.0));
        let mut low = Value::new_f32(-f32::MAX, -f32::MAX, f32::MAX, f32::MAX).unwrap();
        assert!(!low.decrement());
    }

    #[test]
    fn a_value_shows_integers_whole_and_floats_with_one_decimal() {
        assert_eq!(Value::new_u8(7, 0, 9, 1).unwrap().to_string(), "7");
        assert_eq!(Value::new_u16(700, 0, 900, 1).unwrap().to_string(), "700");
        assert_eq!(
            Value::new_u32(70_000, 0, 90_000, 1).unwrap().to_string(),
            "70000"
        );
        assert_eq!(
            Value::new_f32(0.25, 0.0, 1.0, 0.25).unwrap().to_string(),
            "0.2"
        );
        assert_eq!(
            Value::new_f32(0.35, 0.0, 1.0, 0.25).unwrap().to_string(),
            "0.3"
        );
        assert_eq!(
            Value::new_f32(2.0, 0.0, 5.0, 1.0).unwrap().to_string(),
            "2.0"
        );
        assert_eq!(
            Value::new_f32(-1.46, -5.0, 5.0, 1.0).unwrap().to_string(),
            "-1.5"
        );
    }

    #[test]
    fn repeated_float_steps_reach_both_bounds_exactly() {
        for (max, step, steps) in [
            (1.0, 0.1, 10),
            (2.0, 0.1, 20),
            (10.0, 0.1, 100),
            (1.0, 0.05, 20),
        ] {
            let mut value = Value::new_f32(0.0, 0.0, max, step).unwrap();
            let grid: Vec<f32> = (0..=steps)
                .map(|i| (f64::from(i) * f64::from(max) / f64::from(steps)) as f32)
                .collect();
            let mut up = vec![0.0];
            while value.increment() {
                up.extend(value.as_f32());
            }
            assert_eq!(up, grid, "up to {max} by {step}");
            let mut down = vec![max];
            while value.decrement() {
                down.extend(value.as_f32());
            }
            down.reverse();
            assert_eq!(down, grid, "down from {max} by {step}");
        }
    }

    #[test]
    fn a_typed_float_off_the_step_is_kept_and_steps_from_there() {
        let mut value = Value::new_f32(0.0, 0.0, 1.0, 0.1).unwrap();
        assert!(value.set_number(0.55, false));
        assert_eq!(value.as_f32(), Some(0.55));
        assert!(value.increment());
        assert_eq!(value.as_f32(), Some(0.65));
    }

    #[test]
    fn stepping_up_and_down_a_float_stays_inside_the_range() {
        let mut value = Value::new_f32(0.0, 0.0, 1.0, 0.1).unwrap();
        for _ in 0..30 {
            value.increment();
            let now = value.as_f32().unwrap();
            assert!((0.0..=1.0).contains(&now), "{now}");
        }
        for _ in 0..30 {
            value.decrement();
            let now = value.as_f32().unwrap();
            assert!((0.0..=1.0).contains(&now), "{now}");
        }
    }

    #[test]
    fn a_step_larger_than_the_range_cannot_step_any_value_type() {
        for mut value in [
            Value::new_u8(2, 1, 3, 200).unwrap(),
            Value::new_u16(2, 1, 3, 60_000).unwrap(),
            Value::new_u32(2, 1, 3, 4_000_000_000).unwrap(),
            Value::new_f32(2.0, 1.0, 3.0, 10.0).unwrap(),
        ] {
            assert!(!value.can_increment() && !value.can_decrement());
            assert!(!value.increment() && !value.decrement());
        }
    }

    #[test]
    fn an_integer_value_steps_exactly_to_both_limits_and_back() {
        let mut value = Value::new_u8(8, 5, 11, 3).unwrap();
        assert!(value.increment() && value.as_u8() == Some(11));
        assert!(!value.can_increment() && value.can_decrement());
        assert!(value.decrement() && value.decrement() && value.as_u8() == Some(5));
        assert!(!value.can_decrement() && value.can_increment());
        let mut short = Value::new_u8(5, 5, 10, 3).unwrap();
        assert!(short.increment() && !short.increment() && short.as_u8() == Some(8));
    }

    #[test]
    fn a_wide_integer_step_that_overflows_or_underflows_changes_nothing() {
        let mut high = UIntValue::<u8>::new(250, 0, 255, 10).unwrap();
        assert!(!high.increment() && high.value() == 250);
        let mut low = UIntValue::<u8>::new(5, 0, 255, 10).unwrap();
        assert!(!low.decrement() && low.value() == 5);
        assert!(u8::MAX.checked_add(1).is_none() && 0_u32.checked_sub(1).is_none());
        assert!(UInt::checked_add(250_u8, 10).is_none() && UInt::checked_sub(5_u8, 10).is_none());
    }

    #[test]
    fn a_value_error_has_a_message() {
        assert_eq!(ValueError::ZeroStep.to_string(), "the step is zero");
        let error: &dyn std::error::Error = &ValueError::MinAboveMax;
        assert!(!error.to_string().is_empty());
    }

    #[test]
    fn a_value_knows_how_far_it_is_between_its_bounds() {
        assert!((Value::new_u8(5, 0, 10, 1).unwrap().fraction() - 0.5).abs() < 1e-9);
        assert!(Value::new_u8(0, 0, 10, 1).unwrap().fraction().abs() < 1e-9);
        assert!((Value::new_f32(15.0, 5.0, 15.0, 0.5).unwrap().fraction() - 1.0).abs() < 1e-9);
        assert!(Value::new_u8(3, 3, 3, 1).unwrap().fraction().abs() < 1e-9);
    }

    #[test]
    fn scrubbing_snaps_to_the_step_and_stays_inside_the_bounds() {
        let mut value = Value::new_u32(1, 0, 10, 2).unwrap();
        assert!(value.set_fraction(0.33));
        assert_eq!(value.to_string(), "4");
        assert!(!value.set_fraction(0.35), "the same step is no change");
        assert!(value.set_fraction(7.0));
        assert_eq!(value.to_string(), "10");
        assert!(value.set_fraction(-3.0));
        assert_eq!(value.to_string(), "0");
        let mut float = Value::new_f32(10.0, 5.0, 15.0, 0.5).unwrap();
        assert!(float.set_fraction(0.26));
        assert_eq!(float.to_string(), "7.5");
    }

    #[test]
    fn a_typed_number_is_clamped_and_a_non_number_changes_nothing() {
        let mut value = Value::new_u8(5, 2, 8, 2).unwrap();
        assert!(
            value.set_number(7.0, false),
            "typing is not snapped to the step"
        );
        assert_eq!(value.to_string(), "7");
        assert!(value.set_number(100.0, false));
        assert_eq!(value.to_string(), "8");
        assert!(value.set_number(-4.0, false));
        assert_eq!(value.to_string(), "2");
        assert!(!value.set_number(f64::NAN, false));
        assert!(!value.set_number(f64::INFINITY, false));
        assert_eq!(value.to_string(), "2");
    }

    #[test]
    fn typed_text_is_read_as_its_leading_number() {
        assert_eq!(parse_number(" 12 "), Some(12.0));
        assert_eq!(parse_number("7.5 %"), Some(7.5));
        assert_eq!(parse_number("-3"), Some(-3.0));
        assert_eq!(parse_number("abc"), None);
        assert_eq!(parse_number(""), None);
        assert_eq!(parse_number("NaN"), None);
        assert_eq!(parse_number("inf"), None);
    }

    /// The definition: try every prefix, longest first.
    fn longest_finite_prefix(text: &str) -> Option<f64> {
        let text = text.trim();
        (1..=text.len())
            .rev()
            .filter(|end| text.is_char_boundary(*end))
            .find_map(|end| {
                text.get(..end)
                    .and_then(|prefix| prefix.parse::<f64>().ok())
                    .filter(|number| number.is_finite())
            })
    }

    #[test]
    fn parse_number_reads_exponents_suffixes_and_malformed_text() {
        assert_eq!(parse_number("1e3"), Some(1000.0));
        assert_eq!(parse_number("1E+3x"), Some(1000.0));
        assert_eq!(parse_number("2.5e-1 units"), Some(0.25));
        assert_eq!(parse_number("1e"), Some(1.0));
        assert_eq!(parse_number("1e+"), Some(1.0));
        assert_eq!(parse_number("1e3e4"), Some(1000.0));
        assert_eq!(parse_number("5."), Some(5.0));
        assert_eq!(parse_number(".5"), Some(0.5));
        assert_eq!(parse_number("1.2.3"), Some(1.2));
        assert_eq!(parse_number("+"), None);
        assert_eq!(parse_number("-."), None);
        assert_eq!(parse_number("."), None);
        assert_eq!(parse_number(".e5"), None);
        assert_eq!(parse_number("e5"), None);
        assert_eq!(parse_number("-infinity"), None);
        assert_eq!(parse_number("1nan"), Some(1.0));
        assert_eq!(parse_number("1_000"), Some(1.0));
    }

    #[test]
    fn parse_number_stops_at_unicode_boundaries() {
        assert_eq!(parse_number("12\u{e9}3"), Some(12.0));
        assert_eq!(parse_number("7\u{ff10}"), Some(7.0));
        assert_eq!(parse_number("\u{2212}3"), None);
        assert_eq!(parse_number("\u{a0}4\u{2003}"), Some(4.0));
        assert_eq!(parse_number("3.5\u{1f600}"), Some(3.5));
    }

    #[test]
    fn parse_number_keeps_the_longest_finite_prefix_of_overflowing_text() {
        assert_eq!(parse_number("1e999"), longest_finite_prefix("1e999"));
        assert_eq!(parse_number("1e999"), Some(1e99));
        assert_eq!(parse_number("1e-999"), Some(0.0));
        let huge = format!("1{}", "0".repeat(400));
        assert_eq!(parse_number(&huge), longest_finite_prefix(&huge));
        assert_eq!(parse_number(&huge), Some(1e308));
        let shrunk = format!("1{}e-100", "0".repeat(400));
        assert_eq!(parse_number(&shrunk), Some(1e300));
        assert_eq!(parse_number("-1e400"), longest_finite_prefix("-1e400"));
    }

    #[test]
    fn parse_number_matches_trying_every_prefix() {
        let pieces = [
            "",
            "1",
            "9",
            "0",
            "-",
            "+",
            ".",
            "e",
            "E",
            "3",
            "5",
            "00",
            "e-",
            "e+",
            " ",
            "x",
            "\u{e9}",
            "inf",
            "nan",
            "99999999999999999999",
        ];
        let mut cases = vec![String::new()];
        for _ in 0..4 {
            let mut next = cases.clone();
            for case in &cases {
                for piece in pieces {
                    next.push(format!("{case}{piece}"));
                }
            }
            next.sort();
            next.dedup();
            next.truncate(60_000);
            cases = next;
        }
        for case in cases {
            assert_eq!(
                parse_number(&case),
                longest_finite_prefix(&case),
                "{case:?}"
            );
        }
        for case in [
            "1e308",
            "1e309",
            "1.7976931348623157e308",
            "1.7976931348623159e308",
            "9e307e5",
            "0e999999",
            "1e00999",
            "123456789e300",
        ] {
            assert_eq!(parse_number(case), longest_finite_prefix(case), "{case:?}");
        }
    }

    #[test]
    fn a_very_long_paste_is_parsed_in_bounded_work() {
        let start = std::time::Instant::now();
        let n = 2_000_000;
        let digits = "9".repeat(n);
        let cases = [
            digits.clone(),
            format!("1e{digits}"),
            format!("1e-{digits}"),
            format!("1.{digits}"),
            format!("1{} trailing", "x".repeat(n)),
            format!("{}1", "0".repeat(n)),
            "\u{e9}".repeat(n),
            format!("1e5{}", "\u{e9}".repeat(n)),
        ];
        let results: Vec<_> = cases.iter().map(|case| parse_number(case)).collect();
        assert_eq!(results.get(4), Some(&Some(1.0)));
        assert_eq!(results.get(5), Some(&Some(1.0)));
        assert_eq!(results.get(6), Some(&None));
        assert_eq!(results.get(7), Some(&Some(1e5)));
        assert_eq!(results.get(1), Some(&Some(1e99)));
        assert!(matches!(results.first(), Some(Some(n)) if n.is_finite()));
        assert!(start.elapsed().as_secs() < 20, "took {:?}", start.elapsed());
    }
}
