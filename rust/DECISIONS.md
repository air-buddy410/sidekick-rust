# Decisions — Sidekick Rust v1

Parity target: bash Sidekick 1.3.6 (`cli/sidekick`), the commands `run claim release switch check status`
and the config checks. Same state files, same JSON shapes, same messages and exit codes, so the macOS app
and the bash harness (`tests/compat/cli.sh`) can drive either CLI.

## Scope

1. **Not ported commands** (`tools files board usage quota health clean watch telegram update awake stats mcp
   doctor ssh-test find-cable find-vpn remount config app`): `sidekick: <cmd> is not ported to Rust yet (v1)`
   on stderr, exit 2, before the config is read.
2. **Worker role**: the bash role gate as is. `status` (metrics, `awake.json`, the host's
   `~/.sidekick/running.json`, else `caffeinate -i` jobs from `ps`) and `run` (runs locally, `pick: "local"`,
   no fallback) work on a worker; every other command exits 2 with `'<cmd>' needs role host`. Rejecting `run`
   would be new behavior with no gain: it is the same host-side code path.
3. **`run.vpnMaxMB` is ported**, not skipped: the size check (`rsync --dry-run --stats`, measured once), the
   pick-again for a vpn worker (U106, Q64), the no-queue rule for full vpn candidates (U97) and the 120 s send
   cap over vpn (`SIDEKICK_TIMEOUT`, else perl alarm). The harness has 15 checks on it and `run` is in scope.
4. **All `load_conf` checks are ported** (web, clean, quota, board, update, telegram keys too), not only the
   minimum: the harness checks them through `check`, and a config the bash CLI refuses must not run here.
5. **`version`** prints the crate version (`sidekick 1.0.0`), not 1.3.6: this is a different program.

## Differences from bash, on purpose

- `durationMs` and `waitMs` have millisecond resolution (bash: whole seconds, its own `shortcut:`).
- JSON strings escape every control character (bash `js` escaped only `\ " \n \t \r`; its `shortcut:` said a
  command with other control characters made that jobs.jsonl line invalid).
- `--pid` and `--exit` are written as JSON numbers (`007` was copied verbatim by bash: invalid JSON).
- The helper ssh calls (`sysctl`, `mkdir`, the running.json push) read `/dev/null`, so they never eat the
  stdin of a command run on the host. The job itself still runs with `ssh -n`, as in bash.
- `switch <w> off` tells the worker through a detached copy of itself (`sidekick switch-notify <w>`, an
  internal command not in the usage text): Rust cannot fork a subshell like bash `( ... ) &`.
- Signals: INT/TERM/HUP are counted (signal-hook) from the queue wait and from the job's start on, and
  handled at the same points as the bash traps (ticket removed + 130 while queued; worker job stopped,
  partial results pulled, copy cleaned, `interrupted` + 130). Before that a signal still kills the process.
- A job's output is copied to the terminal and `logs/<id>.log` by threads; after the command ends run waits
  at most 0.5 s for the rest of the output, so a background process that keeps the pipe open (bash: `tee` in
  a process substitution) does not hold run.

## Crates

- `serde_json` (`preserve_order`): config and state files; `preserve_order` keeps key order where a JSON
  object is copied through (`awake`, queue tickets, worker `jobs`), as `jq -c` did.
- `uuid` (v4): job ids (bash `uuidgen`).
- `signal-hook`: counting INT/TERM/HUP without `unsafe` handlers (the bash `trap`s).
- `libc`: `kill(pid, 0)` (lock and queue owners alive), `kill(pid, TERM)`, `access(W_OK)` (`[ -w ]`) and
  `localtime_r` (local time with its offset, bash `date +%z`); std has none of them. Each `unsafe` block is
  one call with a `SAFETY:` comment. `signal-hook` already depends on it.
- `md5` is the macOS `md5 -q -s` command, as in bash (one call per run; not worth a crate).

## Known gaps (from bash, kept)

- Two runs clearing the same stale lock at once can both win (bash `shortcut:`; needs a crashed run first).
- A job's grandchildren on the worker are not stopped on interrupt (no process groups via ssh on macOS).
- ssh exit 255 is logged as `interrupted` even when the command itself exited 255.
- `dataFreeBytes` is `null` when dataRoot is on the root volume (`/` never prefixes `<dataRoot>/` as `//`).
