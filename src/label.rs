//! `Label`: themed text in one of several roles (title, regular, secondary, caption, overline).

use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;
use bevy::text::LetterSpacing;
use bevy::ui::widget::Label as UiLabel;

use crate::button::restyle_on;
use crate::theme::{Theme, one_or_all};

/// Letter spacing of an overline, in logical pixels.
const OVERLINE_LETTER_SPACING: f32 = 0.5;

pub(crate) struct LabelPlugin;

impl Plugin for LabelPlugin {
    fn build(&self, app: &mut App) {
        restyle_on::<Label, DisabledLabel, _>(app, theme_labels);
        app.add_systems(
            Update,
            ((|| None::<Entity>)
                .pipe(theme_labels)
                .run_if(resource_changed::<Theme>),),
        );
    }
}

/// Themed text.
///
/// Immutable: insert a new value to change it. It cannot be queried mutably:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::label::Label;
/// fn edit(mut widgets: Query<&mut Label>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Clone, Debug, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert=Self::on_insert)]
#[require(
    Name::new("Label"),
    UiLabel,
    Node,
    Pickable {
        should_block_lower: false,
        ..default()
    },
)]
pub enum Label {
    /// A title, for panel titles and headings: display font, the title size.
    Title(String),
    /// Body text.
    Regular(String),
    /// Secondary text, such as descriptions and captions of option bars: secondary text color.
    Secondary(String),
    /// A caption, such as the faint route line of a row: small size, tertiary text color.
    Caption(String),
    /// A group heading: the overline size, semibold, secondary text color, shown in upper case
    /// with 0.5 px of letter spacing.
    Overline(String),
}

impl Label {
    /// A heading with the given text; the same as [`Label::title`].
    pub fn header(text: impl Into<String>) -> Self {
        Self::Title(text.into())
    }

    /// A title with the given text.
    pub fn title(text: impl Into<String>) -> Self {
        Self::Title(text.into())
    }

    /// Secondary text with the given text.
    pub fn secondary(text: impl Into<String>) -> Self {
        Self::Secondary(text.into())
    }

    /// A caption with the given text.
    pub fn caption(text: impl Into<String>) -> Self {
        Self::Caption(text.into())
    }

    /// An overline with the given text; it is shown in upper case.
    pub fn overline(text: impl Into<String>) -> Self {
        Self::Overline(text.into())
    }

    /// Body text with the given text.
    pub fn regular(text: impl Into<String>) -> Self {
        Self::Regular(text.into())
    }

    /// The text as shown: an overline is in upper case.
    pub(crate) fn shown_text(&self) -> String {
        match self {
            Self::Title(text)
            | Self::Regular(text)
            | Self::Secondary(text)
            | Self::Caption(text) => text.clone(),
            Self::Overline(text) => text.to_uppercase(),
        }
    }

    pub(crate) fn style(
        &self,
        theme: &Theme,
        disabled: bool,
    ) -> (TextColor, TextFont, LetterSpacing) {
        let (font, font_size, color) = match self {
            Self::Title(_) => (
                &theme.display_font,
                theme.font_size_title,
                theme.colors().text_primary,
            ),
            Self::Regular(_) => (
                &theme.body_font,
                theme.font_size_secondary,
                theme.colors().text_primary,
            ),
            Self::Secondary(_) => (
                &theme.body_font,
                theme.font_size_secondary,
                theme.colors().text_secondary,
            ),
            Self::Caption(_) => (
                &theme.body_font,
                theme.font_size_small,
                theme.colors().text_tertiary,
            ),
            Self::Overline(_) => (
                &theme.body_font,
                theme.font_size_overline,
                theme.colors().text_secondary,
            ),
        };
        let overline = matches!(self, Self::Overline(_));
        (
            TextColor(if disabled {
                theme.colors().text_disabled
            } else {
                color
            }),
            TextFont {
                font: font.clone().into(),
                font_size: Theme::font_size(font_size),
                weight: if overline {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::default()
                },
                ..default()
            },
            if overline {
                LetterSpacing::Px(OVERLINE_LETTER_SPACING)
            } else {
                LetterSpacing::default()
            },
        )
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let Some(this) = world.entity(context.entity).get::<Self>() else {
            return;
        };
        let text = this.shown_text();
        world
            .commands()
            .entity(context.entity)
            .insert((Text(text), UiLabel));
        world
            .commands()
            .run_system_cached_with(theme_labels, Some(context.entity));
    }
}

/// Marks a [`Label`] that is part of a disabled entry.
#[derive(Component, Debug, Copy, Clone)]
pub(crate) struct DisabledLabel;

fn theme_labels(
    label_id: In<Option<Entity>>,
    mut labels: Query<(
        &mut TextColor,
        &mut TextFont,
        &mut LetterSpacing,
        &Label,
        Has<DisabledLabel>,
    )>,
    theme: Res<Theme>,
) {
    for (mut text_color, mut text_font, mut letter_spacing, label, disabled) in
        one_or_all(&mut labels, label_id.0)
    {
        let (color, font, spacing) = label.style(&theme, disabled);
        text_color.set_if_neq(color);
        text_font.set_if_neq(font);
        letter_spacing.set_if_neq(spacing);
    }
}
