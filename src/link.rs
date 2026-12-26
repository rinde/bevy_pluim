//! `Link`: a clickable text that is disabled by [`InteractionDisabled`].

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::Button;

use crate::button::{ButtonState, changes_look, restyle_on, restyle_on_release, sync_button};
use crate::focus::{AccessibilitySync, TabStop, sync_role};
use crate::primary_press::Holders;
use crate::theme::{Theme, ThemeColors, one_or_all};
use crate::{HoverLock, MouseEvent};

/// Registers the systems and observers of [`Link`].
#[derive(Debug, Copy, Clone)]
pub struct LinkPlugin;

impl Plugin for LinkPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (|| None::<Entity>)
                .pipe(theme_link)
                .run_if(resource_changed::<Theme>),
        )
        .add_systems(PostUpdate, sync_accessibility.in_set(AccessibilitySync));
        restyle_on::<Link, InteractionDisabled, _>(app, theme_link);
        restyle_on_release::<With<Link>>(app, |commands, link| {
            commands.run_system_cached_with(theme_link, Some(link));
        });
    }
}

fn own_node() -> Node {
    Node {
        align_self: AlignSelf::Center,
        justify_self: JustifySelf::Center,
        margin: UiRect::all(Val::Px(4.0)),
        padding: UiRect::all(Val::Px(4.0)),
        border_radius: BorderRadius::all(Val::Px(4.0)),
        ..default()
    }
}

/// Clickable text: a [`bevy::ui_widgets::Button`] with [`Role::Link`]. Disable it with
/// [`InteractionDisabled`].
///
/// The component is immutable; insert a new value to change it:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::link::Link;
/// fn edit(mut links: Query<&mut Link>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Clone, Debug, Eq, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert, on_add = Self::on_add)]
#[require(BoxShadow::default(),
    Node = own_node(),
    Name::new("Link"),
    Button,
    Hovered,
    TabStop,
)]
pub struct Link {
    label: String,
}

#[derive(Component, Clone, Debug, Copy)]
struct LinkText;

impl Link {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(world, context.entity, own_node(), padding, border_radius);
    }

    /// A link showing `label`.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
        }
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let entity = context.entity;
        let Some(link) = world.get::<Self>(entity) else {
            return;
        };
        let label = link.label.clone();
        let mut commands = world.commands();
        commands.queue(move |world: &mut World| {
            let existing = world.get::<Children>(entity).and_then(|children| {
                children
                    .iter()
                    .find(|child| world.get::<LinkText>(*child).is_some())
            });
            if let Some(text_id) = existing {
                if let Some(mut text) = world.get_mut::<Text>(text_id)
                    && text.0 != label
                {
                    text.0 = label;
                }
            } else if let Ok(mut entity_mut) = world.get_entity_mut(entity) {
                entity_mut.observe(handle_hover);
                world.spawn((
                    Text::new(label),
                    LinkText,
                    Pickable::IGNORE,
                    ChildOf(entity),
                ));
            }
        });
        commands.run_system_cached_with(theme_link, Some(entity));
    }
}

/// Runs after Bevy makes a node a button again when its `Button` changes.
fn sync_accessibility(
    mut links: Query<
        (&Link, &mut AccessibilityNode),
        Or<(Changed<AccessibilityNode>, Changed<Link>)>,
    >,
) {
    for (link, mut node) in &mut links {
        sync_role(&mut node, Role::Link);
        sync_button(&mut node, &link.label, None);
    }
}

const fn colors_for(colors: &ThemeColors, state: ButtonState) -> (Color, Color) {
    let ButtonState {
        disabled,
        pressed,
        hovered,
        on: _,
    } = state;
    if disabled {
        (colors.background_primary, colors.text_primary)
    } else if pressed {
        (colors.background_secondary, colors.link_selected)
    } else if hovered {
        (colors.background_secondary, colors.link)
    } else {
        (colors.background_primary, colors.link)
    }
}

fn handle_hover(
    trigger: On<MouseEvent>,
    mut links: Query<
        (&mut BackgroundColor, &Children, Has<Pressed>, &Hovered),
        Without<InteractionDisabled>,
    >,
    mut link_texts: Query<&mut TextColor, With<LinkText>>,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    holders: Holders,
) {
    if !changes_look(trigger.event().kind) {
        return;
    }
    let Ok((mut link_bg, children, held, &under_mouse)) =
        links.get_mut(trigger.event().event_target())
    else {
        return;
    };
    let (bg_color, link_color) = colors_for(
        theme.colors(),
        ButtonState::new(
            false,
            trigger
                .event()
                .pressed_while(holders.shows_press(trigger.event().entity, held)),
            trigger.event().hovered_over(&hover_lock, under_mouse),
            None,
        ),
    );
    *link_bg = BackgroundColor(bg_color);

    let Some(text_id) = children.iter().find(|child| link_texts.contains(*child)) else {
        return;
    };
    let Ok(mut text_color) = link_texts.get_mut(text_id) else {
        return;
    };
    text_color.set_if_neq(TextColor(link_color));
}

fn theme_link(
    link_id: In<Option<Entity>>,
    theme: Res<Theme>,
    mut links: Query<
        (
            Entity,
            &mut BackgroundColor,
            &Children,
            Has<InteractionDisabled>,
            Has<Pressed>,
            &Hovered,
        ),
        With<Link>,
    >,
    mut link_texts: Query<(&mut TextColor, &mut TextFont), With<LinkText>>,
    hover_lock: Res<HoverLock>,
    holders: Holders,
) {
    for (entity, mut link_bg, children, interaction_disabled, pressed, hovered) in
        one_or_all(&mut links, link_id.0)
    {
        let (bg_color, link_color) = colors_for(
            theme.colors(),
            ButtonState::new(
                interaction_disabled,
                holders.shows_press(entity, pressed),
                hover_lock.hovered(*hovered),
                None,
            ),
        );
        link_bg.0 = bg_color;
        let Some(text_id) = children.iter().find(|child| link_texts.contains(*child)) else {
            continue;
        };
        let Ok((mut text_color, mut text_font)) = link_texts.get_mut(text_id) else {
            continue;
        };
        let face = theme.body_font.clone().into();
        if text_font.font != face {
            text_font.font = face;
        }
        let size = Theme::font_size(theme.font_size_body);
        if text_font.font_size != size {
            text_font.font_size = size;
        }
        text_color.set_if_neq(TextColor(link_color));
    }
}
