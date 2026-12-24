# Development

The toolchain, the build and the dependencies. The commands are listed under
[Running things](../AGENTS.md#running-things) in `AGENTS.md`.

When the setup described here changes, update this file in the same PR.

## Toolchain and `just`

`rust-toolchain.toml` pins the compiler, and the `justfile` is the one place
commands are defined; every recipe is a plain `cargo` call you can read out
of it. You need `just` and, for `unused-deps`, `cargo-machete` and, for `deny`,
`cargo-deny`.
`sccache` is optional: when it is on the `PATH` the `justfile` exports it as
`RUSTC_WRAPPER`, so a fresh worktree gets its dependencies from the cache
instead of compiling Bevy again. A `RUSTC_WRAPPER` you set yourself wins, and
`RUSTC_WRAPPER= just test` builds without it. Plain `cargo` calls do not go
through the `justfile` and so do not use it.

## Builds and their output

**The first build is slow.** Bevy takes many minutes to compile from cold;
dependencies are built with `opt-level = 3` even in dev (see `Cargo.toml`) so
the examples are usable, which makes that first build slower still. Later
builds only recompile this crate. Prefer `just test` over running examples in
a loop, and note that examples need a display.

**Dependencies have no debuginfo** (`debug = false` in
`[profile.dev.package."*"]`), so a test or example binary is far smaller and a
slot's `target/debug` fits a cloud container's disk; this crate keeps its
own. The first build after that setting landed rebuilds every dependency, once
per `target/`. To debug into a dependency, turn it back on for one invocation:
`cargo --config 'profile.dev.package."*".debug=true' test ...` (that rebuilds
the dependencies again, and again when you drop the flag).

**Keep output short.** Build and test logs fill an agent's context fast, so
ask for the part you need:

- Run one test by name, not the whole suite: `just test NAME` (the name is a
  filter passed to `cargo nextest`), or `cargo test -q --test headless NAME`.
  Run the full `just test` once, before you call it done.
- Use quiet output (`cargo test -q`, `cargo build -q`) and cut what comes back:
  `... 2>&1 | tail -n 50`, or `... 2>&1 | grep -E 'FAILED|error|panicked'` to
  see only what broke.
- Read large files in parts (an offset and a line limit, or `sed -n '120,200p'`)
  after finding the place with `grep -n`.

`just bevy-lint` exists but is deliberately **not** part of `just ci`: it
needs a pinned nightly and trails Bevy releases.

## Bevy features

The library depends on `bevy` with `default-features = false` and the features
`ui_api`, `scene`, `picking`, `bevy_ui_widgets`, `bevy_clipboard` (`TextField`
reads a paste) and `bevy_render` (the icons it draws use
`bevy::render::render_resource` image types), so it forces neither audio, 3D / PBR, glTF nor a windowing backend on a downstream app (#696). The
application chooses the rest: the platform and renderer features (`bevy_winit`,
`bevy_ui_render`, `default_font`, ..), most simply Bevy's `ui` profile or
`default`. The examples and tests get Bevy's default features, `bevy_ui_debug`
and `debug` from `[dev-dependencies]` only. Adding a `use bevy::..` of a module
behind another feature means adding that feature to `[dependencies]`; check
with `cargo check --lib --locked` (dev dependencies are not unified into it) and
with a downstream fixture that sets `default-features = false`:
`cargo tree -e normal` must show no `bevy_audio`, `bevy_pbr`, `bevy_gltf` or
`bevy_winit` (541 packages with Bevy's defaults before, 427 after).

## The scenario tester dependency

`bevy_stagecraft` (`github.com/rinde/bevy_stagecraft`) is a public
`[dev-dependencies]` git dependency pinned to a revision in `Cargo.toml`; it
drives scripted pointer and keyboard scenarios against the widgets
(`tests/scenarios/`, see [Writing a scenario](testing.md#writing-a-scenario)).

- **Bumping it** means changing `rev` in `Cargo.toml` and `Cargo.lock`
  together (`cargo update -p bevy_stagecraft`); `--locked` in CI fails if
  they disagree. The repository is public, so no credentials are needed.

## Claude Code on the web

`.claude/hooks/session-start.sh`, registered in `.claude/settings.json` under
`SessionStart`, prepares a fresh cloud container: it installs the pinned
toolchain with `clippy` and `rustfmt`, `just` and
`cargo-machete` at pinned versions, the Bevy system headers
`.github/workflows/ci.yml` also installs,
then fetches the dependencies (including the public scenario tester above) and
warms the build cache with `cargo build --all-targets` so the first real
build isn't a cold Bevy compile. It is a no-op unless `CLAUDE_CODE_REMOTE=true`
or run with `--force`, and is idempotent, with progress on stderr.
Repository hooks run in single-repository cloud sessions; Claude's project
threads and sessions with multiple repositories do not load them (see
[cloud hook limitations](https://code.claude.com/docs/en/cloud-environments#limitations-in-cloud-sessions)).
`.claude/settings.json` also sets the auto-compact window to 200k tokens for
Sonnet 5.5 and Opus 5.5 (`modelSettings.<model>.autoCompactWindow`).
