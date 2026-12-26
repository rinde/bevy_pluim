//! `IconButton`: a borderless button showing only an icon, with an accessible name.

use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::{Activate, Button};

use crate::button::{
    ButtonName, ButtonState, changes_look, restyle_on, restyle_on_release, sync_toggle_buttons,
};
use crate::focus::{AccessibilitySync, TabStop};
use crate::icon::{Icon, IconColor};
use crate::primary_press::Holders;
use crate::push_button::background_for;
use crate::theme::{Theme, ThemeColors, one_or_all};
use crate::tooltip::Tooltip;
use crate::{HoverLock, MouseEvent};

/// Registers the systems and observers of [`IconButton`].
#[derive(Copy, Clone, Debug)]
pub struct IconButtonPlugin;

impl Plugin for IconButtonPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (|| None::<Entity>)
                .pipe(theme_icon_buttons)
                .run_if(resource_changed::<Theme>),
        )
        .add_systems(
            PostUpdate,
            // Bevy clears the label of a button without text.
            sync_toggle_buttons::<IconButton, ()>.in_set(AccessibilitySync),
        );
        restyle_on::<IconButton, InteractionDisabled, _>(app, theme_icon_buttons);
        restyle_on::<IconButton, ToggleState, _>(app, theme_icon_buttons);
        restyle_on_release::<With<IconButton>>(app, |commands, button| {
            commands.run_system_cached_with(theme_icon_buttons, Some(button));
        });
    }
}

/// What an [`IconButton`], a [`PushButton`](crate::push_button::PushButton) or a
/// [`Tool`](crate::toolbar::Tool) means; picks its colors.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Reflect)]
pub enum Tone {
    /// The ordinary colors.
    #[default]
    Neutral,
    /// A warning: the warning background, border and text.
    Warning,
    /// A dangerous action: a danger color, and the danger fill when on.
    Danger,
}

/// The sizes of an [`IconButton`].
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Reflect)]
pub enum IconButtonSize {
    /// A 44 px button with a 22 px icon.
    #[default]
    Regular,
    /// A 30 px button with a 16 px icon.
    Small,
    /// A 54 px button with a 24 px icon.
    Large,
}

impl IconButtonSize {
    /// The side of the square button, in logical pixels.
    #[must_use]
    pub const fn button_px(self) -> f32 {
        match self {
            Self::Regular => 44.0,
            Self::Small => 30.0,
            Self::Large => 54.0,
        }
    }

    /// The side of the square icon, in logical pixels.
    #[must_use]
    pub const fn icon_px(self) -> f32 {
        match self {
            Self::Regular => 22.0,
            Self::Small => 16.0,
            Self::Large => 24.0,
        }
    }
}

fn own_node() -> Node {
    Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

/// A button that shows an [`Icon`] and nothing else; `name` is its accessible name and tooltip.
///
/// Observe [`Activate`] to react.
///
/// The component is immutable; insert a new value to change it:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::icon_button::IconButton;
/// fn edit(mut buttons: Query<&mut IconButton>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Clone, Debug, PartialEq, Eq, Reflect, FromTemplate)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert, on_add = Self::on_add)]
#[require(
    Node = own_node(),
    BackgroundColor::default(),
    BorderColor::default(),
    BoxShadow::default(),
    Name::new("IconButton"),
    Button,
    Hovered,
    TabStop,
)]
pub struct IconButton {
    /// The icon image, white on transparent (see [`Icon`]).
    pub icon: Handle<Image>,
    /// The accessible name of the button.
    pub name: String,
    /// The size of the button.
    pub size: IconButtonSize,
    /// What the button means; picks its colors.
    pub tone: Tone,
}

impl ButtonName for IconButton {
    fn button_name(&self) -> &str {
        &self.name
    }
}

/// Whether a toggle [`IconButton`] is on. Inserting it makes the button a toggle; an
/// [`Activate`] inserts the flipped value.
#[derive(Component, Copy, Clone, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct ToggleState(pub bool);

#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
struct ToggleBarRef(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct ToggleBar;

const BAR_HEIGHT_PX: f32 = 2.0;

/// The [`Icon`] child of an [`IconButton`], for reading.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::icon_button::IconButtonRefs;
/// let _ = IconButtonRefs { icon_id: Entity::PLACEHOLDER };
/// ```
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
#[component(immutable)]
pub struct IconButtonRefs {
    icon_id: Entity,
}

impl IconButtonRefs {
    /// The icon.
    #[must_use]
    pub const fn icon(&self) -> Entity {
        self.icon_id
    }
}

impl IconButton {
    /// A button of `size` showing `icon`, named `name` for assistive tech.
    pub fn new(icon: Handle<Image>, name: impl Into<String>, size: IconButtonSize) -> Self {
        Self {
            icon,
            name: name.into(),
            size,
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
        world.commands().queue(move |world: &mut World| {
            let Ok(mut entity_mut) = world.get_entity_mut(entity) else {
                return;
            };
            if entity_mut.contains::<IconButtonRefs>() {
                return;
            }
            entity_mut.observe(handle_hover);
            entity_mut.observe(toggle_on_activate);
            let icon_id = world
                .spawn((
                    Icon::bundle(Handle::default(), 0.0),
                    Pickable::IGNORE,
                    ChildOf(entity),
                ))
                .id();
            world.entity_mut(entity).insert(IconButtonRefs { icon_id });
        });
        if let Some(button) = world.get::<Self>(entity) {
            let tooltip = Tooltip::new(button.name.clone());
            world.commands().entity(entity).insert(tooltip);
        }
        world
            .commands()
            .run_system_cached_with(theme_icon_buttons, Some(entity));
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct Look {
    pub(crate) background: Color,
    border: Option<Color>,
    pub(crate) icon: IconColor,
    bar: Option<(Color, f32)>,
}

const WARNING_BAR_HEIGHT_PX: f32 = 3.0;
const WARNING_BRIGHTEN: f32 = 0.25;

pub(crate) fn look(
    colors: &ThemeColors,
    tone: Tone,
    size: IconButtonSize,
    state: ButtonState,
) -> Look {
    let ButtonState {
        disabled,
        pressed,
        hovered,
        on,
    } = state;
    if disabled {
        return Look {
            background: colors.background_primary,
            border: None,
            icon: IconColor::TextDisabled,
            bar: None,
        };
    }
    match tone {
        Tone::Warning => {
            let background = if hovered || pressed || on {
                colors
                    .warning_background
                    .mix(&colors.warning_border, WARNING_BRIGHTEN)
            } else {
                colors.warning_background
            };
            Look {
                background,
                border: Some(colors.warning_border),
                icon: IconColor::WarningText,
                bar: on.then_some((colors.warning_border, WARNING_BAR_HEIGHT_PX)),
            }
        }
        Tone::Danger if on => Look {
            background: colors.danger,
            border: None,
            icon: IconColor::DangerText,
            bar: None,
        },
        Tone::Danger | Tone::Neutral => {
            // The pressed fill is too dark for the colored and secondary inks.
            let icon = if pressed {
                IconColor::TextPrimary
            } else if on {
                IconColor::AccentSubtleText
            } else if tone == Tone::Danger && hovered {
                IconColor::DangerHoverText
            } else if size == IconButtonSize::Small && !hovered {
                IconColor::TextSecondary
            } else {
                IconColor::TextPrimary
            };
            Look {
                background: background_for(colors, state),
                border: None,
                icon,
                bar: (on && tone == Tone::Neutral)
                    .then_some((colors.accent_subtle_bar, BAR_HEIGHT_PX)),
            }
        }
    }
}

pub(crate) fn toggle_on_activate(
    trigger: On<Activate>,
    states: Query<&ToggleState, Without<InteractionDisabled>>,
    mut commands: Commands,
) {
    let target = trigger.event().event_target();
    if let Ok(state) = states.get(target) {
        commands.entity(target).insert(ToggleState(!state.0));
    }
}

fn handle_hover(
    trigger: On<MouseEvent>,
    mut buttons: Query<
        (
            &IconButton,
            &IconButtonRefs,
            &mut BackgroundColor,
            &mut BorderColor,
            Option<&ToggleState>,
            Has<Pressed>,
            &Hovered,
        ),
        Without<InteractionDisabled>,
    >,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    holders: Holders,
    mut commands: Commands,
) {
    if !changes_look(trigger.event().kind) {
        return;
    }
    let target = trigger.event().event_target();
    if let Ok((button, refs, mut background, mut border, toggle, held, &under_mouse)) =
        buttons.get_mut(target)
    {
        let hovered = trigger.event().hovered_over(&hover_lock, under_mouse);
        let pressed = trigger
            .event()
            .pressed_while(holders.shows_press(target, held));
        let state = ButtonState::new(false, pressed, hovered, toggle);
        let look = look(theme.colors(), button.tone, button.size, state);
        *background = BackgroundColor(look.background);
        border.set_all(look.border.unwrap_or(Color::NONE));
        commands
            .entity(refs.icon_id)
            .insert(Icon { color: look.icon });
    }
}

fn theme_icon_buttons(
    button_id: In<Option<Entity>>,
    theme: Res<Theme>,
    mut buttons: Query<(
        Entity,
        &IconButton,
        &IconButtonRefs,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut BoxShadow,
        &mut Node,
        Has<InteractionDisabled>,
        Has<Pressed>,
        &Hovered,
        Option<&ToggleState>,
        Option<&ToggleBarRef>,
    )>,
    mut bars: Query<(&mut Node, &mut BackgroundColor), (With<ToggleBar>, Without<IconButton>)>,
    icons: Query<(&Icon, &ImageNode, &Node), (Without<IconButton>, Without<ToggleBar>)>,
    mut commands: Commands,
    hover_lock: Res<HoverLock>,
    holders: Holders,
) {
    for (
        entity,
        button,
        refs,
        mut background,
        mut border,
        mut shadow,
        mut node,
        disabled,
        pressed,
        hovered,
        toggle,
        bar,
    ) in one_or_all(&mut buttons, button_id.0)
    {
        let state = ButtonState::new(
            disabled,
            holders.shows_press(entity, pressed),
            hover_lock.hovered(*hovered),
            toggle,
        );
        let Look {
            background: color,
            border: border_color,
            icon: icon_color,
            bar: bar_look,
        } = look(theme.colors(), button.tone, button.size, state);
        background.0 = color;
        border.set_all(border_color.unwrap_or(Color::NONE));
        let mut wanted = node.clone();
        wanted.border = if border_color.is_some() {
            UiRect::all(theme.border_thickness)
        } else {
            UiRect::ZERO
        };
        *shadow = if button.tone == Tone::Warning {
            BoxShadow::from(theme.large_shadow())
        } else {
            BoxShadow::default()
        };
        wanted.width = Val::Px(button.size.button_px());
        wanted.height = Val::Px(button.size.button_px());
        wanted.border_radius = BorderRadius::all(theme.control_radius);
        node.set_if_neq(wanted);

        if toggle.is_some() || bar.is_some() {
            // Inset by the radius so the bar stays on the straight part of the edge.
            let bar_node = Node {
                position_type: PositionType::Absolute,
                left: theme.control_radius,
                right: theme.control_radius,
                bottom: Val::Px(0.0),
                height: Val::Px(bar_look.map_or(BAR_HEIGHT_PX, |(_, height)| height)),
                display: if bar_look.is_some() {
                    Display::Flex
                } else {
                    Display::None
                },
                ..default()
            };
            let bar_color = BackgroundColor(
                bar_look.map_or_else(|| theme.colors().accent_subtle_bar, |(color, _)| color),
            );
            match bar.and_then(|b| bars.get_mut(b.0).ok()) {
                Some((mut n, mut c)) => {
                    n.set_if_neq(bar_node);
                    c.set_if_neq(bar_color);
                }
                None if bar.is_none() => {
                    let id = commands
                        .spawn((
                            ToggleBar,
                            Name::new("ToggleBar"),
                            bar_node,
                            bar_color,
                            Pickable::IGNORE,
                            ChildOf(entity),
                        ))
                        .id();
                    commands.entity(entity).insert(ToggleBarRef(id));
                }
                None => {}
            }
        }

        let Ok((icon, image, icon_node)) = icons.get(refs.icon_id) else {
            continue;
        };
        let side = Val::Px(button.size.icon_px());
        if image.image != button.icon || icon_node.width != side || icon_node.height != side {
            commands
                .entity(refs.icon_id)
                .insert(Icon::bundle_with_color(
                    button.icon.clone(),
                    button.size.icon_px(),
                    icon_color,
                ));
        } else if icon.color != icon_color {
            commands
                .entity(refs.icon_id)
                .insert(Icon { color: icon_color });
        }
    }
}
