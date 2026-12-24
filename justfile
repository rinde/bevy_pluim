# Common commands for bevy-pluim.
# Run `just` on its own to see this list.

set shell := ["bash", "-uc"]

# Use sccache when installed; a RUSTC_WRAPPER you set wins.
export RUSTC_WRAPPER := env_var_or_default("RUSTC_WRAPPER", `command -v sccache || true`)

# Stale: v0.4.0 targets Bevy 0.16. Bump to the release for the current Bevy.
BEVY_LINT_VERSION := "v0.4.0"
BEVY_LINT_TOOLCHAIN := "nightly-2025-06-26"

rust_version := `sed -nr 's/channel = "(.*)"/\1/p' rust-toolchain.toml`

_default:
    @just --list --unsorted

# Print the pinned Rust toolchain version (used by CI).
rust-version:
    echo '{{rust_version}}'

# Build the library, tests and examples.
build:
    cargo build --quiet --all-targets

# Type check without producing binaries.
check:
    cargo check --quiet --all-targets

# Run one of the examples, e.g. `just example overview`.
example NAME *ARGS:
    cargo run --example {{NAME}} -- {{ARGS}}

# Play every scenario of tests/ron in the gallery's real window, one by one,
# and exit non-zero, naming what failed, if any did. Needs a display; not part
# of `just ci`.
gallery-test:
    cargo run --quiet --example gallery -- --run-all

# Run the test suite, doc tests included, with one shuffle seed, as pull requests do.
test *ARGS:
    cargo nextest run --workspace --all-targets {{ARGS}}
    cargo test --quiet --workspace --doc

# Run the test suite with all four shuffle seeds, as pushes to `main` do.
test-all-seeds *ARGS:
    just test --ignore-default-filter {{ARGS}}

# Check formatting and run clippy at the project's settings.
lint: fmt-check
    cargo clippy --workspace --all-targets --locked --quiet -- -D warnings
    export RUSTDOCFLAGS="-D warnings"; cargo doc --workspace --no-deps --document-private-items

# Reformat everything.
fmt:
    cargo fmt --all

# Check formatting without changing anything.
fmt-check:
    cargo fmt --all --check

# Report dependencies that are declared but never used.
unused-deps:
    cargo machete --with-metadata

# Check Cargo.lock for security advisories, yanked crates and unknown sources (needs
# cargo-deny and the network). Not part of `just ci`: it can fail without a change here.
deny:
    cargo deny --locked check advisories sources

# Run Bevy's own linter, which catches mistakes clippy cannot see.
bevy-lint:
    # Keep out of `just ci`: each bevy_lint release targets one Bevy version.
    rustup toolchain install {{BEVY_LINT_TOOLCHAIN}} --component rustc-dev --component llvm-tools
    rustup run {{BEVY_LINT_TOOLCHAIN}} cargo install \
        --git https://github.com/TheBevyFlock/bevy_cli.git \
        --tag lint-{{BEVY_LINT_VERSION}} --locked bevy_lint
    bevy_lint --all-targets

# Check rendered scenarios; --save writes recordings to RECORD_DIR. Needs a GPU.
record $option="":
    @case "$option" in "") RECORD_CHECK_ONLY=1 cargo nextest run --test recorded_scenarios_gpu --features record --run-ignored all ;; --save) unset RECORD_CHECK_ONLY; cargo nextest run --test recorded_scenarios_gpu --features record --run-ignored all && echo "recordings are in ${RECORD_DIR:-target/recordings}/<scenario>/index.html" ;; *) echo "usage: just record [--save]" >&2; exit 2 ;; esac

# Compare a picture of every overview page with tests/pictures, drawn by the
# software GPU (lavapipe) as in CI, e.g. `just pictures tags`.
pictures *ARGS:
    WGPU_BACKEND=vulkan WGPU_ADAPTER_NAME=llvmpipe cargo nextest run --test overview_pictures_gpu --features record --run-ignored all --no-fail-fast {{ARGS}}

# Renew the pictures of the overview pages; look at what changed before committing.
pictures-update *ARGS:
    RIN_UPDATE_SNAPSHOTS=1 just pictures {{ARGS}}

# Benchmark CPU time and memory, e.g. `just bench -- --workload tooltips --size 5000`.
bench *ARGS:
    cargo run --release --example bench -- {{ARGS}}

# Run every benchmark workload briefly in a debug build, failing if one does.
bench-smoke:
    cargo run --quiet --example bench -- --size 20 --frames 12

# Check the dialogs crate for the iOS device and simulator targets (needs the
# targets from rust-toolchain.toml; a library check, so no Apple SDK is linked).
check-ios:
    cargo check --quiet -p bevy_pluim_dialogs --lib --target aarch64-apple-ios
    cargo check --quiet -p bevy_pluim_dialogs --lib --target aarch64-apple-ios-sim

# Run the dialogs example in the iOS Simulator (macOS with Xcode): build it,
# bundle it with `crates/bevy_pluim_dialogs/ios/Info.plist`, install it on
# DEVICE (a name or UDID; the first available iPhone by default), launch it
# and stream its log, where the answers appear. Ctrl-C stops the stream.
ios-dialogs DEVICE="":
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -p bevy_pluim_dialogs --example dialogs --target aarch64-apple-ios-sim
    app=target/aarch64-apple-ios-sim/debug/examples/Dialogs.app
    mkdir -p "$app"
    cp target/aarch64-apple-ios-sim/debug/examples/dialogs crates/bevy_pluim_dialogs/ios/Info.plist "$app/"
    codesign --sign - --force "$app"
    device="{{DEVICE}}"
    if [ -z "$device" ]; then
        device=$(xcrun simctl list devices available | grep -m1 -oE 'iPhone[^(]*\(([0-9A-F-]{36})\)' | grep -oE '[0-9A-F-]{36}')
    fi
    xcrun simctl bootstatus "$device" -b >/dev/null
    open -a Simulator
    xcrun simctl install "$device" "$app"
    xcrun simctl launch --terminate-running-process "$device" dev.pluim.dialogs
    xcrun simctl spawn "$device" log stream --style compact \
        --predicate 'process == "dialogs" AND senderImagePath ENDSWITH "/dialogs" AND NOT composedMessage BEGINSWITH "processing non"'

# Everything CI would run; the iOS check only on macOS hosts.
ci: lint test bench-smoke unused-deps
    @if [ "$(uname -s)" = Darwin ]; then just check-ios; fi

# Build and open the API documentation.
doc:
    cargo doc --no-deps --open

# Remove build artifacts.
clean:
    cargo clean
