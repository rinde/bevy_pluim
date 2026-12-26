//! A Bevy UI widget library on native `Node` UI, themed from one [`Theme`] resource.
//!
//! Add [`WidgetsPlugin`] to an app and spawn one root [`Node`] for the app's UI, at startup
//! or later.

/// Gives the `Node` of a widget its own value of each listed field that the app left at its default.
///
/// Call from `on_add`: `#[require(..)]` is skipped when the app brings its own `Node`.
macro_rules! fill_unset_node {
    ($world:expr, $entity:expr, $own:expr, $($field:ident),+ $(,)?) => {
        if let Some(mut node) = $world.get_mut::<bevy::ui::Node>($entity) {
            let (unset, own) = (bevy::ui::Node::default(), $own);
            $(if PartialEq::eq(&node.$field, &unset.$field) {
                node.$field = own.$field;
            })+
        }
    };
}

pub mod badge;
pub mod breadcrumbs;
mod button;
pub mod callout;
pub mod card;
pub mod checkbox;
pub mod collapsible_card;
pub mod color_palette;
pub mod color_palette_combo;
pub mod color_push_button;
pub mod combo;
pub mod confirm_dialog;
pub mod context_menu;
pub(crate) mod disabled;
pub mod divider;
pub mod ellipsis_label;
pub mod filter_chips;
pub mod filter_combo;
pub mod float;
pub(crate) mod focus;
pub mod gallery;
pub(crate) mod glyph_images;
pub mod icon;
pub mod icon_button;
pub(crate) mod indicator;
pub mod kbd;
pub mod label;
pub mod light_dark_toggle;
pub mod line_badge;
pub mod link;
pub mod list;
pub mod menu;
pub mod modal;
pub mod numeric_stepper;
pub mod panel;
pub mod pill;
pub mod popover;
pub(crate) mod popup;
mod primary_press;
pub mod progress_bar;
pub mod push_button;
pub mod reveal;
pub mod scroll_area;
pub mod segmented_control;
pub mod select;
pub mod setting_row;
pub mod slider;
pub mod spinner;
pub mod stack;
pub(crate) mod step_range;
pub mod switch;
pub mod tab_bar;
pub mod tailwind;
pub mod text_field;
pub mod theme;
pub mod theme_editor;
pub mod toast;
pub mod toolbar;
pub mod tooltip;
pub mod virtual_list;

use bevy::ecs::event::PropagateEntityTrigger;
use bevy::ecs::world::DeferredWorld;
use bevy::input_focus::tab_navigation::{TabGroup, TabNavigationPlugin};
use bevy::input_focus::{InputDispatchPlugin, InputFocusPlugin};
use bevy::picking::cursor::CursorIconPlugin;
use bevy::picking::events::{PointerEvent, PointerTraversal};
use bevy::picking::hover::{HoverMap, Hovered};
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{
    ButtonPlugin, CheckboxPlugin as HeadlessCheckboxPlugin, ListBoxPlugin, ScrollbarPlugin,
    SliderPlugin as HeadlessSliderPlugin, TabPlugin,
};

use crate::badge::BadgePlugin;
use crate::breadcrumbs::BreadCrumbsPlugin;
use crate::callout::CalloutPlugin;
use crate::card::CardPlugin;
use crate::checkbox::CheckboxPlugin;
use crate::collapsible_card::CollapsibleCardPlugin;
use crate::color_palette::ColorPalettePlugin;
use crate::color_palette_combo::ColorPaletteComboPlugin;
use crate::color_push_button::ColorPushButtonPlugin;
use crate::combo::ComboPlugin;
use crate::confirm_dialog::ConfirmDialogPlugin;
use crate::context_menu::ContextMenuPlugin;
use crate::disabled::DisabledPlugin;
use crate::divider::DividerPlugin;
use crate::ellipsis_label::EllipsisLabelPlugin;
use crate::filter_chips::FilterChipsPlugin;
use crate::filter_combo::FilterComboPlugin;
use crate::float::FloatPlugin;
use crate::focus::FocusPlugin;
use crate::gallery::GalleryPlugin;
use crate::icon::IconPlugin;
use crate::icon_button::IconButtonPlugin;
use crate::kbd::KbdPlugin;
use crate::label::LabelPlugin;
use crate::light_dark_toggle::LightDarkTogglePlugin;
use crate::line_badge::LineBadgePlugin;
use crate::link::LinkPlugin;
use crate::list::ListPlugin;
use crate::menu::MenuPlugin;
use crate::modal::ModalPlugin;
use crate::numeric_stepper::NumericStepperPlugin;
use crate::panel::PanelPlugin;
use crate::pill::PillPlugin;
use crate::popover::PopoverPlugin;
use crate::popup::PopupPlugin;
use crate::primary_press::{Holders, PrimaryPressPlugin, Rejection};
use crate::progress_bar::ProgressBarPlugin;
use crate::push_button::PushButtonPlugin;
use crate::reveal::RevealPlugin;
use crate::scroll_area::{ScrollAreaPlugin, TouchPans};
use crate::segmented_control::SegmentedControlPlugin;
use crate::select::ItemsPlugin;
use crate::setting_row::SettingRowPlugin;
use crate::slider::SliderPlugin;
use crate::spinner::SpinnerPlugin;
use crate::stack::StackPlugin;
use crate::switch::SwitchPlugin;
use crate::tab_bar::TabBarPlugin;
use crate::text_field::TextFieldPlugin;
use crate::theme::{Theme, ThemePlugin};
use crate::theme_editor::ThemeEditorPlugin;
use crate::toast::ToastPlugin;
use crate::toolbar::ToolbarPlugin;
use crate::tooltip::TooltipPlugin;
use crate::virtual_list::VirtualListPlugin;

/// Adds every widget of this crate, and the [`Theme`] resource, to an app.
///
/// An app driven by hand with `App::update` must call `App::finish` first, or the
/// `bevy_ui_widgets` plugins that [`Plugin::finish`] adds are missing.
#[derive(Debug, Copy, Clone)]
pub struct WidgetsPlugin;

impl Plugin for WidgetsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Theme>()
            .init_resource::<HoverLock>()
            .init_resource::<glyph_images::GlyphImages>()
            .add_plugins(FocusPlugin)
            .add_plugins(DisabledPlugin)
            .add_plugins(PrimaryPressPlugin)
            .add_plugins(ListPlugin)
            .add_plugins(VirtualListPlugin)
            .add_plugins(PushButtonPlugin)
            .add_plugins(FloatPlugin)
            .add_plugins(PopupPlugin)
            .add_plugins(PopoverPlugin)
            .add_plugins(MenuPlugin)
            .add_plugins(ContextMenuPlugin)
            .add_plugins(ComboPlugin)
            .add_plugins(ThemeEditorPlugin)
            .add_plugins(FilterComboPlugin)
            .add_plugins(ScrollAreaPlugin)
            .add_plugins(SegmentedControlPlugin)
            .add_plugins(LightDarkTogglePlugin)
            .add_plugins(SettingRowPlugin)
            .add_plugins(TabBarPlugin)
            .add_plugins(StackPlugin)
            .add_plugins(ColorPalettePlugin)
            .add_plugins(ColorPaletteComboPlugin)
            .add_plugins(ColorPushButtonPlugin)
            .add_plugins(ItemsPlugin)
            .add_plugins(LabelPlugin)
            .add_plugins(EllipsisLabelPlugin)
            .add_plugins(CardPlugin)
            .add_plugins(CheckboxPlugin)
            .add_plugins(SwitchPlugin)
            .add_plugins(DividerPlugin)
            .add_plugins(IconPlugin)
            .add_plugins(IconButtonPlugin)
            .add_plugins(KbdPlugin)
            .add_plugins(PillPlugin)
            .add_plugins(ProgressBarPlugin)
            .add_plugins(LineBadgePlugin)
            .add_plugins(BadgePlugin)
            .add_plugins(FilterChipsPlugin)
            .add_plugins(ToolbarPlugin)
            .add_plugins(TooltipPlugin)
            .add_plugins(ToastPlugin)
            .add_plugins(CalloutPlugin)
            .add_plugins(GalleryPlugin)
            .add_plugins(NumericStepperPlugin)
            .add_plugins(SliderPlugin)
            .add_plugins(SpinnerPlugin)
            .add_plugins(PanelPlugin)
            .add_plugins(ModalPlugin)
            .add_plugins(ConfirmDialogPlugin)
            .add_plugins(CollapsibleCardPlugin)
            .add_plugins(TextFieldPlugin)
            .add_plugins(ThemePlugin)
            .add_plugins(BreadCrumbsPlugin)
            .add_plugins(LinkPlugin)
            .add_plugins(RevealPlugin)
            .add_systems(
                Last,
                report_extra_ui_roots.run_if(any_match_filter::<Added<UiRoot>>),
            )
            .add_observer(add_ui_root)
            .add_observer(add_ui_root_when_detached)
            .add_observer(drop_ui_root_when_parented)
            .add_observer(drop_ui_root_without_node)
            .add_observer(observer_transformer::<PointerOver>)
            .add_observer(observer_transformer::<PointerPress>)
            .add_observer(observer_transformer::<PointerRelease>)
            .add_observer(observer_transformer::<PointerClick>)
            .add_observer(observer_transformer::<PointerDrag>)
            .add_observer(observer_transformer::<PointerDragEnd>)
            .add_observer(observer_transformer::<PointerOut>)
            .add_observer(observer_transformer::<PointerCancel>);
    }

    fn finish(&self, app: &mut App) {
        if !app.is_plugin_added::<ButtonPlugin>() {
            app.add_plugins(ButtonPlugin);
        }
        if !app.is_plugin_added::<HeadlessCheckboxPlugin>() {
            app.add_plugins(HeadlessCheckboxPlugin);
        }
        if !app.is_plugin_added::<ListBoxPlugin>() {
            app.add_plugins(ListBoxPlugin);
        }
        if !app.is_plugin_added::<ScrollbarPlugin>() {
            app.add_plugins(ScrollbarPlugin);
        }
        if !app.is_plugin_added::<HeadlessSliderPlugin>() {
            app.add_plugins(HeadlessSliderPlugin);
        }
        if !app.is_plugin_added::<TabPlugin>() {
            app.add_plugins(TabPlugin);
        }
        if !app.is_plugin_added::<InputFocusPlugin>() {
            app.add_plugins(InputFocusPlugin);
        }
        if !app.is_plugin_added::<InputDispatchPlugin>() {
            app.add_plugins(InputDispatchPlugin);
        }
        if !app.is_plugin_added::<TabNavigationPlugin>() {
            app.add_plugins(TabNavigationPlugin);
        }
        if !app.is_plugin_added::<CursorIconPlugin>() {
            app.add_plugins(CursorIconPlugin);
        }
    }
}

fn add_ui_root(t: On<Add<Node>>, mut commands: Commands) {
    let mut node = commands.entity(t.event().event_target());
    node.queue_silenced(mark_ui_root);
}

fn add_ui_root_when_detached(t: On<Remove<ChildOf>>, mut commands: Commands) {
    // Queued: the `ChildOf` is still on the node here, and a despawn removes it too.
    let mut node = commands.entity(t.event().event_target());
    node.queue_silenced(mark_ui_root);
}

fn mark_ui_root(mut node: EntityWorldMut) {
    if !node.contains::<Node>()
        || node.contains::<ChildOf>()
        || node.contains::<UiTargetCamera>()
        || node.contains::<UiRoot>()
    {
        return;
    }
    let own = AppOwned {
        name: node.contains::<Name>(),
        tab_group: node.contains::<TabGroup>(),
    };
    node.insert((UiRoot, own));
}

/// What a node had of its own before it became a [`UiRoot`].
#[derive(Component)]
struct AppOwned {
    name: bool,
    tab_group: bool,
}

fn drop_ui_root_when_parented(t: On<Insert<ChildOf>>, mut commands: Commands) {
    let mut node = commands.entity(t.event().event_target());
    node.queue_silenced(unmark_ui_root);
}

fn drop_ui_root_without_node(t: On<Remove<Node>>, mut commands: Commands) {
    // Queued: the `Node` is still there, and a despawn removes it too.
    let mut node = commands.entity(t.event().event_target());
    node.queue_silenced(unmark_ui_root);
}

fn unmark_ui_root(mut node: EntityWorldMut) {
    if !node.contains::<UiRoot>() {
        return;
    }
    let own = node.take::<AppOwned>();
    // The values are checked too: the app may have replaced either one since.
    let brought_name = !own.as_ref().is_some_and(|own| own.name)
        && node
            .get::<Name>()
            .is_some_and(|name| name.as_str() == "UiRoot");
    let brought_tab_group = !own.is_some_and(|own| own.tab_group)
        && node
            .get::<TabGroup>()
            .is_some_and(|group| group.order == 0 && !group.modal);
    node.remove::<UiRoot>();
    if brought_name {
        node.remove::<Name>();
    }
    if brought_tab_group {
        // A tab group nested in the root's would make Tab skip controls.
        node.remove::<TabGroup>();
    }
}

// In `Last`, so a node attached in the frame it became a root does not count.
fn report_extra_ui_roots(roots: Query<(), With<UiRoot>>) {
    let count = roots.iter().count();
    if count > 1 {
        error!(
            "Only one root node is allowed for the app's UI, found {count}; \
             root nodes aimed at another camera (`UiTargetCamera`) are not counted"
        );
    }
}

/// Marks the one node without a parent that all other UI hangs off.
///
/// Added to a [`Node`] without a [`UiTargetCamera`] that is spawned without a parent, or loses
/// its [`ChildOf`]; a spawned node takes the camera in the same bundle. Removed when the node
/// gets a [`ChildOf`] or loses its [`Node`], with the [`Name`] and [`TabGroup`] it brought; the app's own stay, unless
/// equal to those and inserted after the marker. An error is logged when a root appears and it
/// is not the only one.
///
/// A non-modal [`TabGroup`] on a direct child of the root is not supported: Tab no longer
/// reaches every control. Put the group on a node below a plain one.
#[derive(Component, Debug, Copy, Clone)]
#[require(Name::new("UiRoot"), TabGroup::new(0))]
pub struct UiRoot;

/// What the pointer did to a widget.
#[derive(Copy, Clone, Debug)]
enum MouseKind {
    Over,
    /// A touch counts as [`PointerButton::Primary`], here and in the other button variants.
    Pressed(PointerButton),
    Released(PointerButton),
    /// The pointer pressed and released on the widget without moving off it.
    Click(PointerButton),
    /// The pointer moved while a button was held down on the widget.
    Drag {
        button: PointerButton,
        /// How far the pointer moved since the press, in logical pixels.
        distance: Vec2,
    },
    /// A drag ended, also for a release off the widget, which sends it no [`Self::Released`].
    DragEnd(PointerButton),
    Out,
    /// The press ended without a release.
    Cancel(CancelCause),
}

impl MouseKind {
    const fn pressed(self) -> bool {
        matches!(self, Self::Pressed(PointerButton::Primary))
    }

    /// A secondary or middle press or release, which leaves a held row or scroll thumb held.
    const fn of_another_button(self) -> bool {
        matches!(
            self,
            Self::Pressed(PointerButton::Secondary | PointerButton::Middle)
                | Self::Released(PointerButton::Secondary | PointerButton::Middle)
        )
    }
}

/// Who ended a press with [`MouseKind::Cancel`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum CancelCause {
    /// The system took the pointer away, as when a touch is interrupted.
    System,
    /// A widget took the press over; the pointer is still down.
    Widget,
}

/// A pointer interaction with `entity`, re-triggered from Bevy's [`PointerEvent`]s.
#[derive(EntityEvent, Copy, Clone, Debug)]
struct MouseEvent {
    entity: Entity,
    kind: MouseKind,
    pointer: PointerId,
    /// The camera and depth of the hit a press or click came from.
    press_hit: Option<(Entity, f32)>,
    /// Where the pointer is, in logical pixels of its render target.
    position: Vec2,
    /// A press that the widget will not act on.
    rejected: bool,
    /// Another pointer presses the widget and is still on it.
    other_pointer_holds: bool,
}

impl MouseEvent {
    const fn touch(&self) -> bool {
        matches!(self.pointer, PointerId::Touch(_))
    }

    /// Whether the hover look shows; a finger never hovers, so no look tests for touch itself.
    const fn hovered(&self) -> bool {
        !self.touch() && !matches!(self.kind, MouseKind::Out | MouseKind::Cancel(_))
    }

    /// [`Self::hovered`] on a node, where a finger's event leaves the look of a mouse on it.
    fn hovered_over(&self, lock: &HoverLock, hovered: Hovered) -> bool {
        self.hovered() || self.touch() && lock.hovered(hovered)
    }

    /// Whether the pressed look shows.
    const fn pressed(&self) -> bool {
        self.kind.pressed() && !self.rejected
    }

    /// [`Self::pressed`] for a node that shows its press (`held`, from [`Holders::shows_press`]),
    /// which a pointer arriving on it leaves so, as does one leaving it while the holder stays.
    const fn pressed_while(&self, held: bool) -> bool {
        self.pressed()
            || held
                && (matches!(self.kind, MouseKind::Over)
                    // A node its holder slid off looks at rest.
                    || matches!(self.kind, MouseKind::Out) && self.other_pointer_holds)
    }
}

/// Keeps [`Pressed`] on the item view `view` while it is held, as Bevy does on a button.
fn track_hold(commands: &mut Commands, view: Entity, event: &MouseEvent) {
    if event.pressed() {
        commands.entity(view).try_insert(Pressed);
    } else if matches!(
        event.kind,
        MouseKind::Released(PointerButton::Primary)
            | MouseKind::DragEnd(PointerButton::Primary)
            | MouseKind::Cancel(_)
    ) {
        commands.entity(view).try_remove::<Pressed>();
    }
}

trait ToMouseEvent {
    fn to_mouse_kind(&self) -> MouseKind;

    fn press_hit(&self) -> Option<(Entity, f32)> {
        None
    }
}

impl ToMouseEvent for PointerOver {
    fn to_mouse_kind(&self) -> MouseKind {
        MouseKind::Over
    }
}

impl ToMouseEvent for PointerPress {
    fn to_mouse_kind(&self) -> MouseKind {
        MouseKind::Pressed(self.button)
    }

    fn press_hit(&self) -> Option<(Entity, f32)> {
        Some((self.hit.camera, self.hit.depth))
    }
}

impl ToMouseEvent for PointerRelease {
    fn to_mouse_kind(&self) -> MouseKind {
        MouseKind::Released(self.button)
    }
}

impl ToMouseEvent for PointerClick {
    fn to_mouse_kind(&self) -> MouseKind {
        MouseKind::Click(self.button)
    }

    fn press_hit(&self) -> Option<(Entity, f32)> {
        Some((self.hit.camera, self.hit.depth))
    }
}

impl ToMouseEvent for PointerDrag {
    fn to_mouse_kind(&self) -> MouseKind {
        MouseKind::Drag {
            button: self.button,
            distance: self.distance,
        }
    }
}

impl ToMouseEvent for PointerDragEnd {
    fn to_mouse_kind(&self) -> MouseKind {
        MouseKind::DragEnd(self.button)
    }
}

impl ToMouseEvent for PointerOut {
    fn to_mouse_kind(&self) -> MouseKind {
        MouseKind::Out
    }
}

impl ToMouseEvent for PointerCancel {
    fn to_mouse_kind(&self) -> MouseKind {
        MouseKind::Cancel(CancelCause::System)
    }
}

/// How far a pointer must move, in logical pixels, before a press is a drag.
pub(crate) const DRAG_THRESHOLD: f32 = 3.0;

/// Call from a hook: `#[require(..)]` is skipped when the app brings its own `Node`.
pub(crate) fn stack_in_column(world: &mut DeferredWorld, entity: Entity) {
    if let Some(mut node) = world.get_mut::<Node>(entity) {
        node.flex_direction = FlexDirection::Column;
    }
}

/// While set, `MouseKind::Over` is not sent and [`HoverLock::hovered`] is false.
#[derive(Resource, Debug, Default)]
struct HoverLock(bool);

impl HoverLock {
    /// Whether a look shows as hovered: use this, not `Hovered::get`.
    fn hovered(&self, hovered: Hovered) -> bool {
        !self.0 && hovered.get()
    }
}

/// Once [`HoverLock`] is released, restyles what the mouse rests on as if it had just entered.
fn restore_hover(
    hover_lock: Option<Res<HoverLock>>,
    hover_map: Option<Res<HoverMap>>,
    hovered: Query<(Entity, &Hovered)>,
    mut commands: Commands,
) {
    if !hover_lock.is_some_and(|lock| lock.is_changed() && !lock.0) {
        return;
    }
    // For the looks on `Changed<Hovered>`; `Hovered` is immutable, so insert it again.
    for (entity, &hovered) in &hovered {
        if hovered.get() {
            commands.entity(entity).try_insert(hovered);
        }
    }
    // For the looks on `MouseKind::Over`.
    let under_mouse = hover_map
        .as_ref()
        .and_then(|map| map.get(&PointerId::Mouse));
    for &entity in under_mouse.into_iter().flat_map(|hits| hits.keys()) {
        commands.trigger(made_event(entity, MouseKind::Over, PointerId::Mouse));
    }
}

/// A [`MouseEvent`] the library makes itself.
const fn made_event(entity: Entity, kind: MouseKind, pointer: PointerId) -> MouseEvent {
    MouseEvent {
        entity,
        kind,
        pointer,
        press_hit: None,
        position: Vec2::ZERO,
        rejected: false,
        other_pointer_holds: false,
    }
}

/// Repaints `entity`, whose press `pointer` ended with no event reaching it.
fn repaint_lost_press(
    commands: &mut Commands,
    pointer: PointerId,
    entity: Entity,
    mouse_on_it: bool,
) {
    let cancel = MouseKind::Cancel(CancelCause::System);
    commands.trigger(made_event(entity, cancel, pointer));
    if mouse_on_it {
        commands.trigger(made_event(entity, MouseKind::Over, PointerId::Mouse));
    }
}

/// Re-triggers a pointer event `E` as a [`MouseEvent`].
fn observer_transformer<E>(
    trigger: On<E>,
    hover_lock: Res<HoverLock>,
    pans: Res<TouchPans>,
    rejection: Rejection,
    holders: Holders,
    mut commands: Commands,
) where
    E: PointerEvent
        + ToMouseEvent
        + for<'t> EntityEvent<Trigger<'t> = PropagateEntityTrigger<true, E, PointerTraversal>>,
{
    // Global, not on `UiRoot`: Bevy's `Button` stops most pointer events from bubbling to the root.
    let original = trigger.original_event_target();
    let kind = trigger.event().to_mouse_kind();
    if hover_lock.0 && matches!(kind, MouseKind::Over) {
        return;
    }
    let pointer = trigger.event().pointer().id;
    if matches!(kind, MouseKind::Click(_)) && pans.panned(pointer) {
        return;
    }
    if trigger.event_target() == original {
        let rejected = matches!(
            kind,
            MouseKind::Pressed(button) if rejection.rejects(button, pointer, original)
        );
        let other_pointer_holds =
            matches!(kind, MouseKind::Out) && holders.other_than(pointer, original);
        commands.trigger(MouseEvent {
            entity: original,
            kind,
            pointer,
            press_hit: trigger.event().press_hit(),
            position: trigger.event().pointer().location().position,
            rejected,
            other_pointer_holds,
        });
    }
}

/// Ends the press of `pointer` that a widget takes over, from `pressed` up to `last`: each node
/// loses `Pressed`, so a button fires no `Activate` on the lift, and gets a `Cancel`.
fn end_press(
    commands: &mut Commands,
    pointer: PointerId,
    pressed: Entity,
    last: Entity,
    parent_of: impl Fn(Entity) -> Option<Entity>,
) {
    let mut entity = pressed;
    loop {
        end_press_on(commands, pointer, entity);
        if entity == last {
            break;
        }
        let Some(parent) = parent_of(entity) else {
            break;
        };
        entity = parent;
    }
}

/// [`end_press`] for the one node `entity`.
fn end_press_on(commands: &mut Commands, pointer: PointerId, entity: Entity) {
    commands.entity(entity).try_remove::<Pressed>();
    primary_press::mute(commands, entity);
    let cancel = MouseKind::Cancel(CancelCause::Widget);
    commands.trigger(made_event(entity, cancel, pointer));
}

#[cfg(test)]
mod tests {
    use super::*;

    const FINGER: PointerId = PointerId::Touch(0);
    const PRESSED: MouseKind = MouseKind::Pressed(PointerButton::Primary);
    const RELEASED: MouseKind = MouseKind::Released(PointerButton::Primary);
    const CANCELS: [MouseKind; 2] = [
        MouseKind::Cancel(CancelCause::System),
        MouseKind::Cancel(CancelCause::Widget),
    ];

    const fn event(kind: MouseKind, pointer: PointerId) -> MouseEvent {
        MouseEvent {
            entity: Entity::PLACEHOLDER,
            kind,
            pointer,
            press_hit: None,
            position: Vec2::ZERO,
            rejected: false,
            other_pointer_holds: false,
        }
    }

    #[test]
    fn a_fingers_event_shows_the_hover_of_a_resting_mouse_unless_locked() {
        let (on, off) = (Hovered(true), Hovered(false));
        for kind in [MouseKind::Over, MouseKind::Out, PRESSED, RELEASED] {
            assert!(event(kind, FINGER).hovered_over(&HoverLock(false), on));
            assert!(!event(kind, FINGER).hovered_over(&HoverLock(false), off));
            assert!(!event(kind, FINGER).hovered_over(&HoverLock(true), on));
        }
        assert!(!event(MouseKind::Out, PointerId::Mouse).hovered_over(&HoverLock(false), on));
    }

    #[test]
    fn a_mouse_hovers_until_it_goes_out_or_is_canceled() {
        assert!(event(MouseKind::Over, PointerId::Mouse).hovered());
        assert!(event(RELEASED, PointerId::Mouse).hovered());
        assert!(!event(MouseKind::Out, PointerId::Mouse).hovered());
        for kind in CANCELS {
            assert!(!event(kind, PointerId::Mouse).hovered());
        }
    }

    #[test]
    fn a_finger_never_hovers_but_presses() {
        for kind in [MouseKind::Over, PRESSED, RELEASED] {
            assert!(!event(kind, FINGER).hovered());
        }
        assert!(event(PRESSED, FINGER).pressed());
        assert!(!event(RELEASED, FINGER).pressed());
        for kind in CANCELS {
            assert!(!event(kind, FINGER).pressed());
        }
    }

    #[derive(Resource, Default)]
    struct Canceled(Vec<Entity>);

    #[test]
    fn ending_a_press_cancels_it_up_to_the_last_node_for_the_same_pointer() {
        let mut app = App::new();
        app.init_resource::<Canceled>().add_observer(
            |t: On<MouseEvent>, mut canceled: ResMut<Canceled>| {
                assert!(t.event().touch());
                assert!(matches!(
                    t.event().kind,
                    MouseKind::Cancel(CancelCause::Widget)
                ));
                canceled.0.push(t.event().entity);
            },
        );
        let world = app.world_mut();
        let outside = world.spawn(Pressed).id();
        let last = world.spawn((Pressed, ChildOf(outside))).id();
        let pressed = world.spawn((Pressed, ChildOf(last))).id();

        end_press(&mut world.commands(), FINGER, pressed, last, |entity| {
            (entity == pressed).then_some(last)
        });
        world.flush();

        let canceled = world.get_resource::<Canceled>().map(|c| c.0.as_slice());
        assert_eq!(canceled, Some([pressed, last].as_slice()));
        assert!(!world.entity(pressed).contains::<Pressed>());
        assert!(!world.entity(last).contains::<Pressed>());
        assert!(world.entity(outside).contains::<Pressed>());
    }
}
