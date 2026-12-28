# Decisions — Sidekick Rust v1

Parity target: bash Sidekick 1.4.5 (`cli/sidekick` at tag `v1.4.5`), the commands `run claim release switch
check status` and the config checks. Same state files, same JSON shapes, same messages and exit codes, so the
macOS app and the bash harness (`tests/compat/cli.sh`, `v14.sh`, `c1.sh`, copied from v1.4.5) can drive either CLI.

## Scope

1. **Every bash 1.4.5 command is ported**: wave C1 moved `board usage quota clean telegram` to Rust; wave
   C2a moved `auto`, `mcp`, `web url` and `update` to Rust; wave C2b moved `watch` (with `web_serve` and the
   LaunchAgent install/uninstall) to Rust; wave C2c moved the login web server (`web/server.rb`) into the
   binary as the hidden `web-serve` subcommand. There is no "not ported" list in the usage or error path.
2. **Worker role**: the bash role gate as is. `status` (metrics, `awake.json`, the host's
   `~/.sidekick/running.json`, else `caffeinate -i` jobs from `ps`), `run` (runs locally, `pick: "local"`,
   no fallback), `board`, `usage`, `quota`, `web` and `watch --once`/`watch` (the worker page copy) work on a
   worker; `clean` and `telegram` exit 2 with `'<cmd>'
   needs role host`, and board actions (`answer|resume|close`) exit 2 with `board <a> runs on the host only`.
   `watch install` exits 2 with `'watch' needs role host`; `watch uninstall` works on every role (as bash).
   `update --check`, `update` and `update back` work on every role; `update sync` exits 2 with `'update sync'
   needs role host`; `mcp` and the hidden `web-serve` run before the config is read (as in bash). Rejecting
   `run` would be new behavior with no gain: it is the same host-side code path.
3. **`run.vpnMaxMB` is ported**, not skipped: the size check (`rsync --dry-run --stats`, measured once), the
   pick-again for a vpn worker (U106, Q64), the no-queue rule for full vpn candidates (U97) and the 120 s send
   cap over vpn (`SIDEKICK_TIMEOUT`, else perl alarm). The harness has 15 checks on it and `run` is in scope.
4. **All `load_conf` checks are ported** (web, clean, quota, board, update, telegram keys too), not only the
   minimum: the harness checks them through `check`, and a config the bash CLI refuses must not run here.
5. **`version`** prints the crate version (`sidekick 1.4.5`), synced with the app/update contract; `mcp`
   `serverInfo.version` and `update.json.cli` read the same crate version.
6. **1.4 in `run`**: `run --auto` as the shims call it (U119, K36 Q72): `SIDEKICK_AUTO_REAL` (the real program,
   never passed on), `.sidekick-local` and outside dataRoot = the real program here with `SIDEKICK_AUTO=0`, no
   job line; `"auto":true` on the start line; never the host while a worker is up (queue 0 = exit 4
   `queue disabled`, too big for vpn = exit 1, failed send = exit 1, `queue expired` said on stderr). Every job
   gets `SIDEKICK_JOB=<id>` (host and worker). `prune` keeps the last 2000 lines and every line of the last 8
   days. `auto on|off|status` itself (the shims) is ported in wave C2a.
7. **1.4 in `status`**: the metrics ssh is capped at 20 s (`cap 20`). The board copy it carries in bash
   (`bput`, `board-sent`) is ported since wave C1, and since wave C2b `watch` also writes the filtered
   `state/board-worker.json` it carries.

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

## Wave C2a: auto, mcp, web url, update

The four remaining non-watch commands of bash 1.4.5 are ported with the same output, state files and exit codes:

- `auto on|off|status [--json]`: the same `~/.sidekick/shims` (mode 700, shims 755, `.on` last, pass-through
  shims for dropped patterns), the same `auto_conf` validation (patterns subset of the four defaults, project
  folders physical, inside dataRoot) and the same shim text (quoted `REAL`/`SK`/`ON`, `SIDEKICK_HOME` when
  set, tty/`-i`/`SIDEKICK_JOB`/`SIDEKICK_AUTO=0` pass-through, `m` word match with trailing `*`, deepest
  project first). The key is still `cksum` of the compact conf JSON (via `cksum` on stdin), and `auto status`
  reports `enabled, patterns, projects, shimDir, onPath, shims[]` or the same text. No `jq` binary is needed
  (Rust does the validation/JSON); a missing program is warned and skipped as in bash.
- `mcp`: line-delimited JSON-RPC 2.0 server on stdio, before `load_conf`, with the same five tools and schemas
  (`status`, `check`, `switch`, `run`, `tools`), `initialize`/`ping`/`tools/list`/`tools/call`, notifications
  silent, `-32700`/`-32601`/`-32602` errors and the same jq argument messages; lines are read as bytes
  (`read_until(b'\n')`) and decoded lossily (invalid bytes → U+FFFD, as jq does), so a valid JSON request
  with a bad byte inside a string is still answered under its own id; a line that is not valid JSON even
  after that gets `-32700` parse error and the loop continues. Each call spawns this binary in
  its own process group; a 5 ms poll enforces `timeoutSeconds` (default 600 for `run`, 120 for other tools),
  sends SIGTERM to the group on timeout and appends `sidekick: timed out after <n>s` and `(exit <rc>)` after
  the last 20000 bytes of combined output. No `jq` binary is needed; `serverInfo.version` is the crate version
  (1.4.5), as `version` already is.
- `web url [--json]`: reads `tailscale status --json` / `serve status --json` through `bash -c` (so an exported
  test function works), picks the first Web key whose `/` proxy is `http://127.0.0.1:<web.port>`, strips
  `:443`, probes `/usr/bin/curl` for 200 and prints the same JSON/text (`state` `notailscale|off|down|ready`,
  `url`, `port`, `command`); text mode exits 1 unless ready. Read-only: it never runs `serve`.
- `update --check [--json] [--auto]` (exit 10 when newer): same `SIDEKICK_UPDATE_API`/`_DL`, allow-list and
  curl config on stdin (`cap 10`), `state/update.json` keys/order and `state/update/at` (`qnow` ok|fail),
  `--auto` throttle (24 h, 1 h after failure, `update.auto=false` sends nothing), prerelease rule (ignored
  unless `SIDEKICK_UPDATE_API` is set), tag `vX.Y.Z` + shape/error fields, notes control strip and 2000-char
  cap, asset digest match. `update [--force]`: same blocked checks (git checkout, no app, not writable), bundle
  download with one allowed redirect, sha256 + API digest checks, zip root/`..`/symlink checks via `zipinfo`,
  `ditto` unpack, `codesign`/bundle id/version/Resources `VERSION`/min macOS checks (`v3`/`unewer`), host wait
  for `run` jobs/queue (unless `--force`), native `renamex_np` swap (`SIDEKICK_RUBY` optional override) or two moves,
  reopen/rollback with 15 s/10 s pgrep loops, `~/.sidekick/push`, LaunchAgent kickstart, `update.log`,
  `state/update.json` refresh and host `update sync` unless `update.syncWorkers=false`. `update` on
  INT/TERM/HUP returns 130 after removing the download folder. `update back|--back`: the two moves and reopen,
  exit 4 without `Sidekick.app.old`. `update sync [--json]`: lock symlink `state/update/sync.pid`, same
  `same|newer|pending|pushed|failed|unknown` decisions, since kept from the previous `sync.json`, same outcome
  text and one outbox Telegram message per version (`en`/`id`), same sync.json/told files.
  Commands the harness exports as shell functions (`codesign`, `pgrep`, `osascript`, `open`, `sleep`, `mv`,
  `launchctl`) run through `bash -c` so those fakes keep working, as elsewhere in Rust.
- Deliberate differences: `update.json.cli` and `mcp serverInfo.version` are the crate version `1.4.5`, while
  `update.json.current` falls back to `COMPAT_VERSION` `1.4.5` (bash's `VERSION`) when no Sidekick.app is
  installed, as in bash; update reads JSON fields
  with serde/`plutil` raw semantics instead of per-field `plutil` forks (Info.plist/LaunchAgent still use
  `plutil`); `update sync` does worker pushes sequentially (bash also loops sequentially) and `update` uses
  `ctx.wstate`/`used`/`qwaiting`; no `jq` binary is required by `auto`, `mcp` or `update`.

## Wave C2b: watch and web page

`watch [install|uninstall|--once]` and its web page are ported with the same output, state files and exit
codes as bash 1.4.5:

- **Loop/lock**: `state/watch/pid` is a pid symlink (`watch is already running (pid <p>)`, stale link
  replaced); `watch --once` runs one cycle and exits 0; the loop sleeps `pollSeconds` (default 30). A signal
  check (`signal-hook` via `crate::intr()`) sleeps in 50 ms steps; INT/TERM/HUP exit 0 after removing the pid
  link and stopping the web server; normal exit (including `--once`) does the same (bash EXIT trap).
- **`watch_once`**: the same order as bash: `touch parity`, first-run `seen`, `status --json`, detached
  `quota` (once per `quota.minutes`), detached `health` (when `state/health/at` is 5 min stale), detached
  `update --check --auto`, `watch_heavy`, machine-key/20 s board write (`state/board.json` with `usage`,
  `quota` and `machines[0].heavy`), detached `update sync` when `health/at` is newer than
  `state/update/sync.json` and `update.syncWorkers` is not false, `web_serve`, `board_worker`, `watch_jobs`,
  `watch_problems` (status + health keys + login lock), `watch_quota`, `watch_parity`, `watch_clean`
  (cooldown `clean.minHours`), `watch_summary` (21:00 default, one per day via `SIDEKICK_CLOCK`), `flush`.
  On a worker `watch_once` only runs `watch_worker` (copy the host's `readOnly` board into `state/board.json`
  or remove it) and `web_serve`, marking the page `data-role="worker"`.
- **jq stays for the JSON programs**: bash 1.4.5 `watch` requires jq (`watch needs /usr/bin/jq (macOS 15 or
  later)`); the jq programs for job events, problem keys, health keys, quota-low, summary, heavy samples,
  the worker board allow-list and the public board filter are embedded verbatim and run through `jq`, so
  their output, key order and edge cases are jq's. `watch` therefore needs `jq` exactly as bash does.
  Everything else (locks, files, processes, state, queue, Telegram send, LaunchAgent, web server spawn) is
  Rust. Detached children (`quota`, `health`, `update --check`, `update sync`, `clean run --auto`) are
  spawned with the same stdio redirections and reaped by a waiter thread instead of bash's job table.
- **`watch install|uninstall`**: the plist is built with the same `plutil -create/-insert` sequence
  (`Label`, `ProgramArguments = [<real self>, "watch"]`, `EnvironmentVariables` with `SIDEKICK_HOME` and the
  fixed `PATH`, `RunAtLoad`, `KeepAlive`, stdout/stderr `~/Library/Logs/Sidekick/watch.log`), moved into
  `~/Library/LaunchAgents/io.github.sidekick.watch.plist`, then `launchctl bootout` (ignored) and
  `launchctl bootstrap gui/<uid> <plist>`; `uninstall` boots out, removes the plist and prints
  `watch removed`. `bootout`/`bootstrap` run through `launchctl` on PATH, as bash does.
- **`web_serve`**: static mode copies `web/index.html` from next to the real binary to `state/web/index.html`
  and writes `state/web/board.json` through the bash jq filter (no `ask/actions/chat`, no `quota`, no
  `sessions`); it serves `state/web/` from an in-process static server (`src/staticsrv.rs`: thread +
  nonblocking `TcpListener` bound to 127.0.0.1:<port>) and logs `web page on 127.0.0.1:<port> (pid <pid>)`
  with the watch process's own pid. No Ruby or Python child is spawned. The server answers GET/HEAD only
  (405 otherwise) for `/` -> `index.html`, `board.json` and static assets (css/js/svg/png/ico/json/txt
  content types), 404 for missing files/directories (no listing), rejects dot segments (`.`/`..`,
  raw or percent-encoded), encoded slash/backslash, NUL, `//`, absolute-URI and non-`/` targets (400),
  walks the path from a pinned root dir fd with `openat` + `O_NOFOLLOW` per component (any symlink, even
  inside the root, is 404), sends `X-Content-Type-Options: nosniff` + `Connection: close`, caps the
  request line/head size and uses a total 5 s read deadline. It is deliberately a minimal static responder (no ranges, conditional requests
  or keep-alive). Lifecycle: the handle owns a stop flag and join handle; `stop()` flips the flag and joins
  the accept thread (listener dropped, port released), and watch stops it on SIGTERM/exit and on a
  `web.login` mode switch, then starts the other mode on the next cycle. With `web.login=true` it removes
  the public copies, starts the binary itself (`web-serve <port> <state> <self> <src>`, wave C2c) with
  `SIDEKICK_WEB_IDLE` (default 30) and logs `web page with login on ...`. A mode change stops the old
  server (static stop/join or login child SIGTERM + wait) and starts the other mode on the next cycle.
  The loop reloads `config.json` every cycle (as bash `cfg` does), so `web.login`, `pollSeconds` and the
  watch/clean/quota/parity/board settings follow the file while running. `web.port` is read once at startup
  (`WEB_PORT=$(cfg web.port)` in bash `cli/sidekick:97,2860,2893-2905`) and validated like every config load
  (`1024-65535`): a config without `web.port` at startup serves no page, and removing or changing `web.port`
  later neither stops nor moves the running page (`web_serve` still applies the fresh `web.login` on the
  startup port). The static page is no longer Ruby (`/usr/bin/ruby -run -e httpd`) or Python
  (`python3 -m http.server`) — the runtime has no ruby/python fallback. The role and the worker list
  follow the file here (bash keeps those from its startup `load_conf`).
- **Web assets**: `rust/web/index.html` and `rust/web/server.rb` are exact copies of `cli/web/` at bash
  1.4.5; `build.rs` copies them to `target/<profile>/web/` next to the binary so `$(dirname SELF)/web`
  matches bash (symlinked CLI resolves to the real binary). `rust/tests/web/{index.html,server.rb}` are the
  copies the compat harness reads through `$HERE/../web` (R35 compares `rust/tests/web/index.html` with the
  served `state/web/index.html`): when `rust/web/index.html` changes, copy it to `rust/tests/web/index.html`
  so R35 keeps comparing against the repo copy; `server.rb` stays unchanged. Since wave C2c `watch` only
  reads `index.html`; `server.rb` stays as the behavior reference and for the harness, not loaded by `watch`.
- Deliberate small differences: Rust stops the web server in-process (static) or with SIGTERM + wait (login
  child) on exit (bash `kill` only on EXIT and `wait` on mode change) so `watch --once` does not leave a
  server behind; the board document in
  `watch` is built from the status reading the cycle already took (`board::board_doc`) instead of running
  `status` inside `board_json` a second time; `getconf ARG_MAX` is read as a number in Rust; `ps` in heavy
  sampling goes through `bash -c` so exported test functions work as in bash.

## Wave C2c: login web server

`watch` with `web.login=true` starts the binary itself, hidden subcommand
`sidekick web-serve <port> <state> <cli> <index>` (dispatched before the config is read and role gate like
`mcp`, not in the usage text), replacing `/usr/bin/ruby <dir>/server.rb`. Same routes, status codes, headers,
state files and log lines as `rust/web/server.rb` (the behavior reference):

- Every reply: `Cache-Control: no-store`, `Content-Security-Policy: frame-ancestors 'none'`,
  `X-Content-Type-Options: nosniff`; JSON replies `Content-Type: application/json`.
- `GET /` and `/index.html` serve the index file (`text/html; charset=utf-8`), other methods 405; other
  paths 404 `{"error":"not found"}`. `GET /session` returns `{"user", "csrf"}` or `{"user":null}`.
  `GET /board.json` needs a session (401 `{"error":"login"}`), then returns `state/board.json` raw
  (`{"cards":[]}` when unreadable).
- `POST /login`/`/logout`/`/action` run `post_guard`: tailnet header and same Origin (`X-Forwarded-Host` or
  `Host`, default 80/443 omitted) else 403 `{"error":"tailnet only"}` plus a rate-limited `login-denied`;
  session + `X-Sidekick-CSRF` (401 `login` / 403 `csrf`); JSON object body, `Content-Type: application/json`,
  at most 8192 bytes, else 400 `{"error":"body"}`.
- `POST /login`: 5 failures in 15 minutes (`state/watch/login-fails`, mode 600, pruned to the window) lock
  with 429 `{"error":"locked"}` + `Retry-After`, checked before the password rules; empty / >128 byte /
  newline passwords are 400; the user must equal `SIDEKICK_WEB_USER` (default the OS account via
  `getpwuid`); dscl (`SIDEKICK_DSCL`, default `/usr/bin/dscl`) runs `. -authonly <user>` with the password
  only on stdin, its own session/process group and no tty, stdout/stderr null; failed auth records the
  failure, logs `login-failed` and answers 401 `{"error":"wrong"}`; success creates in-memory
  `{user, csrf, born, seen}` (idle `SIDEKICK_WEB_IDLE` minutes, default 30; absolute 12 h) and answers 204
  with `Set-Cookie: __Host-sidekick=<64 hex>; Path=/; Secure; HttpOnly; SameSite=Strict`.
- `POST /logout`: deletes the session, logs `logout`, 204 with the cookie and `Max-Age=0`.
- `POST /action`: `switch` validates worker `[a-z0-9-]{1,40}` and `to on|off`, runs `SK switch <w> <to>`
  (one action at a time), maps exit 0/1/2/4 to 200/502/400/409 (else 502), result is `to` or `failed` and is
  logged as `switch` with `id`; `answer|resume|close` validate the card id and text (resume empty, at most
  2000 chars), run `SK board <a> <id> --json` with `SIDEKICK_VIA=web`, `SIDEKICK_ACTOR=<tailnet>` and the
  text on stdin, and answer with the CLI's JSON `result` (or `failed` when unreadable), `no-hermes` = 503,
  else the same exit-code map.
- `state/actions.jsonl` lines keep the Ruby key order `{ts (ISO-8601 local), via:"web", actor, result:null,
  chars:0, ...fields}` (`result` stays in place for `switch`, then `action`, `id`); created mode 600.
  `login`/`logout`/`login-failed`/`login-locked`/`login-denied`/`switch` are logged here; board actions are
  logged by the CLI. Sessions live in memory only (a restart logs everyone out); the lock survives it.
- Deliberate differences: the built-in HTTP/1.1 parser handles one request per connection
  (`Connection: close`), `Content-Length` bodies and cookies as curl/browsers send them (no keep-alive or
  chunked bodies); dscl runs under `setsid()` (own process group and no controlling terminal); random
  tokens are two UUIDv4 hex strings (64 lowercase hex); the server exits 0 on INT/TERM like `server.rb`.
- Deliberate differences (security fixes, not in `server.rb`): one `login` mutex serializes every `POST
  /login` from lock check through dscl and fail/session recording (the Ruby reference has a race where
  parallel failures all pass the lock check; slow dscl runs inside the mutex, so at most 5 failures are
  recorded and later parallel attempts get 429 + `Retry-After`). The request parser enforces framing: the
  head (request line + headers + terminator) must stay below 64 KiB (431 `{"error":"head"}`, checked
  before parsing); a POST requires a valid non-negative `Content-Length` (400
  `{"error":"body"}` instead of guessing), declared length above 8192 is rejected without waiting for the
  body, and the body must arrive in full (EOF/error/read timeout before `Content-Length` bytes is 400
  `{"error":"body"}`). Normal routes and replies are unchanged. After each reply the server sends FIN and
  drains briefly (one total 300 ms deadline, not per read) so closing with unread request bytes cannot
  turn into a RST over the reply while a slow sender cannot hold the connection thread open.

- Harness flake (bash 1.4.5 test, not edited): `tests/compat/cli.sh:1460` forces the digest prefix with
  `sed -i '' 's/^./0/' SHA256SUMS`; when the zip's sha256 already starts with `0` (1/16, e.g. `01cc0b91`)
  the file does not change and the update test installs instead of failing (15 FAIL AC66..AC67).
  `rust/tests/compat/` stays untouched.

## Static server hardening (SATURN e9f9ed4 review)

- **Paths**: only origin-form targets with one leading `/` are accepted; 400 for `%2f`/`%2F`, `%5c`/`%5C`
  or raw `\`, NUL (`%00` or raw), `//` anywhere, absolute-URI (`http://...`, `//host`), `.`/`..`/`%2e`
  dot segments (rejected instead of normalized away) and non-UTF-8 or `:` segments.
- **Symlink/TOCTOU**: `StaticServer::start` pins the canonical root as a directory fd; each directory
  component is opened with `openat(O_RDONLY|O_DIRECTORY|O_NOFOLLOW|O_CLOEXEC)`, the final component with
  `openat(O_RDONLY|O_NOFOLLOW|O_CLOEXEC)`; `fstat` must say regular file and bytes are read from that fd.
  No symlink is followed in any component, so symlinks inside or outside the root return 404 and a
  file↔outside-symlink swap race serves only the regular file (200) or 404, never outside bytes.
- **Streams/limits**: accepted sockets are switched back to blocking (`macOS` inherits nonblocking from
  the nonblocking listener); each read uses `SO_RCVTIMEO` for the remaining part of the total 5 s
  deadline, and `WouldBlock`/`TimedOut` only becomes 408 once that deadline passed (fragmented requests
  with 20/100/500 ms gaps succeed; an idle or stalled one gets 408 at ~5 s). Writes have a 5 s timeout;
  at most 64 concurrent connection threads (atomic counter; excess accepted sockets are closed without
  a reply and no thread is spawned); the 300 ms post-reply drain is unchanged.
- **Request parsing**: request line must be exactly `METHOD SP TARGET SP VERSION` with `HTTP/1.0` or
  `HTTP/1.1`; header lines need a non-empty token name, `:` and a printable value (malformed line,
  obs-fold, duplicate `Host`/`Content-Length`, or non-numeric `Content-Length` = 400); request line
  >8 KiB = 414; head including the final CRLFCRLF >16 KiB = 431, checked before accepting a terminator
  that arrived in a read pushing the buffer past the cap; one request per connection (trailing bytes
  are drained, never parsed as a second request).
- **Test flake fix**: the `staticsrv` fixture bound port 0, dropped the listener and immediately rebound
  that port in `StaticServer::start`; parallel unit tests could get the same ephemeral port back and
  panic with `AddrInUse` (3/20 runs failed at `staticsrv.rs:387`). The fixture now allocates unique
  ports from a mutex-guarded counter in 20000–39999 with an `AddrInUse` retry.

## Known gaps (from bash, kept)

- Two runs clearing the same stale lock at once can both win (bash `shortcut:`; needs a crashed run first).
- A job's grandchildren on the worker are not stopped on interrupt (no process groups via ssh on macOS).
- ssh exit 255 is logged as `interrupted` even when the command itself exited 255.
- `dataFreeBytes` is `null` when dataRoot is on the root volume (`/` never prefixes `<dataRoot>/` as `//`).
- Wave C2b landed `watch`; the filtered `state/board-worker.json` writer and the watch-driven parts of
  `usage`/`quota`/`clean`/`update` (board snapshots, automatic quota/clean cycles, Telegram notices, the
  detached daily update check and the sync round after a health reading) are now Rust; wave C2c also ported
  the login web server into the binary.

## App wave D1: Sidekick.app in Rust (foundation)

Parity target: the Swift app of Sidekick 1.4.5 (build 26, tag `v1.4.5`, `app/Sources`). The Rust app replaces it
in full over waves D1 (this foundation) and D2 (the windows). No Swift, swiftc, SwiftUI or Xcode project in the
build or at run time; `xcrun actool` is only used for `Assets.car`.

- **Layout**: `rust/Cargo.toml` is a workspace (`members` = `.` and `app`, `default-members` = `.`). A plain
  `cargo build` / `cargo test` in `rust/` is the CLI only: `rust-anything spec check` runs the last binary of a
  plain `cargo build`, and with the app as a default member it ran `sidekick-app board answer bogus` and every
  one of the 75 cases timed out. The app: `cargo build --release --workspace` (what `app/build.sh` runs) and
  `cargo test -p sidekick-app`. `rust/app` is the package
  `sidekick-app`: a library (`model`, `strings`, `glyph`, `theme`: everything without windows, unit-tested) and
  the binary (`main.rs`, `ui.rs`: AppKit through objc2). `app/Resources` is a verbatim copy of `app/Resources`
  at tag v1.4.5 (Info.plist 1.4.5/26, AppIcon.icns, AppIcon.icon, Assets.xcassets, Localizable.xcstrings).
  `app/build.sh` builds `app/build/Sidekick.app`, signs it ad hoc (`--options runtime`) and runs `--selftest`.
- **Binary name `sidekick-app`, not `Sidekick`**: on a case-insensitive APFS volume (this worktree)
  `target/release/Sidekick` and `target/release/sidekick` are one file, so cargo wrote the app over the CLI and
  the app then ran itself as its own CLI. The bundle executable is still `Contents/MacOS/Sidekick`
  (`CFBundleExecutable`); `--selftest` runs the bundled `sidekick version` to catch a swapped binary.
- **Data, as `Model.swift`**: the app only reads the config and calls the CLI (`Resources/sidekick`, then
  `~/.local/bin`, `/opt/homebrew/bin`, `/usr/local/bin`; a bare `target/release/sidekick-app` uses the CLI next
  to it). Paths follow the CLI's `conf_paths`: state under `$SIDEKICK_HOME` (empty = unset; else
  `$HOME/Library/Application Support/Sidekick`), config at `$SIDEKICK_CONFIG` when non-empty, else
  `<home>/config.json`. Each refresh reads the config keys one by one (`pollSeconds` clamped 10–300, default 30;
  `role`; worker names), then `status --json`; a failed call keeps the last status and shows the error with
  "sidekick: " removed. Polling: refresh, then sleep `pollSeconds`, plus a refresh when the panel opens. The CLI
  call has a 30 s timeout (Swift: none), above the 20 s cap of the metrics ssh inside `status`.
  **No read-only observation path (D1, approved by Rex 2026-12-21)**: the app calls `status --json` on every
  poll, as the Swift 1.4.5 app does (`Model.swift:543`). That command is the 1.4.5 display contract, effects
  included: on the host it runs the metrics ssh, rewrites the worker's `running.json`, switch/path state and
  board copy, sweeps dead queue tickets, and clears stale `state/running` entries by appending
  `end`/`interrupted` to `jobs.jsonl`. The app has no separate read-only path and the CLI is not changed for
  it; this is called out as-is.
- **Strings**: `t()`/`tf()` read the bundled `Localizable.xcstrings` (JSON) at run time; no `xcstringstool`
  compile. Language = the first of the user's preferred languages that is `en` or `id` (as
  `Bundle.preferredLocalizations`), else English; a key with no entry is its own English text. `%@`, `%lld`,
  positional `%1$@` and the en plural variants are handled. Every string D1 shows is an existing 1.4.5 key, so
  `tools/strings-id.py` is not needed yet.
- **Menu bar (S1)**: glyph v4 from `MenuBarGlyph.swift` drawn with Core Graphics in the same top-left geometry,
  1x and 2x bitmaps in a 22×16 pt template image; same state mapping (`menuBarState`), dimmed at 45 % while
  checking. A problem (setup, CLI, unreachable, SSD, model port, same order as `Store.problems`) shows a red
  bold "!" as the button title next to the template glyph (Swift drew it into a non-template image), then the
  running job count in monospaced digits. VoiceOver label "Sidekick, <state>, <n> jobs" as in 1.4.5.
- **Panel (S2, D1 part)**: a borderless non-activating `NSPanel` at pop-up-menu level right under the status item,
  340 pt (360 pt in Indonesian, as Swift), Theme tokens for light and dark. It closes on Escape
  (`cancelOperation:`), when it loses key (a click outside, another app) and on a second click of the item.
  Content: header with "Checked hh:mm", the top problem (title + text), worker rows (name; path · latency or
  off/lost/locked with its time, or the job count once a worker holds jobs), the running jobs (label or command,
  running time, machine and folder, at most two while a queue waits), "Open Sidekick" (disabled: no main
  window in D1) and "Quit" (⌘Q). Without a config the panel shows "Sidekick is not set up yet" and does not
  write anything.
- **Not in D1 (D2)**: the topology drawing, worker switches and the release confirm, the fix button of the top
  problem, the Shared SSD / Model proxy rows, Refresh / Check for Updates / About rows, hover highlight and
  arrow-key order, the main window (S3–S7), setup (S7), notifications, board, quota, health, update, the worker
  app's caffeinate/awake handling, the Dock tile (1.4.5 asks for `.regular`, D1 stays `.accessory` until there
  is a window) and the `-demo` / `-open` / `-snapshot` review flags (`-appearance light|dark` is kept).
- **One instance per bundle copy**: a second launch of the same executable quits at once. The Swift app in
  `/Applications` has the same bundle id but another path, so both run side by side while the port goes on.
  The check runs after `NSApplication::sharedApplication`: before NSApp exists the running-app list does not
  hold this process yet and the guard never fired (two PIDs, SATURN 2026-12-22). Two launches in the same
  instant both quit (each sees the other): none left is safer than two pollers. `app/tools/single-instance.sh`
  checks it on a built bundle (LaunchServices registration is not reachable from a unit test).
- **Crates**: `objc2`, `objc2-foundation`, `objc2-app-kit`, `objc2-core-foundation`, `objc2-core-graphics` with
  `default-features = false` and only the classes used (the defaults pull in every framework crate);
  `dispatch2` (objc2's GCD crate) for the main-queue hop from the poll thread; `serde` (derive) for the status
  shapes. `objc2-quartz-core` and `block2` are not needed by D1. Every `unsafe` has a `// SAFETY:` line (the
  spec check audits the app crate too).

## App wave D3: S2 in full, the main window, S3 Overview, S4 History

- **One Store**: the poll thread and every action (switch, fix, refresh, update check) lock one shared
  `Store` off the main thread, then hand a `clone()` to the main queue; the views are rebuilt from that copy.
  `Store` is `Clone` for this; a copy holds no caffeinate process (only the original spawns them). Controls of
  a running action show a spinner from a UI-side pending set. `-demo <scene>` (an unknown scene exits 2),
  `-open ringkasan|riwayat|…|setup|about|menu` and `-appearance` as 1.4.5; `-snapshot` is not ported (captures
  use `screencapture -l <window id>`).
- **Views**: AppKit through objc2, laid out by hand in flipped containers; no SwiftUI. Topology, devices,
  cables and the switch are drawn with `NSBezierPath` from `Theme.swift` geometry (`view.rs`, unit-tested).
  A switch is the drawn track plus a transparent checkbox over it, so VoiceOver reads a checkbox with the
  state and "<worker>, worker active/released". Tables are rows of labels, not `NSTableView`; S4 scrolls
  past 10 rows inside its own scroll view.
- **S2**: header, problem block with its fix, topology with switches, release confirm under the strip,
  Shared SSD / Model proxy, jobs, Open (⌘O) / Refresh (⌘R) / Check for Updates (newer version shown) /
  About / Quit (⌘Q). Arrow keys follow `MenuPanel.entries`, Return activates, Tab moves inside the confirm,
  Escape closes the confirm, then the panel. A status item the full menu bar hides puts the panel at the
  top right of the main screen.
- **Main window**: 1220 pt wide, height from `windowHeight` (600 to the screen), min 1180 × 560, sidebar
  with counts as 1.4.5, Dock tile while it is open (`.regular`). Board, Quota, Workers, Tools, Settings and
  Setup are D4 placeholders. Check for Updates runs `update --check --json` and shows the result in an
  `NSAlert` until the S20 sheet (D4). D3 follow-up (SATURN 2e5a12a): an in-window header (not `NSToolbar`)
  carries U134 Refresh with `arrow.clockwise`, AX label, ⌘R, spinner/disabled while busy, and a temporary
  "Checked hh:mm" note; the same pending gate blocks duplicate ⌘R/Return actions and snapshots are queued
  while holding the Store lock so they publish in completion order. S4 keeps selection/detail inside the
  current filter (empty results clear both), and the D3 update alert checks `error` before `available`
  so a failed check is never shown as "latest version". No new deviation from v1.4.5 behavior.
- **Not in D3**: S4 search field, hover highlight in S2, the 2 s live-log timer (logs follow the poll), Copy
  and Select All menu items (the detail has Copy command), notifications, login item.

## App wave D2: Store, Config, quota, board, workers and Demo

Parity target is still the v1.4.5 Swift sources. D2 adds the windowless state and logic (`rust/app/src/store.rs`, `config.rs`, `quota.rs`, `board.rs`, `workers.rs`, `demo.rs`); the UI comes in D3.

- **Store API**: `Store::refresh` reads the config, then `status --json`, `state/jobs.jsonl`, notifications, board, health, awake, quota and update state in that order. Actions (`switch`, `remount`, `check`, `board <action>`) go through the CLI; demo scenes mutate only in memory. `notifications()` is a pure function (`NotifyState` in, messages + next state out); a worker posts nothing. `hold_awake` spawns `/usr/bin/caffeinate <flag> -w <pid>` only when `manage_awake` is true (tests set it false).
- **Config lenient vs strict**: `Config::parse` is lenient per field (one odd value never hides the others; `pollSeconds` clamps 10–300) and `Store::refresh` reads the keys it needs from a raw `Value` the same way. Writing is strict: `encoded_keeping` sends cleaned JSON to the CLI's `config set`, which validates and replaces the file atomically; a bad value is refused by the CLI.
- **Field ownership (CLI vs app)**: the app owns the keys it edits (`version`, `role`, `dataRoot`, `share`, `forwardPorts`, `pollSeconds`, `syncExclude`, `workers`, and the listed sub-keys of `notify`, `tools`, `telegram`, `board`, `web`, `queue`, `quota`, `worker`, `update`). Every other key — CLI-owned fields (`telegram.chatId`, `web.sessionMinutes`, `quota.keychain`, `tools.versions`, `files`, `clean`, `parity`, unknown keys) — is copied back verbatim by `encoded_keeping(old)` so saving Settings never wipes what the CLI wrote. Board, quota, awake, health and update state files are written by the CLI/host and only read by the app.
- **Board & JobRecord v1.4.5**: `Board` decodes `waitMinutes`, `machines`/`machinesAt`, `queue`, `readOnly`, `truncated`, `sessions`; `Card.subs`; `WorkerEntry` `switch`/`reason`/`path`; `JobRecord.auto` (true on any start/end line that carries it). A worker reads only `$HOME/.sidekick/board.json` through `Board::worker_copy` (requires `readOnly: true`, strips `open`/`actions`/`chat`/`ask`, `usage`, `quota`, `sessions`) and never calls `board --json` or `usage --json`.
- **Doctor draft**: the S7 draft goes into a fresh `0700` folder named `sidekick-draft-<pid>-<64-bit random>` under the temp dir and is opened with `O_EXCL` + mode `0600`; a symlink can neither be followed nor overwritten, and the folder is removed after the CLI returns.
- **Awake**: `awake --json` exit 0 with invalid JSON sets `awake = nil` (Swift `try? decode`), and `refresh` recomputes the `-i`/`-s` holds from the new state; a CLI failure keeps the last state, as Swift's `if let d = try? cli` does.
- **Timestamps**: `parse_ts`/`serde_ts` convert ISO-8601 to Unix seconds (`i64`), so sub-second precision is dropped (Swift keeps `Date` fractions). `serde_ts` fails a bad timestamp instead of silently using 0.
- **Local time and PIDs**: `hm`/`local_ymd` use `libc::localtime_r`, and the watch PID is checked with `libc::kill(pid, 0)`; both `unsafe` calls are isolated with `SAFETY:` comments and avoid a date/kill crate. `hm` always prints 24-hour `HH:MM`, whereas Swift's `hm` follows the user's short time style (12/24 h); day/month names are localized from the app language.
- **`fmt_tokens`**: matches Foundation `compactName` with `significantDigits(1...3)` — exact-decimal rounding to 3 significant digits, ties to even, promoting a rounded `1000K` to `1M` (`9995 → 10K`, `999500 → 1M`, `1_240_000 → 1.24M`); decimal separator and units follow the app language.
- **Demo**: scenes are fixed data (`Demo::*`) and never touch the CLI, config, logs or real state; the worker scenes show no board because D2 has no `-demoBoardFile` flag (a worker board is the host's `readOnly` copy only).

## App wave D4 fixes: CLI timeouts, install scheduler, prefs, login agent, non-bundle notifications

- **CLI timeouts per command (TAHAN-1)**: `Paths::run_cli` picks the limit from the args (`model.rs`
  `cli_timeout`): `health updates` waits 150 s (the CLI caps `softwareupdate -l` at 120 s,
  `src/health.rs`), `app push` has no limit (rsync + waiting for worker jobs, like Swift `runCLI`), and
  every other call keeps `CLI_TIMEOUT` 30 s for `status`. `run_cli_with_timeout(..., Option<Duration>)`
  injects a limit; tests: a 1 s fake CLI succeeds under 2 s, is killed at 200 ms, and `None` waits.
- **Poll thread while installing (TAHAN-2)**: the poll loop keeps two clocks (`ui.rs` `poll_due`):
  `poll_install` reads the install stage every 500 ms while `sidekick update` runs, and `refresh`
  (status, board, health, notifications) keeps its own `pollSeconds` interval; a poke forces a refresh
  instead of skipping it while installing. Tests: `poll_due` covers the independent schedules, and a
  store test runs `refresh()` between stage polls while the installer is still active.
- **AppPrefs**: `seenFailuresAt` and `updateLater` persist in `state/app-prefs.json`, as Swift keeps
  them in UserDefaults. `updateTriedAt` is memory-only (Swift `@ObservationIgnored`), so the hourly auto
  update-check gate restarts with the app; an old `updateTriedAt` key in the file is ignored.
- **Login item fallback (U130)**: `platform::set_login` (D4b) tries `SMAppService.mainApp.register`,
  and when macOS refuses (ad-hoc build) or SMAppService is unavailable writes
  `~/Library/LaunchAgents/io.github.sidekick.login.plist` (`/usr/bin/open -a <bundle.path>`,
  `RunAtLoad`) and returns `LoginChange::Agent`; `LoginChange::Service` means SMAppService registered.
  Off removes the LaunchAgent and unregisters only when SMAppService reports Enabled/RequiresApproval
  (Swift only removes the agent after a successful unregister). `login_on(home)` = service enabled ||
  agent exists.
- **Open Login Items**: `platform::open_login_items` introspects `+openSystemSettingsLoginItems` on
  `SMAppService` and calls it when present at run time, else opens `LOGIN_ITEMS_URL` through
  NSWorkspace.
- **Notifications without a bundle**: `platform::request_notification_auth` returns early when
  `NSBundle.mainBundle.bundleIdentifier` is nil (`cargo run`, bare binary), since
  UNUserNotificationCenter throws without a bundle; a bundled app requests alert+sound like Swift.

## App wave D4a-fix: lock across I/O, quota worker compare, platform guards, native uswap

- **SharedStore lock across CLI I/O**: `store.rs` `SharedStore` wraps `Arc<Mutex<Store>>` and a publisher
  callback (`with_publisher` in `ui.rs` queues `show(copy)` on the main queue while the store lock is held,
  so snapshots arrive in mutation order). Each long operation locks only to gather inputs and mutate the
  pre-I/O state (`quota_reading`, `update_checking`, `updates_pending`, `install_starting`, `update_stage`),
  publishes that snapshot, releases the lock for `run_cli`, then locks briefly to merge the result. Every
  kind has a monotonic `AtomicU64` token (refresh, board, stats, awake, quota, update, updates, settings,
  push); a merge is dropped if a newer operation of that kind started, and refresh checks its token before
  each sub-step so a slow old refresh aborts instead of overwriting a newer one. `load_quota` publishes the
  reading state before the CLI starts; `install_update` publishes Starting/install_starting before spawning
  and attaches the `Installer` under a brief lock; `poll_install`, `cancel_install`, and the publish/cancel
  paths never hold the lock during CLI work. `ui.rs` poll loop spawns each `refresh` on its own thread (one
  in flight) and keeps ticking for `poll_install` every 500 ms, pokes and outgoing notifications; `bg`
  closures receive `SharedStore` and the UI pending gate still rejects duplicate actions. Tests (fake slow
  CLI): `slow_refresh_does_not_block_snapshot_poll_cancel_or_actions`,
  `slow_quota_publishes_reading_before_io_and_clears_it_after`, `slow_push_does_not_block_refresh`,
  `slow_refresh_result_does_not_overwrite_a_newer_refresh`.
- **Quota worker compare (TAHAN-3)**: `quota.rs` `Machine::same_as` rejects the same machine name as well
  as `host`, so a worker's `local` row is never folded into itself; `folds_into_host` requires the host row
  to be a different machine with sources already drawn above (a worker now shows its own 5h 9% / reset
  numbers). Host folding for a matching worker is unchanged. Tests:
  `worker_local_never_folds_into_itself_and_host_rows_still_fold` plus the existing demo fold assertions.
- **Platform guards**: `platform.rs` `login_agent_plist` XML-escapes `& < > " '` in the bundle path;
  `post_notification` uses the same bundle-identifier guard as `request_notification_auth` and does nothing
  outside an app bundle. Tests: `login_agent_plist_matches_swift_and_set_login_falls_back_to_it` (special
  path escaping) and `notifications_are_no_ops_without_a_bundle_identifier`.
- **Native uswap**: `update.rs` `uswap` calls `libc::renamex_np(..., RENAME_SWAP)` directly (no Ruby spawn)
  and keeps `SIDEKICK_RUBY` as an optional override (`ruby_swap` when the env is non-empty), so
  `SIDEKICK_RUBY=/usr/bin/false` still forces the existing two-move fallback; `uswap_with` is unit-tested
  for swap success, missing target/source failure, and override use (`uswap_native_*`,
  `uswap_ruby_override_*`). `tests/compat` is unchanged.

## App wave D4b-fix: lock-short callsites, ordered snapshots, c1 board timeout test

- **D4b actions through SharedStore**: `ui.rs` `bg_then` now hands `SharedStore` to its closure (instead of
  taking `&mut Store` under the mutex), and every D4b callsite in `screens.rs` uses the lock-short
  `SharedStore` methods (`tools`, `mark_tools_synced`, `save_draft`, `save`, `doctor`, `telegram_action`,
  `install_suhu`, `install_awake`, `act`, `ssh_test`); `SharedStore::run` (held the lock across the whole
  job) is removed. Callback results apply through `forms.rs` methods (`Tools::done`, `Settings::saved_done`,
  `telegram_done`, `Setup::doctor_done`, `save_check_done`); Suhu/Awake notes are set from the returned note.
  Tests (fake CLI sleeping 2 s for tools/config/doctor/telegram/install and a slow admin runner):
  `d4b_slow_actions_do_not_block_shared_store_and_callbacks_fill_forms` measures snapshot, refresh,
  `poll_install`, `cancel_install` and `ssh_test` under 300 ms and fills each form/note;
  `demo_tools_sync_marks_only_the_demo_store`.
- **One ordered publisher path**: `bg_then` no longer takes a manual `snapshot()` and later enqueues
  `show(copy)`; it runs `SharedStore::then_publish`, which calls the lock-short job and then publishes while
  the store lock is held, like every other mutation, so snapshots reach the main queue in mutation order.
  Test `action_publish_before_ui_show_keeps_the_later_refresh`: action A publishes (UI not shown yet), then
  refresh B starts and publishes; draining the queue in order ends with B, not A.
- **c1 board timeout flake**: `tests/c1_fixes.rs` `board_timeout_sigkills_term_ignoring_adaptor_group` had
  a 1 s adaptor timeout racing the fake `orca` shell's startup/pid-file write; when the group was killed
  first, `orca.pid` was never created (ENOENT). The helper timeout is now 3 s and the test waits for the
  complete pid line while `board` is still running, asserts the child is alive and `board` returned only
  after >=2.5 s (so the timeout path actually ran), then asserts the child is gone after SIGKILL. Both board
  tests still use the same fake adaptor; no CLI code changed.

## Rust release tooling (1.4.5)

- **`rust/tools/release.sh [out-dir]`** builds and packages the release (default `rust/app/build/release`,
  resolved from the repo root): `V` is `CFBundleShortVersionString` from `rust/app/Resources/Info.plist`,
  and `rust/Cargo.toml` (CLI) and `rust/app/Cargo.toml` (app) must carry the same `V` (X.Y.Z or it fails).
  It runs `rust/app/build.sh`, `codesign --verify --deep --strict` on `rust/app/build/Sidekick.app`, the app
  `--selftest`, then `rust/tools/verify-sidekick.sh` before writing `Sidekick-<V>.zip`
  (`ditto -c -k --keepParent --norsrc`), `Sidekick-<V>.dmg` (HFS+, UDZO, `/Applications` link) and
  `SHA256SUMS` (`shasum -a 256` of both, lines `<sha256>  Sidekick-<V>.zip|dmg`). Contract before ok: `V` is
  X.Y.Z; a `v*` tag on HEAD must be exactly `v<V>`; the out dir holds exactly `Sidekick-<V>.zip`,
  `Sidekick-<V>.dmg`, `SHA256SUMS`; both SHA lines match; the zip root is only `Sidekick.app` with no `..`
  path and no symlink entry (what `update.rs` accepts, U82-U84). Failure exits non-zero with
  `release contract: ...`; success prints the SHA lines and `release contract ok: tag v<V>, assets, SHA256SUMS`.
- **Bundle without Ruby**: `rust/app/build.sh` copies only `web/index.html` into `Contents/Resources/web/`.
  The static page is served in-process (`staticsrv.rs`) and the login page by the hidden `web-serve`
  subcommand, both Rust; the bundle ships no `server.rb`. `rust/web/server.rb` and `rust/tests/web/server.rb`
  stay as the behavior reference and for the compat harness (`rust/build.rs` still copies `server.rb` next to
  `target/release/sidekick`, not into the bundle).
- **`rust/tools/verify-sidekick.sh [Sidekick.app]`** (default `rust/app/build/Sidekick.app`) is the local
  release check: bundle + `Info.plist` present, `CFBundleIdentifier` `io.github.sidekick`, `codesign --verify
  --deep --strict`, bundled CLI `version` == `sidekick <V>` == `Info.plist`, app `--selftest`, bundled CLI
  `version` == root `rust/target/release/sidekick`, no `server.rb` anywhere in the bundle, and no ruby/python
  web-server spawn in the release binaries (`strings`: `/usr/bin/ruby`, `/usr/bin/python`, `python3 -m
  http.server`, `-run -e httpd` absent) or literal spawn in `rust/src`/`rust/app/src`. Exit 0 with one summary
  line, else 1. The opt-in `SIDEKICK_RUBY` swap override in `update.rs` (C2a compat hook, CLI logic untouched
  and not a web-server path) stays.

## Release channel: air-buddy410/sidekick-rust (2026-12-21)

- **New release repo**: `update.rs` `UREPO` is `air-buddy410/sidekick-rust`, so the default check (API
  `releases/latest`), release download base and install URL all use the new repo. The app demo's update
  notes/tag URLs point there too. Download link: `https://github.com/air-buddy410/sidekick-rust/releases/latest`
  (README names it the release page; no tag or release is created by this change).
- **Compat harness deviation (UREPO `air-buddy410/sidekick-rust`)**: `rust/tests/compat/` stays the
  unchanged 1.4.5 harness. Expected `cli.sh` FAILs are exactly these 8, no others:
  1. `AC76 web --ok light = Theme.swift` — reads `rust/app/Sources/Theme.swift`, which the Rust app replaces.
  2. `AC76 web --ok dark = Theme.swift` — same.
  3. `AC76 web --caution light = Theme.swift` — same.
  4. `AC76 web --caution dark = Theme.swift` — same.
  5. `AC76 web --caution-fill light = Theme.swift` — same.
  6. `AC76 web --caution-fill dark = Theme.swift` — same.
  7. `BSD 10.3 notes are text, url built from the version, not taken from the answer` (`cli.sh:1396`) —
     asserts `.url == https://github.com/air-buddy410/sidekick/releases/tag/v1.3.3`, but `update.rs` `UREPO`
     now builds `https://github.com/air-buddy410/sidekick-rust/releases/tag/v1.3.3`.
  8. `U81 one GET to releases/latest, nothing downloaded` (`cli.sh:1398`) — asserts the GET goes to
     `api.github.com/repos/air-buddy410/sidekick/releases/latest`, but `UREPO` now requests
     `api.github.com/repos/air-buddy410/sidekick-rust/releases/latest`.
  Q48 (`cli.sh:1427-1428`) is unaffected: it passes the old URL explicitly through `SIDEKICK_UPDATE_API`.
  **Acceptance**: `env -u CODEX_HOME TZ=UTC /bin/bash rust/tests/compat/cli.sh` = **565 ok / 8 FAIL**, FAIL
  list exactly the 6 AC76 + 2 URL tests above, no other FAIL (the documented `cli.sh:1460` digest-prefix flake
  can add 15 AC66..AC67 FAILs on an unlucky run; rerun); `rust/tests/compat/v14.sh` = **129 ok / 3 FAIL**,
  exactly the 3 pre-existing T97 app-source checks (`T97 app: · auto mark only when jobs[].auto is true
  (Machines cell)`, `T97 app: · auto mark only when JobRecord.auto is true (History)`, `T97 no other app source
  prints the mark`) because `rust/app/Sources/*.swift` does not exist. `rust/spec` and `rust/tests` (outside
  `tests/compat`) had no old-repo URL to change.
- **Compat harness and `run.minDiskGB` (2026-12-28, U148)**: the harness's fake workers read this Mac's real `df`, so
  with less than 15 GB free here the queue section adds 5 FAILs (4 in AC55 and its turn check, 1 in AC58) with
  `below run.minDiskGB` on stderr. Not a product bug: free disk space, or put a `df` that reports more ahead on PATH.
  `rust/tests/compat/` stays untouched.
- **AC14 near local midnight (time-sensitive harness fixture, not a product bug)**: the T14 fixtures take
  `N=$(date +%s)` and stamp done cards within the last two minutes (`t_don` N-60, `oc-done` N-100, `cc-done`
  N-120; `cli.sh:372,401,421-422`). Both the Rust CLI (`day0()` in `src/main.rs`) and bash 1.4.5
  (`cli/sidekick:1408`) drop source "done" cards stamped before local midnight ("Done today"). If the harness
  starts in the first two minutes after local midnight, those stamps fall before `day0` and the kanban /
  claude / opencode AC14 checks fail; running with `TZ=UTC` while WITA is just past midnight (UTC is still
  the previous day) passes all AC14 checks. `rust/tests/compat/` stays untouched; no product change.

## Board source: `hermes-delegation` (2026-12-22)

- **New source `hermes-delegation`** (after `hermes-chat`, read-only): one card per Hermes subagent
  `delegate_task` transcript under `~/.hermes/cache/delegation/live/` (profile `default`) and
  `~/.hermes/profiles/<profile>/cache/delegation/live/<deleg_id>/task-<index>.log`; exit 3 when neither root
  exists. Reads only the log head and the last 64 KiB; never writes `~/.hermes`.
- **New card fields** `lastAt` (log file mtime, ISO), `tool` (last matching log line: `tool` name, `result`
  first token, or the line kind) and `summary` (final summary/error, 400 chars); `open` opens the task log.
  Manifest `tasks[].status` is stale and ignored: state comes from the last `final` line (`status=...`),
  `since` is the log mtime for ended tasks and the header `started:` for running ones.
- **States**: running without a `final` line and mtime older than 600 s is `stuck`/`silent` (since = mtime,
  the `hermes-kanban` threshold); other terminal statuses are `stuck`/`failed` with `exit: null` (no `exit`
  value); `reason` enum is `silent` or `failed`. `done` cards are kept only when mtime >= local `day0()`;
  `stuck` cards always.

- **Parsing contract (2026-12-22 fix)**: `status=` is read only from the start of a `final` line's text
  (first token, or the second when the first is `end`); other `status=` words in the summary/error are
  ignored, and a `final` line without that head form yields no status. Log lines without a trailing `\n`
  are an unfinished write and ignored (`read_tail` drops the final partial line). Only canonical
  `task-<n>.log` names are read (`<n>` = canonical decimal index, no leading zeros or sign). The worker
  board copy (`BOARD_ALLOW_JQ`) also keeps `lastAt`, `tool`, `summary` (still no `open`), per contract §2c.


## App UI parity with 1.4.5: Dock, chrome, motion, `-snapshot` (2026-12-22)

- **Dock tile and reopen (A, U131)**: an `NSApplicationDelegate` (`ui.rs` `AppDelegate`) does what Swift's
  `AppDelegate` does: `applicationDidFinishLaunching:` asks for `.regular` (Info.plist keeps `LSUIElement`, so
  a launch still pops no window by itself) and `applicationShouldHandleReopen:hasVisibleWindows:` opens the main
  window when none is on screen, closed or minimized (`window::open` deminiaturizes), then activates. The window
  keeps the page it was on (Swift opened a fresh window on Overview). The app stays `.regular` after the window
  closes, as 1.4.5. `another_copy_runs`, `-open` and `-demo` are unchanged.
- **`-snapshot <file.png>` (D)**: with `-demo`, as Swift `App.swift`: 3 s after launch the app draws the
  surface `-open` names into a PNG through `cacheDisplayInRect:` and quits: the main window with its frame
  (titlebar, traffic lights), S2 for `-open menu`, the S20 sheet for `-open update`, the About panel for
  `-open about`. No Screen Recording permission. The app leaves with `exit(0)`, not `terminate:`, which
  never returns while the S20 sheet is attached. Nothing to draw (no `-open`) exits 1 with a message. Swift's
  `-snapHeight`/`-snapWidth` (borderless tall window) and `-open phone` are not ported.
- **Window chrome (B)**: measured on the 1.4.5 window capture (`docs/screenshots/overview.png`, 1x).
  `FullSizeContentView`, an empty unified `NSToolbar` (the 52 pt band the traffic lights sit in),
  `titleVisibility = Hidden`, a transparent titlebar without separator; `setTitle` still names the page for
  Mission Control and VoiceOver. The D3 in-window header (hairline + boxed "Refresh" button) is gone. The
  sidebar is 200 pt wide from y = 0 to the bottom, fill `#EEE9E0`; the selected row is a `#D8D3CB` pill
  (x 10–190, 32 pt tall, radius 8) with the title in `text` semibold, never the teal accent with white text;
  counts stay text2 and hidden on the selected row. Dark: the 1.4.5 `-snapshot` capture draws the sidebar
  material black (cacheDisplay does not render materials), so the dark sidebar/pill are one step off the dark
  canvas (`#1B1D22` / `#2F3239`); tokens in `theme.rs`, contrast unit-tested. Page headings: 22 pt semibold,
  first glyph on the panels' left edge (x 25 from the sidebar).
- **Toolbar buttons (B, U132/U134)**: two round 38 pt buttons (`canvas::Chip`: chip `#F7F3EB`, 1 px ring
  `#CFCAC2`, darker chip on hover and press, focus ring drawn round, `acceptsFirstMouse`), measured centres
  x 174 / 226, y 26: the sidebar toggle (`sidebar.left`, AX "Hide Sidebar" / "Show Sidebar", two new
  catalog keys, id "Sembunyikan/Tampilkan Bar Samping": an icon-only button needs a name) and Refresh
  (`arrow.clockwise`, ⌘R; while it runs the glyph is replaced by a small spinner and the button is disabled).
  The toggle folds the sidebar to 0 and back; the page takes the width and the buttons move to x 88, after
  the traffic lights. The slide is 0.25 s ease-in-out (NavigationSplitView's own); a folded sidebar is hidden
  from VoiceOver. "Checked hh:mm" is a capsule 10 pt under the band, centred on the window (12 pt medium,
  `raised` fill, `line` border, padding 12×6), faded in/out over 0.15 s and kept 2.5 s, as Window.swift.
- **Double-click on the band**: the content view runs under the transparent toolbar, so a double-click there
  reaches the app, not the titlebar. `Root` answers it as macOS does for a title bar
  (`AppleActionOnDoubleClick`: zoom by default, Minimize, None). Dragging the band still moves the window.
- **Motion (C)**: AppKit groups (`NSAnimationContext`, CAMediaTimingFunction by name, no QuartzCore crate).
  Topology (S2 and Overview): when `topology_key` (each line's worker, state and path) changes, the old
  drawing fades out over the new one in 200 ms ease-in-out (App.swift `.id(key).transition(.opacity)`); new
  numbers alone redraw in place. Board: SwiftUI moves each card and machine cell over 200 ms (Board.swift
  `order`, Machines.swift cells). The Rust pages are rebuilt by hand on every render with no view identity per
  card, so a per-card move is not practical; when `board_key` (card order + each cell's state and job count)
  changes, a picture of the visible board fades out over the new layout in 200 ms instead. A render in
  the middle of a fade (the busy flag clearing) keeps the fading picture on top. Everything is skipped when
  `accessibilityDisplayShouldReduceMotion` is on (fade, slide and toast swap at once).
- **Hover (C)**: S2 menu rows take the accent fill with `onAccent` text and shortcut on hover, as on keyboard
  focus (App.swift `MenuRow`); a running Refresh row is disabled and does not light. Board cards that open
  something fill `raised` on hover (Board.swift `CardBox`); the others keep `surface`. Toolbar buttons: darker
  chip. `canvas::Hover` uses an `NSTrackingArea` (active always, the S2 panel never activates the app) and
  checks the pointer when a rebuilt view lands under it. Sidebar rows have no hover, as the 1.4.5 List.
- **Page sweep (E)**: Settings is a grouped Form in 1.4.5: no page heading, the form centred at 704 pt,
  sections filled `#EAE8E1` (radius 12, no border), hairlines and labels 10 pt in, text fields plain and
  right-aligned, a stepper's value right after its title (`LabeledContent` in the Stepper label). Setup
  uses the same sections. S2 compact Shared SSD value ends at the right edge (App.swift `row` Spacer);
  Tools' missing-tool hairlines are 12 pt in (`Hair`). Overview, Board, Quota, Workers, History, About,
  the S20 sheet and S2 matched the 1.4.5 captures apart from the chrome above and were left as they are.
