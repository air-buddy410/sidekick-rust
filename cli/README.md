# sidekick CLI

Runs a heavy, rerunnable command on a worker Mac and pulls the results back. When every worker slot is taken, the
command waits in a queue; it runs on this Mac only when every worker is off. One native binary, with rsync, OpenSSH,
plutil, caffeinate and `/usr/bin/jq` (macOS 15 for `doctor`, `mcp`, `quota`, `health` and `stats`) from macOS. No
other dependencies.

```sh
cd /Volumes/Work/my-video          # must be inside dataRoot
sidekick run npx hyperframes render . -o out.mp4
sidekick run --tag render blender -b scene.blend -a
sidekick run --on studio make
sidekick switch macbook off        # taking the laptop out
sidekick check                     # macbook on cable
sidekick status --json             # what the app reads
sidekick tools                     # tools missing on each worker; `tools sync` installs them
sidekick doctor                    # every prerequisite, with one fix command per failure
sidekick ssh-test macbook-lan      # one alias, BatchMode, JSON with a fix
sidekick config set < new.json     # validate, keep config.json.bak, replace atomically (what the app uses)
sidekick run --label "render teaser" make   # label shown in the app, history and Telegram
id=$(sidekick claim macbook --label "CI app" --quiet); …; sidekick release "$id" --exit $?
sidekick claim macbook --label "CI app" --wait   # wait in the queue instead of exit 1
sidekick files sync macbook        # copy config files[] to the worker, keeping a backup
sidekick board --json              # agents waiting, working, done, stuck
sidekick web url [--json]          # phone address from tailscale serve status; read only, exit 1 = not ready
sidekick usage                     # 9router requests and tokens today, as a table (--json for JSON)
sidekick quota [--json] [--keychain]   # model quota from the CLI logins on each Mac, read only
sidekick quota set openrouter < key.txt   # OpenRouter key into Keychain, checked with OpenRouter first
sidekick health [<worker>] [--json]    # heat, disk, load, macOS, battery per worker
sidekick health updates macbook    # `softwareupdate -l` on an idle worker; installs nothing
sidekick health settings macbook   # open Software Update in System Settings on the worker
sidekick stats [<worker>] [--json] # job time spent in each worker, from the history
sidekick app push macbook          # copy this Mac's Sidekick.app to an idle worker, old one kept as Sidekick.app.old
sidekick update --check [--json]   # 1.3.3: is there a newer release? exit 10 yes, 0 no; one GET to api.github.com
sidekick update [--force]          # install it: sha256 + signature checked, waits for jobs (--force: not), Sidekick.app.old kept
sidekick update sync [--json]      # host: app push to every idle worker older than this Mac (watch does this by itself)
sidekick awake                     # on a worker: hold sleep off while its switch is on (on by default, needs the sudo rule; worker.disableSleep false = off)
sidekick awake off                 # on a worker: let it sleep again
sidekick awake rule                # print the one sudoers line the app installs
sidekick telegram set < token.txt  # bot token into Keychain; then `telegram link` and `telegram test`
sidekick watch install             # Telegram + parity loop as a LaunchAgent on the host
sidekick mcp                       # MCP server on stdio (see ../README.md)
```

`sidekick` with no arguments prints every command.

## How a worker is picked
1. `--on <name>`
2. `--tag <tag>`: only workers with that tag
3. otherwise: workers that are on and have a free slot, fewest running jobs first, then lowest 1-minute load

Each worker runs up to `maxJobs` jobs at once (default 2). Paths are tried cable → LAN → VPN for each worker.

When every candidate is full, `run` waits in a queue, oldest first. It prints that it is waiting and keeps polling:

- a slot frees up: the job runs there, and the history line has `queuedAt` and `waitMs`;
- `queue.waitMinutes` passes (default 60): exit 4, the job runs nowhere, the history line says `expired`;
- every worker it waited for goes off: the job runs on this Mac (`all-off`).

If every candidate is off from the start, the job runs on this Mac at once. With `queue.waitMinutes` 0 there is no
queue: a full worker sends the job to this Mac (`all-busy`), as in 1.2.

`claim` does not queue. It exits 1 at once when the worker is full, or when a queued `run` is next in line for the
free slot, and writes one line to `state/claim-busy.log` (time, worker, `full` or `turn`, label). With `--wait` it
waits in the queue like `run`, exits 1 when the wait limit passes, the worker goes off, or the `--pid` process ends.
`claim --exclusive` takes every slot or nothing.

## Config keys added in 1.3
In the host config unless noted. The full reference is in `docs/BSD.md`.

| Key | Default | Meaning |
|---|---|---|
| `workers[].maxJobs` | 2 | jobs at once on that worker, 1-8 |
| `queue.waitMinutes` | 60 | longest wait in the queue, 0-1440; 0 = no queue |
| `quota.auto` | true | `watch` and the app read quota every `quota.minutes` |
| `quota.minutes` | 5 | at most one request per source in this time, 5-1440 |
| `quota.lowPct` | 10 | warn when this percent or less is left in a window, 0 = off |
| `quota.exclude` | empty | sources not read on this Mac: `codex`, `claude`, `openrouter` |
| `quota.keychain` | false | read the Claude Code login from the Keychain; `quota --keychain` turns it on |
| `quota.claudeConfigDir` | not set | absolute path of a Claude Code config folder other than `~/.claude` |
| `run.vpnMaxMB` | 50 | 1.3.5, host: `run` over a worker's vpn path sends only under this many MB (after `syncExclude`) and stops a send after 120 s; else another worker or the host (`vpn-large`, `vpn-slow`). 0 = no size or time limit. 0-102400 |
| `run.minDiskGB` | 15 | host: a worker with less than this many GB free gets no job; another worker takes it, else `run` exits 4 and nothing runs. 0 = no limit. 0-1000 |
| `worker.keepAwake` | false | worker config: keep awake on power while the app runs |
| `worker.disableSleep` | true | worker config: `awake` holds sleep off while the switch is on (needs `awake rule`; without it only a warning). false = off. On by default since 1.3.1: tested on one MacBook Air (macOS 27.2), switch off/on and quit/reopen; the below-20% battery guard is not tested yet. From 1.3.5 only on power; on battery it holds only while a job runs (`job`), otherwise `on-battery`. The app writes the user's choice either way; no key = the default |
| `update.auto` | true | 1.3.3, any Mac: check for a new release at most once a day (`watch` on the host, the app otherwise). Installs nothing |
| `update.syncWorkers` | true | 1.3.3, host: copy the host's app to every worker that is older and idle. false = off |

## Setup
An agent can do this for you: see [../INSTALL-AGENT.md](../INSTALL-AGENT.md).
1. Each worker gets passwordless ssh from the host. Put the aliases in `~/.ssh/config`. Sidekick only stores alias
   names and never reads keys.
2. Copy `config.example.json` to `~/Library/Application Support/Sidekick/config.json` and edit it.
3. Keep projects inside `dataRoot`. Runs from anywhere else exit with code 3, so nothing lands outside the drive
   you chose.

## Files
`~/Library/Application Support/Sidekick/` (or `$SIDEKICK_HOME`): `config.json`, `state/jobs.jsonl` (history),
`state/switch/<worker>`, `state/logs/<job>.log`, `state/queue/` (one file per waiting job), `state/claim-busy.log`,
`state/quota.json`, `state/health/<worker>.json`. On a worker, `~/.sidekick/` holds what the host reads and writes
there (`running.json`, `switch.json`, `quota.json`, `awake.json`). The schema is in `docs/BSD.md`.

Do not put secrets in command arguments: commands are stored as typed in the history.

## Tests
`tests/compat/cli.sh` runs the frozen 1.4.5 harness without a second Mac (fake ssh/rsync map each worker to a local
folder).
