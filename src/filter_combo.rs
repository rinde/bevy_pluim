//! `FilterCombo`: a [`Combo`](crate::combo::Combo) whose popup has a search box that filters
//! the options as a person types.

use accesskit::{Live, Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{FocusCause, FocusGained, FocusLost, FocusedInput, InputFocus};
use bevy::picking::pointer::PointerInput;
use bevy::prelude::*;
use bevy::text::{EditableText, TextEdit};
use bevy::ui::{ComputedNode, UiGlobalTransform, UiSystems};
use bevy::ui_widgets::{Activate, ActiveDescendant};

use crate::MouseEvent;
use crate::combo::{
    CHEVRON_SIZE, ComboButton, ComboList, ComboPlaceholder, ComboState, PLACEHOLDER_TEXT, chevron,
    selected_text,
};
use crate::float::{Float, UiViewport, fit_vertically, keep_in_window_x};
use crate::focus::{
    AccessibilitySync, FOCUS_RING_OFFSET, FOCUS_RING_REACH, FOCUS_RING_WIDTH, Unreachable, node_id,
    sync_controls, sync_label, sync_role, sync_value,
};
use crate::glyph_images::{GlyphKey, shared};
use crate::icon::Icon;
use crate::list::{CornerStyle, HeaderRow, ItemView, ItemViewCreator, ItemViewSpawner, List};
use crate::popup::{self, AncestorScroll, ButtonLook, PopupPointers};
use crate::push_button::{NoDefaultHover, PushButton, PushButtonLabel, PushButtonRefs};
use crate::scroll_area::{popup_scroll_bar, step_flings, update_scroll_position};
use crate::select::{Item, ItemOf, Selection, SelectionParam, SelectionValue};
use crate::text_field::{OwnKeys, TextField, TextFieldChange, TextFieldRefs};
use crate::theme::Theme;

/// Registers the systems and observers of [`FilterCombo`].
#[derive(Debug, Copy, Clone)]
pub struct FilterComboPlugin;

impl Plugin for FilterComboPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                close_on_outside_click,
                selection_change,
                (mark_dirty, apply_filters).chain(),
                style_active_options,
                (|| None::<Entity>)
                    .pipe(theme_filter_combos)
                    .run_if(resource_changed::<Theme>),
            ),
        )
        .add_systems(
            Update,
            close_on_ancestor_scroll
                .after(update_scroll_position)
                .after(step_flings),
        )
        .add_systems(
            PostUpdate,
            (
                sync_accessibility.in_set(AccessibilitySync),
                place_open_popups.before(UiSystems::Layout),
                keep_active_in_view.after(UiSystems::PostLayout),
            ),
        )
        .add_observer(on_state)
        .add_observer(on_field_change)
        .add_observer(on_insert_filter_combo);
    }
}

const NO_MATCHES_TEXT: &str = "No matching items";

const SEARCH_PLACEHOLDER: &str = "Search..";

const SEARCH_NAME: &str = "Search";

/// Also the padding of the separated list, which scroll-into-view includes.
const POPUP_PADDING: f32 = 6.0;

/// Frames the active option is kept in view after a change: layout moves it a frame later.
const SETTLE_FRAMES: u8 = 3;

/// A button that opens a popup with a search box and a [`List`] of the options it filters.
///
/// Used like a [`Combo`](crate::combo::Combo). Filtering hides rows only: the [`Selection`] and
/// its items are never changed.
///
/// # Custom views
///
/// An [`ItemViewCreator`] put with the combo fills each option of the popup, and the button while
/// an item is selected, through the creator system: the button shows the creator's view of the
/// selected item in place of its text, and the placeholder text while nothing is selected. The
/// filter and the accessible value still read the [`Item<String>`] text of each item, so give an
/// item the words a person would type to find it. Put the creator with the combo: a later one is
/// not picked up.
///
/// # Keyboard
///
/// The focus stays in the search box: typing edits the query, Arrow Down and Arrow Up move the
/// active option, and Enter picks it as a click would. Escape, Tab and an outside click close
/// the popup without picking.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(on_add = Self::on_add, on_insert = Self::on_insert)]
#[require(
    Node {
        width: Val::Px(200.0),
        flex_direction: FlexDirection::Column,
        position_type: PositionType::Relative,
        ..default()
    },
    Name::new("FilterCombo"),
)]
pub struct FilterCombo {
    /// The accessible name of the combo; the search box is named "Search" without one.
    pub name: Option<String>,
}

impl FilterCombo {
    /// The same combo with `name` as its accessible name.
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    fn on_add(mut world: DeferredWorld, context: HookContext) {
        let root = context.entity;
        let combo_name = world.get::<Self>(root).and_then(|combo| combo.name.clone());
        let placeholder = world
            .get::<ComboPlaceholder>(root)
            .map_or_else(|| PLACEHOLDER_TEXT.to_string(), |p| p.0.clone());
        let creator = world.get::<ItemViewCreator>(root).copied();
        let chevron = shared(&mut world, GlyphKey::Chevron, chevron);
        let mut commands = world.commands();

        let button = commands
            .spawn((
                PushButton::from_label(placeholder),
                ComboButton,
                NoDefaultHover,
                FilterPart(root),
                Pickable {
                    should_block_lower: false,
                    ..default()
                },
                ChildOf(root),
            ))
            .with_children(|button| {
                button.spawn((
                    Icon::bundle(chevron, CHEVRON_SIZE),
                    Name::new("Chevron"),
                    Pickable::IGNORE,
                ));
            })
            .id();
        let value = creator.map(|_| {
            let value = commands
                .spawn((
                    Name::new("FilterComboValue"),
                    Node {
                        display: Display::None,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                    ChildOf(button),
                ))
                .id();
            commands.entity(button).insert_children(0, &[value]);
            value
        });
        let popup = commands
            .spawn((
                Name::new("FilterComboPopup"),
                Float,
                Node {
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(POPUP_PADDING)),
                    row_gap: Val::Px(POPUP_PADDING),
                    ..default()
                },
                BackgroundColor::default(),
                BorderColor::default(),
                Pickable::default(),
                Visibility::Hidden,
                FilterPart(root),
                ChildOf(root),
            ))
            .id();
        let field = commands
            .spawn((
                search_field(combo_name.as_deref()),
                FilterPart(root),
                ChildOf(popup),
            ))
            .id();
        let list = commands
            .spawn((
                List,
                CornerStyle::Separated,
                ComboList,
                FilterList,
                FilterPart(root),
                Unreachable,
                Node {
                    overflow: Overflow::scroll_y(),
                    min_height: Val::Px(0.0),
                    ..default()
                },
                ChildOf(popup),
            ))
            .id();
        if let Some(creator) = creator {
            commands.entity(list).insert(creator);
        }
        commands.spawn(popup_scroll_bar(list));
        let empty = commands
            .spawn((
                Name::new("FilterComboEmpty"),
                Text::new(NO_MATCHES_TEXT),
                FilterEmpty,
                FilterPart(root),
                Node {
                    display: Display::None,
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(10.0)),
                    ..default()
                },
                empty_accessibility(),
                ChildOf(popup),
            ))
            .id();
        commands.run_system_cached_with(
            finish_setup,
            Parts {
                root,
                button,
                popup,
                field,
                list,
                empty,
                value,
            },
        );
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(apply_name, context.entity);
    }
}

/// The parts of a [`FilterCombo`]. Only the widget builds it.
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct FilterComboRefs {
    button: Entity,
    popup: Entity,
    field: Entity,
    input: Entity,
    list: Entity,
    empty: Entity,
    value: Option<Entity>,
}

impl FilterComboRefs {
    /// The button.
    #[must_use]
    pub const fn button(&self) -> Entity {
        self.button
    }

    /// The popup.
    #[must_use]
    pub const fn popup(&self) -> Entity {
        self.popup
    }

    /// The search box.
    #[must_use]
    pub const fn field(&self) -> Entity {
        self.field
    }

    /// The text input inside the search box.
    #[must_use]
    pub const fn input(&self) -> Entity {
        self.input
    }

    /// The option list.
    #[must_use]
    pub const fn list(&self) -> Entity {
        self.list
    }

    /// The zero-results line.
    #[must_use]
    pub const fn empty(&self) -> Entity {
        self.empty
    }
}

#[derive(Component, Debug, Copy, Clone)]
struct FilterPart(Entity);

#[derive(Component, Debug, Copy, Clone)]
struct FilterList;

#[derive(Component, Debug, Copy, Clone)]
struct FilterEmpty;

#[derive(Component, Debug, Copy, Clone)]
struct ActiveOption;

#[derive(Component, Debug, Copy, Clone)]
struct FilterDirty;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
struct Active {
    item: Entity,
    view: Entity,
}

#[derive(Component, Debug, Clone, Default)]
struct FilterState {
    query: String,
    active: Option<Active>,
    fresh: bool,
    settle: u8,
}

#[derive(Debug, Copy, Clone)]
struct Parts {
    root: Entity,
    button: Entity,
    popup: Entity,
    field: Entity,
    list: Entity,
    empty: Entity,
    value: Option<Entity>,
}

fn search_field(name: Option<&str>) -> TextField {
    TextField::new("")
        .with_placeholder(SEARCH_PLACEHOLDER)
        .with_name(name.unwrap_or(SEARCH_NAME))
        .with_min_width(Val::Px(0.0))
        .with_max_width(Val::Auto)
}

fn empty_accessibility() -> AccessibilityNode {
    let mut node = AccessNode::new(Role::Status);
    node.set_label(NO_MATCHES_TEXT);
    node.set_live(Live::Polite);
    AccessibilityNode::from(node)
}

/// Runs once the search field has built its input.
fn finish_setup(parts: In<Parts>, fields: Query<&TextFieldRefs>, mut commands: Commands) {
    let Parts {
        root,
        button,
        popup,
        field,
        list,
        empty,
        value,
    } = parts.0;
    let Ok(field_refs) = fields.get(field) else {
        error!("the search field of FilterCombo {root} has no input");
        return;
    };
    let input = field_refs.input;
    commands
        .entity(input)
        .insert((FilterPart(root), OwnKeys))
        .observe(on_key)
        .observe(on_focus_lost);
    commands.entity(list).observe(on_list_focus);
    commands.entity(button).observe(
        move |_: On<Activate>, states: Query<&ComboState>, mut commands: Commands| {
            if let Ok(state) = states.get(root) {
                commands.entity(root).insert(state.inverse());
            }
        },
    );
    commands
        .entity(root)
        .insert((
            FilterComboRefs {
                button,
                popup,
                field,
                input,
                list,
                empty,
                value,
            },
            FilterState::default(),
            ComboState::Closed,
        ))
        .observe(handle_button_mouse_events);
    commands.run_system_cached_with(theme_filter_combos, Some(root));
}

fn apply_name(
    root: In<Entity>,
    combos: Query<(&FilterCombo, &FilterComboRefs)>,
    mut commands: Commands,
) {
    let Ok((combo, refs)) = combos.get(root.0) else {
        return;
    };
    commands
        .entity(refs.field)
        .insert(search_field(combo.name.as_deref()));
}

fn on_insert_filter_combo(
    t: On<Insert<FilterCombo>>,
    refs: Query<(), With<FilterComboRefs>>,
    mut commands: Commands,
) {
    let root = t.event().event_target();
    if refs.contains(root) {
        commands.entity(root).insert(FilterDirty);
    }
}

fn on_state(
    t: On<Insert<ComboState>>,
    mut combos: Query<(
        &FilterComboRefs,
        &ComboState,
        &mut FilterState,
        &FilterCombo,
    )>,
    mut focus: ResMut<InputFocus>,
    mut nodes: Query<&mut AccessibilityNode>,
    mut commands: Commands,
) {
    let root = t.event().event_target();
    let Ok((refs, &state, mut filter, combo)) = combos.get_mut(root) else {
        return;
    };
    let open = state == ComboState::Open;
    popup::show_popup(&mut commands, open, refs.input, refs.popup);
    if open {
        *filter = FilterState {
            fresh: true,
            ..default()
        };
        commands
            .entity(refs.field)
            .insert(search_field(combo.name.as_deref()));
        commands.entity(root).insert(FilterDirty);
        focus.set(refs.input, FocusCause::Navigated);
    } else {
        set_active(&mut commands, &mut filter, refs.input, None);
        let on_popup = focus
            .get()
            .is_some_and(|focused| focused == refs.input || focused == refs.list);
        if on_popup {
            focus.set(refs.button, FocusCause::Navigated);
        }
    }
    if let Ok(mut node) = nodes.get_mut(refs.button)
        && node.is_expanded() != Some(open)
    {
        popup::set_expanded(&mut node, open);
    }
}

fn mark_dirty(
    lists: Query<&FilterPart, (With<FilterList>, Changed<Children>)>,
    renamed: Query<&ItemOf, Changed<Item<String>>>,
    combos: Query<(Entity, &FilterComboRefs, &ComboState)>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    for part in &lists {
        if let Ok(mut combo) = commands.get_entity(part.0) {
            combo.insert(FilterDirty);
        }
    }
    if renamed.is_empty() {
        return;
    }
    let owners: EntityHashSet = renamed.iter().map(|owner| owner.0).collect();
    for (combo, refs, state) in &combos {
        if *state == ComboState::Open
            && selections
                .sources_of(refs.list)
                .is_some_and(|(_, items)| owners.contains(&items))
        {
            commands.entity(combo).insert(FilterDirty);
        }
    }
}

fn matches(label: &str, lowercase_query: &str) -> bool {
    lowercase_query.is_empty() || label.to_lowercase().contains(lowercase_query)
}

fn apply_filters(
    dirty: Query<Entity, With<FilterDirty>>,
    mut combos: Query<(&FilterComboRefs, &ComboState, &mut FilterState)>,
    children: Query<&Children>,
    mut rows: Query<(&ItemView, &mut Node, Has<HeaderRow>), Without<FilterEmpty>>,
    items: Query<&Item<String>>,
    mut empties: Query<&mut Node, (With<FilterEmpty>, Without<ItemView>)>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    for root in &dirty {
        commands.entity(root).remove::<FilterDirty>();
        let Ok((refs, &state, mut filter)) = combos.get_mut(root) else {
            continue;
        };
        if state != ComboState::Open {
            continue;
        }
        let query = filter.query.to_lowercase();
        let mut shown = Vec::new();
        for row in children
            .get(refs.list)
            .into_iter()
            .flat_map(RelationshipTarget::iter)
        {
            let Ok((view, mut node, is_header)) = rows.get_mut(row) else {
                continue;
            };
            // A header shows while the query is empty and hides while one is typed.
            let found = if is_header {
                query.is_empty()
            } else {
                items
                    .get(view.item_ref)
                    .is_ok_and(|item| matches(&item.data, &query))
            };
            let display = if found { Display::Flex } else { Display::None };
            if node.display != display {
                node.display = display;
            }
            // A header is never active, so arrows and Enter cannot reach it.
            if found && !is_header {
                shown.push(Active {
                    item: view.item_ref,
                    view: row,
                });
            }
        }

        let kept = filter.active.and_then(|active| {
            shown
                .iter()
                .find(|shown| shown.item == active.item)
                .copied()
        });
        let next = kept.or_else(|| {
            let selection = if filter.fresh {
                selections.get(refs.list)
            } else {
                None
            };
            selection
                .and_then(|selection| shown.iter().find(|shown| selection.is_selected(shown.item)))
                .or_else(|| shown.first())
                .copied()
        });
        if !shown.is_empty() {
            filter.fresh = false;
        }
        set_active(&mut commands, &mut filter, refs.input, next);

        if let Ok(mut node) = empties.get_mut(refs.empty) {
            let display = if shown.is_empty() {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != display {
                node.display = display;
            }
        }
        filter.settle = SETTLE_FRAMES;
    }
}

fn set_active(
    commands: &mut Commands,
    filter: &mut FilterState,
    input: Entity,
    next: Option<Active>,
) {
    if filter.active == next {
        return;
    }
    if let Ok(mut input) = commands.get_entity(input) {
        input.insert(ActiveDescendant(next.map(|active| active.view)));
    }
    if let Some(old) = filter.active
        && let Ok(mut row) = commands.get_entity(old.view)
    {
        row.remove::<ActiveOption>();
    }
    if let Some(new) = next
        && let Ok(mut row) = commands.get_entity(new.view)
    {
        row.insert(ActiveOption);
    }
    filter.active = next;
}

fn on_field_change(
    t: On<TextFieldChange>,
    parts: Query<&FilterPart>,
    mut states: Query<&mut FilterState>,
    mut commands: Commands,
) {
    let Ok(part) = parts.get(t.event().entity) else {
        return;
    };
    let Ok(mut filter) = states.get_mut(part.0) else {
        return;
    };
    if filter.query != t.event().value {
        filter.query.clone_from(&t.event().value);
        filter.fresh = false;
        commands.entity(part.0).insert(FilterDirty);
    }
}

fn shown_rows(
    list: Entity,
    children: &Query<&Children>,
    rows: &Query<(&ItemView, &Node, Has<HeaderRow>), Without<FilterEmpty>>,
) -> Vec<Active> {
    children
        .get(list)
        .into_iter()
        .flat_map(RelationshipTarget::iter)
        .filter_map(|row| {
            let (view, node, is_header) = rows.get(row).ok()?;
            (node.display != Display::None && !is_header).then_some(Active {
                item: view.item_ref,
                view: row,
            })
        })
        .collect()
}

fn on_key(
    mut input: On<FocusedInput<KeyboardInput>>,
    parts: Query<&FilterPart>,
    mut combos: Query<(&FilterComboRefs, &ComboState, &mut FilterState)>,
    mut editables: Query<&mut EditableText>,
    children: Query<&Children>,
    rows: Query<(&ItemView, &Node, Has<HeaderRow>), Without<FilterEmpty>>,
    mut selections: SelectionParam,
    mut commands: Commands,
) {
    let target = input.event_target();
    let (Ok(&FilterPart(root)), Ok(mut editable)) = (parts.get(target), editables.get_mut(target))
    else {
        return;
    };
    if editable.is_composing() {
        return;
    }
    let Ok((refs, &state, mut filter)) = combos.get_mut(root) else {
        return;
    };
    if state != ComboState::Open {
        return;
    }
    let key = &input.event().input;
    let (pressed, repeat, key_code) = (key.state.is_pressed(), key.repeat, key.key_code);
    match key_code {
        KeyCode::ArrowDown | KeyCode::ArrowUp => {
            input.propagate(false);
            if !pressed {
                return;
            }
            // The text input also handled this key; undo its caret move.
            if matches!(
                editable.pending_edits.last(),
                Some(TextEdit::Up(_) | TextEdit::Down(_))
            ) {
                editable.pending_edits.pop();
            }
            let shown = shown_rows(refs.list, &children, &rows);
            if shown.is_empty() {
                return;
            }
            let at = filter
                .active
                .and_then(|active| shown.iter().position(|shown| shown.item == active.item));
            let last = shown.len() - 1;
            let next = match (key_code, at) {
                (KeyCode::ArrowDown, Some(at)) => (at + 1) % shown.len(),
                (KeyCode::ArrowDown, None) => 0,
                (_, Some(at)) => at.checked_sub(1).unwrap_or(last),
                (_, None) => last,
            };
            set_active(
                &mut commands,
                &mut filter,
                refs.input,
                shown.get(next).copied(),
            );
            filter.fresh = false;
            filter.settle = SETTLE_FRAMES;
        }
        KeyCode::Enter | KeyCode::NumpadEnter => {
            input.propagate(false);
            if !pressed || repeat {
                return;
            }
            let Some(active) = filter.active else {
                return;
            };
            let Some(multiple) = selections
                .get(refs.list)
                .map(SelectionValue::allow_multiple)
            else {
                return;
            };
            selections.update_selection(refs.list, |selection| {
                selection.toggle_selected(active.item)
            });
            if !multiple {
                commands.entity(root).insert(ComboState::Closed);
            }
        }
        // Match the key code, not the logical key, which not every source of events fills in.
        KeyCode::Escape => {
            input.propagate(false);
            if pressed {
                commands.entity(root).insert(ComboState::Closed);
            }
        }
        _ => {}
    }
}

fn on_focus_lost(
    lost: On<FocusLost>,
    parts: Query<&FilterPart>,
    combos: Query<(&FilterComboRefs, &ComboState)>,
    pointers: PopupPointers,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let Ok(&FilterPart(root)) = parts.get(lost.event().entity) else {
        return;
    };
    let Ok((refs, &state)) = combos.get(root) else {
        return;
    };
    let over = |entity: Entity| pointers.over(None, entity);
    let open = state == ComboState::Open;
    if open {
        // A press on the button toggles the popup on release; closing here would reopen it.
        if pointers.pressed_over(refs.button) {
            return;
        }
        if focus.get() == Some(refs.button) {
            commands.entity(root).insert(ComboState::Closed);
            return;
        }
        // A click inside the popup keeps it open and gives the focus back to the box.
        if over(refs.popup) {
            if focus.get().is_none_or(|focused| focused == refs.list) {
                focus.set(refs.input, FocusCause::Navigated);
            }
            return;
        }
    }
    if focus.get().is_none() {
        focus.set(refs.button, FocusCause::Navigated);
    }
    if open {
        commands.entity(root).insert(ComboState::Closed);
    }
}

fn on_list_focus(
    gained: On<FocusGained>,
    parts: Query<&FilterPart>,
    combos: Query<(&FilterComboRefs, &ComboState)>,
    mut focus: ResMut<InputFocus>,
) {
    let Ok(&FilterPart(root)) = parts.get(gained.event().entity) else {
        return;
    };
    if let Ok((refs, &ComboState::Open)) = combos.get(root)
        && focus.get() == Some(refs.list)
    {
        focus.set(refs.input, FocusCause::Navigated);
    }
}

/// Closes an open combo on a primary release outside it. The list counts as inside for a
/// selection of many items.
fn close_on_outside_click(
    mut inputs: MessageReader<PointerInput>,
    pointers: PopupPointers,
    combos: Query<(Entity, &ComboState, &FilterComboRefs), With<FilterCombo>>,
    selections: SelectionParam,
    mut buttons: Query<(&mut BackgroundColor, &mut BorderColor), With<ComboButton>>,
    theme: Res<Theme>,
    mut commands: Commands,
) {
    for pointer in popup::primary_releases(&mut inputs) {
        if pointers.panned(pointer) {
            continue;
        }
        let over = |entity: Entity| pointers.over(Some(pointer), entity);
        for (root, &state, refs) in &combos {
            if state != ComboState::Open {
                continue;
            }
            let multiple = selections
                .get(refs.list)
                .is_some_and(SelectionValue::allow_multiple);
            let inside = over(refs.popup)
                && (multiple
                    || !over(refs.list)
                    || pointers.over_scroll_bar(Some(pointer), refs.list));
            if popup::closes_on_outside_release(true, over(refs.button), inside) {
                if let Ok((mut background, mut border)) = buttons.get_mut(refs.button) {
                    popup::apply_look(ButtonLook::Resting, &theme, &mut background, &mut border);
                }
                commands.entity(root).insert(ComboState::Closed);
            }
        }
    }
}

fn close_on_ancestor_scroll(
    combos: Query<(Entity, &ComboState), With<FilterCombo>>,
    scroll: AncestorScroll,
    mut commands: Commands,
) {
    for (entity, state) in &combos {
        if *state == ComboState::Open && scroll.above(entity) {
            commands.entity(entity).insert(ComboState::Closed);
        }
    }
}

fn handle_button_mouse_events(
    trigger: On<MouseEvent>,
    combos: Query<(&FilterComboRefs, &ComboState)>,
    mut buttons: Query<(&mut BackgroundColor, &mut BorderColor), With<ComboButton>>,
    theme: Res<Theme>,
) {
    let Ok((refs, state)) = combos.get(trigger.event().event_target()) else {
        return;
    };
    let Ok((mut background, mut border)) = buttons.get_mut(refs.button) else {
        return;
    };
    if let Some(look) = popup::button_look(
        trigger.event().kind,
        trigger.event().hovered(),
        *state == ComboState::Open,
    ) {
        popup::apply_look(look, &theme, &mut background, &mut border);
    }
}

fn place_open_popups(
    viewport: UiViewport,
    combos: Query<(&ComboState, &FilterComboRefs)>,
    buttons: Query<(&ComputedNode, &UiGlobalTransform), With<ComboButton>>,
    mut popups: Query<(&mut Node, &ComputedNode), With<Float>>,
) {
    for (state, refs) in &combos {
        if *state != ComboState::Open {
            continue;
        }
        let (Ok((button_computed, button_transform)), Ok((mut node, popup_computed))) =
            (buttons.get(refs.button), popups.get_mut(refs.popup))
        else {
            continue;
        };
        let Some(target) = viewport.size_of(refs.button) else {
            continue;
        };
        let scale = button_computed.inverse_scale_factor();
        let button_size = button_computed.size() * scale;
        let button_center = button_transform.translation * scale;
        let popup_size = popup_computed.size() * popup_computed.inverse_scale_factor();
        let left = Val::Px(keep_in_window_x(
            button_center.x - button_size.x / 2.0,
            popup_size.x,
            target.x,
        ));
        let fit = fit_vertically(
            button_center.y - button_size.y / 2.0,
            button_center.y + button_size.y / 2.0,
            0.0,
            popup_size.y,
            target.y,
        );
        let (top, max_height, min_width) = (
            Val::Px(fit.top),
            Val::Px(fit.max_height),
            Val::Px(button_size.x),
        );
        if node.left != left
            || node.top != top
            || node.max_height != max_height
            || node.min_width != min_width
        {
            node.left = left;
            node.top = top;
            node.max_height = max_height;
            node.min_width = min_width;
        }
    }
}

/// Scrolls the list, never a scroll area around the combo, to show the active option.
fn keep_active_in_view(
    mut combos: Query<(&FilterComboRefs, &ComboState, &mut FilterState)>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    mut lists: Query<&mut ScrollPosition, With<FilterList>>,
) {
    for (refs, &state, mut filter) in &mut combos {
        if filter.settle == 0 || state != ComboState::Open {
            continue;
        }
        filter.settle -= 1;
        let (Ok((list_computed, list_transform)), Ok(mut scroll)) =
            (nodes.get(refs.list), lists.get_mut(refs.list))
        else {
            continue;
        };
        let scale = list_computed.inverse_scale_factor();
        let list_size = list_computed.size() * scale;
        let max = ((list_computed.content_size() - list_computed.size()) * scale)
            .max(Vec2::ZERO)
            .y;
        let mut position = scroll.0.y.clamp(0.0, max);
        if let Some(active) = filter.active
            && let Ok((row_computed, row_transform)) = nodes.get(active.view)
        {
            let row_scale = row_computed.inverse_scale_factor();
            let row_size = row_computed.size() * row_scale;
            let row_top = row_size
                .y
                .mul_add(-0.5, row_transform.translation.y * row_scale);
            let list_top = list_size
                .y
                .mul_add(-0.5, list_transform.translation.y * scale);
            // The padding beside the first and last row counts as part of the row.
            let room = POPUP_PADDING.max(FOCUS_RING_REACH);
            let top = row_top - list_top + position - room;
            let bottom = room.mul_add(2.0, top + row_size.y);
            if top < position {
                position = top.clamp(0.0, max);
            } else if bottom > position + list_size.y {
                position = (bottom - list_size.y).clamp(0.0, max);
            }
        }
        if (scroll.0.y - position).abs() > f32::EPSILON {
            scroll.0.y = position;
        }
    }
}

fn sync_accessibility(
    combos: Query<(
        Entity,
        &FilterComboRefs,
        &ComboState,
        &FilterState,
        &FilterCombo,
    )>,
    selections: SelectionParam,
    items: Query<&Item<String>>,
    mut nodes: Query<&mut AccessibilityNode>,
) {
    for (combo, refs, &state, filter, config) in &combos {
        let open = state == ComboState::Open;
        if let Ok(mut node) = nodes.get_mut(refs.button) {
            let value = selections
                .get(combo)
                .map_or_else(String::new, |selection| selected_text(selection, &items));
            sync_role(&mut node, Role::ComboBox);
            sync_value(&mut node, &value);
            sync_controls(&mut node, refs.list);
            sync_name(&mut node, config.name.as_deref());
        }
        if let Ok(mut node) = nodes.get_mut(refs.input) {
            sync_role(&mut node, Role::ComboBox);
            sync_value(&mut node, &filter.query);
            sync_controls(&mut node, refs.list);
            if node.is_expanded() != Some(open) {
                popup::set_expanded(&mut node, open);
            }
            let active = if open {
                filter.active.map(|active| node_id(active.view))
            } else {
                None
            };
            if node.active_descendant() != active {
                match active {
                    Some(id) => node.set_active_descendant(id),
                    None => node.clear_active_descendant(),
                }
            }
        }
    }
}

fn sync_name(node: &mut Mut<AccessibilityNode>, name: Option<&str>) {
    match name {
        Some(name) => sync_label(node, name),
        None => {
            if node.label().is_some() {
                node.clear_label();
            }
        }
    }
}

fn selection_change(
    changed: Query<Entity, Changed<Selection>>,
    fresh: Query<Entity, Added<FilterComboRefs>>,
    placeholders: Query<Entity, Changed<ComboPlaceholder>>,
    renamed: Query<Entity, Changed<Item<String>>>,
    combos: Query<(Entity, &Selection), With<FilterCombo>>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    for (combo, selection) in &combos {
        let renamed_selected = !renamed.is_empty()
            && selections
                .get(combo)
                .is_some_and(|value| value.iter().any(|item| renamed.contains(item)));
        let selection_changed = changed.iter().any(|changed| match selection {
            Selection::Ref(entity) => changed == *entity || changed == combo,
            Selection::Value(_) => changed == combo,
        });
        if selection_changed
            || renamed_selected
            || fresh.contains(combo)
            || placeholders.contains(combo)
        {
            commands.run_system_cached_with(update_selection, combo);
        }
    }
}

fn update_selection(
    combo: In<Entity>,
    selections: SelectionParam,
    refs: Query<&FilterComboRefs>,
    button_refs: Query<&PushButtonRefs>,
    items: Query<&Item<String>>,
    placeholders: Query<&ComboPlaceholder>,
    creators: Query<&ItemViewCreator>,
    mut labels: Query<&mut Text, With<PushButtonLabel>>,
    mut nodes: Query<&mut Node>,
    mut commands: Commands,
) {
    let combo = combo.0;
    let (Ok(refs), Some((selection_ref, selection))) =
        (refs.get(combo), selections.get_with_ref(combo))
    else {
        return;
    };
    if selections
        .get_ref(refs.list)
        .is_none_or(|existing| existing != selection_ref)
    {
        commands
            .entity(refs.list)
            .insert(Selection::reference(selection_ref));
    }
    let Ok(button) = button_refs.get(refs.button) else {
        return;
    };
    if let (Some(value), Ok(creator)) = (refs.value, creators.get(combo)) {
        let selected = selection.iter().next();
        for (part, display) in [
            (button.label(), selected.is_none()),
            (value, selected.is_some()),
        ] {
            if let Ok(mut node) = nodes.get_mut(part) {
                let display = if display {
                    Display::Flex
                } else {
                    Display::None
                };
                if node.display != display {
                    node.display = display;
                }
            }
        }
        commands.entity(value).despawn_related::<Children>();
        if let Some(item) = selected {
            commands.run_system_with(creator.create, ItemViewSpawner { item, view: value });
        }
    }
    let Ok(mut text) = labels.get_mut(button.label()) else {
        return;
    };
    text.0 = if selection.is_empty() {
        placeholders
            .get(combo)
            .map_or_else(|_| PLACEHOLDER_TEXT.to_string(), |p| p.0.clone())
    } else {
        selected_text(selection, &items)
    };
}

fn style_active_options(
    added: Query<Entity, Added<ActiveOption>>,
    active: Query<Entity, With<ActiveOption>>,
    mut removed: RemovedComponents<ActiveOption>,
    theme: Res<Theme>,
    mut commands: Commands,
) {
    let ring = Outline {
        width: Val::Px(FOCUS_RING_WIDTH),
        offset: Val::Px(FOCUS_RING_OFFSET),
        color: theme.colors().focus_ring,
    };
    if theme.is_changed() {
        for row in &active {
            commands.entity(row).insert(ring);
        }
    } else {
        for row in &added {
            commands.entity(row).insert(ring);
        }
    }
    for row in removed.read() {
        if !active.contains(row)
            && let Ok(mut row) = commands.get_entity(row)
        {
            row.remove::<Outline>();
        }
    }
}

fn theme_filter_combos(
    combo: In<Option<Entity>>,
    theme: Res<Theme>,
    combos: Query<&FilterComboRefs>,
    mut popups: Query<(&mut Node, &mut BackgroundColor, &mut BorderColor), Without<FilterEmpty>>,
    mut empties: Query<(&mut TextColor, &mut TextFont), With<FilterEmpty>>,
) {
    let mut theme_one = |refs: &FilterComboRefs| {
        if let Ok((mut node, mut background, mut border)) = popups.get_mut(refs.popup) {
            node.border = UiRect::all(theme.border_thickness);
            background.0 = theme.colors().background_primary;
            border.set_all(theme.colors().border);
        }
        if let Ok((mut color, mut font)) = empties.get_mut(refs.empty) {
            color.set_if_neq(TextColor(theme.colors().text_secondary));
            let face = theme.body_font.clone().into();
            if font.font != face {
                font.font = face;
            }
            let size = Theme::font_size(theme.font_size_secondary);
            if font.font_size != size {
                font.font_size = size;
            }
        }
    };
    match combo.0 {
        Some(combo) => {
            if let Ok(refs) = combos.get(combo) {
                theme_one(refs);
            }
        }
        None => combos.iter().for_each(theme_one),
    }
}
