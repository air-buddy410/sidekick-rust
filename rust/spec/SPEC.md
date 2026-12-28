# sidekick (Rust v1)

`sidekick` hands heavy, rerunnable jobs from one Mac (the host) to worker Macs over ssh, with slots per
worker, a queue when every slot is taken, and the host itself when every worker is off. v1 is the core CLI,
the twelve system commands, the five data/operations commands (`board`, `usage`, `quota`, `clean`,
`telegram`), the wave C2a commands (`auto`, `mcp`, `web url`, `update`) and wave C2b `watch` (with its
web page and LaunchAgent) of the bash Sidekick 1.4.5 (`cli/sidekick`), ported to Rust with the same files,
state and output, so the app and the existing harness keep working. The user runs it in a project folder inside `dataRoot`; the app and other tools call `claim`,
`release`, `switch`, `check` and `status`.

## Inputs

- Arguments:
  - `run [--on <worker>] [--tag <tag>] [--label <t>] [--auto] [--] <command...>`: run the command for the
    current folder; `SIDEKICK_LABEL` is the default label. `--auto` is how the 1.4 shims call it: outside
    dataRoot or in a folder with `.sidekick-local` it runs the real program here (`SIDEKICK_AUTO_REAL`, else
    the command; with `SIDEKICK_AUTO=0`, no job line); otherwise it never runs on the host while a worker is
    up (`queue disabled` exit 4, too big for vpn or a failed send exit 1) and its start line has `"auto":true`.
  - `claim <worker|host> --label <t> [--cmd <t>] [--quiet] [--pid <n>] [--wait] [--exclusive]`
    (`--pid` defaults to the caller).
  - `release <id> [--exit <n>]`, `switch <worker> on|off`, `check [<worker>]`, `status [--json]`, `version`.
  - `tools [sync] [--json] [<worker>]`, `files [sync] [--json] [<worker>]`: compare host/worker inventories
    (`brew`, `cask`, `npm`, `uv`, `tools.versions` agent checks) or the config's `files[]` (`path` and optional
    `from`, both `~/<path>` without `.`/`..`); `sync` fixes/copies and keeps backups.
  - `doctor [--json]`: one row per prerequisite (host and every worker) with one fix per failure; exit 1 if
    any check failed. `ssh-test <alias>`: JSON `{alias, ok, error, fix}` for `ssh <alias> true`.
  - `find-cable <worker>`, `find-vpn <worker> [<tailscale ip|name>]`, `remount <worker>`.
  - `config set` (config JSON on stdin): validate, back up to `config.json.bak`, replace atomically.
  - `awake [--json] | awake off | awake rule` (worker, except `awake rule` runs anywhere): hold disablesleep.
  - `health [<worker>...] [--json]`, `health updates <worker>`, `health settings <worker>`.
  - `stats [<worker>] [--json]`: per-worker job totals and the last-7-days week.
  - `app push <worker>`: copy this Mac's `Sidekick.app` to an idle worker, keeping `Sidekick.app.old`.
  - `board [--json]`, `board answer|resume|close <id> [--json]`: read-only cards from the local agent
    harnesses (sidekick, hermes-kanban, orca, hermes-chat, claude-code, omp, codex, opencode, antigravity) plus
    `sessions` hints from Hermes Telegram sessions on the host; the three actions write one line to
    `state/actions.jsonl` and drive Hermes Kanban through `hermes kanban` (answer text on stdin).
  - `usage [--json]`: 9router requests and tokens since local midnight, per provider and model.
  - `quota [--json] [--keychain]`, `quota set openrouter` (key on stdin): model quota from the CLI logins on
    this Mac (codex, claude, openrouter, antigravity); read only, tokens only on stdin to curl/security.
  - `clean check|run [host|<worker>] [--json]` (`--auto` internal): disk cleanup with Mole on the named
    machines (default host and every worker), rebuildable caches only.
  - `telegram set|link|test`: bot token (stdin, Keychain), chat id from the first private message, one test
    message.
  - `auto on|off|status [--json]`: PATH shims in `~/.sidekick/shims` for the four default render commands and
    `auto.projects` patterns; `on` (host only) validates `auto.patterns`/`auto.projects` and keeps dropped
    shims as pass-through; `status` shows shim states and whether the folder is on PATH.
  - `web url [--json]`: phone page address from `tailscale serve status` (read-only; needs `web.port`; text
    exit 1 when not ready; runs on host or worker).
  - `mcp`: MCP server on stdio (JSON-RPC 2.0 per line; tools `status`, `check`, `switch`, `run`, `tools`);
    runs before the config is read.
  - `update --check [--json] [--auto]` (exit 10 = newer release), `update [--force]` (download, verify,
    swap with `Sidekick.app.old`), `update back|--back`, `update sync [--json]` (host): GitHub release
    checks and app install/rollback; `update --check`, `update` and `update back` work on every role.
  - `watch [install|uninstall|--once]`: the host loop (one pass with `--once`): Telegram outbox, jobs,
    problems/health, quota, parity, summary, clean, heavy work, board + worker board copy, detached quota/
    health/update checks and sync round, static page on the `web.port` read at startup (a later config edit
    neither moves nor stops it) or login page through the built-in login server (hidden `web-serve`;
    `web.login` reloaded each cycle); `install` writes `~/Library/LaunchAgents/io.github.sidekick.watch.plist`
    and bootstraps it (host only), `uninstall` removes it. One instance through the `state/watch/pid` symlink.
- Environment: `SIDEKICK_AUTO_REAL` (`run --auto`), `SIDEKICK_HOME` (default `~/Library/Application Support/Sidekick`), `SIDEKICK_CONFIG`
  (default `$SIDEKICK_HOME/config.json`), `SIDEKICK_LABEL`, `SIDEKICK_QUEUE_POLL` (seconds between queue
  polls, default 2), `SIDEKICK_TIMEOUT` (the 120 s cap for a send over vpn, default `/usr/bin/timeout`),
    `SIDEKICK_AWAKE_RULE` (default `/etc/sudoers.d/sidekick-awake`), `SIDEKICK_SUHU` (worker thermal reader),
  `SIDEKICK_APP` / `SIDEKICK_APP_REMOTE` (default `/Applications/Sidekick.app` / `/Applications`),
  `SIDEKICK_AUTO` / `SIDEKICK_JOB` / `SIDEKICK_AUTO_REAL` (shims and `run --auto`),
  `SIDEKICK_UPDATE_API` / `SIDEKICK_UPDATE_DL` (default GitHub release API/download bases),
  `SIDEKICK_UPDATE_POLL` (seconds while waiting for host jobs, default 5), `SIDEKICK_RUBY` (optional
  Ruby swap-helper override; by default `update` uses `renamex_np` directly),
  `SIDEKICK_STATS_NOW` (epoch used for the stats week), `SIDEKICK_QUOTA_API_CODEX` / `_CLAUDE` /
  `_OPENROUTER` / `_ANTIGRAVITY` (provider base URLs), `SIDEKICK_TELEGRAM_API` (default
  `https://api.telegram.org`), `SIDEKICK_CLOCK` (`YYYY-MM-DD HH:MM`, fixes board/quota time in tests),
  `SIDEKICK_BOARD_TIMEOUT` (seconds per board source, default 5), `SIDEKICK_BOARD_MAXBYTES` (cap for
  `state/board-worker.json`, default ARG_MAX/4, at most 262144), `SIDEKICK_HEAVY_NOW` (epoch used by one
  `watch` heavy sample), `SIDEKICK_DSCL` / `SIDEKICK_WEB_USER` / `SIDEKICK_WEB_IDLE` (login web server),
  `SIDEKICK_HERMES_PATHS`,
  `SIDEKICK_MO_PATHS`, `SIDEKICK_VIA` / `SIDEKICK_ACTOR` (actions.jsonl), `CODEX_HOME`, `XDG_DATA_HOME`.
- Files: `config.json` (`version`, `role` host|worker, `dataRoot`, `workers[]` with `name`, `lan`,
  `cable`, `vpn`, `tags`, `maxJobs` 1-8 (default 2), `kind`; `queue.waitMinutes` (default 60, 0 = no
  queue), `run.vpnMaxMB` (default 50, 0 = no limit), `run.minDiskGB` (default 15, 0 = no limit),
  `syncExclude` (default `node_modules`, `.DS_Store`),
  `pollSeconds`, `forwardPorts`, `share.url`, `tools.exclude`, `tools.versions[]`, `files[]`,
  `web.port`, `auto.patterns[]`, `auto.projects{}`, `update.auto`, `update.syncWorkers`),
  `config.json.bak`/`config.json.baru` during `config set`, `~/.ssh/config` (find-vpn, with `.bak-sidekick`),
  and the state under `$SIDEKICK_HOME/state` (`path/<worker>`, `cable/<worker>`, `health/<worker>.json`,
  `health/at`, `heavy.jsonl`, `heavy/*`, `cleanup/<worker>`, `actions.jsonl`, `clean/<machine>.json`,
  `quota.json`, `board.json` (previous source failure times), `board-worker.json`/`board-sent/<worker>`,
  `watch/outbox/*.{info,fail}`, `watch/{pid,seen,problems,quota-low,quota-at,parity,parity-at,machines-key,
  summary-day,login-fails,heavy.ps.*}`, `watch/{web.log,clean.log,quota.err,health.err,update.err}`,
  `watch/index-worker.html`, `web/{index.html,board.json}`, `update.json`, `update/at`, `update/told`,
  `update/sync.json`, `update/sync.pid`,
  `update/<version>/` download folder, …); on a worker `~/.sidekick/running.json`, `~/.sidekick/switch.json`,
  `~/.sidekick/awake.json`, `~/.sidekick/push`, `~/.sidekick/quota.json`, `~/.sidekick/board.json`; under
  `$HOME`, `~/.sidekick/shims/` (files 755, folder 700, `.on` marker), `~/Library/Logs/Sidekick/update.log`
  and `~/Library/LaunchAgents/io.github.sidekick.watch.plist`; next to the binary `web/index.html` (page
  template) and `web/server.rb` (reference copy for the compat harness), copied from `rust/web/` at build
  like bash `$(dirname "$SELF")/web`);
  next to the app `Sidekick.app.new` and `Sidekick.app.old`; under
  `$HOME`: `~/.9router/db/data.sqlite`, `~/.codex/auth.json`, `~/.claude/.credentials.json`,
  `~/.gemini/oauth_creds.json`, `~/.hermes/*` (read-only, including `kanban.db`, `state.db`),
  `~/.claude/projects/*/*.jsonl`, `~/.omp/agent/sessions/*/*.jsonl`, `~/.codex/sessions/**`,
  `~/.local/share/opencode/opencode.db`, `~/.gemini/antigravity-cli/conversations/*.db`,
  `~/.config/mole/whitelist` and `clean-list.txt`.
- Commands it calls: `ssh` (BatchMode, ConnectTimeout 3), `rsync`, `md5`, `pkill`, `ping`, `df`, `bash`
  for the metrics, inventories and `CLEAN_SH`, `system_profiler`; on a worker, through ssh, `caffeinate`,
  `sysctl`, `pmset`, `softwareupdate`, `open`, `fdesetup`, `sw_vers`, `defaults`, `osascript`, `pgrep`,
  `plutil`, `ifconfig`, `mount`, `shasum`, `ps`; on the host `shasum`, `curl` (including `-K -` stdin config),
  `tailscale`, `nc`, `scutil`, `bash` for `brew`/`npm`/`uv`/`sysctl`, `sudo` (awake), `sqlite3` (read-only
  `-json`), `column`, `cksum`, `date`, `security` (Keychain), `hermes` (board actions), `orca`, `mo` and
  `taskpolicy` (clean, in `CLEAN_SH`), `git` (clean ignore check, in `CLEAN_SH`); for update/MCP `zipinfo`,
  `ditto`, `codesign`, `xattr`, `plutil`, `sw_vers`, `renamex_np` (native `RENAME_SWAP`; `ruby` only when
  `SIDEKICK_RUBY` is set), `launchctl`, `open`, `osascript`,
  `pgrep`, `pkill`, `curl` (GitHub API/downloads) and the single `self` binary for MCP tool calls; for
  `watch` also `jq` (the bash message/quota/heavy/board programs, so `watch` needs `jq` like bash 1.4.5),
  `getconf`, `id`, `ps` (through `bash -c` for exported test functions), `date`, `launchctl` and
  `plutil` (the static page is served in-process; no ruby/python fallback).

## Outputs

- `run`: the command's own output and exit code. It runs on a worker (folder copied with rsync to
  `~/.sidekick/work/<name>-<md5 8>[-<slot>]`, results pulled back with `rsync -a -u`, the copy cleaned
  except `syncExclude`) or on the host (`fallback: true`); one line on stderr says why it is on the host.
  Exit 3 outside `dataRoot` or not writable (recorded `rejected`), 4 after waiting `queue.waitMinutes`
  (recorded `expired`, run nowhere) or when every worker that is up has less than `run.minDiskGB` free, or
  one has and the others are busy with `queue.waitMinutes` 0 (recorded `rejected`, run nowhere), 130 when
  stopped by INT/TERM/HUP (recorded `interrupted`).
- `claim`: the job id on stdout. `release`: nothing. `switch`: `<worker>: on|off`.
- `check`: one line per worker, `<name> on <path>` | `<name> off manual` | `<name> off unreachable <since>`
  | `<name> off locked <since>`; exit 0 when one is on, 1 otherwise.
- `status`: one JSON line: `ts, role, dataRoot, dataFreeBytes, host{kind, metrics}, workers[]{name, kind,
  switch, reason, since, path, latencyMs, metrics, awake, busy, running, maxJobs, waiting}, queue[], jobs[]`.
  A metric that cannot be read is `null`. On a worker: `ts, role, metrics, awake, jobs`.
- Every job runs with `SIDEKICK_JOB=<id>`, on the host and on a worker. Its output goes to the terminal whole
  and to `logs/<id>.log` (cut at 50 MB, then the last 1 MB of each stream after a marker line); a reader that
  goes away stops the job with SIGPIPE.
- State files, the same as bash 1.4.5: `jobs.jsonl` (start and end lines; pruned past 1 MB to the last 2000
  lines and every line of the last 8 days), `running/<id>`, `lock/<worker>[.<k>]`
  (symlink to the owner pid), `queue/<epoch>-<pid>-<id>`, `switch/<worker>`, `path/<worker>`,
  `cable/<worker>`, `cleanup/<worker>`, `claim-busy.log`, `logs/<id>.log`, `health/<worker>.json` and
  `health/at`; on a worker `~/.sidekick/running.json`, `~/.sidekick/switch.json`, `~/.sidekick/awake.json`
  and the short-lived `~/.sidekick/push` mark.
- `tools`: text (`<worker>`, `  all the same` or `<missing|older|newer> <kind>: <name> (host v, worker v)`;
  `(host v, worker v)` omitted when missing) or JSON `{"workers":[{name,state,missing{brew,cask,npm,uv},
  older[],newer[]}]}`; `tools sync` runs the fixes (brew/npm/uv/agent `fix` with `{version}` replaced),
  warns on a newer brew/cask, and exits 1 if differences remain.
- `files`: text `<worker>` and `  <state> ~/<path>` (or `<worker>: <state>, skipped`) or JSON
  `{"workers":[{name,state,files:[{path,state}]}]}`; states `no-source|same|missing|differs|synced`.
- `doctor`: text `ok|warn|FAIL  <target> <check>` and `      fix: <fix>` or JSON
  `{"checks":[{target,check,ok,fix[,warn:true]}],"ok":true|false}`; `ssh-test`: one JSON line
  `{"alias", "ok", "error", "fix"}` (exit 1 with `ok:false`).
- `find-cable`: prints the worker's Thunderbolt address; `find-vpn`: prints the vpn alias and writes the
  Host block/config `workers[].vpn`; `remount`: `<worker>: mounted` or exit 1 with the share still unmounted.
- `config set`: `saved <path>`, exit 2 on an invalid config (nothing replaced).
- `awake`: `disablesleep <0|1> (<reason>)` (and the no-rule hint when no rule) or the `awake.json` document on
  `--json`; exit 1 when the sudo call failed. `awake rule` prints the single sudoers line.
- `health`: one text line per worker, or `{"ts", "workers":[...]}` on `--json`, exit 1 if any worker's state
  is `failed`; `health updates` runs `softwareupdate -l` only; `health settings` opens the Software Update
  pane on the worker.
- `stats`: JSON `{since, until, workers[{name,jobs,ok,failed,seconds,longest{label,seconds,day},days[]}],
  week{since,until,sidekickSeconds,hostHeavySeconds,heavyOverlapSeconds,sharePct,autoJobs,jobs,runningJobs,
  skipped[]}}`, or the per-worker text plus the last-7-days block (English/Indonesian).
- `app push`: `<worker>: app <version>, old app kept as Sidekick.app.old`; exit 4 when the worker is off or
  busy, 1 when the host has no app or the swap failed.
- `board`: one JSON line `{ts, lang, staleDays, waitMinutes, host, sessions[{profile, alias, chat, kind,
  title, messages, link, since}], sources[{name, ok, error, cards, since}], cards[{id, source, harness,
  agent, machine, title, state, since, reason, exit, open, …}], workers[], queue[], machinesAt,
  machines[]}`; cards sorted decide (oldest first) then working, done, stuck (newest first); sources that
  are not on this Mac (exit 3) are left out. `board answer|resume|close`: one line `<id>: <result>` or
  `--json` `{id, action, result}`, exit 4 when the task changed (`changed`/`children`) and 1 on failure
  (`failed`/`partial`/`no-hermes`); `actions.jsonl` mode 600 holds `{ts, via, actor, action, id, result,
  chars}` without the text.
- `usage`: JSON `{since, rows[{provider, model, requests, input, cached, output}]}` or the text table
  (`9router usage since <iso>`, columns PROVIDER MODEL REQUESTS INPUT CACHED OUTPUT, k/M units, `total`
  row); exit 1 when the database is missing or the query fails.
- `quota`: JSON `{ts, minutes, lowPct, machines[{name, state, ts, sources[{name, state, plan, checkedAt,
  okAt, retryAt, error, limited, windows[{name, usedPct, resetAt}], credits}]}` (host, then workers; worker
  file `{ts, sources}`), or text lines `<machine> <source> <state>[ (<error>)]` with window/credits lines,
  or `<machine> <state> no CLI logged in`; `state/quota.json` and worker file mode 600.
- `clean`: `state/clean/<machine>.json` `{name, state, mole, diskFreeBytes, below, checkedAt, partial,
  auto{bytes, items}, report{bytes, items, groups}, error, last{ts, trigger, freedBytes, exit,
  error (failed only), autoFailed (true from a failed `--auto` cleanup until one works, else absent),
  work{removed, bytes, kept} (workers: old run folders)}}`; `check` prints per machine `state  mole [version]
  free N GB [cleanable …] [kept …] [partial] [error: …] [last cleanup failed: …]` or the
  `{ts, thresholdGB, machines[]}` JSON; `run` prints `<machine>: freed X GB, Y GB free` (exit 4 when busy/off,
  1 when failed or a worker's old run folders could not be checked, 0 ok).
- `telegram`: `set` saves the token and prints the bot username hint; `link` writes `telegram.chatId` and
  prints `linked chat <id>`; `test` sends one message (no output); `set` exit 2 on a malformed/rejected
  token, `link`/`test` exit 1 when no token/chat/message.
- `status` on the host includes the v1.4 board copy push to each on worker in its metrics ssh
  (`~/.sidekick/board.json` 600, folder 700, `state/board-sent/<worker>` after `board=ok`).
- `auto`: `on` prints `automatic send on. Shims: <dir>` and the `export PATH=...` line; `off` prints
  `automatic send off (shims stay …)` or simply `automatic send off` without a shim folder; `status` prints
  `automatic send: on|off`, `shims: <dir> (not )in this PATH` and `  <name>  <state>  <path>` rows, or JSON
  `{enabled, patterns, projects, shimDir, onPath, shims[{name, path, state}]}` (`state` ok|missing|stale).
  Each shim is a `/bin/sh` script calling `REAL` unless `.on` exists, stdio is a tty, `-i -`/`-i pipe:`/
  `pipe:0` appears, `SIDEKICK_AUTO=0` or `SIDEKICK_JOB` is set, or a default/project pattern matches; a match
  execs `SIDEKICK_AUTO_REAL=$REAL <self> run --auto -- <name> "$@"`.
- `web url`: JSON `{state, url, port, command}` with `state` `notailscale|off|down|ready` and `url` `null`
  unless a serve key exists (`:443` stripped); text prints only `url` when ready, else stderr
  `phone page <state>; turn it on with: <cmd>` and exit 1.
- `mcp`: each request line gets one response line (notifications with no id are silent): `initialize`
  `{protocolVersion, capabilities:{tools:{}}, serverInfo:{name:"sidekick", version}}`, `ping` `{}`,
  `tools/list` the five tool schemas, `tools/call` JSON-RPC result `{content:[{type:"text", text}], isError}`
  where text is the child's combined output (last 20000 bytes) plus `sidekick: timed out after <n>s` and
  `(exit <rc>)` when nonzero; argument errors are `-32602`, unknown methods `-32601`, bad JSON `-32700`.
- `watch`: log lines on stdout `<iso> <message>` (`queued: …`, `queued: daily summary <day>`,
  `queued: web login locked`, `watch started (pid <pid>)`, `web page on 127.0.0.1:<port> (pid <pid>)`,
  `web page with login on 127.0.0.1:<port> (pid <pid>)`, `clean: <m> below <th> GB, starting cleanup`,
  `parity: <n> synced (<c> differed, exit <rc>)`, `telegram send failed, will retry`,
  `dropped a message older than <max>s`, `jobs.jsonl unreadable, nothing sent`,
  `quota.json unreadable, no quota message`); `watch --once` runs one cycle, removes the pid lock and stops
  the web page it started;
  `watch install` prints `watch installed: <plist>` after `launchctl bootstrap`, `watch uninstall` prints
  `watch removed` after `launchctl bootout`. On a worker `watch --once` only copies a host board copy
  (`~/.sidekick/board.json` with `readOnly:true`) into `state/board.json` and serves its page with
  `data-role="worker"`, never reads its own harness. The static page is `state/web/index.html` plus
  `state/web/board.json` (cards without `ask/actions/chat`, without `quota` and `sessions`); with
  `web.login=true` those public copies are removed and `state/web` is served by the built-in login server.
- `update --check`: writes `state/update.json` `{checkedAt, okAt, error, current, cli, latest, available,
  publishedAt, url, notes, digest, blocked, devCli}` (same bytes as `--json`), prints available/up-to-date
  text or `update check failed: <err>`, exit 10 when newer; `update` logs stages to stdout and
  `~/Library/Logs/Sidekick/update.log` (`downloading`, `sha256 matches`, `bundle checked`, wait line,
  `installed Sidekick <v> (swap|two moves); old app kept as Sidekick.app.old`, `app opened again`, …), and
  `update back` logs `going back: Sidekick <v> to <bo>` / `now Sidekick <bo>; …`; `update sync` outputs
  `{ts, target, workers[{name, app, state, reason, since}]}` or `  <name>: <state>[ <reason>][ (app <v>)]`
  rows (states same|newer|pushed|pending|failed|unknown) and queues one Telegram outbox message per version.

## Errors

Every message goes to stderr as `sidekick: <message>`.

- No arguments or an unknown command: the usage text, exit 2.
- Config: `no config at <path> (see config.example.json)`, `config is not valid JSON or has no version`,
  `config: role must be host or worker`, `config: a host needs at least one worker`,
  `config: duplicate worker name '<n>'`, `config: workers[<i>].maxJobs must be 1-8`, and every other
  `config: ...` check of bash `load_conf`; exit 2.
- `'<cmd>' needs role host` (exit 2) for every command but `run`, `status`, `board`, `usage`, `quota`, `web`,
  `watch` (except `watch install`) and `awake` on a worker; `'update sync' needs role host` (exit 2) on a
  worker; `'awake' needs role worker`
  (exit 2) for `awake` on a host unless the argument is `rule`; `mcp` runs before the config is read.
- `unknown worker: <w>`, `no worker has tag '<t>'`, `run: unknown option <o> (...)`,
  `claim needs <worker|host> and --label`, `claim: --pid must be a number`, `claim: pid <n> is not running`,
  `release: unknown id: <id>`, `release: --exit must be a number`, `files[<i>]: path and from must be
  ~/<path> without . or .. parts`, `remount` without `share.url` (`config: share.url is not set`),
  `find-cable` without `workers[<i>].cable`, `health updates <w>` on a busy worker (exit 4), `app push` on a
  worker with no slot (exit 4): exit 2 unless noted.
- `<worker> is busy` (claim on a full worker, also logged in `claim-busy.log`), `<worker> is off ...`,
  `pid <n> ended while waiting`, `<worker> went off while waiting`: exit 1.
- C1 commands: `board <answer|resume|close>: id must look like hermes-kanban:t_abc123`, `board <a> runs on
  the host only`, `board answer: the answer is empty`, `board <a>: text is longer than 2000 characters`
  (exit 2); `clean: usage: sidekick clean check|run [host|<worker>] [--json]`, `clean: unknown option <o>`
  (2), `another cleanup is running` (4), `<m>: <state>, not cleaned` / `<m>: busy, not cleaned` (4),
  `<m>: cleanup failed: <err>` (1); `usage` missing DB `9router database not found: <db>` (1);
  `quota set openrouter` rows `that is not an OpenRouter API key` / `OpenRouter rejected the key` (2),
  `cannot save the key in the Keychain` (1); `telegram` `that is not a bot token (digits:letters)` /
  `Telegram rejected the token` (2), `no token yet: sidekick telegram set`, `cannot save the token in the
  Keychain`, `no private message to the bot yet; send it one, then run this again`, `cannot save
  telegram.chatId`, `no chat yet: sidekick telegram link`, `sending failed (no network, or the bot was
  blocked)` (1).
- C2a commands: `auto` config errors (`config: auto.patterns must be a subset of: …`,
  `config: auto.projects must map at most 50 folders to pattern lists`,
  `config: auto.projects keys must be absolute paths`,
  `config: auto.projects patterns: program name, then words; * only at the end of an argument word`,
  `config: auto.projects folder <dir> does not exist|is outside dataRoot`, `dataRoot <dir> is not reachable`)
  and lock/write/publish errors (`another 'auto on' or 'auto off' is running`, `cannot create <dir>`,
  `cannot write the shim for <name>`, `could not publish the shims; automatic send stays off (run 'sidekick
  auto on' again)`) exit 1 or 2 as in bash; `web.port is not set` (2), `phone page <state>; turn it on with:
  <cmd>` (1); `SIDEKICK_UPDATE_API must be https on api.github.com, github.com or a githubusercontent.com
  host` (2), `update check failed: <err>` (1), `update sync is already running` (1), `no Sidekick app at
  <app> on this Mac` (1), `no app at <app>` (1), `no older app at <app>.old; nothing to go back to` (4),
  `this CLI runs from a git checkout (<dir>); update it with: git pull` (4), `no Sidekick app at <app>;
  download it yourself: <url>` (4), `Sidekick cannot replace <app> on this Mac (no write access); download it
  yourself: <url>` (4), `update check failed: <err>` (1), and the download/bundle refusals (`download of <f>:
  HTTP <code>`, `refused address …`, `second redirect …`, `sha256 of <f> does not match; nothing was changed`,
  `SHA256SUMS has no line for <f>; nothing was changed`, `the zip holds something besides Sidekick.app; …`,
  `the zip has a .. path; …`, `the zip has a symlink; …`, `cannot unpack the zip; …`, `downloaded bundle
  refused: <why>; nothing was changed`, `cannot copy the new bundle next to <app>; nothing was changed`,
  `cannot move the old app aside; nothing was changed`, `cannot move the new app in; the old app is back`).
  MCP argument failures are JSON-RPC `-32602` errors, not stderr.
- C2b `watch`: `watch needs /usr/bin/jq (macOS 15 or later)`, `watch is already running (pid <p>)`,
  `cannot take <path>`, `cannot create <log dir>`, `cannot write <plist>`, `launchctl bootstrap failed; see
  `<log>` (exit 1 or 2 as in bash); `watch <bad>` prints the usage text and exits 2.

## Out of scope

The macOS app. The login web server is in the binary (hidden `web-serve`, wave C2c); `cli/web/server.rb`
stays as the shipped `rust/web/server.rb` reference copy for the compat harness. `watch`'s loop, LaunchAgent
install/uninstall, state files, board/quota/clean/update cycles, Telegram outbox and static page selection
are in Rust. Paths other than ssh BatchMode (cable, lan, vpn are all ssh aliases, as in bash).

## Open questions

None. The choices the briefs (2026-12-20, 2026-12-21 C2b, 2026-12-21 C2c) left to the implementer are in
`../DECISIONS.md`.
