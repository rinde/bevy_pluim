//! The keyboard: the scrolling keys move a focused area, an area around the focus for the keys
//! nothing inside keeps, and a focused popover that overflows. An area with nothing focusable
//! inside is a tab stop.

use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::MouseScrollPixelsPerLine;
use bevy::input_focus::directional_navigation::{DirectionalNavigationMap, NavNeighbor};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusedInput, InputFocus};
use bevy::math::CompassOctant;
use bevy::prelude::*;
use bevy::ui::FixedNode;
use bevy::ui::auto_directional_navigation::AutoDirectionalNavigation;

use super::{ScrollArea, ScrollContents, max_scroll, scroll_by};
use crate::focus::{HiddenDirty, TabStop};
use crate::popover::Popover;

/// Marks a [`ScrollArea`] whose [`TabStop`] was put there by [`sync_scroll_stops`].
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct ScrollStop;

/// Whether a [`ScrollContents`] overflowed when [`sync_scroll_stops`] last looked at its area.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Overflowed(bool);

fn overflows(computed: &ComputedNode, node: &Node) -> bool {
    let max = max_scroll(computed);
    (node.overflow.x == OverflowAxis::Scroll && max.x > 0.5)
        || (node.overflow.y == OverflowAxis::Scroll && max.y > 0.5)
}

/// Makes a tab stop of every area that only the keys on it could scroll, looking again when it
/// starts or stops overflowing or what can take the focus changes.
pub(super) fn sync_scroll_stops(
    // Scrolling changes `ComputedNode` too: do not look into an area for that alone.
    laid_out: Query<(Entity, &ChildOf), (With<ScrollContents>, Changed<ComputedNode>)>,
    changed_indices: Query<(), Changed<TabIndex>>,
    mut removed_indices: RemovedComponents<TabIndex>,
    hidden_changes: Res<HiddenDirty>,
    focus: Res<InputFocus>,
    areas: Query<(&Children, Has<ScrollStop>, Has<TabIndex>, Has<TabStop>), With<ScrollArea>>,
    stops: Query<Entity, With<ScrollStop>>,
    every_area: Query<Entity, With<ScrollArea>>,
    mut contents: Query<(&ComputedNode, &Node, &mut Overflowed)>,
    children: Query<&Children>,
    indices: Query<&TabIndex>,
    mut dirty: Local<Vec<Entity>>,
    mut commands: Commands,
) {
    dirty.clear();
    let removed = removed_indices.read().count() > 0;
    if removed
        || !changed_indices.is_empty()
        || hidden_changes.iter().any(|entity| indices.contains(entity))
    {
        dirty.extend(every_area.iter());
    } else {
        dirty.extend(laid_out.iter().filter_map(|(part, child_of)| {
            let (computed, node, before) = contents.get(part).ok()?;
            (overflows(computed, node) != before.0).then(|| child_of.parent())
        }));
        if focus.is_changed() {
            dirty.extend(stops.iter());
        }
        dirty.sort_unstable();
        dirty.dedup();
    }

    for &area in &*dirty {
        let Ok((parts, is_ours, has_index, is_stop)) = areas.get(area) else {
            continue;
        };
        let mut wanted = false;
        for &part in parts {
            let Ok((computed, node, mut before)) = contents.get_mut(part) else {
                continue;
            };
            let now = Overflowed(overflows(computed, node));
            before.set_if_neq(now);
            // A scroll area inside is no way to scroll this one.
            wanted |= now.0
                && !children.iter_descendants(part).any(|inner| {
                    !every_area.contains(inner)
                        && indices.get(inner).is_ok_and(|index| index.0 >= 0)
                });
        }
        // A disabled stop has no `TabIndex`: adding it again would repeat every frame.
        if wanted && !has_index && !is_stop {
            commands.entity(area).try_insert((TabStop, ScrollStop));
        } else if !wanted && is_ours && focus.get() != Some(area) {
            // A focused area stays a stop, or Tab would start over from the first one.
            commands
                .entity(area)
                .try_remove::<(TabStop, TabIndex, ScrollStop)>();
        }
    }
}

/// What tells whether the keys of a focused node may scroll an area around it.
#[derive(SystemParam)]
pub(super) struct Focused<'w, 's> {
    parents: Query<'w, 's, &'static ChildOf>,
    fixed_nodes: Query<'w, 's, (), With<FixedNode>>,
    navigated: Query<'w, 's, (), With<AutoDirectionalNavigation>>,
    edges: Option<Res<'w, DirectionalNavigationMap>>,
    keyboard: Res<'w, ButtonInput<KeyCode>>,
}

impl Focused<'_, '_> {
    /// Whether `key`, pressed on `focused`, is left to scroll `area`.
    fn leaves(&self, focused: Entity, area: Entity, key: KeyCode) -> bool {
        // A popup is placed in the window, not in the contents of the areas around it.
        let inside = std::iter::once(focused)
            .chain(self.parents.iter_ancestors(focused))
            .find(|&entity| entity == area || self.fixed_nodes.contains(entity))
            == Some(area);
        let shortcut = self.keyboard.any_pressed([
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
            KeyCode::AltLeft,
            KeyCode::AltRight,
            KeyCode::SuperLeft,
            KeyCode::SuperRight,
        ]);
        inside && !shortcut && !self.navigates(focused, key)
    }

    /// Whether the app's directional navigation moves the focus from `focused` by `key`.
    fn navigates(&self, focused: Entity, key: KeyCode) -> bool {
        let towards = match key {
            KeyCode::ArrowUp => CompassOctant::North,
            KeyCode::ArrowDown => CompassOctant::South,
            KeyCode::ArrowLeft => CompassOctant::West,
            KeyCode::ArrowRight => CompassOctant::East,
            _ => return false,
        };
        self.navigated.contains(focused)
            || self.edges.as_ref().is_some_and(|edges| {
                matches!(edges.get_neighbor(focused, towards), NavNeighbor::Set(_))
            })
    }
}

/// Scrolls an area or overflowing popover by the arrows, Page Up, Page Down, Home and End.
///
/// A focused one keeps the keys of the axes it scrolls, also at a limit. A key that bubbles up
/// from inside an area goes on unless it moves the area; a popover takes none.
pub(super) fn scroll_with_keys(
    mut input: On<FocusedInput<KeyboardInput>>,
    focus: Res<InputFocus>,
    pixels_per_line: Option<Res<MouseScrollPixelsPerLine>>,
    areas: Query<&Children, With<ScrollArea>>,
    popovers: Query<(&ComputedNode, &Node), With<Popover>>,
    mut contents: Query<
        (&mut ScrollPosition, &ComputedNode, &Node),
        Or<(With<ScrollContents>, With<Popover>)>,
    >,
    from_inside: Focused,
) {
    let area = input.event_target();
    // `focused_entity` follows the event up the tree, so the focus itself is read.
    let Some(focused) = focus.get() else {
        return;
    };
    let own = focused == area;
    let parts: &[Entity] = match areas.get(area) {
        Ok(parts) => parts,
        // A popover scrolls itself, and keeps the keys only while there is something to scroll.
        Err(_)
            if own
                && popovers
                    .get(area)
                    .is_ok_and(|(computed, node)| overflows(computed, node)) =>
        {
            std::slice::from_ref(&area)
        }
        Err(_) => return,
    };
    let key = input.event().input.key_code;
    if !own && !from_inside.leaves(focused, area, key) {
        return;
    }
    let line = 1.0 * pixels_per_line.map_or_else(default, |pixels| *pixels);
    for &part in parts {
        let Ok((mut position, computed, node)) = contents.get_mut(part) else {
            continue;
        };
        let scrolls_x = node.overflow.x == OverflowAxis::Scroll;
        let scrolls_y = node.overflow.y == OverflowAxis::Scroll;
        let view = computed.size() * computed.inverse_scale_factor();
        let end = max_scroll(computed);
        // Page Up, Page Down, Home and End go up and down, or sideways if that is all there is.
        let along = |amount: Vec2| {
            if scrolls_y {
                Vec2::new(0.0, amount.y)
            } else {
                Vec2::new(amount.x, 0.0)
            }
        };
        let step = match key {
            KeyCode::ArrowUp if scrolls_y => Vec2::new(0.0, -line),
            KeyCode::ArrowDown if scrolls_y => Vec2::new(0.0, line),
            KeyCode::ArrowLeft if scrolls_x => Vec2::new(-line, 0.0),
            KeyCode::ArrowRight if scrolls_x => Vec2::new(line, 0.0),
            KeyCode::PageUp if scrolls_x || scrolls_y => along(-view),
            KeyCode::PageDown if scrolls_x || scrolls_y => along(view),
            KeyCode::Home if scrolls_x || scrolls_y => along(-end),
            KeyCode::End if scrolls_x || scrolls_y => along(end),
            _ => continue,
        };
        // Less than half a pixel is layout rounding, not a way left to go.
        let moves = (position.0 + step).clamp(Vec2::ZERO, end) - position.0.clamp(Vec2::ZERO, end);
        if !own && moves.abs().max_element() <= 0.5 {
            continue;
        }
        input.propagate(false);
        if input.event().input.state.is_pressed() {
            scroll_by(&mut position, computed, node, -step.x, -step.y);
        }
    }
}
