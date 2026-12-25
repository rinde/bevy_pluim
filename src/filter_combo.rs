//! `FilterCombo`: a [`Combo`](crate::combo::Combo) whose popup has a search box that filters
//! the options as a person types.

use accesskit::{Live, Node as AccessNode, Role};
use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{FocusCause, FocusGained, FocusedInput, InputFocus};
use bevy::prelude::*;
use bevy::text::{EditableText, TextEdit};
use bevy::ui::{ComputedNode, UiGlobalTransform, UiSystems};
use bevy::ui_widgets::ActiveDescendant;

use crate::combo::{
    CHEVRON_SIZE, ComboButton, ComboList, ComboPlaceholder, ComboState, PLACEHOLDER_TEXT, chevron,
    close_on_picks, selected_text,
};
use crate::float::Float;
use crate::focus::{
    AccessibilitySync, FOCUS_RING_OFFSET, FOCUS_RING_REACH, FOCUS_RING_WIDTH, FocusNodeOf,
    KeepsDisabledPress, Unreachable, node_id, sync_controls, sync_label, sync_role, sync_value,
};
use crate::glyph_images::{GlyphKey, shared};
use crate::icon::Icon;
use crate::list::{
    CornerStyle, HeaderRow, ItemView, ItemViewCreator, ItemViewSpawner, List, ListDormant,
    ListLayout, OwnsPointer, Pages,
};
use crate::popup::{self, ComboNames, PopupKind, PopupParts, ValueChanges};
use crate::push_button::{NoDefaultHover, PushButton, PushButtonLabel, PushButtonRefs};
use crate::scroll_area::{max_scroll, popup_scroll_bar};
use crate::select::{ChangedItems, Item, PickedFor, Selection, SelectionParam, SelectionValue};
use crate::stack_in_column;
use crate::text_field::{OwnKeys, TextField, TextFieldChange, TextFieldRefs};
use crate::theme::{Theme, one_or_all};

/// Registers the systems and observers of [`FilterCombo`].
#[derive(Debug, Copy, Clone)]
pub struct FilterComboPlugin;

impl Plugin for FilterComboPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                selection_change,
                (mark_dirty, apply_filters).chain(),
                style_active_options,
                (|| None::<Entity>)
                    .pipe(theme_filter_combos)
                    .run_if(resource_changed::<Theme>),
            ),
        )
        .add_systems(
            PostUpdate,
            (
                sync_accessibility.in_set(AccessibilitySync),
                keep_active_in_view
                    .after(UiSystems::PostLayout)
                    // While placing, the list is not yet capped and would be scrolled to its top.
                    .before(popup::place_opened_popups),
            ),
        )
        .add_observer(on_state)
        .add_observer(on_field_change)
        .add_observer(on_insert_filter_combo)
        .add_observer(on_insert_label)
        .add_observer(on_remove_label);
    }
}

const NO_MATCHES_TEXT: &str = "No matching items";

const SEARCH_PLACEHOLDER: &str = "Search..";

const SEARCH_NAME: &str = "Search";

/// Also the padding of the separated list, which scroll-into-view includes.
const POPUP_PADDING: f32 = 6.0;

/// The room scroll-into-view leaves around a row: the list's padding counts as part of it.
pub(crate) const fn reveal_room() -> f32 {
    POPUP_PADDING.max(FOCUS_RING_REACH)
}

/// Frames the active option is kept in view after a change: layout moves it a frame later.
const SETTLE_FRAMES: u8 = 3;

/// A button that opens a popup with a search box and a [`List`] of the options it filters.
///
/// Used like a [`Combo`](crate::combo::Combo). Filtering hides rows only: the [`Selection`] and
/// its items are never changed.
///
/// The component is immutable; insert a new value to change its name or texts, which keeps the
/// query:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::filter_combo::FilterCombo;
/// fn edit(mut combos: Query<&mut FilterCombo>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
///
/// The popup's rows exist only while it is open, and it shows one frame after opening, once laid
/// out.
///
/// # Custom views
///
/// An [`ItemViewCreator`] put with the combo fills each option of the popup at each opening, and
/// the button while an item is selected, through the creator system: the button shows the
/// creator's view of the selected item in place of its text, and the placeholder text while
/// nothing is selected. The filter and the accessible value still read the [`Item<String>`] text
/// of each item, so give an item the words a person would type to find it. Put the creator with
/// the combo: a later one is not picked up.
///
/// # Keyboard
///
/// The focus stays in the search box: typing edits the query, Arrow Down and Arrow Up move the
/// active option, Page Down and Page Up move it by the options in view, and Enter picks it as a
/// click would. Escape, Tab and an outside click close the popup without picking.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable, on_add = Self::on_add, on_insert = Self::on_insert)]
#[require(
    Node {
        width: Val::Px(200.0),
        flex_direction: FlexDirection::Column,
        position_type: PositionType::Relative,
        ..default()
    },
    Name::new("FilterCombo"),
    KeepsDisabledPress,
    OwnsPointer,
)]
pub struct FilterCombo {
    /// The accessible name of the combo and of its search box.
    ///
    /// An [`AccessibleLabel`] on the combo takes precedence.
    pub name: Option<String>,
    /// The text of the empty search box, "Search.." by default.
    pub search_placeholder: Option<String>,
    /// The accessible name of the search box of a combo without a name, "Search" by default.
    pub search_name: Option<String>,
    /// The text shown when no option matches, "No matching items" by default.
    pub no_matches_text: Option<String>,
}

impl FilterCombo {
    /// The same combo with `name` as its accessible name.
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The same combo with `placeholder` in its empty search box.
    #[must_use]
    pub fn with_search_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.search_placeholder = Some(placeholder.into());
        self
    }

    /// The same combo with `name` as the accessible name of its search box while it has no name.
    #[must_use]
    pub fn with_search_name(mut self, name: impl Into<String>) -> Self {
        self.search_name = Some(name.into());
        self
    }

    /// The same combo with `text` shown when no option matches.
    #[must_use]
    pub fn with_no_matches_text(mut self, text: impl Into<String>) -> Self {
        self.no_matches_text = Some(text.into());
        self
    }

    fn no_matches(&self) -> &str {
        self.no_matches_text.as_deref().unwrap_or(NO_MATCHES_TEXT)
    }

    fn on_add(mut world: DeferredWorld, context: HookContext) {
        let root = context.entity;
        stack_in_column(&mut world, root);
        let config = world.get::<Self>(root).cloned().unwrap_or_default();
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
                FocusNodeOf(root),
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
                search_field(&config, None),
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
                PickedFor(root),
                Unreachable,
                ListDormant,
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
                Text::new(config.no_matches()),
                FilterEmpty,
                FilterPart(root),
                Node {
                    display: Display::None,
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(10.0)),
                    ..default()
                },
                empty_accessibility(config.no_matches()),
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
            .run_system_cached_with(apply_texts, context.entity);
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

fn search_field(combo: &FilterCombo, label: Option<&AccessibleLabel>) -> TextField {
    let name = label
        .map(|label| label.0.as_str())
        .or(combo.name.as_deref())
        .or(combo.search_name.as_deref());
    TextField::new("")
        .with_placeholder(
            combo
                .search_placeholder
                .as_deref()
                .unwrap_or(SEARCH_PLACEHOLDER),
        )
        .with_name(name.unwrap_or(SEARCH_NAME))
        .with_min_width(Val::Px(0.0))
        .with_max_width(Val::Auto)
}

fn empty_accessibility(text: &str) -> AccessibilityNode {
    let mut node = AccessNode::new(Role::Status);
    node.set_label(text);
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
    let input = field_refs.input();
    commands
        .entity(input)
        .insert((FilterPart(root), OwnKeys))
        .observe(on_key);
    commands
        .entity(popup)
        .observe(popup::close_on_focus_lost(root))
        // For the app's controls in the rows: the search box has `on_key`.
        .observe(popup::close_on_escape(root));
    commands.entity(list).observe(on_list_focus);
    close_on_picks(&mut commands, root, list);
    commands
        .entity(button)
        .observe(popup::toggle_on_activate(root));
    let refs = FilterComboRefs {
        button,
        popup,
        field,
        input,
        list,
        empty,
        value,
    };
    let parts = PopupParts {
        kind: PopupKind::Filter,
        button,
        popup,
        focus: input,
        list,
        footer: None,
    };
    popup::insert_parts(&mut commands, root, (refs, FilterState::default()), parts);
    commands.run_system_cached_with(theme_filter_combos, Some(root));
}

fn apply_texts(
    root: In<Entity>,
    combos: Query<(
        &FilterCombo,
        &FilterComboRefs,
        &FilterState,
        Option<&AccessibleLabel>,
    )>,
    mut empties: Query<(&mut Text, &mut AccessibilityNode), With<FilterEmpty>>,
    mut commands: Commands,
) {
    let Ok((combo, refs, filter, label)) = combos.get(root.0) else {
        return;
    };
    let mut field = search_field(combo, label);
    // A new field sets its text, so hand it the query to keep it.
    field.value.clone_from(&filter.query);
    commands.entity(refs.field).insert(field);
    if let Ok((mut text, mut node)) = empties.get_mut(refs.empty) {
        if text.0 != combo.no_matches() {
            combo.no_matches().clone_into(&mut text.0);
        }
        sync_label(&mut node, combo.no_matches());
    }
}

fn on_insert_label(
    t: On<Insert<AccessibleLabel>>,
    combos: Query<(), With<FilterComboRefs>>,
    mut commands: Commands,
) {
    let root = t.event().event_target();
    if combos.contains(root) {
        commands.run_system_cached_with(apply_texts, root);
    }
}

fn on_remove_label(
    t: On<Remove<AccessibleLabel>>,
    combos: Query<(), With<FilterComboRefs>>,
    mut commands: Commands,
) {
    let root = t.event().event_target();
    if combos.contains(root) {
        commands.run_system_cached_with(apply_texts, root);
    }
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
        Option<&AccessibleLabel>,
    )>,
    mut commands: Commands,
) {
    let root = t.event().event_target();
    let Ok((refs, &state, mut filter, combo, label)) = combos.get_mut(root) else {
        return;
    };
    if state == ComboState::Open {
        *filter = FilterState {
            fresh: true,
            ..default()
        };
        commands
            .entity(refs.field)
            .insert(search_field(combo, label));
        commands.entity(root).insert(FilterDirty);
    } else {
        set_active(&mut commands, &mut filter, refs.input, None);
    }
}

fn mark_dirty(
    lists: Query<&FilterPart, (With<FilterList>, Changed<Children>)>,
    renamed: ChangedItems<String>,
    combos: Query<(Entity, &FilterComboRefs, &ComboState)>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    for part in &lists {
        if let Ok(mut combo) = commands.get_entity(part.0) {
            combo.insert(FilterDirty);
        }
    }
    let owners: EntityHashSet = renamed.iter().filter_map(|(_, owner)| owner).collect();
    if owners.is_empty() {
        return;
    }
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
                    .get(view.item())
                    .is_ok_and(|item| matches(&item.data, &query))
            };
            let display = if found { Display::Flex } else { Display::None };
            if node.display != display {
                node.display = display;
            }
            // A header is never active, so arrows and Enter cannot reach it.
            if found && !is_header {
                shown.push(Active {
                    item: view.item(),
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
                item: view.item(),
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
    pages: Pages,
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
        KeyCode::ArrowDown | KeyCode::ArrowUp | KeyCode::PageDown | KeyCode::PageUp => {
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
                (KeyCode::PageDown | KeyCode::PageUp, Some(at)) => {
                    let views: Vec<Entity> = shown.iter().map(|shown| shown.view).collect();
                    let forward = key_code == KeyCode::PageDown;
                    pages.from(refs.list, ListLayout::Vertical, &views, at, forward)
                }
                (KeyCode::PageDown | KeyCode::PageUp | KeyCode::ArrowDown, None) => 0,
                (KeyCode::ArrowDown, Some(at)) => (at + 1) % shown.len(),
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
            selections.pick(refs.list, Some(active.item), |selection| {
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
        let max = max_scroll(list_computed).y;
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
            let room = reveal_room();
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
    mut nodes: ParamSet<(
        Query<&FilterPart, Changed<AccessibilityNode>>,
        Query<&mut AccessibilityNode>,
    )>,
    updated_combos: Query<
        Entity,
        Or<(
            Changed<FilterComboRefs>,
            Changed<ComboState>,
            Changed<FilterState>,
            Changed<FilterCombo>,
        )>,
    >,
    mut changes: ValueChanges<Item<String>>,
    edited: ChangedItems<String>,
    mut names: ComboNames,
    combos: Query<(
        Entity,
        &FilterComboRefs,
        &ComboState,
        &FilterState,
        &FilterCombo,
    )>,
    selections: SelectionParam,
    items: Query<&Item<String>>,
) {
    let mut affected = changes.affected(
        combos.iter().map(|(combo, ..)| combo),
        &selections,
        edited.iter().map(|(item, _)| item),
    );
    affected.extend(nodes.p0().iter().map(|part| part.0));
    affected.extend(updated_combos.iter());
    affected.extend(names.affected());
    let mut nodes = nodes.p1();
    for combo in affected {
        let Ok((_, refs, &state, filter, config)) = combos.get(combo) else {
            continue;
        };
        let open = state == ComboState::Open;
        if let Ok(mut node) = nodes.get_mut(refs.button) {
            let value = selections
                .get(combo)
                .map_or_else(String::new, |selection| selected_text(selection, &items));
            let name = names.get(combo).or(config.name.as_deref());
            popup::sync_combo_box(&mut node, name, &value, refs.list);
        }
        if let Ok(mut node) = nodes.get_mut(refs.input) {
            sync_role(&mut node, Role::ComboBox);
            sync_value(&mut node, &filter.query);
            sync_controls(&mut node, refs.list);
            if node.is_expanded() != Some(open) {
                node.set_expanded(open);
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

fn selection_change(
    changed: Query<Entity, Changed<Selection>>,
    fresh: Query<Entity, Added<FilterComboRefs>>,
    placeholders: Query<Entity, Changed<ComboPlaceholder>>,
    renamed: ChangedItems<String>,
    mut removed: RemovedComponents<Item<String>>,
    combos: Query<(Entity, &Selection), With<FilterCombo>>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    let mut retexted: EntityHashSet = renamed.iter().map(|(item, _)| item).collect();
    retexted.extend(removed.read());
    for (combo, selection) in &combos {
        let retexted_selected = !retexted.is_empty()
            && selections
                .get(combo)
                .is_some_and(|value| value.iter().any(|item| retexted.contains(&item)));
        let selection_changed = selection.is_changed(combo, |e| changed.contains(e));
        if selection_changed
            || retexted_selected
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
    mut combos: Query<&FilterComboRefs>,
    mut popups: Query<(&mut Node, &mut BackgroundColor, &mut BorderColor), Without<FilterEmpty>>,
    mut empties: Query<(&mut TextColor, &mut TextFont), With<FilterEmpty>>,
) {
    let theme_one = |refs: &FilterComboRefs| {
        if let Ok((mut node, mut background, mut border)) = popups.get_mut(refs.popup) {
            let width = UiRect::all(theme.border_thickness);
            if node.border != width {
                node.border = width;
            }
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
    one_or_all(&mut combos, combo.0).for_each(theme_one);
}
