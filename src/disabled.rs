//! Ends the press of a disabled widget, passes the [`InteractionDisabled`] of a composite widget
//! on to the buttons it spawned, and holds what the widgets share to draw a disabled entry.

#![expect(clippy::redundant_pub_crate, reason = "pub would trip unreachable_pub")]

use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};

use crate::focus::{RovingGroup, RovingItem};
use crate::primary_press;

/// The opacity of a disabled picture or color, which has no text to gray out.
pub(crate) const DISABLED_OPACITY: f32 = 0.4;

pub(crate) fn faded(color: Color) -> Color {
    color.with_alpha(color.alpha() * DISABLED_OPACITY)
}

/// Runs `theme` for the owner of an entry `E` when an [`InteractionDisabled`] comes or goes on it.
pub(crate) fn restyle_owner_on<E: Component, S: 'static>(
    app: &mut App,
    owner: fn(&E) -> Entity,
    theme: impl IntoSystem<In<Option<Entity>>, (), S> + Copy + Send + Sync + 'static,
) {
    app.add_observer(
        move |insert: On<Insert<InteractionDisabled>>,
              entries: Query<&E>,
              mut commands: Commands| {
            if let Ok(entry) = entries.get(insert.event().event_target()) {
                commands.run_system_cached_with(theme, Some(owner(entry)));
            }
        },
    )
    .add_observer(
        move |remove: On<Remove<InteractionDisabled>>,
              entries: Query<&E>,
              mut commands: Commands| {
            if let Ok(entry) = entries.get(remove.event().event_target()) {
                commands.run_system_cached_with(theme, Some(owner(entry)));
            }
        },
    );
}

/// Runs `theme` for an entry `E` when an [`InteractionDisabled`] comes or goes on it.
pub(crate) fn restyle_entry_on<E: Component, S: 'static>(
    app: &mut App,
    theme: impl IntoSystem<In<Entity>, (), S> + Copy + Send + Sync + 'static,
) {
    app.add_observer(
        move |insert: On<Insert<InteractionDisabled>>,
              entries: Query<(), With<E>>,
              mut commands: Commands| {
            let entry = insert.event().event_target();
            if entries.contains(entry) {
                commands.run_system_cached_with(theme, entry);
            }
        },
    )
    .add_observer(
        move |remove: On<Remove<InteractionDisabled>>,
              entries: Query<(), With<E>>,
              mut commands: Commands| {
            let entry = remove.event().event_target();
            if entries.contains(entry) {
                commands.run_system_cached_with(theme, entry);
            }
        },
    );
}

/// Registers the observers that end a disabled widget's press and keep the items of a
/// [`RovingGroup`] disabled with it.
#[derive(Debug, Copy, Clone)]
pub(crate) struct DisabledPlugin;

impl Plugin for DisabledPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(end_disabled_press)
            .add_observer(on_item_added)
            .add_observer(on_disabled_added)
            .add_observer(on_disabled_inserted)
            .add_observer(on_disabled_removed);
    }
}

/// Marks an item whose [`InteractionDisabled`] is its group's, not the app's.
#[derive(Component, Debug, Copy, Clone)]
struct DisabledByOwner;

// Bevy's release observers leave the `Pressed` of a disabled widget in place.
fn end_disabled_press(
    add: On<Add<InteractionDisabled>>,
    pressed: Query<(), With<Pressed>>,
    mut commands: Commands,
) {
    if pressed.contains(add.entity) {
        commands.entity(add.entity).try_remove::<Pressed>();
        // Or a checkbox enabled again before the lift would still toggle.
        primary_press::mute(&mut commands, add.entity);
    }
}

fn on_item_added(add: On<Add<RovingItem>>, mut commands: Commands) {
    commands.run_system_cached_with(sync_disabled, add.entity);
}

fn on_disabled_added(
    add: On<Add<InteractionDisabled>>,
    groups: Query<(), With<RovingGroup>>,
    mut commands: Commands,
) {
    if groups.contains(add.entity) {
        commands.run_system_cached_with(sync_disabled, add.entity);
    }
}

/// An insert on an item that is already disabled with its group makes it the app's.
fn on_disabled_inserted(
    insert: On<Insert<InteractionDisabled>>,
    ours: Query<(), With<DisabledByOwner>>,
    mut commands: Commands,
) {
    if ours.contains(insert.entity) {
        commands.entity(insert.entity).remove::<DisabledByOwner>();
    }
}

/// Runs before the component is gone, so the queued system is what sees it removed.
fn on_disabled_removed(
    remove: On<Remove<InteractionDisabled>>,
    affected: Query<(), Or<(With<RovingGroup>, With<RovingItem>)>>,
    mut commands: Commands,
) {
    if affected.contains(remove.entity) {
        commands.run_system_cached_with(sync_disabled, remove.entity);
    }
}

/// Disables or enables the items at or under `root` to match their group.
fn sync_disabled(
    root: In<Entity>,
    children: Query<&Children>,
    items: Query<(&RovingItem, Has<InteractionDisabled>, Has<DisabledByOwner>)>,
    groups: Query<Has<InteractionDisabled>, With<RovingGroup>>,
    mut commands: Commands,
) {
    for entity in std::iter::once(root.0).chain(children.iter_descendants(root.0)) {
        let Ok((item, disabled, by_owner)) = items.get(entity) else {
            continue;
        };
        let Ok(owner_disabled) = groups.get(item.owner()) else {
            continue;
        };
        if owner_disabled && !disabled {
            // Two inserts: one bundle would look like the app's insert to `on_disabled_inserted`.
            commands
                .entity(entity)
                .insert(InteractionDisabled)
                .insert(DisabledByOwner);
        } else if !owner_disabled && by_owner {
            commands
                .entity(entity)
                .remove::<DisabledByOwner>()
                .remove::<InteractionDisabled>();
        }
    }
}
