//! `Switch`: a track with a sliding thumb, over Bevy's headless checkbox.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{Checked, ComputedNode, InteractionDisabled, Pressed, UiTransform, Val2};
use bevy::ui_widgets::Checkbox as HeadlessCheckbox;

use crate::HoverLock;
use crate::button::{ButtonState, restyle_on, restyle_on_slide};
use crate::checkbox::{StaleToggles, on_value_change};
use crate::focus::{AccessibilitySync, TabStop, sync_label};
use crate::indicator::{INDICATOR_RATE, INDICATOR_SNAP};
use crate::primary_press::Holders;
use crate::theme::{Theme, ThemeColors, one_or_all};

/// Registers the systems and observers of [`Switch`].
#[derive(Copy, Clone, Debug)]
pub struct SwitchPlugin;

impl Plugin for SwitchPlugin {
    fn build(&self, app: &mut App) {
        // Or a `Checked` inserted just after a new switch is laid out as off first, and slides.
        restyle_on::<Switch, Checked, _>(app, theme_switches);
        restyle_on_slide::<With<Switch>>(app, |commands, widget| {
            commands.run_system_cached_with(theme_switches, Some(widget));
        });
        app.add_observer(on_value_change::<Switch>)
            .add_systems(
                Update,
                (
                    restyle_switches,
                    (|| None::<Entity>)
                        .pipe(theme_switches)
                        .run_if(resource_changed::<Theme>),
                    slide_thumbs,
                )
                    .chain(),
            )
            .add_systems(PostUpdate, sync_accessibility.in_set(AccessibilitySync));
    }
}

const TRACK_WIDTH_PX: f32 = 36.0;
const TRACK_HEIGHT_PX: f32 = 20.0;
const TRACK_BORDER_PX: f32 = 2.0;
const THUMB_PX: f32 = 12.0;
const THUMB_INSET_PX: f32 = 2.0;
const PADDING_PX: f32 = 4.0;
const OUTER_WIDTH_PX: f32 = TRACK_WIDTH_PX + PADDING_PX + PADDING_PX;
const OUTER_HEIGHT_PX: f32 = TRACK_HEIGHT_PX + PADDING_PX + PADDING_PX;
/// How far the thumb slides from off to on.
const THUMB_END_PX: f32 = TRACK_BORDER_PX + THUMB_INSET_PX;
const TRAVEL_PX: f32 = TRACK_WIDTH_PX - THUMB_END_PX - THUMB_END_PX - THUMB_PX;

fn own_node() -> Node {
    Node {
        width: Val::Px(OUTER_WIDTH_PX),
        height: Val::Px(OUTER_HEIGHT_PX),
        flex_shrink: 0.0,
        padding: UiRect::all(Val::Px(PADDING_PX)),
        border_radius: BorderRadius::MAX,
        ..default()
    }
}

/// A track with a thumb on its left (off) or right (on), for a setting that takes effect at once.
///
/// The state is Bevy's [`Checked`] on the same entity, which the app may insert or remove. A click,
/// a tap, Space or Enter flips it and sends Bevy's
/// [`ValueChange<bool>`](bevy::ui_widgets::ValueChange); a change by the app sends none. No text is
/// drawn, so put it next to one, as in the control slot of a
/// [`SettingRow`](crate::setting_row::SettingRow).
///
/// The component is immutable; insert a new value to change the label, which keeps the state. A
/// `&mut` query does not compile:
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::switch::Switch;
///
/// fn edit(mut widgets: Query<&mut Switch>) {
///     for mut widget in &mut widgets {
///         let _ = &mut *widget;
///     }
/// }
/// ```
#[derive(Component, Clone, Debug, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_insert = Self::on_insert, on_add = Self::on_add)]
#[require(
    Node = own_node(),
    BackgroundColor::default(),
    Name::new("Switch"),
    HeadlessCheckbox,
    // In place of the checkbox role that `HeadlessCheckbox` requires.
    AccessibilityNode = AccessibilityNode::from(accesskit::Node::new(Role::Switch)),
    Hovered,
    TabStop,
)]
pub struct Switch {
    /// The accessible name; it is not drawn.
    pub label: String,
}

/// The parts of a [`Switch`], for reading.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::switch::SwitchRefs;
/// # let e = Entity::PLACEHOLDER;
/// let _ = SwitchRefs { track: e, thumb: e };
/// ```
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct SwitchRefs {
    track: Entity,
    thumb: Entity,
}

impl SwitchRefs {
    /// The track.
    #[must_use]
    pub const fn track(&self) -> Entity {
        self.track
    }

    /// The thumb, drawn at the off end and moved by its `UiTransform`.
    #[must_use]
    pub const fn thumb(&self) -> Entity {
        self.thumb
    }
}

impl Switch {
    /// A switch named `label`, off unless [`Checked`] is inserted with it.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
        }
    }

    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(
            world,
            context.entity,
            own_node(),
            width,
            height,
            flex_shrink,
            padding,
            border_radius
        );
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        let entity = context.entity;
        // Look for old parts in a command: a hook runs before an earlier batched insert has built.
        world.commands().queue(move |world: &mut World| {
            if !world.get_entity(entity).is_ok_and(|e| e.contains::<Self>())
                || world.get::<SwitchRefs>(entity).is_some()
            {
                return;
            }
            let track = world
                .spawn((
                    Name::new("SwitchTrack"),
                    Node {
                        width: Val::Px(TRACK_WIDTH_PX),
                        height: Val::Px(TRACK_HEIGHT_PX),
                        flex_shrink: 0.0,
                        align_items: AlignItems::Center,
                        padding: UiRect::horizontal(Val::Px(THUMB_INSET_PX)),
                        border: UiRect::all(Val::Px(TRACK_BORDER_PX)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor::default(),
                    BorderColor::default(),
                    Pickable::IGNORE,
                    ChildOf(entity),
                ))
                .id();
            let thumb = world
                .spawn((
                    Name::new("SwitchThumb"),
                    Node {
                        width: Val::Px(THUMB_PX),
                        height: Val::Px(THUMB_PX),
                        flex_shrink: 0.0,
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor::default(),
                    Pickable::IGNORE,
                    ChildOf(track),
                ))
                .id();
            world.entity_mut(entity).insert(SwitchRefs { track, thumb });
            if let Err(error) = world.run_system_cached_with(theme_switches, Some(entity)) {
                error!("cannot style a switch: {error}");
            }
        });
    }
}

struct Look {
    background: Color,
    track: Color,
    border: Color,
    thumb: Color,
}

/// `state.on` is whether it is checked.
const fn look(colors: &ThemeColors, state: ButtonState) -> Look {
    let ButtonState {
        disabled,
        pressed,
        hovered,
        on: checked,
    } = state;
    if disabled {
        return Look {
            background: Color::NONE,
            track: if checked {
                colors.background_secondary
            } else {
                colors.background_primary
            },
            border: colors.text_disabled,
            thumb: colors.text_disabled,
        };
    }
    Look {
        background: if pressed {
            colors.pressed_background
        } else if hovered {
            colors.hovered_item
        } else {
            Color::NONE
        },
        track: if checked {
            colors.accent
        } else {
            colors.card_surface
        },
        border: if checked {
            colors.selection_ring
        } else {
            colors.text_tertiary
        },
        thumb: if checked {
            colors.accent_text
        } else {
            colors.text_tertiary
        },
    }
}

/// Where a thumb that has yet to arrive is going, in pixels from the off end.
#[derive(Component, Debug, Copy, Clone)]
struct Sliding(f32);

type SwitchState = (
    Entity,
    &'static SwitchRefs,
    &'static Hovered,
    &'static mut BackgroundColor,
    Has<Checked>,
    Has<Pressed>,
    Has<InteractionDisabled>,
);

fn theme_switches(
    switch: In<Option<Entity>>,
    theme: Res<Theme>,
    hover_lock: Res<HoverLock>,
    mut switches: Query<SwitchState, With<Switch>>,
    mut parts: Query<
        (
            &mut BackgroundColor,
            &mut BorderColor,
            &mut UiTransform,
            &ComputedNode,
        ),
        Without<Switch>,
    >,
    mut commands: Commands,
    holders: Holders,
) {
    for (entity, refs, hovered, mut background, checked, pressed, disabled) in
        one_or_all(&mut switches, switch.0)
    {
        let state = ButtonState {
            disabled,
            pressed: holders.shows_press(entity, pressed),
            hovered: hover_lock.hovered(*hovered),
            on: checked,
        };
        let look = look(theme.colors(), state);
        background.set_if_neq(BackgroundColor(look.background));
        if let Ok((mut fill, mut border, ..)) = parts.get_mut(refs.track) {
            fill.set_if_neq(BackgroundColor(look.track));
            border.set_if_neq(BorderColor::all(look.border));
        }
        if let Ok((mut fill, _, mut transform, computed)) = parts.get_mut(refs.thumb) {
            fill.set_if_neq(BackgroundColor(look.thumb));
            let goal = if checked { TRAVEL_PX } else { 0.0 };
            let end = Val2::px(goal, 0.0);
            // Snap here: by the next `slide_thumbs` a new thumb may be laid out.
            if transform.translation == end || computed.size().x <= 0.0 {
                if transform.translation != end {
                    transform.translation = end;
                }
                commands.entity(refs.thumb).try_remove::<Sliding>();
            } else {
                commands.entity(refs.thumb).try_insert(Sliding(goal));
            }
        }
    }
}

fn restyle_switches(mut stale: StaleToggles<Switch>, mut commands: Commands) {
    for &entity in stale.read() {
        commands.run_system_cached_with(theme_switches, Some(entity));
    }
}

/// Eases each sliding thumb to its goal; one that is not laid out goes there at once.
///
/// Slide through `UiTransform` only: writing the `Node` every frame dirties layout.
fn slide_thumbs(
    time: Res<Time>,
    mut thumbs: Query<(Entity, &Sliding, &ComputedNode, &mut UiTransform)>,
    mut commands: Commands,
) {
    let keep = (-time.delta_secs() * INDICATOR_RATE).exp();
    for (thumb, &Sliding(goal), computed, mut transform) in &mut thumbs {
        let Val::Px(at) = transform.translation.x else {
            continue;
        };
        let mut next = (at - goal).mul_add(keep, goal);
        if computed.size().x <= 0.0 || (next - goal).abs() < INDICATOR_SNAP {
            next = goal;
            commands.entity(thumb).try_remove::<Sliding>();
        }
        transform.translation = Val2::px(next, 0.0);
    }
}

fn sync_accessibility(
    mut switches: Query<
        (&Switch, &mut AccessibilityNode),
        Or<(Changed<Switch>, Changed<AccessibilityNode>)>,
    >,
) {
    for (switch, mut node) in &mut switches {
        sync_label(&mut node, &switch.label);
    }
}
