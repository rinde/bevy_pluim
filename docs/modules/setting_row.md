# `setting_row.rs`

`SettingRow` and `SettingRows`: a title, description and control slot, divided rows.

Read this before changing `src/setting_row.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `SettingRow::new(title, description)`: a title (semibold, `font_size_body`) over a secondary description, a control slot on the right (12 px gap and vertical padding), then a `Divider`.
- The app spawns its control as a child of `SettingRowRefs::control_slot()` (also `title()`, `description()`, `divider()`).
- Immutable: insert a new `SettingRow` to change title and description; children and the app's control stay.
- Put rows in a `SettingRows` column, which hides the last row's divider.
- Both own their `Node`'s `flex_direction` (column), also when the app brings the `Node`; every other field is the app's.
- Accessibility: a `Role::Group` labeled with the title, with the description as `description`; an empty one sets none, so a `Tooltip` can describe the row.

## Edge cases

- `sync_dividers` looks only at new columns, columns whose `Children` changed and the parent of a row whose refs just arrived. Non-row children are skipped.
- Two inserts in one command flush build one set of parts ([deferred construction](../conventions.md#deferred-construction-decides-at-run-time)).

## Tests and benchmarks

- `inserting_a_setting_row_again_changes_its_text_and_keeps_its_control`, `two_inserts_of_*_in_one_command_batch_*`, `a_setting_row_without_a_description_leaves_it_to_a_tooltip`, `setting_row_accessible_group.ron`.
- Workloads `setting-rows-idle`, `setting-rows-changing`.
