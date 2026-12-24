//! `EllipsisLabel`: a [`Label`] on one line that ends in an ellipsis where it does not fit.

use accesskit::{Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;
use bevy::text::{ComputedTextBlock, LetterSpacing, TextLayout, TextLayoutInfo};
use bevy::ui::UiSystems;

use crate::label::Label;
use crate::theme::Theme;

const ELLIPSIS: &str = "…";
/// Stands in where the font has no "…", as Bevy's default font does not.
const PERIODS: &str = "..";

/// High enough that the label gives up its width before its siblings do.
const FLEX_SHRINK: f32 = 1_000_000.0;

pub(crate) struct EllipsisLabelPlugin;

impl Plugin for EllipsisLabelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (|| None::<Entity>)
                .pipe(theme_ellipsis_labels)
                .run_if(resource_changed::<Theme>),
        )
        .add_systems(PostUpdate, cut_ellipsis_labels.after(UiSystems::PostLayout));
    }
}

/// A [`Label`] kept on one line that, where it does not fit its width, shows the longest prefix
/// that does followed by "…", or ".." where no font has the "…".
///
/// It asks for the width of the whole text and shrinks to nothing before its siblings do. A
/// container between it and the row that limits the width needs `min_width: Val::ZERO`. Line
/// breaks show as spaces. The whole text is [`Self::text`] and the accessibility value.
///
/// Immutable: insert a new value to change it. It cannot be queried mutably:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::ellipsis_label::EllipsisLabel;
/// fn edit(mut widgets: Query<&mut EllipsisLabel>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Clone, Debug, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert=Self::on_insert)]
#[require(
    Name::new("EllipsisLabel"),
    Node {
        min_width: Val::ZERO,
        max_width: Val::Percent(100.0),
        flex_shrink: FLEX_SHRINK,
        overflow: Overflow::clip_x(),
        ..default()
    },
    Pickable {
        should_block_lower: false,
        ..default()
    },
)]
pub struct EllipsisLabel(
    /// The whole text and its style.
    pub Label,
);

impl EllipsisLabel {
    /// The whole text of `label`, shortened where it does not fit.
    #[must_use]
    pub const fn new(label: Label) -> Self {
        Self(label)
    }

    /// The whole text, whatever is shown of it.
    #[must_use]
    pub fn text(&self) -> &str {
        match &self.0 {
            Label::Title(text)
            | Label::Regular(text)
            | Label::Secondary(text)
            | Label::Caption(text)
            | Label::Overline(text) => text,
        }
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(build_ellipsis_label, context.entity);
    }
}

/// The parts of an [`EllipsisLabel`].
#[derive(Component, Clone, Copy, Debug)]
#[component(immutable)]
struct EllipsisParts {
    /// The hidden whole text, which gives the label its size.
    full: Entity,
    /// A hidden "…..", to measure both ellipses.
    dots: Entity,
    shown: Entity,
}

/// Marks the parts whose layout decides the cut.
#[derive(Component, Debug)]
struct MeasuredPart;

/// One line of text, without the line breaks that `NoWrap` still honors.
fn one_line(label: &Label) -> String {
    label
        .shown_text()
        .replace("\r\n", " ")
        .replace(['\n', '\r', '\u{2028}', '\u{2029}'], " ")
}

fn build_ellipsis_label(
    id: In<Entity>,
    mut labels: Query<(&EllipsisLabel, &mut Node, Option<&EllipsisParts>)>,
    mut texts: Query<&mut Text>,
    mut commands: Commands,
) {
    let Ok((label, mut node, parts)) = labels.get_mut(*id) else {
        return;
    };
    // An app's own `Node` skips the required one.
    if node.flex_shrink.to_bits() == Node::DEFAULT.flex_shrink.to_bits() {
        node.flex_shrink = FLEX_SHRINK;
    }
    if node.min_width == Val::Auto {
        node.min_width = Val::ZERO;
    }
    if node.max_width == Val::Auto {
        node.max_width = Val::Percent(100.0);
    }
    if node.overflow.x == OverflowAxis::Visible {
        node.overflow.x = OverflowAxis::Clip;
    }

    let mut access = AccessNode::new(Role::Label);
    access.set_value(label.text());
    commands.entity(*id).insert(AccessibilityNode::from(access));

    let text = one_line(&label.0);
    if let Some(parts) = parts {
        if let Ok(mut full) = texts.get_mut(parts.full) {
            full.set_if_neq(Text(text));
        }
    } else {
        let part = |name: &'static str, text: String, position_type| {
            (
                Name::new(name),
                Text(text),
                TextLayout::no_wrap(),
                Node {
                    position_type,
                    ..default()
                },
                Pickable::IGNORE,
                ChildOf(*id),
            )
        };
        let full = commands
            .spawn((
                part("EllipsisLabelFull", text, PositionType::Relative),
                Visibility::Hidden,
                MeasuredPart,
            ))
            .id();
        let dots = commands
            .spawn((
                part(
                    "EllipsisLabelDots",
                    format!("{ELLIPSIS}{PERIODS}"),
                    PositionType::Absolute,
                ),
                Visibility::Hidden,
                MeasuredPart,
            ))
            .id();
        let shown = commands
            .spawn(part(
                "EllipsisLabelShown",
                String::new(),
                PositionType::Absolute,
            ))
            .id();
        commands
            .entity(*id)
            .insert(EllipsisParts { full, dots, shown });
    }
    commands.run_system_cached_with(theme_ellipsis_labels, Some(*id));
}

fn theme_ellipsis_labels(
    id: In<Option<Entity>>,
    labels: Query<(Entity, &EllipsisLabel, &EllipsisParts)>,
    mut texts: Query<(&mut TextColor, &mut TextFont, &mut LetterSpacing)>,
    theme: Res<Theme>,
) {
    let one = id.0.and_then(|id| labels.get(id).ok());
    let all = id.0.is_none().then(|| labels.iter());
    for (_, label, parts) in one.into_iter().chain(all.into_iter().flatten()) {
        let (color, font, spacing) = label.0.style(&theme, false);
        for part in [parts.full, parts.dots, parts.shown] {
            let Ok((mut text_color, mut text_font, mut letter_spacing)) = texts.get_mut(part)
            else {
                continue;
            };
            text_color.set_if_neq(color);
            text_font.set_if_neq(font.clone());
            letter_spacing.set_if_neq(spacing);
        }
    }
}

/// Cuts the shown text of the labels whose width or measurements changed. Widths are physical
/// pixels, as in `ComputedNode` and the text layout.
fn cut_ellipsis_labels(
    resized: Query<Entity, (With<EllipsisParts>, Changed<ComputedNode>)>,
    measured: Query<&ChildOf, (With<MeasuredPart>, Changed<TextLayoutInfo>)>,
    labels: Query<(&ComputedNode, &EllipsisParts)>,
    blocks: Query<&ComputedTextBlock>,
    mut texts: Query<&mut Text>,
    mut stale: Local<EntityHashSet>,
) {
    stale.clear();
    stale.extend(resized.iter());
    stale.extend(measured.iter().map(ChildOf::parent));
    for id in &*stale {
        let Ok((node, parts)) = labels.get(*id) else {
            continue;
        };
        let (Ok(full), Ok(dots), Ok(text)) = (
            blocks.get(parts.full),
            blocks.get(parts.dots),
            texts.get(parts.full),
        ) else {
            continue;
        };
        let room = node.content_box().width();
        // Half a pixel of slack for rounding.
        let wanted = if full.buffer().full_width() <= room + 0.5 {
            text.0.clone()
        } else {
            let clusters = full.buffer().lines().flat_map(|line| {
                line.runs().flat_map(|run| {
                    run.clusters()
                        .map(|cluster| (cluster.text_range().end, cluster.advance()))
                        .collect::<Vec<_>>()
                })
            });
            let (ellipsis, width) = ellipsis_of(dots);
            shorten(&text.0, clusters, room - width, ellipsis)
        };
        if let Ok(mut shown) = texts.get_mut(parts.shown) {
            shown.set_if_neq(Text(wanted));
        }
    }
}

/// The ellipsis the font can draw and its width, from the layout of the dots part.
fn ellipsis_of(dots: &ComputedTextBlock) -> (&'static str, f32) {
    let (mut ellipsis, mut periods, mut missing) = (0.0, 0.0, false);
    for line in dots.buffer().lines() {
        for run in line.runs() {
            for cluster in run.clusters() {
                if cluster.text_range().start < ELLIPSIS.len() {
                    ellipsis += cluster.advance();
                    missing |= cluster.glyphs().any(|glyph| glyph.id == 0);
                } else {
                    periods += cluster.advance();
                }
            }
        }
    }
    if missing {
        (PERIODS, periods)
    } else {
        (ELLIPSIS, ellipsis)
    }
}

/// The longest prefix of `text` whose clusters, given as (end byte, width), fit in `room`,
/// followed by `ellipsis`.
fn shorten(
    text: &str,
    clusters: impl Iterator<Item = (usize, f32)>,
    room: f32,
    ellipsis: &str,
) -> String {
    let mut clusters: Vec<_> = clusters.collect();
    // Right-to-left runs list their clusters in any order.
    clusters.sort_unstable_by_key(|(end, _)| *end);
    let mut width = 0.0;
    let mut fits = 0;
    for (end, advance) in clusters {
        width += advance;
        if width > room {
            break;
        }
        fits = end;
    }
    let prefix = text.get(..fits).unwrap_or_default().trim_end();
    format!("{prefix}{ellipsis}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ten_wide(text: &str) -> impl Iterator<Item = (usize, f32)> {
        text.char_indices().map(|(at, c)| (at + c.len_utf8(), 10.0))
    }

    #[test]
    fn the_longest_prefix_that_fits_gets_an_ellipsis() {
        let text = "Zürich HB";
        for (room, shown) in [
            (-5.0, "…"),
            (0.0, "…"),
            (25.0, "Zü…"),
            (70.0, "Zürich…"),
            (80.0, "Zürich H…"),
        ] {
            assert_eq!(
                shorten(text, ten_wide(text), room, ELLIPSIS),
                shown,
                "{room}"
            );
        }
    }

    #[test]
    fn line_breaks_become_spaces() {
        let label = Label::regular("a\r\nb\nc");
        assert_eq!(one_line(&label), "a b c");
    }
}
