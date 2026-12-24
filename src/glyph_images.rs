//! The images the widgets draw themselves, generated once per app.

#![expect(clippy::redundant_pub_crate, reason = "pub would trip unreachable_pub")]

use bevy::asset::RenderAssetUsages;
use bevy::ecs::world::DeferredWorld;
use bevy::image::ImageSampler;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// The side of a glyph as it is shown, in logical pixels, and of the space its shape is given in.
pub(crate) const GLYPH_SIZE: f32 = 16.0;
/// Image pixels per unit of [`GLYPH_SIZE`], exact at a scale factor of 2.
const DENSITY: u16 = 2;

/// Which generated image a widget wants.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub(crate) enum GlyphKey {
    /// The tick of a `Checkbox`.
    Check,
    /// The triangle of `Combo` and `FilterCombo`.
    Chevron,
    /// The `NumericStepper`'s default minus.
    Minus,
    /// The `NumericStepper`'s default plus.
    Plus,
    /// The `LightDarkToggle`'s sun.
    Sun,
    /// The `LightDarkToggle`'s computer.
    Computer,
    /// The `LightDarkToggle`'s moon.
    Moon,
    /// The ring of a `Spinner`.
    Spinner,
    /// The circle of an information `Toast`.
    ToastInfo,
    /// The triangle of a warning `Toast`.
    ToastWarning,
    /// The octagon of a problem `Toast`.
    ToastProblem,
    /// The close button of a `Toast`.
    Cross,
}

/// The handles of the generated images, kept alive so they outlive the widgets.
#[derive(Resource, Debug, Default)]
pub(crate) struct GlyphImages {
    handles: HashMap<GlyphKey, Handle<Image>>,
}

/// The shared image for `key`, made with `generate` on first use or after it left `Assets<Image>`.
pub(crate) fn shared(
    world: &mut DeferredWorld,
    key: GlyphKey,
    generate: impl FnOnce() -> Image,
) -> Handle<Image> {
    let known = world
        .get_resource::<GlyphImages>()
        .and_then(|glyphs| glyphs.handles.get(&key).cloned());
    let Some(mut images) = world.get_resource_mut::<Assets<Image>>() else {
        return Handle::default();
    };
    if let Some(handle) = known
        && images.contains(&handle)
    {
        return handle;
    }
    let handle = images.add(generate());
    if let Some(mut glyphs) = world.get_resource_mut::<GlyphImages>() {
        glyphs.handles.insert(key, handle.clone());
    }
    handle
}

/// A white glyph with smooth edges, from the signed distance to its shape in [`GLYPH_SIZE`] units,
/// negative inside.
#[expect(clippy::cast_sign_loss, reason = "the alpha is clamped to 0..=1")]
pub(crate) fn from_distance(distance: impl Fn(Vec2) -> f32) -> Image {
    let density = f32::from(DENSITY);
    let side = GLYPH_SIZE as u16 * DENSITY;
    let mut data = Vec::with_capacity(usize::from(side) * usize::from(side) * 4);
    for y in 0..side {
        for x in 0..side {
            let p = Vec2::new(f32::from(x) + 0.5, f32::from(y) + 0.5) / density;
            let alpha = distance(p).mul_add(-density, 0.5).clamp(0.0, 1.0);
            data.extend([255, 255, 255, (alpha * 255.0).round() as u8]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: u32::from(side),
            height: u32::from(side),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    // Not the app's default: a nearest sampler drops pixels at a scale factor of 1.
    image.sampler = ImageSampler::linear();
    image
}

/// The signed distance from `p` to a box of half size `half` around the origin.
pub(crate) fn box_distance(p: Vec2, half: Vec2) -> f32 {
    let q = p.abs() - half;
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glyph_has_smooth_edges_at_twice_its_size() {
        let image = from_distance(|p| p.distance(Vec2::splat(8.0)) - 5.0);
        let alphas: Vec<u8> = image
            .data
            .iter()
            .flatten()
            .skip(3)
            .step_by(4)
            .copied()
            .collect();
        assert_eq!(alphas.len(), 32 * 32);
        assert!(alphas.contains(&0));
        assert!(alphas.contains(&255));
        assert!(alphas.iter().any(|&alpha| alpha > 0 && alpha < 255));
    }
}
