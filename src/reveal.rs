//! `RevealGroup` and `RevealControl`: controls that fade in while pointer, tap or focus is in their group.

use bevy::ecs::entity::{EntityHashMap, EntityHashSet};
use bevy::input_focus::InputFocus;
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerId;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::ui::UiSystems;

use crate::{CancelCause, HoverLock, MouseEvent, MouseKind};

/// Seconds a control takes to fade in or out.
pub const REVEAL_FADE_SECS: f32 = 0.12;

/// Registers the systems of [`RevealGroup`] and [`RevealControl`].
#[derive(Copy, Clone, Debug)]
pub struct RevealPlugin;

impl Plugin for RevealPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(track_taps).add_systems(
            PostUpdate,
            (
                track_groups,
                spread_to_controls,
                settle_new_controls,
                mark_changed_controls,
                fade_controls,
            )
                .chain()
                .before(UiSystems::Prepare),
        );
    }
}

/// A node whose [`RevealControl`] descendants show while the pointer is over the node or keyboard
/// focus is inside it, or after a finger tapped it, until a tap or mouse press elsewhere.
///
/// A popup that is a descendant counts as inside.
#[derive(Component, Copy, Clone, Debug, Default, Reflect)]
#[reflect(Component)]
#[require(Hovered, GroupState)]
pub struct RevealGroup;

/// A node that fades in with its [`RevealGroup`] and fades out without it.
///
/// A hidden control keeps its space and its focus, but its subtree takes no pointer hits; focus
/// inside it reveals the group. A control without a group ancestor stays shown.
#[derive(Component, Copy, Clone, Debug, Default, Reflect)]
#[reflect(Component)]
#[require(ControlState, ControlTints)]
pub struct RevealControl;

#[derive(Component, Copy, Clone, Debug, Default, PartialEq, Eq)]
struct GroupState {
    hovered: bool,
    focused: bool,
    tapped: bool,
}

impl GroupState {
    const fn hot(self) -> bool {
        self.hovered || self.focused || self.tapped
    }
}

#[derive(Component, Copy, Clone, Debug, PartialEq)]
struct ControlState {
    shown: bool,
    opacity: f32,
}

impl Default for ControlState {
    fn default() -> Self {
        Self {
            shown: true,
            opacity: 1.0,
        }
    }
}

impl ControlState {
    fn settled(self) -> bool {
        self.shown && self.opacity >= 1.0
    }
}

/// What a fade changed on the nodes of a control, so it can be taken back.
#[derive(Component, Debug, Default)]
struct ControlTints(EntityHashMap<Tinted>);

#[derive(Debug, Default)]
struct Tinted {
    background: Option<Tint>,
    text: Option<Tint>,
    image: Option<Tint>,
    border: [Option<Tint>; 4],
    shadows: Vec<Option<Tint>>,
    pickable: PickableMemo,
}

#[derive(Debug, Default)]
enum PickableMemo {
    #[default]
    Untouched,
    Absent,
    Was(Pickable),
}

impl Tinted {
    fn is_empty(&self) -> bool {
        self.background.is_none()
            && self.text.is_none()
            && self.image.is_none()
            && self.border.iter().all(Option::is_none)
            && self.shadows.iter().all(Option::is_none)
            && matches!(self.pickable, PickableMemo::Untouched)
    }
}

/// A color before the fade and the faded one written; a color that differs from `written` was
/// set by someone else and becomes the new base.
#[derive(Copy, Clone, Debug)]
struct Tint {
    base: Color,
    written: Color,
}

fn fade(current: Color, tint: &mut Option<Tint>, opacity: f32) -> Color {
    let base = match *tint {
        Some(tint) if tint.written == current => tint.base,
        _ => current,
    };
    if opacity >= 1.0 {
        *tint = None;
        return base;
    }
    let written = base.with_alpha(base.alpha() * opacity);
    *tint = Some(Tint { base, written });
    written
}

fn track_groups(
    focus: Res<InputFocus>,
    hover_lock: Res<HoverLock>,
    parents: Query<&ChildOf>,
    mut groups: Query<(Entity, &Hovered, &mut GroupState), With<RevealGroup>>,
    mut inside_focus: Local<EntityHashSet>,
) {
    if groups.is_empty() {
        return;
    }
    inside_focus.clear();
    if let Some(focused) = focus.get() {
        inside_focus.insert(focused);
        inside_focus.extend(parents.iter_ancestors(focused));
    }
    for (entity, hovered, mut state) in &mut groups {
        let tapped = state.tapped;
        state.set_if_neq(GroupState {
            // A lock reveals nothing new, and must not hide the stepper being scrubbed.
            hovered: hovered.get() && (state.hovered || !hover_lock.0),
            focused: inside_focus.contains(&entity),
            tapped,
        });
    }
}

/// Stands in for hover on touch: a finger tap picks the groups around it.
fn track_taps(
    t: On<MouseEvent>,
    parents: Query<&ChildOf>,
    mut groups: Query<(Entity, &mut GroupState), With<RevealGroup>>,
    mut long_pressed: Local<HashSet<PointerId>>,
) {
    let event = t.event();
    // A tap is a `Click`, which a pan never sends, so scrolling keeps what is shown.
    let tapped_node = match event.kind {
        // A long press takes the press over, yet its lift still sends a `Click`.
        MouseKind::Cancel(CancelCause::Widget) if event.touch() => {
            long_pressed.insert(event.pointer);
            return;
        }
        MouseKind::Pressed(_) if event.touch() => {
            long_pressed.remove(&event.pointer);
            return;
        }
        MouseKind::Click(_) if event.touch() && !long_pressed.contains(&event.pointer) => {
            Some(event.entity)
        }
        MouseKind::Pressed(_) if !event.touch() => None,
        _ => return,
    };
    for (group, mut state) in &mut groups {
        let tapped = tapped_node
            .is_some_and(|node| node == group || parents.iter_ancestors(node).any(|a| a == group));
        if state.tapped != tapped {
            state.tapped = tapped;
        }
    }
}

fn spread_to_controls(
    groups: Query<(Entity, &GroupState), (With<RevealGroup>, Changed<GroupState>)>,
    children: Query<&Children>,
    nested: Query<(), With<RevealGroup>>,
    mut controls: Query<&mut ControlState, With<RevealControl>>,
    mut stack: Local<Vec<Entity>>,
) {
    for (group, state) in &groups {
        stack.clear();
        stack.extend(children.get(group).into_iter().flatten().copied());
        while let Some(entity) = stack.pop() {
            if nested.contains(entity) {
                continue;
            }
            if let Ok(mut control) = controls.get_mut(entity) {
                control.set_if_neq(ControlState {
                    shown: state.hot(),
                    ..*control
                });
            }
            stack.extend(children.get(entity).into_iter().flatten().copied());
        }
    }
}

/// Puts a new or moved control at the state of its group without a fade.
fn settle_new_controls(
    new: Query<
        Entity,
        (
            With<RevealControl>,
            Or<(Added<RevealControl>, Changed<ChildOf>)>,
        ),
    >,
    parents: Query<&ChildOf>,
    groups: Query<&GroupState, With<RevealGroup>>,
    mut controls: Query<&mut ControlState>,
) {
    for entity in &new {
        let shown = parents
            .iter_ancestors(entity)
            .find_map(|ancestor| groups.get(ancestor).ok())
            .is_none_or(|group| group.hot());
        if let Ok(mut state) = controls.get_mut(entity) {
            state.set_if_neq(ControlState {
                shown,
                opacity: f32::from(u8::from(shown)),
            });
        }
    }
}

/// Wakes the fade of a control that is not fully shown when a node inside it is new or recolored.
fn mark_changed_controls(
    changed: Query<
        Entity,
        Or<(
            Added<Node>,
            Changed<BackgroundColor>,
            Changed<BorderColor>,
            Changed<TextColor>,
            Changed<ImageNode>,
            Changed<BoxShadow>,
        )>,
    >,
    parents: Query<&ChildOf>,
    mut controls: Query<&mut ControlState, With<RevealControl>>,
) {
    if controls.iter().all(|state| state.settled()) {
        return;
    }
    for entity in &changed {
        for ancestor in std::iter::once(entity).chain(parents.iter_ancestors(entity)) {
            if let Ok(mut state) = controls.get_mut(ancestor)
                && !state.settled()
            {
                state.set_changed();
            }
        }
    }
}

type Visuals = (
    Option<&'static mut BackgroundColor>,
    Option<&'static mut BorderColor>,
    Option<&'static mut TextColor>,
    Option<&'static mut ImageNode>,
    Option<&'static mut BoxShadow>,
    Option<&'static mut Pickable>,
    Has<Node>,
);

fn fade_controls(
    time: Res<Time>,
    mut controls: Query<
        (Entity, &mut ControlState, &mut ControlTints),
        (With<RevealControl>, Changed<ControlState>),
    >,
    children: Query<&Children>,
    mut visuals: Query<Visuals>,
    mut commands: Commands,
    mut stack: Local<Vec<Entity>>,
) {
    for (control, mut state, mut tints) in &mut controls {
        let target = f32::from(u8::from(state.shown));
        let step = time.delta_secs() / REVEAL_FADE_SECS;
        let opacity = if state.opacity < target {
            (state.opacity + step).min(target)
        } else {
            (state.opacity - step).max(target)
        };
        if (opacity - state.opacity).abs() > f32::EPSILON {
            state.opacity = opacity;
        }
        if (state.opacity - target).abs() > f32::EPSILON {
            state.set_changed();
        }

        stack.clear();
        stack.push(control);
        while let Some(entity) = stack.pop() {
            stack.extend(children.get(entity).into_iter().flatten().copied());
            let Ok((background, border, text, image, shadow, pickable, is_node)) =
                visuals.get_mut(entity)
            else {
                continue;
            };
            let tinted = tints.0.entry(entity).or_default();
            if let Some(mut background) = background {
                let color = fade(background.0, &mut tinted.background, opacity);
                background.set_if_neq(BackgroundColor(color));
            }
            if let Some(mut border) = border {
                let mut sides = [border.top, border.right, border.bottom, border.left];
                for (side, tint) in sides.iter_mut().zip(&mut tinted.border) {
                    *side = fade(*side, tint, opacity);
                }
                let [top, right, bottom, left] = sides;
                border.set_if_neq(BorderColor {
                    top,
                    right,
                    bottom,
                    left,
                });
            }
            if let Some(mut text) = text {
                let color = fade(text.0, &mut tinted.text, opacity);
                text.set_if_neq(TextColor(color));
            }
            if let Some(mut image) = image {
                let color = fade(image.color, &mut tinted.image, opacity);
                if image.color != color {
                    image.color = color;
                }
            }
            if let Some(mut shadow) = shadow {
                tinted.shadows.resize(shadow.0.len(), None);
                let colors = shadow
                    .0
                    .iter()
                    .zip(&mut tinted.shadows)
                    .map(|(style, tint)| fade(style.color, tint, opacity))
                    .collect::<Vec<_>>();
                if shadow
                    .0
                    .iter()
                    .zip(&colors)
                    .any(|(style, color)| style.color != *color)
                {
                    for (style, color) in shadow.0.iter_mut().zip(colors) {
                        style.color = color;
                    }
                }
            }
            if state.shown {
                match std::mem::take(&mut tinted.pickable) {
                    PickableMemo::Untouched => {}
                    PickableMemo::Was(original) => match pickable {
                        Some(mut pickable) => *pickable = original,
                        None => {
                            commands.entity(entity).try_insert(original);
                        }
                    },
                    PickableMemo::Absent => {
                        commands.entity(entity).try_remove::<Pickable>();
                    }
                }
            } else if is_node && matches!(tinted.pickable, PickableMemo::Untouched) {
                tinted.pickable = pickable
                    .as_deref()
                    .map_or(PickableMemo::Absent, |p| PickableMemo::Was(*p));
                match pickable {
                    Some(mut pickable) => *pickable = Pickable::IGNORE,
                    None => {
                        commands.entity(entity).try_insert(Pickable::IGNORE);
                    }
                }
            }
        }
        tints.0.retain(|_, tinted| !tinted.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fade_scales_alpha_and_gives_the_base_back_at_full_opacity() {
        let base = Color::srgba(1.0, 0.0, 0.0, 0.8);
        let mut tint = None;
        let half = fade(base, &mut tint, 0.5);
        assert!((half.alpha() - 0.4).abs() < 1e-6);
        assert_eq!(fade(half, &mut tint, 1.0), base);
        assert!(tint.is_none());
    }

    #[test]
    fn a_color_set_by_someone_else_becomes_the_new_base() {
        let mut tint = None;
        fade(Color::srgb(1.0, 0.0, 0.0), &mut tint, 0.0);
        let theme_color = Color::srgb(0.0, 1.0, 0.0);
        assert_eq!(fade(theme_color, &mut tint, 0.0).alpha(), 0.0);
        assert_eq!(
            fade(Color::srgba(0.0, 1.0, 0.0, 0.0), &mut tint, 1.0),
            theme_color
        );
    }
}
