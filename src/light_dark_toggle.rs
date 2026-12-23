//! `LightDarkToggle`: a three-way light / system / dark switch that needs no configuration.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::{InteractionDisabled, Selected};
use bevy::ui_widgets::{Activate, Button};
use bevy::window::{PrimaryWindow, WindowTheme, WindowThemeChanged};

use crate::HoverLock;
use crate::button::restyle_on;
use crate::focus::{
    AccessibilitySync, RovingGroup, RovingItem, TabStop, sync_label, sync_role, sync_toggled,
};
use crate::glyph_images::{GlyphKey, shared};
use crate::indicator::{self, Indicator};
use crate::list::sync_selected;
use crate::segmented_control::segment_colors;
use crate::theme::{Theme, ThemeMode};

const OPTION_HEIGHT: f32 = 28.0;
const OPTION_SIDE_PADDING: f32 = 10.0;
const TRACK_PADDING: f32 = 3.0;
const OPTION_GAP: f32 = 2.0;
const ICON_GAP: f32 = 6.0;
const ICON_SIZE: u32 = 16;
const OPTION_FONT_SIZE: f32 = 13.0;
const DEFAULT_NAME: &str = "Theme";

/// Registers the systems and observers of [`LightDarkToggle`].
#[derive(Debug, Copy, Clone)]
pub struct LightDarkTogglePlugin;

impl Plugin for LightDarkTogglePlugin {
    fn build(&self, app: &mut App) {
        // The primary window exists before this plugin, so no `Add<Window>` observer sees it.
        let preset: Vec<Entity> = app
            .world_mut()
            .query::<(Entity, &Window)>()
            .iter(app.world())
            .filter(|(_, window)| window.window_theme.is_some())
            .map(|(entity, _)| entity)
            .collect();
        for entity in preset {
            app.world_mut().entity_mut(entity).insert(PresetWindowTheme);
        }
        app.init_resource::<SystemTheme>()
            .add_observer(mark_preset_window_theme)
            .add_observer(on_insert_labels)
            .add_observer(on_remove_labels)
            .add_message::<WindowThemeChanged>()
            .add_systems(PreUpdate, track_system_theme)
            .add_systems(
                Update,
                (
                    apply_preference
                        .run_if(resource_exists::<ThemePreference>)
                        .run_if(preference_or_system_changed),
                    apply_window_theme.run_if(resource_exists::<ThemePreference>),
                    (|| None::<Entity>)
                        .pipe(theme_toggles)
                        .run_if(theme_toggles_stale),
                    indicator::spawn::<OptionIndicator, LightDarkToggle>,
                    indicator::animate::<OptionIndicator, LightDarkToggle, LightDarkOption>,
                )
                    .chain(),
            )
            .add_systems(PostUpdate, sync_accessibility.in_set(AccessibilitySync));
        restyle_on::<LightDarkOption, InteractionDisabled, _>(app, restyle_toggle_of);
        app.register_type::<LightDarkToggle>()
            .register_type::<LightDarkOption>()
            .register_type::<LightDarkLabels>()
            .register_type::<ThemePreference>()
            .register_type::<SystemTheme>();
    }
}

/// Which colors the app wants: its [`Theme`] follows this.
///
/// Without this resource nothing touches the [`Theme`]'s mode or the window.
#[derive(Resource, Debug, Copy, Clone, Default, PartialEq, Eq, Reflect)]
#[reflect(Resource)]
pub enum ThemePreference {
    /// Always the light colors.
    Light,
    /// The light or dark colors as the system says (light when unknown).
    #[default]
    System,
    /// Always the dark colors.
    Dark,
}

impl ThemePreference {
    /// The label of its option in a [`LightDarkToggle`] without [`LightDarkLabels`].
    const fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::System => "System",
            Self::Dark => "Dark",
        }
    }
}

/// The texts of a [`LightDarkToggle`], put beside it.
///
/// Without it, or once it is removed, they are those of [`LightDarkLabels::default`].
#[derive(Component, Debug, Clone, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct LightDarkLabels {
    /// The label of the light option.
    pub light: String,
    /// The label of the option that follows the system.
    pub system: String,
    /// The label of the dark option.
    pub dark: String,
    /// The accessible name of the toggle.
    pub name: String,
}

impl Default for LightDarkLabels {
    fn default() -> Self {
        Self {
            light: ThemePreference::Light.label().to_owned(),
            system: ThemePreference::System.label().to_owned(),
            dark: ThemePreference::Dark.label().to_owned(),
            name: DEFAULT_NAME.to_owned(),
        }
    }
}

fn option_text(labels: Option<&LightDarkLabels>, preference: ThemePreference) -> &str {
    labels.map_or_else(
        || preference.label(),
        |labels| match preference {
            ThemePreference::Light => &labels.light,
            ThemePreference::System => &labels.system,
            ThemePreference::Dark => &labels.dark,
        },
    )
}

fn toggle_name(labels: Option<&LightDarkLabels>) -> &str {
    labels.map_or(DEFAULT_NAME, |labels| &labels.name)
}

fn on_insert_labels(insert: On<Insert<LightDarkLabels>>, mut commands: Commands) {
    commands.run_system_cached_with(apply_labels, insert.entity);
}

fn on_remove_labels(remove: On<Remove<LightDarkLabels>>, mut commands: Commands) {
    commands.run_system_cached_with(apply_labels, remove.entity);
}

fn apply_labels(
    toggle: In<Entity>,
    mut toggles: Query<
        (Option<&LightDarkLabels>, &mut AccessibilityNode),
        (With<LightDarkToggle>, Without<LightDarkOption>),
    >,
    mut options: Query<
        (&LightDarkOption, &ChildOf, &mut AccessibilityNode),
        Without<LightDarkToggle>,
    >,
    mut texts: Query<(&ChildOf, &mut Text), With<OptionLabel>>,
) {
    let Ok((labels, mut node)) = toggles.get_mut(toggle.0) else {
        return;
    };
    sync_label(&mut node, toggle_name(labels));
    for (child_of, mut text) in &mut texts {
        let Ok((option, parent, mut node)) = options.get_mut(child_of.parent()) else {
            continue;
        };
        if parent.parent() != toggle.0 {
            continue;
        }
        let wanted = option_text(labels, option.preference);
        if text.0 != wanted {
            wanted.clone_into(&mut text.0);
        }
        sync_label(&mut node, wanted);
    }
}

/// The light or dark setting of the system, or `None` when no window has told.
#[derive(Resource, Debug, Copy, Clone, Default, PartialEq, Eq, Reflect)]
#[reflect(Resource)]
pub struct SystemTheme(pub Option<ThemeMode>);

const fn mode_of(theme: WindowTheme) -> ThemeMode {
    match theme {
        WindowTheme::Light => ThemeMode::Light,
        WindowTheme::Dark => ThemeMode::Dark,
    }
}

/// Marks a window spawned with a fixed theme, which is not the system's.
#[derive(Component, Debug, Copy, Clone)]
struct PresetWindowTheme;

fn mark_preset_window_theme(add: On<Add<Window>>, windows: Query<&Window>, mut commands: Commands) {
    if windows
        .get(add.entity)
        .is_ok_and(|w| w.window_theme.is_some())
    {
        commands.entity(add.entity).insert(PresetWindowTheme);
    }
}

/// Keeps [`SystemTheme`] up to date from the primary window only.
fn track_system_theme(
    mut changes: MessageReader<WindowThemeChanged>,
    windows: Query<(Entity, &Window, Has<PresetWindowTheme>), With<PrimaryWindow>>,
    mut system: ResMut<SystemTheme>,
    mut probed: Local<Option<Entity>>,
) {
    let primary = windows.iter().next();
    if let Some((entity, window, preset)) = primary
        && *probed != Some(entity)
    {
        *probed = Some(entity);
        if !preset && let Some(theme) = window.window_theme {
            system.set_if_neq(SystemTheme(Some(mode_of(theme))));
        }
    }
    let primary = primary.map(|(entity, ..)| entity);
    for change in changes.read() {
        if Some(change.window) == primary {
            system.set_if_neq(SystemTheme(Some(mode_of(change.theme))));
        }
    }
}

/// Puts the [`Theme`] in the mode the preference and the system ask for.
fn apply_preference(
    preference: Res<ThemePreference>,
    system: Res<SystemTheme>,
    mut theme: ResMut<Theme>,
) {
    let mode = match *preference {
        ThemePreference::Light => ThemeMode::Light,
        ThemePreference::Dark => ThemeMode::Dark,
        ThemePreference::System => system.0.unwrap_or(ThemeMode::Light),
    };
    if theme.mode() != mode {
        theme.set_mode(mode);
    }
}

/// Makes the primary window adopt the preference.
///
/// Marks a window [`PresetWindowTheme`] before [`track_system_theme`] reads it, or our theme reads as the system's.
fn apply_window_theme(
    preference: Res<ThemePreference>,
    mut windows: Query<(Entity, &mut Window, Has<PresetWindowTheme>), With<PrimaryWindow>>,
    mut commands: Commands,
) {
    let wanted = match *preference {
        ThemePreference::Light => Some(WindowTheme::Light),
        ThemePreference::Dark => Some(WindowTheme::Dark),
        ThemePreference::System => None,
    };
    for (entity, mut window, preset) in &mut windows {
        if window.window_theme != wanted {
            if wanted.is_some() && !preset {
                commands.entity(entity).insert(PresetWindowTheme);
            }
            window.window_theme = wanted;
        }
    }
}

fn own_node() -> Node {
    Node {
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        align_self: AlignSelf::FlexStart,
        padding: UiRect::all(Val::Px(TRACK_PADDING)),
        column_gap: Val::Px(OPTION_GAP),
        ..default()
    }
}

/// A switch between light, the system's setting and dark, with an icon and a label on each.
///
/// Spawn it and nothing else: it sets the [`ThemePreference`], which sets the [`Theme`]'s mode.
/// Put [`LightDarkLabels`] beside it to change its texts.
#[derive(Component, Debug, Copy, Clone, Default, Reflect)]
#[reflect(Component)]
#[component(on_add = Self::on_add)]
#[require(
    Name::new("LightDarkToggle"),
    Node = own_node(),
    BackgroundColor::default(),
    AccessibilityNode = AccessibilityNode::from(accesskit::Node::new(Role::RadioGroup)),
    RovingGroup = RovingGroup::marked_radio(),
)]
pub struct LightDarkToggle;

/// One option of a [`LightDarkToggle`]: a button that sets the [`ThemePreference`].
#[derive(Component, Debug, Copy, Clone, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[require(
    Name::new("LightDarkOption"),
    Button,
    Hovered,
    TabStop,
    BackgroundColor::default()
)]
pub struct LightDarkOption {
    /// What this option asks for.
    pub preference: ThemePreference,
}

/// The highlight behind the selected option of a [`LightDarkToggle`].
#[derive(Component, Debug, Copy, Clone)]
#[require(Name::new("OptionIndicator"), Node, BackgroundColor::default())]
struct OptionIndicator {
    owner: Entity,
}

impl Indicator for OptionIndicator {
    fn of(owner: Entity) -> Self {
        Self { owner }
    }

    fn owner(&self) -> Entity {
        self.owner
    }
}

#[derive(Component, Debug, Copy, Clone)]
struct OptionIcon;

#[derive(Component, Debug, Copy, Clone)]
struct OptionLabel;

impl LightDarkToggle {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(
            world,
            context.entity,
            own_node(),
            padding,
            column_gap,
            align_items
        );
        if world.get_resource::<ThemePreference>().is_none() {
            world.commands().insert_resource(ThemePreference::default());
        }
        let current = world
            .get_resource::<ThemePreference>()
            .copied()
            .unwrap_or_default();
        let icons = if world.contains_resource::<Assets<Image>>() {
            [
                Some(shared(&mut world, GlyphKey::Sun, || icon_image(Glyph::Sun))),
                Some(shared(&mut world, GlyphKey::Computer, || {
                    icon_image(Glyph::Computer)
                })),
                Some(shared(&mut world, GlyphKey::Moon, || {
                    icon_image(Glyph::Moon)
                })),
            ]
        } else {
            [None, None, None]
        };
        let toggle = context.entity;
        let labels = world.get::<LightDarkLabels>(toggle).cloned();
        let mut commands = world.commands();
        for (preference, icon) in [
            ThemePreference::Light,
            ThemePreference::System,
            ThemePreference::Dark,
        ]
        .into_iter()
        .zip(icons)
        {
            let option_id = commands.spawn_empty().id();
            let mut option = commands.entity(option_id);
            option.insert((
                LightDarkOption { preference },
                RovingItem::new(toggle, option_id),
                Node::default(),
                ChildOf(toggle),
            ));
            option
                .observe(
                    move |_: On<Activate>, mut preference_res: ResMut<ThemePreference>| {
                        preference_res.set_if_neq(preference);
                    },
                )
                .with_children(|parent| {
                    parent.spawn((
                        OptionIcon,
                        ImageNode::new(icon.unwrap_or_default()),
                        Node {
                            width: Val::Px(ICON_SIZE as f32),
                            height: Val::Px(ICON_SIZE as f32),
                            margin: UiRect::right(Val::Px(ICON_GAP)),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    parent.spawn((
                        Text::new(option_text(labels.as_ref(), preference)),
                        OptionLabel,
                        Pickable::IGNORE,
                    ));
                });
            if preference == current {
                option.insert(Selected);
            }
        }
        commands.run_system_cached_with(theme_toggles, Some(toggle));
    }
}

#[derive(Clone, Copy)]
enum Glyph {
    Sun,
    Computer,
    Moon,
}

fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn box_distance(p: Vec2, half: Vec2) -> f32 {
    let q = p.abs() - half;
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
}

/// The signed distance of a point of the icon to the shape: negative inside.
fn shape_distance(icon: Glyph, p: Vec2) -> f32 {
    let center = Vec2::splat(ICON_SIZE as f32 / 2.0);
    match icon {
        Glyph::Sun => {
            let disc = p.distance(center) - 3.2;
            (0..8).fold(disc, |d, i| {
                let direction = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
                let ray =
                    segment_distance(p, center + direction * 5.2, center + direction * 7.0) - 0.7;
                d.min(ray)
            })
        }
        Glyph::Moon => {
            let disc = p.distance(center) - 6.0;
            let bite = p.distance(center + Vec2::new(3.2, -2.6)) - 5.0;
            disc.max(-bite)
        }
        Glyph::Computer => {
            let screen = box_distance(p - Vec2::new(8.0, 6.5), Vec2::new(6.5, 4.5)).abs() - 0.75;
            let stem = box_distance(p - Vec2::new(8.0, 12.0), Vec2::new(0.9, 1.5));
            let base = box_distance(p - Vec2::new(8.0, 13.6), Vec2::new(3.8, 0.8));
            screen.min(stem).min(base)
        }
    }
}

fn icon_image(icon: Glyph) -> Image {
    let mut data = vec![0u8; (ICON_SIZE * ICON_SIZE * 4) as usize];
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let coverage = (0.5 - shape_distance(icon, p)).clamp(0.0, 1.0);
            let at = ((y * ICON_SIZE + x) * 4) as usize;
            if let Some(pixel) = data.get_mut(at..at + 4) {
                #[expect(
                    clippy::cast_sign_loss,
                    reason = "coverage is clamped to 0..=1, so the alpha is 0..=255"
                )]
                let alpha = (coverage * 255.0).round() as u8;
                pixel.copy_from_slice(&[255, 255, 255, alpha]);
            }
        }
    }
    Image::new(
        Extent3d {
            width: ICON_SIZE,
            height: ICON_SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn preference_or_system_changed(
    preference: Option<Res<ThemePreference>>,
    system: Res<SystemTheme>,
) -> bool {
    system.is_changed() || preference.is_some_and(|preference| preference.is_changed())
}

fn theme_toggles_stale(
    theme: Res<Theme>,
    preference: Option<Res<ThemePreference>>,
    hovered: Query<(), (With<LightDarkOption>, Changed<Hovered>)>,
) -> bool {
    theme.is_changed()
        || preference.is_some_and(|preference| preference.is_changed())
        || !hovered.is_empty()
}

fn restyle_toggle_of(option: In<Option<Entity>>, parents: Query<&ChildOf>, mut commands: Commands) {
    if let Some(Ok(child_of)) = option.0.map(|option| parents.get(option)) {
        commands.run_system_cached_with(theme_toggles, Some(child_of.parent()));
    }
}

fn theme_toggles(
    toggle_id: In<Option<Entity>>,
    theme: Res<Theme>,
    preference: Option<Res<ThemePreference>>,
    mut toggles: Query<
        (Entity, &mut Node, &mut BackgroundColor),
        (
            With<LightDarkToggle>,
            Without<LightDarkOption>,
            Without<OptionIndicator>,
        ),
    >,
    mut options: Query<
        (
            Entity,
            &ChildOf,
            &LightDarkOption,
            &Hovered,
            Has<InteractionDisabled>,
            &mut Node,
            &mut BackgroundColor,
        ),
        (Without<LightDarkToggle>, Without<OptionIndicator>),
    >,
    mut indicators: Query<
        (&OptionIndicator, &mut Node, &mut BackgroundColor),
        (Without<LightDarkToggle>, Without<LightDarkOption>),
    >,
    mut icons: Query<(&ChildOf, &mut ImageNode), With<OptionIcon>>,
    mut labels: Query<(&ChildOf, &mut TextColor, &mut TextFont), With<OptionLabel>>,
    selected: Query<(), With<Selected>>,
    mut commands: Commands,
    hover_lock: Res<HoverLock>,
) {
    for (toggle, mut node, mut background) in &mut toggles {
        if toggle_id.0.is_some_and(|id| id != toggle) {
            continue;
        }
        let mut styled = node.clone();
        styled.border_radius = BorderRadius::all(theme.control_radius);
        // Write only on a difference: any write lays the tree out again.
        node.set_if_neq(styled);
        background.set_if_neq(BackgroundColor(theme.colors().segmented_track));
    }

    let preference = preference.map(|p| *p);
    let mut colors = Vec::new();
    for (option_id, child_of, option, hovered, disabled, mut node, mut background) in &mut options {
        if toggle_id.0.is_some_and(|id| id != child_of.parent()) {
            continue;
        }
        let is_selected = preference == Some(option.preference);
        if is_selected != selected.contains(option_id) {
            sync_selected(&mut commands, option_id, !is_selected, is_selected);
        }
        let mut styled = node.clone();
        styled.height = Val::Px(OPTION_HEIGHT);
        styled.padding = UiRect::axes(Val::Px(OPTION_SIDE_PADDING), Val::ZERO);
        styled.align_items = AlignItems::Center;
        styled.justify_content = JustifyContent::Center;
        styled.border_radius = BorderRadius::all(theme.control_radius);
        node.set_if_neq(styled);
        background.set_if_neq(BackgroundColor(Color::NONE));
        let ink = if disabled {
            theme.colors().text_disabled
        } else {
            segment_colors(theme.colors(), is_selected, hover_lock.hovered(*hovered)).1
        };
        colors.push((option_id, ink));
    }

    for (indicator, mut node, mut background) in &mut indicators {
        if toggle_id.0.is_some_and(|id| id != indicator.owner) {
            continue;
        }
        let mut styled = node.clone();
        styled.border_radius = BorderRadius::all(theme.control_radius);
        node.set_if_neq(styled);
        background.set_if_neq(BackgroundColor(OptionIndicator::color(&theme)));
    }

    for (child_of, mut image) in &mut icons {
        if let Some((_, ink)) = colors.iter().find(|(id, _)| *id == child_of.parent()) {
            image.color = *ink;
        }
    }
    for (child_of, mut text_color, mut text_font) in &mut labels {
        let Some((_, ink)) = colors.iter().find(|(id, _)| *id == child_of.parent()) else {
            continue;
        };
        text_color.set_if_neq(TextColor(*ink));
        // Write only on a difference: any write lays the tree out again.
        text_font.set_if_neq(TextFont {
            font: theme.body_font.clone().into(),
            font_size: Theme::font_size(OPTION_FONT_SIZE),
            weight: FontWeight::SEMIBOLD,
            ..default()
        });
    }
}

/// Keeps the toggle a radio group and each option a radio button. Run after Bevy's button sync.
fn sync_accessibility(
    mut toggles: Query<
        (Option<&LightDarkLabels>, &mut AccessibilityNode),
        (
            With<LightDarkToggle>,
            Without<LightDarkOption>,
            Changed<AccessibilityNode>,
        ),
    >,
    mut options: ParamSet<(
        Query<
            (&LightDarkOption, &ChildOf, &mut AccessibilityNode),
            (
                Without<LightDarkToggle>,
                Or<(Changed<AccessibilityNode>, Changed<LightDarkOption>)>,
            ),
        >,
        Query<(&LightDarkOption, &ChildOf, &mut AccessibilityNode), Without<LightDarkToggle>>,
    )>,
    labels: Query<&LightDarkLabels>,
    preference: Option<Res<ThemePreference>>,
) {
    for (labels, mut node) in &mut toggles {
        sync_role(&mut node, Role::RadioGroup);
        sync_label(&mut node, toggle_name(labels));
    }
    let current = preference.as_deref().copied();
    for (option, child_of, mut node) in &mut options.p0() {
        let labels = labels.get(child_of.parent()).ok();
        sync_option(*option, labels, &mut node, current);
    }
    if preference.as_ref().is_some_and(DetectChanges::is_changed) {
        for (option, child_of, mut node) in &mut options.p1() {
            let labels = labels.get(child_of.parent()).ok();
            sync_option(*option, labels, &mut node, current);
        }
    }
}

fn sync_option(
    option: LightDarkOption,
    labels: Option<&LightDarkLabels>,
    node: &mut Mut<AccessibilityNode>,
    current: Option<ThemePreference>,
) {
    sync_label(node, option_text(labels, option.preference));
    sync_role(node, Role::RadioButton);
    sync_toggled(node, Some(current == Some(option.preference)));
}
