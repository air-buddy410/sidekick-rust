# Sidekick (Rust)

A Rust rewrite of [Sidekick](https://github.com/air-buddy410/sidekick): hand heavy, rerunnable jobs from one Mac
(host) to worker Macs, with slots, a queue and fallback to the host.

Status: v1. The core CLI (`run`, `claim`, `release`, `switch`, `check`, `status`), the wave B system commands
(`tools`, `files`, `doctor`, `ssh-test`, `find-cable`, `find-vpn`, `remount`, `config set`, `awake`, `health`,
`stats`, `app push`), the wave C1 commands (`board`, `usage`, `quota`, `clean`, `telegram`), the wave C2a
commands (`auto`, `mcp`, `web url`, `update`), wave C2b `watch` (web page, LaunchAgent) and wave C2c's
built-in login web server (hidden `web-serve`, port of `web/server.rb`) live in `rust/`, with the same
config, state files and JSON as bash Sidekick 1.4.5. Not yet ported: the macOS app. See `rust/DECISIONS.md`
for scope and differences.

## Build

    cd rust && cargo build --release

## Test

    cd rust
    cargo test                       # unit tests
    rust-anything spec check .       # the spec cases in spec/cases
    /bin/bash tests/compat/cli.sh    # the bash Sidekick harness, run against target/release/sidekick
