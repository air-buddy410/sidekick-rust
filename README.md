# Sidekick (Rust)

A Rust rewrite of [Sidekick](https://github.com/air-buddy410/sidekick): hand heavy, rerunnable jobs from one Mac
(host) to worker Macs, with slots, a queue and fallback to the host.

Status: v1. The core CLI lives in `rust/`: `run`, `claim`, `release`, `switch`, `check`, `status`, with the same
config, state files and JSON as bash Sidekick 1.3.6. Not yet ported: `tools files board usage quota health clean
watch telegram update awake stats mcp doctor ssh-test find-cable find-vpn remount config app` and the macOS app.
See `rust/DECISIONS.md` for scope and differences.

## Build

    cd rust && cargo build --release

## Test

    cd rust
    cargo test                       # unit tests
    rust-anything spec check .       # the spec cases in spec/cases
    /bin/bash tests/compat/cli.sh    # the bash Sidekick harness, run against target/release/sidekick
