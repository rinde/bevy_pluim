//! `Checkbox`: a box with a label, over Bevy's headless checkbox.

use bevy::a11y::AccessibilityNode;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::system::SystemParam;
use bevy::ecs::world::DeferredWorld;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::{Checked, InteractionDisabled, Pressed};
use bevy::ui_widgets::{Checkbox as HeadlessCheckbox, ValueChange};

use crate::HoverLock;
use crate::button::{ButtonState, restyle_on_slide};
use crate::focus::{AccessibilitySync, TabStop, sync_label};
use crate::glyph_images::{GlyphKey, shared};
use crate::icon::{Icon, IconColor};
use crate::primary_press::Holders;
use crate::theme::{Theme, ThemeColors, one_or_all};

/// Registers the systems and observers of [`Checkbox`].
#[derive(Copy, Clone, Debug)]
pub struct CheckboxPlugin;

impl Plugin for CheckboxPlugin {
    fn build(&self, app: &mut App) {
        restyle_on_slide::<With<Checkbox>>(app, |commands, widget| {
            commands.run_system_cached_with(theme_checkboxes, Some(widget));
        });
        app.add_observer(on_value_change::<Checkbox>)
            .add_systems(
                Update,
                (
                    restyle_checkboxes,
                    (|| None::<Entity>)
                        .pipe(theme_checkboxes)
                        .run_if(resource_changed::<Theme>),
                ),
            )
            .add_systems(PostUpdate, sync_accessibility.in_set(AccessibilitySync));
    }
}

const BOX_PX: f32 = 18.0;
const BOX_BORDER_PX: f32 = 2.0;
const BOX_RADIUS_PX: f32 = 4.0;
const MARK_PX: f32 = 12.0;
const LABEL_GAP_PX: f32 = 8.0;

fn own_node() -> Node {
    Node {
        align_items: AlignItems::Center,
        padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)),
        ..default()
    }
}

/// A box with a check mark and a label to its right, for something that is on or off.
///
/// The state is Bevy's [`Checked`] on the same entity, which the app may insert or remove. A click,
/// a tap, Space or Enter flips it and sends Bevy's [`ValueChange<bool>`]; a change by the app sends
/// none.
///
/// The component is immutable; insert a new value to change the label, which keeps the state. A
/// `&mut` query does not compile:
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::checkbox::Checkbox;
///
/// fn edit(mut widgets: Query<&mut Checkbox>) {
///     for mut widget in &mut widgets {
///         let _ = &mut *widget;
///     }
/// }
/// ```
#[derive(Component, Clone, Debug, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert, on_add = Self::on_add)]
#[require(
    Node = own_node(),
    BackgroundColor::default(),
    Name::new("Checkbox"),
    HeadlessCheckbox,
    Hovered,
    TabStop,
)]
pub struct Checkbox {
    /// The text beside the box, also the accessible name.
    pub label: String,
}

/// The parts of a [`Checkbox`], for reading.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::checkbox::CheckboxRefs;
/// # let e = Entity::PLACEHOLDER;
/// let _ = CheckboxRefs { frame: e, mark: e, label: e };
/// ```
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct CheckboxRefs {
    frame: Entity,
    mark: Entity,
    label: Entity,
}

impl CheckboxRefs {
    /// The box.
    #[must_use]
    pub const fn frame(&self) -> Entity {
        self.frame
    }

    /// The check mark in the box, hidden while unchecked.
    #[must_use]
    pub const fn mark(&self) -> Entity {
        self.mark
    }

    /// The label text.
    #[must_use]
    pub const fn label(&self) -> Entity {
        self.label
    }
}

impl Checkbox {
    /// A checkbox labeled `label`, unchecked unless [`Checked`] is inserted with it.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
        }
    }

    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(world, context.entity, own_node(), align_items, padding);
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let entity = context.entity;
        let image = shared(&mut world, GlyphKey::Check, check_mark);
        // Look for old parts in a command: a hook runs before an earlier batched insert has built.
        world.commands().queue(move |world: &mut World| {
            let Some(label) = world.get::<Self>(entity).map(|own| own.label.clone()) else {
                return;
            };
            if let Some(refs) = world.get::<CheckboxRefs>(entity).copied() {
                if let Some(mut text) = world.get_mut::<Text>(refs.label)
                    && text.0 != label
                {
                    text.0 = label;
                }
                return;
            }
            let frame = world
                .spawn((
                    Name::new("CheckboxBox"),
                    Node {
                        width: Val::Px(BOX_PX),
                        height: Val::Px(BOX_PX),
                        flex_shrink: 0.0,
                        align_self: AlignSelf::Center,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(BOX_BORDER_PX)),
                        border_radius: BorderRadius::all(Val::Px(BOX_RADIUS_PX)),
                        ..default()
                    },
                    BackgroundColor::default(),
                    BorderColor::default(),
                    Pickable::IGNORE,
                    ChildOf(entity),
                ))
                .id();
            let mark = world
                .spawn((
                    Name::new("CheckboxMark"),
                    Icon::bundle_with_color(image, MARK_PX, IconColor::AccentText),
                    Visibility::Hidden,
                    Pickable::IGNORE,
                    ChildOf(frame),
                ))
                .id();
            let label = world
                .spawn((
                    Name::new("CheckboxLabel"),
                    Text::new(label),
                    Node {
                        align_self: AlignSelf::Center,
                        margin: UiRect::left(Val::Px(LABEL_GAP_PX)),
                        ..default()
                    },
                    Pickable::IGNORE,
                    ChildOf(entity),
                ))
                .id();
            world
                .entity_mut(entity)
                .insert(CheckboxRefs { frame, mark, label });
            if let Err(error) = world.run_system_cached_with(theme_checkboxes, Some(entity)) {
                error!("cannot style a checkbox: {error}");
            }
        });
    }
}

struct Look {
    background: Color,
    fill: Color,
    border: Color,
    text: Color,
    mark: IconColor,
}

/// `state.on` is whether it is checked.
const fn look(colors: &ThemeColors, state: ButtonState) -> Look {
    let ButtonState {
        disabled,
        pressed,
        hovered,
        on: checked,
    } = state;
    if disabled {
        return Look {
            background: Color::NONE,
            fill: if checked {
                colors.background_secondary
            } else {
                colors.background_primary
            },
            border: colors.text_disabled,
            text: colors.text_disabled,
            mark: IconColor::TextDisabled,
        };
    }
    Look {
        background: if pressed {
            colors.pressed_background
        } else if hovered {
            colors.hovered_item
        } else {
            Color::NONE
        },
        fill: if checked {
            colors.accent
        } else {
            colors.card_surface
        },
        border: if checked {
            colors.selection_ring
        } else {
            colors.text_tertiary
        },
        text: colors.text_primary,
        mark: IconColor::AccentText,
    }
}

type CheckboxState = (
    Entity,
    &'static CheckboxRefs,
    &'static Hovered,
    &'static mut BackgroundColor,
    Has<Checked>,
    Has<Pressed>,
    Has<InteractionDisabled>,
);

fn theme_checkboxes(
    checkbox: In<Option<Entity>>,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    mut checkboxes: Query<(CheckboxState, &mut Node), With<Checkbox>>,
    mut frames: Query<(&mut BackgroundColor, &mut BorderColor), Without<Checkbox>>,
    mut marks: Query<(&Icon, &mut Visibility)>,
    mut texts: Query<(&mut TextColor, &mut TextFont)>,
    mut commands: Commands,
    holders: Holders,
) {
    let font = TextFont {
        font: theme.body_font.clone().into(),
        font_size: Theme::font_size(theme.font_size_secondary),
        ..default()
    };
    for ((entity, refs, hovered, mut background, checked, pressed, disabled), mut node) in
        one_or_all(&mut checkboxes, checkbox.0)
    {
        let state = ButtonState {
            disabled,
            pressed: holders.shows_press(entity, pressed),
            hovered: hover_lock.hovered(*hovered),
            on: checked,
        };
        let look = look(theme.colors(), state);
        let radius = BorderRadius::all(theme.control_radius);
        if node.border_radius != radius {
            node.border_radius = radius;
        }
        background.set_if_neq(BackgroundColor(look.background));
        if let Ok((mut fill, mut border)) = frames.get_mut(refs.frame) {
            fill.set_if_neq(BackgroundColor(look.fill));
            border.set_if_neq(BorderColor::all(look.border));
        }
        if let Ok((icon, mut visibility)) = marks.get_mut(refs.mark) {
            visibility.set_if_neq(if checked {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
            if icon.color != look.mark {
                commands
                    .entity(refs.mark)
                    .try_insert(Icon { color: look.mark });
            }
        }
        if let Ok((mut color, mut text_font)) = texts.get_mut(refs.label) {
            color.set_if_neq(TextColor(look.text));
            text_font.set_if_neq(font.clone());
        }
    }
}

type ToggleChange<W> = (
    With<W>,
    Or<(
        Changed<Hovered>,
        Added<Checked>,
        Added<Pressed>,
        Added<InteractionDisabled>,
    )>,
);

/// The `W`s over Bevy's headless checkbox whose look is out of date.
#[derive(SystemParam)]
pub(crate) struct StaleToggles<'w, 's, W: Component> {
    changed: Query<'w, 's, Entity, ToggleChange<W>>,
    widgets: Query<'w, 's, (), With<W>>,
    unchecked: RemovedComponents<'w, 's, Checked>,
    released: RemovedComponents<'w, 's, Pressed>,
    enabled: RemovedComponents<'w, 's, InteractionDisabled>,
    stale: Local<'s, Vec<Entity>>,
}

impl<W: Component> StaleToggles<'_, '_, W> {
    /// Each one once.
    pub(crate) fn read(&mut self) -> &[Entity] {
        self.stale.clear();
        self.stale.extend(self.changed.iter());
        self.stale.extend(
            self.unchecked
                .read()
                .chain(self.released.read())
                .chain(self.enabled.read())
                .filter(|entity| self.widgets.contains(*entity)),
        );
        self.stale.sort_unstable();
        self.stale.dedup();
        &self.stale
    }
}

fn restyle_checkboxes(mut stale: StaleToggles<Checkbox>, mut commands: Commands) {
    for &entity in stale.read() {
        commands.run_system_cached_with(theme_checkboxes, Some(entity));
    }
}

/// Inserts or removes [`Checked`] on a `W` as its [`ValueChange`] says.
pub(crate) fn on_value_change<W: Component>(
    change: On<ValueChange<bool>>,
    widgets: Query<(), With<W>>,
    mut commands: Commands,
) {
    let source = change.event().source;
    if !widgets.contains(source) {
        return;
    }
    if change.event().value {
        commands.entity(source).try_insert(Checked);
    } else {
        commands.entity(source).try_remove::<Checked>();
    }
}

fn sync_accessibility(
    mut checkboxes: Query<
        (&Checkbox, &mut AccessibilityNode),
        Or<(Changed<Checkbox>, Changed<AccessibilityNode>)>,
    >,
) {
    for (checkbox, mut node) in &mut checkboxes {
        sync_label(&mut node, &checkbox.label);
    }
}

/// A white tick on transparent: two strokes with soft edges.
#[expect(clippy::cast_sign_loss, reason = "the alpha is clamped to 0..=1")]
fn check_mark() -> Image {
    const SIZE: u16 = 32;
    const HALF_WIDTH: f32 = 2.75;
    let points = [
        Vec2::new(4.0, 17.0),
        Vec2::new(12.5, 25.0),
        Vec2::new(28.0, 8.0),
    ];
    let mut data = Vec::with_capacity(usize::from(SIZE) * usize::from(SIZE) * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let at = Vec2::new(f32::from(x) + 0.5, f32::from(y) + 0.5);
            let distance = points
                .iter()
                .zip(points.iter().skip(1))
                .map(|(&from, &to)| {
                    let along = to - from;
                    let t = ((at - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
                    at.distance(from + along * t)
                })
                .fold(f32::MAX, f32::min);
            let alpha = (HALF_WIDTH + 0.5 - distance).clamp(0.0, 1.0);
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
