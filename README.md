# Sidekick

[Bahasa Indonesia](README.id.md)

Sidekick lets one Mac (the host) hand heavy, rerunnable jobs to one to three other Macs (workers) on the same desk.
A render, a build or an export runs on the least busy worker and the results come back into the same folder. Each
worker takes two jobs at a time by default. When every slot is taken, the job waits in a queue for up to 60 minutes.
If every worker is off or unreachable, the job runs on the host instead, so nothing waits on a laptop that left the
room.

It has two parts, built together as one macOS app bundle:

- `sidekick`, a single native binary that sends jobs, keeps the history, checks the setup, serves both web pages and
  runs the MCP server. Agents and scripts use it; the app carries its own copy.
- Sidekick.app, a menu bar app that shows each worker's link (Thunderbolt, LAN or VPN), the shared drive, forwarded
  ports, load and running jobs, with a switch per worker.

![Menu bar panel with three workers (demo data)](docs/screenshots/menu.png)

![Overview window (demo data)](docs/screenshots/overview.png)

The screenshots come from the app's demo mode (`-demo 3w-normal`), not from a real setup.

## How we use it

Sidekick started on one desk with two Macs. A Mac mini M4 (16 GB) runs all day: a team of AI agents built on
[Hermes Agent](https://github.com/NousResearch/hermes-agent), a local model proxy and the shared project drive. A
MacBook Air M4 (16 GB) sits next to it on a Thunderbolt cable. Before Sidekick, every render and test run landed on
the Mac mini while the MacBook sat idle.

The setup now:

- The MacBook mounts the Mac mini's external SSD over SMB. Projects live there, so both Macs see the same folders.
  `sidekick run` copies the job folder to the worker, runs it there and copies the results back.
- The agents call `sidekick run` for heavy work: video renders, voice-over generation and builds.
  When the MacBook leaves the desk, its switch goes off and the same command runs on the Mac mini.
- Our model proxy, [9router](https://github.com/decolua/9router), runs on the Mac mini only. Sidekick forwards its
  port (`forwardPorts`) to the worker over ssh, so agents on the MacBook reach the same models without the proxy
  being open to the network. Any local service can be forwarded the same way, and 9router is not required.
- Self-hosted GitHub Actions jobs for our private repos run on the MacBook too. The CI supervisor on the Mac mini
  asks `sidekick check` and takes the worker lock before it starts a runner there, so a render and a test run never
  share the laptop.

What we measured on this pair (single runs on our machines, not a benchmark):

| Job | Mac mini (host) | MacBook Air (worker) |
|---|---|---|
| Hyperframes render of a 46.7 s video | 46.1 s | 16.8 s |
| Test suite of about 2,750 tests: lint, typecheck, test, build (different commits) | 495 to 763 s | 372 to 420 s |

The Thunderbolt link measured 18.9 Gbit/s with iperf3 and 0.4 ms ping. Over Tailscale the same two Macs average
31 ms.

## Status

Version 1.4.7. The CLI and the app are in daily use on a two-Mac setup. The app, the CLI and both web pages are one
native Rust build for macOS 14 or later: Sidekick.app carries everything and needs no Swift or Ruby at runtime. It
reads the same `config.json`, state files and history as Sidekick 1.4.5, so existing settings and workers carry
over. The app has the menu bar, overview, history, tools, board, quota, worker health, settings, first-run setup,
open at login and an About panel (version, build, credits; in the menu bar panel). Download it from
[Releases](https://github.com/air-buddy410/sidekick-rust/releases/latest) (zip or dmg, Apple silicon) or build it
from source as shown below.

New in 1.4.7:

- **Claude work on the board**: the `claude-code` source reads Claude Code sessions from every Claude Code config
  folder on the Mac — `~/.claude`, any `~/.claude*` folder with a `projects/` dir (such as `~/.claude-rc` used by
  `claude remote-control` from the Claude app and Claude Duet), and `quota.claudeConfigDir` when set.

New in 1.4.6:

- Sub-agents from Hermes `delegate_task` show on the board for every bot (running, done, failed, stuck),
  read from the live transcript, next to the Kanban and chat cards.
- The app looks and moves like 1.4.5: title-less unified window bar, the 200 pt sidebar in its own colour,
  round toolbar buttons (sidebar toggle, Refresh), hover states, 200 ms crossfades and the "Checked hh:mm"
  capsule.
- The Dock tile is there from launch and a click on it reopens the main window; a second launch of the same
  copy quits.
- `-snapshot <file.png>` draws the window, menu bar panel, update sheet or About to a PNG (review).

New in 1.4 (full list: [CHANGELOG.md](CHANGELOG.md)):

- Machines on the board: host and every worker with state, load, CPU, free RAM, slots used, waiting jobs and the
  running job. The board a worker shows is read-only.
- Jobs matching `auto.patterns` go to a worker on their own and wait in the queue when every slot is taken; heavy
  work on the host is flagged from `ps` samples. `sidekick stats` reports the week.
- Long Hermes sessions: the host board lists Telegram sessions with more than 300 messages from the last two days,
  one row each, with no actions and no message content.
- Open the board on your phone with `sidekick web url` and the QR in Settings. On an iPad or a desktop the page
  shows the four columns side by side; a phone keeps the tabs.
- `sidekick update back` (and "Back to the old version…" in Settings) puts the previous app back in one step.
- Open at login works on ad-hoc signed builds through a per-user LaunchAgent, and the app now has a Dock tile.
- Refresh (⌘R) sits in the toolbar of every page, reads the board and the quota again, and shows a spinner plus a
  short "Checked hh:mm" line while it does.

New in 1.3:

- Job slots and a queue. A worker runs up to `workers[].maxJobs` jobs at once (1 to 8, default 2). When every slot
  is taken, `run` waits in a queue instead of running on the host. After `queue.waitMinutes` (default 60) it gives
  up with exit 4, runs nowhere and is listed as `expired`. If every worker it waited for goes off, it runs on the
  host. `queue.waitMinutes` 0 turns the queue off: a full worker sends the job to the host, as in 1.2.
- `claim` does not queue. It exits 1 at once when the worker is full, or when a queued `run` is next in line for the
  free slot. Each refusal is written to `state/claim-busy.log`. `claim --wait` waits in the queue like `run`.
- `sidekick quota`: model quota left on the Codex, Claude Code, OpenRouter and Antigravity (Google Cloud Code) logins of
  each Mac, read only, every
  `quota.minutes` (default 5). A Telegram message is sent when what is left in a window drops below `quota.lowPct`
  percent (default 10). `quota set openrouter` stores an OpenRouter key in the Keychain. `quota.claudeConfigDir`
  points at a Claude Code config folder other than `~/.claude`.
- `sidekick health`: each worker's heat, disk, load, macOS version and battery, read every 5 minutes.
  `health updates <worker>` lists macOS updates and installs nothing; `health settings <worker>` opens Software Update
  on the worker.
- `sidekick stats`: job time spent in each worker, counted from the history.
- `sidekick app push <worker>`: copies this Mac's Sidekick.app to an idle worker and keeps the old one as
  `Sidekick.app.old`. The app's worker card offers it when the versions differ.
- Worker sleep: a worker stays awake with the lid closed while its switch is on (`sidekick awake`,
  `worker.disableSleep`). On by default since 1.3.1 once the sleep rule below is installed; without the rule it only
  warns. Tested on one MacBook Air (macOS 27.2): switch off/on and quitting/reopening the app. The below-20% battery
  guard is not tested yet. Turn it off in the worker app's Settings or with `worker.disableSleep: false`; the app
  always writes your choice, so a later change of the default keeps it. From 1.3.5 the lid-closed hold is only on
  power: on battery with no job the worker sleeps as usual (`on-battery`), and on battery with a job it stays awake
  only while the job runs, lid open (`job`). Below 20% battery and off power it lets go. `awake off` releases it, and
  the app does that when it quits. `worker.keepAwake` (off by default) keeps the worker awake on power while the app
  runs.
- Two optional sudo rules, each allowing one command only, installed from the worker app's Settings after a click
  and one macOS admin prompt: a temperature reader (`/usr/local/sbin/sidekick-suhu`, one `powermetrics` sample) and
  `pmset -a disablesleep 0|1`. Without them nothing uses sudo. To remove them:
  `sudo rm /usr/local/sbin/sidekick-suhu /etc/sudoers.d/sidekick-suhu` and `sudo rm /etc/sudoers.d/sidekick-awake`
  (then `sudo pmset -a disablesleep 0` if it is still 1).
- The Claude Code login in the Keychain is read only after you allow it (`quota --keychain`, or the switch in
  Settings), and never over ssh.

New in 1.2:

- Answer the board from anywhere: `sidekick board answer|resume|close <id>` (text on stdin), the same buttons on the
  app's Board cards and on the phone page. Cards show the bot's question, mark cards older than `board.staleDays`
  (default 7) as stale, and link to the bot's Telegram chat when `board.bots` maps the profile to its username.
  Every action is logged to `state/actions.jsonl`.
- Phone page login (`web.login`, off by default): the password is checked by macOS (`dscl . -authonly`) for the
  account that runs Sidekick, sessions last `web.sessionMinutes` (default 30), 5 failures in 15 minutes lock it, and
  only requests that come through `tailscale serve` are accepted. Without `web.login` the page stays read-only.
- `sidekick clean check|run` (1.1): frees disk space with [Mole](https://github.com/tw93/Mole), dry run first,
  logs, deps and git-ignored paths protected; optional `clean.auto` below `clean.thresholdGB` when idle.

New in 1.0:

- Job labels (`run --label`), and `claim`/`release` for jobs started by other tools, so the worker lock covers them.
- Live log tail of the running job in the app and on the worker's own menu bar.
- `sidekick watch`: a LaunchAgent on the host that sends Telegram messages (job done, failed, worker gone quiet)
  and a daily summary. The bot token lives in the login Keychain, never in `config.json`.
- Tool parity: `tools` and `files` compare brew, cask, npm, uv, agent CLI versions and config files between host
  and worker; `sync` matches them, keeping a backup.
- Board: `sidekick board` and the Board tab show which agents are waiting for you, working, done or stuck.
- `sidekick usage`: 9router requests and tokens today, per provider and model (a table; `--json` for the raw rows).
- A read-only web page of the board for your phone (`web.port`, bound to 127.0.0.1; put it behind
  `tailscale serve` to reach it on your tailnet).

## Requirements

- macOS 14 or later on every Mac, Apple silicon. `sidekick doctor`, `mcp`, `quota`, `health` and `stats` need
  macOS 15 or later (they use `/usr/bin/jq`).
- Remote Login turned on in each worker (System Settings → General → Sharing → Remote Login).
- An ssh key on the host that logs in to each worker without a password.
- Your project folder (`dataRoot`) on a drive the workers can reach, usually an SMB share from the host.
- To build: the Rust toolchain (stable, edition 2024) and the Xcode Command Line Tools; no Xcode IDE, Swift or Ruby.

## Install

### With a coding agent

Ask Claude Code, Codex or Gemini CLI on the host to follow [INSTALL-AGENT.md](INSTALL-AGENT.md). The agent stops
at the steps that need your password or a click in System Settings, and `sidekick doctor` confirms the result.

### Download

Get `Sidekick-<version>.dmg` or `.zip` from
[Releases](https://github.com/air-buddy410/sidekick-rust/releases/latest), check it against `SHA256SUMS`, and drag
Sidekick.app to Applications. The app carries its own copy of the CLI at
`Sidekick.app/Contents/Resources/sidekick`; link it if you want `sidekick` in your shell:
`ln -sf /Applications/Sidekick.app/Contents/Resources/sidekick ~/.local/bin/sidekick`.
The download is not notarized, so see [Opening an app that is not notarized](#opening-an-app-that-is-not-notarized).

From the terminal, one bundle with the app, CLI and web server:

```sh
V=1.4.7
curl -fsSL -o /tmp/Sidekick-$V.zip https://github.com/air-buddy410/sidekick-rust/releases/download/v$V/Sidekick-$V.zip
curl -fsSL -o /tmp/SHA256SUMS https://github.com/air-buddy410/sidekick-rust/releases/download/v$V/SHA256SUMS
(cd /tmp && grep " Sidekick-$V.zip$" SHA256SUMS | shasum -a 256 -c -)
ditto -x -k /tmp/Sidekick-$V.zip /tmp/sk-install
rm -rf /Applications/Sidekick.app && ditto /tmp/sk-install/Sidekick.app /Applications/Sidekick.app
mkdir -p ~/.local/bin && ln -sf /Applications/Sidekick.app/Contents/Resources/sidekick ~/.local/bin/sidekick
open /Applications/Sidekick.app
```

### Updates

From 1.3.3 Sidekick checks GitHub for a new release once a day (one request to the GitHub API, none of your data)
and shows it in the menu bar panel; nothing is installed until you click Install… in Check for Updates… or run
`sidekick update`. Installing checks the zip against `SHA256SUMS` of the same release and the bundle's signature,
waits for running jobs, quits and reopens the app. The host then copies the new app to each worker that has no
job; a worker app only tells you. Turn the check off in Settings or with `"update": {"auto": false}`, and the copy
to workers with `"update": {"syncWorkers": false}`. To go back: quit Sidekick, delete Sidekick.app and rename
`Sidekick.app.old` in Applications to `Sidekick.app`, or run `sidekick update back`. In this repository `sidekick
update` and the daily check read the releases of `air-buddy410/sidekick-rust`. A CLI run from a git checkout is not
replaced: `git pull`.

### From source

```sh
git clone https://github.com/air-buddy410/sidekick-rust.git ~/sidekick-rust
cd ~/sidekick-rust/rust
cargo build --release                      # CLI: target/release/sidekick (version 1.4.6)
cargo test && cargo test -p sidekick-app   # CLI and app unit tests
app/build.sh                               # builds app/build/Sidekick.app and runs its self-test
cp -R app/build/Sidekick.app /Applications/
ln -sf /Applications/Sidekick.app/Contents/Resources/sidekick ~/.local/bin/sidekick
```

Open Sidekick. With no config it starts the setup window: pick Host or Worker, add workers and test each ssh alias,
then choose the data folder and the ports to forward. The CLI reads the same `config.json`. The field reference is
in [docs/BSD.md](docs/BSD.md), and [cli/config.example.json](cli/config.example.json) is a starting point. The Rust
build's own spec is in [rust/spec/SPEC.md](rust/spec/SPEC.md) and its decisions in
[rust/DECISIONS.md](rust/DECISIONS.md).

### ssh aliases

Sidekick stores alias names only and never reads keys. Give each worker one alias per path it can take. Sidekick
tries cable first, then LAN, then VPN.

```sshconfig
Host macbook-cable
  HostName <cable-ip>              # Thunderbolt bridge, link-local; `sidekick find-cable macbook` finds it again
  User <worker-user>
  IdentityFile ~/.ssh/id_ed25519
Host macbook-lan
  HostName <worker-name>.local
  User <worker-user>
  IdentityFile ~/.ssh/id_ed25519
Host macbook-vpn
  HostName <worker-vpn-ip>         # for example a Tailscale address
  User <worker-user>
  IdentityFile ~/.ssh/id_ed25519
```

Run `ssh-copy-id macbook-lan` once, then check the alias with `sidekick ssh-test macbook-lan`. If the worker runs
Tailscale, `sidekick find-vpn macbook` reads its address, adds `macbook-vpn` and sets `vpn`; `doctor` warns while a
worker has no VPN path. If the worker's name does not resolve away from home, `ssh-test` and `doctor` point to
`find-vpn`. A worker on its VPN path is tried once more before it counts as off.

`run` over the VPN path sends the project only when it is under `run.vpnMaxMB` (default 50 MB, measured after
`syncExclude`) and the send finishes within 120 s; otherwise another worker on cable or LAN takes it, or the job runs
on the host (`vpn-large`, `vpn-slow`). `run.vpnMaxMB: 0` turns off both limits. A run that is cut off stops its job on
the worker, pulls what is there, and empties the work folder except the `syncExclude` names; a worker that is away
then is cleaned the next time it answers. On the VPN path the share is not mounted, so `doctor` only warns about it.

A worker with less than `run.minDiskGB` (default 15) GB free gets no job: another worker takes it, or `run` says so and
exits 4 without running anything. `run.minDiskGB: 0` turns the limit off.

### Opening an app that is not notarized

Sidekick is a personal open-source project, so builds are signed ad hoc and not notarized. A copy you built yourself opens normally. A copy downloaded
in a browser is blocked the first time: try to open it once, then go to System Settings → Privacy & Security and
click Open Anyway. On macOS 14 you can also Control-click the app and choose Open. Or remove the quarantine flag
in Terminal:

```sh
xattr -dr com.apple.quarantine /Applications/Sidekick.app
```

## Use

```sh
cd /Volumes/Work/my-video                 # must be inside dataRoot, otherwise exit 3
sidekick run npx hyperframes render . -o out.mp4
sidekick run --on studio make             # a named worker
sidekick switch macbook off               # taking the laptop away; jobs go to the others or the host
sidekick check                            # one line per worker: name, on/off, path
sidekick quota                            # model quota left on this Mac and the workers
sidekick health                           # heat, disk, load and macOS of each worker
```

More commands, and how a worker is picked: [cli/README.md](cli/README.md). The history stores commands as typed,
so do not put secrets in arguments.

## Open the board on your phone

The board lives on your main Mac. Your phone opens it over Tailscale, a private network between your own devices,
so the page is never open to the internet. You need Sidekick on the main Mac with a web page port set in Settings,
Tailscale on the main Mac (signed in), and an iPhone or an Android phone.

1. **Install Tailscale on your phone** (App Store or Google Play) and sign in with the same account as Tailscale on
   your main Mac. A different account means the phone can't see the main Mac.
2. **Turn on the phone address on your main Mac.** In Sidekick > Settings > Board and web page, set the web page port
   and click **Open on phone**. If the address isn't on yet, Sidekick shows one command; run it once in Terminal on
   the main Mac, then click **Check again**:
   ```sh
   tailscale serve --bg --https=<port> http://127.0.0.1:<port>
   ```
   `--bg` keeps the address on after you close Terminal and after a restart. The first time, Tailscale may print a
   link to turn on HTTPS for your tailnet: approve it, then run the command again. `sidekick web url` prints the
   address once it answers.
3. **Scan the QR code** in that sheet with the phone's Camera, or type the address:
   `https://<mac-name>.<tailnet-name>.ts.net:<port>`.
4. **Sign in with your main Mac's account** if `web.login` is on (the macOS account name and password, checked by
   macOS on that Mac). Then you can answer Hermes cards and switch workers from the phone. With sign-in off the page
   is read only. Five wrong passwords in 15 minutes lock sign-in for a while.
5. **Add it to your Home Screen.** Safari on iPhone: Share > Add to Home Screen > Open as Web App > Add. Chrome on
   Android: ⋮ > Install and create shortcut (older versions: Add to Home screen).

The page only answers while the background report (`sidekick watch`) runs on the main Mac.

## MCP server

`sidekick mcp` is an MCP server on stdio with five tools: `status`, `check`, `switch`, `run`, `tools`. `run` only
accepts folders inside `dataRoot` and takes a `timeoutSeconds` argument (default 600); time spent in the queue
counts toward it.

Claude Code:

```sh
claude mcp add sidekick -- sidekick mcp
```

Claude Desktop (`~/Library/Application Support/Claude/claude_desktop_config.json`) needs the full path, because it
does not read your shell PATH:

```json
{ "mcpServers": { "sidekick": { "command": "/Users/<you>/.local/bin/sidekick", "args": ["mcp"] } } }
```

## Development

```sh
cd rust
cargo build --release                # CLI only (target/release/sidekick); add --workspace for the app binary
cargo test                           # CLI unit tests
cargo test -p sidekick-app           # app unit tests
cargo clippy --workspace --all-targets -- -D warnings
app/build.sh                         # -> app/build/Sidekick.app, signed ad hoc, self-test run
app/build/Sidekick.app/Contents/MacOS/Sidekick --selftest   # prints ok
rust-anything spec check .           # spec cases in spec/cases
/bin/bash tests/compat/cli.sh        # frozen 1.4.5 harness against target/release/sidekick
tools/release.sh [out-dir]           # -> Sidekick-<V>.zip, Sidekick-<V>.dmg, SHA256SUMS
tools/verify-sidekick.sh [Sidekick.app]   # bundle check: signature, versions, selftest, no Ruby/Python server
```

The app takes the same review flags as 1.4.5: `-demo <scene>`, `-open <page>`, `-appearance light|dark`, and
`-snapshot <file.png>` (writes the window, the menu bar panel, the update sheet or About to a PNG).

## Project documents

Requirements, design and plan of 1.4.5 are in [docs/](docs/), written in Indonesian: PRD, TRD, AFD, DBD, BSD, IPD.
The Rust build's spec and decisions are in [rust/spec/SPEC.md](rust/spec/SPEC.md) and
[rust/DECISIONS.md](rust/DECISIONS.md).

## Built with

- [Hermes Agent](https://github.com/NousResearch/hermes-agent) by Nous Research: the agents that built Sidekick and
  use it every day.
- Rust for the CLI, the app (AppKit through `objc2`, no Swift) and both web pages, with rsync, OpenSSH, jq and
  launchd from macOS.

## Credits

Made by Bruno, the infrastructure agent in our Hermes Agent team, and [@Air_Buddy](https://www.instagram.com/air_buddy/).
Bruno wrote the original CLI and app; the Rust build was made by the PerumNet Labs agent team. @Air_Buddy had the
idea and made every call along the way.

Follow @Air_Buddy on [Instagram](https://www.instagram.com/air_buddy/) and
[Threads](https://www.threads.com/@air_buddy).

## License

MIT, see [LICENSE](LICENSE).

Powered by [PerumNet Labs](https://labs.perumnet.id) by [PerumNet Enterprise](https://enterprise.perumnet.id).
