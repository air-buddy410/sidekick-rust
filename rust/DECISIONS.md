# Decisions — Sidekick Rust v1

Parity target: bash Sidekick 1.4.5 (`cli/sidekick` at tag `v1.4.5`), the commands `run claim release switch
check status` and the config checks. Same state files, same JSON shapes, same messages and exit codes, so the
macOS app and the bash harness (`tests/compat/cli.sh`, `v14.sh`, `c1.sh`, copied from v1.4.5) can drive either CLI.

## Scope

1. **Not ported commands** (`watch update mcp auto web`): `sidekick: <cmd> is not ported to Rust yet (v1)` on
   stderr, exit 2, before the config is read. Wave C1 moved `board usage quota clean telegram` to Rust.
2. **Worker role**: the bash role gate as is. `status` (metrics, `awake.json`, the host's
   `~/.sidekick/running.json`, else `caffeinate -i` jobs from `ps`), `run` (runs locally, `pick: "local"`,
   no fallback), `board`, `usage` and `quota` work on a worker; `clean` and `telegram` exit 2 with `'<cmd>'
   needs role host`, and board actions (`answer|resume|close`) exit 2 with `board <a> runs on the host only`.
   Rejecting `run` would be new behavior with no gain: it is the same host-side code path.
3. **`run.vpnMaxMB` is ported**, not skipped: the size check (`rsync --dry-run --stats`, measured once), the
   pick-again for a vpn worker (U106, Q64), the no-queue rule for full vpn candidates (U97) and the 120 s send
   cap over vpn (`SIDEKICK_TIMEOUT`, else perl alarm). The harness has 15 checks on it and `run` is in scope.
4. **All `load_conf` checks are ported** (web, clean, quota, board, update, telegram keys too), not only the
   minimum: the harness checks them through `check`, and a config the bash CLI refuses must not run here.
5. **`version`** prints the crate version (`sidekick 1.0.0`), not 1.4.5: this is a different program.
6. **1.4 in `run`**: `run --auto` as the shims call it (U119, K36 Q72): `SIDEKICK_AUTO_REAL` (the real program,
   never passed on), `.sidekick-local` and outside dataRoot = the real program here with `SIDEKICK_AUTO=0`, no
   job line; `"auto":true` on the start line; never the host while a worker is up (queue 0 = exit 4
   `queue disabled`, too big for vpn = exit 1, failed send = exit 1, `queue expired` said on stderr). Every job
   gets `SIDEKICK_JOB=<id>` (host and worker). `prune` keeps the last 2000 lines and every line of the last 8
   days. `auto on|off|status` itself (the shims) is not ported.
7. **1.4 in `status`**: the metrics ssh is capped at 20 s (`cap 20`). The board copy it carries in bash
   (`bput`, `board-sent`) is not ported (the board is not in v1).

## Differences from bash, on purpose

- `durationMs` and `waitMs` have millisecond resolution (bash: whole seconds, its own `shortcut:`).
- JSON strings escape every control character (bash `js` escaped only `\ " \n \t \r`; its `shortcut:` said a
  command with other control characters made that jobs.jsonl line invalid).
- `--pid` and `--exit` are written as JSON numbers (`007` was copied verbatim by bash: invalid JSON).
- `claim --pid 0` is refused (`claim: pid 0 is not running`, exit 2): bash took it (`kill -0 0` signals its
  own group and succeeds), and a lock owned by pid 0 was never freed.
- The helper ssh calls (`sysctl`, `mkdir`, the running.json push) read `/dev/null`, so they never eat the
  stdin of a command run on the host. The job itself still runs with `ssh -n`, as in bash.
- `switch <w> off` tells the worker through a detached copy of itself (`sidekick switch-notify <w>`, an
  internal command not in the usage text): Rust cannot fork a subshell like bash `( ... ) &`.
- Signals: INT/TERM/HUP are counted (signal-hook) from the queue wait and from the job's start on, and
  handled at the same points as the bash traps (ticket removed + 130 while queued; worker job stopped,
  partial results pulled, copy cleaned, `interrupted` + 130). Before that a signal still kills the process.
- A job's output is copied to the terminal and `logs/<id>.log` by threads (bash `logcap`: the log stops at 50 MB
  and then keeps the last 1 MB of each stream after a marker line). A reader that goes away (`| head`) ends the
  copy and closes the pipe, so the command gets SIGPIPE as under bash. After the command ends run waits for the
  rest of its output for as long as it still flows (a slow reader gets every byte, and so does the log); only a
  pipe that a background process keeps open with nothing new for 0.5 s is left behind, so that process does
  not hold run. Bash does not wait for its copies at all: their output can come after run has exited.

## Crates

- `serde_json` (`preserve_order`): config and state files; `preserve_order` keeps key order where a JSON
  object is copied through (`awake`, queue tickets, worker `jobs`), as `jq -c` did.
- `uuid` (v4): job ids (bash `uuidgen`).
- `signal-hook`: counting INT/TERM/HUP without `unsafe` handlers (the bash `trap`s).
- `libc`: `kill(pid, 0)` (lock and queue owners alive), `kill(pid, TERM)`, `access(W_OK)` (`[ -w ]`) and
  `localtime_r` (local time with its offset, bash `date +%z`); std has none of them. Each `unsafe` block is
  one call with a `SAFETY:` comment. `signal-hook` already depends on it.
- `md5` is the macOS `md5 -q -s` command, as in bash (one call per run; not worth a crate).
- `heavy.exclude` names: "no control character" is `char::is_control` (Unicode Cc), which is what jq 1.8's
  `[:cntrl:]` matched on this Mac.

## Wave B: the system commands

The twelve system commands of bash 1.4.5 are ported with the same output, state files and exit codes:

- `tools [sync] [--json] [<worker>]` and `files [sync] [--json] [<worker>]`: the host/worker inventories are the
  same bash scripts (`INVENTORY`) run with `bash -c`, so exported functions and PATH behave as in bash.
  `files` validates every `~/<path>` entry before any worker is read, sends content over ssh stdin and keeps
  the old copy as `<file>.sidekick-bak` (mode 600, new file mode 600). `tools sync` reports what is left the
  same way and exits 1.
- `doctor [--json]` and `ssh-test <alias>`: the same check rows in the same order, `ok`/`warn`/`FAIL` text and
  one-line JSON, and the same `sshfix` texts (including the host's Tailscale address on the vpn path and
  `find-vpn <worker>` when a Host whose HostName does not resolve). `doctor` and `ssh-test` run before the
  config and role gate, as in bash.
- `find-cable <worker>`, `find-vpn <worker> [<ip|name>]`, `remount <worker>`: the same aliases, files
  (`state/cable/<worker>`, `~/.ssh/config` with a `.bak-sidekick` backup) and config update. Bash 1.4.5 has no
  `app push --all`; it is not added.
- `config set`: validates with the same `load_conf` checks, writes `config.json.baru`, backs the old file up to
  `config.json.bak`, then renames. It runs before the config and role gate.
- `awake [--json] | awake off | awake rule`: same rule line, `reason` values, push mark handling, two-cycle
  battery release, lid-closed `pmset sleepnow`, and the same two `sudo -n /usr/bin/pmset -a disablesleep 0|1`
  argv. `awake rule` works on a host; every other `awake` needs role worker.
- `health [<worker>...] [--json] | health updates <worker> | health settings <worker>`: the same HREAD over
  ssh (one round trip, no setting changed), the same BSD 9.4 document fields/warn list, text line and JSON
  shape. The reader runs sequentially per worker rather than in background jobs; output and state files are
  the same. Like bash, `health` and `stats` still check for `jq` on PATH before running.
- `stats [<worker>] [--json]`: same worker/day totals and the same U117 week (jobs paired by id, clipped to the
  last 7 days, live pid from `state/running`, heavy intervals merged and active groups counted to
  `lastHigh`), same key order, `SIDEKICK_STATS_NOW`, and English/Indonesian text.
- `app push <worker>`: copies `$SIDEKICK_APP` (default `/Applications/Sidekick.app`) with rsync, takes every
  slot through `claim --exclusive`, swaps the bundle keeping `Sidekick.app.old`, waits for the old app (15 s)
  and the new one (10 s), uses the `~/.sidekick/push` mark so the quit hook keeps `disablesleep`, releases the
  claim and refreshes `health <worker>`.

Deliberate small differences: JSON from `stats --json` is pretty-printed by serde_json (same keys and values
as jq); `health`/`stats`/`doctor` call `bash -c` for commands tests can replace with exported functions
(`pmset`, `defaults`, `tailscale`, `nc`, `ps`, …) so the v1.4.5 harness fakes keep working; `doctor`'s "config
files" row reuses the reachable connection instead of spawning `files --json` again; `config set` copies the
backup with `fs::copy` (permissions kept, backup mtime is the copy time).

## Wave C1: board, usage, quota, clean, telegram

The five data/operations commands of bash 1.4.5 are ported with the same output, state files, argv and exit codes:

- `board [--json]` and `board answer|resume|close <id> [--json]`: the nine sources (sidekick, hermes-kanban,
  orca, hermes-chat, claude-code, omp, codex, opencode, antigravity) run as hidden `sidekick board-adaptor
  <source>` children in their own process group with one shared timeout (`SIDEKICK_BOARD_TIMEOUT`, default 5 s;
  a hung source gets SIGTERM, then after 200 ms SIGKILL to its whole group and is reaped, reported
  `timed out after <n> s`). Its temp folder is unique mode 0700 and adaptor output files are 0600 from creation
  (SATURN C1 #2/#3). SQLite is read with `sqlite3 -json` and the
  same `mode=ro` / 0.2 s retry / `immutable=1` fallback as bash `sq`. JSON filtering, dedup, silence check,
  exclusions, sorting, machine summary from `status --json`, host `sessions` hints, actions (`hermes kanban`
  argv, `actions.jsonl` mode 600) and `board.bots` chat links follow the bash jq program. Board needs no `jq`
  binary (bash died without it); JSON key order is kept as bash produced it.
- `usage [--json]`: the same 9router query (read-only), JSON `{since, rows[{provider, model, requests, input,
  cached, output}]}` and text table (k/M format, `total` row, rendered with `column -t -s "\t"`).
- `quota [--json] [--keychain]` and `quota set openrouter`: same four sources, allow-listed fields, cache
  (`state/quota.json` on the host, `~/.sidekick/quota.json` on a worker, mode 600), `quota.minutes`,
  `quota.exclude`, `quota.lowPct`, `quota.keychain`, `quota.claudeConfigDir` hash and 429 `retryAt`. Tokens
  stay in memory and go to `curl -K -` / `security -i` on stdin only. Sources are read sequentially (bash
  started them in parallel); order, cache and output are the same. `--keychain` writes
  `quota.keychain=true` through the same validated `config set` path. No `jq` binary is required.
- `clean check|run [host|<worker>] [--json]` (and the internal `--auto`): the machine-side work is still the
  bash 1.4.5 `CLEAN_SH` script, embedded verbatim and run with `bash -s --` locally or over ssh (so the fake
  `mo`, `git`, `taskpolicy` and `sudo` harness behave as in bash); the driver, lock (`state/lock/clean`),
  claim/release for `run`, `state/clean/<machine>.json`, `--json` document, text row and outbox notice are
  Rust. Host busy and the `--auto` load check use `bash -c` for `sysctl` so exported test functions work.
- `telegram set|link|test`: token/chat from stdin to `security -i` and `config set`, `getMe`/`getUpdates`/
  `sendMessage` through `curl -K -` with the token only on stdin, private-chat selection, `telegram.lang` test
  text and one temp file removed afterwards. `telegram set` and `quota set openrouter` read one line without
  echo on a tty (termios ECHO off, restored on EOF, error and INT/TERM/HUP by a Drop guard), stop at the
  newline instead of waiting for EOF, and keep piped stdin working (SATURN C1 #1). A signal after ECHO is
  off ends the prompt write and the 50 ms poll loop (not EINTR) even before or outside `read`, so the guard
  restores ECHO, the old handlers are back before the signal is re-raised, and the exit status is the
  signal.
- `status` carries the v1.4 U113 board copy (`bput`): when `state/board-worker.json` changed (cksum) it is
  written to the worker as `~/.sidekick/board.json` (mode 600, folder 700) in the metrics ssh and
  `state/board-sent/<worker>` marks the acknowledgement; `board.toWorkers: false` removes the worker copy
  and its local sent mark (SATURN C1 #4), so turning it back on resends.
  The allow-list builder of `state/board-worker.json` lives in bash `watch`, which stays out of Rust v1.

Version compare (`vcmp`) ports macOS `sort -V` (FreeBSD sort `vsort.c` vcmp): digit runs numerically, non-digit
runs by its `cmp_chars` order, byte order on ties. `tools sync` streams the ssh fixes like bash, and `stats`
`longest` takes the last job on equal durations (jq `max_by`).

`doctor` "port N" (SATURN N1, approved by Rex 2026-12-20): bash 1.4.5 tests `[ kv port$p = 1 ]` and then checks
`$?` of the `if`, so over cable/LAN the row is always `ok` and over vpn (no Tailscale address) always FAIL. Rust
reports the real `nc` result from the worker (`port$p=1`), so a closed forwarded port shows as FAIL on cable and
LAN too. Kept on purpose: a diagnostic that is right beats one that copies a `$?` bug; exit code differs from
bash only when the two disagree.

## Known gaps (from bash, kept)

- Two runs clearing the same stale lock at once can both win (bash `shortcut:`; needs a crashed run first).
- A job's grandchildren on the worker are not stopped on interrupt (no process groups via ssh on macOS).
- ssh exit 255 is logged as `interrupted` even when the command itself exited 255.
- `dataFreeBytes` is `null` when dataRoot is on the root volume (`/` never prefixes `<dataRoot>/` as `//`).
- `watch` is not ported, so the filtered `state/board-worker.json` writer and the watch-driven parts of
  `usage`/`quota`/`clean` (`board.json` snapshots, automatic quota/clean runs, Telegram notices) stay with
  the bash CLI until watch lands. SATURN C1 risks #5-#7 (Mole/symlink fail-closed, clean `--auto` cooldown
  in watch, board-worker allow-list/cap in watch) remain before cutover.
