//! `WidgetsSetup`: the screens scenario files start from (`setup: App(Buttons)`).
//! A test fixture of its own; it does not follow the examples.

#![expect(
    unreachable_pub,
    reason = "`pub` is the only visibility clippy accepts in a private test module"
)]

use std::path::Path;

use bevy::color::palettes::tailwind::{
    AMBER_600, BLUE_600, CYAN_600, EMERALD_600, FUCHSIA_600, GREEN_600, INDIGO_600, LIME_600,
    ORANGE_600, PINK_600, PURPLE_600, RED_500, ROSE_600, SKY_600, YELLOW_600,
};
use bevy::ecs::spawn::{SpawnIter, SpawnWith};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use bevy::ui::{Checked, InteractionDisabled};
use bevy::ui_widgets::{Activate, ValueChange};
use bevy_pluim::UiRoot;
use bevy_pluim::badge::{Badge, BadgeTone};
use bevy_pluim::breadcrumbs::BreadCrumbs;
use bevy_pluim::callout::{Callout, CalloutAt, CalloutSpan, CalloutTone};
use bevy_pluim::card::Card;
use bevy_pluim::checkbox::Checkbox;
use bevy_pluim::collapsible_card::{CollapsibleCard, CollapsibleCardRefs, FoldEdge};
use bevy_pluim::color_palette::{ColorName, ColorPalette};
use bevy_pluim::color_palette_combo::{ColorPaletteCombo, ColorPaletteDefault};
use bevy_pluim::color_push_button::ColorPushButton;
use bevy_pluim::combo::{Combo, ComboRefs};
use bevy_pluim::confirm_dialog::{ConfirmAnswered, ConfirmDialog, ConfirmDialogRefs};
use bevy_pluim::context_menu::{ContextMenu, ContextTarget};
use bevy_pluim::ellipsis_label::EllipsisLabel;
use bevy_pluim::filter_chips::{Chip, FilterChips};
use bevy_pluim::filter_combo::FilterCombo;
use bevy_pluim::gallery::{Gallery, GalleryCard};
use bevy_pluim::icon::IconColor;
use bevy_pluim::icon_button::{IconButton, IconButtonSize, ToggleState, Tone};
use bevy_pluim::label::Label;
use bevy_pluim::light_dark_toggle::LightDarkToggle;
use bevy_pluim::line_badge::{LineBadge, LineBadgeSize};
use bevy_pluim::link::Link;
use bevy_pluim::list::{
    CornerStyle, ItemHeader, ItemNote, ItemViewCreator, ItemViewSpawner, List, ListLayout,
};
use bevy_pluim::menu::{Menu, MenuActivated, MenuEntry};
use bevy_pluim::modal::{Modal, ModalClosed, ModalRefs, ModalState};
use bevy_pluim::numeric_stepper::{NumericStepper, Value, ValueError, ValueRef};
use bevy_pluim::panel::{Panel, PanelClosed, PanelRefs};
use bevy_pluim::popover::{Popover, PopoverClosed, PopoverState};
use bevy_pluim::progress_bar::{Progress, ProgressBar};
use bevy_pluim::push_button::{ButtonSize, NoDefaultHover, PushButton};
use bevy_pluim::reveal::{RevealControl, RevealGroup};
use bevy_pluim::scroll_area::{ClearOfCorners, ScrollArea, ScrollContents};
use bevy_pluim::segmented_control::{ItemIcon, SegmentLabels, SegmentedControl};
use bevy_pluim::select::{
    Item, ItemOf, ItemParam, ItemValues, Selection, SelectionParam, SelectionValue,
};
use bevy_pluim::setting_row::{SettingRow, SettingRowRefs, SettingRows};
use bevy_pluim::slider::Slider;
use bevy_pluim::spinner::Spinner;
use bevy_pluim::stack::{Stack, StackChildSpawner, StackItem};
use bevy_pluim::switch::Switch;
use bevy_pluim::tab_bar::TabBar;
use bevy_pluim::tailwind::COLORS;
use bevy_pluim::text_field::{TextField, TextFieldChange, TextFieldCommit};
use bevy_pluim::theme::Theme;
use bevy_pluim::theme_editor::ThemeEditor;
use bevy_pluim::toast::{Toast, ToastAction};
use bevy_pluim::toolbar::{Tool, Toolbar, ToolbarLabels, ToolbarStyle};
use bevy_pluim::tooltip::Tooltip;
use bevy_pluim::virtual_list::{RowHeight, VirtualList, VirtualListHeaders};
use bevy_stagecraft::{AppSetup, ReflectAppSetup};

use crate::common::spawn_camera_and_root;

/// The screens a scenario can start from, one per widget; their contents are in `docs/scenario-files.md`.
#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq)]
#[reflect(AppSetup)]
pub enum WidgetsSetup {
    Buttons,
    Combos,
    Lists,
    ScrollAreas,
    BreadCrumbs,
    Tabs,
    ColorPalette,
    NumericStepper,
    Slider,
    Checkboxes,
    Switches,
    SegmentedControls,
    LightDarkToggle,
    FilterChips,
    Panel,
    ControlPanel,
    CollapsibleCard,
    SettingRows,
    Badge,
    LineBadges,
    EllipsisLabels,
    Spinners,
    IconButtons,
    Gallery,
    Toolbar,
    Tooltip,
    Toast,
    ProgressBar,
    Callout,
    TextFields,
    ButtonNames,
    Themed,
    VirtualList,
    SeparatedVirtualList,
    GroupedVirtualList,
    ComboRows,
    FilterComboRows,
    ComboInGroup,
    ComboControls,
    FilterCombos,
    ThemeEditor,
    Reveal,
    Modal,
    Popover,
    Menu,
    ContextMenu,
    NamedSwatches,
    ConfirmDialog,
}

impl AppSetup for WidgetsSetup {
    fn build(&self, world: &mut World) -> Result<(), String> {
        world.insert_resource(CurrentScreen(*self));
        match self {
            Self::Buttons => buttons(world),
            Self::Combos => combos(world),
            Self::Lists => lists(world),
            Self::ScrollAreas => scroll_areas(world),
            Self::BreadCrumbs => bread_crumbs(world),
            Self::Tabs => tabs(world),
            Self::ColorPalette => color_palette(world),
            Self::NamedSwatches => named_swatches(world),
            Self::NumericStepper => numeric_stepper(world),
            Self::Slider => slider(world),
            Self::Checkboxes => checkboxes(world),
            Self::Switches => switches(world),
            Self::SegmentedControls => segmented_controls(world),
            Self::LightDarkToggle => light_dark_toggle(world),
            Self::FilterChips => filter_chips(world),
            Self::Panel => panel(world),
            Self::Modal => modal(world),
            Self::ConfirmDialog => confirm_dialog(world),
            Self::Popover => popover(world),
            Self::Menu => menu(world),
            Self::ContextMenu => context_menu(world),
            Self::ControlPanel => control_panel(world),
            Self::CollapsibleCard => collapsible_card(world),
            Self::SettingRows => setting_rows(world),
            Self::Badge => badge(world),
            Self::LineBadges => line_badges(world),
            Self::EllipsisLabels => ellipsis_labels(world),
            Self::Spinners => spinners(world),
            Self::IconButtons => icon_buttons(world),
            Self::Gallery => gallery(world),
            Self::Toolbar => toolbar(world),
            Self::Tooltip => tooltip(world),
            Self::Toast => toast(world),
            Self::ProgressBar => progress_bar(world),
            Self::Callout => callout(world),
            Self::TextFields => text_fields(world),
            Self::ButtonNames => button_names(world),
            Self::Themed => themed(world),
            Self::VirtualList => virtual_list(world, false),
            Self::SeparatedVirtualList => virtual_list(world, true),
            Self::GroupedVirtualList => grouped_virtual_list(world),
            Self::ComboRows => combo_rows(world, false),
            Self::FilterComboRows => combo_rows(world, true),
            Self::ComboInGroup => combo_in_group(world),
            Self::ComboControls => combo_controls(world),
            Self::FilterCombos => filter_combos(world),
            Self::ThemeEditor => theme_editor(world),
            Self::Reveal => reveal(world),
        }
        Ok(())
    }

    fn capture(world: &mut World, _dir: &Path, _stem: &str) -> Result<Option<Self>, String> {
        Ok(world.get_resource::<CurrentScreen>().map(|screen| screen.0))
    }
}

#[derive(Resource, Debug, Clone, Copy)]
pub struct CurrentScreen(pub WidgetsSetup);

#[derive(Resource, Default, Reflect)]
#[reflect(Resource)]
pub struct Clicks(pub u32);

#[derive(Resource, Default, Reflect)]
#[reflect(Resource)]
pub struct TouchTaps {
    pub link: u32,
    pub color: u32,
    pub compact: u32,
    pub no_hover: u32,
    pub tooltip: u32,
}

#[derive(Resource, Default, Reflect)]
#[reflect(Resource)]
pub struct SliderChanges {
    pub last: f32,
    pub finals: u32,
}

#[derive(Resource, Default, Reflect)]
#[reflect(Resource)]
pub struct ZeroRangeChanges {
    pub count: u32,
    pub off_bound: u32,
}

#[expect(clippy::unwrap_used, reason = "the screens' constant ranges are valid")]
fn valid(value: Result<Value, ValueError>) -> Value {
    value.unwrap()
}

fn row_root(world: &mut World) -> Entity {
    let root = spawn_camera_and_root(world);
    if let Some(mut node) = world.entity_mut(root).get_mut::<Node>() {
        node.flex_direction = FlexDirection::Row;
        node.flex_wrap = FlexWrap::Wrap;
        node.column_gap = px(20);
    }
    root
}

fn spawn_theme_button(parent: &mut ChildSpawner) {
    parent
        .spawn(PushButton::from_label("Change theme"))
        .observe(|_: On<Activate>, mut theme: ResMut<Theme>| theme.light_dark_toggle());
}

fn countries() -> [Item<String>; 5] {
    ["Netherlands", "Canada", "Indonesia", "Portugal", "Belgium"].map(Item::new)
}

/// A palette and a combo over colors of which two have names of their own.
fn named_swatches(world: &mut World) {
    let root = row_root(world);
    let selection = world
        .spawn(Selection::Value(SelectionValue::ZeroOrOne(None)))
        .with_related_entities::<ItemOf>(|items| {
            items.spawn((
                Item {
                    data: Color::srgb_u8(0xff, 0xc7, 0x00),
                },
                ColorName("Bright Light Orange".into()),
            ));
            items.spawn(Item {
                data: Color::srgb_u8(0x00, 0x57, 0xa6),
            });
            items.spawn((Item { data: Color::BLACK }, ColorName("Black".into())));
        })
        .id();
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            ColorPalette,
            Selection::reference(selection),
            Name::new("named palette"),
        ));
        root.spawn((
            ColorPaletteCombo,
            Selection::reference(selection),
            Name::new("named palette combo"),
        ));
        spawn_theme_button(root);
    });
}

fn color_items() -> Vec<Item<Color>> {
    COLORS.iter().map(|c| Item { data: c.color }).collect()
}

const fn see_through() -> Pickable {
    Pickable {
        should_block_lower: false,
        is_hoverable: true,
    }
}

fn buttons(world: &mut World) {
    world.init_resource::<Clicks>();
    world.init_resource::<TouchTaps>();
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn(PushButton::from_label("Add"))
            .observe(|_: On<Activate>, mut clicks: ResMut<Clicks>| clicks.0 += 1);
        root.spawn(PushButton::from_label("Other"));
        root.spawn((PushButton::from_label("Disabled"), InteractionDisabled));
        spawn_theme_button(root);
        // Spawned last so the tab order of the others stays.
        root.spawn((PushButton::from_label("Toggle"), ToggleState(false)));
        root.spawn((
            PushButton::from_label("Compact"),
            ButtonSize::Compact,
            Name::new("compact button"),
        ))
        .observe(|_: On<Activate>, mut taps: ResMut<TouchTaps>| taps.compact += 1);
        root.spawn((
            PushButton::from_label("No hover"),
            NoDefaultHover,
            Name::new("no hover button"),
        ))
        .observe(|_: On<Activate>, mut taps: ResMut<TouchTaps>| taps.no_hover += 1);
    });
}

fn combos(world: &mut World) {
    let root = spawn_camera_and_root(world);
    let selection_ref = world
        .spawn(
            Selection::builder()
                .zero_or_one()
                .build_with_items(countries()),
        )
        .id();
    world.entity_mut(root).with_children(|root| {
        root.spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::FlexStart,
            column_gap: px(20),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Combo,
                Name::new("first combo"),
                Selection::reference(selection_ref),
            ));
            row.spawn((
                Combo,
                Name::new("own combo"),
                Selection::builder()
                    .zero_or_one()
                    .build_with_items_ref(selection_ref),
            ));
            row.spawn((
                Combo,
                Name::new("third combo"),
                Selection::reference(selection_ref),
            ));
            spawn_theme_button(row);
        });
        // Below the combos: a button takes the pointer from what lies under it, so an open list must float over it.
        root.spawn(PushButton::from_label("Underneath"));
        root.spawn((
            List,
            Name::new("country list"),
            Selection::reference(selection_ref),
        ));
        // Out of the flow and last so nothing moves and the tab order stays; the area must not clip the list.
        root.spawn((
            Name::new("combo scroll area"),
            Node {
                position_type: PositionType::Absolute,
                top: px(300),
                left: px(1000),
                width: px(220),
                height: px(SMALL_SCROLL_AREA_HEIGHT),
                ..default()
            },
            ScrollArea::bundle(
                |contents| {
                    contents.spawn((
                        Combo,
                        Name::new("scrolled combo"),
                        Selection::builder()
                            .zero_or_one()
                            .build_with_items(countries()),
                    ));
                    contents.spawn(Node {
                        width: px(1),
                        height: px(400),
                        flex_shrink: 0.0,
                        ..default()
                    });
                },
                true,
                false,
            ),
        ));
        root.spawn((
            Combo,
            Name::new("right edge combo"),
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                top: px(100),
                left: px(1200),
                width: px(100),
                ..default()
            },
            Selection::builder()
                .zero_or_one()
                .build_with_items(countries()),
        ));
        root.spawn((
            Combo,
            Name::new("noted combo"),
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                width: px(260),
                top: px(200),
                left: px(700),
                ..default()
            },
            Selection::builder().zero_or_one().build_with_items([
                (Item::new("Amsterdam"), ItemNote::new("")),
                (Item::new("Delft"), ItemNote::warning("< unreachable >")),
                (Item::new("Utrecht"), ItemNote::new("4 km")),
            ]),
        ));
        root.spawn((
            Combo,
            Name::new("long combo"),
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                width: px(200),
                top: px(300),
                left: px(200),
                ..default()
            },
            Selection::builder()
                .zero_or_one()
                .build_with_items((1..=80).map(|n| Item::new(format!("Option {n}")))),
        ));
        root.spawn((
            Combo,
            Name::new("bottom edge combo"),
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                width: px(200),
                top: px(660),
                left: px(500),
                ..default()
            },
            Selection::builder()
                .zero_or_one()
                .build_with_items(countries()),
        ));
        root.spawn((
            Combo,
            Name::new("many combo"),
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                width: px(200),
                top: px(400),
                left: px(500),
                ..default()
            },
            Selection::builder()
                .zero_or_more()
                .build_with_items(countries()),
        ));
        root.spawn((
            Combo,
            Name::new("upward combo"),
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                width: px(200),
                top: px(600),
                left: px(800),
                ..default()
            },
            Selection::builder()
                .zero_or_one()
                .build_with_items((1..=80).map(|n| Item::new(format!("Option {n}")))),
        ));
        root.spawn((
            Combo,
            Name::new("header combo"),
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                width: px(200),
                top: px(200),
                left: px(420),
                ..default()
            },
            Selection::builder().zero_or_one().build_with_items([
                (Item::new("Switches"), ItemHeader(true)),
                (Item::new("Ordinary"), ItemHeader(false)),
                (Item::new("Symmetrical"), ItemHeader(false)),
            ]),
        ));
    });
}

const SMALL_SCROLL_AREA_HEIGHT: f32 = 100.0;

const MORE_COUNTRIES: [&str; 3] = ["Suriname", "Chile", "Kenya"];

const SCROLLING_LIST_ROWS: usize = 12;

fn lists(world: &mut World) {
    let root = row_root(world);
    let selection_ref = world
        .spawn(
            Selection::builder()
                .one_or_more()
                .build_with_items(countries()),
        )
        .id();
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("one-or-more list"),
            List,
            Selection::reference(selection_ref),
        ));
        root.spawn((
            Name::new("one list"),
            List,
            ListLayout::Horizontal,
            Selection::builder()
                .one()
                .build_with_items(["NL", "CA", "ID", "PT", "BE"].map(Item::new)),
        ));
        root.spawn((
            Name::new("one-or-more grid list"),
            List,
            ListLayout::VerticalGrid { columns: 3 },
            Selection::reference(selection_ref),
        ));
        root.spawn((
            Name::new("zero-or-one list"),
            List,
            CornerStyle::Tabs,
            Selection::builder()
                .zero_or_one()
                .build_with_items_ref(selection_ref),
        ));
        root.spawn((
            Name::new("zero-or-more list"),
            List,
            ListLayout::Horizontal,
            CornerStyle::Tabs,
            Selection::builder()
                .zero_or_more()
                .build_with_items_ref(selection_ref),
        ));
        root.spawn((
            Name::new("zero-or-more grid list"),
            List,
            ListLayout::VerticalGrid { columns: 3 },
            CornerStyle::Tabs,
            Selection::builder()
                .zero_or_more()
                .build_with_items(countries()),
        ));
        root.spawn((
            Name::new("separated list"),
            List,
            CornerStyle::Separated,
            Selection::builder()
                .one()
                .build_with_items(["NL", "CA", "ID", "PT", "BE"].map(Item::new)),
        ));
        root.spawn((
            Name::new("list scroll area"),
            Node {
                width: px(200),
                height: px(100),
                ..default()
            },
            ScrollArea::bundle(
                |parent: &mut ChildSpawner| {
                    parent.spawn((
                        Name::new("scrolling list"),
                        List,
                        Selection::builder().one().build_with_items(
                            (1..=SCROLLING_LIST_ROWS).map(|row| Item::new(format!("Row {row}"))),
                        ),
                    ));
                },
                true,
                false,
            ),
        ));
        root.spawn(PushButton::from_label("Add country")).observe(
            move |_: On<Activate>, mut commands: Commands, mut added: Local<usize>| {
                let Some(country) = MORE_COUNTRIES.get(*added % MORE_COUNTRIES.len()) else {
                    return;
                };
                *added += 1;
                commands.spawn((Item::new(*country), ItemOf(selection_ref)));
            },
        );
        spawn_theme_button(root);
    });
}

const SQUARE_COLORS: [Srgba; 14] = [
    YELLOW_600,
    SKY_600,
    ROSE_600,
    PURPLE_600,
    PINK_600,
    ORANGE_600,
    LIME_600,
    INDIGO_600,
    FUCHSIA_600,
    EMERALD_600,
    CYAN_600,
    BLUE_600,
    GREEN_600,
    AMBER_600,
];

fn squares(num: usize, grid_auto_flow: GridAutoFlow) -> impl FnOnce(&mut ChildSpawner) {
    move |parent| {
        parent
            .spawn((
                see_through(),
                Node {
                    display: Display::Grid,
                    grid_template_columns: vec![RepeatedGridTrack::auto(7)],
                    grid_template_rows: vec![RepeatedGridTrack::auto(7)],
                    grid_auto_flow,
                    justify_content: JustifyContent::SpaceBetween,
                    align_content: AlignContent::FlexStart,
                    row_gap: px(2),
                    column_gap: px(2),
                    ..default()
                },
            ))
            .with_children(|parent| {
                for i in 0..num {
                    parent.spawn((
                        Node {
                            width: px(50),
                            height: px(50),
                            ..default()
                        },
                        see_through(),
                        BackgroundColor(
                            SQUARE_COLORS
                                .get(i % SQUARE_COLORS.len())
                                .map_or(Color::NONE, |c| Color::Srgba(*c)),
                        ),
                    ));
                }
            });
    }
}

const SCROLL_AREA_SIZE: f32 = 200.0;

/// Makes a small scroll area's contents taller than the area.
fn scroll_filler() -> Node {
    Node {
        width: px(10),
        height: px(200),
        flex_shrink: 0.0,
        ..default()
    }
}

fn sized_scroll_area(name: &'static str, area: impl Bundle) -> impl Bundle {
    (
        Name::new(name),
        Node {
            width: px(SCROLL_AREA_SIZE),
            height: px(SCROLL_AREA_SIZE),
            ..default()
        },
        area,
    )
}

fn scroll_areas(world: &mut World) {
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn(sized_scroll_area(
            "two-way scroll area",
            ScrollArea::bundle(squares(300, GridAutoFlow::Row), true, true),
        ));
        root.spawn(sized_scroll_area(
            "vertical scroll area",
            ScrollArea::bundle(squares(50, GridAutoFlow::Row), true, false),
        ));
        root.spawn(sized_scroll_area(
            "horizontal scroll area",
            ScrollArea::bundle(squares(200, GridAutoFlow::Column), false, true),
        ));
        root.spawn(sized_scroll_area(
            "fitting scroll area",
            ScrollArea::bundle(squares(3, GridAutoFlow::Row), true, true),
        ));
        spawn_theme_button(root);
        // Out of the flow and last so nothing else moves and the tab order stays.
        root.spawn((
            Name::new("outer scroll area"),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(300),
                width: px(SCROLL_AREA_SIZE + 30.0),
                height: px(SCROLL_AREA_SIZE),
                ..default()
            },
            ScrollArea::bundle(
                |parent: &mut ChildSpawner| {
                    parent
                        .spawn((
                            see_through(),
                            Node {
                                width: px(SCROLL_AREA_SIZE),
                                height: px(SCROLL_AREA_SIZE + 400.0),
                                flex_shrink: 0.0,
                                ..default()
                            },
                        ))
                        .with_children(|column| {
                            column.spawn(sized_scroll_area(
                                "nested horizontal scroll area",
                                ScrollArea::bundle(squares(200, GridAutoFlow::Column), false, true),
                            ));
                        });
                },
                true,
                false,
            ),
        ));
        for (name, left, clear) in [
            ("card scroll area", 400, true),
            ("card scroll area without opt-in", 650, false),
        ] {
            root.spawn((
                Name::new(name),
                Card,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(left),
                    top: px(300),
                    width: px(SCROLL_AREA_SIZE),
                    height: px(SCROLL_AREA_SIZE),
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
            ))
            .with_children(|card| {
                let mut area = card.spawn((
                    Node {
                        flex_grow: 1.0,
                        min_height: px(0),
                        ..default()
                    },
                    ScrollArea::bundle(squares(50, GridAutoFlow::Row), true, false),
                ));
                if clear {
                    area.insert(ClearOfCorners);
                }
            });
        }
    });
}

#[derive(Component, Copy, Clone, Debug)]
struct BreadCrumbsSelection;

#[derive(Component, Copy, Clone, Debug, Eq, PartialEq)]
enum BreadCrumbsAction {
    Home,
    PanelA,
    PanelAvariant,
    PanelB,
    PanelBsub,
}

fn push_to_selection(
    target: BreadCrumbsAction,
    selections: &mut SelectionParam<With<BreadCrumbsSelection>>,
    items: &ItemParam<String, &BreadCrumbsAction>,
) {
    let Some(item_ref) = items.find_item_ref(|_, action| **action == target) else {
        return;
    };
    selections.update_selection_single(|selection| selection.push(item_ref));
}

fn pop_on_activate(_: On<Activate>, mut selections: SelectionParam<With<BreadCrumbsSelection>>) {
    selections.update_selection_single(SelectionValue::pop);
}

fn spawn_go_to(parent: &mut ChildSpawner, label: &'static str, target: BreadCrumbsAction) {
    parent.spawn(PushButton::from_label(label)).observe(
        move |_: On<Activate>,
              mut selections: SelectionParam<With<BreadCrumbsSelection>>,
              items: ItemParam<String, &BreadCrumbsAction>| {
            push_to_selection(target, &mut selections, &items);
        },
    );
}

fn spawn_go_back(parent: &mut ChildSpawner, label: &'static str) {
    parent
        .spawn(PushButton::from_label(label))
        .observe(pop_on_activate);
}

fn create_home(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn(
        &mut commands,
        (
            Node::DEFAULT,
            Children::spawn(SpawnWith(|parent: &mut ChildSpawner| {
                parent.spawn(Label::header("Home"));
                spawn_go_to(parent, "Go to Panel A", BreadCrumbsAction::PanelA);
                spawn_go_to(
                    parent,
                    "Go to Panel A variant",
                    BreadCrumbsAction::PanelAvariant,
                );
                spawn_go_to(parent, "Go to Panel B", BreadCrumbsAction::PanelB);
            })),
        ),
    );
}

fn create_a(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn(
        &mut commands,
        (
            Node::DEFAULT,
            Children::spawn(SpawnWith(|parent: &mut ChildSpawner| {
                parent.spawn(Label::header("Panel A"));
                spawn_go_back(parent, "Go back to home");
                parent
                    .spawn(PushButton::from_label("Go to panel A variant"))
                    .observe(
                        |_: On<Activate>,
                         mut selections: SelectionParam<With<BreadCrumbsSelection>>,
                         items: ItemParam<String, &BreadCrumbsAction>| {
                            let Some(variant) = items.find_item_ref(|_, action| {
                                **action == BreadCrumbsAction::PanelAvariant
                            }) else {
                                return;
                            };
                            selections.update_selection_single(|x| x.pop()?.push(variant));
                        },
                    );
            })),
        ),
    );
}

fn create_b(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn(
        &mut commands,
        (
            Node::DEFAULT,
            Children::spawn(SpawnWith(|parent: &mut ChildSpawner| {
                parent.spawn(Label::header("Panel B"));
                spawn_go_back(parent, "Go back to home");
                spawn_go_to(parent, "Go to panel B sub", BreadCrumbsAction::PanelBsub);
            })),
        ),
    );
}

fn create_b_sub(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn(
        &mut commands,
        (
            Node::DEFAULT,
            Children::spawn(SpawnWith(|parent: &mut ChildSpawner| {
                parent.spawn(Label::header("Panel B sub"));
                spawn_go_back(parent, "Go back to panel B");
            })),
        ),
    );
}

fn bread_crumbs(world: &mut World) {
    let items = [
        (
            BreadCrumbsAction::Home,
            Item::new("Home"),
            StackItem::new(world.register_system(create_home)),
        ),
        (
            BreadCrumbsAction::PanelA,
            Item::new("Panel A"),
            StackItem::new_with_reference(0, world.register_system(create_a)),
        ),
        (
            BreadCrumbsAction::PanelAvariant,
            Item::new("Panel A variant"),
            StackItem::new_reference(0),
        ),
        (
            BreadCrumbsAction::PanelB,
            Item::new("Panel B"),
            StackItem::new(world.register_system(create_b)),
        ),
        (
            BreadCrumbsAction::PanelBsub,
            Item::new("Panel B sub"),
            StackItem::new(world.register_system(create_b_sub)),
        ),
    ];
    let selection_ref = world
        .spawn((
            BreadCrumbsSelection,
            Selection::builder().one_or_more().build_with_items(items),
        ))
        .id();
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            Children::spawn(SpawnWith(move |parent: &mut ChildSpawner| {
                parent.spawn((BreadCrumbs, Selection::reference(selection_ref)));
                spawn_theme_button(parent);
            })),
        ));
        root.spawn((
            Node {
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                ..default()
            },
            children![Stack { selection_ref }],
        ));
    });
}

fn create_tab_a(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn(
        &mut commands,
        Children::spawn(SpawnWith(|parent: &mut ChildSpawner| {
            parent.spawn(Label::regular("Panel A"));
            let colors = parent
                .spawn(ItemValues::spawn(SpawnIter(color_items().into_iter())))
                .id();
            let selection_ref = parent
                .spawn(
                    Selection::builder()
                        .zero_or_one()
                        .build_with_items_ref(colors),
                )
                .id();
            parent.spawn((
                ColorPaletteCombo,
                ListLayout::VerticalGrid { columns: 11 },
                Selection::reference(selection_ref),
            ));
            parent.spawn((
                ColorPaletteCombo,
                ListLayout::VerticalGrid { columns: 11 },
                Selection::builder()
                    .zero_or_one()
                    .build_with_items_ref(colors),
            ));
            parent.spawn((
                Card,
                Node {
                    height: px(200),
                    margin: UiRect::all(px(5)),
                    padding: UiRect::all(px(10)),
                    align_items: AlignItems::FlexStart,
                    row_gap: px(10),
                    column_gap: px(10),
                    ..default()
                },
                children![
                    (
                        Combo,
                        Selection::builder()
                            .zero_or_one()
                            .build_with_items(countries()),
                    ),
                    PushButton::from_label("Button on a card")
                ],
            ));
            parent.spawn(PushButton::from_label("hello"));
        })),
    );
}

fn create_tab_b(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn(
        &mut commands,
        children![
            Label::header("Panel B"),
            ScrollArea::bundle(
                |parent| {
                    parent.spawn((
                        List,
                        Selection::builder()
                            .one()
                            .build_with_items((1..100).map(|i| Item::new(i.to_string()))),
                    ));
                },
                true,
                false,
            ),
            (
                Node {
                    align_self: AlignSelf::Start,
                    ..default()
                },
                children![(
                    List,
                    Selection::builder()
                        .zero_or_one()
                        .build_with_items(countries()),
                )]
            ),
        ],
    );
}

fn create_tab_cards(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn(
        &mut commands,
        (
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            children![
                Label::header("Card demo"),
                (
                    Node {
                        column_gap: px(16),
                        row_gap: px(16),
                        flex_wrap: FlexWrap::Wrap,
                        margin: UiRect::all(px(8)),
                        ..default()
                    },
                    Children::spawn(SpawnIter((0..12).map(|i| {
                        (
                            Node {
                                width: px(100),
                                height: px(100),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                ..default()
                            },
                            Card,
                            children![Label::regular(format!("{i}"))],
                        )
                    })))
                ),
            ],
        ),
    );
}

fn tabs(world: &mut World) {
    let items = [
        (
            Item::new("Panel A"),
            StackItem::new(world.register_system(create_tab_a)),
        ),
        (
            Item::new("Panel B"),
            StackItem::new(world.register_system(create_tab_b)),
        ),
        (
            Item::new("Card demo"),
            StackItem::new(world.register_system(create_tab_cards)),
        ),
    ];
    let border = world
        .get_resource::<Theme>()
        .map_or(Color::NONE, |theme| theme.colors().border);
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).insert(Node {
        display: Display::Grid,
        grid_template_columns: vec![
            GridTrack::max_content(),
            GridTrack::auto(),
            GridTrack::max_content(),
        ],
        grid_template_rows: vec![GridTrack::min_content(), GridTrack::flex(1.0)],
        width: percent(100),
        height: percent(100),
        ..default()
    });
    world.entity_mut(root).with_children(|root| {
        let selection_ref = root
            .spawn((TabBar, Selection::builder().one().build_with_items(items)))
            .id();
        root.spawn((
            BorderColor::all(border),
            Node {
                max_width: percent(100),
                border: UiRect::bottom(px(1)),
                ..default()
            },
        ));
        spawn_theme_button(root);
        root.spawn((
            Node {
                grid_column: GridPlacement::span(3),
                align_items: AlignItems::FlexStart,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            Stack { selection_ref },
        ));
    });
}

fn color_palette(world: &mut World) {
    let root = row_root(world);
    if let Some(mut node) = world.entity_mut(root).get_mut::<Node>() {
        // Keep rows at the top so where a popup opens does not depend on the room left.
        node.align_content = AlignContent::FlexStart;
    }
    let selection_ref = world
        .spawn(
            Selection::builder()
                .zero_or_one()
                .build_with_items(color_items()),
        )
        .id();
    let combo_selection_ref = world
        .spawn(
            Selection::builder()
                .zero_or_one()
                .build_with_items_ref(selection_ref),
        )
        .id();
    world.entity_mut(root).with_children(|root| {
        // Combos first so their popups open below them, over the palettes.
        root.spawn(Node {
            width: percent(100),
            align_items: AlignItems::FlexStart,
            justify_content: JustifyContent::Center,
            column_gap: px(20),
            ..default()
        })
        .with_children(|controls| {
            controls.spawn((
                ColorPaletteCombo,
                ListLayout::VerticalGrid { columns: 11 },
                Selection::reference(combo_selection_ref),
                Name::new("first palette combo"),
            ));
            controls.spawn((
                ColorPaletteCombo,
                ListLayout::VerticalGrid { columns: 11 },
                Selection::reference(combo_selection_ref),
                Name::new("second palette combo"),
            ));
            controls.spawn((
                ColorPaletteCombo,
                ListLayout::VerticalGrid { columns: 11 },
                Selection::builder()
                    .zero_or_one()
                    .build_with_items_ref(selection_ref),
                Name::new("own palette combo"),
            ));
            spawn_theme_button(controls);
        });
        root.spawn((
            ColorPaletteCombo,
            Node {
                flex_direction: FlexDirection::Column,
                position_type: PositionType::Absolute,
                top: px(20),
                left: px(300),
                ..default()
            },
            ListLayout::VerticalGrid { columns: 11 },
            Selection::builder()
                .one()
                .build_with_items_ref(selection_ref),
            Name::new("one palette combo"),
        ));
        for (name, left, right) in [
            ("left edge palette combo", Some(px(0)), None),
            ("right edge palette combo", None, Some(px(0))),
        ] {
            root.spawn((
                ColorPaletteCombo,
                Node {
                    flex_direction: FlexDirection::Column,
                    position_type: PositionType::Absolute,
                    top: px(20),
                    left: left.unwrap_or(Val::Auto),
                    right: right.unwrap_or(Val::Auto),
                    ..default()
                },
                ListLayout::VerticalGrid { columns: 11 },
                Selection::reference(combo_selection_ref),
                Name::new(name),
            ));
        }
        // 22 columns of 11 rows fit the palette (836 by 418) in the window; 11 columns of 22 rows do not.
        root.spawn((
            ColorPalette,
            ListLayout::VerticalGrid { columns: 22 },
            Selection::reference(selection_ref),
            Name::new("palette"),
        ));
        root.spawn((
            Node {
                width: px(300),
                height: px(300),
                ..default()
            },
            Name::new("palette scroll area"),
            ScrollArea::bundle(
                move |parent| {
                    parent.spawn((
                        see_through(),
                        ColorPalette,
                        ListLayout::VerticalGrid { columns: 11 },
                        Selection::reference(selection_ref),
                    ));
                },
                true,
                true,
            ),
        ));
        root.spawn((
            Name::new("palette combo scroll area"),
            Node {
                position_type: PositionType::Absolute,
                top: px(400),
                left: px(900),
                width: px(200),
                height: px(SMALL_SCROLL_AREA_HEIGHT),
                ..default()
            },
            ScrollArea::bundle(
                move |contents| {
                    contents.spawn((
                        ColorPaletteCombo,
                        ListLayout::VerticalGrid { columns: 11 },
                        Selection::builder()
                            .zero_or_one()
                            .build_with_items_ref(selection_ref),
                        Name::new("scrolled palette combo"),
                    ));
                    contents.spawn(scroll_filler());
                },
                true,
                false,
            ),
        ));
        root.spawn((
            ColorPaletteCombo,
            ColorPaletteDefault::default(),
            Node {
                flex_direction: FlexDirection::Column,
                position_type: PositionType::Absolute,
                top: px(250),
                left: px(700),
                ..default()
            },
            Selection::builder()
                .zero_or_one()
                .build_with_items(color_items().into_iter().take(3)),
            Name::new("default palette combo"),
        ));
        for (name, left, selection) in [
            (
                "zero or more palette combo",
                1000,
                Selection::builder()
                    .zero_or_more()
                    .build_with_items_ref(selection_ref),
            ),
            (
                "one or more palette combo",
                1100,
                Selection::builder()
                    .one_or_more()
                    .build_with_items_ref(selection_ref),
            ),
        ] {
            root.spawn((
                ColorPaletteCombo,
                Node {
                    flex_direction: FlexDirection::Column,
                    position_type: PositionType::Absolute,
                    top: px(250),
                    left: px(left),
                    ..default()
                },
                ListLayout::VerticalGrid { columns: 11 },
                selection,
                Name::new(name),
            ));
        }
    });
}

fn numeric_stepper(world: &mut World) {
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            NumericStepper::default(),
            valid(Value::new_u32(1, 0, 10, 1)),
            Name::new("default stepper"),
        ));
        root.spawn((
            NumericStepper {
                name: Some("Cars".into()),
                ..default()
            },
            valid(Value::new_u16(10, 5, 15, 1)),
            Name::new("u16 stepper"),
        ));
        root.spawn((
            NumericStepper::default(),
            valid(Value::new_u32(10, 5, 15, 1)),
            Name::new("u32 stepper"),
        ));
        root.spawn((
            NumericStepper::default(),
            valid(Value::new_f32(10.0, 5.0, 15.0, 0.5)),
            Name::new("f32 stepper"),
        ));
        // A step that does not divide the range: one more from 7 passes 8, one fewer from 1 passes 0.
        root.spawn((
            NumericStepper::default(),
            valid(Value::new_u8(5, 0, 8, 2)),
            Name::new("stepper by two"),
        ));
        let shared = root
            .spawn((
                NumericStepper::default(),
                valid(Value::new_u32(3, 0, 6, 1)),
                Name::new("shared stepper"),
            ))
            .id();
        root.spawn((
            NumericStepper::default(),
            ValueRef(shared),
            Name::new("first mirror stepper"),
        ));
        root.spawn((
            NumericStepper::default(),
            ValueRef(shared),
            Name::new("second mirror stepper"),
        ));
        spawn_theme_button(root);
    });
}

fn slider(world: &mut World) {
    world.init_resource::<SliderChanges>();
    world.init_resource::<ZeroRangeChanges>();
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            valid_slider(0.0, 0.0, 1.0, None).with_name("Continuous"),
            Node {
                width: px(320),
                ..default()
            },
            Name::new("continuous slider"),
        ));
        root.spawn((
            valid_slider(0.0, 0.0, 10.0, Some(1.0)).with_name("Stepped"),
            Name::new("stepped slider"),
        ))
        .observe(
            |change: On<ValueChange<f32>>, mut changes: ResMut<SliderChanges>| {
                changes.last = change.value;
                changes.finals += u32::from(change.is_final);
            },
        );
        root.spawn((
            valid_slider(25.0, 0.0, 100.0, Some(5.0))
                .with_format(|value| format!("{value:.0} %"))
                .with_name("Speed"),
            Name::new("formatted slider"),
        ));
        root.spawn((
            valid_slider(3.0, 0.0, 10.0, Some(1.0)).with_format(|value| format!("{value:.0}")),
            InteractionDisabled,
            Name::new("disabled slider"),
        ));
        spawn_theme_button(root);
        root.spawn((
            valid_slider(3.0, 3.0, 3.0, Some(1.0)),
            Node {
                width: px(320),
                ..default()
            },
            Name::new("zero range slider"),
        ))
        .observe(
            |change: On<ValueChange<f32>>, mut changes: ResMut<ZeroRangeChanges>| {
                changes.count += 1;
                changes.off_bound += u32::from((change.value - 3.0).abs() > f32::EPSILON);
            },
        );
    });
}

/// The `ValueChange<bool>`s of the `Checkboxes` screen: the last value and how many.
#[derive(Resource, Debug, Default, Reflect)]
#[reflect(Resource)]
pub struct CheckboxChanges {
    pub last: bool,
    pub count: u32,
    /// The `PointerClick`s that reached the node around `tooltip checkbox`.
    pub clicks_around: u32,
}

fn checkboxes(world: &mut World) {
    world.init_resource::<CheckboxChanges>();
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((Checkbox::new("Show signals"), Name::new("signals checkbox")))
            .observe(
                |change: On<ValueChange<bool>>, mut changes: ResMut<CheckboxChanges>| {
                    changes.last = change.value;
                    changes.count += 1;
                },
            );
        root.spawn((
            Checkbox::new("Show stations"),
            Checked,
            Name::new("stations checkbox"),
        ));
        root.spawn((
            Checkbox::new("Locked"),
            Checked,
            InteractionDisabled,
            Name::new("disabled checkbox"),
        ));
        spawn_theme_button(root);
        root.spawn(Node::default())
            .observe(
                |_: On<PointerClick>, mut changes: ResMut<CheckboxChanges>| {
                    changes.clicks_around += 1;
                },
            )
            .with_child((
                Checkbox::new("Show tracks"),
                Tooltip::new("The tracks under the trains"),
                Name::new("tooltip checkbox"),
            ));
        root.spawn(sized_scroll_area(
            "checkbox scroll area",
            ScrollArea::bundle(
                |parent: &mut ChildSpawner| {
                    let column = Node {
                        flex_direction: FlexDirection::Column,
                        flex_shrink: 0.0,
                        ..default()
                    };
                    parent.spawn(column).with_children(|column| {
                        for n in 1..=12 {
                            column.spawn((
                                Checkbox::new(format!("Layer {n}")),
                                Name::new(format!("layer {n} checkbox")),
                            ));
                        }
                    });
                },
                true,
                false,
            ),
        ));
    });
}

/// The `ValueChange<bool>`s of the `Switches` screen: the last value and how many.
#[derive(Resource, Debug, Default, Reflect)]
#[reflect(Resource)]
pub struct SwitchChanges {
    pub last: bool,
    pub count: u32,
}

fn switches(world: &mut World) {
    world.init_resource::<SwitchChanges>();
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((Switch::new("Show signals"), Name::new("signals switch")))
            .observe(
                |change: On<ValueChange<bool>>, mut changes: ResMut<SwitchChanges>| {
                    changes.last = change.value;
                    changes.count += 1;
                },
            );
        root.spawn((
            Switch::new("Show stations"),
            Checked,
            Name::new("stations switch"),
        ));
        root.spawn((
            Switch::new("Locked"),
            Checked,
            InteractionDisabled,
            Name::new("disabled switch"),
        ));
        spawn_theme_button(root);
        root.spawn((
            Switch::new("Show tracks"),
            Tooltip::new("The tracks under the trains"),
            Name::new("tooltip switch"),
        ));
        root.spawn(sized_scroll_area(
            "switch scroll area",
            ScrollArea::bundle(
                |parent: &mut ChildSpawner| {
                    let column = Node {
                        flex_direction: FlexDirection::Column,
                        flex_shrink: 0.0,
                        ..default()
                    };
                    parent.spawn(column).with_children(|column| {
                        for n in 1..=12 {
                            column.spawn((
                                Switch::new(format!("Layer {n}")),
                                Name::new(format!("layer {n} switch")),
                            ));
                        }
                    });
                },
                true,
                false,
            ),
        ));
    });
}

fn segmented_controls(world: &mut World) {
    let root = row_root(world);
    let shared = world
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(["Dark", "Light"].map(Item::new)),
        )
        .id();
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["Auto", "Manual"].map(Item::new)),
            Name::new("own segmented control"),
        ));
        root.spawn((
            SegmentedControl,
            Selection::reference(shared),
            Name::new("first shared segmented control"),
        ));
        root.spawn((
            SegmentedControl,
            Selection::reference(shared),
            Name::new("second shared segmented control"),
        ));
        spawn_theme_button(root);
        root.spawn((
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["Dark", "System", "Light"].map(Item::new)),
            Name::new("three-way segmented control"),
        ));
        root.spawn((
            SegmentedControl,
            Selection::builder().one().build_with_items(
                ["Grid", "List"].map(|text| (Item::new(text), ItemIcon(Handle::default()))),
            ),
            Name::new("icon segmented control"),
        ));
        root.spawn((
            SegmentedControl,
            SegmentLabels::Hidden,
            Selection::builder().one().build_with_items(
                ["Map", "Table"].map(|text| (Item::new(text), ItemIcon(Handle::default()))),
            ),
            Name::new("icon only segmented control"),
        ));
    });
}

fn light_dark_toggle(world: &mut World) {
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((LightDarkToggle, Name::new("light dark toggle")));
        spawn_theme_button(root);
    });
}

fn filter_chips(world: &mut World) {
    let root = row_root(world);
    let chips = [
        Chip::with_count("All", 4),
        Chip::with_count("Running", 2),
        Chip::with_count("Waiting", 1),
        Chip::with_count("Problems", 1),
    ];
    let status = world
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(chips.map(|data| Item { data })),
        )
        .id();
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            FilterChips,
            Selection::reference(status),
            Name::new("status chips"),
        ));
        root.spawn((
            FilterChips,
            Selection::reference(status),
            Name::new("mirror chips"),
        ));
        root.spawn((
            FilterChips,
            Node {
                width: Val::Px(150.0),
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(6.0),
                row_gap: Val::Px(6.0),
                ..default()
            },
            Selection::builder()
                .one()
                .build_with_items(["Alpha", "Beta", "Gamma", "Delta"].map(|label| Item {
                    data: Chip::new(label),
                })),
            Name::new("narrow chips"),
        ));
        spawn_theme_button(root);
    });
}

fn gallery(world: &mut World) {
    let root = row_root(world);
    let cards = [
        ("Steam", "Locomotives"),
        ("Diesel", "Locomotives"),
        ("Passenger", "Wagons"),
    ]
    .map(|(label, group)| Item {
        data: GalleryCard::new(Handle::default(), label, group),
    });
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            Gallery,
            Selection::builder().one().build_with_items(cards),
            Name::new("gallery"),
        ));
        spawn_theme_button(root);
    });
}

fn toolbar(world: &mut World) {
    let root = row_root(world);
    let tools = ["Select", "Build", "Bulldoze"].map(|label| Item {
        data: Tool::new(Handle::default(), label),
    });
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            Toolbar::new(ToolbarStyle::Filled),
            Selection::builder().one().build_with_items(tools),
            Name::new("filled toolbar"),
        ));
        spawn_theme_button(root);
        // Out of the flow and last so the tab order of the first two stays.
        let absolute = |top: i32| Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(top),
            ..default()
        };
        root.spawn((
            Toolbar::new(ToolbarStyle::Filled),
            Selection::builder().zero_or_one().build_with_items(
                [("Pan", Tone::Neutral), ("Zoom", Tone::Warning)].map(|(label, tone)| Item {
                    data: Tool::new(Handle::default(), label).with_tone(tone),
                }),
            ),
            absolute(150),
            Name::new("optional toolbar"),
        ));
        root.spawn((
            Toolbar::new(ToolbarStyle::Filled),
            ToolbarLabels::Hidden,
            Selection::builder()
                .one()
                .build_with_items([("Rail", "1"), ("Signal", "2")].map(|(label, hint)| Item {
                    data: Tool::new(Handle::default(), label).with_key_hint(hint),
                })),
            absolute(300),
            Name::new("icon only toolbar"),
        ));
        root.spawn((
            Toolbar::new(ToolbarStyle::Underlined),
            Selection::builder()
                .one()
                .build_with_items(["Trains", "Stops"].map(|label| Item {
                    data: Tool::new(Handle::default(), label),
                })),
            absolute(450),
            Name::new("underlined toolbar"),
        ));
    });
}

fn panel(world: &mut World) {
    let root = row_root(world);
    let top = Node {
        align_self: AlignSelf::FlexStart,
        ..default()
    };
    let closable = world
        .spawn((
            Panel::new("Trains")
                .with_subtitle("3 open")
                .with_close_icon(Handle::default()),
            Name::new("closable panel"),
            top.clone(),
            ChildOf(root),
        ))
        .observe(|closed: On<PanelClosed>, mut commands: Commands| {
            commands.entity(closed.entity).despawn();
        })
        .id();
    let tall_panel = Panel::new("Stops").with_close_icon(Handle::default());
    let tall_panel = match tall_panel.with_max_body_height(100.0) {
        Ok(panel) => panel,
        Err(error) => {
            error!("the tall panel keeps its default maximum body height: {error}");
            Panel::new("Stops").with_close_icon(Handle::default())
        }
    };
    let tall = world
        .spawn((tall_panel, Name::new("tall panel"), top, ChildOf(root)))
        .id();
    world.entity_mut(root).with_children(spawn_theme_button);
    world.flush();
    for (panel, lines) in [(closable, 3), (tall, 12)] {
        let Some(body) = world.get::<PanelRefs>(panel).map(PanelRefs::body) else {
            continue;
        };
        for line in 1..=lines {
            world.spawn((Label::regular(format!("Line {line}")), ChildOf(body)));
        }
    }
}

fn modal(world: &mut World) {
    world.init_resource::<Clicks>();
    let root = row_root(world);
    let palette = color_items().into_iter().take(8).collect::<Vec<_>>();
    let modal = world
        .spawn((
            Modal::new(Panel::new("Edit line").with_close_icon(Handle::default())),
            ModalState::Closed,
            Name::new("modal"),
            ChildOf(root),
        ))
        .observe(|_: On<ModalClosed>, mut clicks: ResMut<Clicks>| clicks.0 += 1)
        .id();
    world.entity_mut(root).with_children(|root| {
        root.spawn((PushButton::from_label("Open"), Name::new("open")))
            .observe(move |_: On<Activate>, mut commands: Commands| {
                commands.entity(modal).insert(ModalState::Open);
            });
        // At fixed places, so a scenario can press them through a backdrop by position.
        let at = |top| Node {
            position_type: PositionType::Absolute,
            left: px(20),
            top: px(top),
            width: px(160),
            height: px(40),
            ..default()
        };
        root.spawn((PushButton::from_label("Behind"), Name::new("behind")))
            .insert(at(600))
            .observe(|_: On<Activate>, mut clicks: ResMut<Clicks>| clicks.0 += 100);
        root.spawn((
            Combo,
            Name::new("behind combo"),
            at(500),
            Selection::builder()
                .zero_or_one()
                .build_with_items(countries()),
        ));
        spawn_theme_button(root);
    });
    world.flush();
    let Some(body) = world
        .get::<ModalRefs>(modal)
        .and_then(|refs| world.get::<PanelRefs>(refs.panel()))
        .map(PanelRefs::body)
    else {
        return;
    };
    world.entity_mut(body).with_children(|body| {
        body.spawn((
            Combo,
            Name::new("modal combo"),
            Selection::builder()
                .zero_or_one()
                .build_with_items(countries()),
        ));
        body.spawn((
            ColorPaletteCombo,
            Name::new("modal palette"),
            Selection::builder().one().build_with_items(palette),
        ));
        body.spawn((PushButton::from_label("Save"), Name::new("save")));
        for line in 1..=8 {
            body.spawn(Label::regular(format!("Line {line}")));
        }
    });
}

fn confirm_dialog(world: &mut World) {
    world.init_resource::<Clicks>();
    let root = row_root(world);
    let long = "The trains and their timetables are removed. ".repeat(20);
    let dialogs = [
        (
            "ordinary",
            ConfirmDialog::new(
                "Publish?",
                "Passengers see it at once.",
                "Publish",
                "Not yet",
            ),
        ),
        (
            "dangerous",
            ConfirmDialog::new("Delete 3 trains?", long, "Delete", "Keep").dangerous(),
        ),
    ]
    .map(|(name, dialog)| {
        let dialog = world
            .spawn((dialog, ModalState::Closed, Name::new(name), ChildOf(root)))
            .observe(
                |answered: On<ConfirmAnswered>, mut clicks: ResMut<Clicks>| {
                    clicks.0 += if answered.confirmed { 1 } else { 100 };
                },
            )
            .id();
        (name, dialog)
    });
    world.entity_mut(root).with_children(|root| {
        for (name, dialog) in dialogs {
            root.spawn((
                PushButton::from_label(format!("Open {name}")),
                Name::new(format!("open {name}")),
            ))
            .observe(move |_: On<Activate>, mut commands: Commands| {
                commands.entity(dialog).insert(ModalState::Open);
            });
        }
        spawn_theme_button(root);
    });
    world.flush();
    for (name, dialog) in dialogs {
        let Some(&refs) = world.get::<ConfirmDialogRefs>(dialog) else {
            continue;
        };
        for (entity, part) in [
            (refs.cancel(), "cancel"),
            (refs.confirm(), "confirm"),
            (refs.text(), "text"),
        ] {
            world
                .entity_mut(entity)
                .insert(Name::new(format!("{name} {part}")));
        }
    }
}

/// A button named `name` with a closed popover named `name popover` under `parent`, which its
/// `Activate` toggles; each `PopoverClosed` counts one click.
fn popover_anchor(
    world: &mut World,
    name: &str,
    node: Node,
    parents: (Entity, Entity),
) -> (Entity, Entity) {
    let (anchor_parent, popover_parent) = parents;
    let anchor = world
        .spawn((
            PushButton::from_label(name),
            Name::new(name.to_owned()),
            ChildOf(anchor_parent),
        ))
        .insert(node)
        .id();
    let popover = world
        .spawn((
            Popover::new(anchor).with_name(format!("{name} details")),
            PopoverState::Closed,
            Name::new(format!("{name} popover")),
            ChildOf(popover_parent),
        ))
        .observe(|_: On<PopoverClosed>, mut clicks: ResMut<Clicks>| clicks.0 += 1)
        .id();
    world.entity_mut(anchor).observe(
        move |_: On<Activate>, states: Query<&PopoverState>, mut commands: Commands| {
            if let Ok(state) = states.get(popover) {
                commands.entity(popover).insert(state.inverse());
            }
        },
    );
    (anchor, popover)
}

/// Says on screen which entry of a menu was chosen.
#[derive(Component)]
struct Chosen;

fn context_menu(world: &mut World) {
    let root = row_root(world);
    world.spawn((Label::regular("Nothing chosen"), Chosen, ChildOf(root)));
    let area = world
        .spawn((
            Name::new("context area"),
            Node {
                width: px(200),
                height: px(120),
                ..default()
            },
            Tooltip::new("Area tip"),
            ChildOf(root),
        ))
        .id();
    world.spawn((Label::regular("Plain area"), ChildOf(area)));
    let popover = world
        .spawn((
            Popover::new(area).with_name("Actions"),
            PopoverState::Closed,
            Name::new("context popover"),
            ChildOf(root),
        ))
        .id();
    let menu = world
        .spawn((
            Menu,
            Name::new("context menu"),
            Selection::builder()
                .zero_or_one()
                .build_with_items(["Rename", "Delete"].map(|label| Item {
                    data: MenuEntry::new(label),
                })),
            ChildOf(popover),
        ))
        .observe(say_chosen_on_target)
        .id();
    world.entity_mut(area).insert(ContextMenu::new(menu));
    world.spawn((
        Name::new("context list"),
        List,
        ContextMenu::new(menu),
        Selection::builder()
            .zero_or_one()
            .build_with_items(countries()),
        ChildOf(root),
    ));
    world.spawn((
        Name::new("context tabs"),
        TabBar,
        ContextMenu::new(menu),
        Selection::builder()
            .one()
            .build_with_items(["First", "Second"].map(|s| Item::new(s.to_string()))),
        ChildOf(root),
    ));
    let rows = (1..=100).map(|row| Item::new(format!("Row {row}")));
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("context scroll area"),
            Node {
                width: px(200),
                height: px(200),
                ..default()
            },
            ScrollArea::bundle(
                move |parent: &mut ChildSpawner| {
                    parent.spawn((
                        Name::new("context virtual list"),
                        VirtualList::new(row_height(28.0)),
                        ContextMenu::new(menu),
                        Selection::builder().zero_or_one().build_with_items(rows),
                    ));
                },
                true,
                false,
            ),
        ));
        spawn_theme_button(root);
    });
}

/// Names the chosen entry and the item of the row the menu was opened on.
fn say_chosen_on_target(
    chosen: On<MenuActivated>,
    targets: Query<&ContextTarget>,
    entries: Query<&Item<MenuEntry>>,
    items: Query<&Item<String>>,
    labels: Query<Entity, With<Chosen>>,
    mut commands: Commands,
) {
    let (Ok(target), Ok(entry)) = (targets.get(chosen.entity), entries.get(chosen.item)) else {
        return;
    };
    let on = target
        .item()
        .and_then(|item| items.get(item).ok())
        .map_or("the area", |item| item.data.as_str());
    for label in &labels {
        let text = format!("Chose {} on {on}", entry.data.label);
        commands.entity(label).insert(Label::regular(text));
    }
}

fn menu(world: &mut World) {
    world.init_resource::<Clicks>();
    let root = row_root(world);
    world.spawn((Label::regular("Nothing chosen"), Chosen, ChildOf(root)));
    let Some(mut images) = world.get_resource_mut::<Assets<Image>>() else {
        return;
    };
    let icon = images.add(Image::default());
    let spot = |left, top| Node {
        position_type: PositionType::Absolute,
        left: px(left),
        top: px(top),
        ..default()
    };
    let more = [
        MenuEntry::new("Rename").with_icon(icon).with_shortcut("F2"),
        MenuEntry::new("Duplicate").with_shortcut("Ctrl+D"),
        MenuEntry::new("Archive").disabled(),
        MenuEntry::new("Delete").with_tone(Tone::Danger).in_group(1),
    ];
    spawn_menu(world, root, "more", spot(300, 100), more.into());
    let tall = (1..=30)
        .map(|line| MenuEntry::new(format!("Line {line}")))
        .collect();
    spawn_menu(world, root, "tall", spot(600, 100), tall);
    let locked = (1..=30)
        .map(|line| {
            let entry = MenuEntry::new(format!("Line {line}"));
            if line <= 25 { entry.disabled() } else { entry }
        })
        .collect();
    spawn_menu(world, root, "locked", spot(900, 100), locked);
    world.entity_mut(root).with_children(|root| {
        root.spawn(spot(300, 600)).with_children(spawn_theme_button);
    });
}

/// A button named `name` with a menu of `entries` in a popover, see [`popover_anchor`].
fn spawn_menu(world: &mut World, root: Entity, name: &str, node: Node, entries: Vec<MenuEntry>) {
    let (_, popover) = popover_anchor(world, name, node, (root, root));
    world
        .spawn((
            Menu,
            Name::new(format!("{name} menu")),
            Selection::builder()
                .zero_or_one()
                .build_with_items(entries.into_iter().map(|data| Item { data })),
            ChildOf(popover),
        ))
        .observe(
            |chosen: On<MenuActivated>,
             entries: Query<&Item<MenuEntry>>,
             labels: Query<Entity, With<Chosen>>,
             mut commands: Commands| {
                if let Ok(entry) = entries.get(chosen.item) {
                    for label in &labels {
                        let text = format!("Chose {}", entry.data.label);
                        commands.entity(label).insert(Label::regular(text));
                    }
                }
            },
        );
}

fn popover(world: &mut World) {
    world.init_resource::<Clicks>();
    let root = row_root(world);
    let at = |left: Val, right: Val, top: Val, bottom: Val| Node {
        position_type: PositionType::Absolute,
        left,
        right,
        top,
        bottom,
        ..default()
    };
    let spot = |left, top| at(px(left), auto(), px(top), auto());
    let (_, filters) = popover_anchor(world, "filters", spot(300, 100), (root, root));
    world.entity_mut(filters).with_children(|popover| {
        popover.spawn((Label::regular("Show"), Name::new("heading")));
        popover.spawn((
            Combo,
            Name::new("popover combo"),
            Selection::builder()
                .zero_or_one()
                .build_with_items(countries()),
        ));
        popover.spawn((PushButton::from_label("Apply"), Name::new("apply")));
    });
    let (_, tall) = popover_anchor(world, "tall", spot(600, 100), (root, root));
    world.entity_mut(tall).with_children(|popover| {
        popover.spawn((PushButton::from_label("First"), Name::new("first")));
        for line in 1..=40 {
            popover.spawn(Label::regular(format!("Line {line}")));
        }
        popover.spawn((PushButton::from_label("Last"), Name::new("last")));
    });
    for (name, node) in [
        ("top left", spot(0, 0)),
        ("top right", at(auto(), px(0), px(0), auto())),
        ("bottom left", at(px(0), auto(), auto(), px(0))),
        ("bottom right", at(auto(), px(0), auto(), px(0))),
    ] {
        let (_, corner) = popover_anchor(world, name, node, (root, root));
        world.entity_mut(corner).with_children(|popover| {
            popover.spawn(Label::regular("A line that is wider than the button"));
            for line in 2..=4 {
                popover.spawn(Label::regular(format!("Line {line}")));
            }
        });
    }
    let area = world
        .spawn((
            ScrollArea::bundle(|_| {}, true, false),
            Name::new("area"),
            Node {
                position_type: PositionType::Absolute,
                left: px(900),
                top: px(100),
                width: px(200),
                height: px(160),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    world.flush();
    let contents = world.get::<Children>(area).and_then(|children| {
        children
            .iter()
            .find(|&child| world.get::<ScrollContents>(child).is_some())
    });
    let Some(contents) = contents else { return };
    if let Some(mut node) = world.get_mut::<Node>(contents) {
        node.flex_direction = FlexDirection::Column;
        node.min_height = px(0);
    }
    let (_, row) = popover_anchor(world, "row", Node::default(), (contents, root));
    world.entity_mut(row).with_children(|popover| {
        popover.spawn(Label::regular("Of the row"));
    });
    world.spawn((
        Node {
            height: px(400),
            width: px(10),
            flex_shrink: 0.0,
            ..default()
        },
        ChildOf(contents),
    ));
    let modal = world
        .spawn((
            Modal::new(Panel::new("Edit line")),
            ModalState::Closed,
            Name::new("modal"),
            ChildOf(root),
        ))
        .id();
    world.flush();
    let body = world
        .get::<ModalRefs>(modal)
        .and_then(|refs| world.get::<PanelRefs>(refs.panel()))
        .map(PanelRefs::body);
    if let Some(body) = body {
        let (_, inner) = popover_anchor(world, "details", Node::default(), (body, modal));
        world.entity_mut(inner).with_children(|popover| {
            popover.spawn((
                Combo,
                Name::new("modal combo"),
                Selection::builder()
                    .zero_or_one()
                    .build_with_items(countries()),
            ));
        });
    }
    world.entity_mut(root).with_children(|root| {
        root.spawn((PushButton::from_label("Edit"), Name::new("edit")))
            .insert(spot(300, 500))
            .observe(move |_: On<Activate>, mut commands: Commands| {
                commands.entity(modal).insert(ModalState::Open);
            });
        root.spawn((PushButton::from_label("Behind"), Name::new("behind")))
            .insert(spot(600, 600))
            .observe(|_: On<Activate>, mut clicks: ResMut<Clicks>| clicks.0 += 100);
        root.spawn(Node {
            position_type: PositionType::Absolute,
            left: px(300),
            top: px(600),
            ..default()
        })
        .with_children(spawn_theme_button);
    });
    let (_, text) = popover_anchor(world, "text", spot(100, 250), (root, root));
    world.entity_mut(text).with_children(|popover| {
        for line in 1..=40 {
            popover.spawn(Label::regular(format!("Paragraph {line}")));
        }
    });
}

fn collapsible_card(world: &mut World) {
    world.init_resource::<Clicks>();
    let root = row_root(world);
    let card = world
        .spawn((
            CollapsibleCard::new(FoldEdge::Bottom),
            Name::new("drawer"),
            Node {
                width: Val::Px(300.0),
                position_type: PositionType::Absolute,
                left: px(100),
                top: px(100),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    world.entity_mut(root).with_children(spawn_theme_button);
    world.flush();
    let Some(refs) = world.get::<CollapsibleCardRefs>(card).copied() else {
        return;
    };
    world.spawn((Label::title("Drawer"), ChildOf(refs.header())));
    world
        .spawn((
            PushButton::from_label("Fold"),
            Node {
                margin: UiRect::left(Val::Auto),
                ..default()
            },
            ChildOf(refs.header()),
        ))
        .observe(
            move |_: On<Activate>, mut commands: Commands, cards: Query<&CollapsibleCard>| {
                if let Ok(value) = cards.get(card) {
                    commands
                        .entity(card)
                        .insert(value.with_folded(!value.folded));
                }
            },
        );
    world.spawn((
        Node {
            height: px(100),
            ..default()
        },
        ChildOf(refs.body()),
    ));
    world
        .spawn((PushButton::from_label("Body button"), ChildOf(refs.body())))
        .observe(|_: On<Activate>, mut clicks: ResMut<Clicks>| clicks.0 += 1);
}

fn control_panel(world: &mut World) {
    let root = row_root(world);
    let panel = world
        .spawn((
            Panel::new("Controls")
                .with_max_body_height(100.0)
                .unwrap_or_else(|_| Panel::new("Controls")),
            Name::new("control panel"),
            ChildOf(root),
        ))
        .id();
    world.flush();
    let Some(body) = world.get::<PanelRefs>(panel).map(PanelRefs::body) else {
        return;
    };
    for index in 0..12 {
        let group = world
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    flex_shrink: 0.0,
                    ..default()
                },
                ChildOf(body),
            ))
            .id();
        world.spawn((
            PushButton::from_label(format!("Action {index}")),
            Name::new(format!("control {index}")),
            ChildOf(group),
        ));
        world.spawn((
            Combo,
            Name::new(format!("panel combo {index}")),
            Selection::builder()
                .zero_or_one()
                .build_with_items(["Red", "Blue"].map(Item::new)),
            ChildOf(group),
        ));
        world.spawn((valid_slider(0.5, 0.0, 1.0, None), ChildOf(group)));
        world.spawn((
            NumericStepper::default(),
            valid(Value::new_u8(index, 0, 20, 1)),
            ChildOf(group),
        ));
    }
}

fn setting_rows(world: &mut World) {
    let root = row_root(world);
    let rows = world
        .spawn((
            SettingRows,
            Name::new("setting rows"),
            Node {
                width: px(400),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let mut slots = Vec::new();
    for (name, title, description) in [
        ("appearance row", "Appearance", "Light or dark"),
        ("text size row", "Text size", "Points"),
        ("last row", "Reset", "Back to the defaults"),
    ] {
        let row = world
            .spawn((
                SettingRow::new(title, description),
                Name::new(name),
                ChildOf(rows),
            ))
            .id();
        slots.push(row);
    }
    world.flush();
    let slot = |world: &World, row: Entity| {
        world
            .get::<SettingRowRefs>(row)
            .map(SettingRowRefs::control_slot)
    };
    if let Some(slot) = slots.first().and_then(|row| slot(world, *row)) {
        world.spawn((
            SegmentedControl,
            Selection::builder()
                .one()
                .build_with_items(["Light", "Dark"].map(Item::new)),
            ChildOf(slot),
        ));
    }
    if let Some(slot) = slots.get(1).and_then(|row| slot(world, *row)) {
        world.spawn((
            NumericStepper::default(),
            valid(Value::new_u8(12, 8, 20, 1)),
            ChildOf(slot),
        ));
    }
    if let Some(slot) = slots.get(2).and_then(|row| slot(world, *row)) {
        world.spawn((PushButton::from_label("Reset"), ChildOf(slot)));
    }
    world.entity_mut(root).with_children(spawn_theme_button);
}

#[derive(Component)]
struct CountedButton;

fn badge(world: &mut World) {
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            IconButton::new(Handle::default(), "Trains", IconButtonSize::Large),
            Badge::count(3),
            CountedButton,
            Name::new("counted button"),
        ));
        root.spawn((
            IconButton::new(Handle::default(), "Warnings", IconButtonSize::Large),
            Badge::count(12).with_tone(BadgeTone::Warning),
            Name::new("warning button"),
        ));
        root.spawn((
            IconButton::new(Handle::default(), "Stops", IconButtonSize::Large),
            Name::new("plain button"),
        ));
        root.spawn(PushButton::from_label("Add badge")).observe(
            |_: On<Activate>,
             mut commands: Commands,
             badges: Query<(Entity, &Badge), With<CountedButton>>| {
                for (entity, badge) in &badges {
                    let count = badge.text.parse::<usize>().unwrap_or(0);
                    commands.entity(entity).insert(Badge {
                        text: (count + 1).to_string(),
                        ..badge.clone()
                    });
                }
            },
        );
        spawn_theme_button(root);
    });
}

fn spinners(world: &mut World) {
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((Spinner::new("Loading"), Name::new("spinner")));
        root.spawn((
            Spinner::new("Saving")
                .with_size(32.0)
                .with_color(IconColor::AccentSubtleText),
            Name::new("large spinner"),
        ));
        spawn_theme_button(root);
    });
}

fn line_badges(world: &mut World) {
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        let regular = [
            ("7", Color::srgb(0.86, 0.15, 0.15)),
            ("L3", Color::srgb(0.15, 0.39, 0.92)),
            ("IC", Color::srgb(0.98, 0.80, 0.08)),
            ("IC12", Color::srgb(0.09, 0.64, 0.29)),
            ("ABC12", Color::srgb(0.58, 0.20, 0.92)),
            ("M4", Color::srgb(0.12, 0.12, 0.14)),
            ("E9", Color::srgb(0.97, 0.45, 0.09)),
            ("S5", Color::srgb(0.95, 0.95, 0.95)),
        ];
        for (text, color) in regular {
            root.spawn((
                LineBadge::new(text, color).with_label(format!("Line {text}")),
                Name::new(format!("line badge {text}")),
            ));
        }
        for (text, color) in regular {
            root.spawn((
                LineBadge::new(text, color).with_size(LineBadgeSize::Small),
                Name::new(format!("small line badge {text}")),
            ));
        }
        spawn_theme_button(root);
    });
}

fn ellipsis_labels(world: &mut World) {
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        for (name, width) in [("narrow", 160.0), ("wide", 500.0)] {
            root.spawn(Node {
                width: px(width),
                column_gap: px(8),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    EllipsisLabel::new(Label::regular("Freight from the harbor to the mill")),
                    Name::new(format!("{name} ellipsis label")),
                ));
                row.spawn(Label::secondary("12 min"));
            });
        }
        spawn_theme_button(root);
    });
}

fn icon_buttons(world: &mut World) {
    world.init_resource::<Clicks>();
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            IconButton::new(Handle::default(), "Small", IconButtonSize::Small),
            Name::new("small button"),
        ));
        root.spawn((
            IconButton::new(Handle::default(), "Regular", IconButtonSize::Regular),
            Name::new("regular button"),
        ))
        .observe(|_: On<Activate>, mut count: ResMut<Clicks>| count.0 += 1);
        root.spawn((
            IconButton::new(Handle::default(), "Large", IconButtonSize::Large),
            Name::new("large button"),
        ));
        root.spawn((
            IconButton::new(Handle::default(), "Toggle", IconButtonSize::Regular),
            ToggleState(false),
            Name::new("toggle button"),
        ));
        root.spawn((
            IconButton::new(Handle::default(), "Warning", IconButtonSize::Large)
                .with_tone(Tone::Warning),
            Name::new("warning button"),
        ));
        root.spawn((
            IconButton::new(Handle::default(), "Danger", IconButtonSize::Regular)
                .with_tone(Tone::Danger),
            Name::new("danger button"),
        ));
        spawn_theme_button(root);
        // Spawned last so the tab order stays.
        root.spawn((
            IconButton::new(Handle::default(), "Locked", IconButtonSize::Regular),
            ToggleState(false),
            InteractionDisabled,
            Name::new("disabled toggle button"),
        ));
    });
}

fn tooltip(world: &mut World) {
    world.init_resource::<TouchTaps>();
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            PushButton::from_label("Anchor"),
            Tooltip::new("Anchor tip"),
            Name::new("tooltip anchor"),
        ))
        .observe(|_: On<Activate>, mut taps: ResMut<TouchTaps>| taps.tooltip += 1);
        root.spawn(IconButton::new(
            Handle::default(),
            "Help",
            IconButtonSize::Large,
        ))
        .insert(Name::new("help button"));
        spawn_theme_button(root);
        // Spawned last so the tab order stays.
        root.spawn((
            IconButton::new(Handle::default(), "Pin", IconButtonSize::Regular),
            ToggleState(false),
            Name::new("pin toggle"),
        ));
    });
}

fn toast(world: &mut World) {
    world.init_resource::<Clicks>();
    world.init_resource::<Undos>();
    let root = row_root(world);
    let raise = |text: &'static str| {
        move |_: On<Activate>, mut commands: Commands, roots: Query<Entity, With<UiRoot>>| {
            for root in &roots {
                commands.spawn((Toast::new(text).with_duration(1.0), ChildOf(root)));
            }
        }
    };
    world.entity_mut(root).with_children(|root| {
        root.spawn(PushButton::from_label("Save"))
            .observe(raise("Saved"));
        root.spawn(PushButton::from_label("Save again"))
            .observe(raise("Saved"));
        root.spawn(PushButton::from_label("Delete"))
            .observe(raise("Deleted 3 pieces"));
        root.spawn(PushButton::from_label("Delete train"))
            .observe(raise_answerable);
        spawn_theme_button(root);
        // Under the toasts, to show that a press on one of them reaches it.
        root.spawn((
            PushButton::from_label("Under"),
            Node {
                position_type: PositionType::Absolute,
                bottom: px(30),
                left: px(0),
                right: px(0),
                ..default()
            },
        ))
        .observe(|_: On<Activate>, mut clicks: ResMut<Clicks>| clicks.0 += 1);
    });
}

/// How often the action of a toast was taken.
#[derive(Resource, Default, Reflect)]
#[reflect(Resource)]
pub struct Undos(pub u32);

fn raise_answerable(_: On<Activate>, mut commands: Commands, roots: Query<Entity, With<UiRoot>>) {
    for root in &roots {
        let toast = Toast::new("Train deleted")
            .with_action("Undo")
            .dismissible()
            .with_close_name("Dismiss")
            .with_duration(1.0);
        commands
            .spawn((toast, ChildOf(root)))
            .observe(|_: On<ToastAction>, mut undos: ResMut<Undos>| undos.0 += 1);
    }
}

fn progress_bar(world: &mut World) {
    let root = row_root(world);
    let show = |progress: Progress| {
        move |_: On<Activate>, mut bars: Query<&mut Progress>| {
            for mut bar in &mut bars {
                *bar = progress;
            }
        }
    };
    world.entity_mut(root).with_children(|root| {
        root.spawn((ProgressBar::new("Loading map"), Name::new("loading bar")));
        root.spawn(PushButton::from_label("Half"))
            .observe(show(Progress::Done(0.5)));
        root.spawn(PushButton::from_label("Unknown"))
            .observe(show(Progress::Unknown));
        spawn_theme_button(root);
    });
}

fn callout(world: &mut World) {
    let root = row_root(world);
    let move_to = |x: f32, y: f32| {
        move |_: On<Activate>, mut points: Query<&mut CalloutAt>| {
            for mut point in &mut points {
                point.0 = Vec2::new(x, y);
            }
        }
    };
    world.entity_mut(root).with_children(|root| {
        root.spawn(PushButton::from_label("Top left"))
            .observe(move_to(40.0, 100.0));
        root.spawn(PushButton::from_label("Middle"))
            .observe(move_to(400.0, 300.0));
        root.spawn(PushButton::from_label("Right edge"))
            .observe(move_to(5000.0, 300.0));
        root.spawn(PushButton::from_label("Bottom edge"))
            .observe(move_to(400.0, 5000.0));
        root.spawn(PushButton::from_label("Corner"))
            .observe(move_to(5000.0, 5000.0));
        root.spawn(PushButton::from_label("Error")).observe(
            |_: On<Activate>, mut commands: Commands, callouts: Query<Entity, With<Callout>>| {
                for callout in &callouts {
                    commands.entity(callout).insert(Callout::from_spans([
                        CalloutSpan::new("Cannot build: ", CalloutTone::Error),
                        CalloutSpan::new("the slope is too steep", CalloutTone::Primary),
                    ]));
                }
            },
        );
        spawn_theme_button(root);
    });
    world.spawn((
        Callout::from_spans([
            CalloutSpan::new("Length 120 m ", CalloutTone::Info),
            CalloutSpan::new("(snapped)", CalloutTone::Secondary),
        ]),
        CalloutAt(Vec2::new(400.0, 300.0)),
        Name::new("callout"),
        ChildOf(root),
    ));
}

#[derive(Resource, Default, Reflect)]
#[reflect(Resource)]
pub struct FieldEvents {
    pub changes: u32,
    pub changed: String,
    pub commits: u32,
    pub committed: String,
}

fn count_change(change: On<TextFieldChange>, mut events: ResMut<FieldEvents>) {
    events.changes += 1;
    events.changed.clone_from(&change.value);
}

fn count_commit(commit: On<TextFieldCommit>, mut events: ResMut<FieldEvents>) {
    events.commits += 1;
    events.committed.clone_from(&commit.value);
}

fn text_fields(world: &mut World) {
    world.insert_resource(FieldEvents::default());
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            TextField::new("Alpha").with_name("Name"),
            Name::new("name field"),
        ))
        .observe(count_change)
        .observe(count_commit);
        root.spawn((
            TextField::new("")
                .with_placeholder("Seed")
                .with_name("Seed"),
            Name::new("seed field"),
        ))
        .observe(count_change)
        .observe(count_commit);
        root.spawn((
            TextField::new("Fixed").with_name("Locked"),
            InteractionDisabled,
            Name::new("locked field"),
        ));
        root.spawn(PushButton::from_label("Other"));
        spawn_theme_button(root);
    });
}

fn button_names(world: &mut World) {
    world.init_resource::<TouchTaps>();
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((Name::new("plain button"), PushButton::from_label("Add")));
        root.spawn((Name::new("icon push button"), PushButton::new("Save", "+")));
        root.spawn((Name::new("color button"), ColorPushButton::new(RED_500)))
            .observe(|_: On<Activate>, mut taps: ResMut<TouchTaps>| taps.color += 1);
        root.spawn((Name::new("link"), Link::new("Docs")))
            .observe(|_: On<Activate>, mut taps: ResMut<TouchTaps>| taps.link += 1);
        spawn_theme_button(root);
    });
}

fn themed(world: &mut World) {
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((Name::new("themed button"), PushButton::from_label("Other")));
        root.spawn((
            Name::new("themed card"),
            Card,
            Node {
                width: px(200),
                height: px(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            children![Label::regular("A card")],
        ));
        root.spawn((
            Name::new("themed list"),
            List,
            Selection::builder()
                .one()
                .build_with_items(["One", "Two", "Three"].map(Item::new)),
        ));
        spawn_theme_button(root);
    });
}

const VIRTUAL_LIST_ROWS: usize = 10_000;

fn virtual_list(world: &mut World, separated: bool) {
    let root = row_root(world);
    let (prefix, list) = if separated {
        ("separated ", separated_virtual_list(44.0))
    } else {
        ("", VirtualList::new(row_height(28.0)))
    };
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new(format!("{prefix}virtual list scroll area")),
            Node {
                width: px(240),
                height: px(200),
                ..default()
            },
            ScrollArea::bundle(
                move |parent: &mut ChildSpawner| {
                    parent.spawn((
                        Name::new(format!("{prefix}virtual list")),
                        list,
                        Selection::builder().one().build_with_items(
                            (1..=VIRTUAL_LIST_ROWS).map(|row| Item::new(format!("Row {row}"))),
                        ),
                    ));
                },
                true,
                false,
            ),
        ));
        spawn_theme_button(root);
    });
}

const GROUP_SIZE: usize = 50;

fn grouped_virtual_list(world: &mut World) {
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("grouped virtual list scroll area"),
            Node {
                width: px(240),
                height: px(200),
                ..default()
            },
            ScrollArea::bundle(
                move |parent: &mut ChildSpawner| {
                    parent.spawn((
                        Name::new("grouped virtual list"),
                        VirtualList::new(row_height(28.0)),
                        VirtualListHeaders::new(
                            row_height(40.0),
                            (0..VIRTUAL_LIST_ROWS).step_by(GROUP_SIZE),
                        ),
                        Selection::builder()
                            .one()
                            .build_with_items((0..VIRTUAL_LIST_ROWS).map(|index| {
                                let header = index % GROUP_SIZE == 0;
                                let name = if header {
                                    format!("Group {}", index / GROUP_SIZE + 1)
                                } else {
                                    format!("Row {}", index + 1)
                                };
                                (Item::new(name), ItemHeader(header))
                            })),
                    ));
                },
                true,
                false,
            ),
        ));
        spawn_theme_button(root);
    });
}

fn row_height(height: f32) -> RowHeight {
    RowHeight::new(height).unwrap_or_else(|_| std::process::abort())
}

fn separated_virtual_list(height: f32) -> VirtualList {
    VirtualList::separated(row_height(height)).unwrap_or_else(|_| std::process::abort())
}

fn combo_row(spawner: In<ItemViewSpawner>, items: Query<&Item<String>>, mut commands: Commands) {
    let Ok(item) = items.get(spawner.item) else {
        return;
    };
    let name = format!("combo in row {}", item.data);
    let text = item.data.clone();
    commands.entity(spawner.view).with_children(|view| {
        view.spawn(Text::new(text));
        view.spawn((
            Combo,
            Name::new(name),
            Selection::builder()
                .zero_or_one()
                .build_with_items(["Alpha", "Beta", "Gamma"].map(Item::new)),
        ));
    });
}

fn filter_combo_row(
    spawner: In<ItemViewSpawner>,
    items: Query<&Item<String>>,
    mut commands: Commands,
) {
    let Ok(item) = items.get(spawner.item) else {
        return;
    };
    let name = format!("filter combo in row {}", item.data);
    let text = item.data.clone();
    commands.entity(spawner.view).with_children(|view| {
        view.spawn(Text::new(text));
        view.spawn((
            FilterCombo::default(),
            Name::new(name),
            Selection::builder()
                .zero_or_one()
                .build_with_items(["Alpha", "Beta", "Gamma"].map(Item::new)),
        ));
    });
}

fn combo_rows(world: &mut World, filter: bool) {
    let create = if filter {
        world.register_system(filter_combo_row)
    } else {
        world.register_system(combo_row)
    };
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("row list"),
            List,
            ItemViewCreator::new(create),
            Selection::builder()
                .zero_or_one()
                .build_with_items(["a", "b", "c"].map(Item::new)),
        ));
        spawn_theme_button(root);
    });
}

/// A focusable group whose combo is the last tab stop, so Tab wraps from its popup to the group.
fn combo_in_group(world: &mut World) {
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("group"),
            Node {
                flex_direction: FlexDirection::Column,
                ..default()
            },
            TabIndex(0),
        ))
        .with_children(|group| {
            spawn_theme_button(group);
            group.spawn((
                Combo,
                Name::new("grouped combo"),
                Selection::builder()
                    .zero_or_one()
                    .build_with_items(countries()),
            ));
        });
    });
}

fn control_row(spawner: In<ItemViewSpawner>, items: Query<&Item<String>>, mut commands: Commands) {
    let Ok(item) = items.get(spawner.item) else {
        return;
    };
    commands.spawn((
        PushButton::from_label(format!("Edit {}", item.data)),
        Name::new(format!("edit {}", item.data)),
        ChildOf(spawner.view),
    ));
}

/// A filter combo and a combo whose rows each hold a button of the app's own.
fn combo_controls(world: &mut World) {
    let create = ItemViewCreator::new(world.register_system(control_row));
    let root = row_root(world);
    let items = || {
        Selection::builder()
            .zero_or_one()
            .build_with_items(["a", "b"].map(Item::new))
    };
    world.spawn((
        FilterCombo::default(),
        Name::new("filter combo"),
        create,
        items(),
        ChildOf(root),
    ));
    let combo = world
        .spawn((Combo, Name::new("plain combo"), items(), ChildOf(root)))
        .id();
    if let Some(list) = world.get::<ComboRefs>(combo).map(ComboRefs::list) {
        world.entity_mut(list).insert(create);
    }
    world.entity_mut(root).with_children(spawn_theme_button);
}

fn valid_slider(value: f32, min: f32, max: f32, step: Option<f32>) -> Slider {
    Slider::new(value, min, max)
        .and_then(|slider| match step {
            Some(step) => slider.with_step(step),
            None => Ok(slider),
        })
        .unwrap_or_else(|_| std::process::abort())
}

fn cities() -> [Item<String>; 5] {
    ["Amsterdam", "Delft", "Den Haag", "Utrecht", "Rotterdam"].map(Item::new)
}

fn filter_combos(world: &mut World) {
    let root = spawn_camera_and_root(world);
    let selection_ref = world
        .spawn(
            Selection::builder()
                .zero_or_one()
                .build_with_items(cities()),
        )
        .id();
    world.entity_mut(root).with_children(|root| {
        root.spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::FlexStart,
            column_gap: px(20),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                FilterCombo::default().with_name("City"),
                Name::new("filter combo"),
                Selection::reference(selection_ref),
            ));
            row.spawn((
                Combo,
                Name::new("ordinary combo"),
                Selection::reference(selection_ref),
            ));
            spawn_theme_button(row);
        });
        root.spawn(PushButton::from_label("Underneath"));
        root.spawn((
            List,
            Name::new("city list"),
            Selection::reference(selection_ref),
        ));
        // Out of the flow and last, so that nothing moves and the tab order stays.
        let placed = |left: f32, top: f32| Node {
            position_type: PositionType::Absolute,
            flex_direction: FlexDirection::Column,
            width: px(200),
            left: px(left),
            top: px(top),
            ..default()
        };
        root.spawn((
            FilterCombo::default().with_name("Cities"),
            Name::new("multi filter combo"),
            placed(300.0, 300.0),
            Selection::builder()
                .zero_or_more()
                .build_with_items(cities()),
        ));
        root.spawn((
            FilterCombo::default(),
            Name::new("one filter combo"),
            placed(550.0, 300.0),
            Selection::builder().one().build_with_items(cities()),
        ));
        root.spawn((
            FilterCombo::default(),
            Name::new("long filter combo"),
            placed(800.0, 600.0),
            Selection::builder()
                .zero_or_one()
                .build_with_items((1..=80).map(|n| Item::new(format!("Option {n}")))),
        ));
        root.spawn((
            FilterCombo::default(),
            Name::new("empty filter combo"),
            placed(1050.0, 300.0),
            Selection::builder()
                .one()
                .build_with_items(Vec::<Item<String>>::new()),
        ));
        // Renames the shared items' "Delft" for `filter_combo_follows_a_rename.ron`.
        root.spawn((PushButton::from_label("Rename Delft"), placed(300.0, 500.0)))
            .observe(|_: On<Activate>, mut items: Query<&mut Item<String>>| {
                for mut item in &mut items {
                    if item.data == "Delft" {
                        item.data = "Delfts blauw".to_string();
                    }
                }
            });
        root.spawn((
            Name::new("filter combo scroll area"),
            Node {
                position_type: PositionType::Absolute,
                left: px(1050),
                top: px(450),
                width: px(200),
                height: px(SMALL_SCROLL_AREA_HEIGHT),
                ..default()
            },
            ScrollArea::bundle(
                |contents| {
                    contents.spawn((
                        FilterCombo::default(),
                        Name::new("scrolled filter combo"),
                        Selection::builder()
                            .zero_or_one()
                            .build_with_items(cities()),
                    ));
                    contents.spawn(scroll_filler());
                },
                true,
                false,
            ),
        ));
    });
}

fn theme_editor(world: &mut World) {
    let root = spawn_camera_and_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::FlexStart,
            column_gap: px(20),
            ..default()
        })
        .with_children(|row| {
            spawn_theme_button(row);
            row.spawn(ThemeEditor);
        });
    });
}

fn reveal(world: &mut World) {
    world.init_resource::<Clicks>();
    let root = row_root(world);
    world.entity_mut(root).with_children(|root| {
        root.spawn((
            Name::new("reveal strip"),
            Node {
                width: px(360),
                height: px(150),
                ..default()
            },
            ScrollArea::bundle(
                |strip: &mut ChildSpawner| {
                    for name in ["engine", "wagon", "tender"] {
                        reveal_group(strip, name);
                    }
                },
                false,
                true,
            ),
        ));
        spawn_theme_button(root);
        root.spawn((
            Name::new("reveal hint"),
            Label::secondary("Hint"),
            Tooltip::new("Hint tip"),
        ));
    });
}

fn reveal_group(strip: &mut ChildSpawner, name: &str) {
    strip
        .spawn((
            Name::new(name.to_owned()),
            RevealGroup,
            Node {
                width: px(200),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(6),
                ..default()
            },
        ))
        .with_children(|group| {
            group
                .spawn((RevealControl, Node::default()))
                .with_children(|control| {
                    control
                        .spawn((
                            IconButton::new(Handle::default(), "Remove", IconButtonSize::Large),
                            Name::new(format!("{name} remove")),
                        ))
                        .observe(|_: On<Activate>, mut count: ResMut<Clicks>| count.0 += 1);
                });
            group
                .spawn((
                    Card,
                    Name::new(format!("{name} card")),
                    Tooltip::new(format!("{name} tip")),
                    Node {
                        width: px(160),
                        height: px(60),
                        ..default()
                    },
                ))
                .with_child(Label::secondary(name));
        });
}
