# Sidekick (Rust)

A Rust rewrite of [Sidekick](https://github.com/air-buddy410/sidekick): hand heavy, rerunnable jobs from one Mac
(host) to worker Macs, with slots, a queue and fallback to the host.

Status: v1. The core CLI (`run`, `claim`, `release`, `switch`, `check`, `status`), the wave B system commands
(`tools`, `files`, `doctor`, `ssh-test`, `find-cable`, `find-vpn`, `remount`, `config set`, `awake`, `health`,
`stats`, `app push`), the wave C1 commands (`board`, `usage`, `quota`, `clean`, `telegram`), the wave C2a
commands (`auto`, `mcp`, `web url`, `update`), wave C2b `watch` (web page, LaunchAgent) and wave C2c's
built-in login web server (hidden `web-serve`, port of `web/server.rb`) live in `rust/`, with the same
config, state files and JSON as bash Sidekick 1.4.5. The macOS app (`rust/app`, AppKit through objc2, no
Swift) is being ported: wave D1 has the menu bar item and its status panel; the main window comes in D2. See
`rust/DECISIONS.md` for scope and differences.

## Build

    cd rust && cargo build --release   # the CLI (target/release/sidekick); add --workspace for the app binary

The app bundle (Rust only; `xcrun actool` for the icon catalog):

    rust/app/build.sh                  # → rust/app/build/Sidekick.app, signed ad hoc, selftest run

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
