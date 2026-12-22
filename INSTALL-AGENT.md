# Installing Sidekick with a coding agent

For any terminal agent (Claude Code, Codex, Gemini CLI) running on the **host** Mac, the one that sends jobs out.
Run the steps in order. The goal is for `sidekick doctor` to exit 0.

**Steps marked 🔒 USER need a password, sudo, or a click in System Settings. Stop at each one, show the user
the exact command or click path, and wait until they say it is done. Never ask the user to paste a password
into the chat, and never put one in a file or command argument.**

Requirements: macOS 14 or later on every Mac, and both Macs on the same LAN or joined by a Thunderbolt cable.

## 1. Install the Rust bundle (agent)
```sh
V=1.4.7
curl -fsSL -o /tmp/Sidekick-$V.zip https://github.com/air-buddy410/sidekick-rust/releases/download/v$V/Sidekick-$V.zip
curl -fsSL -o /tmp/SHA256SUMS https://github.com/air-buddy410/sidekick-rust/releases/download/v$V/SHA256SUMS
(cd /tmp && grep " Sidekick-$V.zip$" SHA256SUMS | shasum -a 256 -c -)
ditto -x -k /tmp/Sidekick-$V.zip /tmp/sk-install
rm -rf /Applications/Sidekick.app && ditto /tmp/sk-install/Sidekick.app /Applications/Sidekick.app
mkdir -p ~/.local/bin && ln -sf /Applications/Sidekick.app/Contents/Resources/sidekick ~/.local/bin/sidekick
sidekick version                        # sidekick 1.4.7; if not found add ~/.local/bin to PATH in ~/.zshrc
/Applications/Sidekick.app/Contents/MacOS/Sidekick --selftest   # prints ok
```

## 2. Gather facts (agent asks the user)
Ask for: a short name for each worker (`a-z 0-9 -`), each worker's LAN hostname (e.g. `macbook.local`) and user
name, and the folder that holds the projects (`dataRoot`, e.g. `/Volumes/Work`). Ports to forward and the SMB share
are optional; leave them out if the user has no answer.

## 3. Turn on Remote Login on each worker 🔒 USER
On the worker: System Settings → General → Sharing → Remote Login → on. If the config forwards ports, do the same
on the host.

## 4. SSH key and aliases
Agent: create a key if there is none, and add one alias per worker path to `~/.ssh/config`:
```sh
[ -f ~/.ssh/id_ed25519 ] || ssh-keygen -t ed25519 -N "" -f ~/.ssh/id_ed25519
cat >> ~/.ssh/config <<'EOF'
Host macbook
  HostName macbook.local
  User <worker user>
  IdentityFile ~/.ssh/id_ed25519
EOF
```
🔒 USER: `ssh-copy-id macbook` (asks for the worker account password once), then `ssh macbook true` to accept the
host key.

Agent checks: `ssh -o BatchMode=yes macbook true` exits 0. After step 5, if the worker runs Tailscale:
`sidekick find-vpn <worker>` adds the VPN alias and sets `vpn`, so the worker stays on when cable and LAN drop.

## 5. Config (agent)
```sh
mkdir -p ~/Library/Application\ Support/Sidekick
curl -fsSL -o ~/Library/Application\ Support/Sidekick/config.json https://raw.githubusercontent.com/air-buddy410/sidekick-rust/main/cli/config.example.json
```
Edit it with the facts from step 2. Delete `cable` and `vpn` from a worker unless a matching ssh alias exists.
Field reference: `docs/BSD.md` §1 (in the repository). Do not put secrets in this file.

## 6. Doctor
```sh
sidekick doctor          # or --json: {"checks":[{"target","check","ok","fix"}],"ok":bool}
```
Each failing row prints one `fix:` command. A fix that starts with `(user)` is a 🔒 USER step: show it and wait.
Run every other fix yourself, then run `doctor` again. Repeat until it exits 0.

Typical 🔒 USER fixes: mounting the SMB share on the worker (asks for the host password once, saved in
Keychain), `sudo systemsetup -setremotelogin on`, updating macOS.

## 7. Optional: Telegram and the watch loop
🔒 USER: create a bot with @BotFather and pipe its token in without echoing it; the agent never sees the token.
```sh
sidekick telegram set            # user pastes the token on stdin; stored in the login Keychain
sidekick telegram link           # after the user sends the bot one private message
sidekick telegram test
sidekick watch install           # LaunchAgent; log at ~/Library/Logs/Sidekick/watch.log
```
For the phone board, set `web.port` in config, then the user may run `tailscale serve --bg --https=<port>
http://127.0.0.1:<port>`.

To answer cards from the phone, set `web.login` to `true` (and optionally `board.bots`, `{"<profile>": "<bot
username>"}`), then the user runs `sidekick watch install` in their own Terminal. The user types the Mac password
into the page; never ask for it in chat. Check with `sidekick doctor` (row `web login`).

## 8. Optional: let the agent use Sidekick (MCP)
```sh
claude mcp add sidekick -- sidekick mcp       # Claude Code
```
Other clients: run `sidekick mcp` as a stdio server (see README). Tools: `status`, `check`, `switch`, `run`,
`tools`. `run` only works for folders inside `dataRoot`. When every worker slot is taken, `run` waits in the queue
and that time counts toward `timeoutSeconds`; it runs on the host only when every worker is off.

## 9. Optional: quota, worker health and sleep (1.3)
Defaults work without changes: two jobs per worker (`workers[].maxJobs`), a 60-minute queue (`queue.waitMinutes`),
quota read every 5 minutes. Check with `sidekick quota` and `sidekick health`.

- OpenRouter quota, 🔒 USER: `sidekick quota set openrouter` in their own Terminal; the key is typed without echo and
  stored in the Keychain. The agent never sees it.
- Claude Code quota when the login lives only in the Keychain (row state `permit`), 🔒 USER: `sidekick quota
  --keychain` in their own Terminal; macOS asks to allow access once. Never run it for them.
- On each worker, 🔒 USER: open Sidekick → Settings and click to install the temperature reader and the sleep rule.
  Each is one sudo rule for one command, and macOS asks for an admin password once. Undo:
  `sudo rm /usr/local/sbin/sidekick-suhu /etc/sudoers.d/sidekick-suhu` and `sudo rm /etc/sudoers.d/sidekick-awake`.
  Without them nothing uses sudo; `sidekick awake` on the worker says `no-rule`.
- Worker sleep is on by default since 1.3.1 once the sleep rule above is installed (tested on one MacBook Air,
  macOS 27.2: switch off/on, quit/reopen the app; the below-20% battery guard is not tested yet). Without the rule
  `sidekick awake` says `no-rule` and never calls sudo. Only if the user asks, 🔒 USER: set "Stay awake while a
  worker" to Off in the worker app's Settings (or `worker.disableSleep: false`); then it says `disabled`.
  From 1.3.5 the hold is only on power: on battery `awake` says `on-battery`, or `job` while a job runs.
- From 1.3.5 `run` over a vpn path sends only projects under `run.vpnMaxMB` (50 MB) within 120 s, else another
  worker or the host. Do not raise it unless the user asks; 0 turns both limits off.
- The app's About panel (menu bar panel → About Sidekick) shows the installed version and build.
- After updating the app on the host, `sidekick app push <worker>` copies it to an idle worker.
- From 1.3.3 the app and `watch` check GitHub once a day and only tell; installing is the user's click or
  `sidekick update` 🔒 USER (it quits and reopens the app). The host then copies the new app to idle workers by
  itself (`update.syncWorkers`, on). Off: `"update": {"auto": false}`. Back: rename `Sidekick.app.old` in
  Applications to `Sidekick.app`. An agent never runs `sidekick update` for the user.
