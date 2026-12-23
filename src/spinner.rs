//! `Spinner`: a turning ring that shows something is busy.

use std::f32::consts::TAU;

use accesskit::{Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilitySystems;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::UiTransform;
use itertools::Either;

use crate::focus::{
    AccessibilitySync, HiddenDirty, clear_value, collect_hidden_changes, is_hidden, sync_label,
    sync_role,
};
use crate::glyph_images::{GlyphKey, shared};
use crate::icon::IconColor;
use crate::theme::Theme;

/// The size of a [`Spinner`] unless it is given one, in logical pixels.
const DEFAULT_SIZE: f32 = 16.0;
/// How long one turn takes. Must divide the wrap period of [`Time`], or the ring jumps.
const TURN_SECONDS: f32 = 1.0;
/// The sides of the ring's mip levels, so it stays sharp and smooth from 8 to 128 physical pixels.
const RING_LEVELS: [u16; 5] = [128, 64, 32, 16, 8];

/// Registers the systems of [`Spinner`].
#[derive(Copy, Clone, Debug)]
pub struct SpinnerPlugin;

impl Plugin for SpinnerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                (|| None::<Entity>)
                    .pipe(theme_spinners)
                    .run_if(resource_changed::<Theme>),
                turn_spinners,
            ),
        )
        .add_systems(
            PostUpdate,
            (
                mark_shown
                    .after(VisibilitySystems::VisibilityPropagate)
                    .after(collect_hidden_changes),
                sync_accessibility.in_set(AccessibilitySync),
            ),
        );
    }
}

/// A ring with a gap that turns while something is busy.
///
/// It takes no input and is no tab stop. Screen readers get the name as a progress indicator
/// without a value. It owns the `width` and `height` of its [`Node`] and the rotation of its
/// [`UiTransform`].
///
/// Immutable: insert a new value to change it. It cannot be queried mutably:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::spinner::Spinner;
/// fn edit(mut widgets: Query<&mut Spinner>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Clone, Debug, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_add = Self::on_add, on_insert = Self::on_insert)]
#[require(Name::new("Spinner"), Node, ImageNode, UiTransform, Pickable::IGNORE)]
pub struct Spinner {
    /// The name for screen readers, such as `"Loading"`.
    pub name: String,
    /// The width and height in logical pixels, as of an [`Icon`](crate::icon::Icon).
    pub size: f32,
    /// The theme color of the ring.
    pub color: IconColor,
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new(String::new())
    }
}

impl Spinner {
    /// A spinner of 16 pixels in the primary text color, named `name` for screen readers.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            size: DEFAULT_SIZE,
            color: IconColor::TextPrimary,
        }
    }

    /// The same spinner, `size` logical pixels square.
    #[must_use]
    pub const fn with_size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// The same spinner in `color`.
    #[must_use]
    pub const fn with_color(mut self, color: IconColor) -> Self {
        self.color = color;
        self
    }

    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(
            world,
            context.entity,
            Node {
                flex_shrink: 0.0,
                ..default()
            },
            flex_shrink
        );
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let Some(this) = world.get::<Self>(context.entity) else {
            return;
        };
        let side = Val::Px(this.size);
        let mut access = AccessNode::new(Role::ProgressIndicator);
        access.set_label(this.name.as_str());
        if let Some(mut node) = world.get_mut::<Node>(context.entity)
            && (node.width != side || node.height != side)
        {
            node.width = side;
            node.height = side;
        }
        let ring = shared(&mut world, GlyphKey::Spinner, ring_image);
        if let Some(mut image) = world.get_mut::<ImageNode>(context.entity)
            && image.image != ring
        {
            image.image = ring;
        }
        world
            .commands()
            .entity(context.entity)
            .insert(AccessibilityNode::from(access));
        world
            .commands()
            .run_system_cached_with(theme_spinners, Some(context.entity));
    }
}

/// Marks a spinner that is not hidden, so only those are turned.
#[derive(Component, Clone, Copy, Debug)]
#[component(storage = "SparseSet")]
struct Turning;

fn mark_shown(
    hidden_changes: Res<HiddenDirty>,
    added: Query<Entity, Added<Spinner>>,
    spinners: Query<Has<Turning>, With<Spinner>>,
    shown: Query<(Option<&Node>, Option<&InheritedVisibility>)>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    let extra = added.iter().collect();
    for entity in hidden_changes.iter_with(&extra) {
        let Ok(turning) = spinners.get(entity) else {
            continue;
        };
        let hidden = is_hidden(entity, &shown, &parents);
        if hidden && turning {
            commands.entity(entity).try_remove::<Turning>();
        } else if !hidden && !turning {
            commands.entity(entity).try_insert(Turning);
        }
    }
}

/// Turns through `UiTransform` only: writing the `Node` every frame dirties layout.
fn turn_spinners(
    time: Res<Time>,
    mut spinners: Query<&mut UiTransform, (With<Spinner>, With<Turning>)>,
) {
    let turns = time.elapsed_secs_wrapped() / TURN_SECONDS;
    let rotation = Rot2::radians(TAU * turns.fract());
    for mut transform in &mut spinners {
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
    }
}

fn theme_spinners(
    spinner: In<Option<Entity>>,
    theme: Res<Theme>,
    mut spinners: Query<(&Spinner, &mut ImageNode)>,
) {
    let iter = if let Some(spinner) = spinner.0 {
        Either::Left(spinners.get_mut(spinner).into_iter())
    } else {
        Either::Right(spinners.iter_mut())
    };

    for (spinner, mut image) in iter {
        let color = spinner.color.color(theme.colors());
        if image.color != color {
            image.color = color;
        }
    }
}

// Bevy turns a node with an `ImageNode` into an unnamed image whenever the image changes.
fn sync_accessibility(
    mut spinners: Query<
        (&Spinner, &mut AccessibilityNode),
        Or<(Changed<AccessibilityNode>, Changed<Spinner>)>,
    >,
) {
    for (spinner, mut node) in &mut spinners {
        sync_role(&mut node, Role::ProgressIndicator);
        sync_label(&mut node, &spinner.name);
        clear_value(&mut node);
    }
}

/// A white ring with a gap of a quarter at the top right, with its mip levels.
fn ring_image() -> Image {
    let [base, ..] = RING_LEVELS;
    let mut image = Image::new(
        Extent3d {
            width: u32::from(base),
            height: u32::from(base),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        ring_pixels(base),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    if let Some(data) = &mut image.data {
        data.extend(RING_LEVELS.into_iter().skip(1).flat_map(ring_pixels));
    }
    image.texture_descriptor.mip_level_count = RING_LEVELS.len() as u32;
    // Not the app's default: a nearest sampler makes a turning ring jagged.
    image.sampler = ImageSampler::linear();
    image
}

/// The RGBA pixels of the ring, `size` pixels square.
#[expect(clippy::cast_sign_loss, reason = "the alpha is clamped to 0..=1")]
fn ring_pixels(size: u16) -> Vec<u8> {
    let width = f32::from(size);
    let half_stroke = width / 16.0;
    let radius = width / 2.0 - half_stroke - width / 64.0;
    // The round ends of the arc, at 3 and 12 o'clock.
    let ends = [Vec2::X * radius, Vec2::NEG_Y * radius];
    let mut data = Vec::with_capacity(usize::from(size) * usize::from(size) * 4);
    for y in 0..size {
        for x in 0..size {
            let at = Vec2::new(f32::from(x) + 0.5, f32::from(y) + 0.5) - Vec2::splat(width / 2.0);
            let in_gap = at.x > 0.0 && at.y < 0.0;
            let distance = if in_gap {
                ends.map(|end| at.distance(end))
                    .into_iter()
                    .fold(f32::MAX, f32::min)
            } else {
                (at.length() - radius).abs()
            };
            let alpha = (half_stroke + 0.5 - distance).clamp(0.0, 1.0);
            data.extend([255, 255, 255, (alpha * 255.0) as u8]);
        }
    }
    data
}
