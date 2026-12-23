//! `Callout`: a short text pinned to a point on the screen, such as one that follows the cursor.

use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;
use bevy::text::TextLayoutInfo;
use bevy::ui::ComputedNode;
use itertools::Either;

use crate::float::{Float, UiViewport, WINDOW_MARGIN, fit_at_point};
use crate::theme::{Theme, ThemeColors};

/// The widest a callout grows before its text wraps, in logical pixels.
const MAX_WIDTH: f32 = 320.0;

/// Registers the systems of [`Callout`].
#[derive(Copy, Clone, Debug)]
pub struct CalloutPlugin;

impl Plugin for CalloutPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                (|| None::<Entity>)
                    .pipe(theme_callouts)
                    .run_if(resource_changed::<Theme>),
                place_callouts,
            )
                .chain(),
        );
    }
}

/// The voice of a [`CalloutSpan`]: which theme color its text has.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Reflect)]
pub enum CalloutTone {
    /// [`ThemeColors::text_primary`].
    #[default]
    Primary,
    /// [`ThemeColors::text_secondary`].
    Secondary,
    /// [`ThemeColors::info_text`].
    Info,
    /// [`ThemeColors::warning_text`], for an error.
    Error,
}

impl CalloutTone {
    /// The color this tone has in `colors`.
    #[must_use]
    pub const fn color(self, colors: &ThemeColors) -> Color {
        match self {
            Self::Primary => colors.text_primary,
            Self::Secondary => colors.text_secondary,
            Self::Info => colors.info_text,
            Self::Error => colors.warning_text,
        }
    }
}

/// A run of text of one [`CalloutTone`].
#[derive(Clone, Debug, PartialEq, Eq, Reflect)]
pub struct CalloutSpan {
    /// The text.
    pub text: String,
    /// Its theme color.
    pub tone: CalloutTone,
}

impl CalloutSpan {
    /// A span of `text` in `tone`.
    pub fn new(text: impl Into<String>, tone: CalloutTone) -> Self {
        Self {
            text: text.into(),
            tone,
        }
    }
}

/// The point on the screen a [`Callout`] is pinned to, in logical pixels from the window's top
/// left corner: `Window::cursor_position` for a callout that follows the cursor.
///
/// Write it every frame it changes; the callout follows. A point outside the window counts as the
/// nearest point on the window's edge.
#[derive(Component, Copy, Clone, Debug, Default, PartialEq, Reflect)]
#[reflect(Component)]
pub struct CalloutAt(pub Vec2);

fn own_node() -> Node {
    Node {
        padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
        overflow: Overflow::clip_y(),
        ..default()
    }
}

/// A short text with a solid themed background, pinned to a point (see [`CalloutAt`]) and drawn
/// above every other UI node.
///
/// Spawn it as a child of the UI root and move [`CalloutAt`]. It shows at once (from the frame
/// after it is laid out), never takes the pointer, sits [`Callout::offset`] below and right of its
/// point and flips to the left or above when it would run off the window's edge, so it stays
/// the window margin (10 px) inside the window. Its text wraps at 320 px.
///
/// Immutable: insert a new value to change the text. It cannot be queried mutably:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::callout::Callout;
/// fn edit(mut widgets: Query<&mut Callout>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Clone, Debug, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert=Self::on_insert, on_add = Self::on_add)]
#[require(
    Name::new("Callout"),
    Float,
    GlobalZIndex(i32::MAX),
    Node = own_node(),
    BackgroundColor,
    BorderColor,
    Text,
    TextLayout,
    TextFont,
    TextColor,
    Visibility::Hidden,
    Pickable::IGNORE,
    CalloutAt,
)]
pub struct Callout {
    /// The text, in runs of one tone each.
    pub spans: Vec<CalloutSpan>,
    /// How far right of and below its point the callout sits, in logical pixels. Negative values
    /// count as their absolute value.
    pub offset: Vec2,
}

impl Callout {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(world, context.entity, own_node(), padding, overflow);
    }

    /// A callout showing `text` in the primary tone.
    pub fn new(text: impl Into<String>) -> Self {
        Self::from_spans([CalloutSpan::new(text, CalloutTone::Primary)])
    }

    /// A callout showing `spans` one after the other.
    pub fn from_spans(spans: impl IntoIterator<Item = CalloutSpan>) -> Self {
        Self {
            spans: spans.into_iter().collect(),
            offset: Vec2::new(16.0, 16.0),
        }
    }

    /// The same callout at `offset` from its point, see [`Callout::offset`].
    #[must_use]
    pub const fn with_offset(mut self, offset: Vec2) -> Self {
        self.offset = offset;
        self
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let entity = context.entity;
        // The queued command, not the hook, replaces the spans, so two inserts applied in one
        // flush leave one set of spans.
        world
            .commands()
            .queue(move |world: &mut World| rebuild_spans(world, entity));
        world
            .commands()
            .run_system_cached_with(theme_callouts, Some(entity));
    }
}

/// Marks a span child of a [`Callout`] with its tone.
#[derive(Component, Copy, Clone, Debug)]
struct CalloutSpanTone(CalloutTone);

fn rebuild_spans(world: &mut World, entity: Entity) {
    let Some(callout) = world.get::<Callout>(entity).cloned() else {
        return;
    };
    let old: Vec<Entity> = world
        .get::<Children>(entity)
        .map_or_else(Vec::new, |children| children.iter().collect());
    for child in old {
        if world.get::<CalloutSpanTone>(child).is_some() {
            world.despawn(child);
        }
    }
    for span in callout.spans {
        world.spawn((
            Name::new("CalloutSpan"),
            TextSpan::new(span.text),
            CalloutSpanTone(span.tone),
            TextFont::default(),
            TextColor::default(),
            ChildOf(entity),
        ));
    }
}

fn text_font(theme: &Theme) -> TextFont {
    TextFont {
        font: theme.body_font.clone().into(),
        font_size: Theme::font_size(theme.font_size_small),
        ..default()
    }
}

fn theme_callouts(
    callout_id: In<Option<Entity>>,
    theme: Res<Theme>,
    mut callouts: Query<
        (
            &mut Node,
            &mut BackgroundColor,
            &mut BorderColor,
            &mut TextFont,
            &mut TextColor,
            Option<&Children>,
        ),
        With<Callout>,
    >,
    mut spans: Query<(&CalloutSpanTone, &mut TextFont, &mut TextColor), Without<Callout>>,
) {
    let iter = if let Some(callout_id) = callout_id.as_ref() {
        Either::Left(callouts.get_mut(*callout_id).into_iter())
    } else {
        Either::Right(callouts.iter_mut())
    };
    let colors = theme.colors();
    let font = text_font(&theme);
    let border = UiRect::all(theme.border_thickness);
    for (mut node, mut background, mut border_color, mut text_font, mut text_color, children) in
        iter
    {
        if node.border != border {
            node.border = border;
        }
        background.set_if_neq(BackgroundColor(colors.card_surface));
        border_color.set_if_neq(BorderColor::all(colors.border));
        text_font.set_if_neq(font.clone());
        text_color.set_if_neq(TextColor(colors.text_primary));
        for child in children.into_iter().flatten() {
            if let Ok((tone, mut span_font, mut span_color)) = spans.get_mut(*child) {
                span_font.set_if_neq(font.clone());
                span_color.set_if_neq(TextColor(tone.0.color(colors)));
            }
        }
    }
}

fn place_callouts(
    viewport: UiViewport,
    mut callouts: Query<(
        Entity,
        &Callout,
        &CalloutAt,
        &ComputedNode,
        &TextLayoutInfo,
        &mut Node,
        &mut Visibility,
    )>,
) {
    for (entity, callout, at, computed, text, mut node, mut visibility) in &mut callouts {
        let Some(window) = viewport.size_of(entity) else {
            continue;
        };
        let mut size = computed.size();
        if size == Vec2::ZERO {
            continue;
        }
        // The laid-out height is capped by the last placement, the text's is not.
        let insets = computed.border.min_inset
            + computed.border.max_inset
            + computed.padding.min_inset
            + computed.padding.max_inset;
        size.y = size.y.max(text.size.y + insets.y);
        size *= computed.inverse_scale_factor();
        let fit = fit_at_point(at.0, callout.offset.abs(), size, window);
        let (left, top) = (Val::Px(fit.left), Val::Px(fit.top));
        let max_width = Val::Px(MAX_WIDTH.min(2.0f32.mul_add(-WINDOW_MARGIN, window.x).max(0.0)));
        let max_height = Val::Px(fit.max_height);
        if node.left != left
            || node.top != top
            || node.max_width != max_width
            || node.max_height != max_height
        {
            node.left = left;
            node.top = top;
            node.max_width = max_width;
            node.max_height = max_height;
        }
        if *visibility != Visibility::Inherited {
            *visibility = Visibility::Inherited;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_callout_starts_below_and_right_of_its_point() {
        let callout = Callout::new("Hi");
        assert_eq!(callout.offset, Vec2::new(16.0, 16.0));
        assert_eq!(
            callout.spans,
            [CalloutSpan::new("Hi", CalloutTone::Primary)]
        );
    }
}
