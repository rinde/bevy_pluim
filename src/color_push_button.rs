//! `ColorPushButton`: a button showing a color square.

use bevy::a11y::AccessibilityNode;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::Button;
use itertools::Either;

use crate::color_palette_combo::ColorPaletteComboButton;
use crate::focus::{AccessibilitySync, TabStop, sync_label};
use crate::push_button::NoDefaultHover;
use crate::tailwind::color_name;
use crate::theme::{Theme, ThemeColors};
use crate::{MouseEvent, MouseKind};

/// Registers the systems and observers of [`ColorPushButton`].
#[derive(Debug, Copy, Clone)]
pub struct ColorPushButtonPlugin;

impl Plugin for ColorPushButtonPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                (|| None::<Entity>)
                    .pipe(theme_color_push_buttons)
                    .run_if(resource_changed::<Theme>),
                restyle_on_marker_change,
            ),
        )
        .add_systems(PostUpdate, sync_accessibility.in_set(AccessibilitySync));
    }
}

/// A button that shows a color square instead of a label.
///
/// Its accessible name is the Tailwind name of its color, else its hex. Observe
/// [`Activate`](bevy::ui_widgets::Activate) to react.
///
/// The component is immutable; insert a new value to change the color:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::color_push_button::ColorPushButton;
/// fn edit(mut buttons: Query<&mut ColorPushButton>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert)]
#[require(BoxShadow::default(),
    Node{
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..default()
    },
    Name::new("ColorPushButton"),
    Button,
    Hovered,
    TabStop,
)]
pub struct ColorPushButton {
    /// The color of the square.
    pub color: Color,
}

/// Marks the color square of a [`ColorPushButton`].
#[derive(Component, Clone, Copy, Debug, Reflect)]
#[reflect(Component)]
pub struct ColorSquare;

/// The color square of a [`ColorPushButton`], for reading.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::color_push_button::ColorSquareRef;
/// let _ = ColorSquareRef(Entity::PLACEHOLDER);
/// ```
#[derive(Component, Clone, Copy, Debug)]
#[component(immutable)]
pub struct ColorSquareRef(Entity);

impl ColorSquareRef {
    /// The color square.
    #[must_use]
    pub const fn entity(&self) -> Entity {
        self.0
    }
}

const SQUARE_SIZE: f32 = 25.0;

impl ColorPushButton {
    /// A button showing `color`.
    pub fn new(color: impl Into<Color>) -> Self {
        Self {
            color: color.into(),
        }
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let entity = context.entity;
        let mut commands = world.commands();
        commands.queue(move |world: &mut World| {
            let Ok(mut entity_mut) = world.get_entity_mut(entity) else {
                return;
            };
            if entity_mut.contains::<ColorSquareRef>() {
                return;
            }
            entity_mut.observe(handle_hover);
            let square = world
                .spawn((
                    Node {
                        width: Val::Px(SQUARE_SIZE),
                        height: Val::Px(SQUARE_SIZE),
                        ..default()
                    },
                    BackgroundColor::default(),
                    ColorSquare,
                    Pickable::IGNORE,
                    ChildOf(entity),
                ))
                .id();
            world.entity_mut(entity).insert(ColorSquareRef(square));
        });
        commands.run_system_cached_with(theme_color_push_buttons, Some(entity));
    }
}

const fn background_for(
    colors: &ThemeColors,
    disabled: bool,
    pressed: bool,
    hovered: bool,
) -> Color {
    if disabled {
        colors.background_primary
    } else if pressed {
        colors.selected_hovered_item
    } else if hovered {
        colors.hovered_item
    } else {
        colors.background_primary
    }
}

fn handle_hover(
    trigger: On<MouseEvent>,
    mut buttons: Query<
        &mut BackgroundColor,
        (Without<InteractionDisabled>, Without<NoDefaultHover>),
    >,
    theme: Res<Theme>,
) {
    // A `Drag` can arrive after `Out`; only the over, press, release and out events set hover.
    if matches!(
        trigger.event().kind,
        MouseKind::Click(_) | MouseKind::Drag { .. }
    ) {
        return;
    }
    if let Ok(mut background) = buttons.get_mut(trigger.event().event_target()) {
        background.0 = background_for(
            theme.colors(),
            false,
            trigger.event().pressed(),
            trigger.event().hovered(),
        );
    }
}

/// Skips the button of a palette combo: it is a combo box.
fn sync_accessibility(
    mut buttons: Query<
        (&ColorPushButton, &mut AccessibilityNode),
        (
            Without<ColorPaletteComboButton>,
            Or<(Changed<AccessibilityNode>, Changed<ColorPushButton>)>,
        ),
    >,
) {
    for (button, mut node) in &mut buttons {
        sync_label(&mut node, &color_name(button.color));
    }
}

fn restyle_on_marker_change(
    added: Query<
        Entity,
        (
            With<ColorPushButton>,
            Or<(Added<InteractionDisabled>, Added<NoDefaultHover>)>,
        ),
    >,
    mut enabled: RemovedComponents<InteractionDisabled>,
    mut hovering: RemovedComponents<NoDefaultHover>,
    buttons: Query<(), With<ColorPushButton>>,
    mut commands: Commands,
) {
    for entity in added.iter().chain(
        enabled
            .read()
            .chain(hovering.read())
            .filter(|e| buttons.contains(*e)),
    ) {
        commands.run_system_cached_with(theme_color_push_buttons, Some(entity));
    }
}

fn theme_color_push_buttons(
    button_id: In<Option<Entity>>,
    theme: Res<Theme>,
    mut buttons: Query<(
        &ColorPushButton,
        &ColorSquareRef,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut BoxShadow,
        &mut Node,
        Has<InteractionDisabled>,
        Has<Pressed>,
        &Hovered,
        Has<NoDefaultHover>,
    )>,
    mut squares: Query<
        (&mut Node, &mut BorderColor, &mut BackgroundColor),
        (With<ColorSquare>, Without<ColorPushButton>),
    >,
) {
    let it = if let Some(button_id) = button_id.as_ref() {
        Either::Left(buttons.get_mut(*button_id).into_iter())
    } else {
        Either::Right(buttons.iter_mut())
    };
    for (
        button,
        ColorSquareRef(square_ref),
        mut background_color,
        mut border_color,
        mut box_shadow,
        mut node,
        disabled,
        pressed,
        hovered,
        no_default_hover,
    ) in it
    {
        background_color.0 = background_for(
            theme.colors(),
            disabled,
            pressed && !no_default_hover,
            hovered.get() && !no_default_hover,
        );
        border_color.set_all(if disabled {
            theme.colors().text_disabled
        } else {
            theme.colors().border
        });
        node.border_radius = BorderRadius::all(theme.control_radius);
        *box_shadow = theme.small_shadow().into();
        node.border = UiRect::all(theme.border_thickness);
        node.padding = theme.color_button_padding;

        let Ok((mut square_node, mut square_border_color, mut square_color)) =
            squares.get_mut(*square_ref)
        else {
            continue;
        };

        square_color.set_if_neq(BackgroundColor(button.color));
        if button.color.luminance() < 0.5 {
            square_border_color.set_all(button.color.lighter(0.1));
        } else {
            square_border_color.set_all(button.color.darker(0.1));
        }

        square_node.border = UiRect::all(Val::Px(1.0));
        square_node.border_radius = BorderRadius::all(Val::Px(5.0));
    }
}
