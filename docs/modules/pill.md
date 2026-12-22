# `pill.rs`

`Pill`: a small uppercase status tag.

Read this before changing `src/pill.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `Pill::new(text).with_tone(PillTone)`: a small upper-case status tag. Tones `Neutral`, `Info`, `Warning` (waiting), `Problem`; the app picks.
- Immutable: insert a new value to change tone or text.
- Accessibility: `Role::Status` labeled with the text as given.

## Edge cases

- Empty text keeps the empty pill.
