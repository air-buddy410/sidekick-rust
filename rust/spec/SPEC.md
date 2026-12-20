# sidekick (Rust v1)

`sidekick` hands heavy, rerunnable jobs from one Mac (the host) to worker Macs over ssh, with slots per
worker, a queue when every slot is taken, and the host itself when every worker is off. v1 is the core CLI
of the bash Sidekick 1.4.5 (`cli/sidekick`), ported to Rust with the same files, state and output, so the
app and the existing harness keep working. The user runs it in a project folder inside `dataRoot`; the app
and other tools call `claim`, `release`, `switch`, `check` and `status`.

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
- Environment: `SIDEKICK_AUTO_REAL` (`run --auto`), `SIDEKICK_HOME` (default `~/Library/Application Support/Sidekick`), `SIDEKICK_CONFIG`
  (default `$SIDEKICK_HOME/config.json`), `SIDEKICK_LABEL`, `SIDEKICK_QUEUE_POLL` (seconds between queue
  polls, default 2), `SIDEKICK_TIMEOUT` (the 120 s cap for a send over vpn, default `/usr/bin/timeout`).
- Files: `config.json` (`version`, `role` host|worker, `dataRoot`, `workers[]` with `name`, `lan`,
  `cable`, `vpn`, `tags`, `maxJobs` 1-8 (default 2), `kind`; `queue.waitMinutes` (default 60, 0 = no
  queue), `run.vpnMaxMB` (default 50, 0 = no limit), `syncExclude` (default `node_modules`, `.DS_Store`),
  `pollSeconds`, `forwardPorts`, `share.url`), and the state under `$SIDEKICK_HOME/state`.
- Commands it calls: `ssh` (BatchMode, ConnectTimeout 3), `rsync`, `md5`, `pkill`, `ping`, `df`, `bash`
  for the metrics, `system_profiler`; on a worker, through ssh, `caffeinate` and `sysctl`.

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
  `cable/<worker>`, `cleanup/<worker>`, `claim-busy.log`, `logs/<id>.log`; on a worker
  `~/.sidekick/running.json` and `~/.sidekick/switch.json`.

## Errors

Every message goes to stderr as `sidekick: <message>`.

- No arguments or an unknown command: the usage text, exit 2.
- A command not in v1 (`tools files board usage quota health clean watch telegram update awake stats mcp
  doctor ssh-test find-cable find-vpn remount config app`): `<cmd> is not ported to Rust yet (v1)`, exit 2.
- Config: `no config at <path> (see config.example.json)`, `config is not valid JSON or has no version`,
  `config: role must be host or worker`, `config: a host needs at least one worker`,
  `config: duplicate worker name '<n>'`, `config: workers[<i>].maxJobs must be 1-8`, and every other
  `config: ...` check of bash `load_conf`; exit 2.
- `'<cmd>' needs role host` (exit 2) for every command but `run` and `status` on a worker.
- `unknown worker: <w>`, `no worker has tag '<t>'`, `run: unknown option <o> (...)`,
  `claim needs <worker|host> and --label`, `claim: --pid must be a number`, `claim: pid <n> is not running`,
  `release: unknown id: <id>`, `release: --exit must be a number`: exit 2.
- `<worker> is busy` (claim on a full worker, also logged in `claim-busy.log`), `<worker> is off ...`,
  `pid <n> ended while waiting`, `<worker> went off while waiting`: exit 1.

## Out of scope

The commands listed above as not in v1, the macOS app, the web page, Telegram and the MCP server. Paths
other than ssh BatchMode (cable, lan, vpn are all ssh aliases, as in bash).

## Open questions

None. The choices the brief (2026-12-20) left to the implementer are in `../DECISIONS.md`.
