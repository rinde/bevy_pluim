//! `ProgressBar`: a track with a fill that shows how far a task is.

use accesskit::{Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;
use bevy::ui::{UiSystems, UiTransform, Val2};
use itertools::Either;

use crate::focus::{AccessibilitySync, sync_label};
use crate::theme::Theme;

/// The width of a bar whose `Node` leaves it `Auto`, in logical pixels.
pub const DEFAULT_WIDTH_PX: f32 = 200.0;

const HEIGHT_PX: f32 = 6.0;
/// The share of the track that the moving piece covers.
const PIECE_PERCENT: f32 = 30.0;
/// The time the moving piece takes from one end to the other.
const SWEEP_SECS: f32 = 1.0;

/// Registers the systems of [`ProgressBar`].
#[derive(Copy, Clone, Debug)]
pub struct ProgressBarPlugin;

impl Plugin for ProgressBarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (|| None::<Entity>)
                .pipe(theme_progress_bars)
                .run_if(resource_changed::<Theme>),
        )
        .add_systems(
            PostUpdate,
            (
                (show_progress, slide_pieces)
                    .chain()
                    .before(UiSystems::Layout),
                sync_accessibility.in_set(AccessibilitySync),
            ),
        );
    }
}

fn own_node() -> Node {
    Node {
        width: Val::Px(DEFAULT_WIDTH_PX),
        height: Val::Px(HEIGHT_PX),
        border_radius: BorderRadius::MAX,
        flex_shrink: 0.0,
        ..default()
    }
}

/// A bar that shows how far a task is, as its [`Progress`] says. It takes no input.
///
/// Immutable: insert a new value to rename it. It cannot be queried mutably:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::progress_bar::ProgressBar;
/// fn edit(mut widgets: Query<&mut ProgressBar>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Clone, Debug, Reflect)]
#[reflect(Component)]
#[component(immutable, on_add = Self::on_add, on_insert = Self::on_insert)]
#[require(
    Progress,
    Name::new("ProgressBar"),
    Node = own_node(),
    BackgroundColor,
    AccessibilityNode::from(AccessNode::new(Role::ProgressIndicator)),
    Pickable {
        should_block_lower: false,
        ..default()
    },
)]
pub struct ProgressBar {
    /// The name for screen readers.
    pub name: String,
}

impl ProgressBar {
    /// A bar that screen readers call `name`.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(
            world,
            context.entity,
            own_node(),
            width,
            height,
            border_radius,
            flex_shrink
        );
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let entity = context.entity;
        // Look for the fill in a command: a hook runs before an earlier batched insert has built.
        world.commands().queue(move |world: &mut World| {
            let Ok(mut bar) = world.get_entity_mut(entity) else {
                return;
            };
            if !bar.contains::<Self>() || bar.contains::<ProgressBarRefs>() {
                return;
            }
            let fill = bar.world_scope(|world| {
                world
                    .spawn((
                        Name::new("ProgressFill"),
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            top: Val::Px(0.0),
                            bottom: Val::Px(0.0),
                            width: Val::Percent(0.0),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor::default(),
                        UiTransform::default(),
                        Pickable::IGNORE,
                        ChildOf(entity),
                    ))
                    .id()
            });
            bar.insert(ProgressBarRefs { fill });
            if let Err(error) = world.run_system_cached_with(theme_progress_bars, Some(entity)) {
                error!("cannot theme a progress bar: {error}");
            }
        });
    }
}

/// How far the task of a [`ProgressBar`] is.
#[derive(Component, Copy, Clone, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub enum Progress {
    /// The part that is done, from 0 to 1.
    Done(f32),
    /// The length of the task is unknown: a piece of the track moves from side to side.
    Unknown,
}

impl Default for Progress {
    fn default() -> Self {
        Self::Done(0.0)
    }
}

impl Progress {
    /// The part that is done as the bar shows it: within 0 to 1, with 0 for a value that is not a
    /// number, and `None` for [`Progress::Unknown`].
    #[must_use]
    pub const fn fraction(self) -> Option<f32> {
        match self {
            Self::Done(value) if value.is_nan() => Some(0.0),
            Self::Done(value) => Some(value.clamp(0.0, 1.0)),
            Self::Unknown => None,
        }
    }
}

/// The parts of a [`ProgressBar`], for reading.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::progress_bar::ProgressBarRefs;
/// let _ = ProgressBarRefs { fill: Entity::PLACEHOLDER };
/// ```
#[derive(Component, Copy, Clone, Debug, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct ProgressBarRefs {
    fill: Entity,
}

impl ProgressBarRefs {
    /// The fill, which is the moving piece while the length is unknown.
    #[must_use]
    pub const fn fill(&self) -> Entity {
        self.fill
    }
}

/// Marks the fill of a bar of unknown length.
#[derive(Component)]
struct Sliding;

fn show_progress(
    bars: Query<(&Progress, &ProgressBarRefs), Or<(Changed<Progress>, Changed<ProgressBarRefs>)>>,
    mut fills: Query<(&mut Node, &mut UiTransform, Has<Sliding>)>,
    mut commands: Commands,
) {
    for (progress, refs) in &bars {
        let Ok((mut node, mut transform, sliding)) = fills.get_mut(refs.fill) else {
            continue;
        };
        let fraction = progress.fraction();
        let width = Val::Percent(fraction.map_or(PIECE_PERCENT, |done| done * 100.0));
        if node.width != width {
            node.width = width;
        }
        if fraction.is_none() && !sliding {
            commands.entity(refs.fill).insert(Sliding);
        } else if fraction.is_some() {
            transform.set_if_neq(UiTransform::default());
            if sliding {
                commands.entity(refs.fill).remove::<Sliding>();
            }
        }
    }
}

/// Slide through `UiTransform` only: writing the `Node` every frame dirties layout.
fn slide_pieces(time: Res<Time>, mut pieces: Query<&mut UiTransform, With<Sliding>>) {
    let phase = time.elapsed_secs_wrapped() / SWEEP_SECS * std::f32::consts::PI;
    // A translation in percent is relative to the piece, not to the track.
    let travel = (100.0 - PIECE_PERCENT) / PIECE_PERCENT * 100.0;
    let offset = 0.5f32.mul_add(-phase.cos(), 0.5) * travel;
    let translation = Val2::new(Val::Percent(offset), Val::ZERO);
    for mut transform in &mut pieces {
        if transform.translation != translation {
            transform.translation = translation;
        }
    }
}

fn theme_progress_bars(
    bar: In<Option<Entity>>,
    theme: Res<Theme>,
    bars: Query<(Entity, &ProgressBarRefs), With<ProgressBar>>,
    mut backgrounds: Query<&mut BackgroundColor>,
) {
    let iter = bar.as_ref().map_or_else(
        || Either::Right(bars.iter()),
        |bar| Either::Left(bars.get(*bar).into_iter()),
    );

    let colors = theme.colors();
    for (bar, refs) in iter {
        for (part, color) in [(bar, colors.slider_track), (refs.fill, colors.accent)] {
            if let Ok(mut background) = backgrounds.get_mut(part) {
                background.set_if_neq(BackgroundColor(color));
            }
        }
    }
}

fn sync_accessibility(
    mut bars: Query<
        (&ProgressBar, &Progress, &mut AccessibilityNode),
        Or<(Changed<ProgressBar>, Changed<Progress>)>,
    >,
) {
    for (bar, progress, mut node) in &mut bars {
        sync_label(&mut node, &bar.name);
        let value = progress.fraction().map(f64::from);
        if node.numeric_value() == value {
            continue;
        }
        if let Some(value) = value {
            node.set_numeric_value(value);
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(1.0);
        } else {
            node.clear_numeric_value();
            node.clear_min_numeric_value();
            node.clear_max_numeric_value();
        }
    }
}
