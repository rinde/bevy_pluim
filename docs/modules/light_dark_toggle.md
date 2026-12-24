# `light_dark_toggle.rs`

`LightDarkToggle`: a Light / System / Dark switch driving the `ThemePreference` resource.

Read this before changing `src/light_dark_toggle.rs`. When the module's behavior changes, update this file in the same PR.

Cross-cutting design: [keyboard focus and navigation](../design/keyboard-focus.md).

## Behavior

- A Light / System / Dark track of three `LightDarkOption` `Button`s, styled from the `segmented_*` slots. Each has a drawn 16 px icon and a label; no app assets.
- A `LightDarkLabels` component beside it replaces the option labels (`light`, `system`, `dark`) and the toggle's accessible `name` ("Theme"), on screen and for a screen reader. Inserting a new one is followed; removing it brings the English texts back.
- One tab stop, at the current preference; arrows, Home and End move and pick (`RovingGroup::marked_radio()`).
- The `OptionIndicator` ([indicator](indicator.md)) slides to the preference, also when it changes elsewhere. An option's `TextFont` is written only on a difference.
- The app only spawns it: it inserts the `ThemePreference` resource (`Light`, `System` by default, `Dark`) when missing, and an option's `Activate` sets it. An app may set it itself, before or after the toggle. Without a toggle nothing inserts it, and the systems do not run.
- The preference sets `Theme::set_mode` and the primary window's `window_theme` (`Some` when fixed, `None` for `System`). `System` before the system theme is known is light.
- `InteractionDisabled` goes on the widget: it is passed on to every option, also one added later, so no click, tap or key picks and there is no tab stop. The app can still set `ThemePreference`, and the indicator follows. An entry can also be disabled by itself, and stays so ([disabled widgets](../design/keyboard-focus.md#disabled-widgets)).
- Touch: a tap picks, a finger that slides off picks nothing, no hover look stays, and the roving stop follows the tap.
- Accessibility: `Role::RadioGroup` labeled "Theme" (or `LightDarkLabels::name`); each option a `Role::RadioButton`, `toggled` while it is the preference.
- It owns these fields of its `Node`, also when the app brings the `Node`: `padding`, `column_gap` and `align_items`. A value the app gave one at spawn is kept; every other field is the app's.
- Look when disabled (see [disabled](disabled.md#look)): a disabled option has `text_disabled` text and icon and no hover look; the indicator stays behind the selected one.

## Following the operating system

- `SystemTheme` (`Option<ThemeMode>`) is read once from the primary window, then follows `WindowThemeChanged` messages of the primary window only (`track_system_theme`, `PreUpdate`, also while the preference is fixed, as far as the platform reports it).
- winit reports a forced `window_theme` back as the window's theme. So a window spawned with one, or given one before it was read, is marked `PresetWindowTheme` and not read.
- Messages of other windows, or with no primary window, are ignored. A new primary window is read once like the first; the known theme stays until then.

## Tests

- `a_light_dark_toggle_shows_the_apps_labels_and_follows_their_change_and_removal`.
- `a_replacement_primary_window_with_a_preset_theme_is_not_taken_for_the_system_theme`, `a_replacement_primary_window_given_the_fixed_theme_before_it_is_read_is_not_taken_for_the_system_theme`, `theme_messages_of_a_secondary_window_do_not_change_the_system_theme`, `a_fixed_preference_ignores_theme_messages_of_every_window`, `theme_messages_are_ignored_without_a_primary_window_and_a_replacement_is_followed`.
- `light_dark_toggle_click_sets_preference.ron`, `light_dark_toggle_keyboard_selects.ron`, `light_dark_toggle_touch.ron`.
