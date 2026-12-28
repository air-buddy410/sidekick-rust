# Changelog

What changed in each Sidekick release. Requirement and test identifiers (U, AC, T) point into `docs/`.
Earlier releases are on the [Releases](https://github.com/air-buddy410/sidekick/releases) page.

## Unreleased

- **Memory**: the main window no longer grows while it is open. Every draw gets a new container, and copies that
  arrive while the Mac is busy cost one draw, of the newest (`rust/app/tools/memory.sh`).
- **Cleanup on workers**: paths with spaces and temp folders born during the dry run are protected; old run folders
  that hold only `syncExclude` names are removed after 3 days; a failed automatic cleanup shows as a warning on the
  worker until one works.
- **Full disk**: a worker with less than `run.minDiskGB` (15) GB free gets no job; `run` exits 4 when no other worker
  has room.

## 1.4.7 — 2026-12-23

- **Claude work on the board**: the `claude-code` source reads Claude Code sessions from every Claude Code config
  folder on the Mac — `~/.claude`, any `~/.claude*` folder with a `projects/` directory (for example
  `~/.claude-rc`, used by `claude remote-control` from the Claude app and Claude Duet), and
  `quota.claudeConfigDir` when set. Card rules are unchanged: the last 400 lines, 24-hour freshness, done only
  from today.

## 1.4.6 — 2026-12-22

- **Board source `hermes-delegation`**: sub-agents started with Hermes `delegate_task` in any bot profile show as
  cards (Working / Done / Stuck), read from the live transcript tail; status comes from the `final` line, a task
  quiet for 10 minutes reads as stuck, and cards carry the bot, the goal, run time, last tool and final summary.
  Worker copies keep the new fields, never the log path.
- **App as 1.4.5**: title-less unified top bar, full-height 200 pt sidebar in its own colour with the taupe
  selection pill, round 38 pt toolbar buttons (sidebar toggle, Refresh with spinner and ⌘R), the "Checked hh:mm"
  capsule, hover states on the menu panel rows, board cards and toolbar buttons, 200 ms crossfades for the
  topology and board (all off with Reduce Motion).
- **Dock and reopen**: the Dock tile shows from launch and a click on it opens the main window, also when it was
  closed or minimized; a second launch of the same copy quits instead of running twice.
- **`-snapshot <file.png>`** review flag (window, menu bar panel, update sheet, About); `-open <page>` waits for the
  first refresh so the window takes its data height; Settings uses the 1.4.5 grouped form.
- **Docs**: README and README.id.md like 1.4.5 (story, phone board, demo screenshots), `docs/` (PRD..IPD),
  `cli/README.md` and `cli/config.example.json` are in this repository.

## 1.4.5 - 2026-12-21 (Rust)

- Sidekick ships as one native Rust app on macOS 14+: menu bar app, CLI, login and static web server. No Swift or Ruby at runtime.
- Same config and update contract, existing settings and workers carry over. `sidekick update` now follows the releases of this repository.

## 1.4.5 — 2026-12-17

### Fixed

- **Clean no longer fails on `brew cleanup`** (U144): Mole 1.76 logs `REMOVED brew cleanup (owner command: 15.3MB)`
  without a path, and the guard counted it as a removal outside known caches, so an automatic clean on the MacBook
  did its work (1.35 GB freed) and was recorded as failed. Owner commands that name no path are skipped; real
  paths outside the cache list still fail.

## 1.4.4 — 2026-12-15

### Fixed

- **omp sub-agents are counted** (U142): omp `task` runs write their own transcript inside the session folder, which
  the board never read. Busy ones now show on the omp card, or on the Orca card when Orca runs that omp session. A
  card waiting on sub-agents for more than 2 hours is no longer marked silent.
- **Kanban worker sub-agents are counted** (U143): sub-agents started by a Hermes Kanban worker show on that task's
  card. The task id is found even when a preloaded skill comes before the task header in the worker's prompt.
- A CLI test that checked for an empty lock folder after an MCP timeout now checks that no live process holds a lock,
  which is what the lock code means by "released". It failed on GitHub's runner for 1.4.3.

## 1.4.3 — 2026-12-15

### Fixed

- **Hermes sub-agents are visible** (U141): a chat that hands work to sub-agents shows how many are busy on its card
  ("since 11:06 · 8 sub-agents"), and stays in Working while it waits on them. Before, sub-agents were filtered out,
  and a chat quiet for 10 minutes while its sub-agents worked fell off the board. Sub-agents get no card of their own.
  Sub-agents started by a Kanban worker are not counted yet.

## 1.4.2 — 2026-12-14

### Fixed

- **Board refresh is 20 s, not 60 s** (U140): `watch` rewrote `board.json` at most once a minute, so the 5 s page
  reads of 1.4.1 mostly saw old data. It now rewrites after 20 s (about 2.5 s of work each time).

## 1.4.1 — 2026-12-14

### Fixed

- **Test Thunderbolt alias** (U139): the Test button now uses the saved cable address and looks it up again over the
  LAN when it is stale, the way `run` and `check` do. Before, it failed on a live cable because the link-local
  address changes on every replug.
- **Faster board**: the Board and Machines pages and the phone page re-read their files every 5 s while `watch` runs
  (the CLI path stays at 60 s; quota is unchanged). The Refresh button stays.
- **Scheduled Hermes tasks are no longer invisible**: a task parked with `kanban_schedule` used to fall outside the
  board query. It now sits in Working with the reason `scheduled` (no fifth column; nothing to answer). The due time
  is not shown yet.

## 1.4.0 — 2026-12-10

### Added

- **Machines on the board** (U110–U112): host and each worker with its state, 1-minute load, CPU, free RAM, slots
  used of the maximum, waiting jobs, and the running job with its age. Read every `pollSeconds`, shown in the app
  and on the phone page.
- **The board on a worker is read-only** (U113–U115): cards, machines and the queue with no answer, resume, close
  or switch, and one line saying the actions live on the host.
- **Automatic send to workers** (C2, U116–U124): jobs matching `auto.patterns` go to a worker, wait in the queue
  when every slot is taken, and never fall back to this Mac while a worker is up. Heavy work on the host is flagged
  from `ps` samples (`heavy.minutes`, `heavy.exclude`).
- **Weekly compliance report** (`sidekick stats`, U117): job seconds on workers against heavy work detected on the host.
- **Open the board on your phone** (U126): `sidekick web url [--json]` plus a "Open on phone" QR button in Settings,
  and the walk-through in both READMEs.
- **Job log cap** (U127): `sidekick run` stops its log at 50 MB and keeps the last 1 MB of stdout and stderr.
- **Long Hermes sessions** (U128): the host board lists Telegram sessions with more than 300 messages active in
  the last two days, one row per session with the profile, the chat and the count. No actions, no message content.
- **One-step undo** (U129): `sidekick update back`, and "Back to the old version…" in Settings. The older app
  (`Sidekick.app.old`) becomes the app again and the newer one is removed.
- **Open at login on ad-hoc signed builds** (U130): when macOS refuses the login item, Sidekick writes a per-user
  LaunchAgent that opens the app instead, and removes it when the switch goes off.
- **Dock tile** (U131): the app shows up in the Dock and the app switcher; launching it still pops no window, and
  clicking the Dock tile opens Overview.
- **Antigravity quota** (U138): a fourth quota source reads the Google Cloud Code login
  (`~/.gemini/oauth_creds.json`, never refreshed) and asks `v1internal:retrieveUserQuota`; each bucket becomes one
  window. An account without a Cloud Code licence shows as an error, not as a silent gap. Verified against the
  API shape and a synthetic suite; not yet seen on a licensed account.
- **Wide board on the phone page** (U132): four columns side by side on an iPad (landscape) or a desktop (≥1000 px),
  with the tab bar kept on a phone.

### Changed

- **Refresh on every page** (U133): the toolbar button and ⌘R read the board straight from the CLI and reload the
  quota instead of re-reading the same `board.json`, and the button answers while it works: a spinner, then a short
  "Checked hh:mm" line (U134).
- **One Refresh button per window** (U135, U136): the Board, Quota and Tools pages no longer add toolbar buttons of
  their own; Tools keeps `Compare again` in the page header. Refresh reloads the board and quota together and
  remains available from the menu bar when no window is open.
- Board copies sent to workers keep an allow-list of fields; session rows and quotas never leave the host.

### Fixed

- `update back` reported failure when macOS refused to reopen the bundle, even though the undo had worked.
- Two `update back` tests never asserted anything because of a broken quote escape.

## 1.3.5 — 2026-12-05

- Lid-closed hold only on power; on battery a worker sleeps unless a job is running.
- Smaller fixes to worker sync and the board's stale cards.

## 1.3 — 2026-12-01

- Job slots and a queue (`workers[].maxJobs`, `queue.waitMinutes`), `claim --wait`.
- `sidekick quota` (Codex, Claude Code, OpenRouter), `sidekick health`, `sidekick stats`, `sidekick app push`.
- Worker sleep control and the two optional sudo rules.
