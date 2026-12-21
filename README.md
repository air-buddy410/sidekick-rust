# Sidekick (Rust)

Sidekick hands heavy, rerunnable jobs from one Mac (host) to worker Macs, with slots, a queue and fallback to the host. This repository is the Rust version of Sidekick: one native macOS bundle with the menu bar app, the CLI and both web pages (static board and login), with the same config (`~/.sidekick/config.json`), state files and JSON as Sidekick 1.4.5.

It requires macOS 14 or later and runs without Swift or Ruby.

## What is inside

- **CLI** (`rust/`): `run`, `claim`, `release`, `switch`, `check`, `status`, `tools`, `files`, `doctor`, `ssh-test`, `find-cable`, `find-vpn`, `remount`, `config set`, `awake`, `health`, `stats`, `app push`, `board`, `usage`, `quota`, `clean`, `telegram`, `auto`, `mcp`, `web url`, `update`, `watch` (web page, LaunchAgent) and `web-serve` (login web server).
- **macOS app** (`rust/app/`, AppKit through objc2, no Swift): menu bar item and panel, main window with Overview, History, Board, Quota, Workers, Tools, Settings and Setup, plus About and Update sheet.
- **Web**: static page and login server are served by the CLI in Rust; `server.rb` is not shipped.
- Notes on scope and differences live in `rust/DECISIONS.md`.

## Install

Release page: <https://github.com/air-buddy410/sidekick-rust/releases/latest> (`Sidekick-<V>.zip`, `Sidekick-<V>.dmg`, `SHA256SUMS` for the `v<V>` tag).

From the terminal (Rust 1.4.5, one bundle with the app, CLI and web server):

    V=1.4.5
    curl -fsSL -o /tmp/Sidekick-$V.zip https://github.com/air-buddy410/sidekick-rust/releases/download/v$V/Sidekick-$V.zip
    curl -fsSL -o /tmp/SHA256SUMS https://github.com/air-buddy410/sidekick-rust/releases/download/v$V/SHA256SUMS
    (cd /tmp && grep " Sidekick-$V.zip$" SHA256SUMS | shasum -a 256 -c -)
    ditto -x -k /tmp/Sidekick-$V.zip /tmp/sk-install
    rm -rf /Applications/Sidekick.app && ditto /tmp/sk-install/Sidekick.app /Applications/Sidekick.app
    ln -sf /Applications/Sidekick.app/Contents/Resources/sidekick ~/.local/bin/sidekick
    open /Applications/Sidekick.app

Or drag `Sidekick.app` from the `.dmg` to Applications. The first time, open the app and pick Host or Worker; the background report and login page are installed from the app (`sidekick watch install` in a shell). `sidekick update` follows this repository's releases.

## Build

    cd rust && cargo build --release   # the CLI (target/release/sidekick, `sidekick 1.4.5`); add --workspace for the app binary
    rust/app/build.sh                  # -> rust/app/build/Sidekick.app, signed ad hoc, selftest run

## Release

    rust/tools/release.sh [out-dir]    # -> Sidekick-<V>.zip, Sidekick-<V>.dmg, SHA256SUMS
    rust/tools/verify-sidekick.sh [Sidekick.app]   # bundle check: signature, versions, selftest, no Ruby/Python server

## Run the app

    open rust/app/build/Sidekick.app

    # another data folder and look (review):
    SIDEKICK_HOME=/tmp/sk rust/app/build/Sidekick.app/Contents/MacOS/Sidekick -appearance dark

## Test

    cd rust
    cargo test                       # CLI unit tests
    cargo test -p sidekick-app       # app unit tests
    app/build/Sidekick.app/Contents/MacOS/Sidekick --selftest   # bundle check, prints ok
    rust-anything spec check .       # spec cases in spec/cases
    /bin/bash tests/compat/cli.sh    # frozen 1.4.5 harness against target/release/sidekick
