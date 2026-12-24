# Working on bevy-pluim

Guidance for coding agents. This file is the index: it holds the rules
that apply to every change and points to the detail, which lives in
`docs/`. If a doc and the code disagree, the code wins and the doc gets
fixed.

## What this is

A reusable Bevy UI widget library built on Bevy's native `Node` UI: buttons,
lists, combos, popovers, menus, context menus, scroll areas, tabs, breadcrumbs, color palettes, a slider and a
numeric stepper, all themed from one `Theme` resource. It is used by nopjes,
but it is a library in its own right.

**No application or game state.** The crate takes Bevy types only, so its
widgets can be exercised without an application behind them. Anything that
knows what a picked item *means* belongs in the application that uses the
widget, not here.

## Core beliefs

1. **The repo is the source of truth.** If it is not in the code or the docs,
   do not assume it. Read before you act.
2. **Read before write.** Read the module you are changing, its
   `docs/modules/<module>.md` and a sibling widget before adding anything;
   match what is already there.
3. **Small, verifiable changes.** One PR does one thing.
4. **Docs stay in sync.** When behavior changes, update the doc of the
   module you changed (`docs/modules/<module>.md`, or the `docs/design/`,
   conventions, testing or examples doc it concerns) in the same PR. Change
   this file only when a module, doc, convention or command is added, removed
   or changes; it stays an index of one line per module. A stale doc is worse than none.
5. **No gold-plating.** Implement what is asked; no abstractions, config or
   features "just in case".
6. **Explicit over implicit.** Name things clearly and let the type system
   carry the meaning.

## Issues and coordination

Work is tracked in GitHub issues. Issues ready for implementation use the
`ready for agent` label. When working on an issue, follow its title and
description; ask for clarification if its scope is genuinely ambiguous.
Changes should be made through pull requests.

When asked to file tickets, follow [`docs/filing-tickets.md`](docs/filing-tickets.md):
file all of them first, then add the dependencies, and only when that is done
for the whole set mark them `ready for agent`.

Run `just ci` to check what CI checks: lint, tests, benchmark smoke, unused dependencies.

## Where to find what

Read only what the task needs: the row of the module you touch tells you
which doc to open, and each doc links on to the design notes it relies on.

| Read | When |
| --- | --- |
| `docs/modules/<module>.md` | before changing `src/<module>.rs`: its behavior, edge cases, tests and bench workloads |
| [`docs/conventions.md`](docs/conventions.md) | before applying or bending a rule under [Conventions](#conventions), or adding one |
| [`docs/development.md`](docs/development.md) | toolchain, builds, debuginfo, Bevy features, bumping the scenario tester, cloud setup |
| [`docs/design/pointer-and-buttons.md`](docs/design/pointer-and-buttons.md) | pointer and touch input, `MouseEvent`, `Hovered`, `UiRoot`, how buttons activate |
| [`docs/design/keyboard-focus.md`](docs/design/keyboard-focus.md) | tab stops, the focus ring, arrow keys in composite widgets, directional navigation, hidden nodes |
| [`docs/design/lists-and-selection.md`](docs/design/lists-and-selection.md) | `ListBox` and `Selection`, custom item views, shared selections and items |
| [`docs/design/popups.md`](docs/design/popups.md) | combo popups and popovers: focus, opening and closing, placement, why a `Float` stays in its window |
| [`docs/design/scrolling.md`](docs/design/scrolling.md) | scroll areas: wheel, finger pan, clamping, focus-ring room, scroll-into-view |
| [`docs/examples.md`](docs/examples.md) | the examples, building trees with `bsn!`, the scenario gallery |
| [`docs/testing.md`](docs/testing.md) | test targets, headless tests, writing a scenario, determinism, recording |
| [`docs/scenario-files.md`](docs/scenario-files.md) | the `tests/ron/` format and checks, and what each `WidgetsSetup` screen holds |
| [`docs/filing-tickets.md`](docs/filing-tickets.md) | before filing issues: what a ticket holds, dependencies, when to mark it ready |
| [`docs/benchmarks.md`](docs/benchmarks.md) | the `bench` example, its workloads and recorded numbers |

### Modules

**Foundation**

- [`lib.rs`](docs/modules/lib.md): `WidgetsPlugin` (the one plugin an app adds), `UiRoot` and the crate-private `MouseEvent`.
- [`theme.rs`](docs/modules/theme.md): `Theme`: light and dark `ThemeColors`, fonts, type scale, radii and shadows.
- [`theme_editor.rs`](docs/modules/theme_editor.md): `ThemeEditor`: a card that edits the `Theme` in use while the widgets follow.
- [`tailwind.rs`](docs/modules/tailwind.md): The 242 Tailwind colors and `color_name`.
- [`focus.rs`](docs/modules/focus.md): Crate-private keyboard focus: tab stops, roving groups, the focus ring, hidden-state tracking and the accessibility sync helpers.
- [`glyph_images.rs`](docs/modules/glyph_images.md): Crate-private per-app cache of the images the library draws.
- [`disabled.rs`](docs/modules/disabled.md): Crate-private: ends the press of a disabled widget, passes a composite widget's `InteractionDisabled` on to its item buttons, and what draws a disabled entry.
- [`step_range.rs`](docs/modules/step_range.md): Crate-private bounds and step that `Slider` and a float `Value` snap and step within.

**Selection and lists**

- [`select.rs`](docs/modules/select.md): The selection model: `Selection`, items (`Item<T>`, `ItemOf`, `ItemsRef`), `ItemsChanged` and view reconciliation.
- [`list.rs`](docs/modules/list.md): `List`: a `ListBox` of item views over a `Selection`, with layouts, corner styles, notes and custom views.
- [`virtual_list.rs`](docs/modules/virtual_list.md): `VirtualList`: many thousands of rows, of one height or item and header rows, rendering only those in view.
- [`stack.rs`](docs/modules/stack.md): `Stack`: shows the one `StackItem` child that matches a selection, building children lazily.
- [`breadcrumbs.rs`](docs/modules/breadcrumbs.md): `BreadCrumbs`: a trail of `Link`s for a `OneOrMore` selection; a click trims the selection.

**Popups**

- [`combo.rs`](docs/modules/combo.md): `Combo`: a button that opens a `List` in a popup.
- [`filter_combo.rs`](docs/modules/filter_combo.md): `FilterCombo`: a `Combo` whose popup has a search box that filters the options.
- [`popup.rs`](docs/modules/popup.md): Crate-private controller of the combo popups and the popover.
- [`popover.rs`](docs/modules/popover.md): `Popover`: a popup beside an anchor node that holds the app's own contents.
- [`menu.rs`](docs/modules/menu.md): `Menu`: a list of actions in a popover, one entry per `Item<MenuEntry>`.
- [`context_menu.rs`](docs/modules/context_menu.md): `ContextMenu`: opens a `Menu` on a secondary click, long press or the menu key.
- [`float.rs`](docs/modules/float.md): `Float`: the viewport-placed popup layer, and the helpers that keep popups inside the window.
- [`tooltip.rs`](docs/modules/tooltip.md): `Tooltip`: a popup shown on a resting pointer, a long press or keyboard focus.
- [`toast.rs`](docs/modules/toast.md): `Toast`: a short-lived message at the bottom of its parent, with an optional action.
- [`callout.rs`](docs/modules/callout.md): `Callout`: a short text pinned to a screen point.

**Buttons and inputs**

- [`button.rs`](docs/modules/button.md): Crate-private state, marker restyle and accessibility shared by the button widgets.
- [`primary_press.rs`](docs/modules/primary_press.md): Crate-private guard that lets only a primary button or a finger drive Bevy's headless buttons, sliders and scroll bars.
- [`push_button.rs`](docs/modules/push_button.md): `PushButton`: a label and optional icon; the reference widget to copy.
- [`icon_button.rs`](docs/modules/icon_button.md): `IconButton`: an icon-only button with sizes, tones and an optional toggle state.
- [`link.rs`](docs/modules/link.md): `Link`: clickable text, a button with `Role::Link`.
- [`color_push_button.rs`](docs/modules/color_push_button.md): `ColorPushButton`: a button showing a color square.
- [`checkbox.rs`](docs/modules/checkbox.md): `Checkbox`: a box with a label, on or off, over Bevy's headless checkbox.
- [`switch.rs`](docs/modules/switch.md): `Switch`: a track with a sliding thumb for an on/off setting, over Bevy's headless checkbox.
- [`numeric_stepper.rs`](docs/modules/numeric_stepper.md): `NumericStepper` and its validated `Value`: buttons, arrow keys, drag to scrub and typing.
- [`slider.rs`](docs/modules/slider.md): `Slider`: a themed horizontal range control over Bevy's headless slider.
- [`text_field.rs`](docs/modules/text_field.md): `TextField`: a text input of one line or several with change and commit events; `TextFieldError` for a wrong value.

**Composite pickers**

- [`segmented_control.rs`](docs/modules/segmented_control.md): `SegmentedControl`: a track of segments that picks one item, with optional icons.
- [`tab_bar.rs`](docs/modules/tab_bar.md): `TabBar`: Bevy's tab list over a selection of `Item<String>`.
- [`light_dark_toggle.rs`](docs/modules/light_dark_toggle.md): `LightDarkToggle`: a Light / System / Dark switch driving the `ThemePreference` resource.
- [`indicator.rs`](docs/modules/indicator.md): Crate-private sliding highlight behind the selected item of a track (segmented control, tab bar, light-dark toggle).
- [`filter_chips.rs`](docs/modules/filter_chips.md): `FilterChips`: a wrapping row of pill chips that picks one `Item<Chip>`.
- [`gallery.rs`](docs/modules/gallery.md): `Gallery`: picture cards, grouped or in a flat grid, that pick one item or act.
- [`toolbar.rs`](docs/modules/toolbar.md): `Toolbar`: a row of tool buttons over `Item<Tool>`, filled or underlined.
- [`color_palette.rs`](docs/modules/color_palette.md): `ColorPalette`: a grid of color swatches over a selection of `Item<Color>`.
- [`color_palette_combo.rs`](docs/modules/color_palette_combo.md): `ColorPaletteCombo`: a `ColorPalette` in a combo-style popup, with an optional labeled default entry.

**Containers and display**

- [`scroll_area.rs`](docs/modules/scroll_area.md): `ScrollArea`: scrolling contents with themed scroll bars, wheel, finger pan with fling and scroll-into-view.
- [`card.rs`](docs/modules/card.md): `Card`: themed background, border, radius and shadow; the smallest theming example.
- [`collapsible_card.rs`](docs/modules/collapsible_card.md): `CollapsibleCard`: a card whose body folds, animated, under a header that stays.
- [`panel.rs`](docs/modules/panel.md): `Panel`: a card with a header, optional close button, strip, scrolling body and footer.
- [`modal.rs`](docs/modules/modal.md): `Modal`: a `Panel` over a dimmed backdrop that keeps pointer, touch and focus to itself.
- [`confirm_dialog.rs`](docs/modules/confirm_dialog.md): `ConfirmDialog`: a `Modal` with a title, a text and two buttons that sends one yes or no answer.
- [`setting_row.rs`](docs/modules/setting_row.md): `SettingRow` and `SettingRows`: a title, description and control slot, divided rows.
- [`label.rs`](docs/modules/label.md): `Label`: themed text in the styles of the type scale.
- [`ellipsis_label.rs`](docs/modules/ellipsis_label.md): `EllipsisLabel`: a `Label` on one line that ends in an ellipsis where it does not fit.
- [`kbd.rs`](docs/modules/kbd.md): `Kbd`: a display-only key cap.
- [`pill.rs`](docs/modules/pill.md): `Pill`: a small uppercase status tag.
- [`progress_bar.rs`](docs/modules/progress_bar.md): `ProgressBar`: a track with a fill for how far a task is, also of unknown length.
- [`line_badge.rs`](docs/modules/line_badge.md): `LineBadge`: short text on a circle or pill in an app-given color.
- [`badge.rs`](docs/modules/badge.md): `Badge`: a count or warning pill in the corner of a button.
- [`icon.rs`](docs/modules/icon.md): `Icon`: an app-provided image tinted with a theme role.
- [`reveal.rs`](docs/modules/reveal.md): `RevealGroup` and `RevealControl`: controls that fade in while pointer, tap or focus is in their group.
- [`divider.rs`](docs/modules/divider.md): `Divider`: a 1 px horizontal or vertical rule.
- [`spinner.rs`](docs/modules/spinner.md): `Spinner`: a turning ring that shows something is busy.

**Dialogs (a separate crate)**

- [`crates/bevy_pluim_dialogs`](docs/modules/dialogs.md): `bevy_pluim_dialogs`: native file pickers and a Yes/No question as futures. Independent of `bevy_pluim`.

### Examples and tests

- Examples (`just example NAME`, need a window): `overview` (every widget; a new widget or
  variant goes on its page), `hud`, `bench` (headless CPU and memory benchmark) and `gallery`
  (plays the scenario files). See [`docs/examples.md`](docs/examples.md).
- Tests: `tests/headless/` (one module per widget), `tests/readme.rs` (the README's widget
  list), scripted scenarios (`tests/scenarios/`, `tests/ron/*.ron`), GPU-only recordings and
  GPU-only pictures of the overview pages (`tests/pictures/`). See [`docs/testing.md`](docs/testing.md).

## Conventions

One to three lines per rule; reasons, exceptions and tests are in
[`docs/conventions.md`](docs/conventions.md). A new convention follows the same split: the rule
here, the rest there or in the `docs/design/` file on its subject.

- **`sync_accessibility` systems look at what changed.** Filter by `Changed` and write only on
  a difference ([why](docs/conventions.md#sync_accessibility-systems-look-at-what-changed)).
- **Nothing that runs every frame walks the whole world**: only what is on screen. No
  `Changed<Item<T>>` filters; use a `VirtualList` for long lists
  ([more](docs/conventions.md#nothing-that-runs-every-frame-walks-the-whole-world)).
- **Deferred construction decides at run time.** A hook tests for existing parts inside the
  queued command, never while queuing it
  ([why](docs/conventions.md#deferred-construction-decides-at-run-time)).
- **One `Plugin` per widget**, added in `WidgetsPlugin::build`; apps add only `WidgetsPlugin`.
- **Widgets observe `MouseEvent`, not raw pointer events.** The exceptions are the producer in
  `lib.rs` and guards that hold back a Bevy headless observer (`list.rs`, `tab_bar.rs`,
  `primary_press.rs`, `focus.rs`); add no others
  ([more](docs/design/pointer-and-buttons.md#mouse-events)).
- **Styling comes from `Res<Theme>`** through a `theme_*` system, which takes its entities from
  `theme::one_or_all`; a restyle writes only what differs, and a theme change keeps the hover and
  press look ([how](docs/conventions.md#styling-comes-from-restheme)).
- **Every widget works with touch**. A hover look asks `MouseEvent::hovered()`, false for a
  finger, never whether the pointer is a touch ([touch](docs/design/pointer-and-buttons.md#touch-793-795)). Each
  interactive gallery group has a `*_touch*.ron` scenario ([testing](docs/testing.md#writing-a-scenario)).
- **A long press on a `Tooltip` node cancels its press**, so pick on `Activate`: a pick on
  `Released` is not covered ([more](docs/design/pointer-and-buttons.md#touch-793-795)).
- **No on-screen keyboard**: a text input takes the focus, the app raises any soft keyboard
  ([more](docs/conventions.md#no-on-screen-keyboard)).
- **Corner radius is `Node::border_radius`**, not a component
  ([more](docs/conventions.md#corner-radius-is-a-node-field)).
- **No hard-coded colors outside `theme.rs` and `tailwind.rs`**; add a `ThemeColors` slot.
- **Setup lives in component hooks and `#[require(…)]`**: `on_add` once, `on_insert` to re-run
  ([more](docs/conventions.md#setup-lives-in-component-hooks-and-require)).
- **A `Node` field a widget cannot do without** is also set by a hook or theme system; other
  fields keep the app's value ([more](docs/conventions.md#a-node-field-a-widget-cannot-do-without)).
- **Public widget components, their state and `Theme` derive `Reflect`**; add a new one to
  `tests/reflection.rs` ([more](docs/conventions.md#public-types-derive-reflect)).
- **Insert-time configuration is immutable; refs are read-only**: change a button by inserting a
  new value ([which](docs/conventions.md#insert-time-configuration-is-immutable-refs-are-read-only)).
- **Input is owned by the app, derived state by the widget**; nothing hands out
  `&mut ItemValues` ([more](docs/conventions.md#input-is-owned-by-the-app-derived-state-by-the-widget)).
- **Configuration is immutable; live state is not** (`Value`, `SliderValue`, `EditableText`)
  ([more](docs/conventions.md#configuration-is-immutable-live-state-is-not)).
- **Display widgets are configured by replacement**, not through `&mut`
  ([which](docs/conventions.md#display-widgets-are-configured-by-replacement)).
- **State is an immutable component**; a transition inserts a new value
  (`ComboState`, `Selection`).
- **A view's relationships are private and read-only** (`item()`, `owner()`), built only by
  its widget ([which](docs/conventions.md#a-views-relationships-are-private-and-read-only)).
- **Composite widgets keep their children in a refs component** instead of searching
  `Children` ([examples](docs/conventions.md#composite-widgets-keep-their-children-in-a-refs-component)).
- **Selections can be shared via `Selection::Ref`**: react to changes of your own entity and
  of the referenced one ([more](docs/conventions.md#selections-can-be-shared-via-selectionref)).
- **Lint groups are `deny`** (`clippy::all`, `pedantic`, `nursery`), so `just lint` is the bar;
  public `Result`s need `# Errors` ([allows](docs/conventions.md#lint-groups-are-deny)).
- **No panics in library code**: no `unwrap`, indexing or `single()`; `let .. else { return; }`
  and `error!` for misconfiguration ([more](docs/conventions.md#no-panics-in-library-code)).
- **Everything public is documented**: `///` on items, `//!` on modules and examples
  ([more](docs/conventions.md#everything-public-is-documented)).
- **`#[expect(…, reason = "…")]`, never `allow`.**
- `#[derive(Debug)]` on every public type, and `const fn` / `#[must_use]` where clippy asks.

### Comments

Default to none. Rationale and history go in the PR, the commit message or a test, not in the
source. Code and comments use American English (`color`, `behavior`, `center`, `canceled`).

- Add one only when the code can't say it, a maintainer would err without some history, or the
  code is deliberately weird; not when a type or name says it, even as a "why". Unsure? None.
- One line, two at most: imperative, the constraint, optionally the tempting edit that breaks it.
- Never: restated types, narrated branches or structure, design explainers, ticket IDs or
  provenance (`git blame` has it), or docs on small self-describing helpers. A required `///` is one line.
- A plain `//` or `///` line that passes is fine. Match the file's comment density.
- Apply this while writing; before a PR, check every comment the full diff adds, from earlier sessions too.

### Adding a widget

1. `src/my_widget.rs` with `MyWidgetPlugin` and the `MyWidget` component.
2. `#[require(…)]` for its default `Node` and `Name`; a hook for setup.
3. A `theme_my_widgets` system in the pattern of "Styling comes from `Res<Theme>`".
4. `MouseEvent` observers for hover and press.
5. `pub mod my_widget;` and `add_plugins(MyWidgetPlugin)` in `lib.rs`.
6. Its variants on a page of the `overview` example, its name in the README's
   list (`tests/readme.rs` checks it), a one-line row under
   [Modules](#modules) and a `docs/modules/my_widget.md` in the shape of the
   others.
7. A `WidgetsSetup` screen for the scenarios: a variant in
   `tests/widgets_setup/mod.rs`, added to the smoke test in
   `tests/scenarios/plugin.rs`, and its notes under the screens of
   [`docs/scenario-files.md`](docs/scenario-files.md).
8. A row in the table of `tests/headless/entity_counts.rs`, see
   [Entity counts](docs/testing.md#entity-counts).

## Running things

The `justfile` is the one place commands are defined. Toolchain, builds, Bevy features, the
scenario tester dependency and cloud setup: [`docs/development.md`](docs/development.md).

| Task | `just` | Plain cargo |
| --- | --- | --- |
| Format | `just fmt` | `cargo fmt --all` |
| Lint | `just lint` | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items` |
| Test (one shuffle seed) | `just test` | `cargo nextest run --workspace --all-targets` then `cargo test --workspace --doc` |
| Test (all shuffle seeds) | `just test-all-seeds` | `cargo test --workspace --all-targets` then `cargo test --workspace --doc` |
| Check dependencies for security advisories and crate sources | `just deny` | `cargo deny --locked check advisories sources`; not in `just ci`, CI runs it when `Cargo.lock` changes and weekly, see `deny.toml` |
| Run an example | `just example NAME` | `cargo run --example NAME` |
| Play every scenario in a real window | `just gallery-test` | `cargo run --example gallery -- --run-all` |
| Check the pictures of the overview pages | `just pictures` (`just pictures-update` to renew them) | Needs lavapipe, see [Pictures of the overview](docs/testing.md#pictures-of-the-overview) |
| Benchmark CPU and memory | `just bench -- --workload tooltips --size 5000` | `cargo run --release --example bench -- ...`, see `docs/benchmarks.md` |
| Check that every benchmark workload runs | `just bench-smoke` | `cargo run --example bench -- --size 20 --frames 12` |
| Check rendered scenarios | `just record` (`just record --save` to save recordings) | Needs a GPU, see [Recording the scenarios](docs/testing.md#recording-the-scenarios) |
| Run the dialogs example in the iOS Simulator | `just ios-dialogs ["iPhone 15"]` | macOS with Xcode, see [`docs/modules/dialogs.md`](docs/modules/dialogs.md#tests) |
| All of CI | `just ci` | lint, test, bench-smoke, `cargo machete --with-metadata` |

The first build takes many minutes. Keep output short: run one test (`just test NAME`), pipe
long logs through `tail` or `grep`, and run the full `just test` once before you are done.

## Testing

- unit tests go in a `#[cfg(test)] mod tests` next to the code; `select.rs`'s
  `SelectionValue` tests are the reference for pure-logic coverage;
- integration tests go in `tests/`, driving a headless `App`;
- name tests as sentences: `a_stack_shows_only_the_selected_child`.

Writing, replaying and recording headless tests and scenarios: [`docs/testing.md`](docs/testing.md) and
[`docs/scenario-files.md`](docs/scenario-files.md).

## Before you call it done

1. `just fmt`
2. `just lint`
3. `just test`
4. New behavior has a test, where the harness allows it; a change of the look includes the
   new [pictures of the overview](docs/testing.md#pictures-of-the-overview)
5. The `docs/` file of each module or design area you changed is updated;
   this file only if a module, doc, example, convention or command was added,
   removed or renamed
6. Every comment the full diff adds passes [Comments](#comments)
7. The work is on a PR, rebased onto `main` if needed
