# `panel.rs`

`Panel`: a card with a header, optional close button, strip, scrolling body and footer.

Read this before changing `src/panel.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- A `Card` 380 px wide: header (title, optional subtitle, optional close `IconButton`), strip, `Divider`, body in a `ScrollArea`, and a footer above a divider.
- It owns its `Node`'s `flex_direction` (column) and the [`Card`](card.md) fields `border` and `border_radius`. The 380 px width is a default: an app that brings its own `Node` chooses the width.
- The body grows with its content up to `max_body_height` (620) and then scrolls; only `max_height` on the area is needed.
- The app spawns contents into `PanelRefs` `strip()`, `body()`, `footer()`; an empty strip or footer is hidden.
- The close button triggers the `PanelClosed` entity event on the panel.
- `Panel` is immutable: insert a new one to change title, subtitle, close icon, `close_name` or maximum height. Parts update in place, app children stay, and `PanelClosed` still comes once per activation.
- `with_close_name` (default "Close") names the close button and its tooltip; `close_icon` decides whether it shows.
- `PanelRefs` also has `header()`, `title()`, `subtitle()`, `close()`, `scroll_area()`; only the widget builds it.
- `with_max_body_height(h)` returns `Result<Panel, PanelHeightError>`, rejecting non-finite and non-positive values without clamping; read it with `max_body_height()`. A bad `PanelTemplate` value in `bsn!` is a template error and builds no panel.
- Accessibility: a `Role::Group` `labeled_by` its title `Label`; the close button keeps its own name.

## Edge cases

- A scroll area clips to a rectangle, so with no footer the body's area gets a bottom margin of `panel_radius` to stay clear of the rounded corners (its `max_height` includes it).
- The body's `ScrollArea` node has `min_height: 0`, so in a panel limited from outside (a [`Modal`](modal.md)) it shrinks and scrolls.
- The body is `should_block_lower: false`, or the wheel would not reach the scroll contents.
- `sync_optional_sections` looks only at panels whose `Panel`, `PanelRefs` or section `Children` changed (all on a theme change).
- Two inserts in one command flush build one set of parts.

## Tests and benchmarks

- `inserting_a_panel_again_keeps_its_parts_content_and_one_close_notification`, `a_panels_close_button_is_named_close_unless_the_app_names_it`, `a_panel_scene_with_an_invalid_maximum_body_height_fails_to_build_and_spawns_no_panel`, `a_panel_body_grows_with_its_content_up_to_its_maximum_and_then_scrolls`, `a_panel_keeps_its_sections_and_corner_margin_across_theme_changes_and_quiet_frames`, `two_inserts_of_a_panel_in_one_command_batch_*`.
- `panel_body_stays_clear_of_rounded_corners.ron`, `panel_accessible_group.ron`.
- Workloads `panels-idle`, `panels-changing`.
