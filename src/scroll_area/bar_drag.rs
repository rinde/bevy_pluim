//! A scroll bar's answer to a scroll area in front taking a finger's drag.

use bevy::picking::hover::{HoverMap, PreviousHoverMap};
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{ControlOrientation, Scrollbar, ScrollbarDragState};

use super::{DragTaken, ScrollBar};
use crate::end_press;
use crate::primary_press::SetAside;

/// The finger or mouse holding a bar, and where its target was along the bar's axis before the
/// press.
#[derive(Component, Debug, Copy, Clone)]
pub(super) struct BeforeBarPress {
    pointer: PointerId,
    offset: f32,
}

const fn offset_along(position: Vec2, orientation: ControlOrientation) -> f32 {
    match orientation {
        ControlOrientation::Horizontal => position.x,
        ControlOrientation::Vertical => position.y,
    }
}

// Read before the press is sent: a track press pages at once.
pub(super) fn remember_bar_presses(
    mut inputs: MessageReader<PointerInput>,
    hover_map: Option<ResMut<HoverMap>>,
    previous: Option<ResMut<PreviousHoverMap>>,
    parents: Query<&ChildOf>,
    bars: Query<(&Scrollbar, Option<&Children>, Option<&BeforeBarPress>), With<ScrollBar>>,
    thumbs: Query<(&ScrollbarDragState, Has<Pressed>)>,
    positions: Query<&ScrollPosition>,
    mut aside: ResMut<SetAside>,
    mut commands: Commands,
) {
    let (Some(mut hover_map), Some(mut previous)) = (hover_map, previous) else {
        return;
    };
    for input in inputs.read() {
        if !matches!(input.action, PointerAction::Press(PointerButton::Primary)) {
            continue;
        }
        let Some(hits) = hover_map.get_mut(&input.pointer_id) else {
            continue;
        };
        hits.retain(|&hit, data| {
            let mut chain = std::iter::once(hit).chain(parents.iter_ancestors(hit));
            let mut on_thumb = false;
            let bar = chain.find_map(|entity| {
                on_thumb |= thumbs.contains(entity);
                Some((entity, bars.get(entity).ok()?))
            });
            let Some((entity, (scrollbar, children, before))) = bar else {
                return true;
            };
            // Another pointer's while it holds the thumb.
            let holder = before.filter(|_| {
                children.is_some_and(|children| {
                    children
                        .iter()
                        .filter_map(|child| thumbs.get(child).ok())
                        .any(|(drag, pressed)| pressed || drag.dragging)
                })
            });
            if let Some(holder) = holder {
                // Or the press pages under the held thumb.
                let keep = on_thumb || holder.pointer == input.pointer_id;
                if !keep {
                    aside.hold_back(input.pointer_id, hit, data.clone(), &mut previous);
                }
                return keep;
            }
            if let Ok(position) = positions.get(scrollbar.target) {
                commands.entity(entity).try_insert(BeforeBarPress {
                    pointer: input.pointer_id,
                    offset: offset_along(position.0, scrollbar.orientation),
                });
            }
            true
        });
    }
}

// In `Last`, so a fling caught in the frame of the lift still finds it.
pub(super) fn forget_bar_presses(
    mut inputs: MessageReader<PointerInput>,
    bars: Query<(Entity, &BeforeBarPress)>,
    mut commands: Commands,
) {
    for input in inputs.read() {
        if !matches!(
            input.action,
            PointerAction::Release(PointerButton::Primary) | PointerAction::Cancel
        ) {
            continue;
        }
        for (entity, before) in &bars {
            if before.pointer == input.pointer_id {
                commands.entity(entity).try_remove::<BeforeBarPress>();
            }
        }
    }
}

/// Drops the drag of a bar and puts its target back, undoing a track press too.
pub(super) fn drop_taken_bar_drag(
    taken: On<DragTaken>,
    bars: Query<(&Scrollbar, &BeforeBarPress, Option<&Children>)>,
    mut thumbs: Query<&mut ScrollbarDragState>,
    mut positions: Query<&mut ScrollPosition>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    let bar = taken.entity;
    let Ok((scrollbar, before, children)) = bars.get(bar) else {
        return;
    };
    if before.pointer != taken.pointer {
        return;
    }
    for &child in children.into_iter().flatten() {
        if let Ok(mut drag) = thumbs.get_mut(child)
            && drag.dragging
        {
            drag.dragging = false;
        }
    }
    end_press(&mut commands, taken.pointer, taken.node, bar, |child| {
        parents.get(child).ok().map(ChildOf::parent)
    });
    if let Ok(mut position) = positions.get_mut(scrollbar.target)
        && offset_along(position.0, scrollbar.orientation).to_bits() != before.offset.to_bits()
    {
        match scrollbar.orientation {
            ControlOrientation::Horizontal => position.x = before.offset,
            ControlOrientation::Vertical => position.y = before.offset,
        }
    }
}
