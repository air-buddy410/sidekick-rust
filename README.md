# Sidekick (Rust)

A Rust rewrite of [Sidekick](https://github.com/air-buddy410/sidekick): hand heavy, rerunnable jobs from one Mac
(host) to worker Macs, with slots, a queue and fallback to the host.

Status: v1 (work in progress). The core CLI lives in `rust/`. Not yet ported: quota, tools, files, board, health,
clean, watch, telegram, update, awake, stats, mcp and the macOS app. See `rust/DECISIONS.md` for scope.

## Build

    cd rust && cargo build --release
