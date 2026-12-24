//! `theme` tests.

use crate::helpers::{
    NodeWrites, RED, chip_views, headless_app, is_hovered, node_writes, record_node_writes,
    run_restyle_schedules, settle, spawn_chips, spawn_combo, spawn_gallery,
    spawn_segmented_control, spawn_tab_bar, three_chips, tick, toggle_theme, tooltip_app,
};
use bevy::camera::ClearColor;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::LetterSpacing;
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::badge::Badge;
use bevy_pluim::breadcrumbs::BreadCrumbs;
use bevy_pluim::callout::{Callout, CalloutAt};
use bevy_pluim::card::Card;
use bevy_pluim::collapsible_card::{CollapsibleCard, FoldEdge};
use bevy_pluim::color_palette::ColorPalette;
use bevy_pluim::color_palette_combo::ColorPaletteCombo;
use bevy_pluim::color_push_button::ColorPushButton;
use bevy_pluim::divider::Divider;
use bevy_pluim::ellipsis_label::EllipsisLabel;
use bevy_pluim::filter_chips::ChipRefs;
use bevy_pluim::filter_combo::FilterCombo;
use bevy_pluim::float::Float;
use bevy_pluim::icon_button::{IconButton, IconButtonSize};
use bevy_pluim::icon_button::{ToggleState, Tone};
use bevy_pluim::kbd::Kbd;
use bevy_pluim::label::Label;
use bevy_pluim::light_dark_toggle::LightDarkToggle;
use bevy_pluim::line_badge::LineBadge;
use bevy_pluim::link::Link;
use bevy_pluim::list::CornerStyle;
use bevy_pluim::list::List;
use bevy_pluim::modal::Modal;
use bevy_pluim::numeric_stepper::{NumericStepper, Value};
use bevy_pluim::panel::Panel;
use bevy_pluim::pill::Pill;
use bevy_pluim::progress_bar::{Progress, ProgressBar};
use bevy_pluim::push_button::ButtonSize;
use bevy_pluim::push_button::{PushButton, PushButtonRefs};
use bevy_pluim::scroll_area::ScrollArea;
use bevy_pluim::select::{Item, Selection};
use bevy_pluim::setting_row::SettingRow;
use bevy_pluim::slider::Slider;
use bevy_pluim::spinner::Spinner;
use bevy_pluim::text_field::{TextField, TextFieldError};
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS, Theme, ThemeMode};
use bevy_pluim::theme_editor::ThemeEditor;
use bevy_pluim::toast::{Toast, ToastTone};
use bevy_pluim::toolbar::{Tool, Toolbar, ToolbarStyle};
use bevy_pluim::tooltip::TooltipPopup;
use bevy_pluim::virtual_list::{RowHeight, VirtualList};

#[test]
fn toggling_theme_light_dark_reaches_a_themed_widget() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let card = app
        .world_mut()
        .spawn((Node::default(), Card, ChildOf(root)))
        .id();

    app.update();

    assert_eq!(
        card_background(&app, card),
        DEFAULT_LIGHT_THEME_COLORS.background_primary
    );

    toggle_theme(&mut app);
    app.update();

    assert_eq!(
        card_background(&app, card),
        DEFAULT_DARK_THEME_COLORS.background_primary
    );

    toggle_theme(&mut app);
    app.update();

    assert_eq!(
        card_background(&app, card),
        DEFAULT_LIGHT_THEME_COLORS.background_primary
    );
}

fn card_background(app: &App, entity: Entity) -> Color {
    app.world()
        .entity(entity)
        .get::<BackgroundColor>()
        .unwrap()
        .0
}

#[test]
fn changing_the_theme_fonts_restyles_the_text_of_widgets() {
    let body = bevy::asset::uuid_handle!("6f2b1c1e-3b0a-4f43-9d0e-0a3c5a1b7e01");
    let display = bevy::asset::uuid_handle!("6f2b1c1e-3b0a-4f43-9d0e-0a3c5a1b7e02");
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let button = app
        .world_mut()
        .spawn((PushButton::from_label("Go"), ChildOf(root)))
        .id();
    let regular = app
        .world_mut()
        .spawn((Label::regular("Regular"), ChildOf(root)))
        .id();
    let header = app
        .world_mut()
        .spawn((Label::header("Header"), ChildOf(root)))
        .id();
    app.update();
    app.update();

    {
        let mut theme = app.world_mut().get_resource_mut::<Theme>().unwrap();
        theme.body_font = body.clone();
        theme.display_font = display.clone();
        theme.font_size_secondary = 20.0;
        theme.font_size_title = 30.0;
    }
    app.update();
    app.update();

    let font_of = |app: &App, entity: Entity| {
        let font = app.world().entity(entity).get::<TextFont>().unwrap();
        (font.font.clone(), font.font_size)
    };
    let button_label = app
        .world()
        .entity(button)
        .get::<PushButtonRefs>()
        .unwrap()
        .label();
    assert_eq!(
        font_of(&app, button_label),
        (body.clone().into(), FontSize::Rem(1.0))
    );
    assert_eq!(font_of(&app, regular), (body.into(), FontSize::Rem(1.0)));
    assert_eq!(font_of(&app, header), (display.into(), FontSize::Rem(1.5)));
}

/// Counts, once per frame, the entities whose `TextFont` was written since the last frame:
/// Bevy lays the text, and so the whole tree, out again for every one of them.
#[derive(Resource, Default)]
struct FontWrites(usize);

fn count_font_writes(changed: Query<(), Changed<TextFont>>, mut writes: ResMut<FontWrites>) {
    writes.0 += changed.iter().count();
}

fn app_counting_font_writes() -> App {
    let mut app = headless_app();
    app.init_resource::<FontWrites>();
    app.add_systems(Last, count_font_writes);
    app
}

fn font_writes_of_a_restyle(app: &mut App, change: impl FnOnce(&mut Theme)) -> usize {
    settle(app);
    app.world_mut().get_resource_mut::<FontWrites>().unwrap().0 = 0;
    let mut theme = app.world_mut().get_resource_mut::<Theme>().unwrap();
    theme.set_changed();
    change(&mut theme);
    settle(app);
    app.world().get_resource::<FontWrites>().unwrap().0
}

#[test]
fn restyling_filter_chips_with_an_unchanged_font_writes_no_text_font() {
    let mut app = app_counting_font_writes();
    spawn_chips(&mut app, three_chips());
    assert_eq!(font_writes_of_a_restyle(&mut app, |_| ()), 0);
}

#[test]
fn restyling_filter_chips_with_a_changed_font_still_writes_it() {
    let mut app = app_counting_font_writes();
    spawn_chips(&mut app, three_chips());
    let writes = font_writes_of_a_restyle(&mut app, |theme| theme.font_size_chip += 2.0);
    assert!(writes >= 3, "every chip label takes the new size: {writes}");
}

#[test]
fn hovering_a_filter_chip_writes_no_text_font() {
    let mut app = app_counting_font_writes();
    let (_, chips) = spawn_chips(&mut app, three_chips());
    let view = chip_views(&app, chips)[1];
    settle(&mut app);
    app.world_mut().get_resource_mut::<FontWrites>().unwrap().0 = 0;
    let label = app.world().get::<ChipRefs>(view).unwrap().label();
    let resting = app.world().get::<TextColor>(label).unwrap().0;
    app.world_mut().entity_mut(view).insert(Hovered(true));
    run_restyle_schedules(&mut app);
    assert!(is_hovered(&app, view));
    assert_ne!(app.world().get::<TextColor>(label).unwrap().0, resting);
    assert_eq!(app.world().get_resource::<FontWrites>().unwrap().0, 0);
}

#[test]
fn restyling_segments_tabs_and_toggle_options_with_an_unchanged_font_writes_no_text_font() {
    let mut app = app_counting_font_writes();
    spawn_segmented_control(&mut app);
    spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["One", "Two"].map(Item::new)),
    );
    app.world_mut().spawn(LightDarkToggle);
    assert_eq!(font_writes_of_a_restyle(&mut app, |_| ()), 0);
}

#[test]
fn restyling_segments_tabs_and_toggle_options_with_a_changed_font_still_writes_it() {
    let mut app = app_counting_font_writes();
    spawn_segmented_control(&mut app);
    spawn_tab_bar(
        &mut app,
        Selection::builder()
            .one()
            .build_with_items(["One", "Two"].map(Item::new)),
    );
    app.world_mut().spawn(LightDarkToggle);
    let writes = font_writes_of_a_restyle(&mut app, |theme| {
        theme.body_font = bevy::asset::uuid_handle!("7a10b3c4-5d6e-4f70-8a91-b2c3d4e5f607");
    });
    assert!(writes >= 8, "every label takes the new font: {writes}");
}

fn spawn_text_widgets(app: &mut App) {
    let root = app.world_mut().spawn(Node::default()).id();
    let items = || ["a", "b"].map(Item::new);
    let world = app.world_mut();
    let list_source = world
        .spawn(Selection::builder().one().build_with_items(items()))
        .id();
    let combo_source = world
        .spawn(Selection::builder().one().build_with_items(items()))
        .id();
    world.spawn((List, Selection::reference(list_source), ChildOf(root)));
    world.spawn((
        FilterCombo::default(),
        Selection::reference(combo_source),
        ChildOf(root),
    ));
    world.spawn((
        Slider::new(2.0, 0.0, 10.0)
            .unwrap()
            .with_format(|v| format!("{v}")),
        ChildOf(root),
    ));
    world.spawn((
        NumericStepper::default(),
        Value::new_u8(1, 0, 3, 1).unwrap(),
        ChildOf(root),
    ));
    world.spawn((TextField::new("x"), ChildOf(root)));
    world.spawn((Kbd::new("Esc"), ChildOf(root)));
    world.spawn((PushButton::from_label("Go"), ChildOf(root)));
    world.spawn((Link::new("link"), ChildOf(root)));
    world.spawn((Toast::new("Saved"), ChildOf(root)));
    world.spawn((
        Toast::new("Failed").with_tone(ToastTone::Problem),
        ChildOf(root),
    ));
    world.spawn((Label::regular("Label"), ChildOf(root)));
    world.spawn((EllipsisLabel::new(Label::regular("Label")), ChildOf(root)));
    world.spawn((Pill::new("running"), ChildOf(root)));
    world.spawn((SettingRow::new("Theme", "Light or dark"), ChildOf(root)));
    world.spawn((Label::overline("Overline"), ChildOf(root)));
    world.spawn((
        IconButton::new(Handle::default(), "Trains", IconButtonSize::Regular),
        Badge::count(3),
        ChildOf(root),
    ));
    spawn_gallery(app);
    settle(app);
}

#[test]
fn restyling_text_widgets_with_an_unchanged_font_writes_no_text_font() {
    let mut app = app_counting_font_writes();
    spawn_text_widgets(&mut app);
    assert_eq!(font_writes_of_a_restyle(&mut app, |_| ()), 0);
}

#[test]
fn restyling_text_widgets_with_a_color_only_change_writes_no_text_font() {
    let mut app = app_counting_font_writes();
    spawn_text_widgets(&mut app);
    let writes = font_writes_of_a_restyle(&mut app, |theme| {
        theme.set_mode(ThemeMode::Dark);
    });
    assert_eq!(writes, 0);
}

#[test]
fn restyling_text_widgets_with_a_changed_font_still_writes_it() {
    let mut app = app_counting_font_writes();
    spawn_text_widgets(&mut app);
    let writes = font_writes_of_a_restyle(&mut app, |theme| {
        theme.body_font = bevy::asset::uuid_handle!("7a10b3c4-5d6e-4f70-8a91-b2c3d4e5f607");
    });
    // The badge and the five gallery cards are among them.
    assert!(
        writes >= 16,
        "every kind of text takes the new font: {writes}"
    );
}

#[derive(Resource, Default)]
struct SpacingWrites(usize);

fn count_spacing_writes(
    changed: Query<(), Changed<LetterSpacing>>,
    mut writes: ResMut<SpacingWrites>,
) {
    writes.0 += changed.iter().count();
}

#[test]
fn restyling_text_widgets_writes_no_letter_spacing() {
    let mut app = headless_app();
    app.init_resource::<SpacingWrites>();
    app.add_systems(Last, count_spacing_writes);
    spawn_text_widgets(&mut app);
    app.world_mut()
        .get_resource_mut::<SpacingWrites>()
        .unwrap()
        .0 = 0;
    for change in [
        |_: &mut Theme| (),
        |theme: &mut Theme| theme.set_mode(ThemeMode::Dark),
        |theme: &mut Theme| theme.font_size_overline += 2.0,
    ] {
        let mut theme = app.world_mut().get_resource_mut::<Theme>().unwrap();
        theme.set_changed();
        change(&mut theme);
        settle(&mut app);
    }
    assert_eq!(app.world().get_resource::<SpacingWrites>().unwrap().0, 0);
}

#[derive(Resource, Default)]
struct ColorWrites(usize);

fn count_color_writes(changed: Query<(), Changed<TextColor>>, mut writes: ResMut<ColorWrites>) {
    writes.0 += changed.iter().count();
}

fn app_counting_text_writes() -> App {
    let mut app = app_counting_font_writes();
    app.init_resource::<ColorWrites>();
    app.add_systems(Last, count_color_writes);
    app
}

fn color_writes_of_a_restyle(app: &mut App, change: impl FnOnce(&mut Theme)) -> usize {
    settle(app);
    app.world_mut().get_resource_mut::<ColorWrites>().unwrap().0 = 0;
    let mut theme = app.world_mut().get_resource_mut::<Theme>().unwrap();
    theme.set_changed();
    change(&mut theme);
    settle(app);
    app.world().get_resource::<ColorWrites>().unwrap().0
}

fn spawn_hinted_toolbar(app: &mut App) -> Entity {
    let root = app.world_mut().spawn(Node::default()).id();
    let items = [
        Tool::new(Handle::default(), "Rail").with_key_hint("1"),
        Tool::new(Handle::default(), "Signal"),
    ];
    let toolbar = app
        .world_mut()
        .spawn((
            Toolbar::new(ToolbarStyle::Filled),
            Selection::builder()
                .one()
                .build_with_items(items.map(|data| Item { data })),
            ChildOf(root),
        ))
        .id();
    settle(app);
    toolbar
}

#[test]
fn restyling_a_toolbar_with_an_unchanged_theme_writes_no_text_font_or_color() {
    let mut app = app_counting_text_writes();
    spawn_hinted_toolbar(&mut app);
    assert_eq!(font_writes_of_a_restyle(&mut app, |_| ()), 0);
    assert_eq!(color_writes_of_a_restyle(&mut app, |_| ()), 0);
}

#[test]
fn restyling_a_toolbar_with_a_color_only_change_writes_no_text_font() {
    let mut app = app_counting_text_writes();
    spawn_hinted_toolbar(&mut app);
    let writes = font_writes_of_a_restyle(&mut app, |theme| theme.set_mode(ThemeMode::Dark));
    assert_eq!(writes, 0);
}

#[test]
fn restyling_a_toolbar_with_a_changed_font_still_writes_it_to_label_and_hint() {
    let mut app = app_counting_text_writes();
    spawn_hinted_toolbar(&mut app);
    let writes = font_writes_of_a_restyle(&mut app, |theme| {
        theme.body_font = bevy::asset::uuid_handle!("7a10b3c4-5d6e-4f70-8a91-b2c3d4e5f607");
    });
    assert!(writes >= 3, "label and hint take the new font: {writes}");
}

#[test]
fn restyling_text_widgets_with_an_unchanged_theme_writes_no_text_color() {
    let mut app = app_counting_text_writes();
    spawn_text_widgets(&mut app);
    assert_eq!(color_writes_of_a_restyle(&mut app, |_| ()), 0);
}

#[test]
fn restyling_text_widgets_with_a_font_only_change_writes_no_text_color() {
    let mut app = app_counting_text_writes();
    spawn_text_widgets(&mut app);
    let writes = color_writes_of_a_restyle(&mut app, |theme| theme.font_size_body += 2.0);
    assert_eq!(writes, 0);
}

#[test]
fn restyling_text_widgets_with_a_changed_color_still_writes_it() {
    let mut app = app_counting_text_writes();
    spawn_text_widgets(&mut app);
    let writes = color_writes_of_a_restyle(&mut app, |theme| theme.set_mode(ThemeMode::Dark));
    assert!(writes >= 8, "the text takes the new colors: {writes}");
}

fn showing_tooltip_text(app: &mut App, button: Entity) -> Entity {
    app.world_mut().entity_mut(button).insert(Hovered(true));
    for _ in 0..6 {
        tick(app);
    }
    let world = app.world_mut();
    let mut query = world.query_filtered::<&Children, With<TooltipPopup>>();
    let children: Vec<Entity> = query
        .iter(world)
        .flat_map(RelationshipTarget::iter)
        .collect();
    children
        .into_iter()
        .find(|c| world.get::<Text>(*c).is_some())
        .unwrap()
}

#[test]
fn restyling_a_showing_tooltip_popup_writes_text_font_only_for_a_font_change() {
    let (mut app, button) = tooltip_app();
    // `tick` runs only `Update`, so the counter runs there too.
    app.init_resource::<FontWrites>();
    app.add_systems(Update, count_font_writes);
    let text = showing_tooltip_text(&mut app, button);
    for _ in 0..4 {
        tick(&mut app);
    }

    app.world_mut().get_resource_mut::<FontWrites>().unwrap().0 = 0;
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(ThemeMode::Dark);
    tick(&mut app);
    tick(&mut app);
    assert_eq!(app.world().get_resource::<FontWrites>().unwrap().0, 0);

    let size = app.world().get::<TextFont>(text).unwrap().font_size;
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .font_size_small += 4.0;
    tick(&mut app);
    tick(&mut app);
    assert_ne!(app.world().get::<TextFont>(text).unwrap().font_size, size);
    assert!(app.world().get_resource::<FontWrites>().unwrap().0 >= 1);
}

#[test]
fn restyling_a_showing_tooltip_popup_writes_text_color_only_for_a_color_change() {
    let (mut app, button) = tooltip_app();
    // `tick` runs only `Update`, so the counter runs there too.
    app.init_resource::<ColorWrites>();
    app.add_systems(Update, count_color_writes);
    let text = showing_tooltip_text(&mut app, button);
    for _ in 0..4 {
        tick(&mut app);
    }

    app.world_mut().get_resource_mut::<ColorWrites>().unwrap().0 = 0;
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .font_size_small += 4.0;
    tick(&mut app);
    tick(&mut app);
    assert_eq!(app.world().get_resource::<ColorWrites>().unwrap().0, 0);

    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .set_mode(ThemeMode::Dark);
    tick(&mut app);
    tick(&mut app);
    let dark = app
        .world()
        .get_resource::<Theme>()
        .unwrap()
        .colors()
        .text_primary;
    assert_eq!(app.world().get::<TextColor>(text).unwrap().0, dark);
    assert!(app.world().get_resource::<ColorWrites>().unwrap().0 >= 1);
}

fn spawn_boxed_widgets(app: &mut App) {
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    spawn_text_widgets(app);
    spawn_segmented_control(app);
    spawn_tab_bar(
        app,
        Selection::builder()
            .one()
            .build_with_items(["One", "Two"].map(Item::new)),
    );
    spawn_chips(app, three_chips());
    spawn_hinted_toolbar(app);
    spawn_combo(app);
    let world = app.world_mut();
    let root = world.spawn(Node::default()).id();
    let labels = || ["a", "b"].map(Item::new);
    for style in [CornerStyle::Tabs, CornerStyle::Separated, CornerStyle::None] {
        world.spawn((
            List,
            style,
            Selection::builder().one().build_with_items(labels()),
            ChildOf(root),
        ));
    }
    world.spawn((
        VirtualList::new(RowHeight::new(28.0).unwrap()),
        Selection::builder().one().build_with_items(labels()),
        ChildOf(root),
    ));
    world.spawn((
        ColorPalette,
        Selection::builder()
            .one()
            .build_with_items([Color::WHITE, Color::BLACK].map(|data| Item { data })),
        ChildOf(root),
    ));
    world.spawn((
        ColorPaletteCombo,
        Selection::builder()
            .one()
            .build_with_items([Color::WHITE, Color::BLACK].map(|data| Item { data })),
        ChildOf(root),
    ));
    world.spawn((ColorPushButton::new(RED), ChildOf(root)));
    world.spawn((Card, ChildOf(root)));
    world.spawn((CollapsibleCard::new(FoldEdge::Top), ChildOf(root)));
    world.spawn((Float, ChildOf(root)));
    world.spawn((ScrollArea, ChildOf(root)));
    world.spawn((
        Panel::new("Trains").with_close_icon(Handle::default()),
        ChildOf(root),
    ));
    world.spawn(Modal::new(Panel::new("Stops")));
    world.spawn((Callout::new("Here"), CalloutAt(Vec2::ZERO)));
    world.spawn((LineBadge::new("12", RED), ChildOf(root)));
    world.spawn((Divider::horizontal(), ChildOf(root)));
    world.spawn((ProgressBar::new("Loading"), ChildOf(root)));
    world.spawn((ProgressBar::new("Saving"), Progress::Unknown, ChildOf(root)));
    world.spawn((Spinner::new("Loading"), ChildOf(root)));
    world.spawn((LightDarkToggle, ChildOf(root)));
    world.spawn((
        BreadCrumbs,
        Selection::builder()
            .one_or_more()
            .build_with_items(labels()),
        ChildOf(root),
    ));
    world.spawn((
        IconButton::new(Handle::default(), "Alerts", IconButtonSize::Regular)
            .with_tone(Tone::Warning),
        ToggleState(true),
        ChildOf(root),
    ));
    world.spawn((
        PushButton::from_label("Small"),
        ButtonSize::Compact,
        ChildOf(root),
    ));
    world.spawn((ThemeEditor, ChildOf(root)));
    world.spawn((
        TextField::new(""),
        TextFieldError::new("Enter a name"),
        ChildOf(root),
    ));
    settle(app);
}

#[test]
fn restyling_widgets_with_an_unchanged_theme_marks_no_node_changed() {
    let mut app = headless_app();
    app.init_resource::<NodeWrites>();
    app.add_systems(Last, record_node_writes);
    spawn_boxed_widgets(&mut app);
    settle(&mut app);
    let writes = node_writes(&mut app, |app| {
        app.world_mut()
            .get_resource_mut::<Theme>()
            .unwrap()
            .set_changed();
        settle(app);
    });
    let names: Vec<_> = writes
        .iter()
        .map(|&e| (e, app.world().get::<Name>(e)))
        .collect();
    assert!(writes.is_empty(), "nodes written again: {names:#?}");
}

fn app_keeping_a_red_clear_color() -> App {
    let mut app = headless_app();
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .drives_clear_color = false;
    app.insert_resource(ClearColor(RED));
    app
}

#[test]
fn a_theme_that_does_not_drive_the_clear_color_leaves_it_alone() {
    let mut app = app_keeping_a_red_clear_color();

    app.update();
    assert_eq!(app.world().get_resource::<ClearColor>().unwrap().0, RED);

    toggle_theme(&mut app);
    app.update();
    assert_eq!(app.world().get_resource::<ClearColor>().unwrap().0, RED);
}

#[test]
fn turning_on_the_clear_color_drive_writes_the_current_color() {
    let mut app = app_keeping_a_red_clear_color();
    app.update();

    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .drives_clear_color = true;
    app.update();

    let background = app
        .world()
        .get_resource::<Theme>()
        .unwrap()
        .colors()
        .background_primary;
    assert_eq!(
        app.world().get_resource::<ClearColor>().unwrap().0,
        background
    );
}
