# Conventions

The reasons, exceptions and tests behind the rules under
[Conventions](../AGENTS.md#conventions) in `AGENTS.md`. Read the section of the
rule you are about to apply or bend.

Pointer and touch input (`MouseEvent`, touch, long press) is in
[pointer and buttons](design/pointer-and-buttons.md).

When a rule or its reasons change, update this file in the same PR.

## `sync_accessibility` systems look at what changed

Bevy resets a node's role and
label in `UiSystems::PostLayout` through `DerefMut`, so `Changed<AccessibilityNode>` catches
every reset before `AccessibilitySync` runs. Gallery, filter chips, toolbar, segmented
control, tab bar, light-dark toggle, push button, icon button,
color push button and link therefore query only
`Or<(Changed<AccessibilityNode>, Changed<View>, ..)>` (a `ParamSet` holds the unfiltered
query for the rest); the selection widgets add the owners `StructureChanges::affected` names,
a `SegmentedControl` also `Added<Selected>`, removed `Selected` and changed `Item<String>`,
buttons removed `ToggleState`, the light-dark toggle a changed `ThemePreference`. `List` rows,
`ColorPalette` swatches and the three combos follow it too, finding the nodes of a changed item
through the item's `NoteViews` or `popup.rs`'s `ValueChanges`. The `sync_*`
helpers write only on a difference, so a system never marks its own nodes changed; an idle
frame writes none.

## Nothing that runs every frame walks the whole world

An app may hand a widget ten
thousand items, so a system that runs each frame touches what is on
screen, not every item: `VirtualList` looks at its pooled rows only, and finds an item by
index in `ItemValues`. Work over all items belongs to a change (`ItemsChanged`, a new
`Selection`) or a key press, not to the frame. A `Changed<Item<T>>` or `Added<Item<T>>`
filter walks every item; read edited items through `select::ChangedItems`. A `List` spawns a view per item, so use a
`VirtualList` for long lists.

## Deferred construction decides at run time

A hook that builds parts on first insert
(`PushButton`, `Link`, `IconButton`, `ColorPushButton`, `Panel`, `SettingRow`) never tests the world for its refs
while it queues the work: two inserts applied in one flush (`World::insert_batch`) both run
their hooks before either hook's commands, so both would build. The test for existing parts
sits inside the queued command or system, so one set of parts and observers is built and the
last insert's configuration wins (`two_inserts_of_a_panel_in_one_command_batch_*` in
`tests/headless/panel.rs`).

## One `Plugin` per widget

Each is registered in `WidgetsPlugin::build` in
`lib.rs`. Downstream apps add only `WidgetsPlugin`.

## Styling comes from `Res<Theme>`

Each widget has a `theme_*` system
taking `In<Option<Entity>>`: its hook runs it for the one new entity with
`run_system_cached_with(theme_x, Some(entity))`, and its plugin runs it for
all of them with `(|| None::<Entity>).pipe(theme_x).run_if(resource_changed::<Theme>)`.
`theme::one_or_all(&mut query, entity)` gives it the one entity or all of them. See
`card.rs` for the smallest example.
A restyle writes `TextFont` and `TextColor` only when the value differs
(`set_if_neq`, or a compare before assigning a field): every write marks
the text changed and Bevy lays the whole tree out again, so a color-only
theme change writes no `TextFont` and a font-only one no `TextColor`
(`restyling_text_widgets_*` in `tests/headless/theme.rs`). The same holds for `Node`:
borrowing a field from `Mut<Node>` marks it changed, so compare first, or edit a clone and
`set_if_neq` it, and never set one field from two restyle systems
(`restyling_widgets_with_an_unchanged_theme_marks_no_node_changed`; a new widget goes in
`spawn_boxed_widgets` there). A widget that owns only
some `TextFont` fields compares those before assigning. A new widget with
text follows the same rule.
A widget with an interaction state (hovered, pressed, selected) takes its
background from one function of that state (`look` in
`push_button.rs`, `item_background` in `list.rs`) that both its pointer
handler and its `theme_*` system call, so a theme change under a resting
pointer keeps the hover color. The state is read from `Hovered` (through
`HoverLock::hovered`, false during a stepper scrub) and `Pressed`, not tracked by hand; a `PushButton` with `NoDefaultHover` rests at
`background_primary` (`warning_background` with `Tone::Warning`) for its owner to color.

## No on-screen keyboard

Bevy has no API to show one on touch targets, so `TextField`, the `FilterCombo` search box and the stepper's editor take the focus on a tap but the app must raise any soft keyboard itself.

## Corner radius is a `Node` field

Since Bevy 0.18 `BorderRadius` is
`Node::border_radius`, not a component; set it on the node. Since Bevy 0.20
its corners are `CornerRadius`es and its constructors (`BorderRadius::all`,
`top`, ..) are not `const`, so a function that builds one cannot be either.

## No hard-coded colors

No hard-coded colors outside `theme.rs` and `tailwind.rs`. Add a slot
to `ThemeColors` (both default themes) rather than inlining a color.

## Setup lives in component hooks and `#[require(…)]`

`on_add` for
one-time setup (`Combo`), `on_insert` where re-inserting should re-run it (`PushButton`,
`Link`, `ColorPushButton`, `Card`, `Label`, `List`, `ScrollArea`, `Float`, `NumericStepper`, `ComboState`). Default `Node`
styling and a `Name` go in `#[require(…)]`.

## A `Node` field a widget cannot do without

Such a field is not left to `#[require(…)]`
alone, which is skipped when the app brings a `Node`: a hook or theme
system sets it too, and only such fields, leaving the rest (a default width,
say) to the app (`stack_in_column` in `lib.rs`, `theme_cards`). Padding, gaps and the
like are filled in only where the app left the field at its default, from `on_add`
(`fill_unset_node!` in `lib.rs`), so a value the app chose at spawn is kept.

## Public types derive `Reflect`

Public widget components, their state and `Theme` derive `Reflect`, with
`#[reflect(Component)]` (`#[reflect(Resource)]` for `Theme`), so the type
registry knows them by name (Bevy's `reflect_auto_register`). A field that
cannot be reflected gets `#[reflect(ignore)]` with a comment saying why.
`tests/reflection.rs` fails when a derive is dropped; add a new widget there.
The short type paths `Checkbox`, `Label`, `Popover`, `ScrollArea` and `Slider` are also Bevy's own, so a
lookup by short path is ambiguous for those five; use the full path
(`bevy_pluim::slider::Slider`).

## Insert-time configuration is immutable; refs are read-only

`PushButton`, `IconButton`,
`Link` and `ColorPushButton` are `#[component(immutable)]`: a live button is changed by building
or cloning a value, editing it outside the world and inserting it again, which updates the
children in place (no `Changed<..>` synchronization). `PushButtonRefs`, `IconButtonRefs` and `ColorSquareRef` are
immutable, queryable records with private fields and no public constructor; read them through
`PushButtonRefs::label()` / `icon()`, `IconButtonRefs::icon()` and `ColorSquareRef::entity()`.
`SettingRowRefs`, `SliderRefs` and `TextFieldRefs` are the same, and `ItemView` too but for
`ItemView::new`; `Icon` and `SettingRow` are immutable.
So are the child-refs records `ChipRefs`, `GalleryCardRefs`, `ToolbarButtonRefs` and `BadgeRef`
(read through `BadgeRef::entity()`).
`compile_fail` doctests on the types guard these.

## Input is owned by the app, derived state by the widget

`Item<T>::data` is edited in place; `ItemOf` is reparented through Bevy's relationship API; `ItemsRef` and `Stack` are immutable, so changing them means inserting a new value, which refreshes their consumers. Nothing hands out `&mut ItemValues`.

## Configuration is immutable; live state is not

`Slider`, `NumericStepper` and
`TextField` are `#[component(immutable)]`: their fields are read by the insert hook, and
changing a setting (range, format, names, icons, widths, placeholder, initial text) means
inserting a new component, which rebuilds the parts and syncs the accessibility node (the
stepper keeps its `ValueRef`, a `TextField` sets its text without a `TextFieldChange`). The
live data stays mutable where it already is: the stepper's `Value` / `UIntValue` (through
its validated operations, observed by `on_change`), Bevy's `SliderValue`, and the
`EditableText` of `TextFieldRefs::input`. A system never takes the three as `&mut` (a
`compile_fail` doctest on each guards it) and none syncs them with a per-frame `Changed`
query. A new configuration component follows the same split.

## Display widgets are configured by replacement

`Label`, `Kbd`, `Pill`, `Toast` and `Badge` are immutable components with public fields: construct or clone a value, edit it outside the world and insert it. A mutable query (`Query<&mut Pill>`) does not compile, so migrate such code to `commands.entity(e).insert(pill.clone().with_tone(..))` (read with `&Pill`). Live data such as `Item<T>::data` and `NumericStepper`'s `Value` is not configuration and stays outside this rule.

## State is an immutable component

A transition inserts a new value
(`ComboState`, `Selection`).

## A view's relationships are private and read-only

`Segment`, `TabBarTab`, `ChipView`, `GalleryCardView` and `ToolbarButton` (and `SegmentIndicator`, which has only the owner) are immutable components with private `item` and `owner` fields and public `item()` / `owner()` getters, built only by their widget (a `pub(crate)` `new`), so typed code can neither construct one nor change a live one (`compile_fail` doc tests on each). They stay `Reflect`, so scenarios and `WidgetsCheck` read the fields by the reflected paths `item` and `owner` (`the_item_and_owner_of_a_selection_view_are_read_by_getters_and_by_reflection`). The application-authored item data (`Chip`, `GalleryCard`, `Tool`, `Item<String>`) stays public and the app supplies meaningful accessible labels; the library has no non-empty-label type or validation.

## Composite widgets keep their children in a refs component

A composite widget reads its refs component (`PushButtonRefs`, `ComboRefs`,
`ScrollAreaRefs`, `ColorSquareRef`, `ValueRef`) instead of searching `Children`.

## Selections can be shared via `Selection::Ref`

A widget that displays a
selection must react when either its own entity or the referenced one
changes (see `selection_change` in `breadcrumbs.rs` or `list.rs`).

## Lint groups are `deny`

`clippy::all`, `pedantic` and `nursery` (and
`missing_const_for_fn`) fail the build, so `just lint` is the bar, not a
suggestion. The only allows are the Bevy-shaped ones documented in
`Cargo.toml`: `too_many_arguments`, `needless_pass_by_value` and
`type_complexity` (systems take many params, `In<_>` / `Res<_>` / `Trigger<_>`
by value, and nested `Query` types), plus `too_many_lines` and the numeric
cast lints, and one style allow for tests that is not Bevy-shaped,
`assert_is_empty` (`assert!(x.is_empty())` reads better in tests than
`assert_eq!(x, [] as [T; 0])`). `unused_crate_dependencies` stays off because it misfires per
example / test target; `cargo machete` (in `just ci`) checks dependencies
instead. Public functions returning `Result` need a `# Errors` section.

## No panics in library code

`unwrap_used`, `expect_used`, `panic`,
`todo`, `unimplemented`, `dbg_macro`, `print_stdout`, `print_stderr` and
`indexing_slicing` are denied in `Cargo.toml`, and `clippy.toml` bans the
panicking Bevy accessors (`Query::single(_mut)`, `World::resource(_mut)`).
A system or observer that cannot find what it needs uses
`let Ok(x) = query.get(e) else { return; };` (`continue` in a loop) and does
nothing; a misconfiguration worth reporting is logged with `error!`. The
`SelectionValue` methods return `None` for a change the variant does not
allow. Integration tests carry a file-level `#![expect(clippy::unwrap_used,
…, reason = "tests may abort loudly")]`.

## Everything public is documented

`missing_docs` and rustdoc's
`missing_crate_level_docs` are `deny`: every public item has a `///`
comment, every module (and each example) a `//!` header, and
`RUSTDOCFLAGS="-D warnings"` in `just lint` keeps intra-doc links honest. Say
what a thing is or does, not how it is implemented, in one line where the
name and type already say the rest (see [Comments](../AGENTS.md#comments)).

## `#[expect]`, never `allow`

`#[expect(…, reason = "…")]`, never `allow`. `allow_attributes` and
`allow_attributes_without_reason` are denied in `Cargo.toml`.

## `Debug`, `const fn` and `#[must_use]`

`#[derive(Debug)]` on every public type (`missing_debug_implementations`
warns), and `const fn` / `#[must_use]` where clippy asks.
