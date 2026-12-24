//! Headless integration tests for `WidgetsPlugin`: a plain `App` built from
//! `MinimalPlugins`, with no window or GPU.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "tests may abort loudly"
)]

mod helpers;

mod badge;
mod breadcrumbs;
mod button;
mod checkbox;
mod collapsible_card;
mod color_palette;
mod color_palette_combo;
mod color_push_button;
mod combo;
mod confirm_dialog;
mod context_menu;
mod disabled;
mod disabled_look;
mod divider;
mod entity_counts;
mod examples;
mod filter_chips;
mod filter_combo;
mod focus;
mod gallery;
mod glyph_images;
mod icon;
mod icon_button;
mod indicator;
mod kbd;
mod label;
mod light_dark_toggle;
mod line_badge;
mod link;
mod list;
mod menu;
mod modal;
mod numeric_stepper;
mod panel;
mod pill;
mod plugin;
mod popover;
mod progress_bar;
mod push_button;
mod reveal;
mod scene;
mod scroll_area;
mod segmented_control;
mod select;
mod selection_picked;
mod setting_row;
mod slider;
mod spinner;
mod stack;
mod stepper_repeat;
mod switch;
mod tab_bar;
mod text_field;
mod theme;
mod theme_editor;
mod toast;
mod toolbar;
mod tooltip;
mod virtual_list;

#[path = "../../examples/hud/ui/mod.rs"]
mod hud_ui;

#[path = "../../examples/overview/ui/mod.rs"]
#[expect(dead_code, reason = "the example's own `main` is not run by the test")]
mod overview;
