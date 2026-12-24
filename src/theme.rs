//! The [`Theme`] resource that styles every widget, and its default light and dark colors.

use bevy::color::palettes::tailwind::{
    BLUE_200, BLUE_400, BLUE_600, BLUE_700, BLUE_800, BLUE_900, GRAY_50, GRAY_100, GRAY_200,
    GRAY_400, GRAY_600, GRAY_700, GRAY_800, GRAY_900, GRAY_950,
};
use bevy::ecs::query::{IterQueryData, QueryFilter};
use bevy::prelude::*;
use bevy::text::DEFAULT_REM_SIZE_PX;
use itertools::Either;

/// Registers the systems of the [`Theme`].
#[derive(Debug, Copy, Clone)]
pub struct ThemePlugin;

impl Plugin for ThemePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, update_theme.run_if(resource_changed::<Theme>));
    }
}

fn update_theme(mut clear_color: ResMut<ClearColor>, theme: Res<Theme>) {
    if theme.drives_clear_color {
        clear_color.0 = theme.colors().background_primary;
    }
}

/// How every widget looks; changing it restyles them all and, while
/// [`drives_clear_color`](Self::drives_clear_color) is on, sets [`ClearColor`].
///
/// The `font_size_*` fields are logical pixels at Bevy's default rem size; see [`Theme::font_size`].
#[derive(Resource, Clone, Debug, Reflect)]
#[reflect(Resource)]
pub struct Theme {
    /// The radius of the corners of controls: buttons, segments, list items, steppers and scroll bars.
    pub control_radius: Val,
    /// The radius of the corners of panels: cards and popups.
    pub panel_radius: Val,
    /// The thickness of borders.
    pub border_thickness: Val,

    /// The colors in use, per [`mode`](Self::mode). Private to stay in step with it: use [`colors`](Self::colors).
    colors: ThemeColors,
    /// The colors of the light mode.
    light_colors: ThemeColors,
    /// The colors of the dark mode.
    dark_colors: ThemeColors,
    mode: ThemeMode,

    /// Whether the theme writes its background color to [`ClearColor`]; turn it off to keep the app's own.
    pub drives_clear_color: bool,

    /// The width of a scroll bar.
    pub scroll_bar_width: Val,

    /// The font of body text: buttons, labels, links and list items.
    pub body_font: Handle<Font>,
    /// The font of titles, such as [`Label::Title`](crate::label::Label::Title).
    pub display_font: Handle<Font>,

    /// The size of a title, in the display font.
    pub font_size_title: f32,
    /// The size of body text, also of a [`Link`](crate::link::Link).
    pub font_size_body: f32,
    /// The size of secondary text: buttons, labels and list items.
    pub font_size_secondary: f32,
    /// The size of the text of small controls.
    pub font_size_small: f32,
    /// The size of key caps ([`Kbd`](crate::kbd::Kbd)).
    pub font_size_caption: f32,
    /// The size of an [`Overline`](crate::label::Label::Overline) label, in semibold.
    pub font_size_overline: f32,
    /// The size of the text of a filter chip.
    pub font_size_chip: f32,

    shadow_style: ShadowStyle,

    /// The padding inside an item of a list.
    pub item_padding: UiRect,

    /// The height of a compact [`PushButton`](crate::push_button::PushButton).
    pub compact_button_height: Val,
    /// The padding inside a compact [`PushButton`](crate::push_button::PushButton).
    pub compact_button_padding: UiRect,
    /// The radius of the corners of a compact [`PushButton`](crate::push_button::PushButton).
    pub compact_button_radius: Val,

    /// The padding inside a color push button.
    pub color_button_padding: UiRect,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            control_radius: Val::Px(8.0),
            panel_radius: Val::Px(12.0),
            border_thickness: Val::Px(1.0),
            colors: DEFAULT_LIGHT_THEME_COLORS,
            light_colors: DEFAULT_LIGHT_THEME_COLORS,
            dark_colors: DEFAULT_DARK_THEME_COLORS,
            mode: ThemeMode::Light,
            drives_clear_color: true,
            scroll_bar_width: Val::Px(8.0),
            body_font: Handle::default(),
            display_font: Handle::default(),
            font_size_title: 22.0,
            font_size_body: 15.0,
            font_size_secondary: 14.0,
            font_size_small: 12.0,
            font_size_caption: 10.0,
            font_size_overline: 11.0,
            font_size_chip: 13.0,
            shadow_style: ShadowStyle {
                color: Color::BLACK,
                x_offset: Val::Px(2.0),
                y_offset: Val::Px(4.0),
                spread_radius: Val::Px(0.0),
                blur_radius: Val::Px(8.0),
            },
            item_padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
            compact_button_height: Val::Px(28.0),
            compact_button_padding: UiRect::axes(Val::Px(10.0), Val::Px(0.0)),
            compact_button_radius: Val::Px(6.0),
            color_button_padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)),
        }
    }
}

impl Theme {
    /// The shadow of popups and cards.
    #[must_use]
    pub const fn large_shadow(&self) -> ShadowStyle {
        let mut s = self.shadow_style;
        s.color = self.colors.large_shadow;
        s
    }
    /// The shadow of buttons.
    #[must_use]
    pub const fn small_shadow(&self) -> ShadowStyle {
        let mut s = self.shadow_style;
        s.color = self.colors.small_shadow;
        s
    }

    /// The [`FontSize::Rem`] for `px` logical pixels at [`DEFAULT_REM_SIZE_PX`], so text follows [`RemSize`].
    ///
    /// A value that is not a positive finite number gives [`FALLBACK_FONT_SIZE_PX`].
    #[must_use]
    pub const fn font_size(px: f32) -> FontSize {
        let px = if px > 0.0 && px < f32::INFINITY {
            px
        } else {
            FALLBACK_FONT_SIZE_PX
        };
        FontSize::Rem(px / DEFAULT_REM_SIZE_PX)
    }

    /// The colors in use, per [`mode`](Self::mode). Assigning to the field does not compile:
    ///
    /// ```compile_fail
    /// use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, Theme};
    ///
    /// let mut theme = Theme::default();
    /// theme.colors = DEFAULT_DARK_THEME_COLORS;
    /// ```
    #[must_use]
    pub const fn colors(&self) -> &ThemeColors {
        &self.colors
    }

    /// The shadow geometry that [`large_shadow`](Self::large_shadow) and [`small_shadow`](Self::small_shadow) color.
    pub(crate) const fn shadow_style(&self) -> ShadowStyle {
        self.shadow_style
    }

    pub(crate) const fn shadow_style_mut(&mut self) -> &mut ShadowStyle {
        &mut self.shadow_style
    }

    /// A theme with the given light and dark color sets, everything else default.
    #[must_use]
    pub fn with_colors(light: ThemeColors, dark: ThemeColors) -> Self {
        Self {
            colors: light,
            light_colors: light,
            dark_colors: dark,
            ..Self::default()
        }
    }

    /// Which of the light and dark color sets is in use.
    #[must_use]
    pub const fn mode(&self) -> ThemeMode {
        self.mode
    }

    /// Uses the light or the dark color set.
    pub const fn set_mode(&mut self, mode: ThemeMode) {
        self.mode = mode;
        self.colors = match mode {
            ThemeMode::Light => self.light_colors,
            ThemeMode::Dark => self.dark_colors,
        };
    }

    /// The color set of `mode`, whether or not it is in use.
    #[must_use]
    pub const fn colors_of(&self, mode: ThemeMode) -> ThemeColors {
        match mode {
            ThemeMode::Light => self.light_colors,
            ThemeMode::Dark => self.dark_colors,
        }
    }

    /// Replaces the color set of `mode`; [`colors`](Self::colors) follows when it is in use.
    pub const fn set_colors(&mut self, mode: ThemeMode, colors: ThemeColors) {
        match mode {
            ThemeMode::Light => self.light_colors = colors,
            ThemeMode::Dark => self.dark_colors = colors,
        }
        if matches!(
            (self.mode, mode),
            (ThemeMode::Light, ThemeMode::Light) | (ThemeMode::Dark, ThemeMode::Dark)
        ) {
            self.colors = colors;
        }
    }

    /// Switches between the light and the dark mode.
    pub const fn light_dark_toggle(&mut self) {
        self.set_mode(match self.mode {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        });
    }
}

/// The text size [`Theme::font_size`] uses for a value that is not a positive finite number.
pub const FALLBACK_FONT_SIZE_PX: f32 = 15.0;

/// Whether a [`Theme`] uses its light or its dark colors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum ThemeMode {
    /// The light colors.
    #[default]
    Light,
    /// The dark colors.
    Dark,
}

/// The color slots of a [`Theme`].
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
pub struct ThemeColors {
    /// The background of widgets and the window.
    pub background_primary: Color,
    /// A secondary background, such as a hovered button or a scroll bar track.
    pub background_secondary: Color,
    /// The background of a selected item.
    pub selected_item: Color,
    /// The background of a hovered item.
    pub hovered_item: Color,
    /// The background of a selected item that is hovered.
    pub selected_hovered_item: Color,
    /// The background of a pressed button, checkbox or switch and of a dragged scroll thumb.
    pub pressed_background: Color,
    /// The color of borders.
    pub border: Color,
    /// The color of the border of a selected or hovered widget.
    pub border_highlight: Color,
    /// The color of text.
    pub text_primary: Color,
    /// The color of the text of a disabled widget.
    pub text_disabled: Color,
    /// The color of a link.
    pub link: Color,
    /// The color of a link while it is pressed.
    pub link_selected: Color,
    /// The color of the large shadow, under floating panels and popups.
    pub large_shadow: Color,
    /// The color of the small shadow, under buttons and other controls.
    pub small_shadow: Color,
    /// The color of the ring around the widget that has keyboard focus.
    pub focus_ring: Color,
    /// The color of a scroll bar thumb.
    pub scroll_thumb_background: Color,
    /// Secondary text, such as descriptions and counts.
    pub text_secondary: Color,
    /// Tertiary text, such as captions.
    pub text_tertiary: Color,
    /// The color of divider lines.
    pub divider: Color,
    /// The fill of the active tool in a filled toolbar, the design's accent.
    pub accent: Color,
    /// The text on [`accent`](Self::accent).
    pub accent_text: Color,
    /// A subtle accent fill: an on toggle button or the active tool of an underlined toolbar.
    pub accent_subtle: Color,
    /// The text on [`accent_subtle`](Self::accent_subtle).
    pub accent_subtle_text: Color,
    /// The bar along the bottom edge of an on button filled with [`accent_subtle`](Self::accent_subtle).
    pub accent_subtle_bar: Color,
    /// The background of an on button filled with [`accent_subtle`](Self::accent_subtle) while hovered.
    pub accent_subtle_hovered: Color,
    /// The ring around a selected list row or gallery card.
    pub selection_ring: Color,
    /// The background of a selected separated row or picked gallery card.
    pub hovered_selected_item: Color,
    /// The fill of an active dangerous action, such as the bulldoze tool.
    pub danger: Color,
    /// The text on [`danger`](Self::danger).
    pub danger_text: Color,
    /// The text and icon of a dangerous action while hovered.
    pub danger_hover_text: Color,
    /// The background of a warning.
    pub warning_background: Color,
    /// The border of a warning.
    pub warning_border: Color,
    /// The text and icon of a warning, and the fill of a warning badge.
    pub warning_text: Color,
    /// The background of an informational status, such as running.
    pub info_background: Color,
    /// The text of an informational status.
    pub info_text: Color,
    /// The background of a waiting status, such as a `Pill` in the `Warning` tone.
    pub wait_background: Color,
    /// The text of a waiting status.
    pub wait_text: Color,
    /// The background of a neutral pill or badge.
    pub pill_background: Color,
    /// The text of a neutral pill or badge, on [`pill_background`](Self::pill_background).
    pub pill_text: Color,
    /// The track of a segmented control.
    pub segmented_track: Color,
    /// The selected segment of a segmented control.
    pub segmented_selected: Color,
    /// The text of the selected segment.
    pub segmented_selected_text: Color,
    /// The surface of a card in a gallery and of a tooltip.
    pub card_surface: Color,
    /// The border of an inactive filter chip.
    pub chip_border: Color,
    /// The fill of the active filter chip.
    pub chip_on: Color,
    /// The text on [`chip_on`](Self::chip_on).
    pub chip_on_ink: Color,
    /// The track of a slider, the part beyond its thumb.
    pub slider_track: Color,
    /// The fill of a slider's track up to its thumb, and the thumb's border.
    pub slider_fill: Color,
    /// The fill of a `ProgressBar` on its [`slider_track`](Self::slider_track).
    pub progress_fill: Color,
    /// The translucent layer that dims what is behind a `Modal`.
    pub backdrop: Color,
}

impl Default for ThemeColors {
    fn default() -> Self {
        DEFAULT_LIGHT_THEME_COLORS
    }
}

/// The default colors of the light theme.
pub const DEFAULT_LIGHT_THEME_COLORS: ThemeColors = ThemeColors {
    background_primary: Color::Srgba(GRAY_50),
    background_secondary: Color::Srgba(GRAY_200),
    selected_item: Color::srgb_u8(0xF8, 0xD7, 0xA4),
    hovered_item: Color::Srgba(BLUE_200),
    selected_hovered_item: Color::srgb_u8(0xF3, 0xC9, 0x7F),
    pressed_background: Color::Srgba(BLUE_400),
    border: Color::Srgba(GRAY_200),
    border_highlight: Color::Srgba(BLUE_400),
    text_primary: Color::Srgba(GRAY_900),
    text_disabled: Color::Srgba(GRAY_400),
    link: Color::Srgba(BLUE_600),
    link_selected: Color::Srgba(BLUE_800),
    large_shadow: SHADOW_LG_LIGHT_MODE,
    small_shadow: SHADOW_SM,
    focus_ring: Color::Srgba(BLUE_600),
    scroll_thumb_background: Color::Srgba(GRAY_400),
    text_secondary: Color::srgb_u8(0x5C, 0x62, 0x6A),
    text_tertiary: Color::srgb_u8(0x6E, 0x74, 0x7C),
    divider: Color::srgb_u8(0xE5, 0xE1, 0xD7),
    accent: Color::srgb_u8(0xF8, 0xD7, 0xA4),
    accent_text: Color::srgb_u8(0x3D, 0x2A, 0x08),
    accent_subtle: Color::srgb_u8(0xF8, 0xE6, 0xC8),
    accent_subtle_text: Color::srgb_u8(0x7A, 0x4E, 0x0E),
    accent_subtle_bar: Color::srgb_u8(0xE9, 0xB6, 0x6A),
    accent_subtle_hovered: Color::srgb_u8(0xE7, 0xE3, 0xD9),
    selection_ring: Color::srgb_u8(0xAE, 0x6E, 0x14),
    hovered_selected_item: Color::srgb_u8(0xE7, 0xE3, 0xD9),
    danger: Color::srgb_u8(0xF6, 0xC3, 0xB6),
    danger_text: Color::srgb_u8(0x5C, 0x1A, 0x0C),
    danger_hover_text: Color::srgb_u8(0xB8, 0x43, 0x2B),
    warning_background: Color::srgb_u8(0xFB, 0xE1, 0xDC),
    warning_border: Color::srgb_u8(0xD9, 0x73, 0x66),
    warning_text: Color::srgb_u8(0xB3, 0x26, 0x1E),
    info_background: Color::srgb_u8(0xD8, 0xE8, 0xF7),
    info_text: Color::srgb_u8(0x1F, 0x4E, 0x7A),
    wait_background: Color::srgb_u8(0xF9, 0xE5, 0xC2),
    wait_text: Color::srgb_u8(0x6E, 0x46, 0x08),
    pill_background: Color::srgb_u8(0xEC, 0xE8, 0xDF),
    pill_text: Color::srgb_u8(0x43, 0x48, 0x4F),
    segmented_track: Color::srgb_u8(0xEC, 0xE8, 0xDF),
    segmented_selected: Color::srgb_u8(0xFF, 0xFF, 0xFF),
    segmented_selected_text: Color::srgb_u8(0x22, 0x25, 0x2A),
    card_surface: Color::srgb_u8(0xFF, 0xFF, 0xFF),
    chip_border: Color::srgb_u8(0xD3, 0xCE, 0xC2),
    chip_on: Color::srgb_u8(0xD5, 0xE5, 0xF5),
    chip_on_ink: Color::srgb_u8(0x1E, 0x3F, 0x62),
    slider_track: Color::srgb_u8(0xD3, 0xCE, 0xC2),
    slider_fill: Color::srgb_u8(0x9A, 0x60, 0x10),
    progress_fill: Color::srgb_u8(0x9A, 0x60, 0x10),
    backdrop: Color::srgba(0.0, 0.0, 0.0, 0.4),
};
/// The default colors of the dark theme.
pub const DEFAULT_DARK_THEME_COLORS: ThemeColors = ThemeColors {
    background_primary: Color::Srgba(GRAY_950),
    background_secondary: Color::Srgba(GRAY_800),
    selected_item: Color::srgb_u8(0x5A, 0x3E, 0x12),
    hovered_item: Color::Srgba(BLUE_900),
    selected_hovered_item: Color::srgb_u8(0x6B, 0x4A, 0x16),
    pressed_background: Color::Srgba(BLUE_700),
    border: Color::Srgba(GRAY_700),
    border_highlight: Color::Srgba(BLUE_800),
    text_primary: Color::Srgba(GRAY_100),
    text_disabled: Color::Srgba(GRAY_600),
    link: Color::Srgba(BLUE_400),
    link_selected: Color::Srgba(BLUE_200),
    large_shadow: SHADOW_LG_DARK_MODE,
    small_shadow: SHADOW_SM_DARK_MODE,
    focus_ring: Color::Srgba(BLUE_400),
    scroll_thumb_background: Color::Srgba(GRAY_600),
    text_secondary: Color::srgb_u8(0xA3, 0xA9, 0xB1),
    text_tertiary: Color::srgb_u8(0x8A, 0x91, 0x9A),
    divider: Color::srgb_u8(0x2A, 0x2E, 0x35),
    accent: Color::srgb_u8(0xF2, 0xA9, 0x3B),
    accent_text: Color::srgb_u8(0x17, 0x13, 0x0A),
    accent_subtle: Color::srgb_u8(0x2C, 0x31, 0x38),
    accent_subtle_text: Color::srgb_u8(0xF2, 0xA9, 0x3B),
    accent_subtle_bar: Color::srgb_u8(0xF2, 0xA9, 0x3B),
    accent_subtle_hovered: Color::srgb_u8(0x3A, 0x40, 0x48),
    selection_ring: Color::srgb_u8(0xF2, 0xA9, 0x3B),
    hovered_selected_item: Color::srgb_u8(0x2C, 0x31, 0x38),
    danger: Color::srgb_u8(0xE3, 0x66, 0x4A),
    danger_text: Color::srgb_u8(0x1C, 0x0E, 0x0A),
    danger_hover_text: Color::srgb_u8(0xF3, 0x9A, 0x85),
    warning_background: Color::srgb_u8(0x3A, 0x1D, 0x1B),
    warning_border: Color::srgb_u8(0xE2, 0x57, 0x4C),
    warning_text: Color::srgb_u8(0xFF, 0x8A, 0x80),
    info_background: Color::srgb_u8(0x1C, 0x31, 0x44),
    info_text: Color::srgb_u8(0x8E, 0xC6, 0xF2),
    wait_background: Color::srgb_u8(0x3A, 0x2D, 0x17),
    wait_text: Color::srgb_u8(0xF6, 0xC1, 0x71),
    pill_background: Color::srgb_u8(0x2A, 0x2E, 0x35),
    pill_text: Color::srgb_u8(0xC9, 0xCE, 0xD6),
    segmented_track: Color::srgb_u8(0x22, 0x26, 0x2C),
    segmented_selected: Color::srgb_u8(0xE8, 0xE6, 0xE1),
    segmented_selected_text: Color::srgb_u8(0x14, 0x17, 0x1C),
    card_surface: Color::srgb_u8(0x22, 0x26, 0x2C),
    chip_border: Color::srgb_u8(0x3A, 0x40, 0x48),
    chip_on: Color::srgb_u8(0xE8, 0xE6, 0xE1),
    chip_on_ink: Color::srgb_u8(0x14, 0x17, 0x1C),
    slider_track: Color::srgb_u8(0x3A, 0x40, 0x48),
    slider_fill: Color::srgb_u8(0xF2, 0xA9, 0x3B),
    progress_fill: Color::srgb_u8(0xF2, 0xA9, 0x3B),
    backdrop: Color::srgba(0.0, 0.0, 0.0, 0.65),
};

/// A small shadow.
pub const SHADOW_SM: Color = Color::srgba(0.0, 0.0, 0.0, 0.05);
/// A medium shadow.
pub const SHADOW_MD: Color = Color::srgba(0.0, 0.0, 0.0, 0.1);
/// A large shadow.
pub const SHADOW_LG: Color = Color::srgba(0.0, 0.0, 0.0, 0.15);
/// An extra large shadow.
pub const SHADOW_XL: Color = Color::srgba(0.0, 0.0, 0.0, 0.25);

/// A small shadow on a dark background.
pub const SHADOW_SM_DARK_MODE: Color = Color::srgba(0.0, 0.0, 0.0, 0.2);
/// A large shadow on a dark background.
pub const SHADOW_LG_DARK_MODE: Color = Color::srgba(0.0, 0.0, 0.0, 0.35);
/// The large shadow on a light background.
pub const SHADOW_LG_LIGHT_MODE: Color =
    Color::srgba(60.0 / 255.0, 50.0 / 255.0, 30.0 / 255.0, 0.14);

/// The WCAG 2.x relative luminance of a color in sRGB.
fn relative_luminance(color: Color) -> f32 {
    let c = color.to_srgba();
    let linear = |v: f32| {
        if v <= 0.039_28 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.0722_f32.mul_add(
        linear(c.blue),
        0.7152_f32.mul_add(linear(c.green), 0.2126 * linear(c.red)),
    )
}

/// The entity a `theme_*` system was given, or every entity of `query` when given none.
pub(crate) fn one_or_all<'a, 's, D: IterQueryData, F: QueryFilter>(
    query: &'a mut Query<'_, 's, D, F>,
    one: Option<Entity>,
) -> impl Iterator<Item = D::Item<'a, 's>> {
    match one {
        Some(one) => Either::Left(query.get_mut(one).into_iter()),
        None => Either::Right(query.iter_mut()),
    }
}

/// The WCAG 2.x contrast ratio of two colors, from 1 to 21.
pub(crate) fn contrast_ratio(a: Color, b: Color) -> f32 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (light, dark) = if la > lb { (la, lb) } else { (lb, la) };
    (light + 0.05) / (dark + 0.05)
}

/// White or near-black text, whichever has the higher contrast ratio with `fill`.
pub(crate) fn readable_ink(fill: Color) -> Color {
    let dark = Color::Srgba(GRAY_950);
    if contrast_ratio(Color::WHITE, fill) >= contrast_ratio(dark, fill) {
        Color::WHITE
    } else {
        dark
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::button::ButtonState;
    use crate::icon_button::{IconButtonSize, ToggleState, Tone, look};
    use crate::list::{NoteTone, note_ink};
    use crate::push_button;
    use crate::toast::ToastTone;
    use itertools::iproduct;

    #[test]
    fn a_default_theme_is_light_drives_the_clear_color_and_keeps_its_sizes() {
        let theme = Theme::default();
        assert_eq!(theme.mode(), ThemeMode::Light);
        assert!(theme.drives_clear_color);
        assert_eq!(*theme.colors(), DEFAULT_LIGHT_THEME_COLORS);
        assert_eq!(
            theme.colors_of(ThemeMode::Light),
            DEFAULT_LIGHT_THEME_COLORS
        );
        assert_eq!(theme.colors_of(ThemeMode::Dark), DEFAULT_DARK_THEME_COLORS);
        assert_eq!(
            (theme.shadow_style.x_offset, theme.shadow_style.y_offset),
            (Val::Px(2.0), Val::Px(4.0))
        );
        assert_eq!(
            theme.item_padding,
            UiRect::axes(Val::Px(12.0), Val::Px(8.0))
        );
        assert_eq!(
            theme.compact_button_padding,
            UiRect::axes(Val::Px(10.0), Val::Px(0.0))
        );
        assert_eq!(
            (theme.font_size_caption, theme.font_size_overline),
            (10.0, 11.0)
        );
    }

    #[test]
    fn the_default_themes_differ_in_every_new_slot() {
        let (l, d) = (DEFAULT_LIGHT_THEME_COLORS, DEFAULT_DARK_THEME_COLORS);
        let pairs = [
            ("text_secondary", l.text_secondary, d.text_secondary),
            ("text_tertiary", l.text_tertiary, d.text_tertiary),
            ("divider", l.divider, d.divider),
            ("accent", l.accent, d.accent),
            ("accent_text", l.accent_text, d.accent_text),
            ("accent_subtle", l.accent_subtle, d.accent_subtle),
            (
                "accent_subtle_text",
                l.accent_subtle_text,
                d.accent_subtle_text,
            ),
            (
                "accent_subtle_bar",
                l.accent_subtle_bar,
                d.accent_subtle_bar,
            ),
            (
                "accent_subtle_hovered",
                l.accent_subtle_hovered,
                d.accent_subtle_hovered,
            ),
            ("selection_ring", l.selection_ring, d.selection_ring),
            (
                "pressed_background",
                l.pressed_background,
                d.pressed_background,
            ),
            (
                "hovered_selected_item",
                l.hovered_selected_item,
                d.hovered_selected_item,
            ),
            ("danger", l.danger, d.danger),
            ("danger_text", l.danger_text, d.danger_text),
            (
                "danger_hover_text",
                l.danger_hover_text,
                d.danger_hover_text,
            ),
            (
                "warning_background",
                l.warning_background,
                d.warning_background,
            ),
            ("warning_border", l.warning_border, d.warning_border),
            ("warning_text", l.warning_text, d.warning_text),
            ("info_background", l.info_background, d.info_background),
            ("info_text", l.info_text, d.info_text),
            ("wait_background", l.wait_background, d.wait_background),
            ("wait_text", l.wait_text, d.wait_text),
            ("pill_background", l.pill_background, d.pill_background),
            ("pill_text", l.pill_text, d.pill_text),
            ("segmented_track", l.segmented_track, d.segmented_track),
            (
                "segmented_selected",
                l.segmented_selected,
                d.segmented_selected,
            ),
            (
                "segmented_selected_text",
                l.segmented_selected_text,
                d.segmented_selected_text,
            ),
            ("card_surface", l.card_surface, d.card_surface),
            ("chip_border", l.chip_border, d.chip_border),
            ("chip_on", l.chip_on, d.chip_on),
            ("chip_on_ink", l.chip_on_ink, d.chip_on_ink),
            ("slider_track", l.slider_track, d.slider_track),
            ("slider_fill", l.slider_fill, d.slider_fill),
            ("progress_fill", l.progress_fill, d.progress_fill),
        ];
        for (name, light, dark) in pairs {
            assert_ne!(light, dark, "{name} is the same in both themes");
        }
    }

    fn custom_pair() -> (ThemeColors, ThemeColors) {
        let light = ThemeColors {
            accent: Color::srgb(1.0, 0.0, 0.0),
            ..DEFAULT_LIGHT_THEME_COLORS
        };
        let dark = ThemeColors {
            accent: Color::srgb(0.0, 0.0, 1.0),
            ..DEFAULT_DARK_THEME_COLORS
        };
        (light, dark)
    }

    #[test]
    fn a_default_theme_is_the_light_defaults() {
        let theme = Theme::default();
        assert_eq!(theme.mode(), ThemeMode::Light);
        assert_eq!(*theme.colors(), DEFAULT_LIGHT_THEME_COLORS);
    }

    #[test]
    fn set_mode_switches_between_a_custom_pair() {
        let (light, dark) = custom_pair();
        let mut theme = Theme::with_colors(light, dark);
        assert_eq!(*theme.colors(), light);
        theme.set_mode(ThemeMode::Dark);
        assert_eq!((theme.mode(), *theme.colors()), (ThemeMode::Dark, dark));
        theme.set_mode(ThemeMode::Dark);
        assert_eq!(*theme.colors(), dark);
        theme.set_mode(ThemeMode::Light);
        assert_eq!((theme.mode(), *theme.colors()), (ThemeMode::Light, light));
    }

    #[test]
    fn setting_the_colors_of_a_mode_changes_that_half_of_the_pair() {
        let (light, dark) = custom_pair();
        let mut theme = Theme::with_colors(light, dark);
        let mut edited = dark;
        edited.border = Color::WHITE;
        theme.set_colors(ThemeMode::Dark, edited);
        assert_eq!(*theme.colors(), light);
        assert_eq!(theme.colors_of(ThemeMode::Dark), edited);
        assert_eq!(theme.colors_of(ThemeMode::Light), light);
        theme.light_dark_toggle();
        assert_eq!(*theme.colors(), edited);
        let mut edited_again = edited;
        edited_again.border = Color::BLACK;
        theme.set_colors(ThemeMode::Dark, edited_again);
        assert_eq!(*theme.colors(), edited_again);
    }

    #[test]
    fn light_dark_toggle_switches_between_a_custom_pair() {
        let (light, dark) = custom_pair();
        let mut theme = Theme::with_colors(light, dark);
        theme.light_dark_toggle();
        assert_eq!(*theme.colors(), dark);
        theme.light_dark_toggle();
        assert_eq!(*theme.colors(), light);
    }

    #[test]
    fn repeated_toggling_keeps_the_colors_in_step_with_the_mode() {
        let (light, dark) = custom_pair();
        let mut theme = Theme::with_colors(light, dark);
        for round in 0..5 {
            theme.light_dark_toggle();
            assert_eq!(
                (theme.mode(), *theme.colors()),
                (ThemeMode::Dark, dark),
                "{round}"
            );
            theme.light_dark_toggle();
            assert_eq!(
                (theme.mode(), *theme.colors()),
                (ThemeMode::Light, light),
                "{round}"
            );
        }
    }

    #[test]
    fn a_font_size_that_is_positive_and_finite_keeps_its_rem_value() {
        assert_eq!(Theme::font_size(20.0), FontSize::Rem(1.0));
        assert_eq!(Theme::font_size(15.0), FontSize::Rem(0.75));
        assert_eq!(Theme::font_size(12.5), FontSize::Rem(0.625));
        assert_eq!(Theme::font_size(0.5), FontSize::Rem(0.025));
        assert_eq!(
            Theme::font_size(f32::MAX),
            FontSize::Rem(f32::MAX / DEFAULT_REM_SIZE_PX)
        );
    }

    #[test]
    fn a_font_size_that_cannot_be_a_text_size_falls_back_to_the_body_size() {
        let body = FontSize::Rem(FALLBACK_FONT_SIZE_PX / DEFAULT_REM_SIZE_PX);
        assert_eq!(body, FontSize::Rem(0.75));
        for px in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            0.0,
            -0.0,
            -1.0,
            -15.0,
            f32::MIN,
        ] {
            assert_eq!(Theme::font_size(px), body, "{px}");
        }
    }

    #[test]
    fn the_large_shadow_is_dark_in_both_themes() {
        for colors in [DEFAULT_LIGHT_THEME_COLORS, DEFAULT_DARK_THEME_COLORS] {
            let shadow = colors.large_shadow.to_srgba();
            assert!(shadow.red < 0.3 && shadow.green < 0.3 && shadow.blue < 0.3);
        }
    }

    #[test]
    fn the_contrast_ratio_matches_the_wcag_extremes() {
        let ratio = contrast_ratio(Color::BLACK, Color::WHITE);
        assert!((ratio - 21.0).abs() < 0.01, "{ratio}");
        assert!((contrast_ratio(Color::WHITE, Color::WHITE) - 1.0).abs() < 0.001);
    }

    #[test]
    fn a_selected_row_is_colored_unlike_a_hovered_one() {
        for c in [DEFAULT_LIGHT_THEME_COLORS, DEFAULT_DARK_THEME_COLORS] {
            assert_ne!(c.selected_item, c.hovered_item);
            assert_ne!(c.selected_hovered_item, c.hovered_item);
            assert_ne!(c.selected_hovered_item, c.selected_item);
        }
    }

    /// Exempt: `text_disabled`, `text_tertiary` and the decorative colors (`border`, `divider`,
    /// `chip_border`, `accent_subtle_bar`, `slider_track`).
    #[test]
    fn the_default_themes_meet_wcag_aa_contrast() {
        let mut failures = Vec::new();
        for (theme, c) in [
            ("light", DEFAULT_LIGHT_THEME_COLORS),
            ("dark", DEFAULT_DARK_THEME_COLORS),
        ] {
            let pressed_on = ButtonState::new(false, true, true, Some(&ToggleState(true)));
            let pressed_icon = look(&c, Tone::Neutral, IconButtonSize::Regular, pressed_on);
            let text = [
                (
                    "pressed on PushButton",
                    push_button::ink_for(&c, pressed_on),
                    push_button::background_for(&c, pressed_on),
                ),
                (
                    "pressed on IconButton",
                    pressed_icon.icon.color(&c),
                    pressed_icon.background,
                ),
                (
                    "text_primary on background_primary",
                    c.text_primary,
                    c.background_primary,
                ),
                (
                    "text_primary on card_surface",
                    c.text_primary,
                    c.card_surface,
                ),
                (
                    "text_secondary on background_primary",
                    c.text_secondary,
                    c.background_primary,
                ),
                (
                    "text_secondary on card_surface",
                    c.text_secondary,
                    c.card_surface,
                ),
                (
                    "warning_text on background_primary",
                    c.warning_text,
                    c.background_primary,
                ),
                ("info_text on card_surface", c.info_text, c.card_surface),
                (
                    "warning_text on card_surface",
                    c.warning_text,
                    c.card_surface,
                ),
                (
                    "text_primary on hovered_item",
                    c.text_primary,
                    c.hovered_item,
                ),
                (
                    "text_primary on pressed_background",
                    c.text_primary,
                    c.pressed_background,
                ),
                (
                    "text_primary on hovered_selected_item",
                    c.text_primary,
                    c.hovered_selected_item,
                ),
                (
                    "text_primary on selected_item",
                    c.text_primary,
                    c.selected_item,
                ),
                (
                    "text_primary on selected_hovered_item",
                    c.text_primary,
                    c.selected_hovered_item,
                ),
                ("accent_text on accent", c.accent_text, c.accent),
                (
                    "accent_subtle_text on accent_subtle",
                    c.accent_subtle_text,
                    c.accent_subtle,
                ),
                (
                    "accent_subtle_text on accent_subtle_hovered",
                    c.accent_subtle_text,
                    c.accent_subtle_hovered,
                ),
                ("danger_text on danger", c.danger_text, c.danger),
                (
                    "danger_hover_text on background_primary",
                    c.danger_hover_text,
                    c.background_primary,
                ),
                (
                    "warning_text on warning_background",
                    c.warning_text,
                    c.warning_background,
                ),
                (
                    "info_text on info_background",
                    c.info_text,
                    c.info_background,
                ),
                (
                    "wait_text on wait_background",
                    c.wait_text,
                    c.wait_background,
                ),
                (
                    "pill_text on pill_background",
                    c.pill_text,
                    c.pill_background,
                ),
                ("chip_on_ink on chip_on", c.chip_on_ink, c.chip_on),
                (
                    "text_secondary on background_primary (chip)",
                    c.text_secondary,
                    c.background_primary,
                ),
                (
                    "segmented_selected_text on segmented_selected",
                    c.segmented_selected_text,
                    c.segmented_selected,
                ),
                (
                    "text_primary on segmented_track",
                    c.text_primary,
                    c.segmented_track,
                ),
                ("link on background_primary", c.link, c.background_primary),
                (
                    "link_selected on background_primary",
                    c.link_selected,
                    c.background_primary,
                ),
                (
                    "note text_secondary on hovered_item",
                    note_ink(&c, NoteTone::Secondary, c.hovered_item),
                    c.hovered_item,
                ),
                (
                    "note warning_text on hovered_item",
                    note_ink(&c, NoteTone::Warning, c.hovered_item),
                    c.hovered_item,
                ),
                (
                    "note text_secondary on hovered_selected_item",
                    note_ink(&c, NoteTone::Secondary, c.hovered_selected_item),
                    c.hovered_selected_item,
                ),
                (
                    "note warning_text on hovered_selected_item",
                    note_ink(&c, NoteTone::Warning, c.hovered_selected_item),
                    c.hovered_selected_item,
                ),
                (
                    "note text_secondary on selected_item",
                    note_ink(&c, NoteTone::Secondary, c.selected_item),
                    c.selected_item,
                ),
                (
                    "note warning_text on selected_item",
                    note_ink(&c, NoteTone::Warning, c.selected_item),
                    c.selected_item,
                ),
                (
                    "note text_secondary on selected_hovered_item",
                    note_ink(&c, NoteTone::Secondary, c.selected_hovered_item),
                    c.selected_hovered_item,
                ),
                (
                    "note warning_text on selected_hovered_item",
                    note_ink(&c, NoteTone::Warning, c.selected_hovered_item),
                    c.selected_hovered_item,
                ),
                (
                    "text_secondary on segmented_track",
                    c.text_secondary,
                    c.segmented_track,
                ),
                (
                    "text_secondary on pill_background",
                    c.text_secondary,
                    c.pill_background,
                ),
            ];
            for (name, fg, bg) in text {
                let ratio = contrast_ratio(fg, bg);
                if ratio < 4.5 {
                    failures.push(format!("{theme}: {name} is {ratio:.2}, needs 4.5"));
                }
            }
            let non_text = [
                (
                    "focus_ring on background_primary",
                    c.focus_ring,
                    c.background_primary,
                ),
                (
                    "selection_ring on background_primary",
                    c.selection_ring,
                    c.background_primary,
                ),
                (
                    "slider_fill on background_primary",
                    c.slider_fill,
                    c.background_primary,
                ),
                ("slider_fill on card_surface", c.slider_fill, c.card_surface),
                ("slider_fill on slider_track", c.slider_fill, c.slider_track),
                (
                    "progress_fill on slider_track",
                    c.progress_fill,
                    c.slider_track,
                ),
                (
                    "warning_border on background_primary",
                    c.warning_border,
                    c.background_primary,
                ),
                (
                    "warning_border on card_surface",
                    c.warning_border,
                    c.card_surface,
                ),
            ];
            let toast_accents = [ToastTone::Info, ToastTone::Warning, ToastTone::Problem]
                .iter()
                .filter_map(|tone| tone.accent())
                .map(|accent| {
                    (
                        "toast accent on background_primary",
                        accent.color(&c),
                        c.background_primary,
                    )
                });
            for (name, fg, bg) in non_text.into_iter().chain(toast_accents) {
                let ratio = contrast_ratio(fg, bg);
                if ratio < 3.0 {
                    failures.push(format!("{theme}: {name} is {ratio:.2}, needs 3"));
                }
            }
            let tones = [Tone::Neutral, Tone::Warning, Tone::Danger];
            for tone in tones {
                for (pressed, hovered, on) in iproduct!([false, true], [false, true], [false, true])
                {
                    let state = ButtonState::new(false, pressed, hovered, Some(&ToggleState(on)));
                    let look = push_button::look(&c, tone, state);
                    let ratio = contrast_ratio(look.ink, look.background);
                    if ratio < 4.5 {
                        failures.push(format!(
                            "{theme}: {tone:?} PushButton (pressed {pressed}, hovered {hovered}, \
                             on {on}) is {ratio:.2}, needs 4.5"
                        ));
                    }
                }
            }
            let sizes = [
                IconButtonSize::Regular,
                IconButtonSize::Small,
                IconButtonSize::Large,
            ];
            for (tone, size) in iproduct!(tones, sizes) {
                // A finger presses without hovering.
                for (hovered, on) in iproduct!([false, true], [false, true]) {
                    let state = ButtonState::new(false, true, hovered, Some(&ToggleState(on)));
                    let pressed = look(&c, tone, size, state);
                    let ratio = contrast_ratio(pressed.icon.color(&c), pressed.background);
                    if ratio < 3.0 {
                        failures.push(format!(
                            "{theme}: pressed {tone:?} {size:?} IconButton (hovered {hovered}, \
                             on {on}) is {ratio:.2}, needs 3"
                        ));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}
