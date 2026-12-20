# sidekick (Rust v1)

`sidekick` hands heavy, rerunnable jobs from one Mac (the host) to worker Macs over ssh, with slots per
worker, a queue when every slot is taken, and the host itself when every worker is off. v1 is the core CLI
and the twelve system commands of the bash Sidekick 1.4.5 (`cli/sidekick`), ported to Rust with the same
files, state and output, so the app and the existing harness keep working. The user runs it in a project
folder inside `dataRoot`; the app and other tools call `claim`, `release`, `switch`, `check` and `status`.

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
- Environment: `SIDEKICK_AUTO_REAL` (`run --auto`), `SIDEKICK_HOME` (default `~/Library/Application Support/Sidekick`), `SIDEKICK_CONFIG`
  (default `$SIDEKICK_HOME/config.json`), `SIDEKICK_LABEL`, `SIDEKICK_QUEUE_POLL` (seconds between queue
  polls, default 2), `SIDEKICK_TIMEOUT` (the 120 s cap for a send over vpn, default `/usr/bin/timeout`),
  `SIDEKICK_AWAKE_RULE` (default `/etc/sudoers.d/sidekick-awake`), `SIDEKICK_SUHU` (worker thermal reader),
  `SIDEKICK_APP` / `SIDEKICK_APP_REMOTE` (default `/Applications/Sidekick.app` / `/Applications`),
  `SIDEKICK_STATS_NOW` (epoch used for the stats week).
- Files: `config.json` (`version`, `role` host|worker, `dataRoot`, `workers[]` with `name`, `lan`,
  `cable`, `vpn`, `tags`, `maxJobs` 1-8 (default 2), `kind`; `queue.waitMinutes` (default 60, 0 = no
  queue), `run.vpnMaxMB` (default 50, 0 = no limit), `syncExclude` (default `node_modules`, `.DS_Store`),
  `pollSeconds`, `forwardPorts`, `share.url`, `tools.exclude`, `tools.versions[]`, `files[]`),
  `config.json.bak`/`config.json.baru` during `config set`, `~/.ssh/config` (find-vpn, with `.bak-sidekick`),
  and the state under `$SIDEKICK_HOME/state` (`path/<worker>`, `cable/<worker>`, `health/<worker>.json`,
  `health/at`, `heavy.jsonl`, `heavy/*`, `cleanup/<worker>`, …); on a worker
  `~/.sidekick/running.json`, `~/.sidekick/switch.json`, `~/.sidekick/awake.json`, `~/.sidekick/push`.
- Commands it calls: `ssh` (BatchMode, ConnectTimeout 3), `rsync`, `md5`, `pkill`, `ping`, `df`, `bash`
  for the metrics and inventories, `system_profiler`; on a worker, through ssh, `caffeinate`, `sysctl`,
  `pmset`, `softwareupdate`, `open`, `fdesetup`, `sw_vers`, `defaults`, `osascript`, `pgrep`, `plutil`,
  `ifconfig`, `mount`, `shasum`, `ps`; on the host `shasum`, `curl`, `tailscale`, `nc`, `scutil`, `bash`
  for `brew`/`npm`/`uv`, and `sudo` (awake).

## Outputs

- `run`: the command's own output and exit code. It runs on a worker (folder copied with rsync to
  `~/.sidekick/work/<name>-<md5 8>[-<slot>]`, results pulled back with `rsync -a -u`, the copy cleaned
  except `syncExclude`) or on the host (`fallback: true`); one line on stderr says why it is on the host.
  Exit 3 outside `dataRoot` or not writable (recorded `rejected`), 4 after waiting `queue.waitMinutes`
  (recorded `expired`, run nowhere), 130 when stopped by INT/TERM/HUP (recorded `interrupted`).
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

## Errors

Every message goes to stderr as `sidekick: <message>`.

- No arguments or an unknown command: the usage text, exit 2.
- A command not ported yet (`board usage quota clean watch telegram update mcp auto web`): `<cmd> is not
  ported to Rust yet (v1)`, exit 2, before the config is read.
- Config: `no config at <path> (see config.example.json)`, `config is not valid JSON or has no version`,
  `config: role must be host or worker`, `config: a host needs at least one worker`,
  `config: duplicate worker name '<n>'`, `config: workers[<i>].maxJobs must be 1-8`, and every other
  `config: ...` check of bash `load_conf`; exit 2.
- `'<cmd>' needs role host` (exit 2) for every command but `run`, `status` and `awake` on a worker;
  `'awake' needs role worker` (exit 2) for `awake` on a host unless the argument is `rule`.
- `unknown worker: <w>`, `no worker has tag '<t>'`, `run: unknown option <o> (...)`,
  `claim needs <worker|host> and --label`, `claim: --pid must be a number`, `claim: pid <n> is not running`,
  `release: unknown id: <id>`, `release: --exit must be a number`, `files[<i>]: path and from must be
  ~/<path> without . or .. parts`, `remount` without `share.url` (`config: share.url is not set`),
  `find-cable` without `workers[<i>].cable`, `health updates <w>` on a busy worker (exit 4), `app push` on a
  worker with no slot (exit 4): exit 2 unless noted.
- `<worker> is busy` (claim on a full worker, also logged in `claim-busy.log`), `<worker> is off ...`,
  `pid <n> ended while waiting`, `<worker> went off while waiting`: exit 1.

## Out of scope

The commands listed above as not ported yet, the macOS app, the web page, Telegram and the MCP server. Paths
other than ssh BatchMode (cable, lan, vpn are all ssh aliases, as in bash).

## Open questions

None. The choices the brief (2026-12-20) left to the implementer are in `../DECISIONS.md`.
