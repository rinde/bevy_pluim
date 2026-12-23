//! `ColorPaletteCombo`: a [`ColorPalette`] inside a combo-style popup, with an optional
//! [`ColorPaletteDefault`] entry.

use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashSet;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::UiSystems;
use bevy::ui_widgets::Activate;
use itertools::Either;

use crate::button::OwnsAccessibility;
use crate::color_palette::{ColorName, ColorPalette, PaletteDormant, item_color_name, sleep, wake};
use crate::color_push_button::ColorPushButton;
use crate::combo::ComboState;
use crate::float::Float;
use crate::focus::{AccessibilitySync, FOCUS_RING_REACH};
use crate::icon_button::ToggleState;
use crate::list::{ItemView, ListLayout};
use crate::popup::{
    self, ComboPartOf, PALETTE_MAX_HEIGHT, PopupKind, PopupParts, PopupPhase, PopupPlacement,
    ValueChanges,
};
use crate::push_button::{NoDefaultHover, PushButton};
use crate::scroll_area::ScrollArea;
use crate::select::{ChangedItems, ChangedRows, Item, Selection, SelectionParam, SelectionValue};
use crate::theme::Theme;
use crate::{MouseEvent, MouseKind};

/// Registers the systems and observers of [`ColorPaletteCombo`].
#[derive(Copy, Clone, Debug, Default)]
pub struct ColorPaletteComboPlugin;

impl Plugin for ColorPaletteComboPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                (|| None::<Entity>)
                    .pipe(theme_floats)
                    .run_if(resource_changed::<Theme>),
                on_selection_change,
                sync_edited_item_colors,
                sync_default_states,
            ),
        )
        .add_systems(Last, sleep_closed_popups)
        .add_systems(
            PostUpdate,
            (
                sync_accessibility.in_set(AccessibilitySync),
                place_opened_popups.after(UiSystems::PostLayout),
            ),
        )
        .add_observer(on_insert_combo)
        .add_observer(on_remove_combo)
        .add_observer(on_insert_state)
        .add_observer(close_on_swatch_click)
        .add_observer(on_insert_default)
        .add_observer(on_remove_default);
    }
}

#[derive(Component, Debug, Copy, Clone, Default, Reflect)]
#[reflect(Component)]
/// A button that opens a [`ColorPalette`] in a popup.
///
/// Any [`Selection`] works. The button's color square previews the first selected
/// [`Item<Color>`].
#[require(
    Node {
        flex_direction: FlexDirection::Column,
        position_type: PositionType::Relative,
        ..default()
    },
    Name::new("ColorPaletteCombo"),
)]
pub struct ColorPaletteCombo;

/// Marks the button of a [`ColorPaletteCombo`].
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[require(Hovered, OwnsAccessibility)]
pub struct ColorPaletteComboButton;

/// A labeled entry below the swatches of a [`ColorPaletteCombo`] that stands for no color.
///
/// Picking it clears the selection, so it shows only for a selection that may be empty
/// (`ZeroOrOne` or `ZeroOrMore`), and is on while the selection is empty. Insert it on the combo.
#[derive(Component, Debug, Clone, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct ColorPaletteDefault {
    /// The text of the entry, and the combo's accessible value while nothing is selected.
    pub label: String,
}

impl Default for ColorPaletteDefault {
    fn default() -> Self {
        Self {
            label: "Default".to_string(),
        }
    }
}

/// Marks the button of a [`ColorPaletteDefault`] entry.
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
pub struct ColorPaletteDefaultButton;

/// Marks the popup of a [`ColorPaletteCombo`].
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[require(Hovered)]
pub struct ColorPaletteComboFloat;

/// Builds a [`ColorPaletteCombo`]: its button and its popup, both children of the combo.
///
/// The popup is a [`Float`] named `<combo name> popup`, taken at build time.
fn on_insert_combo(
    t: On<Insert<ColorPaletteCombo>>,
    mut commands: Commands,
    list_layouts: Query<&ListLayout>,
    selections: SelectionParam,
    names: Query<&Name>,
    built: Query<(), With<ColorPaletteComboRefs>>,
    theme: Res<Theme>,
) {
    let combo = t.event().event_target();
    if built.contains(combo) {
        return;
    }
    let popup_name = popup_name(names.get(combo).ok());

    let mut button_id = Entity::PLACEHOLDER;
    let mut float_id = Entity::PLACEHOLDER;
    let palette_id = commands.spawn_empty().id();

    let list_layout = list_layouts.get(combo).ok().copied();
    let selection_ref = selections.get_ref(combo);
    commands.entity(combo).with_children(|parent| {
        button_id = parent
            .spawn((
                ColorPaletteComboButton,
                ComboPartOf(combo),
                Name::new("ColorPaletteComboButton"),
                ColorPushButton::new(Color::Srgba(Srgba::NONE)),
                NoDefaultHover,
                Pickable {
                    should_block_lower: false,
                    ..default()
                },
            ))
            .id();
        float_id = parent
            .spawn((
                Float,
                ColorPaletteComboFloat,
                popup_name,
                Node {
                    left: Val::Px(0.0),
                    top: Val::Px(40.0),
                    position_type: PositionType::Absolute,
                    max_height: Val::Px(PALETTE_MAX_HEIGHT),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BorderColor::all(theme.colors().border_highlight),
                BackgroundColor(theme.colors().background_primary),
                Visibility::Hidden,
                ScrollArea::bundle(
                    move |parent| {
                        let contents = parent.target_entity();
                        let mut palette = parent.world_mut().entity_mut(palette_id);
                        palette.insert((
                            ChildOf(contents),
                            Pickable {
                                should_block_lower: false,
                                ..default()
                            },
                            ColorPalette,
                            PaletteDormant,
                            list_layout.unwrap_or(ListLayout::VerticalGrid { columns: 6 }),
                        ));
                        if let Some(selection_ref) = selection_ref {
                            palette.insert(Selection::reference(selection_ref));
                        }
                    },
                    true,
                    false,
                ),
            ))
            .id();
    });

    let parts = PopupParts {
        kind: PopupKind::Palette,
        button: button_id,
        popup: float_id,
        focus: palette_id,
        list: palette_id,
        footer: None,
    };
    commands.entity(combo).insert((
        ComboState::Closed,
        parts,
        ColorPaletteComboRefs {
            button: button_id,
            popup: float_id,
            palette: palette_id,
        },
    ));

    commands
        .entity(palette_id)
        .insert(PaletteOwner(combo))
        .observe(popup::close_on_key(combo))
        .observe(popup::close_on_focus_lost(combo));

    commands
        .entity(button_id)
        .observe(popup::toggle_on_activate(combo));
    commands.run_system_cached_with(sync_default_entry, combo);
}

fn on_insert_default(t: On<Insert<ColorPaletteDefault>>, mut commands: Commands) {
    commands.run_system_cached_with(sync_default_entry, t.event().event_target());
}

fn on_remove_default(
    t: On<Remove<ColorPaletteDefault>>,
    combos: Query<&PopupParts, With<ColorPaletteCombo>>,
    states: Query<&ComboState>,
    focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let combo = t.event().event_target();
    let Ok(&parts) = combos.get(combo) else {
        return;
    };
    let Some(entry) = parts.footer else {
        return;
    };
    if let Some(mut focus) = focus
        && focus.get() == Some(entry)
    {
        let open = states.get(combo) == Ok(&ComboState::Open);
        let next = if open { parts.focus } else { parts.button };
        focus.set(next, FocusCause::Navigated);
    }
    commands.entity(entry).try_despawn();
    commands.entity(combo).try_insert(PopupParts {
        footer: None,
        ..parts
    });
}

/// Builds or relabels the entry of a combo that has a [`ColorPaletteDefault`].
fn sync_default_entry(
    In(combo): In<Entity>,
    combos: Query<(&ColorPaletteDefault, &PopupParts), With<ColorPaletteCombo>>,
    mut commands: Commands,
) {
    let Ok((entry_config, &parts)) = combos.get(combo) else {
        return;
    };
    let button = PushButton::from_label(entry_config.label.clone());
    if let Some(entry) = parts.footer {
        commands.entity(entry).insert(button);
        return;
    }
    let entry = commands
        .spawn((
            button,
            ColorPaletteDefaultButton,
            Name::new("ColorPaletteDefaultButton"),
            Node {
                // A row of the scroll area's own grid, so it never scrolls away.
                grid_row: GridPlacement::start(3),
                grid_column: GridPlacement::start_span(1, 2),
                margin: UiRect::all(Val::Px(FOCUS_RING_REACH)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            ToggleState(false),
            ChildOf(parts.popup),
        ))
        .observe(pick_default(combo))
        .observe(close_entry_on_key(combo))
        .observe(popup::close_on_focus_lost(combo))
        .id();
    commands.entity(combo).insert(PopupParts {
        footer: Some(entry),
        ..parts
    });
}

/// Clears the selection, closing the popup of a selection of one item at most.
fn pick_default(
    combo: Entity,
) -> impl Fn(On<Activate>, Query<&ComboState>, SelectionParam, Commands) {
    move |_, states, mut selections, mut commands| {
        let Some(multiple) = selections.get(combo).map(SelectionValue::allow_multiple) else {
            return;
        };
        selections.update_selection(combo, SelectionValue::clear);
        if !multiple && states.get(combo) == Ok(&ComboState::Open) {
            commands.entity(combo).insert(ComboState::Closed);
        }
    }
}

/// Closes the popup on Escape; Enter and Space activate the entry.
fn close_entry_on_key(
    combo: Entity,
) -> impl Fn(On<FocusedInput<KeyboardInput>>, Query<&ComboState>, Commands) {
    move |mut input, states, mut commands| {
        let key = &input.event().input;
        if key.state.is_pressed()
            && key.key_code == KeyCode::Escape
            && states.get(combo) == Ok(&ComboState::Open)
        {
            input.propagate(false);
            commands.entity(combo).insert(ComboState::Closed);
        }
    }
}

/// Shows each entry for a selection that may be empty, on while it is.
fn sync_default_states(
    changed_selections: Query<(), Changed<Selection>>,
    changed_entries: Query<(), (With<ColorPaletteDefaultButton>, Changed<ToggleState>)>,
    combos: Query<(Entity, &PopupParts), (With<ColorPaletteCombo>, With<ColorPaletteDefault>)>,
    selections: SelectionParam,
    mut entries: Query<(&mut Node, &ToggleState), With<ColorPaletteDefaultButton>>,
    mut commands: Commands,
) {
    if changed_selections.is_empty() && changed_entries.is_empty() {
        return;
    }
    for (combo, parts) in &combos {
        let Some(entry) = parts.footer else {
            continue;
        };
        let Ok((mut node, &on)) = entries.get_mut(entry) else {
            continue;
        };
        let selection = selections.get(combo);
        let offered = matches!(
            selection,
            Some(SelectionValue::ZeroOrOne(_) | SelectionValue::ZeroOrMore(_))
        );
        let display = if offered {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        let empty = ToggleState(selection.is_some_and(SelectionValue::is_empty));
        if on != empty {
            commands.entity(entry).insert(empty);
        }
    }
}

fn popup_name(combo_name: Option<&Name>) -> Name {
    Name::new(format!(
        "{} popup",
        combo_name.map_or("ColorPaletteCombo", Name::as_str)
    ))
}

fn on_remove_combo(
    t: On<Remove<ColorPaletteCombo>>,
    refs: Query<&ColorPaletteComboRefs>,
    mut commands: Commands,
) {
    let combo = t.event().event_target();
    if let Ok(refs) = refs.get(combo) {
        commands.entity(refs.palette).try_despawn();
        commands.entity(refs.popup).try_despawn();
        commands.entity(refs.button).try_despawn();
        commands
            .entity(combo)
            .try_remove::<(ColorPaletteComboRefs, ComboState, PopupParts, PopupPhase)>();
    }
}

/// The parts of a [`ColorPaletteCombo`], on the combo itself. Only the widget builds it.
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct ColorPaletteComboRefs {
    button: Entity,
    popup: Entity,
    palette: Entity,
}

impl ColorPaletteComboRefs {
    /// The [`ColorPaletteComboButton`].
    #[must_use]
    pub const fn button(&self) -> Entity {
        self.button
    }

    /// The popup, a [`ColorPaletteComboFloat`].
    #[must_use]
    pub const fn popup(&self) -> Entity {
        self.popup
    }

    /// The popup's [`ColorPalette`].
    #[must_use]
    pub const fn palette(&self) -> Entity {
        self.palette
    }
}

/// The combo a popup's [`ColorPalette`] belongs to.
#[derive(Component, Debug, Copy, Clone)]
struct PaletteOwner(Entity);

/// Whether the popup of a [`ColorPaletteCombo`] is showing.
pub type ColorPaletteComboState = ComboState;

fn on_insert_state(
    t: On<Insert<ComboState>>,
    combos: Query<(&ComboState, &ColorPaletteComboRefs)>,
    mut commands: Commands,
) {
    let combo = t.event().event_target();
    let Ok((&state, refs)) = combos.get(combo) else {
        return;
    };
    if state == ComboState::Open {
        // Hide the popup until `place_opened_popups` has placed it.
        commands.run_system_cached_with(wake, refs.palette);
        commands.entity(refs.popup).insert(Visibility::Hidden);
        commands.entity(combo).insert(PopupPhase::Placing);
    } else {
        // Sleep at the end of the frame: the `ListBox` is still handling the pick that closed it.
        commands.entity(combo).insert(PopupPhase::Sleeping);
    }
}

fn sleep_closed_popups(combos: Query<(Entity, &PopupParts, &PopupPhase)>, mut commands: Commands) {
    for (combo, parts, &phase) in &combos {
        if phase == PopupPhase::Sleeping {
            commands.run_system_cached_with(sleep, parts.focus);
            commands.entity(combo).remove::<PopupPhase>();
        }
    }
}

/// Places the popups that just opened once layout has sized them, then shows them.
fn place_opened_popups(
    combos: Query<(Entity, &PopupParts, &PopupPhase)>,
    mut placement: PopupPlacement,
    mut commands: Commands,
) {
    for (combo, &parts, &phase) in &combos {
        if phase == PopupPhase::Placing {
            placement.place(parts);
            commands.entity(combo).remove::<PopupPhase>();
            commands.entity(parts.popup).insert(Visibility::Visible);
        }
    }
}

/// The colors of the selected items that have an [`Item<Color>`], in selection order.
fn selected_colors<'a>(
    selection: &'a SelectionValue,
    items: &'a Query<&Item<Color>>,
) -> impl Iterator<Item = Color> + 'a {
    selection
        .iter()
        .filter_map(|selected| items.get(selected).ok())
        .map(|item| item.data)
}

/// Keeps the popup's palette and the button's color square in step with the combo's selection.
fn on_selection_change(
    q: Query<Entity, Changed<Selection>>,
    combos: Query<(Entity, &ColorPaletteComboRefs), With<ColorPaletteCombo>>,
    buttons: Query<&ColorPushButton>,
    selections: SelectionParam,
    items: Query<&Item<Color>>,
    mut commands: Commands,
) {
    let changed: EntityHashSet = q.iter().collect();
    if changed.is_empty() {
        return;
    }
    for (color_palette_combo_ref, refs) in combos {
        if !selections.is_changed(color_palette_combo_ref, |e| changed.contains(&e)) {
            continue;
        }
        let Some((selection_ref, selection)) = selections.get_with_ref(color_palette_combo_ref)
        else {
            continue;
        };

        if selections
            .get_ref(refs.palette)
            .is_none_or(|existing_ref| existing_ref != selection_ref)
        {
            commands
                .entity(refs.palette)
                .insert(Selection::reference(selection_ref));
        }

        show_color(refs.button, selection, &items, &buttons, &mut commands);
    }
}

/// Shows the edited color of a selected [`Item<Color>`] in the button's square.
fn sync_edited_item_colors(
    changed: ChangedItems<Color>,
    combos: Query<(Entity, &ColorPaletteComboRefs), With<ColorPaletteCombo>>,
    buttons: Query<&ColorPushButton>,
    selections: SelectionParam,
    items: Query<&Item<Color>>,
    mut commands: Commands,
) {
    if changed.iter().next().is_none() {
        return;
    }
    for (combo, refs) in &combos {
        let Some(selection) = selections.get(combo) else {
            continue;
        };
        show_color(refs.button, selection, &items, &buttons, &mut commands);
    }
}

/// Gives the button the first selected color, transparent for none.
fn show_color(
    button: Entity,
    selection: &SelectionValue,
    items: &Query<&Item<Color>>,
    buttons: &Query<&ColorPushButton>,
    commands: &mut Commands,
) {
    let shown = ColorPushButton::new(
        selected_colors(selection, items)
            .next()
            .unwrap_or(Color::Srgba(Srgba::NONE)),
    );
    if buttons.get(button).is_ok_and(|current| *current != shown) {
        commands.entity(button).insert(shown);
    }
}

/// Keeps the button of each combo a combo box. Run after Bevy's button sync.
fn sync_accessibility(
    mut nodes: ParamSet<(
        Query<&ComboPartOf, Changed<AccessibilityNode>>,
        Query<&mut AccessibilityNode>,
    )>,
    updated_combos: Query<
        Entity,
        Or<(Changed<ColorPaletteComboRefs>, Changed<ColorPaletteDefault>)>,
    >,
    mut removed_defaults: RemovedComponents<ColorPaletteDefault>,
    mut changes: ValueChanges<Item<Color>>,
    mut name_changes: ValueChanges<ColorName>,
    edited: ChangedItems<Color>,
    renamed: ChangedRows<ColorName>,
    combos: Query<
        (Entity, &ColorPaletteComboRefs, Option<&ColorPaletteDefault>),
        With<ColorPaletteCombo>,
    >,
    selections: SelectionParam,
    items: Query<(&Item<Color>, Option<&ColorName>)>,
) {
    let mut affected = changes.affected(
        combos.iter().map(|(combo, ..)| combo),
        &selections,
        edited.iter().map(|(item, _)| item),
    );
    affected.extend(name_changes.affected(
        combos.iter().map(|(combo, ..)| combo),
        &selections,
        renamed.iter(),
    ));
    affected.extend(nodes.p0().iter().map(|part| part.0));
    affected.extend(updated_combos.iter());
    affected.extend(removed_defaults.read());
    let mut nodes = nodes.p1();
    for combo in affected {
        let Ok((_, refs, default)) = combos.get(combo) else {
            continue;
        };
        let Ok(mut node) = nodes.get_mut(refs.button) else {
            continue;
        };
        let value = selections.get(combo).map_or_else(String::new, |selection| {
            let empty_label = default.filter(|_| {
                matches!(
                    selection,
                    SelectionValue::ZeroOrOne(_) | SelectionValue::ZeroOrMore(_)
                ) && selection.is_empty()
            });
            empty_label.map_or_else(
                || {
                    selection
                        .iter()
                        .filter_map(|selected| items.get(selected).ok())
                        .map(|(item, own)| item_color_name(item.data, own))
                        .collect::<Vec<_>>()
                        .join(", ")
                },
                |default| default.label.clone(),
            )
        });
        popup::sync_combo_box(&mut node, &value, refs.palette);
    }
}

/// Closes the popup of a combo with a selection of one item at most when a swatch is clicked.
///
/// Act on `Click`, not `Released`: a release also ends a press that began elsewhere, such as a
/// scroll thumb drag.
fn close_on_swatch_click(
    t: On<MouseEvent>,
    palettes: Query<&PaletteOwner, With<ColorPalette>>,
    swatches: Query<&ItemView>,
    states: Query<&ComboState, With<ColorPaletteCombo>>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    let MouseKind::Click(button) = t.event().kind else {
        return;
    };
    if button != PointerButton::Primary {
        return;
    }
    let Ok(list_ref) = swatches.get(t.event().event_target()).map(ItemView::list) else {
        return;
    };
    let Ok(&PaletteOwner(combo)) = palettes.get(list_ref) else {
        return;
    };
    let Some(selection) = selections.get(combo) else {
        return;
    };
    if selection.allow_multiple() || states.get(combo) != Ok(&ComboState::Open) {
        return;
    }
    commands.entity(combo).insert(ComboState::Closed);
}

fn theme_floats(
    float_id: In<Option<Entity>>,
    theme: Res<Theme>,
    mut floats: Query<(&mut BorderColor, &mut BackgroundColor), With<ColorPaletteComboFloat>>,
) {
    let it = if let Some(float_id) = float_id.as_ref() {
        Either::Left(floats.get_mut(*float_id).into_iter())
    } else {
        Either::Right(floats.iter_mut())
    };

    for (mut border_color, mut background_color) in it {
        *border_color = BorderColor::all(theme.colors().border_highlight);
        background_color.0 = theme.colors().background_primary;
    }
}
