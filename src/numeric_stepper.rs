//! `NumericStepper`: a value with a decrease and an increase button.

mod editor;
mod parse;
mod repeat;
mod scrub;
mod value;

use accesskit::{Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::asset::HandleTemplate;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::template::{SpecializeFromTemplate, Template, TemplateContext};
use bevy::ecs::world::DeferredWorld;
use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{FocusedInput, InputFocus};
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
use crate::theme::Theme;
use crate::tooltip::NoLongPress;

use crate::HoverLock;

use editor::{
    EditorDone, ScrubEditor, finish_editors, focus_new_editors, on_editor_commit,
    on_editor_focus_lost, open_editor,
};
use repeat::{HoldRepeat, end_stale_holds, repeat_holds, track_holds};
use scrub::{SCRUB_CURSOR, Scrub, ScrubFill, end_scrub, on_mouse};
pub use value::{FloatValue, UInt, UIntValue, Value, ValueChange, ValueError};

/// The system that removes a finished editor and gives its button the focus back.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct FinishEditors;

/// Registers the systems and observers of [`NumericStepper`].
#[derive(Copy, Clone, Debug)]
pub struct NumericStepperPlugin;

impl Plugin for NumericStepperPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_activate)
            .add_observer(on_key_input)
            .add_observer(on_mouse)
            .add_observer(track_holds)
            .add_observer(on_editor_commit)
            .add_observer(on_editor_focus_lost)
            .add_observer(on_value_source_insert)
            .add_observer(on_disabled)
            .add_observer(on_enabled)
            .add_systems(
                Last,
                (
                    finish_editors.in_set(FinishEditors),
                    (end_scrub, crate::restore_hover).chain(),
                    end_stale_holds,
                ),
            )
            .add_systems(
                Update,
                (
                    focus_new_editors,
                    (repeat_holds, on_change).chain(),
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
    /// The accessible name of the stepper itself; a stepper without one has no label, and its
    /// number editor is named "Value".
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
                    "NumericStepper {} has no Value and no ValueRef to a live entity; insert a Value, or a ValueRef to an entity with one, with the stepper",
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
                    NoLongPress,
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
                    NoLongPress,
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

#[derive(Component, Clone, Copy, Debug)]
struct Increase;

#[derive(Component)]
struct StepperPart(Entity);
#[derive(Component, Clone, Copy, Debug)]
struct Decrease;
#[derive(Component, Clone, Copy, Debug)]
struct NumericStepperLabel(Entity);

const FILL_ALPHA: f32 = 0.25;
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
        if let Some(lock) = hover_lock.as_deref_mut()
            && lock.0
        {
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
    holds: Query<&HoldRepeat>,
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
    if holds.get(button).is_ok_and(|hold| hold.repeated) {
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

/// Stops the arrow, Home, End and Page keys while a button of the stepper has the focus, so directional navigation
/// never sees them.
fn on_key_input(
    mut trigger: On<FocusedInput<KeyboardInput>>,
    steppers: Query<&NumericStepper>,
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
    // The navigation keys of the number being typed belong to its text field.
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
                    &steppers,
                    &mut nodes,
                    &mut commands,
                );
            }
        }
        return;
    }
    let move_value: fn(&mut Value) -> bool = match input.key_code {
        KeyCode::ArrowUp | KeyCode::ArrowRight => Value::increment,
        KeyCode::ArrowDown | KeyCode::ArrowLeft => Value::decrement,
        KeyCode::PageUp => |value| value.page(true),
        KeyCode::PageDown => |value| value.page(false),
        KeyCode::Home => |value| value.jump(false),
        KeyCode::End => |value| value.jump(true),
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
    let mut moved = *value;
    if !move_value(&mut moved) {
        return;
    }
    *value = moved;
    commands.trigger(ValueChange {
        entity: value_entity,
        value: moved,
    });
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
