# Sidekick (Rust)

Repository: [air-buddy410/sidekick-rust](https://github.com/air-buddy410/sidekick-rust) — a Rust rewrite of
[Sidekick](https://github.com/air-buddy410/sidekick): hand heavy, rerunnable jobs from one Mac (host) to
worker Macs, with slots, a queue and fallback to the host.

Status: v1. The core CLI (`run`, `claim`, `release`, `switch`, `check`, `status`), the wave B system commands
(`tools`, `files`, `doctor`, `ssh-test`, `find-cable`, `find-vpn`, `remount`, `config set`, `awake`, `health`,
`stats`, `app push`), the wave C1 commands (`board`, `usage`, `quota`, `clean`, `telegram`), the wave C2a
commands (`auto`, `mcp`, `web url`, `update`), wave C2b `watch` (web page, LaunchAgent) and wave C2c's
built-in login web server (hidden `web-serve`, port of `web/server.rb`) live in `rust/`, with the same
config, state files and JSON as bash Sidekick 1.4.5. The macOS app (`rust/app`, AppKit through objc2, no
Swift) is being ported: wave D1 has the menu bar item and its status panel; the main window comes in D2. See
`rust/DECISIONS.md` for scope and differences.

## Install

Release page: <https://github.com/air-buddy410/sidekick-rust/releases/latest> (the `Sidekick-<V>.zip`,
`Sidekick-<V>.dmg` and `SHA256SUMS` assets for the `v<V>` tag). Sidekick 1.4.5 is the Rust CLI and app;
it requires macOS 14 or later and runs without Swift or Ruby at runtime.

## Build

    cd rust && cargo build --release   # the CLI (target/release/sidekick, `sidekick 1.4.5`); add --workspace for the app binary
    rust/app/build.sh                  # → rust/app/build/Sidekick.app, signed ad hoc, selftest run

The app bundle needs macOS 14 or later. Rust only (`xcrun actool` for the icon catalog), no Swift.

## Release

    rust/tools/release.sh [out-dir]    # → Sidekick-<V>.zip, Sidekick-<V>.dmg, SHA256SUMS (default rust/app/build/release)
    rust/tools/verify-sidekick.sh [Sidekick.app]   # local bundle check: signature, versions, selftest, no Ruby/Python server

Sidekick 1.4.5 runs without Swift or Ruby at runtime: the CLI, app and both web pages (static and login) are
Rust in the bundle, and `server.rb` is not shipped. Attach the three release files to the Git tag `v1.4.5` and
publish them on the release page.

## Run the app

    open rust/app/build/Sidekick.app
    # or with another data folder and look (review):
    SIDEKICK_HOME=/tmp/sk rust/app/build/Sidekick.app/Contents/MacOS/Sidekick -appearance dark

## Test

    cd rust
    cargo test                       # CLI unit tests
    cargo test -p sidekick-app       # app unit tests
    app/build/Sidekick.app/Contents/MacOS/Sidekick --selftest   # bundle check, prints ok
    rust-anything spec check .       # the spec cases in spec/cases
    /bin/bash tests/compat/cli.sh    # the bash Sidekick harness, run against target/release/sidekick
