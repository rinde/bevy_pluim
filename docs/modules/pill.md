# `pill.rs`

`Pill`: a small uppercase status tag.

Read this before changing `src/pill.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Pill::new(text).with_tone(PillTone)`: a small upper-case status tag. Tones `Neutral`, `Info`, `Warning` (waiting), `Problem`; the app picks.
- Immutable: insert a new value to change tone or text.
- Accessibility: `Role::Status` labeled with the text as given.
- It owns these fields of its `Node`, also when the app brings the `Node`: `padding`, `border_radius`, `justify_content`, `align_items` and `flex_shrink`. A value the app gave one at spawn is kept; every other field is the app's.

## Edge cases

- Empty text keeps the empty pill.
