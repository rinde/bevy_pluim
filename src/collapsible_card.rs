//! `CollapsibleCard`: a card with a header that always shows and a body that folds toward
//! the edge the card is anchored to.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;
use bevy::ui::ComputedNode;

use crate::card::Card;
use crate::focus::{AccessibilitySync, sync_expanded};
use crate::stack_in_column;

/// How long the body takes to fold or unfold, in seconds.
pub const FOLD_DURATION_SECS: f32 = 0.18;

/// Registers the systems and observers of [`CollapsibleCard`].
#[derive(Copy, Clone, Debug)]
pub struct CollapsibleCardPlugin;

impl Plugin for CollapsibleCardPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, animate_folds)
            .add_systems(PostUpdate, sync_accessibility.in_set(AccessibilitySync));
    }
}

/// The edge of the window a [`CollapsibleCard`] is anchored to: its header stays there.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash, Reflect)]
pub enum FoldEdge {
    /// The header is on top and the body folds up into it.
    Top,
    /// The header is at the bottom and the body folds down into it.
    #[default]
    Bottom,
}

/// A card with a header and a body that folds away, animated.
///
/// The app says whether the card is `folded`; the card animates the body's height
/// between its natural height and zero over [`FOLD_DURATION_SECS`], eased, clipping the
/// body meanwhile. Changing `folded` mid-animation reverses from the current height. A
/// folded body is `Display::None`, so it takes no pointer hits and no focus; the header
/// stays interactive. [`FoldState`] tells where the card is.
///
/// Immutable: insert a new value to fold or unfold, or to change the anchor.
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::collapsible_card::CollapsibleCard;
///
/// fn edit(mut cards: Query<&mut CollapsibleCard>) {}
/// ```
#[derive(Component, Copy, Clone, Debug, Eq, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert)]
#[require(
    Card = Card,
    Node {
        flex_direction: FlexDirection::Column,
        ..default()
    },
    FoldState,
    Name::new("CollapsibleCard"),
)]
pub struct CollapsibleCard {
    /// The edge the header stays at.
    pub anchor: FoldEdge,
    /// Whether the body is requested folded.
    pub folded: bool,
}

impl CollapsibleCard {
    /// An open card anchored at `anchor`.
    #[must_use]
    pub const fn new(anchor: FoldEdge) -> Self {
        Self {
            anchor,
            folded: false,
        }
    }

    /// This card requested folded or open.
    #[must_use]
    pub const fn with_folded(mut self, folded: bool) -> Self {
        self.folded = folded;
        self
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let card = context.entity;
        stack_in_column(&mut world, card);
        let mut commands = world.commands();
        // Test for existing parts inside the command: two inserts before a flush build them once.
        commands.run_system_cached_with(spawn_missing_parts, card);
        commands.run_system_cached_with(sync_layout, card);
    }
}

/// Where a [`CollapsibleCard`]'s body is: fully open, fully folded, or moving.
#[derive(Component, Copy, Clone, Debug, Default, Eq, PartialEq, Hash, Reflect)]
#[reflect(Component)]
pub enum FoldState {
    /// The body has its natural height.
    #[default]
    Open,
    /// The body is gone: it is `Display::None`.
    Folded,
    /// The body is folding or unfolding.
    Moving,
}

/// The header and body of a [`CollapsibleCard`], set when the card is spawned.
///
/// Read-only: an app reads the entities through the getters.
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::collapsible_card::CollapsibleCardRefs;
///
/// fn edit(mut refs: Query<&mut CollapsibleCardRefs>) {}
/// ```
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
#[component(immutable)]
pub struct CollapsibleCardRefs {
    header: Entity,
    clip: Entity,
    body: Entity,
}

impl CollapsibleCardRefs {
    /// The header, always shown: spawn its contents as its children.
    #[must_use]
    pub const fn header(&self) -> Entity {
        self.header
    }

    /// The body that folds: spawn its contents as its children.
    #[must_use]
    pub const fn body(&self) -> Entity {
        self.body
    }
}

/// How far open the body is (0 folded, 1 open) and its last measured natural height.
#[derive(Component, Copy, Clone, Debug)]
struct FoldProgress {
    open: f32,
    natural: f32,
}

fn spawn_missing_parts(
    card: In<Entity>,
    cards: Query<&CollapsibleCard>,
    refs: Query<(), With<CollapsibleCardRefs>>,
    mut commands: Commands,
) {
    let card = card.0;
    let Ok(&CollapsibleCard { folded, .. }) = cards.get(card) else {
        return;
    };
    if refs.contains(card) {
        return;
    }
    let header = commands
        .spawn((
            Name::new("CollapsibleCardHeader"),
            Node {
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)),
                ..default()
            },
            ChildOf(card),
        ))
        .id();
    let body = commands
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            ..default()
        })
        .insert(Name::new("CollapsibleCardBody"))
        .id();
    let clip = commands
        .spawn((
            Name::new("CollapsibleCardClip"),
            Node {
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.0,
                overflow: Overflow::clip(),
                display: if folded { Display::None } else { Display::Flex },
                height: if folded { Val::Px(0.0) } else { Val::Auto },
                ..default()
            },
            ChildOf(card),
        ))
        .add_child(body)
        .id();
    commands.entity(card).insert((
        CollapsibleCardRefs { header, clip, body },
        FoldProgress {
            open: if folded { 0.0 } else { 1.0 },
            natural: 0.0,
        },
        if folded {
            FoldState::Folded
        } else {
            FoldState::Open
        },
    ));
}

/// Puts the clip on the side of the header the anchor says, content moving with the folding edge.
fn sync_layout(
    card: In<Entity>,
    cards: Query<(&CollapsibleCard, &CollapsibleCardRefs)>,
    mut nodes: Query<&mut Node>,
    mut commands: Commands,
) {
    let Ok((card_value, refs)) = cards.get(card.0) else {
        return;
    };
    let Ok(mut clip) = nodes.get_mut(refs.clip) else {
        return;
    };
    let justify = match card_value.anchor {
        FoldEdge::Top => JustifyContent::End,
        FoldEdge::Bottom => JustifyContent::Start,
    };
    if clip.justify_content != justify {
        clip.justify_content = justify;
    }
    let order = match card_value.anchor {
        FoldEdge::Top => [refs.header, refs.clip],
        FoldEdge::Bottom => [refs.clip, refs.header],
    };
    commands.entity(card.0).replace_children(&order);
}

fn eased(open: f32) -> f32 {
    open * open * 2.0f32.mul_add(-open, 3.0)
}

fn animate_folds(
    time: Res<Time>,
    mut cards: Query<(
        &CollapsibleCard,
        &CollapsibleCardRefs,
        &mut FoldProgress,
        &mut FoldState,
    )>,
    mut nodes: Query<&mut Node>,
    computed: Query<&ComputedNode>,
) {
    let step = time.delta_secs() / FOLD_DURATION_SECS;
    for (card, refs, mut progress, mut state) in &mut cards {
        let settled = if card.folded {
            progress.open <= 0.0
        } else {
            progress.open >= 1.0
        };
        let resting = if card.folded {
            FoldState::Folded
        } else {
            FoldState::Open
        };
        if settled {
            if *state != resting {
                state.set_if_neq(resting);
            }
            continue;
        }
        let Ok(mut clip) = nodes.get_mut(refs.clip) else {
            continue;
        };
        if clip.display != Display::None
            && let Ok(body) = computed.get(refs.body)
        {
            let natural = body.size.y * body.inverse_scale_factor;
            if natural > 0.0 && (progress.natural - natural).abs() > f32::EPSILON {
                progress.natural = natural;
            }
        }
        if clip.display == Display::None {
            clip.display = Display::Flex;
            clip.height = Val::Px(0.0);
            if progress.natural <= 0.0 {
                // The body has no layout yet: wait one frame to measure it.
                state.set_if_neq(FoldState::Moving);
                continue;
            }
        }
        let (open, done) = if card.folded {
            let open = (progress.open - step).max(0.0);
            (open, open <= 0.0)
        } else {
            let open = (progress.open + step).min(1.0);
            (open, open >= 1.0)
        };
        progress.open = open;
        let (display, height) = if !done {
            (Display::Flex, Val::Px(eased(open) * progress.natural))
        } else if card.folded {
            (Display::None, Val::Px(0.0))
        } else {
            (Display::Flex, Val::Auto)
        };
        if clip.display != display {
            clip.display = display;
        }
        if clip.height != height {
            clip.height = height;
        }
        state.set_if_neq(if done { resting } else { FoldState::Moving });
    }
}

fn sync_accessibility(
    mut cards: Query<
        (&CollapsibleCard, &mut AccessibilityNode),
        Or<(Changed<CollapsibleCard>, Changed<AccessibilityNode>)>,
    >,
) {
    for (card, mut node) in &mut cards {
        crate::focus::sync_role(&mut node, Role::Group);
        sync_expanded(&mut node, !card.folded);
    }
}
