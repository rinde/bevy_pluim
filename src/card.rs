//! `Card`: a themed background, border, radius and shadow on a node.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;
use itertools::Either;

use crate::theme::Theme;
use crate::toast::Toast;

/// Registers the systems and observers of [`Card`].
#[derive(Copy, Clone, Debug)]
pub struct CardPlugin;

impl Plugin for CardPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (|| None::<Entity>)
                .pipe(theme_cards)
                .run_if(resource_changed::<Theme>),
        );
    }
}

/// A node with a themed background, border, corner radius and shadow.
#[derive(Component, Copy, Clone, Debug, Reflect)]
#[reflect(Component)]
#[require(
    BoxShadow::default(),
    Node::default(),
    AccessibilityNode = AccessibilityNode::from(accesskit::Node::new(Role::Group)),
)]
#[component(on_insert=Self::on_insert)]
pub struct Card;

impl Card {
    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(theme_cards, Some(context.entity));
    }
}

fn theme_cards(
    card: In<Option<Entity>>,
    theme: Res<Theme>,
    mut cards: Query<
        (
            &mut Node,
            &mut BackgroundColor,
            &mut BorderColor,
            &mut BoxShadow,
            Has<Toast>,
        ),
        With<Card>,
    >,
) {
    let iter = if let Some(card) = card.0 {
        Either::Left(cards.get_mut(card).into_iter())
    } else {
        Either::Right(cards.into_iter())
    };

    for (mut node, mut background_color, mut border_color, mut box_shadow, is_toast) in iter {
        let mut wanted = node.clone();
        wanted.border = UiRect::all(theme.border_thickness);
        wanted.border_radius = BorderRadius::all(theme.panel_radius);
        node.set_if_neq(wanted);
        background_color.0 = theme.colors().background_primary;
        // A toast's tone colors its border; writing it here too would race that.
        if !is_toast {
            border_color.set_all(theme.colors().border);
        }
        *box_shadow = theme.large_shadow().into();
    }
}
