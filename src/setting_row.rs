//! `SettingRow`: a title over a description on the left and a slot for a control on the right.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;

use crate::divider::Divider;
use crate::label::Label;
use crate::stack_in_column;
use crate::theme::{Theme, one_or_all};

/// Registers the systems and observers of [`SettingRow`].
#[derive(Copy, Clone, Debug)]
pub struct SettingRowPlugin;

impl Plugin for SettingRowPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                (|| None::<Entity>)
                    .pipe(theme_setting_rows)
                    .run_if(resource_changed::<Theme>),
                sync_dividers,
            ),
        );
    }
}

/// A row of a preferences panel: a title (semibold) over a description (secondary) on the left,
/// and a control on the right.
///
/// Spawn the control as a child of [`SettingRowRefs::control_slot()`] and put the rows in a
/// [`SettingRows`] column.
///
/// The component is immutable; insert a new value to change it. A `&mut` query does not compile:
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::setting_row::SettingRow;
/// fn change(mut q: Query<&mut SettingRow>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Clone, Debug, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert)]
#[require(
    Name::new("SettingRow"),
    AccessibilityNode = AccessibilityNode::from(accesskit::Node::new(Role::Group)),
    Node {
        flex_direction: FlexDirection::Column,
        align_self: AlignSelf::Stretch,
        ..default()
    },
)]
pub struct SettingRow {
    title: String,
    description: String,
}

/// The children of a [`SettingRow`], for reading.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::setting_row::SettingRowRefs;
/// # let e = Entity::PLACEHOLDER;
/// let _ = SettingRowRefs { title_id: e, description_id: e, control_slot: e, divider_id: e };
/// ```
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::setting_row::SettingRowRefs;
/// fn change(mut q: Query<&mut SettingRowRefs>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
#[component(immutable)]
pub struct SettingRowRefs {
    title_id: Entity,
    description_id: Entity,
    control_slot: Entity,
    divider_id: Entity,
}

impl SettingRowRefs {
    /// The title text.
    #[must_use]
    pub const fn title(&self) -> Entity {
        self.title_id
    }

    /// The description text.
    #[must_use]
    pub const fn description(&self) -> Entity {
        self.description_id
    }

    /// The node on the right that the app spawns the control into.
    #[must_use]
    pub const fn control_slot(&self) -> Entity {
        self.control_slot
    }

    /// The divider under the row, hidden while the row is the last of its [`SettingRows`].
    #[must_use]
    pub const fn divider(&self) -> Entity {
        self.divider_id
    }
}

/// Marks the title text of a [`SettingRow`].
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
pub struct SettingRowTitle;

/// A column of [`SettingRow`]s; the last row shows no divider.
#[derive(Component, Clone, Copy, Debug, Default, Reflect)]
#[reflect(Component)]
#[component(on_add = Self::on_add)]
#[require(
    Name::new("SettingRows"),
    Node {
        flex_direction: FlexDirection::Column,
        align_self: AlignSelf::Stretch,
        ..default()
    },
)]
pub struct SettingRows;

impl SettingRows {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        stack_in_column(&mut world, context.entity);
    }
}

impl SettingRow {
    /// A row with the given title and description.
    pub fn new(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
        }
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        stack_in_column(&mut world, context.entity);
        let Some(row) = world.entity(context.entity).get::<Self>() else {
            return;
        };
        let title = row.title.clone();
        let description = row.description.clone();
        if let Some(mut node) = world.get_mut::<AccessibilityNode>(context.entity) {
            node.set_label(title.as_str());
            // An empty description still counts as set and would keep a `Tooltip`'s out.
            if description.is_empty() {
                node.clear_description();
            } else {
                node.set_description(description.as_str());
            }
        }

        // Test for existing parts inside the command: two inserts before a flush build them once.
        let mut commands = world.commands();
        commands
            .run_system_cached_with(build_or_update_parts, (context.entity, title, description));
        commands.run_system_cached_with(theme_setting_rows, Some(context.entity));
    }
}

/// Builds the parts of a row that has none, else gives the existing ones the new text.
fn build_or_update_parts(
    input: In<(Entity, String, String)>,
    refs: Query<&SettingRowRefs>,
    mut commands: Commands,
) {
    let (entity, title, description) = input.0;
    if let Ok(refs) = refs.get(entity) {
        commands.entity(refs.title_id).insert(Text::new(title));
        commands
            .entity(refs.description_id)
            .insert(Label::secondary(description));
        return;
    }
    {
        let mut title_id = Entity::PLACEHOLDER;
        let mut description_id = Entity::PLACEHOLDER;
        let mut control_slot = Entity::PLACEHOLDER;
        let mut divider_id = Entity::PLACEHOLDER;
        commands.entity(entity).with_children(|spawner| {
            spawner
                .spawn((
                    Name::new("SettingRowContent"),
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(12.0),
                        padding: UiRect::vertical(Val::Px(12.0)),
                        ..default()
                    },
                ))
                .with_children(|content| {
                    content
                        .spawn((
                            Name::new("SettingRowText"),
                            Node {
                                flex_direction: FlexDirection::Column,
                                flex_grow: 1.0,
                                flex_basis: Val::Px(0.0),
                                row_gap: Val::Px(2.0),
                                ..default()
                            },
                        ))
                        .with_children(|text| {
                            title_id = text
                                .spawn((
                                    Text::new(title),
                                    SettingRowTitle,
                                    Node {
                                        align_self: AlignSelf::FlexStart,
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ))
                                .id();
                            description_id = text
                                .spawn((
                                    Label::secondary(description),
                                    Node {
                                        align_self: AlignSelf::FlexStart,
                                        ..default()
                                    },
                                ))
                                .id();
                        });
                    control_slot = content
                        .spawn((
                            Name::new("SettingRowControlSlot"),
                            Node {
                                align_items: AlignItems::Center,
                                flex_shrink: 0.0,
                                ..default()
                            },
                        ))
                        .id();
                });
            divider_id = spawner.spawn(Divider::horizontal()).id();
        });
        commands.entity(entity).insert(SettingRowRefs {
            title_id,
            description_id,
            control_slot,
            divider_id,
        });
    }
}

fn theme_setting_rows(
    row: In<Option<Entity>>,
    theme: Res<Theme>,
    mut rows: Query<&SettingRowRefs>,
    mut titles: Query<(&mut TextColor, &mut TextFont), With<SettingRowTitle>>,
) {
    for title_id in one_or_all(&mut rows, row.0).map(|refs| refs.title_id) {
        let Ok((mut color, mut font)) = titles.get_mut(title_id) else {
            continue;
        };
        color.set_if_neq(TextColor(theme.colors().text_primary));
        font.set_if_neq(TextFont {
            font: theme.body_font.clone().into(),
            font_size: Theme::font_size(theme.font_size_body),
            weight: FontWeight::SEMIBOLD,
            ..default()
        });
    }
}

/// Hides the divider of the last row of each [`SettingRows`] and shows it on the others.
fn sync_dividers(
    changed_columns: Query<
        Entity,
        (
            With<SettingRows>,
            Or<(Added<SettingRows>, Changed<Children>)>,
        ),
    >,
    new_rows: Query<&ChildOf, Changed<SettingRowRefs>>,
    columns: Query<&Children, With<SettingRows>>,
    rows: Query<&SettingRowRefs>,
    mut nodes: Query<&mut Node>,
) {
    for column in &changed_columns {
        sync_column(column, &columns, &rows, &mut nodes);
    }
    for child_of in &new_rows {
        let column = child_of.parent();
        if !changed_columns.contains(column) {
            sync_column(column, &columns, &rows, &mut nodes);
        }
    }
}

fn sync_column(
    column: Entity,
    columns: &Query<&Children, With<SettingRows>>,
    rows: &Query<&SettingRowRefs>,
    nodes: &mut Query<&mut Node>,
) {
    let Ok(children) = columns.get(column) else {
        return;
    };
    let Some(last) = children.iter().rev().find(|child| rows.contains(*child)) else {
        return;
    };
    for child in children.iter() {
        let Ok(refs) = rows.get(child) else {
            continue;
        };
        let Ok(mut node) = nodes.get_mut(refs.divider_id) else {
            continue;
        };
        let display = if child == last {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
    }
}
