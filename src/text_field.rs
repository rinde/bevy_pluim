//! `TextField`: a text a person can type in, on one line or several.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::asset::HandleTemplate;
use bevy::clipboard::{Clipboard, ClipboardRead};
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::system::SystemParam;
use bevy::ecs::template::{OptionTemplate, SpecializeFromTemplate, Template, TemplateContext};
use bevy::ecs::world::DeferredWorld;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{
    AcquireFocus, FocusCause, FocusGained, FocusLost, FocusedInput, InputFocus,
};
use bevy::picking::events::{PointerDrag, PointerState};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::text::{
    EditableText, EditableTextFilter, EditableTextSystems, FontCx, LayoutCx, LineBreak,
    TextCursorStyle, TextEdit, TextEditChange, TextLayoutInfo, TextReadWriteMode, apply_text_edits,
};
use bevy::ui::{InteractionDisabled, UiSystems};
use bevy::ui_widgets::TextInput;

use crate::focus::{
    AccessibilitySync, FocusNodeOf, RingOn, RingTarget, TabStop, clear_label, sync_invalid,
    sync_label, sync_value,
};
use crate::icon::{Icon, IconColor};
use crate::theme::{Theme, one_or_all};

/// Registers the systems of [`TextField`] and [`TextFieldError`].
/// Needs Bevy's `TextInputPlugin` and `PointerFocusPlugin`, which `UiWidgetsPlugins` adds.
#[derive(Copy, Clone, Debug)]
pub struct TextFieldPlugin;

impl Plugin for TextFieldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (|| None::<Entity>)
                .pipe(theme_text_fields)
                .run_if(resource_changed::<Theme>),
        )
        .add_systems(
            PostUpdate,
            (
                sync_accessibility.after(EditableTextSystems),
                remove_icon_accessibility,
            )
                .in_set(AccessibilitySync),
        )
        .add_systems(PostUpdate, keep_error_room.after(UiSystems::Layout))
        .add_systems(
            PostUpdate,
            keep_finger_drags_from_selecting
                .in_set(EditableTextSystems)
                .before(apply_text_edits)
                .run_if(resource_exists::<PointerState>)
                .run_if(resource_exists::<Messages<PointerDrag>>),
        )
        .add_systems(
            PostUpdate,
            join_pasted_lines
                .in_set(EditableTextSystems)
                .after(keep_finger_drags_from_selecting)
                .before(apply_text_edits)
                .run_if(resource_exists::<Clipboard>)
                .run_if(resource_exists::<FontCx>)
                .run_if(resource_exists::<LayoutCx>),
        )
        .add_systems(
            PostUpdate,
            // `join_pasted_lines` applies queued edits, so the IME ones must be rewritten first.
            keep_selection_from_refused_commits
                .in_set(EditableTextSystems)
                .before(join_pasted_lines)
                .before(apply_text_edits)
                .run_if(resource_exists::<FontCx>)
                .run_if(resource_exists::<LayoutCx>),
        )
        .add_observer(on_disabled_added)
        .add_observer(on_disabled_removed);
    }
}

fn on_disabled_added(
    add: On<Add<InteractionDisabled>>,
    fields: Query<(), With<TextField>>,
    mut commands: Commands,
) {
    refresh_disabled(add.entity, &fields, &mut commands);
}

fn on_disabled_removed(
    remove: On<Remove<InteractionDisabled>>,
    fields: Query<(), With<TextField>>,
    mut commands: Commands,
) {
    refresh_disabled(remove.entity, &fields, &mut commands);
}

fn refresh_disabled(field: Entity, fields: &Query<(), With<TextField>>, commands: &mut Commands) {
    if fields.contains(field) {
        commands.run_system_cached_with(sync_disabled, field);
        commands.run_system_cached_with(theme_text_fields, Some(field));
    }
}

/// The padding between the border of a [`TextField`] and its text.
const PADDING: UiRect = UiRect {
    left: Val::Px(10.0),
    right: Val::Px(10.0),
    top: Val::Px(7.0),
    bottom: Val::Px(7.0),
};

/// The side of the leading icon, in logical pixels.
const ICON_SIZE_PX: f32 = 16.0;

/// The gap between the left border and the leading icon.
const ICON_INSET_PX: f32 = 10.0;

/// The default [`TextField::min_width`], as `Val::Px` (logical pixels).
pub const DEFAULT_MIN_WIDTH_PX: f32 = 160.0;

/// The default [`TextField::max_width`], as `Val::Px` (logical pixels).
pub const DEFAULT_MAX_WIDTH_PX: f32 = 320.0;

/// The gap between the box and its [`TextFieldError`] message, with the border it starts inside.
const ERROR_OFFSET_PX: f32 = 5.0;

// Clip sideways only: the error message hangs below the box.
fn own_node() -> Node {
    Node {
        border: UiRect::all(Val::Px(1.0)),
        overflow: Overflow::clip_x(),
        ..default()
    }
}

/// A text input, of one line or, with [`lines`](Self::lines) above one, of several.
///
/// [`TextFieldChange`] fires whenever its text changes and [`TextFieldCommit`] when it gives up
/// the focus other than by `Escape`. `min_width` and `max_width` are passed to the `Node` as is.
///
/// A field of one line gives up the focus on `Enter`, and a paste into it turns line breaks into
/// spaces, dropping those at its ends. With more, `Enter` starts a new line and
/// `Ctrl+Enter` or `Command+Enter` gives up the focus; long lines wrap, and a text longer than
/// the field scrolls inside it.
///
/// Insert [`InteractionDisabled`] on the field to disable it: it cannot be edited or focused by
/// a click or Tab, and one that has the focus gives it up without a [`TextFieldCommit`].
///
/// Copy and paste reach other programs only with Bevy's `system_clipboard` feature, or on the web.
///
/// `max_characters` and `filter` refuse a typed or pasted edit as a whole, without a
/// [`TextFieldChange`]. They do not apply to `value`, which is shown as it is and logged with
/// `error!` when it breaks one.
///
/// The component is immutable; insert a new value to change it, which sets the text without a
/// [`TextFieldChange`]. A `&mut` query does not compile:
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::text_field::TextField;
///
/// fn edit(mut widgets: Query<&mut TextField>) {
///     for mut widget in &mut widgets {
///         let _ = &mut *widget;
///     }
/// }
/// ```
#[derive(Component, Clone, Debug, Reflect)]
#[reflect(Component, Clone)]
#[component(immutable, on_add = Self::on_add, on_insert = Self::on_insert)]
#[require(
    Name::new("TextField"),
    Node = own_node(),
    BorderColor,
    BackgroundColor,
    RingTarget,
)]
pub struct TextField {
    /// The text the field holds when it is inserted.
    pub value: String,
    /// The text shown, in `text_tertiary`, while the field is empty.
    pub placeholder: Option<String>,
    /// The accessible name of the field, the label a screen reader reads.
    pub name: Option<String>,
    /// The least width of the box, passed to `Node::min_width`; wins over `max_width`.
    pub min_width: Val,
    /// The greatest width of the box, passed to `Node::max_width`.
    pub max_width: Val,
    /// A decorative image inside the left edge, white on transparent (see [`Icon`]), drawn in
    /// `text_secondary`; the text and placeholder start after it and a click on it focuses the field.
    pub icon: Option<Handle<Image>>,
    /// The most characters a person can make the text hold.
    pub max_characters: Option<usize>,
    /// Says which characters a person can put in the text.
    // A function pointer has no reflection.
    #[reflect(ignore)]
    pub filter: Option<fn(char) -> bool>,
    /// The number of lines of text the field shows; 0 counts as 1.
    pub lines: u32,
}

impl Default for TextField {
    fn default() -> Self {
        Self::new("")
    }
}

/// What `bsn!` patches when a scene writes `TextField { .. }`: a [`TextField`] whose fields
/// not written are those of [`TextField::default`], and whose icon is a [`HandleTemplate`].
pub struct TextFieldTemplate {
    /// See [`TextField::value`].
    pub value: String,
    /// See [`TextField::placeholder`].
    pub placeholder: Option<String>,
    /// See [`TextField::name`].
    pub name: Option<String>,
    /// See [`TextField::min_width`].
    pub min_width: Val,
    /// See [`TextField::max_width`].
    pub max_width: Val,
    /// See [`TextField::icon`].
    pub icon: OptionTemplate<HandleTemplate<Image>>,
    /// See [`TextField::max_characters`].
    pub max_characters: Option<usize>,
    /// See [`TextField::filter`].
    pub filter: Option<fn(char) -> bool>,
    /// See [`TextField::lines`].
    pub lines: u32,
}

impl core::fmt::Debug for TextFieldTemplate {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("TextFieldTemplate").finish_non_exhaustive()
    }
}

impl Default for TextFieldTemplate {
    fn default() -> Self {
        let field = TextField::default();
        Self {
            value: field.value,
            placeholder: field.placeholder,
            name: field.name,
            min_width: field.min_width,
            max_width: field.max_width,
            icon: field.icon.map(HandleTemplate::Handle).into(),
            max_characters: field.max_characters,
            filter: field.filter,
            lines: field.lines,
        }
    }
}

impl Template for TextFieldTemplate {
    type Output = TextField;

    fn build_template(&self, context: &mut TemplateContext) -> Result<TextField> {
        Ok(TextField {
            value: self.value.clone(),
            placeholder: self.placeholder.clone(),
            name: self.name.clone(),
            min_width: self.min_width,
            max_width: self.max_width,
            icon: self.icon.build_template(context)?,
            max_characters: self.max_characters,
            filter: self.filter,
            lines: self.lines,
        })
    }

    fn clone_template(&self) -> Self {
        Self {
            value: self.value.clone(),
            placeholder: self.placeholder.clone(),
            name: self.name.clone(),
            min_width: self.min_width,
            max_width: self.max_width,
            icon: self.icon.clone_template(),
            max_characters: self.max_characters,
            filter: self.filter,
            lines: self.lines,
        }
    }
}

// Keeps the blanket `FromTemplate` for `Default + Clone` types from conflicting with the impl below.
#[expect(
    unused_lifetimes,
    reason = "the higher-ranked bound is what keeps this impl from applying generally"
)]
impl Unpin for TextField where for<'a> [()]: SpecializeFromTemplate {}

impl FromTemplate for TextField {
    type Template = TextFieldTemplate;
}

impl TextField {
    /// A field of one line holding `value`, without a placeholder or a name, between
    /// [`DEFAULT_MIN_WIDTH_PX`] and [`DEFAULT_MAX_WIDTH_PX`] wide.
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            placeholder: None,
            name: None,
            min_width: Val::Px(DEFAULT_MIN_WIDTH_PX),
            max_width: Val::Px(DEFAULT_MAX_WIDTH_PX),
            icon: None,
            max_characters: None,
            filter: None,
            lines: 1,
        }
    }

    /// The same field, showing `lines` lines of text.
    #[must_use]
    pub const fn with_lines(mut self, lines: u32) -> Self {
        self.lines = lines;
        self
    }

    const fn multiline(&self) -> bool {
        self.lines > 1
    }

    const fn line_break(&self) -> LineBreak {
        if self.multiline() {
            LineBreak::WordOrCharacter
        } else {
            LineBreak::NoWrap
        }
    }

    /// The same field, with `icon` inside its left edge.
    #[must_use]
    pub fn with_icon(mut self, icon: Handle<Image>) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The same field, showing `placeholder` while it is empty.
    #[must_use]
    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The same field, with `name` as its accessible name.
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The same field, at least `min_width` wide.
    #[must_use]
    pub const fn with_min_width(mut self, min_width: Val) -> Self {
        self.min_width = min_width;
        self
    }

    /// The same field, at most `max_width` wide.
    #[must_use]
    pub const fn with_max_width(mut self, max_width: Val) -> Self {
        self.max_width = max_width;
        self
    }

    /// The same field, taking at most `max_characters` characters.
    #[must_use]
    pub const fn with_max_characters(mut self, max_characters: usize) -> Self {
        self.max_characters = Some(max_characters);
        self
    }

    /// The same field, taking only the characters `filter` returns `true` for.
    #[must_use]
    pub fn with_filter(mut self, filter: fn(char) -> bool) -> Self {
        self.filter = Some(filter);
        self
    }

    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(world, context.entity, own_node(), border, overflow);
        let field = context.entity;
        let mut commands = world.commands();
        let input = commands
            .spawn((
                Name::new("TextFieldInput"),
                TextFieldInput {
                    field,
                    value: String::new(),
                    on_focus: None,
                    composed_over: None,
                },
                TextInput,
                TextLayout::no_wrap(),
                TabStop,
                Node {
                    flex_grow: 1.0,
                    min_width: Val::Px(0.0),
                    padding: PADDING,
                    ..default()
                },
                RingOn(field),
                FocusNodeOf(field),
                ChildOf(field),
            ))
            .observe(on_focus_gained)
            .observe(on_focus_lost)
            .observe(on_key_input)
            .observe(on_text_edit)
            .id();
        // Cuts a wrapped placeholder off where the text's lines end.
        let placeholder_frame = commands
            .spawn((
                Name::new("TextFieldPlaceholderFrame"),
                Node {
                    position_type: PositionType::Absolute,
                    flex_direction: FlexDirection::Column,
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    top: PADDING.top,
                    bottom: PADDING.bottom,
                    overflow: Overflow::clip_y(),
                    ..default()
                },
                Pickable::IGNORE,
                ChildOf(field),
            ))
            .id();
        let placeholder = commands
            .spawn((
                Name::new("TextFieldPlaceholder"),
                Text::default(),
                TextLayout::no_wrap(),
                Node {
                    padding: UiRect {
                        top: Val::ZERO,
                        bottom: Val::ZERO,
                        ..PADDING
                    },
                    ..default()
                },
                Pickable::IGNORE,
                ChildOf(placeholder_frame),
            ))
            .id();
        commands
            .entity(field)
            .insert(TextFieldRefs {
                input,
                placeholder,
                icon: None,
                error: None,
            })
            .observe(on_field_acquire_focus);
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(apply_text_field, context.entity);
        world
            .commands()
            .run_system_cached_with(sync_disabled, context.entity);
        // An error inserted with the field found no parts to add to.
        world
            .commands()
            .run_system_cached_with(sync_error, context.entity);
        world
            .commands()
            .run_system_cached_with(theme_text_fields, Some(context.entity));
    }
}

/// Says that the value of the [`TextField`] beside it is wrong, with a message for the person.
///
/// Insert it on the field, insert a new one to change the message and remove it once the value
/// is right; the text, caret and focus stay. The box's border turns `warning_border`, the message
/// shows below it in `warning_text`, and the input is marked invalid with the message as its
/// accessible description.
///
/// While it is there the field owns `margin.bottom` of its `Node`, to keep room for the message;
/// removing it puts the margin back.
///
/// The component is immutable. A `&mut` query does not compile:
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::text_field::TextFieldError;
///
/// fn edit(mut errors: Query<&mut TextFieldError>) {
///     for mut error in &mut errors {
///         let _ = &mut *error;
///     }
/// }
/// ```
#[derive(Component, Clone, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::sync, on_remove = Self::sync)]
pub struct TextFieldError(
    /// The message shown under the field.
    pub String,
);

impl TextFieldError {
    /// The error with `message`.
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    fn sync(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(sync_error, context.entity);
    }
}

/// The `margin.bottom` a [`TextField`] had before it made room for its error message.
#[derive(Component, Clone, Copy, Debug)]
struct MarginBeforeError(Val);

/// Builds, updates or drops the message of a field, to match its [`TextFieldError`].
fn sync_error(
    field: In<Entity>,
    mut fields: Query<(
        &TextFieldRefs,
        Option<&TextFieldError>,
        Option<&MarginBeforeError>,
        &mut Node,
    )>,
    mut texts: Query<&mut Text>,
    mut commands: Commands,
) {
    let Ok((refs, error, before, mut node)) = fields.get_mut(field.0) else {
        return;
    };
    match (error, refs.error) {
        (Some(error), Some(message)) => {
            if let Ok(mut text) = texts.get_mut(message)
                && text.0 != error.0
            {
                text.0.clone_from(&error.0);
            }
            return;
        }
        (Some(error), None) => {
            let message = commands
                .spawn((
                    Name::new("TextFieldErrorMessage"),
                    Text::new(error.0.clone()),
                    TextLayout::default().with_linebreak(LineBreak::WordOrCharacter),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        right: Val::Px(0.0),
                        top: Val::Percent(100.0),
                        margin: UiRect::top(Val::Px(ERROR_OFFSET_PX)),
                        ..default()
                    },
                    Pickable::IGNORE,
                    ChildOf(field.0),
                ))
                .id();
            commands.entity(field.0).insert((
                TextFieldRefs {
                    error: Some(message),
                    ..*refs
                },
                MarginBeforeError(node.margin.bottom),
            ));
        }
        (None, Some(message)) => {
            if let Some(before) = before
                && node.margin.bottom != before.0
            {
                node.margin.bottom = before.0;
            }
            commands.entity(message).despawn();
            commands
                .entity(field.0)
                .insert(TextFieldRefs {
                    error: None,
                    ..*refs
                })
                .remove::<MarginBeforeError>();
        }
        (None, None) => return,
    }
    commands.run_system_cached_with(theme_text_fields, Some(field.0));
}

/// Sizes the bottom margin of a field with an error to the height its message wrapped to.
fn keep_error_room(
    mut fields: Query<(&TextFieldRefs, &mut Node), With<MarginBeforeError>>,
    messages: Query<&ComputedNode>,
) {
    for (refs, mut node) in &mut fields {
        let Some(message) = refs.error.and_then(|error| messages.get(error).ok()) else {
            continue;
        };
        let height = message.size().y * message.inverse_scale_factor();
        // Not laid out yet; a laid-out empty message has a width but no height.
        if message.size().x <= 0.0 {
            continue;
        }
        let room = Val::Px(height + ERROR_OFFSET_PX - 1.0);
        if node.margin.bottom != room {
            node.margin.bottom = room;
        }
    }
}

/// Marks the decorative icon of a [`TextField`].
#[derive(Component, Clone, Copy, Debug)]
struct TextFieldIcon;

/// Bevy gives every changed `ImageNode` an image role; the icon is decoration.
fn remove_icon_accessibility(
    icons: Query<Entity, (With<TextFieldIcon>, With<AccessibilityNode>)>,
    mut commands: Commands,
) {
    for icon in &icons {
        commands.entity(icon).remove::<AccessibilityNode>();
    }
}

/// The parts of a [`TextField`], for reading.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::text_field::TextFieldRefs;
/// # let e = Entity::PLACEHOLDER;
/// let _ = TextFieldRefs { input: e, placeholder: e, icon: None, error: None };
/// ```
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::text_field::TextFieldRefs;
/// fn change(mut q: Query<&mut TextFieldRefs>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Clone, Copy, Debug, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct TextFieldRefs {
    input: Entity,
    placeholder: Entity,
    icon: Option<Entity>,
    error: Option<Entity>,
}

impl TextFieldRefs {
    /// The `TextInput` that holds the text in its `EditableText` and takes the focus.
    #[must_use]
    pub const fn input(&self) -> Entity {
        self.input
    }

    /// The text shown while the field is empty.
    #[must_use]
    pub const fn placeholder(&self) -> Entity {
        self.placeholder
    }

    /// The leading icon, while the field has one.
    #[must_use]
    pub const fn icon(&self) -> Option<Entity> {
        self.icon
    }

    /// The message of the [`TextFieldError`], while the field has one.
    #[must_use]
    pub const fn error(&self) -> Option<Entity> {
        self.error
    }
}

/// Triggered on a [`TextField`] when its text changes, by typing or by `Escape` putting it
/// back; not when the app sets it by inserting a new `TextField`.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct TextFieldChange {
    /// The [`TextField`].
    pub entity: Entity,
    /// Its new text.
    pub value: String,
}

/// Triggered on a [`TextField`] when it gives up the focus by `Enter` (`Ctrl+Enter` or
/// `Command+Enter` with several lines), Tab or a press elsewhere (not by `Escape`), with the text it holds then.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct TextFieldCommit {
    /// The [`TextField`].
    pub entity: Entity,
    /// Its text.
    pub value: String,
}

/// The text input of a [`TextField`], with what the field remembers about its text.
#[derive(Component, Clone, Debug)]
struct TextFieldInput {
    /// The [`TextField`] this input belongs to.
    field: Entity,
    /// The text at the last [`TextFieldChange`], or as the app last set it.
    value: String,
    /// The text when the field took the focus, while it has it.
    on_focus: Option<String>,
    /// The selection an IME composition replaced, while it composes.
    composed_over: Option<ComposedOver>,
}

/// The text of an input and its selection, as byte indices, before an IME composition.
#[derive(Clone, Debug)]
struct ComposedOver {
    value: String,
    anchor: usize,
    focus: usize,
}

impl ComposedOver {
    /// The characters left once the composition has replaced the selection.
    fn kept_characters(&self) -> usize {
        let selected = &self.value[self.anchor.min(self.focus)..self.anchor.max(self.focus)];
        self.value.chars().count() - selected.chars().count()
    }
}

/// An IME composition replaces the selection before `max_characters` and the filter see its
/// commit, so a refused commit puts the text back.
fn keep_selection_from_refused_commits(
    mut inputs: Query<(&mut TextFieldInput, &mut EditableText)>,
    fields: Query<&TextField>,
    mut font_context: ResMut<FontCx>,
    mut layout_context: ResMut<LayoutCx>,
) {
    for (mut input, mut editable) in &mut inputs {
        if editable.pending_edits.is_empty() && input.composed_over.is_none() {
            continue;
        }
        if !editable.is_composing() {
            if starts_composition(&editable.pending_edits) {
                let selection = editable.editor.raw_selection();
                let (anchor, focus) = (selection.anchor().index(), selection.focus().index());
                input.composed_over = (anchor != focus).then(|| ComposedOver {
                    value: editable.value().to_string(),
                    anchor,
                    focus,
                });
            } else if first_commit(&editable.pending_edits).is_none()
                && input.composed_over.is_some()
            {
                input.composed_over = None;
            }
        }
        let Ok(field) = fields.get(input.field) else {
            continue;
        };
        // One batch can commit, start the next composition and commit that too.
        while let Some((index, text)) = first_commit(&editable.pending_edits) {
            let refused = |over: &ComposedOver| {
                field.filter.is_some_and(|filter| !text.chars().all(filter))
                    || field
                        .max_characters
                        .is_some_and(|max| over.kept_characters() + text.chars().count() > max)
            };
            match input.composed_over.take() {
                Some(over) if refused(&over) => {
                    editable.pending_edits.drain(..=index);
                    let mut driver = editable
                        .editor
                        .driver(&mut font_context, &mut layout_context.0);
                    driver.clear_compose();
                    driver.editor.set_text(&over.value);
                    driver.select_byte_range(over.anchor, over.focus);
                    // The next composition replaces the same selection.
                    if starts_composition(&editable.pending_edits) {
                        input.composed_over = Some(over);
                    }
                }
                // `Insert` counts the maximum without the selection, which `ImeCommit` does not.
                _ => {
                    editable.pending_edits.splice(
                        index..=index,
                        [TextEdit::clear_ime_compose(), TextEdit::Insert(text.into())],
                    );
                }
            }
        }
    }
}

fn starts_composition(edits: &[TextEdit]) -> bool {
    edits
        .iter()
        .any(|edit| matches!(edit, TextEdit::ImeSetCompose { value, .. } if !value.is_empty()))
}

/// The index and text of the first `ImeCommit` in `edits`.
fn first_commit(edits: &[TextEdit]) -> Option<(usize, String)> {
    edits
        .iter()
        .enumerate()
        .find_map(|(index, edit)| match edit {
            TextEdit::ImeCommit { value } => Some((index, value.to_string())),
            _ => None,
        })
}

fn apply_text_field(
    field: In<Entity>,
    mut fields: Query<(&TextField, &TextFieldRefs, &mut Node)>,
    mut inputs: Query<(&mut TextFieldInput, &mut EditableText)>,
    mut layouts: Query<&mut TextLayout>,
    mut placeholders: Query<(&mut Text, &mut Node, &ChildOf), Without<TextField>>,
    mut frames: Query<&mut Node, (Without<TextField>, Without<Text>)>,
    mut icons: Query<&mut ImageNode>,
    mut commands: Commands,
) {
    let Ok((text_field, refs, mut node)) = fields.get_mut(field.0) else {
        return;
    };
    let icon = match (refs.icon, &text_field.icon) {
        (Some(icon), Some(image)) => {
            if let Ok(mut node) = icons.get_mut(icon) {
                node.image = image.clone();
            }
            Some(icon)
        }
        (Some(icon), None) => {
            commands.entity(icon).despawn();
            None
        }
        (None, Some(image)) => {
            let icon = commands
                .spawn((
                    Icon::bundle_with_color(image.clone(), ICON_SIZE_PX, IconColor::TextSecondary),
                    TextFieldIcon,
                    ChildOf(field.0),
                ))
                .id();
            commands.entity(field.0).insert_children(0, &[icon]);
            Some(icon)
        }
        (None, None) => None,
    };
    if let Some(icon) = icon {
        commands
            .entity(icon)
            .insert(icon_node(text_field.multiline()));
    }
    if icon != refs.icon {
        commands
            .entity(field.0)
            .insert(TextFieldRefs { icon, ..*refs });
    }
    node.min_width = text_field.min_width;
    node.max_width = text_field.max_width;
    if let Ok((mut input, mut editable)) = inputs.get_mut(refs.input) {
        if editable.max_characters != text_field.max_characters {
            editable.max_characters = text_field.max_characters;
        }
        match text_field.filter {
            Some(filter) => commands
                .entity(refs.input)
                .insert(EditableTextFilter::new(filter)),
            None => commands.entity(refs.input).remove::<EditableTextFilter>(),
        };
        report_broken_limits(field.0, text_field);
        if editable.value().to_string() != text_field.value {
            editable.pending_edits.clear();
            editable.editor.set_text(&text_field.value);
            editable.queue_edit(TextEdit::TextEnd(false));
            input.composed_over = None;
        }
        input.value.clone_from(&text_field.value);
        let multiline = text_field.multiline();
        let lines = Some(text_field.lines.max(1) as f32);
        if editable.allow_newlines != multiline || editable.visible_lines != lines {
            editable.allow_newlines = multiline;
            editable.visible_lines = lines;
        }
    }
    for part in [refs.input, refs.placeholder] {
        if let Ok(mut layout) = layouts.get_mut(part)
            && layout.linebreak != text_field.line_break()
        {
            layout.linebreak = text_field.line_break();
        }
    }
    if let Ok((mut text, mut placeholder_node, frame)) = placeholders.get_mut(refs.placeholder) {
        text.0 = text_field.placeholder.clone().unwrap_or_default();
        placeholder_node.display = placeholder_display(&text_field.value);
        if let Ok(mut frame) = frames.get_mut(frame.parent()) {
            frame.left = if icon.is_some() {
                Val::Px(ICON_SIZE_PX + ICON_INSET_PX)
            } else {
                Val::Px(0.0)
            };
        }
    }
}

/// Bevy checks edits only, so a `value` from the app can break a limit.
fn report_broken_limits(field: Entity, text_field: &TextField) {
    let length = text_field.value.chars().count();
    if let Some(max) = text_field.max_characters
        && length > max
    {
        error!("the value of TextField {field} has {length} characters, over its limit of {max}");
    }
    if let Some(filter) = text_field.filter
        && !text_field.value.chars().all(filter)
    {
        error!("the value of TextField {field} holds a character its filter refuses");
    }
}

/// The icon is beside the middle of a single line, or beside the first of several.
fn icon_node(multiline: bool) -> Node {
    let (align_self, top) = if multiline {
        (AlignSelf::FlexStart, PADDING.top)
    } else {
        (AlignSelf::Center, Val::ZERO)
    };
    Node {
        width: Val::Px(ICON_SIZE_PX),
        height: Val::Px(ICON_SIZE_PX),
        flex_shrink: 0.0,
        align_self,
        margin: UiRect {
            left: Val::Px(ICON_INSET_PX),
            top,
            ..UiRect::ZERO
        },
        ..default()
    }
}

/// Scrolls the text of the multi-line fields whose text is longer than they show.
#[derive(SystemParam)]
pub(crate) struct TextScroller<'w, 's> {
    fields: Query<'w, 's, (&'static TextField, &'static TextFieldRefs)>,
    inputs: Query<
        'w,
        's,
        (
            &'static mut EditableText,
            &'static TextLayoutInfo,
            &'static ComputedNode,
        ),
    >,
}

impl TextScroller<'_, '_> {
    /// Whether `field` is a multi-line field with a text to scroll.
    pub(crate) fn overflows(&self, field: Entity) -> bool {
        self.fields.get(field).is_ok_and(|(text_field, refs)| {
            text_field.multiline()
                && self
                    .inputs
                    .get(refs.input)
                    .is_ok_and(|(editable, layout, _)| max_offset(editable, layout) > 0.0)
        })
    }

    /// Scrolls the text of `field` down by `distance` logical pixels, as far as the text goes.
    pub(crate) fn scroll(&mut self, field: Entity, distance: f32) {
        let Ok((_, refs)) = self.fields.get(field) else {
            return;
        };
        let Ok((mut editable, layout, node)) = self.inputs.get_mut(refs.input) else {
            return;
        };
        let max = max_offset(&editable, layout);
        let offset = editable.viewport.offset.y;
        let moved = (offset + distance / node.inverse_scale_factor()).clamp(0.0, max);
        if moved.to_bits() != offset.to_bits() {
            editable.viewport.offset.y = moved;
        }
    }
}

/// How far the text can scroll, in physical pixels; less than one is rounding.
fn max_offset(editable: &EditableText, layout: &TextLayoutInfo) -> f32 {
    let overflow = layout.size.y - editable.viewport.size.y;
    if overflow < 1.0 { 0.0 } else { overflow }
}

/// A finger that drags over a text to scroll must not select in it, as Bevy's drag would.
fn keep_finger_drags_from_selecting(
    pointers: Res<PointerState>,
    mut drags: MessageReader<PointerDrag>,
    mut inputs: Query<(&TextFieldInput, &mut EditableText, &TextLayoutInfo)>,
    fields: Query<&TextField>,
) {
    let finger = |pointer, button| {
        matches!(pointer, PointerId::Touch(_)) && button == PointerButton::Primary
    };
    // A lift or cancel empties `dragging` in the frame that may still hold the last move's edit.
    let moved = drags
        .read()
        .filter(|drag| finger(drag.pointer.id, drag.button))
        .map(|drag| drag.entity);
    // A finger at rest past an edge still autoscrolls.
    let held = pointers
        .pointer_buttons
        .iter()
        .filter(|&(&(pointer, button), _)| finger(pointer, button))
        .flat_map(|(_, state)| state.dragging.keys().copied());
    for dragged in moved.chain(held) {
        let Ok((input, mut editable, layout)) = inputs.get_mut(dragged) else {
            continue;
        };
        if !fields.get(input.field).is_ok_and(TextField::multiline)
            || max_offset(&editable, layout) <= 0.0
        {
            continue;
        }
        let selects = |edit: &TextEdit| {
            matches!(
                edit,
                TextEdit::ExtendSelectionToPoint(_) | TextEdit::ScrollBy(_)
            )
        };
        if editable.pending_edits.iter().any(selects) {
            editable.pending_edits.retain(|edit| !selects(edit));
        }
    }
}

/// Makes a paste into a field of one line one line, before Bevy inserts it and checks the limits.
fn join_pasted_lines(
    mut inputs: Query<(&TextFieldInput, &mut EditableText)>,
    fields: Query<&TextField>,
    mut fonts: ResMut<FontCx>,
    mut layouts: ResMut<LayoutCx>,
    mut clipboard: ResMut<Clipboard>,
) {
    for (input, mut editable) in &mut inputs {
        if editable.pending_paste.is_none() && !editable.pending_edits.contains(&TextEdit::Paste) {
            continue;
        }
        let Ok(field) = fields.get(input.field) else {
            continue;
        };
        if field.multiline() {
            continue;
        }
        // The web answers a read in a later frame.
        if let Some(read) = &mut editable.pending_paste {
            join_lines(read);
        }
        while let Some(at) = editable
            .pending_edits
            .iter()
            .position(|edit| *edit == TextEdit::Paste)
        {
            let mut later = editable.pending_edits.split_off(at);
            // Apply the earlier edits first: a copy or cut among them changes the clipboard.
            editable.apply_pending_edits(&mut fonts, &mut layouts.0, &mut clipboard, |c| {
                field.filter.is_none_or(|filter| filter(c))
            });
            if editable.pending_paste.is_some() {
                editable.pending_edits.append(&mut later);
                break;
            }
            editable.pending_edits.extend(later.into_iter().skip(1));
            let mut read = clipboard.fetch_text();
            join_lines(&mut read);
            editable.pending_paste = Some(read);
        }
    }
}

/// Turns each line break of a read that has arrived into a space, and drops those at its ends.
fn join_lines(read: &mut ClipboardRead) {
    let line_break = |c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    if let Some(result) = read.poll_result() {
        *read = ClipboardRead::Ready(result.map(|text| {
            text.replace("\r\n", "\n")
                .trim_matches(line_break)
                .replace(line_break, " ")
        }));
    }
}

const fn placeholder_display(value: &str) -> Display {
    if value.is_empty() {
        Display::Flex
    } else {
        Display::None
    }
}

/// Forwards the field's [`InteractionDisabled`] to its input, which Bevy and Tab look at.
fn sync_disabled(
    field: In<Entity>,
    fields: Query<(&TextFieldRefs, Has<InteractionDisabled>), With<TextField>>,
    mut inputs: Query<(&mut TextFieldInput, Has<InteractionDisabled>)>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let Ok((refs, disabled)) = fields.get(field.0) else {
        return;
    };
    let Ok((mut input, was_disabled)) = inputs.get_mut(refs.input) else {
        return;
    };
    let mut entity = commands.entity(refs.input);
    if disabled {
        // Bevy's keyboard and pointer editing heed `Static`, not `InteractionDisabled`; a
        // `TabIndex`, even -1, lets a press focus the input.
        entity
            .insert((InteractionDisabled, TextReadWriteMode::Static))
            .remove::<TabIndex>();
        if focus.get() == Some(refs.input) {
            input.on_focus = None;
            focus.clear();
        }
    } else if was_disabled {
        entity
            .remove::<InteractionDisabled>()
            .insert((TextReadWriteMode::Editable, TabIndex(0)));
    }
}

/// Gives the box's border the focus too: a press there would bubble on and clear the focus.
fn on_field_acquire_focus(
    mut trigger: On<AcquireFocus>,
    fields: Query<&TextFieldRefs, Without<InteractionDisabled>>,
    mut focus: ResMut<InputFocus>,
) {
    let Ok(refs) = fields.get(trigger.event_target()) else {
        return;
    };
    trigger.propagate(false);
    if focus.get() != Some(refs.input) {
        focus.set(refs.input, FocusCause::Navigated);
    }
}

fn on_focus_gained(
    trigger: On<FocusGained>,
    mut inputs: Query<(&mut TextFieldInput, &EditableText), Without<InteractionDisabled>>,
) {
    let Ok((mut input, editable)) = inputs.get_mut(trigger.event_target()) else {
        return;
    };
    input.on_focus = Some(editable.value().to_string());
}

/// Runs after the frame's text edits, so the committed text is complete.
fn on_focus_lost(
    trigger: On<FocusLost>,
    mut inputs: Query<(&mut TextFieldInput, &EditableText)>,
    mut commands: Commands,
) {
    let Ok((mut input, editable)) = inputs.get_mut(trigger.event_target()) else {
        return;
    };
    if input.on_focus.take().is_some() {
        commands.trigger(TextFieldCommit {
            entity: input.field,
            value: editable.value().to_string(),
        });
    }
}

/// Marks an input whose `Enter` and `Escape` belong to the widget around it.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct OwnKeys;

fn on_key_input(
    mut trigger: On<FocusedInput<KeyboardInput>>,
    mut inputs: Query<
        (&mut TextFieldInput, &mut EditableText, &TextReadWriteMode),
        Without<OwnKeys>,
    >,
    fields: Query<&TextField>,
    keys: Res<ButtonInput<Key>>,
    mut focus: ResMut<InputFocus>,
) {
    let key = &trigger.event().input;
    if !key.state.is_pressed() {
        return;
    }
    let key_code = key.key_code;
    let Ok((mut input, mut editable, mode)) = inputs.get_mut(trigger.event_target()) else {
        return;
    };
    if editable.is_composing() {
        return;
    }
    let Ok(field) = fields.get(input.field) else {
        return;
    };
    let shift = keys.pressed(Key::Shift);
    let command = keys.any_pressed([Key::Control, Key::Super]);
    match key_code {
        KeyCode::Enter | KeyCode::NumpadEnter if !field.multiline() || command => {
            focus.clear();
            trigger.propagate(false);
        }
        // Bevy starts the line for a bare `Enter`, but not with `Shift`.
        KeyCode::Enter | KeyCode::NumpadEnter if shift && !keys.pressed(Key::Alt) => {
            if *mode == TextReadWriteMode::Editable {
                editable.queue_edit(TextEdit::Insert("\n".into()));
            }
            trigger.propagate(false);
        }
        KeyCode::PageUp | KeyCode::PageDown
            if field.multiline() && !command && !keys.pressed(Key::Alt) =>
        {
            let edit = if key_code == KeyCode::PageUp {
                TextEdit::Up(shift)
            } else {
                TextEdit::Down(shift)
            };
            for _ in 0..field.lines {
                editable.queue_edit(edit.clone());
            }
            trigger.propagate(false);
        }
        KeyCode::Escape => {
            if let Some(original) = input.on_focus.take()
                && editable.value().to_string() != original
            {
                editable.pending_edits.clear();
                editable.editor.set_text(&original);
                editable.queue_edit(TextEdit::TextEnd(false));
            }
            focus.clear();
            trigger.propagate(false);
        }
        _ => {}
    }
}

fn on_text_edit(
    trigger: On<TextEditChange>,
    mut inputs: Query<(&mut TextFieldInput, &EditableText)>,
    refs: Query<&TextFieldRefs>,
    mut nodes: Query<&mut Node>,
    mut commands: Commands,
) {
    let Ok((mut input, editable)) = inputs.get_mut(trigger.event_target()) else {
        return;
    };
    let value = editable.value().to_string();
    if value == input.value {
        return;
    }
    if let Ok(refs) = refs.get(input.field)
        && let Ok(mut node) = nodes.get_mut(refs.placeholder)
    {
        let display = placeholder_display(&value);
        if node.display != display {
            node.display = display;
        }
    }
    input.value.clone_from(&value);
    commands.trigger(TextFieldChange {
        entity: input.field,
        value,
    });
}

fn sync_accessibility(
    mut inputs: Query<(&TextFieldInput, Ref<EditableText>, &mut AccessibilityNode)>,
    fields: Query<(Ref<TextField>, Option<Ref<TextFieldError>>)>,
    mut removed_errors: RemovedComponents<TextFieldError>,
) {
    let removed: EntityHashSet = removed_errors.read().collect();
    for (input, editable, mut node) in &mut inputs {
        let (field, error) = fields.get(input.field).ok().unzip();
        let error = error.flatten();
        let field_changed = field.as_ref().is_some_and(DetectChanges::is_changed)
            || error.as_ref().is_some_and(DetectChanges::is_changed)
            || removed.contains(&input.field);
        if !(editable.is_changed() || field_changed || node.is_changed()) {
            continue;
        }
        let role = if field.as_ref().is_some_and(|field| field.multiline()) {
            Role::MultilineTextInput
        } else {
            Role::TextInput
        };
        // A `FilterCombo` gives its search input a role of its own.
        if node.role() != role && matches!(node.role(), Role::TextInput | Role::MultilineTextInput)
        {
            node.set_role(role);
        }
        sync_value(&mut node, &editable.value().to_string());
        match field.as_ref().and_then(|field| field.name.as_deref()) {
            Some(name) => sync_label(&mut node, name),
            None => clear_label(&mut node),
        }
        // Without an error of ours, an `invalid` on the input is the app's.
        if error.is_some() || removed.contains(&input.field) {
            sync_invalid(&mut node, error.as_ref().map(|error| error.0.as_str()));
        }
    }
}

fn theme_text_fields(
    field: In<Option<Entity>>,
    theme: Res<Theme>,
    mut fields: Query<(
        &TextFieldRefs,
        &mut Node,
        &mut BorderColor,
        &mut BackgroundColor,
        Has<InteractionDisabled>,
        Has<TextFieldError>,
    )>,
    icons: Query<&Icon>,
    mut texts: Query<(&mut TextColor, &mut TextFont, Option<&mut TextCursorStyle>)>,
    mut commands: Commands,
) {
    let colors = theme.colors();
    let font = TextFont {
        font: theme.body_font.clone().into(),
        font_size: Theme::font_size(theme.font_size_body),
        ..default()
    };
    let cursor = TextCursorStyle {
        color: colors.text_primary,
        selection_color: colors.accent_subtle,
        unfocused_selection_color: colors.accent_subtle,
        selected_text_color: Some(colors.accent_subtle_text),
        selection_radius: 0.0,
    };
    let error_font = TextFont {
        font_size: Theme::font_size(theme.font_size_secondary),
        ..font.clone()
    };
    for (refs, mut node, mut border, mut background, disabled, invalid) in
        one_or_all(&mut fields, field.0)
    {
        let radius = BorderRadius::all(theme.control_radius);
        if node.border_radius != radius {
            node.border_radius = radius;
        }
        border.set_if_neq(BorderColor::all(if invalid {
            colors.warning_border
        } else {
            colors.border
        }));
        background.0 = colors.card_surface;
        let (text, placeholder, icon) = if disabled {
            (
                colors.text_disabled,
                colors.text_disabled,
                IconColor::TextDisabled,
            )
        } else {
            (
                colors.text_primary,
                colors.text_tertiary,
                IconColor::TextSecondary,
            )
        };
        if let Some(part) = refs.icon
            && icons.get(part).is_ok_and(|shown| shown.color != icon)
        {
            commands.entity(part).insert(Icon { color: icon });
        }
        for (part, color) in [(refs.input, text), (refs.placeholder, placeholder)] {
            let Ok((mut text_color, mut text_font, cursor_style)) = texts.get_mut(part) else {
                continue;
            };
            text_color.set_if_neq(TextColor(color));
            text_font.set_if_neq(font.clone());
            if part == refs.input {
                match cursor_style {
                    Some(mut style) => *style = cursor,
                    None => {
                        commands.entity(part).insert(cursor);
                    }
                }
            }
        }
        if let Some(part) = refs.error
            && let Ok((mut text_color, mut text_font, _)) = texts.get_mut(part)
        {
            text_color.set_if_neq(TextColor(colors.warning_text));
            text_font.set_if_neq(error_font.clone());
        }
    }
}
