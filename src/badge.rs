//! `Badge`: a count on the top-right corner of a button.

use bevy::a11y::AccessibilityNode;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::text::{DEFAULT_REM_SIZE_PX, LineBreak, TextLayout};

use crate::select::{ChangedItems, ChangedRows, Item};
use crate::theme::Theme;
use crate::toolbar::{Tool, ToolbarButton};
use crate::tooltip::TooltipDescription;

/// The height and minimum width of a badge, in logical pixels at the default rem size.
const BADGE_SIZE_PX: f32 = 16.0;
/// The padding to the left and right of the text of a badge, in logical pixels.
const BADGE_PADDING_PX: f32 = 4.0;
/// How far the badge sticks out of the top and right edge of its button, in logical pixels.
const BADGE_OFFSET_PX: f32 = -2.0;
/// The text size of a badge, in logical pixels.
const BADGE_FONT_SIZE_PX: f32 = 10.0;

/// Registers the systems of [`Badge`].
#[derive(Copy, Clone, Debug)]
pub struct BadgePlugin;

impl Plugin for BadgePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (mirror_item_badges, sync_badges).chain());
    }
}

/// What a [`Badge`] says about its button.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Reflect)]
pub enum BadgeTone {
    /// An ordinary count, such as the number of trains.
    #[default]
    Neutral,
    /// Something to look at, such as the number of open warnings.
    Warning,
}

/// A pill with a count or a short text on the top-right corner of a button.
///
/// Put it on an [`IconButton`](crate::icon_button::IconButton), or on the
/// [`Item<Tool>`](crate::toolbar::Tool) of a [`Toolbar`](crate::toolbar::Toolbar) to badge that
/// tool's button. Immutable: insert a new value to change it. It cannot be queried mutably:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::badge::Badge;
/// fn edit(mut widgets: Query<&mut Badge>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Clone, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable, summary_tick)]
pub struct Badge {
    /// The text of the badge, usually a count. Empty shows no badge.
    pub text: String,
    /// How the badge is colored.
    pub tone: BadgeTone,
}

impl Badge {
    /// A neutral badge showing `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tone: BadgeTone::Neutral,
        }
    }

    /// A neutral badge showing `count`; 0 shows "0".
    #[must_use]
    pub fn count(count: usize) -> Self {
        Self::new(count.to_string())
    }

    /// The same badge with `tone`.
    #[must_use]
    pub const fn with_tone(mut self, tone: BadgeTone) -> Self {
        self.tone = tone;
        self
    }
}

/// The badge node spawned under a button that has a [`Badge`], for reading.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::badge::BadgeRef;
/// let _ = BadgeRef(Entity::PLACEHOLDER);
/// ```
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::badge::BadgeRef;
/// fn change(mut refs: Query<&mut BadgeRef>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct BadgeRef(Entity);

impl BadgeRef {
    /// The badge node.
    #[must_use]
    pub const fn entity(&self) -> Entity {
        self.0
    }
}

/// The node that draws a [`Badge`].
#[derive(Component, Clone, Copy, Debug)]
struct BadgeLabel;

/// The description a badge wrote on its host, and the other one that text holds.
#[derive(Component, Debug, PartialEq, Eq)]
struct BadgeDescription {
    other: Option<String>,
    written: String,
}

/// Gives the button of a tool the [`Badge`] of its item, and takes it off when the item has
/// none.
fn mirror_item_badges(
    changed_items: ChangedItems<Tool>,
    changed_badges: ChangedRows<Badge, With<Item<Tool>>>,
    new_buttons: Query<Entity, Changed<ToolbarButton>>,
    mut removed: RemovedComponents<Badge>,
    buttons: Query<(Entity, &ToolbarButton, Option<&Badge>)>,
    items: Query<Option<&Badge>, With<Item<Tool>>>,
    mut touched: Local<HashSet<Entity>>,
    mut commands: Commands,
) {
    touched.clear();
    touched.extend(
        changed_items
            .iter()
            .map(|(item, _)| item)
            .chain(changed_badges.iter())
            .chain(removed.read()),
    );
    let new_buttons: Vec<Entity> = new_buttons.iter().collect();
    if touched.is_empty() && new_buttons.is_empty() {
        return;
    }
    let mut mirror = |entity: Entity, button: &ToolbarButton, current: Option<&Badge>| {
        let wanted = items.get(button.item()).ok().flatten();
        if wanted == current {
            return;
        }
        match wanted {
            Some(badge) => commands.entity(entity).insert(badge.clone()),
            None => commands.entity(entity).remove::<Badge>(),
        };
    };
    for entity in new_buttons {
        if let Ok((entity, button, current)) = buttons.get(entity) {
            mirror(entity, button, current);
        }
    }
    if touched.is_empty() {
        return;
    }
    for entity in &*touched {
        if let Ok((entity, button, current)) = buttons.get(*entity) {
            mirror(entity, button, current);
        }
    }
    for (entity, button, current) in &buttons {
        if touched.contains(&button.item()) {
            mirror(entity, button, current);
        }
    }
}

fn badge_font(theme: &Theme) -> TextFont {
    TextFont {
        font: theme.body_font.clone().into(),
        font_size: Theme::font_size(BADGE_FONT_SIZE_PX),
        weight: FontWeight::SEMIBOLD,
        ..default()
    }
}

fn badge_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        top: Val::Px(BADGE_OFFSET_PX),
        right: Val::Px(BADGE_OFFSET_PX),
        height: Val::Rem(BADGE_SIZE_PX / DEFAULT_REM_SIZE_PX),
        min_width: Val::Rem(BADGE_SIZE_PX / DEFAULT_REM_SIZE_PX),
        padding: UiRect::horizontal(Val::Px(BADGE_PADDING_PX)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::all(Val::Rem(BADGE_SIZE_PX / 2.0 / DEFAULT_REM_SIZE_PX)),
        ..default()
    }
}

/// Describes the host by its other description and then the badge's text; without a badge, by
/// the other description alone.
fn describe_host(
    host: Entity,
    badge: Option<&Badge>,
    access: &mut Mut<AccessibilityNode>,
    record: Option<&BadgeDescription>,
    tooltip: Option<&TooltipDescription>,
    commands: &mut Commands,
) {
    let current = access.description();
    // Any other text was written since, by the app or a widget.
    let ours = record.filter(|record| current == Some(record.written.as_str()));
    let Some(badge) = badge else {
        if let Some(ours) = ours {
            match &ours.other {
                Some(other) => access.set_description(other.as_str()),
                None => access.clear_description(),
            }
        }
        if record.is_some() {
            commands.entity(host).remove::<BadgeDescription>();
        }
        return;
    };
    let other = ours.map_or_else(
        || {
            current
                .filter(|&text| !text.is_empty() && tooltip.is_none_or(|tooltip| tooltip.0 != text))
        },
        |ours| ours.other.as_deref(),
    );
    let wanted = BadgeDescription {
        written: other.map_or_else(
            || badge.text.clone(),
            |other| format!("{other}, {}", badge.text),
        ),
        other: other.map(str::to_owned),
    };
    if current != Some(wanted.written.as_str()) {
        access.set_description(wanted.written.as_str());
    }
    if record != Some(&wanted) {
        commands.entity(host).insert(wanted);
    }
}

/// Spawns, updates and despawns the badge node of every button to match its [`Badge`] and the
/// theme.
fn sync_badges(
    theme: Res<Theme>,
    mut removed: RemovedComponents<Badge>,
    mut touched: Local<HashSet<Entity>>,
    mut hosts: ParamSet<(
        Query<
            Entity,
            (
                With<Node>,
                Or<(With<Badge>, With<BadgeRef>)>,
                Or<(Changed<Badge>, Added<Node>, Changed<AccessibilityNode>)>,
            ),
        >,
        Query<
            (
                Entity,
                Option<&Badge>,
                Option<&BadgeRef>,
                Option<&mut AccessibilityNode>,
                Option<&BadgeDescription>,
                Option<&TooltipDescription>,
            ),
            (With<Node>, Or<(With<Badge>, With<BadgeRef>)>),
        >,
    )>,
    mut labels: Query<
        (
            &mut Text,
            &mut TextColor,
            &mut BackgroundColor,
            &mut TextFont,
        ),
        With<BadgeLabel>,
    >,
    mut commands: Commands,
) {
    touched.clear();
    touched.extend(hosts.p0().iter().chain(removed.read()));
    let all = theme.is_changed();
    if !all && touched.is_empty() {
        return;
    }
    let colors = theme.colors();
    let wanted: Vec<Entity> = if all {
        hosts.p1().iter().map(|host| host.0).collect()
    } else {
        touched.iter().copied().collect()
    };
    let mut hosts = hosts.p1();
    for host in wanted {
        let Ok((host, badge, badge_ref, access, record, tooltip)) = hosts.get_mut(host) else {
            continue;
        };
        let badge = badge.filter(|b| !b.text.is_empty());
        if let Some(mut access) = access {
            describe_host(host, badge, &mut access, record, tooltip, &mut commands);
        }
        let Some(badge) = badge else {
            if let Some(BadgeRef(label)) = badge_ref {
                commands.entity(*label).despawn();
                commands.entity(host).remove::<BadgeRef>();
            }
            continue;
        };
        let (background, text_color) = match badge.tone {
            BadgeTone::Neutral => (colors.pill_background, colors.pill_text),
            BadgeTone::Warning => (colors.warning_text, colors.warning_background),
        };
        if let Some((mut text, mut color, mut fill, mut font)) =
            badge_ref.and_then(|r| labels.get_mut(r.0).ok())
        {
            if text.0 != badge.text {
                badge.text.clone_into(&mut text.0);
            }
            color.set_if_neq(TextColor(text_color));
            fill.set_if_neq(BackgroundColor(background));
            if theme.is_changed() {
                font.set_if_neq(badge_font(&theme));
            }
        } else if badge_ref.is_none() {
            let label = commands
                .spawn((
                    Name::new("Badge"),
                    BadgeLabel,
                    badge_node(),
                    BackgroundColor(background),
                    Text::new(badge.text.clone()),
                    TextColor(text_color),
                    badge_font(&theme),
                    TextLayout {
                        linebreak: LineBreak::NoWrap,
                        justify: Justify::Center,
                    },
                    Pickable::IGNORE,
                    ChildOf(host),
                ))
                .id();
            commands.entity(host).insert(BadgeRef(label));
        }
    }
}
