//! A CPU and memory benchmark of the widgets in a headless app.
//!
//! Run it optimized with `just bench`; see `docs/benchmarks.md`.

use std::io::Write as _;
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use bevy::camera::ClearColor;
use bevy::ecs::system::SystemChangeTick;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy_pluim::WidgetsPlugin;
use bevy_pluim::badge::Badge;
use bevy_pluim::color_palette::{ColorName, ColorPalette};
use bevy_pluim::color_palette_combo::ColorPaletteCombo;
use bevy_pluim::combo::Combo;
use bevy_pluim::filter_chips::{Chip, FilterChips};
use bevy_pluim::filter_combo::FilterCombo;
use bevy_pluim::gallery::{Gallery, GalleryCard};
use bevy_pluim::icon_button::{IconButton, IconButtonSize};
use bevy_pluim::label::Label;
use bevy_pluim::list::{ItemNote, List, ListLayout};
use bevy_pluim::numeric_stepper::{NumericStepper, Value, ValueRef};
use bevy_pluim::panel::Panel;
use bevy_pluim::push_button::PushButton;
use bevy_pluim::scroll_area::{ScrollArea, ScrollContents};
use bevy_pluim::segmented_control::{ItemIcon, Segment, SegmentIndicator, SegmentedControl};
use bevy_pluim::select::{Item, ItemOf, ItemValues, Selection, SelectionValue};
use bevy_pluim::setting_row::{SettingRow, SettingRows};
use bevy_pluim::slider::Slider;
use bevy_pluim::tab_bar::TabBar;
use bevy_pluim::tailwind::COLORS;
use bevy_pluim::theme::{Theme, ThemeMode};
use bevy_pluim::theme_editor::ThemeEditor;
use bevy_pluim::toast::Toast;
use bevy_pluim::toolbar::{Tool, Toolbar, ToolbarStyle};
use bevy_pluim::tooltip::{Tooltip, TooltipPopup};
use bevy_pluim::virtual_list::{RowHeight, VirtualList};
use bevy_stagecraft::HeadlessPlugins;

/// Frames played before timing starts.
const WARMUP_FRAMES: usize = 60;
/// Frames after the spawn that count towards the startup time.
const STARTUP_FRAMES: usize = 3;
/// Frames timed unless `--frames` says otherwise.
const DEFAULT_FRAMES: usize = 300;
/// Values changed per frame by the stepper workloads.
const CHANGED_STEPPERS: usize = 20;

/// `List` selections replaced per frame by `lists-selection-changing`.
const CHANGED_LISTS: usize = 50;
/// Steppers per shared value in `steppers-shared-changing`.
const MIRRORS: usize = 10;
/// Wheel messages sent per frame by `wheel-deep`.
const WHEEL_EVENTS: usize = 16;
/// Entities of the deep tree the fake pointers hover.
const HOVERED_ANCESTORS: usize = 8;

#[derive(Component)]
struct WheelHovered;

/// Puts the `WheelHovered` entities in the hover map of two pointers.
fn fake_hover(
    hovered: Query<Entity, With<WheelHovered>>,
    mut hover_map: ResMut<bevy::picking::hover::HoverMap>,
) {
    use bevy::picking::backend::HitData;
    use bevy::picking::pointer::PointerId;
    for pointer in [PointerId::Mouse, PointerId::Touch(0)] {
        let map = hover_map.entry(pointer).or_default();
        for entity in &hovered {
            map.insert(entity, HitData::new(Entity::PLACEHOLDER, 0.0, None, None));
        }
    }
}

/// Frames the fake pointer rests on one tooltip host. Keep it above the 0.5 s tooltip delay (30 frames).
const HOVER_REST_FRAMES: usize = 45;

/// Moves a fake mouse pointer over the `Tooltip` hosts in turn.
fn hover_tooltip_hosts(
    hosts: Query<Entity, With<Tooltip>>,
    mut hover_map: ResMut<bevy::picking::hover::HoverMap>,
    mut order: Local<Vec<Entity>>,
    mut frame: Local<usize>,
) {
    use bevy::picking::backend::HitData;
    use bevy::picking::pointer::PointerId;
    if order.is_empty() {
        order.extend(&hosts);
    }
    let step = *frame / HOVER_REST_FRAMES;
    *frame += 1;
    if order.is_empty() {
        return;
    }
    let index = step % order.len();
    if let Some(&host) = order.get(index) {
        hover_map
            .entry(PointerId::Mouse)
            .or_default()
            .insert(host, HitData::new(Entity::PLACEHOLDER, 0.0, None, None));
    }
}

/// Holds a scrub drag on the one `NumericStepper`: Left stays pressed in `ButtonInput` so `end_scrub` keeps it on.
fn hold_scrub_drag(app: &mut App, index: usize) {
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{PointerDrag, PointerPress};
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<NumericStepper>>();
    let Some(stepper) = query.iter(world).next() else {
        return;
    };
    let pointer = Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1,
                height: 1,
            },
            position: Vec2::ZERO,
        },
    );
    let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
    if index == 0 {
        if let Some(mut buttons) = world.get_resource_mut::<ButtonInput<MouseButton>>() {
            buttons.press(MouseButton::Left);
        }
        world.trigger(PointerPress {
            entity: stepper,
            pointer: pointer.clone(),
            button: PointerButton::Primary,
            hit,
            count: 1,
        });
    }
    let distance = Vec2::new(10.0 + (index % 40) as f32, 0.0);
    world.trigger(PointerDrag {
        entity: stepper,
        pointer,
        button: PointerButton::Primary,
        distance,
        delta: Vec2::X,
    });
}

/// A finger of its own presses, pans and lifts on each scroll area, leaving each flinging.
fn fling_every_area(app: &mut App, step: usize) {
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{PointerClick, PointerDrag, PointerPress, PointerRelease};
    use bevy::picking::pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput};
    let world = app.world_mut();
    let mut query = world.query_filtered::<&Children, With<ScrollContents>>();
    let targets: Vec<Entity> = query
        .iter(world)
        .filter_map(|children| children.first().copied())
        .collect();
    let location = Location {
        target: NormalizedRenderTarget::None {
            width: 1,
            height: 1,
        },
        position: Vec2::ZERO,
    };
    let hit = || HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
    // One finger would make one pan, and so fling one area only.
    for (finger, entity) in (0..).map(PointerId::Touch).zip(targets) {
        let pointer = || Pointer::new(finger, location.clone());
        match step {
            0 => world.trigger(PointerPress {
                entity,
                pointer: pointer(),
                count: 1,
                button: PointerButton::Primary,
                hit: hit(),
            }),
            1..=4 => world.trigger(PointerDrag {
                entity,
                pointer: pointer(),
                button: PointerButton::Primary,
                distance: Vec2::new(0.0, -2_000.0 * step as f32),
                delta: Vec2::new(0.0, -2_000.0),
            }),
            _ => {
                world.trigger(PointerClick {
                    entity,
                    pointer: pointer(),
                    count: 1,
                    button: PointerButton::Primary,
                    hit: hit(),
                    duration: Duration::ZERO,
                });
                world.trigger(PointerRelease {
                    entity,
                    pointer: pointer(),
                    button: PointerButton::Primary,
                    hit: hit(),
                });
            }
        }
        // The fling starts from the input of the lift.
        if step > 4 {
            let release = PointerAction::Release(PointerButton::Primary);
            world.write_message(PointerInput::new(finger, location.clone(), release));
        }
    }
}

/// The vertical scroll position of every scroll area.
fn scroll_offsets(world: &mut World) -> Vec<f32> {
    let mut query = world.query_filtered::<&ScrollPosition, With<ScrollContents>>();
    query.iter(world).map(|position| position.0.y).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Workload {
    /// Plain Bevy nodes with a text child: the baseline for the buttons.
    BevyTexts,
    /// Plain Bevy nodes: the baseline for the tooltips.
    BevyNodes,
    /// The baseline for the push buttons, with their parent and child entities.
    BevyTextChildren,
    PushButtons,
    /// The floor `LabelsThemeSwitching` is read against.
    LabelsIdle,
    /// The `Theme` switches between light and dark every frame.
    LabelsThemeSwitching,
    Tooltips,
    /// The pointer rests on each tooltip host in turn, so every popup shows.
    TooltipsHovering,
    /// `TooltipsHovering` with a stepper scrub drag, so `HoverLock` is on.
    TooltipsScrubbing,
    VirtualList,
    VirtualListScrolling,
    /// `VirtualList` with one of each other picker, so their idle systems run over many items.
    VirtualListPickers,
    /// `size` items each of the kinds that carry a note and icon, a color name and a badge.
    ItemExtrasIdle,
    /// The floor `ItemExtrasIdle` is read against: the same items with none of those.
    ItemBareIdle,
    /// A `List` and a `ColorPalette` of `size` items each, idle.
    PickerViewsIdle,
    VirtualLists,
    /// One row is marked changed every frame.
    FilterChipsOneChanging,
    /// The floor `FilterChipsOneChanging` is read against.
    FilterChipsIdle,
    /// One row's selection moves to its next chip every frame.
    FilterChipsSelectionChanging,
    /// The `Theme` is marked changed every frame, with no new font.
    FilterChipsRestyling,
    /// One note is marked changed every frame.
    ListNotesChanging,
    /// The floor `ListNotesChanging` is read against.
    ListNotesIdle,
    /// `CHANGED_LISTS` selections are replaced every frame.
    ListsSelectionChanging,
    /// The floor `ListsSelectionChanging` is read against.
    ListsSelectionIdle,
    /// Many lists over separate sources; one source is marked changed every frame.
    ListsItemsChanging,
    /// One `List` is replaced by a new one with all its items every frame.
    ListItemsInitial,
    /// One item is added to a `List` every frame.
    ListItemsAdding,
    /// `ListItemsAdding` with `ListLayout::Horizontal`.
    ListItemsHorizontalAdding,
    /// `ListItemsAdding` with a four-column `ListLayout::VerticalGrid`.
    ListItemsGridAdding,
    PaletteCombosIdle,
    CombosIdle,
    /// `CombosIdle`, the `Theme` switching between light and dark every frame.
    CombosThemeSwitching,
    /// `CombosIdle` with `LONG_COMBO_ITEMS` options each.
    LongCombosIdle,
    FilterCombosIdle,
    /// `FilterCombosIdle` with `LONG_COMBO_ITEMS` options each.
    LongFilterCombosIdle,
    PalettesIdle,
    ThemeEditorsIdle,
    /// One item added every frame to a source shared by `SHARED_LISTS` hidden lists.
    ItemsSharedAdding,
    PaletteItemsAdding,
    TabItemsAdding,
    SegmentItemsAdding,
    /// The floor the changing stepper workloads are read against.
    SteppersIdle,
    /// `CHANGED_STEPPERS` values are marked changed every frame.
    SteppersChanging,
    /// Groups of ten steppers mirror one shared `Value`; `CHANGED_STEPPERS` shared values change every frame.
    SteppersSharedChanging,
    ToastsIdle,
    /// `TOAST_BURST` short toasts are spawned under other parents every frame.
    ToastsBursting,
    BadgesIdle,
    /// `CHANGED_STEPPERS` badges get a new count every frame.
    BadgesChanging,
    PanelsIdle,
    /// `CHANGED_STEPPERS` panels are inserted again every frame.
    PanelsChanging,
    SettingRowsIdle,
    /// In `CHANGED_STEPPERS` columns a row is removed at the end and a new one inserted at the front every frame.
    SettingRowsChanging,
    SegmentedControlsIdle,
    /// One control's selection moves to its next segment every frame; only it is restyled.
    SegmentedControlsSelectionChanging,
    /// One control's selection moves every frame, so its indicator slides.
    IndicatorsAnimating,
    /// Baseline of `indicators-animating`: one node's left offset changes every frame.
    BevyNodesResizing,
    /// One control's indicator is despawned every frame and made again.
    IndicatorsRemoved,
    GalleriesIdle,
    /// The first item goes and a new one is added every frame.
    FilterChipsEditing,
    /// Edited like `FilterChipsEditing`.
    ToolbarEditing,
    /// Edited like `FilterChipsEditing`.
    GalleryEditing,
    TabBarsIdle,
    DeepTreesIdle,
    /// Two nested nodes of one chain flip `Display::None` every frame, so their subtrees overlap.
    DeepTreesDisplay,
    /// One chain moves to another parent every frame.
    DeepTreesReparenting,
    /// The focus moves to another control's segment every frame.
    RovingGroupsFocus,
    /// One control's selection is replaced every frame.
    RovingGroupsSelection,
    /// The floor the two roving workloads are read against.
    RovingGroupsIdle,
    /// `WHEEL_EVENTS` trackpad messages a frame for two pointers over a deep scroll tree.
    WheelDeep,
    /// The floor `wheel-deep` is read against.
    WheelDeepIdle,
    /// The floor `scroll-flings-active` is read against.
    ScrollFlingsIdle,
    /// Each area is lifted from a fast touch pan in the first frame, so every area flings.
    ScrollFlingsActive,
    SlidersIdle,
    /// One slider is pressed and the one before it released every frame.
    SlidersPressing,
    /// Change-detection microbenchmark: a `Changed` filter reader, nothing mutates.
    TicksFilterIdle,
    /// A reader that skips on the summary tick, nothing mutates.
    TicksSummaryIdle,
    TicksFilterOne,
    TicksSummaryOne,
    TicksFilterAll,
    TicksSummaryAll,
}

impl Workload {
    const ALL: [Self; 80] = [
        Self::BevyTexts,
        Self::BevyTextChildren,
        Self::PushButtons,
        Self::LabelsIdle,
        Self::LabelsThemeSwitching,
        Self::BevyNodes,
        Self::Tooltips,
        Self::TooltipsHovering,
        Self::TooltipsScrubbing,
        Self::VirtualList,
        Self::VirtualListScrolling,
        Self::VirtualListPickers,
        Self::ItemExtrasIdle,
        Self::ItemBareIdle,
        Self::PickerViewsIdle,
        Self::VirtualLists,
        Self::FilterChipsOneChanging,
        Self::FilterChipsIdle,
        Self::FilterChipsSelectionChanging,
        Self::FilterChipsRestyling,
        Self::ListNotesChanging,
        Self::ListNotesIdle,
        Self::ListsSelectionChanging,
        Self::ListsSelectionIdle,
        Self::ListsItemsChanging,
        Self::SteppersIdle,
        Self::PaletteCombosIdle,
        Self::CombosIdle,
        Self::CombosThemeSwitching,
        Self::LongCombosIdle,
        Self::FilterCombosIdle,
        Self::LongFilterCombosIdle,
        Self::PalettesIdle,
        Self::ThemeEditorsIdle,
        Self::ListItemsInitial,
        Self::ListItemsAdding,
        Self::ListItemsHorizontalAdding,
        Self::ListItemsGridAdding,
        Self::ItemsSharedAdding,
        Self::PaletteItemsAdding,
        Self::TabItemsAdding,
        Self::SegmentItemsAdding,
        Self::SteppersChanging,
        Self::SteppersSharedChanging,
        Self::ToastsIdle,
        Self::ToastsBursting,
        Self::BadgesIdle,
        Self::BadgesChanging,
        Self::PanelsIdle,
        Self::PanelsChanging,
        Self::SettingRowsIdle,
        Self::SettingRowsChanging,
        Self::SegmentedControlsIdle,
        Self::SegmentedControlsSelectionChanging,
        Self::IndicatorsAnimating,
        Self::BevyNodesResizing,
        Self::IndicatorsRemoved,
        Self::GalleriesIdle,
        Self::FilterChipsEditing,
        Self::ToolbarEditing,
        Self::GalleryEditing,
        Self::TabBarsIdle,
        Self::DeepTreesIdle,
        Self::DeepTreesDisplay,
        Self::DeepTreesReparenting,
        Self::RovingGroupsFocus,
        Self::RovingGroupsSelection,
        Self::RovingGroupsIdle,
        Self::WheelDeep,
        Self::WheelDeepIdle,
        Self::ScrollFlingsIdle,
        Self::ScrollFlingsActive,
        Self::SlidersIdle,
        Self::SlidersPressing,
        Self::TicksFilterIdle,
        Self::TicksSummaryIdle,
        Self::TicksFilterOne,
        Self::TicksSummaryOne,
        Self::TicksFilterAll,
        Self::TicksSummaryAll,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::BevyTexts => "bevy-texts",
            Self::BevyNodes => "bevy-nodes",
            Self::BevyTextChildren => "bevy-text-children",
            Self::PushButtons => "push-buttons",
            Self::LabelsIdle => "labels-idle",
            Self::LabelsThemeSwitching => "labels-theme-switching",
            Self::Tooltips => "tooltips",
            Self::TooltipsHovering => "tooltips-hovering",
            Self::TooltipsScrubbing => "tooltips-scrubbing",
            Self::VirtualList => "virtual-list",
            Self::VirtualListScrolling => "virtual-list-scrolling",
            Self::VirtualListPickers => "virtual-list-pickers",
            Self::ItemExtrasIdle => "item-extras-idle",
            Self::ItemBareIdle => "item-bare-idle",
            Self::PickerViewsIdle => "picker-views-idle",
            Self::VirtualLists => "virtual-lists",
            Self::FilterChipsOneChanging => "filter-chips-one-changing",
            Self::FilterChipsIdle => "filter-chips-idle",
            Self::FilterChipsSelectionChanging => "filter-chips-selection-changing",
            Self::FilterChipsRestyling => "filter-chips-restyling",
            Self::ListNotesChanging => "list-notes-changing",
            Self::ListNotesIdle => "list-notes-idle",
            Self::ListsSelectionChanging => "lists-selection-changing",
            Self::ListsSelectionIdle => "lists-selection-idle",
            Self::ListsItemsChanging => "lists-items-changing",
            Self::ListItemsInitial => "list-items-initial",
            Self::ListItemsAdding => "list-items-adding",
            Self::ListItemsHorizontalAdding => "list-items-horizontal-adding",
            Self::ListItemsGridAdding => "list-items-grid-adding",
            Self::ItemsSharedAdding => "items-shared-adding",
            Self::PaletteItemsAdding => "palette-items-adding",
            Self::TabItemsAdding => "tab-items-adding",
            Self::SegmentItemsAdding => "segment-items-adding",
            Self::SteppersIdle => "steppers-idle",
            Self::PaletteCombosIdle => "palette-combos-idle",
            Self::CombosIdle => "combos-idle",
            Self::CombosThemeSwitching => "combos-theme-switching",
            Self::LongCombosIdle => "long-combos-idle",
            Self::FilterCombosIdle => "filter-combos-idle",
            Self::LongFilterCombosIdle => "long-filter-combos-idle",
            Self::PalettesIdle => "palettes-idle",
            Self::ThemeEditorsIdle => "theme-editors-idle",
            Self::SteppersChanging => "steppers-changing",
            Self::SteppersSharedChanging => "steppers-shared-changing",
            Self::ToastsIdle => "toasts-idle",
            Self::ToastsBursting => "toasts-bursting",
            Self::BadgesIdle => "badges-idle",
            Self::BadgesChanging => "badges-changing",
            Self::PanelsIdle => "panels-idle",
            Self::PanelsChanging => "panels-changing",
            Self::SettingRowsIdle => "setting-rows-idle",
            Self::SettingRowsChanging => "setting-rows-changing",
            Self::SegmentedControlsIdle => "segmented-controls-idle",
            Self::SegmentedControlsSelectionChanging => "segmented-controls-selection-changing",
            Self::IndicatorsAnimating => "indicators-animating",
            Self::BevyNodesResizing => "bevy-nodes-resizing",
            Self::IndicatorsRemoved => "indicators-removed",
            Self::GalleriesIdle => "galleries-idle",
            Self::FilterChipsEditing => "filter-chips-editing",
            Self::ToolbarEditing => "toolbar-editing",
            Self::GalleryEditing => "gallery-editing",
            Self::TabBarsIdle => "tab-bars-idle",
            Self::DeepTreesIdle => "deep-trees-idle",
            Self::DeepTreesDisplay => "deep-trees-display",
            Self::DeepTreesReparenting => "deep-trees-reparenting",
            Self::RovingGroupsFocus => "roving-groups-focus",
            Self::RovingGroupsSelection => "roving-groups-selection",
            Self::RovingGroupsIdle => "roving-groups-idle",
            Self::WheelDeep => "wheel-deep",
            Self::WheelDeepIdle => "wheel-deep-idle",
            Self::ScrollFlingsIdle => "scroll-flings-idle",
            Self::ScrollFlingsActive => "scroll-flings-active",
            Self::SlidersIdle => "sliders-idle",
            Self::SlidersPressing => "sliders-pressing",
            Self::TicksFilterIdle => "ticks-filter-idle",
            Self::TicksSummaryIdle => "ticks-summary-idle",
            Self::TicksFilterOne => "ticks-filter-one",
            Self::TicksSummaryOne => "ticks-summary-one",
            Self::TicksFilterAll => "ticks-filter-all",
            Self::TicksSummaryAll => "ticks-summary-all",
        }
    }

    const fn default_size(self) -> usize {
        match self {
            Self::BevyTexts
            | Self::BevyTextChildren
            | Self::PushButtons
            | Self::LabelsIdle
            | Self::LabelsThemeSwitching => 1_000,
            Self::BevyNodes
            | Self::Tooltips
            | Self::TooltipsHovering
            | Self::TooltipsScrubbing
            | Self::ListItemsInitial
            | Self::ListItemsAdding
            | Self::ListItemsHorizontalAdding
            | Self::ListItemsGridAdding
            | Self::PaletteItemsAdding
            | Self::TabItemsAdding
            | Self::SegmentItemsAdding
            | Self::ItemsSharedAdding
            | Self::PickerViewsIdle => 5_000,
            Self::VirtualLists => 20,
            Self::FilterChipsEditing
            | Self::ToolbarEditing
            | Self::GalleryEditing
            | Self::ScrollFlingsIdle
            | Self::ScrollFlingsActive
            | Self::WheelDeep
            | Self::WheelDeepIdle => 200,
            Self::FilterChipsOneChanging
            | Self::FilterChipsIdle
            | Self::FilterChipsSelectionChanging
            | Self::FilterChipsRestyling
            | Self::ListNotesChanging
            | Self::ListNotesIdle
            | Self::ListsSelectionChanging
            | Self::ListsSelectionIdle
            | Self::ListsItemsChanging
            | Self::ToastsIdle
            | Self::ToastsBursting
            | Self::BadgesIdle
            | Self::BadgesChanging
            | Self::PanelsIdle
            | Self::PanelsChanging
            | Self::SettingRowsIdle
            | Self::SettingRowsChanging
            | Self::SegmentedControlsIdle
            | Self::SegmentedControlsSelectionChanging
            | Self::GalleriesIdle
            | Self::CombosIdle
            | Self::CombosThemeSwitching
            | Self::FilterCombosIdle
            | Self::IndicatorsAnimating
            | Self::BevyNodesResizing
            | Self::IndicatorsRemoved
            | Self::TabBarsIdle
            | Self::DeepTreesIdle
            | Self::DeepTreesDisplay
            | Self::DeepTreesReparenting
            | Self::RovingGroupsFocus
            | Self::RovingGroupsSelection
            | Self::RovingGroupsIdle => 500,
            Self::SteppersIdle
            | Self::SteppersChanging
            | Self::SteppersSharedChanging
            | Self::SlidersIdle
            | Self::SlidersPressing => 2_000,
            Self::PaletteCombosIdle | Self::LongCombosIdle | Self::LongFilterCombosIdle => 50,
            Self::PalettesIdle => 10,
            Self::ThemeEditorsIdle => 1,
            Self::VirtualList
            | Self::VirtualListScrolling
            | Self::VirtualListPickers
            | Self::ItemExtrasIdle
            | Self::ItemBareIdle
            | Self::TicksFilterIdle
            | Self::TicksSummaryIdle
            | Self::TicksFilterOne
            | Self::TicksSummaryOne
            | Self::TicksFilterAll
            | Self::TicksSummaryAll => 100_000,
        }
    }

    fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|workload| workload.name() == name)
    }
}

#[derive(Clone, Copy, Debug)]
struct Run {
    workload: Workload,
    size: usize,
    frames: usize,
}

fn main() -> ExitCode {
    let mut workload = None;
    let mut size = None;
    let mut frames = DEFAULT_FRAMES;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next();
        match (arg.as_str(), value) {
            ("--workload", Some(name)) => match Workload::parse(&name) {
                Some(parsed) => workload = Some(parsed),
                None => return unknown_workload(&name),
            },
            ("--size", Some(value)) => size = value.parse().ok(),
            ("--frames", Some(value)) => frames = value.parse().unwrap_or(DEFAULT_FRAMES),
            _ => return usage(),
        }
    }
    workload.map_or_else(
        || suite(size, frames),
        |workload| {
            let run = Run {
                workload,
                size: size.unwrap_or_else(|| workload.default_size()),
                frames,
            };
            let (row, code) = match measure(run) {
                Ok(row) => (row, ExitCode::SUCCESS),
                Err(row) => (row, ExitCode::FAILURE),
            };
            let _ = writeln!(std::io::stdout().lock(), "{row}");
            code
        },
    )
}

fn unknown_workload(name: &str) -> ExitCode {
    let names: Vec<_> = Workload::ALL.iter().map(|w| w.name()).collect();
    let _ = writeln!(
        std::io::stderr().lock(),
        "unknown workload `{name}`; valid workloads: {}",
        names.join(", ")
    );
    ExitCode::from(2)
}

fn usage() -> ExitCode {
    let names: Vec<_> = Workload::ALL.iter().map(|w| w.name()).collect();
    let _ = writeln!(
        std::io::stderr().lock(),
        "usage: bench [--workload {}] [--size N] [--frames N]",
        names.join("|")
    );
    ExitCode::from(2)
}

/// Runs each workload in a fresh process so none leaves memory behind for the next.
fn suite(size: Option<usize>, frames: usize) -> ExitCode {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", environment());
    let _ = writeln!(
        out,
        "| workload | size | startup ms | mean us | median us | p95 us | max us | entities | memory added MiB |"
    );
    let _ = writeln!(
        out,
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"
    );
    let Ok(exe) = std::env::current_exe() else {
        return usage();
    };
    let failed = run_each(&mut out, |workload| {
        let mut command = Command::new(&exe);
        command
            .args(["--workload", workload.name()])
            .args(["--frames", &frames.to_string()]);
        if let Some(size) = size {
            command.args(["--size", &size.to_string()]);
        }
        let output = command.output().ok()?;
        let mut err = std::io::stderr().lock();
        let _ = err.write_all(&output.stderr);
        if output.status.success() {
            return Some(output.stdout);
        }
        // A workload that finds its own setup wrong says why on stdout.
        let _ = err.write_all(&output.stdout);
        None
    });
    if failed.is_empty() {
        return ExitCode::SUCCESS;
    }
    let _ = writeln!(
        std::io::stderr().lock(),
        "failed workloads: {}",
        failed.join(", ")
    );
    ExitCode::FAILURE
}

/// Writes the row of every workload and returns the names of those without one.
fn run_each(
    out: &mut impl std::io::Write,
    mut run: impl FnMut(Workload) -> Option<Vec<u8>>,
) -> Vec<&'static str> {
    let mut failed = Vec::new();
    for workload in Workload::ALL {
        if let Some(row) = run(workload) {
            let _ = out.write_all(&row);
        } else {
            let _ = writeln!(out, "| {} | failed | | | | | | | |", workload.name());
            failed.push(workload.name());
        }
    }
    failed
}

fn environment() -> String {
    let cpu = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|info| {
            info.lines()
                .find(|line| line.starts_with("model name"))
                .and_then(|line| line.split(':').nth(1))
                .map(|name| name.trim().to_string())
        })
        .unwrap_or_else(|| "unknown cpu".into());
    let threads = std::thread::available_parallelism().map_or(0, std::num::NonZero::get);
    let profile = if cfg!(debug_assertions) {
        "DEBUG (numbers are not meaningful, use `just bench`)"
    } else {
        "optimised"
    };
    format!(
        "bevy_pluim bench, {profile} build, {cpu}, {threads} threads, {os} {arch}, \
         {WARMUP_FRAMES} warm-up frames, fixed 1/60 s time, headless 1280x720 window, no GPU",
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
    )
}

/// Resident set size in bytes, 0 without `/proc`.
fn resident_bytes() -> u64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|statm| statm.split_whitespace().nth(1)?.parse::<u64>().ok())
        .map_or(0, |pages| pages * 4096)
}

#[derive(Component)]
struct Plain(u32);

#[derive(Component)]
#[component(summary_tick)]
struct Summarised(u32);

/// Keeps the readers' work from being optimized away.
#[derive(Resource, Default)]
struct Sink(u64);

fn read_with_filter(query: Query<&Plain, Changed<Plain>>, mut sink: ResMut<Sink>) {
    let mut sum = 0_u64;
    for plain in &query {
        sum += u64::from(plain.0);
    }
    sink.0 = sum;
}

fn read_with_summary(
    query: Query<Ref<Summarised>>,
    ticks: SystemChangeTick,
    mut sink: ResMut<Sink>,
) {
    let mut sum = 0_u64;
    let Ok(iter) = query.contiguous_iter() else {
        return;
    };
    for tables in iter {
        let (values, table_ticks) = ContiguousRef::split(tables);
        if table_ticks.summary_tick_is_changed() == Some(false) {
            continue;
        }
        for (value, tick) in values.iter().zip(table_ticks.changed()) {
            if tick.is_newer_than(ticks.last_run(), ticks.this_run()) {
                sum += u64::from(value.0);
            }
        }
    }
    sink.0 = sum;
}

fn mutate_plain<const ALL: bool>(mut query: Query<&mut Plain>) {
    for mut plain in &mut query {
        plain.0 = plain.0.wrapping_add(1);
        if !ALL {
            break;
        }
    }
}

fn mutate_summarised<const ALL: bool>(mut query: Query<&mut Summarised>) {
    for mut value in &mut query {
        value.0 = value.0.wrapping_add(1);
        if !ALL {
            break;
        }
    }
}

fn measure(run: Run) -> Result<String, String> {
    let mut app = App::new();
    app.add_plugins(HeadlessPlugins::default());
    app.init_resource::<ClearColor>();
    app.add_plugins(WidgetsPlugin);
    app.init_resource::<Sink>();
    if matches!(
        run.workload,
        Workload::TooltipsHovering | Workload::TooltipsScrubbing
    ) {
        app.add_systems(
            PreUpdate,
            hover_tooltip_hosts
                .after(bevy::picking::hover::generate_hovermap)
                .before(bevy::picking::hover::update_is_hovered),
        );
    }
    if matches!(run.workload, Workload::WheelDeep | Workload::WheelDeepIdle) {
        app.add_systems(
            PreUpdate,
            fake_hover.after(bevy::picking::PickingSystems::Hover),
        );
    }
    match run.workload {
        Workload::TicksFilterIdle => {
            app.add_systems(Update, read_with_filter);
        }
        Workload::TicksFilterOne => {
            app.add_systems(Update, (mutate_plain::<false>, read_with_filter).chain());
        }
        Workload::TicksFilterAll => {
            app.add_systems(Update, (mutate_plain::<true>, read_with_filter).chain());
        }
        Workload::TicksSummaryIdle => {
            app.add_systems(Update, read_with_summary);
        }
        Workload::TicksSummaryOne => {
            app.add_systems(
                Update,
                (mutate_summarised::<false>, read_with_summary).chain(),
            );
        }
        Workload::TicksSummaryAll => {
            app.add_systems(
                Update,
                (mutate_summarised::<true>, read_with_summary).chain(),
            );
        }
        _ => {}
    }
    app.finish();
    app.cleanup();
    app.update();
    let before = resident_bytes();

    let startup = Instant::now();
    spawn(app.world_mut(), run);
    for _ in 0..STARTUP_FRAMES {
        frame(&mut app, run.workload, run.size, 0);
    }
    let startup = startup.elapsed();
    for _ in STARTUP_FRAMES..WARMUP_FRAMES {
        frame(&mut app, run.workload, run.size, 0);
    }

    let mut times = Vec::with_capacity(run.frames);
    let mut popups_seen = 0_usize;
    let mut lifted_at = Vec::new();
    let mut still_areas = 0_usize;
    for index in 0..run.frames {
        let start = Instant::now();
        frame(&mut app, run.workload, run.size, index);
        times.push(start.elapsed());
        if run.workload == Workload::TooltipsScrubbing {
            // `HoverLock` is crate-private; while it is on no popup shows.
            let world = app.world_mut();
            popups_seen += world.query::<&TooltipPopup>().iter(world).count();
        }
        if run.workload == Workload::ScrollFlingsActive {
            // The fingers lift at frame 10, so only a fling moves an area in frame 11.
            if index == 10 {
                lifted_at = scroll_offsets(app.world_mut());
            } else if index == 11 {
                still_areas = scroll_offsets(app.world_mut())
                    .iter()
                    .zip(&lifted_at)
                    .filter(|(now, then)| now <= then)
                    .count();
            }
        }
    }
    if popups_seen > 0 {
        return Err(format!(
            "| {} | {} | error: {popups_seen} tooltip popups showed during the scrub drag, so the HoverLock was not on |",
            run.workload.name(),
            run.size
        ));
    }
    if still_areas > 0 {
        return Err(format!(
            "| {} | {} | error: {still_areas} scroll areas did not fling |",
            run.workload.name(),
            run.size
        ));
    }
    let after = resident_bytes();
    let entities = app.world().entities().count_spawned();

    times.sort_unstable();
    let micros = |time: Duration| time.as_secs_f64() * 1e6;
    let mean = times.iter().map(|time| micros(*time)).sum::<f64>() / times.len().max(1) as f64;
    let at = |percent: usize| {
        let index = (times.len() * percent / 100).min(times.len().saturating_sub(1));
        times.get(index).map_or(0.0, |time| micros(*time))
    };
    Ok(format!(
        "| {} | {} | {:.1} | {:.0} | {:.0} | {:.0} | {:.0} | {} | {:.1} |",
        run.workload.name(),
        run.size,
        startup.as_secs_f64() * 1e3,
        mean,
        at(50),
        at(95),
        at(100),
        entities,
        after.saturating_sub(before) as f64 / (1024.0 * 1024.0),
    ))
}

fn frame(app: &mut App, workload: Workload, size: usize, index: usize) {
    if workload == Workload::TooltipsScrubbing {
        hold_scrub_drag(app, index);
    }
    if workload == Workload::ListItemsInitial {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<List>>();
        let old: Vec<Entity> = query.iter(world).collect();
        let parent = old
            .first()
            .and_then(|list| world.get::<ChildOf>(*list))
            .map(ChildOf::parent);
        for list in old {
            world.entity_mut(list).despawn();
        }
        if let Some(parent) = parent {
            world.spawn((List, list_items(size), ChildOf(parent)));
        }
    }
    if matches!(
        workload,
        Workload::ListItemsAdding
            | Workload::ListItemsHorizontalAdding
            | Workload::ListItemsGridAdding
    ) {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<List>>();
        if let Some(list) = query.iter(world).next() {
            world.spawn((Item::new(format!("Added {index}")), ItemOf(list)));
        }
    }
    if workload == Workload::ItemsSharedAdding {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, (With<ItemValues>, Without<List>)>();
        if let Some(source) = query.iter(world).next() {
            world.spawn((Item::new(format!("Added {index}")), ItemOf(source)));
        }
    }
    if workload == Workload::PaletteItemsAdding {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<ColorPalette>>();
        if let Some(palette) = query.iter(world).next() {
            world.spawn((
                Item {
                    data: palette_color(index),
                },
                ItemOf(palette),
            ));
        }
    }
    if workload == Workload::FilterChipsEditing {
        edit_items::<FilterChips, _>(app, |index| Chip::new(format!("Added {index}")), index);
    }
    if workload == Workload::ToolbarEditing {
        edit_items::<Toolbar, _>(
            app,
            |index| Tool::in_group(Handle::default(), format!("Added {index}"), 0),
            index,
        );
    }
    if workload == Workload::GalleryEditing {
        edit_items::<Gallery, _>(
            app,
            |index| GalleryCard::new(Handle::default(), format!("Added {index}"), "Group"),
            index,
        );
    }
    if workload == Workload::TabItemsAdding {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<TabBar>>();
        if let Some(bar) = query.iter(world).next() {
            world.spawn((Item::new(format!("Added {index}")), ItemOf(bar)));
        }
    }
    if workload == Workload::SegmentItemsAdding {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<SegmentedControl>>();
        if let Some(control) = query.iter(world).next() {
            world.spawn((Item::new(format!("Added {index}")), ItemOf(control)));
        }
    }
    if workload == Workload::ScrollFlingsActive && (5..=10).contains(&index) {
        fling_every_area(app, index - 5);
    }
    if workload == Workload::WheelDeep {
        for event in 0..WHEEL_EVENTS {
            let sign = if (index + event).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            app.world_mut()
                .write_message(bevy::input::mouse::MouseWheel {
                    unit: bevy::input::mouse::MouseScrollUnit::Pixel,
                    x: 0.0,
                    y: sign,
                    window: Entity::PLACEHOLDER,
                    phase: bevy::input::touch::TouchPhase::Moved,
                });
        }
    }
    if workload == Workload::VirtualListScrolling {
        let world = app.world_mut();
        let mut query = world.query_filtered::<&mut ScrollPosition, With<ScrollContents>>();
        for mut position in query.iter_mut(world) {
            position.0.y = (index * 7 % 100_000) as f32;
        }
    }
    if workload == Workload::FilterChipsOneChanging {
        // Mark changed without touching what layout sees, so the frame excludes relayout.
        let world = app.world_mut();
        let mut query = world.query::<&mut FilterChips>();
        let count = query.iter(world).count();
        if count > 0
            && let Some(mut chips) = query.iter_mut(world).nth(index * 7 % count)
        {
            chips.set_changed();
        }
    }
    if workload == Workload::ListNotesChanging {
        // Mark changed without altering, so the frame excludes relayout.
        let world = app.world_mut();
        let mut query = world.query::<&mut ItemNote>();
        let count = query.iter(world).count();
        if count > 0
            && let Some(mut note) = query.iter_mut(world).nth(index * 7 % count)
        {
            note.set_changed();
        }
    }
    if workload == Workload::ListsSelectionChanging {
        let world = app.world_mut();
        let mut query = world.query_filtered::<(Entity, &Selection), With<List>>();
        let count = query.iter(world).count();
        let picked: Vec<_> = (0..CHANGED_LISTS.min(count))
            .filter_map(|offset| {
                query
                    .iter(world)
                    .nth((index * 7 + offset * 13) % count)
                    .map(|(entity, selection)| (entity, selection.clone()))
            })
            .collect();
        for (entity, selection) in picked {
            world.entity_mut(entity).insert(selection);
        }
    }
    if workload == Workload::ListsItemsChanging {
        // Mark changed without altering, so the frame excludes new views and relayout.
        let world = app.world_mut();
        let mut query = world.query::<&mut ItemValues>();
        let count = query.iter(world).count();
        if count > 0
            && let Some(mut values) = query.iter_mut(world).nth(index * 7 % count)
        {
            values.set_changed();
        }
    }
    if matches!(
        workload,
        Workload::SteppersChanging | Workload::SteppersSharedChanging
    ) {
        // Mark changed without moving the value, so the root is not laid out again.
        let world = app.world_mut();
        let mut query = world.query::<&mut Value>();
        let count = query.iter(world).count();
        for offset in 0..CHANGED_STEPPERS.min(count) {
            if let Some(mut value) = query.iter_mut(world).nth((index * 7 + offset * 13) % count) {
                value.set_changed();
            }
        }
    }
    if workload == Workload::BadgesChanging {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Badge>>();
        let hosts: Vec<Entity> = query.iter(world).collect();
        for offset in 0..CHANGED_STEPPERS.min(hosts.len()) {
            if let Some(host) = hosts.get((index * 7 + offset * 13) % hosts.len()) {
                world.entity_mut(*host).insert(Badge::count(index + offset));
            }
        }
    }
    if workload == Workload::PanelsChanging {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Panel>>();
        let panels: Vec<Entity> = query.iter(world).collect();
        for offset in 0..CHANGED_STEPPERS.min(panels.len()) {
            if let Some(panel) = panels.get((index * 7 + offset * 13) % panels.len()) {
                world
                    .entity_mut(*panel)
                    .insert(Panel::new(format!("Panel {index}.{offset}")));
            }
        }
    }
    if workload == Workload::SettingRowsChanging {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<SettingRows>>();
        let columns: Vec<Entity> = query.iter(world).collect();
        for offset in 0..CHANGED_STEPPERS.min(columns.len()) {
            let Some(column) = columns.get((index * 7 + offset * 13) % columns.len()) else {
                continue;
            };
            let last = world
                .get::<Children>(*column)
                .and_then(|children| children.last().copied());
            if let Some(last) = last {
                world.entity_mut(last).despawn();
            }
            let row = world
                .spawn(SettingRow::new(
                    format!("Row {index}.{offset}"),
                    "Description",
                ))
                .id();
            world.entity_mut(*column).insert_children(0, &[row]);
        }
    }
    if workload == Workload::ToastsBursting {
        // The text has the frame number, so duplicates are rare.
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<ToastParent>>();
        let parents: Vec<Entity> = query.iter(world).collect();
        if !parents.is_empty() {
            for offset in 0..TOAST_BURST {
                if let Some(parent) = parents.get((index * 7 + offset * 13) % parents.len()) {
                    world.spawn((
                        Toast::new(format!("Burst {index}.{offset}")).with_duration(0.05),
                        ChildOf(*parent),
                    ));
                }
            }
        }
    }
    if workload == Workload::RovingGroupsFocus {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Segment>>();
        let count = query.iter(world).count();
        let target = query.iter(world).nth(index * 7 % count.max(1));
        if let (Some(target), Some(mut focus)) = (target, world.get_resource_mut::<InputFocus>()) {
            focus.set(target, FocusCause::Navigated);
        }
    }
    if workload == Workload::RovingGroupsSelection {
        let world = app.world_mut();
        let mut query = world.query_filtered::<(Entity, &Selection), With<SegmentedControl>>();
        let count = query.iter(world).count();
        let picked = query
            .iter(world)
            .nth(index * 7 % count.max(1))
            .map(|(entity, selection)| (entity, selection.clone()));
        if let Some((entity, selection)) = picked {
            world.entity_mut(entity).insert(selection);
        }
    }
    if workload == Workload::FilterChipsSelectionChanging {
        let world = app.world_mut();
        let mut query = world.query_filtered::<(Entity, &ItemValues), With<FilterChips>>();
        let count = query.iter(world).count();
        let next = query
            .iter(world)
            .nth(index * 7 % count.max(1))
            .and_then(|(entity, items)| items.iter().nth(index % 3).map(|item| (entity, item)));
        if let Some((entity, item)) = next {
            world
                .entity_mut(entity)
                .insert(SelectionValue::One(item).into_component());
        }
    }
    if matches!(
        workload,
        Workload::IndicatorsAnimating | Workload::SegmentedControlsSelectionChanging
    ) {
        let world = app.world_mut();
        let mut query = world.query_filtered::<(Entity, &ItemValues), With<SegmentedControl>>();
        let count = query.iter(world).count();
        let next = query
            .iter(world)
            .nth(index * 7 % count.max(1))
            .and_then(|(entity, items)| items.iter().nth(index % 3).map(|item| (entity, item)));
        if let Some((entity, item)) = next {
            world
                .entity_mut(entity)
                .insert(SelectionValue::One(item).into_component());
        }
    }
    if workload == Workload::BevyNodesResizing {
        let world = app.world_mut();
        let mut query = world.query_filtered::<&mut Node, With<BaselineMover>>();
        let count = query.iter(world).count();
        if let Some(mut node) = query.iter_mut(world).nth(index * 7 % count.max(1)) {
            node.left = px(index % 3);
        }
    }
    if workload == Workload::DeepTreesDisplay {
        let world = app.world_mut();
        let mut query = world.query::<(&DeepChain, &mut Node)>();
        let chain = index * 7 % size.max(1);
        let display = if index.is_multiple_of(2) {
            Display::None
        } else {
            Display::Flex
        };
        for (marker, mut node) in query.iter_mut(world) {
            if marker.chain == chain && marker.flips {
                node.display = display;
            }
        }
    }
    if workload == Workload::DeepTreesReparenting {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &DeepChain, &ChildOf)>();
        let moved: Vec<(Entity, Entity)> = query
            .iter(world)
            .filter(|(_, marker, _)| marker.chain == index * 7 % size.max(1) && marker.top)
            .map(|(entity, _, parent)| (entity, parent.parent()))
            .collect();
        let mut spares = world.query_filtered::<Entity, With<DeepSpare>>();
        let spares: Vec<Entity> = spares.iter(world).collect();
        for (entity, parent) in moved {
            if let Some(other) = spares.iter().copied().find(|spare| *spare != parent) {
                world.entity_mut(entity).insert(ChildOf(other));
            }
        }
    }
    if workload == Workload::IndicatorsRemoved {
        let world = app.world_mut();
        let mut indicators = world.query_filtered::<Entity, With<SegmentIndicator>>();
        let all: Vec<Entity> = indicators.iter(world).collect();
        if let Some(entity) = all.get(index * 7 % all.len().max(1)).copied() {
            world.despawn(entity);
        }
    }
    if workload == Workload::SlidersPressing {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Slider>>();
        let sliders: Vec<Entity> = query.iter(world).collect();
        if !sliders.is_empty() {
            if let Some(previous) = index.checked_sub(1)
                && let Some(&last) = sliders.get(previous * 7 % sliders.len())
            {
                world.entity_mut(last).remove::<Pressed>();
            }
            if let Some(&next) = sliders.get(index * 7 % sliders.len()) {
                world.entity_mut(next).insert(Pressed);
            }
        }
    }
    if workload == Workload::FilterChipsRestyling
        && let Some(mut theme) = app.world_mut().get_resource_mut::<Theme>()
    {
        theme.set_changed();
    }
    if matches!(
        workload,
        Workload::LabelsThemeSwitching | Workload::CombosThemeSwitching
    ) && let Some(mut theme) = app.world_mut().get_resource_mut::<Theme>()
    {
        // From the current mode, not `index`, which stays 0 during warm-up.
        let mode = match theme.mode() {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        };
        theme.set_mode(mode);
    }
    app.update();
}

/// Nodes in a deep-tree chain.
const DEEP_DEPTH: usize = 40;

#[derive(Component)]
struct DeepChain {
    chain: usize,
    top: bool,
    flips: bool,
}

#[derive(Component)]
struct DeepSpare;

#[derive(Component)]
struct ToastParent;

#[derive(Component)]
struct BaselineMover;

/// Toasts spawned per frame by `toasts-bursting`.
const TOAST_BURST: usize = 20;

/// One small picker of each kind that keeps a view per item, apart from the card ones.
fn pickers(root: &mut ChildSpawner) {
    let labels = || ["a", "b", "c"].map(Item::new);
    root.spawn((List, Selection::builder().one().build_with_items(labels())));
    root.spawn((
        SegmentedControl,
        Selection::builder().one().build_with_items(labels()),
    ));
    root.spawn((
        TabBar,
        Selection::builder().one().build_with_items(labels()),
    ));
    root.spawn((
        ColorPalette,
        Selection::builder()
            .one()
            .build_with_items([Color::BLACK, Color::WHITE].map(|data| Item { data })),
    ));
}

/// The pickers whose systems read badges and the color names of a combo.
fn extra_pickers(root: &mut ChildSpawner) {
    root.spawn((
        Toolbar::new(ToolbarStyle::Filled),
        Selection::builder().one().build_with_items([Item {
            data: Tool::new(Handle::default(), "a"),
        }]),
    ));
    root.spawn((
        ColorPaletteCombo,
        Selection::builder()
            .one()
            .build_with_items([Item { data: Color::BLACK }]),
    ));
}

fn many_views(root: &mut ChildSpawner, size: usize) {
    root.spawn((
        List,
        Selection::builder()
            .one()
            .build_with_items((0..size).map(|row| Item::new(format!("Row {row}")))),
    ));
    root.spawn((
        ColorPalette,
        Selection::builder()
            .one()
            .build_with_items((0..size).map(|_| Item { data: Color::BLACK })),
    ));
}

/// Spawns `size` items of each kind, with the components the pickers follow if `extras`.
fn loose_items(world: &mut World, size: usize, extras: bool) {
    for row in 0..size {
        let mut text = world.spawn(Item::new(format!("Row {row}")));
        if extras {
            text.insert((ItemNote::new("note"), ItemIcon(Handle::default())));
        }
        let mut color = world.spawn(Item { data: Color::BLACK });
        if extras {
            color.insert(ColorName("ink".into()));
        }
        let mut tool = world.spawn(Item {
            data: Tool::new(Handle::default(), "tool"),
        });
        if extras {
            tool.insert(Badge::count(1));
        }
    }
}

fn spawn(world: &mut World, run: Run) {
    if matches!(
        run.workload,
        Workload::ItemExtrasIdle | Workload::ItemBareIdle
    ) {
        loose_items(world, run.size, run.workload == Workload::ItemExtrasIdle);
    }
    world.spawn(Camera2d);
    let root = world
        .spawn(Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_content: AlignContent::FlexStart,
            ..default()
        })
        .id();
    world
        .entity_mut(root)
        .with_children(|root| match run.workload {
            Workload::BevyTexts => {
                for index in 0..run.size {
                    root.spawn((Node::default(), Text::new(format!("Button {index}"))));
                }
            }
            Workload::BevyNodesResizing => {
                for row in 0..run.size {
                    root.spawn(Node {
                        height: px(32),
                        padding: UiRect::axes(px(4), px(0)),
                        ..default()
                    })
                    .with_children(|control| {
                        for segment in 0..3 {
                            control
                                .spawn(Node {
                                    min_width: px(48),
                                    padding: UiRect::axes(px(12), px(0)),
                                    ..default()
                                })
                                .with_child(Text::new(format!("Segment {row}.{segment}")));
                        }
                        control.spawn((
                            BaselineMover,
                            Node {
                                position_type: PositionType::Absolute,
                                width: px(48),
                                height: px(32),
                                ..default()
                            },
                        ));
                    });
                }
            }
            Workload::BevyNodes => {
                for _ in 0..run.size {
                    root.spawn(Node {
                        width: px(20),
                        height: px(20),
                        ..default()
                    });
                }
            }
            Workload::BevyTextChildren => {
                for index in 0..run.size {
                    root.spawn(Node::default())
                        .with_child(Text::new(format!("Button {index}")));
                }
            }
            Workload::PushButtons => {
                for index in 0..run.size {
                    root.spawn(PushButton::from_label(format!("Button {index}")));
                }
            }
            Workload::LabelsIdle | Workload::LabelsThemeSwitching => {
                for index in 0..run.size {
                    root.spawn(Label::Regular(format!("Label {index}")));
                }
            }
            Workload::Tooltips | Workload::TooltipsHovering | Workload::TooltipsScrubbing => {
                for index in 0..run.size {
                    root.spawn((
                        Node {
                            width: px(20),
                            height: px(20),
                            ..default()
                        },
                        Tooltip::new(format!("Tip {index}")),
                    ));
                }
                if run.workload == Workload::TooltipsScrubbing
                    && let Ok(value) = Value::new_u32(0, 0, u32::MAX, 1)
                {
                    root.spawn((NumericStepper::default(), value));
                }
            }
            Workload::SteppersIdle | Workload::SteppersChanging => {
                for _ in 0..run.size {
                    if let Ok(value) = Value::new_u32(0, 0, u32::MAX, 1) {
                        root.spawn((NumericStepper::default(), value));
                    }
                }
            }
            Workload::SteppersSharedChanging => {
                for _ in 0..run.size.div_ceil(MIRRORS) {
                    let Ok(value) = Value::new_u32(0, 0, u32::MAX, 1) else {
                        continue;
                    };
                    let shared = root.spawn(value).id();
                    for _ in 0..MIRRORS {
                        root.spawn((NumericStepper::default(), ValueRef(shared)));
                    }
                }
            }
            Workload::SlidersIdle | Workload::SlidersPressing => {
                for _ in 0..run.size {
                    let Ok(slider) = Slider::new(0.5, 0.0, 1.0) else {
                        return;
                    };
                    root.spawn(slider);
                }
            }
            Workload::TicksFilterIdle | Workload::TicksFilterOne | Workload::TicksFilterAll => {
                for index in 0..run.size {
                    root.spawn(Plain(index as u32));
                }
            }
            Workload::TicksSummaryIdle | Workload::TicksSummaryOne | Workload::TicksSummaryAll => {
                for index in 0..run.size {
                    root.spawn(Summarised(index as u32));
                }
            }
            Workload::VirtualList | Workload::VirtualListScrolling => {
                virtual_list(root, run.size);
            }
            Workload::VirtualListPickers => {
                virtual_list(root, run.size);
                pickers(root);
            }
            Workload::ItemExtrasIdle | Workload::ItemBareIdle => {
                pickers(root);
                extra_pickers(root);
            }
            Workload::PickerViewsIdle => {
                many_views(root, run.size);
            }
            Workload::WheelDeep | Workload::WheelDeepIdle => {
                wheel_tree(root, run.size);
            }
            Workload::ScrollFlingsIdle | Workload::ScrollFlingsActive => {
                for _ in 0..run.size {
                    root.spawn((
                        Node {
                            width: px(100),
                            height: px(100),
                            ..default()
                        },
                        ScrollArea::bundle(
                            |area: &mut ChildSpawner| {
                                area.spawn(Node {
                                    width: px(100),
                                    height: px(1_000_000),
                                    ..default()
                                });
                            },
                            true,
                            false,
                        ),
                    ));
                }
            }
            Workload::VirtualLists => {
                for _ in 0..run.size {
                    virtual_list(root, 1_000);
                }
            }
            Workload::RovingGroupsFocus
            | Workload::RovingGroupsSelection
            | Workload::RovingGroupsIdle => {
                for row in 0..run.size {
                    root.spawn((
                        SegmentedControl,
                        Selection::builder().one().build_with_items(
                            ["A", "B", "C"].map(move |label| Item::new(format!("{label} {row}"))),
                        ),
                    ));
                }
            }
            Workload::FilterChipsOneChanging
            | Workload::FilterChipsIdle
            | Workload::FilterChipsSelectionChanging
            | Workload::FilterChipsRestyling => {
                for row in 0..run.size {
                    root.spawn((
                        FilterChips,
                        Selection::builder()
                            .one()
                            .build_with_items((0..3).map(move |chip| Item {
                                data: Chip::new(format!("Chip {row}.{chip}")),
                            })),
                    ));
                }
            }
            Workload::ListsSelectionChanging
            | Workload::ListsSelectionIdle
            | Workload::ListsItemsChanging => {
                for row in 0..run.size {
                    root.spawn((
                        List,
                        Selection::builder().one().build_with_items(
                            (0..3).map(move |item| Item::new(format!("Item {row}.{item}"))),
                        ),
                    ));
                }
            }
            Workload::ListNotesChanging | Workload::ListNotesIdle => {
                for row in 0..run.size {
                    root.spawn((
                        List,
                        Selection::builder()
                            .one()
                            .build_with_items((0..3).map(move |item| {
                                (
                                    Item::new(format!("Item {row}.{item}")),
                                    ItemNote::new(format!("Note {row}.{item}")),
                                )
                            })),
                    ));
                }
            }
            Workload::ListItemsInitial | Workload::ListItemsAdding => {
                root.spawn((List, list_items(run.size)));
            }
            Workload::ListItemsHorizontalAdding => {
                root.spawn((List, ListLayout::Horizontal, list_items(run.size)));
            }
            Workload::ListItemsGridAdding => {
                root.spawn((
                    List,
                    ListLayout::VerticalGrid { columns: 4 },
                    list_items(run.size),
                ));
            }
            Workload::PaletteCombosIdle => {
                let colors = root
                    .spawn(
                        Selection::builder()
                            .zero_or_one()
                            .build_with_items(COLORS.iter().map(|c| Item { data: c.color })),
                    )
                    .id();
                for _ in 0..run.size {
                    root.spawn((
                        ColorPaletteCombo,
                        Selection::builder()
                            .zero_or_one()
                            .build_with_items_ref(colors),
                    ));
                }
            }
            Workload::CombosIdle | Workload::CombosThemeSwitching => {
                for row in 0..run.size {
                    root.spawn((Combo, list_of_three(row)));
                }
            }
            Workload::LongCombosIdle => {
                for row in 0..run.size {
                    root.spawn((Combo, list_of(row, LONG_COMBO_ITEMS)));
                }
            }
            Workload::LongFilterCombosIdle => {
                for row in 0..run.size {
                    root.spawn((FilterCombo::default(), list_of(row, LONG_COMBO_ITEMS)));
                }
            }
            Workload::FilterCombosIdle => {
                for row in 0..run.size {
                    root.spawn((FilterCombo::default(), list_of_three(row)));
                }
            }
            Workload::PalettesIdle => {
                for _ in 0..run.size {
                    root.spawn((
                        ColorPalette,
                        Selection::builder()
                            .zero_or_one()
                            .build_with_items(COLORS.iter().map(|c| Item { data: c.color })),
                    ));
                }
            }
            Workload::ThemeEditorsIdle => {
                for _ in 0..run.size {
                    root.spawn(ThemeEditor);
                }
            }
            Workload::ItemsSharedAdding => {
                let source = root.spawn(list_items(run.size)).id();
                // Hidden, so layout does not drown the item events' cost.
                root.spawn(Node {
                    display: Display::None,
                    ..default()
                })
                .with_children(|hidden| {
                    for _ in 0..SHARED_LISTS {
                        hidden.spawn((
                            List,
                            Selection::builder().one().build_with_items_ref(source),
                        ));
                    }
                });
            }
            Workload::ToastsIdle | Workload::ToastsBursting => {
                for row in 0..run.size {
                    root.spawn((Node::default(), ToastParent))
                        .with_child(Toast::new(format!("Long {row}")).with_duration(86_400.0));
                }
            }
            Workload::BadgesIdle | Workload::BadgesChanging => {
                for row in 0..run.size {
                    root.spawn((
                        IconButton::new(
                            Handle::default(),
                            format!("Button {row}"),
                            IconButtonSize::Regular,
                        ),
                        Badge::count(row),
                    ));
                }
            }
            Workload::PanelsIdle | Workload::PanelsChanging => {
                for row in 0..run.size {
                    root.spawn(Panel::new(format!("Panel {row}")));
                }
            }
            Workload::SettingRowsIdle | Workload::SettingRowsChanging => {
                for column in 0..run.size {
                    root.spawn(SettingRows).with_children(|rows| {
                        for row in 0..5 {
                            rows.spawn(SettingRow::new(
                                format!("Row {column}.{row}"),
                                "Description",
                            ));
                        }
                    });
                }
            }
            Workload::PaletteItemsAdding => {
                root.spawn((
                    ColorPalette,
                    Selection::builder()
                        .one()
                        .build_with_items((0..run.size).map(|i| Item {
                            data: palette_color(i),
                        })),
                ));
            }
            Workload::TabItemsAdding => {
                root.spawn((TabBar, list_items(run.size)));
            }
            Workload::SegmentItemsAdding => {
                root.spawn((SegmentedControl, list_items(run.size)));
            }
            Workload::SegmentedControlsIdle
            | Workload::SegmentedControlsSelectionChanging
            | Workload::IndicatorsAnimating
            | Workload::IndicatorsRemoved => {
                for row in 0..run.size {
                    root.spawn((
                        SegmentedControl,
                        Selection::builder().one().build_with_items(
                            (0..3)
                                .map(move |segment| Item::new(format!("Segment {row}.{segment}"))),
                        ),
                    ));
                }
            }
            Workload::DeepTreesIdle
            | Workload::DeepTreesDisplay
            | Workload::DeepTreesReparenting => {}
            Workload::TabBarsIdle => {
                for row in 0..run.size {
                    root.spawn((
                        TabBar,
                        Selection::builder().one().build_with_items(
                            (0..3).map(move |tab| Item::new(format!("Tab {row}.{tab}"))),
                        ),
                    ));
                }
            }
            Workload::FilterChipsEditing => {
                root.spawn((
                    FilterChips,
                    Selection::builder()
                        .one()
                        .build_with_items((0..run.size).map(|chip| Item {
                            data: Chip::new(format!("Chip {chip}")),
                        })),
                ));
            }
            Workload::ToolbarEditing => {
                root.spawn((
                    Toolbar::new(ToolbarStyle::Filled),
                    Selection::builder()
                        .one()
                        .build_with_items((0..run.size).map(|tool| Item {
                            data: Tool::in_group(
                                Handle::default(),
                                format!("Tool {tool}"),
                                (tool / 4) as u32,
                            ),
                        })),
                ));
            }
            Workload::GalleryEditing => {
                root.spawn((
                    Gallery,
                    Selection::builder()
                        .one()
                        .build_with_items((0..run.size).map(|card| Item {
                            data: GalleryCard::new(
                                Handle::default(),
                                format!("Card {card}"),
                                format!("Group {}", card / 8),
                            ),
                        })),
                ));
            }
            Workload::GalleriesIdle => {
                for row in 0..run.size {
                    root.spawn((
                        Gallery,
                        Selection::builder()
                            .one()
                            .build_with_items((0..3).map(move |card| Item {
                                data: GalleryCard::new(
                                    Handle::default(),
                                    format!("Card {row}.{card}"),
                                    "Group",
                                ),
                            })),
                    ));
                }
            }
        });
    if matches!(
        run.workload,
        Workload::DeepTreesIdle | Workload::DeepTreesDisplay | Workload::DeepTreesReparenting
    ) {
        deep_trees(world, root, run.size);
    }
}

const LONG_COMBO_ITEMS: usize = 200;

fn list_of_three(row: usize) -> impl Bundle {
    list_of(row, 3)
}

fn list_of(row: usize, items: usize) -> impl Bundle {
    Selection::builder()
        .one()
        .build_with_items((0..items).map(move |item| Item::new(format!("Item {row}.{item}"))))
}

fn deep_trees(world: &mut World, root: Entity, chains: usize) {
    let spare = world
        .spawn((Node::default(), DeepSpare, ChildOf(root)))
        .id();
    world.spawn((Node::default(), DeepSpare, ChildOf(root)));
    for chain in 0..chains {
        let mut parent = spare;
        for depth in 0..DEEP_DEPTH {
            let node = world.spawn((Node::default(), ChildOf(parent))).id();
            if depth == 0 || depth == 2 || depth == DEEP_DEPTH / 2 {
                world.entity_mut(node).insert(DeepChain {
                    chain,
                    top: depth == 0,
                    flips: depth != 0,
                });
            }
            parent = node;
        }
        world.spawn((
            PushButton::from_label(format!("Deep {chain}")),
            ChildOf(parent),
        ));
    }
}

/// Lists sharing the source of `items-shared-adding`.
const SHARED_LISTS: usize = 8;
#[expect(clippy::cast_precision_loss, reason = "a bench color")]
const fn palette_color(index: usize) -> Color {
    Color::hsl((index % 360) as f32, 0.7, 0.5)
}

/// Despawns the first item of the one widget `W` and adds a new item last.
fn edit_items<W: Component, T: Send + Sync + 'static>(
    app: &mut App,
    new: impl FnOnce(usize) -> T,
    index: usize,
) {
    let world = app.world_mut();
    let mut query = world.query_filtered::<(Entity, &ItemValues), With<W>>();
    let Some((widget, items)) = query.iter(world).next() else {
        return;
    };
    let first = items.iter().next();
    if let Some(first) = first {
        world.entity_mut(first).despawn();
    }
    world.spawn((Item { data: new(index) }, ItemOf(widget)));
}

fn list_items(size: usize) -> impl Bundle {
    Selection::builder()
        .one()
        .build_with_items((0..size).map(|item| Item::new(format!("Item {item}"))))
}

/// A scroll area over `depth` nested nodes with a nested scroll area halfway down.
fn wheel_tree(parent: &mut ChildSpawner, depth: usize) {
    parent.spawn((
        Node {
            width: px(400),
            height: px(400),
            ..default()
        },
        ScrollArea::bundle(
            move |area: &mut ChildSpawner| wheel_chain(area, depth / 2, depth, true),
            true,
            false,
        ),
    ));
}

fn wheel_chain(parent: &mut ChildSpawner, left: usize, depth: usize, outer: bool) {
    let mut node = parent.spawn(Node {
        flex_direction: FlexDirection::Column,
        ..default()
    });
    if left == 0 && outer {
        node.insert(WheelHovered);
        node.with_children(|child| {
            child.spawn((
                Node {
                    width: px(300),
                    height: px(300),
                    ..default()
                },
                ScrollArea::bundle(
                    move |area: &mut ChildSpawner| wheel_chain(area, depth / 2, depth, false),
                    false,
                    true,
                ),
            ));
        });
    } else if left == 0 {
        node.insert(WheelHovered);
        node.with_children(|child| {
            child.spawn(Node {
                width: px(2_000),
                height: px(2_000),
                ..default()
            });
        });
    } else {
        if !outer && left <= HOVERED_ANCESTORS {
            node.insert(WheelHovered);
        }
        node.with_children(|child| wheel_chain(child, left - 1, depth, outer));
    }
}

fn virtual_list(parent: &mut ChildSpawner, items: usize) {
    let Ok(row_height) = RowHeight::new(28.0) else {
        return;
    };
    parent.spawn((
        Node {
            width: px(240),
            height: px(200),
            ..default()
        },
        ScrollArea::bundle(
            move |area: &mut ChildSpawner| {
                area.spawn((
                    VirtualList::new(row_height),
                    Selection::builder()
                        .one()
                        .build_with_items((1..=items).map(|row| Item::new(format!("Row {row}")))),
                ));
            },
            true,
            false,
        ),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_suite_names_each_failed_workload_and_runs_the_rest() {
        let mut out = Vec::new();
        let mut runs = 0;
        let failed = run_each(&mut out, |workload| {
            runs += 1;
            (!matches!(workload, Workload::Tooltips)).then(Vec::new)
        });
        assert_eq!(failed, ["tooltips"]);
        assert_eq!(runs, Workload::ALL.len());
        assert_eq!(out, b"| tooltips | failed | | | | | | | |\n");
    }
}
