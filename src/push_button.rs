//! `PushButton`: a themed button with a label and an optional icon.

use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::Button;

use crate::button::{
    ButtonName, ButtonState, OwnsAccessibility, changes_look, restyle_on, restyle_on_release,
    sync_toggle_buttons,
};
use crate::focus::{AccessibilitySync, TabStop};
use crate::icon_button::{ToggleState, Tone, toggle_on_activate};
use crate::primary_press::Holders;
use crate::theme::{Theme, ThemeColors, one_or_all};
use crate::{HoverLock, MouseEvent};

/// Registers the systems and observers of [`PushButton`].
#[derive(Debug, Copy, Clone)]
pub struct PushButtonPlugin;

impl Plugin for PushButtonPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                (|| None::<Entity>)
                    .pipe(theme_push_button)
                    .run_if(resource_changed::<Theme>),
                restyle_on_size_change,
            ),
        )
        .add_systems(
            PostUpdate,
            sync_toggle_buttons::<PushButton, Without<OwnsAccessibility>>.in_set(AccessibilitySync),
        );
        restyle_on::<PushButton, InteractionDisabled, _>(app, theme_push_button);
        restyle_on::<PushButton, NoDefaultHover, _>(app, theme_push_button);
        restyle_on::<PushButton, ToggleState, _>(app, theme_push_button);
        restyle_on_release::<(With<PushButton>, Without<NoDefaultHover>)>(
            app,
            |commands, button| commands.run_system_cached_with(theme_push_button, Some(button)),
        );
    }
}

/// Keeps a wrapped label off the border of a [`GrowsWithLabel`] button.
const WRAPPED_LABEL_PADDING: Val = Val::Px(4.0);

fn own_node() -> Node {
    Node {
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..default()
    }
}

/// A themed button with a label and an optional icon.
/// Observe [`Activate`](bevy::ui_widgets::Activate) to react; insert a [`ToggleState`] to make it
/// a toggle.
///
/// The component is immutable; insert a new value to change it:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::push_button::PushButton;
/// fn edit(mut buttons: Query<&mut PushButton>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Clone, Debug, Eq, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert, on_add = Self::on_add)]
#[require(BoxShadow::default(),
    Node = own_node(),
    Name::new("PushButton"),
    ButtonSize,
    IconPlacement,
    Button,
    Hovered,
    TabStop,
)]
pub struct PushButton {
    label: String,
    icon: Option<String>,
    tone: Tone,
}

/// The size of a [`PushButton`].
#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq, Reflect)]
#[reflect(Component)]
pub enum ButtonSize {
    /// The usual size.
    #[default]
    Regular,
    /// A small button for a row of other content.
    Compact,
}

/// Where the icon of a [`PushButton`] sits relative to its label.
#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq, Reflect)]
#[reflect(Component)]
pub enum IconPlacement {
    /// The icon is before the label.
    Left,
    /// The icon is after the label.
    #[default]
    Right,
    /// The icon is above the label.
    Top,
    /// The icon is below the label.
    Bottom,
}

impl IconPlacement {
    const fn flex_direction(self) -> FlexDirection {
        match self {
            Self::Left => FlexDirection::RowReverse,
            Self::Right => FlexDirection::Row,
            Self::Top => FlexDirection::ColumnReverse,
            Self::Bottom => FlexDirection::Column,
        }
    }
}

/// Lets a compact button grow past its height to hold a label that wraps.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct GrowsWithLabel;

/// Marks the label text of a [`PushButton`].
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
pub struct PushButtonLabel;

/// The children of a [`PushButton`], for reading.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::push_button::PushButtonRefs;
/// let _ = PushButtonRefs { label_id: Entity::PLACEHOLDER, icon_id: None };
/// ```
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
#[component(immutable)]
pub struct PushButtonRefs {
    label_id: Entity,
    icon_id: Option<Entity>,
}

impl PushButtonRefs {
    /// The label text.
    #[must_use]
    pub const fn label(&self) -> Entity {
        self.label_id
    }

    /// The icon text, if the button has an icon.
    #[must_use]
    pub const fn icon(&self) -> Option<Entity> {
        self.icon_id
    }
}

/// Marks the icon text of a [`PushButton`].
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
pub struct PushButtonIcon;

/// Disables the default hover effect of a [`PushButton`] or
/// [`ColorPushButton`](crate::color_push_button::ColorPushButton).
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
pub struct NoDefaultHover;

impl PushButton {
    /// A button with a label and an icon.
    pub fn new(label: impl Into<String>, icon: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: Some(icon.into()),
            tone: Tone::Neutral,
        }
    }

    /// A button with only a label.
    pub fn from_label(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            tone: Tone::Neutral,
        }
    }

    /// This button with `tone`.
    #[must_use]
    pub const fn with_tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(
            world,
            context.entity,
            own_node(),
            justify_content,
            align_items
        );
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let entity = context.entity;
        let Some(button) = world.get::<Self>(entity) else {
            return;
        };
        let (label, icon) = (button.label.clone(), button.icon.clone());
        let mut commands = world.commands();
        commands.queue(move |world: &mut World| {
            let Ok(mut entity_mut) = world.get_entity_mut(entity) else {
                return;
            };
            let refs = entity_mut.get::<PushButtonRefs>().copied();
            let Some(refs) = refs else {
                entity_mut.observe(toggle_on_activate);
                entity_mut.observe(handle_hover);
                let label_id = world
                    .spawn((
                        Text::new(label),
                        PushButtonLabel,
                        Pickable::IGNORE,
                        ChildOf(entity),
                    ))
                    .id();
                let icon_id = icon.map(|icon| {
                    world
                        .spawn((
                            Text::new(icon),
                            PushButtonIcon,
                            Pickable::IGNORE,
                            ChildOf(entity),
                        ))
                        .id()
                });
                world
                    .entity_mut(entity)
                    .insert(PushButtonRefs { label_id, icon_id });
                return;
            };
            set_text(world, refs.label_id, &label);
            let icon_id = match (refs.icon_id, icon) {
                (Some(icon_id), Some(icon)) => {
                    set_text(world, icon_id, &icon);
                    Some(icon_id)
                }
                (Some(icon_id), None) => {
                    world.despawn(icon_id);
                    None
                }
                (None, Some(icon)) => Some(
                    world
                        .spawn((
                            Text::new(icon),
                            PushButtonIcon,
                            Pickable::IGNORE,
                            ChildOf(entity),
                        ))
                        .id(),
                ),
                (None, None) => None,
            };
            if icon_id != refs.icon_id {
                world.entity_mut(entity).insert(PushButtonRefs {
                    label_id: refs.label_id,
                    icon_id,
                });
            }
        });
        commands.run_system_cached_with(theme_push_button, Some(entity));
    }
}

impl ButtonName for PushButton {
    fn button_name(&self) -> &str {
        &self.label
    }
}

fn set_text(world: &mut World, entity: Entity, value: &str) {
    if let Some(mut text) = world.get_mut::<Text>(entity)
        && text.0 != value
    {
        value.clone_into(&mut text.0);
    }
}

pub(crate) const fn background_for(colors: &ThemeColors, state: ButtonState) -> Color {
    let ButtonState {
        disabled,
        pressed,
        hovered,
        on,
    } = state;
    if disabled {
        colors.background_primary
    } else if pressed {
        colors.pressed_background
    } else if on {
        if hovered {
            colors.accent_subtle_hovered
        } else {
            colors.accent_subtle
        }
    } else if hovered {
        colors.hovered_item
    } else {
        colors.background_primary
    }
}

/// The color of the label and the icon.
pub(crate) const fn ink_for(colors: &ThemeColors, state: ButtonState) -> Color {
    if state.disabled {
        colors.text_disabled
    } else if state.on && !state.pressed {
        colors.accent_subtle_text
    } else {
        colors.text_primary
    }
}

const WARNING_HOVER_MIX: f32 = 0.1;

/// The colors of a [`PushButton`].
#[derive(Debug, Copy, Clone)]
pub(crate) struct Look {
    pub(crate) background: Color,
    pub(crate) ink: Color,
    pub(crate) border: Color,
}

pub(crate) fn look(colors: &ThemeColors, tone: Tone, state: ButtonState) -> Look {
    let neutral = Look {
        background: background_for(colors, state),
        ink: ink_for(colors, state),
        border: colors.border,
    };
    if state.disabled {
        return neutral;
    }
    let toned = match tone {
        Tone::Neutral => return neutral,
        Tone::Danger if state.on => Look {
            background: colors.danger,
            ink: colors.danger_text,
            border: colors.danger,
        },
        // `danger_hover_text` is too faint for text on `hovered_item`.
        Tone::Danger => Look {
            ink: colors.warning_text,
            border: colors.warning_border,
            ..neutral
        },
        Tone::Warning if state.on => Look {
            background: colors.warning_text,
            ink: colors.warning_background,
            border: colors.warning_text,
        },
        Tone::Warning => Look {
            background: if state.hovered {
                colors
                    .warning_background
                    .mix(&colors.warning_border, WARNING_HOVER_MIX)
            } else {
                colors.warning_background
            },
            ink: colors.warning_text,
            border: colors.warning_border,
        },
    };
    if state.pressed {
        Look {
            border: toned.border,
            ..neutral
        }
    } else {
        toned
    }
}

fn handle_hover(
    trigger: On<MouseEvent>,
    mut query: Query<
        (
            &PushButton,
            &mut BackgroundColor,
            &PushButtonRefs,
            Option<&ToggleState>,
            Has<Pressed>,
            &Hovered,
        ),
        (Without<InteractionDisabled>, Without<NoDefaultHover>),
    >,
    mut texts: Query<&mut TextColor, Or<(With<PushButtonLabel>, With<PushButtonIcon>)>>,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    holders: Holders,
) {
    if !changes_look(trigger.event().kind) {
        return;
    }
    if let Ok((button, mut background, refs, toggle, held, &under_mouse)) =
        query.get_mut(trigger.event().event_target())
    {
        let hovered = trigger.event().hovered_over(&hover_lock, under_mouse);
        let pressed = trigger
            .event()
            .pressed_while(holders.shows_press(trigger.event().entity, held));
        let state = ButtonState::new(false, pressed, hovered, toggle);
        let look = look(theme.colors(), button.tone, state);
        *background = BackgroundColor(look.background);
        let ink = TextColor(look.ink);
        for id in std::iter::once(refs.label_id).chain(refs.icon_id) {
            if let Ok(mut color) = texts.get_mut(id) {
                color.set_if_neq(ink);
            }
        }
    }
}

fn restyle_on_size_change(
    changed: Query<
        Entity,
        (
            With<PushButtonRefs>,
            Or<(Changed<ButtonSize>, Changed<IconPlacement>)>,
        ),
    >,
    mut commands: Commands,
) {
    for entity in &changed {
        commands.run_system_cached_with(theme_push_button, Some(entity));
    }
}

fn theme_push_button(
    button_id: In<Option<Entity>>,
    theme: Res<Theme>,
    mut buttons: Query<(
        Entity,
        &PushButton,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut BoxShadow,
        &mut Node,
        &PushButtonRefs,
        Has<InteractionDisabled>,
        Has<Pressed>,
        &Hovered,
        Has<NoDefaultHover>,
        &ButtonSize,
        &IconPlacement,
        Option<&ToggleState>,
        Has<GrowsWithLabel>,
    )>,
    mut labels: Query<
        (&mut TextColor, &mut TextFont),
        (With<PushButtonLabel>, Without<PushButtonIcon>),
    >,
    mut icons: Query<
        (&mut TextColor, &mut TextFont),
        (With<PushButtonIcon>, Without<PushButtonLabel>),
    >,
    hover_lock: Res<HoverLock>,
    holders: Holders,
) {
    for (
        entity,
        button,
        mut background_color,
        mut border_color,
        mut box_shadow,
        mut node,
        refs,
        disabled,
        pressed,
        hovered,
        no_default_hover,
        size,
        placement,
        toggle,
        grows,
    ) in one_or_all(&mut buttons, button_id.0)
    {
        let state = ButtonState::new(
            disabled,
            holders.shows_press(entity, pressed) && !no_default_hover,
            hover_lock.hovered(*hovered) && !no_default_hover,
            toggle,
        );
        let look = look(theme.colors(), button.tone, state);
        let ink = TextColor(look.ink);
        let mut wanted = node.clone();
        background_color.0 = look.background;
        border_color.set_all(look.border);
        wanted.border = UiRect::all(theme.border_thickness);
        wanted.flex_direction = placement.flex_direction();
        let compact = *size == ButtonSize::Compact;
        if compact {
            wanted.border_radius = BorderRadius::all(theme.compact_button_radius);
            *box_shadow = BoxShadow::default();
            wanted.padding = theme.compact_button_padding;
            wanted.height = theme.compact_button_height;
            if grows {
                wanted.height = Val::Auto;
                wanted.min_height = theme.compact_button_height;
                wanted.padding.top = WRAPPED_LABEL_PADDING;
                wanted.padding.bottom = WRAPPED_LABEL_PADDING;
            }
        } else {
            wanted.border_radius = BorderRadius::all(theme.control_radius);
            *box_shadow = theme.small_shadow().into();
            wanted.padding = theme.item_padding;
            wanted.height = Val::Auto;
        }
        node.set_if_neq(wanted);
        let (font_size, weight) = if compact {
            (theme.font_size_small, FontWeight::SEMIBOLD)
        } else {
            (theme.font_size_secondary, FontWeight::default())
        };

        if let Ok((mut text_color, mut text_font)) = labels.get_mut(refs.label_id) {
            text_color.set_if_neq(ink);
            text_font.set_if_neq(TextFont {
                font: theme.body_font.clone().into(),
                font_size: Theme::font_size(font_size),
                weight,
                ..default()
            });
        }

        if let Some(icon_id) = refs.icon_id
            && let Ok((mut text_color, mut text_font)) = icons.get_mut(icon_id)
        {
            text_color.set_if_neq(ink);
            text_font.set_if_neq(TextFont {
                font: theme.body_font.clone().into(),
                font_size: Theme::font_size(font_size),
                weight,
                ..default()
            });
        }
    }
}
