#!/bin/bash
# CLI tests without a second Mac: tests/fake-bin maps each worker to a local folder. Covers PRD AC2, AC3, AC4, AC7.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
SK="$HERE/../sidekick"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
export SIDEKICK_HOME="$T/home" FAKE_ROOT="$T/remote" FAKE_TG="$T/tg" PATH="$HERE/fake-bin:$PATH"
# IPD v1.3: provider addresses are always made up, so even a real curl reached by mistake never calls a provider.
export SIDEKICK_QUOTA_API_CODEX=https://codex.invalid SIDEKICK_QUOTA_API_CLAUDE=https://claude.invalid SIDEKICK_QUOTA_API_OPENROUTER=https://openrouter.invalid SIDEKICK_QUOTA_API_ANTIGRAVITY=https://antigravity.invalid
# v1.3.3: watch now runs `update sync`; no test may read or write the real /Applications (here or on a fake worker).
export SIDEKICK_APP="$T/noapp/Sidekick.app" SIDEKICK_APP_REMOTE=Applications
mkdir -p "$SIDEKICK_HOME" "$FAKE_ROOT" "$FAKE_TG" "$T/data/proj"
D=$(cd "$T/data" && pwd -P)
J="$SIDEKICK_HOME/state/jobs.jsonl"
cat > "$SIDEKICK_HOME/config.json" <<EOF
{"version":1,"role":"host","dataRoot":"$D","pollSeconds":30,"forwardPorts":[1],"queue":{"waitMinutes":0},"quota":{"auto":false},
 "workers":[{"name":"w1","kind":"MacBook Air","lan":"w1","tags":["render"],"maxJobs":1},
            {"name":"w2","kind":"Mac mini","lan":"w2","maxJobs":1}]}
EOF
fail=0
# Fake brew/npm/uv read ~/.fi/* (empty = nothing installed) and log every other call to ~/.fi/log; exported
# functions beat PATH in bash -c and in fake ssh, so no test ever reads or changes the real tools.
brew() { case "$*" in leaves) cat ~/.fi/leaves ;; "list --formula --versions") cat ~/.fi/formula ;; "list --cask --versions") cat ~/.fi/cask ;; *) echo "brew $*" >> ~/.fi/log ;; esac; } 2>/dev/null
npm() { case $1 in ls) printf '/x/lib\n'; cat ~/.fi/npm ;; *) echo "npm $*" >> ~/.fi/log ;; esac; } 2>/dev/null
uv() { case "$*" in "tool list") cat ~/.fi/uv ;; *) echo "uv $*" >> ~/.fi/log ;; esac; } 2>/dev/null
fakeagent() { cat ~/.fi/agent 2>/dev/null; }
export -f brew npm uv fakeagent
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; fail=1; fi; }
field() { plutil -extract "$2" raw -o - - <<< "$1" 2>/dev/null; }
last() { tail -1 "$J"; }
starts() { grep '"event":"start"' "$J" | tail -1; }
cd "$D/proj"
# T49: no background health read during the tests above their own block (state/health/at is what `watch` reads).
mkdir -p "$SIDEKICK_HOME/state/health"; date -v+10y +%s > "$SIDEKICK_HOME/state/health/at"

(cd /tmp && "$SK" run true 2>/dev/null); rc=$?
t "AC3 outside dataRoot exits 3" [ $rc = 3 ]
t "AC3 rejected job is recorded" [ "$(field "$(last)" status)" = rejected ]

"$SK" switch w1 off >/dev/null; "$SK" switch w2 off >/dev/null
out=$("$SK" run pwd 2>/dev/null)
t "AC2 all off -> runs on host" [ "$out" = "$D/proj" ]
t "AC4 fallback recorded" [ "$(field "$(starts)" fallback)" = true -a "$(field "$(starts)" pick)" = all-off ]
"$SK" switch w1 on >/dev/null; "$SK" switch w2 on >/dev/null

out=$("$SK" run pwd)
t "AC2 on -> runs on first idle worker" [ "${out#"$FAKE_ROOT/w1/.sidekick/work/proj-"}" != "$out" ]
t "AC4 ok recorded" [ "$(field "$(last)" status)" = ok -a "$(field "$(starts)" machine)" = w1 ]
t "empty worker copy removed after the pull" [ ! -d "$out" ]

"$SK" run sh -c 'echo hasil > out.txt; mkdir -p node_modules; touch node_modules/x'
t "results pulled back to host" [ "$(cat out.txt 2>/dev/null)" = hasil ]
t "node_modules not pulled" [ ! -e node_modules ]
t "worker copy cleaned except node_modules" [ "$(ls -A "$FAKE_ROOT"/w1/.sidekick/work/proj-*)" = node_modules ]

"$SK" run false; rc=$?
t "AC4 failure exit code passed through" [ $rc = 1 -a "$(field "$(last)" status)" = failed ]

echo 5.0 > "$FAKE_ROOT/w1.load"; echo 0.5 > "$FAKE_ROOT/w2.load"
out=$("$SK" run pwd)
t "lowest load wins" [ "${out#"$FAKE_ROOT/w2/"}" != "$out" ]
out=$("$SK" run --tag render pwd)
t "--tag beats load" [ "${out#"$FAKE_ROOT/w1/"}" != "$out" ]
out=$("$SK" run --on w1 pwd)
t "--on honoured" [ "${out#"$FAKE_ROOT/w1/"}" != "$out" ]
"$SK" run --tag nope true 2>/dev/null; rc=$?
t "unknown tag exits 2" [ $rc = 2 ]
"$SK" run --on nope true 2>/dev/null; rc=$?
t "unknown worker exits 2" [ $rc = 2 ]
n0=$(grep -c . "$SIDEKICK_HOME/state/jobs.jsonl" 2>/dev/null || echo 0)
"$SK" run --help 2>/dev/null; rc=$?
t "run --help prints usage, runs nothing" [ $rc = 2 -a "$(grep -c . "$SIDEKICK_HOME/state/jobs.jsonl" 2>/dev/null || echo 0)" = "$n0" ]
"$SK" run --bogus true 2>/dev/null; rc=$?
t "run rejects an unknown option" [ $rc = 2 ]
out=$("$SK" run -- sh -c 'echo dash-ok')
t "run -- passes a command through" [ "$out" = dash-ok ]
rm -f "$FAKE_ROOT"/*.load

# wait for the locks, not a fixed sleep: under CPU load a fixed 1 s let job 2 start late (flaky AC7)
locks() { for _ in $(seq 1 100); do [ "$(ls -A "$SIDEKICK_HOME/state/lock" 2>/dev/null | wc -l)" -ge "$1" ] && return; sleep 0.1; done; }
"$SK" run sh -c 'sleep 5; pwd' > "$T/o1" &
locks 1
"$SK" run sh -c 'sleep 5; pwd' > "$T/o2" &
locks 2
"$SK" status --json > "$T/st.json"
"$SK" run pwd > "$T/o3" 2>/dev/null
wait
t "AC7 job 1 on a worker" grep -q "$FAKE_ROOT/w" "$T/o1"
wk() { cut -d/ -f1-$(($(echo "$FAKE_ROOT" | tr -cd / | wc -c) + 2)) "$1"; }
t "AC7 job 2 on the other worker" eval '[ "$(wk "$T/o1")" != "$(wk "$T/o2")" ] && grep -q "$FAKE_ROOT/w" "$T/o2"'
t "AC7 job 3 falls back to host (all busy)" [ "$(cat "$T/o3")" = "$D/proj" ]
t "status --json is valid with 2 workers" [ "$(plutil -extract workers raw -o - "$T/st.json")" = 2 ]
t "status shows both workers busy" [ "$(plutil -extract workers.0.busy raw -o - "$T/st.json")" = true -a "$(plutil -extract workers.1.busy raw -o - "$T/st.json")" = true ]
t "status lists 2 running jobs" [ "$(plutil -extract jobs raw -o - "$T/st.json")" = 2 ]
t "running job has startedAt (BSD §2)" plutil -extract jobs.0.startedAt raw -o /dev/null "$T/st.json"
t "locks released after jobs" [ -z "$(ls -A "$SIDEKICK_HOME/state/lock")" ]

touch "$FAKE_ROOT/w1.down"
t "unreachable worker forced off" [ "$("$SK" check w1 | cut -d' ' -f2-3)" = "off unreachable" ]
rm "$FAKE_ROOT/w1.down"
t "unreachable worker comes back on by itself" [ "$("$SK" check w1)" = "w1 on lan" ]
"$SK" switch w1 off >/dev/null
t "manual off stays off while reachable" [ "$("$SK" check w1)" = "w1 off manual" ]
"$SK" status --json > "$T/st2.json"
t "status reports manual off" [ "$(plutil -extract workers.0.reason raw -o - "$T/st2.json")" = manual ]
t "manual off has a since time" plutil -extract workers.0.since raw -o - "$T/st2.json" >/dev/null
t "status has host metrics and data root" eval 'plutil -extract host.cpuPct raw -o - "$T/st2.json" >/dev/null && [ "$(plutil -extract dataRoot raw -o - "$T/st2.json")" = "$D" ]'

# doctor with fake workers: w1 manual-off still has to pass; w2 down must fail with one fix line.
"$SK" switch w1 on >/dev/null
nc() { return 0; }; export -f nc
"$SK" doctor --json > "$T/dr.json"; rc=$?
t "doctor ok with fake workers exits 0" [ $rc = 0 -a "$(plutil -extract ok raw -o - "$T/dr.json")" = true ]
touch "$FAKE_ROOT/w2.down"
out=$("$SK" doctor); rc=$?
t "doctor fails when a worker is down" [ $rc = 1 ]
t "doctor: one FAIL row for w2 with a user fix" [ "$(echo "$out" | grep -A1 '^FAIL' | grep -c -e '^FAIL  w2  *ssh$' -e 'fix: (user)')" = 2 ]
rm "$FAKE_ROOT/w2.down"
SIDEKICK_HOME="$T/none" "$SK" doctor --json > "$T/dr2.json"; rc=$?
t "doctor without config fails with a fix" [ $rc = 1 -a "$(plutil -extract checks.2.fix raw -o - "$T/dr2.json" | cut -c1-2)" = cp ]
unset -f nc

# config set (the app's writer): bad input leaves the old file alone, good input keeps a .bak.
C="$SIDEKICK_HOME/config.json"; old=$(cat "$C")
echo '{"version":1,"role":"host","dataRoot":"/x","workers":[]}' | "$SK" config set 2>/dev/null; rc=$?
t "config set rejects host without workers" [ $rc = 2 -a "$(cat "$C")" = "$old" -a ! -e "$C.baru" ]
echo '{"version":1,"role":"boss","dataRoot":"/x"}' | "$SK" config set 2>/dev/null; rc=$?
t "config set rejects unknown role" [ $rc = 2 -a "$(cat "$C")" = "$old" ]
echo "$old" | sed 's/"pollSeconds":30/"pollSeconds":45/' | "$SK" config set >/dev/null; rc=$?
t "config set saves and backs up" [ $rc = 0 -a "$(cat "$C.bak")" = "$old" -a "$(plutil -extract pollSeconds raw -o - "$C")" = 45 ]
echo "$old" | jq '.telegram.summaryTime = "9pm"' | "$SK" config set 2>/dev/null; rc1=$?
echo "$old" | jq '.telegram.lang = "fr"' | "$SK" config set 2>/dev/null; rc2=$?
t "config set rejects a bad telegram.summaryTime or lang" [ $rc1 = 2 -a $rc2 = 2 -a "$(plutil -extract pollSeconds raw -o - "$C")" = 45 ]
echo "$old" > "$C"
SIDEKICK_CONFIG="$T/none.json" "$SK" doctor --json > "$T/dr3.json"
t "SIDEKICK_CONFIG points doctor at a draft" [ "$(plutil -extract ok raw -o - "$T/dr3.json")" = false ]

"$SK" ssh-test w1 > "$T/st.json"; rc=$?
t "ssh-test ok" [ $rc = 0 -a "$(plutil -extract ok raw -o - "$T/st.json")" = true ]
touch "$FAKE_ROOT/w1.down"; "$SK" ssh-test w1 > "$T/st.json"; rc=$?; mv "$FAKE_ROOT/w1.down" "$T/w1.was-down"
t "ssh-test down gives a user fix" [ $rc = 1 -a "$(plutil -extract fix raw -o - "$T/st.json" | cut -c1-6)" = "(user)" ]
# U139: a cable alias has no HostName of its own; the test uses the saved Thunderbolt address like run/check do
jq '.workers[0].cable = "w1c"' "$C" > "$T/c.cable" && cp "$C" "$T/c.nocable" && cp "$T/c.cable" "$C"
mkdir -p "$SIDEKICK_HOME/state/cable"; echo 169.254.1.1 > "$SIDEKICK_HOME/state/cable/w1"; touch "$FAKE_ROOT/w1c.noresolve"
"$SK" ssh-test w1c > "$T/st.json"; rc=$?
t "ssh-test on a cable alias uses the saved Thunderbolt address" [ $rc = 0 -a "$(plutil -extract ok raw -o - "$T/st.json")" = true ]
rm -f "$FAKE_ROOT/w1c.noresolve" "$SIDEKICK_HOME/state/cable/w1"; cp "$T/c.nocable" "$C"
"$SK" switch w2 off >/dev/null
t "tools --json: one entry per worker, off has no list" [ "$("$SK" tools --json | jq -c '[.workers[] | [.name, (.missing | type)]]')" = '[["w1","object"],["w2","null"]]' ]
"$SK" switch w2 on >/dev/null

# T11: labels, claim/release, running.json on the worker (AC8, R23).
"$SK" run --label "bruno: render" true
t "AC8 run --label recorded" [ "$(field "$(starts)" label)" = "bruno: render" -a "$(field "$(starts)" kind)" = run -a "$(field "$(starts)" quiet)" = false ]
SIDEKICK_LABEL=$(printf 'a\tb\n%090d' 0) "$SK" run true
l=$(field "$(starts)" label)
t "SIDEKICK_LABEL: control chars dropped, 80 chars max" [ ${#l} = 80 -a "${l:0:3}" = ab0 ]
"$SK" run true
t "no label -> null" [ "$(starts | jq -c .label)" = null ]

sleep 60 & P1=$!
sleep 60 & P2=$!
c1=$("$SK" claim w1 --label "ci: repo#12" --cmd "gh run 12" --quiet --pid $P1); rc=$?
t "claim prints an id" [ $rc = 0 -a -f "$SIDEKICK_HOME/state/running/$c1" ]
t "claim recorded as external, quiet" [ "$(field "$(starts)" kind)" = external -a "$(field "$(starts)" quiet)" = true -a "$(field "$(starts)" cmd)" = "gh run 12" ]
"$SK" claim w1 --label again --pid $P2 >/dev/null 2>&1; rc=$?
t "claim on a busy worker exits 1" [ $rc = 1 ]
"$SK" claim w1 --pid $P2 >/dev/null 2>&1; rc=$?
t "claim without --label exits 2" [ $rc = 2 ]
t "worker running.json lists the claim" [ "$(jq -r '.jobs[0].label' "$FAKE_ROOT/w1/.sidekick/running.json")" = "ci: repo#12" ]
c2=$("$SK" claim w2 --label second --pid $P2)
out=$("$SK" run pwd 2>/dev/null)
t "AC8 both claimed -> run on host, all-busy" [ "$out" = "$D/proj" -a "$(field "$(starts)" pick)" = all-busy ]
"$SK" status --json > "$T/st3.json"
t "status jobs carry label and kind" [ "$(jq -c '[.jobs[] | [.label, .kind]] | sort' "$T/st3.json")" = '[["ci: repo#12","external"],["second","external"]]' ]
"$SK" release "$c1" --exit 1; rc=$?
t "release frees the lock and records failure" [ $rc = 0 -a ! -e "$SIDEKICK_HOME/state/lock/w1" -a "$(field "$(last)" status)" = failed ]
t "worker running.json empty after release" [ "$(jq -c .jobs "$FAKE_ROOT/w1/.sidekick/running.json")" = '[]' ]
"$SK" release "$c1" 2>/dev/null; rc=$?
t "release of an unknown id exits 2" [ $rc = 2 ]
"$SK" release "../lock/w2" 2>/dev/null; rc=$?
t "release rejects a path as id" [ $rc = 2 ]
kill $P2; wait $P2 2>/dev/null
out=$("$SK" run --on w2 pwd)
t "AC8 lock of a dead pid is gone on the next run" [ "${out#"$FAKE_ROOT/w2/"}" != "$out" ]
"$SK" status --json >/dev/null   # sweeps the dead claim's running file
t "dead claim recorded as interrupted" grep -q "\"id\":\"$c2\",\"event\":\"end\".*interrupted" "$J"
c3=$("$SK" claim host --label "on host" --pid $P1)
t "claim host takes no lock" [ -z "$(ls -A "$SIDEKICK_HOME/state/lock")" -a "$(field "$(starts)" machine)" = host ]
"$SK" release "$c3"
kill $P1; wait $P1 2>/dev/null

"$SK" run --on w1 --label "live" sh -c 'sleep 3' &
for _ in $(seq 1 50); do [ "$(jq -r '.jobs[0].label' "$FAKE_ROOT/w1/.sidekick/running.json" 2>/dev/null)" = live ] && break; sleep 0.1; done
t "R23 running.json on the worker during run" [ "$(jq -r '.jobs[0].label' "$FAKE_ROOT/w1/.sidekick/running.json")" = live ]
mkdir -p "$T/wk"
echo "{\"version\":1,\"role\":\"worker\",\"dataRoot\":\"$D\"}" > "$T/wk/config.json"
t "worker status --json shows the label" [ "$(HOME="$FAKE_ROOT/w1" SIDEKICK_HOME="$T/wk" "$SK" status --json | jq -r '.jobs[0].label')" = live ]
wait
t "R23 running.json empty after the run" [ "$(jq -c .jobs "$FAKE_ROOT/w1/.sidekick/running.json")" = '[]' ]

# T12 parity (AC13): fake inventories live in ~/.fi of each side (see fake brew/npm/uv at the top).
H="$T/hosthome"; mkdir -p "$H/.fi" "$FAKE_ROOT/w1/.fi" "$H/.cfg"
printf 'jq\nfoo/tap/ffmpeg\ngit\n' > "$H/.fi/leaves"; printf 'jq 1.7.1\nffmpeg 7.1\ngit 2.50.0\nlibx 1\n' > "$H/.fi/formula"
printf 'jq\nfoo/tap/ffmpeg\n' > "$FAKE_ROOT/w1/.fi/leaves"; printf 'jq 1.8.0\nffmpeg 7.0\n' > "$FAKE_ROOT/w1/.fi/formula"
printf 'iterm2 3.5\n' > "$H/.fi/cask"; : > "$FAKE_ROOT/w1/.fi/cask"
printf '/x/lib/node_modules/@a/cli:@a/cli@2.10.0:/x\n/x/lib/node_modules/same:same@1.0.0:/x\n' > "$H/.fi/npm"
printf '/x/lib/node_modules/@a/cli:@a/cli@2.9.1:/x\n/x/lib/node_modules/same:same@1.0.0:/x\n' > "$FAKE_ROOT/w1/.fi/npm"
printf 'tool-u v0.5.0\n- tool-u\n' > "$H/.fi/uv"; printf 'tool-u v0.6.0\n- tool-u\n' > "$FAKE_ROOT/w1/.fi/uv"
echo "fakeagent 1.4.2 (build x)" > "$H/.fi/agent"; echo "fakeagent 1.3.9" > "$FAKE_ROOT/w1/.fi/agent"
echo "same" > "$H/.cfg/a.json"; printf 'per-host\n' > "$H/b-w1"
mkdir -p "$FAKE_ROOT/w1/.cfg"; echo "old" > "$FAKE_ROOT/w1/.cfg/a.json"
C2="$T/c2.json"
jq '. + {tools: {exclude: ["git"], versions: [{check: "fakeagent --version", fix: "echo pin {version} >> ~/.fi/log"}]},
         files: [{path: "~/.cfg/a.json"}, {path: "~/b", from: "~/b-w1"}]}' "$SIDEKICK_HOME/config.json" > "$C2"
sk2() { HOME="$H" SIDEKICK_CONFIG="$C2" "$SK" "$@"; }
tj=$(sk2 tools --json w1)
t "AC13 tools: missing keeps its v0.1 shape" [ "$(jq -c '.workers[0].missing' <<< "$tj")" = '{"brew":[],"cask":["iterm2"],"npm":[],"uv":[]}' ]
t "AC13 tools: older brew and npm" [ "$(jq -c '[.workers[0].older[] | select(.kind != "agent") | .name] | sort' <<< "$tj")" = '["@a/cli","foo/tap/ffmpeg"]' ]
t "AC13 tools: newer brew and uv (2.10 > 2.9, not text order)" [ "$(jq -c '[.workers[0].newer[] | .name] | sort' <<< "$tj")" = '["jq","tool-u"]' ]
t "AC13 tools: tools.exclude honoured, deps ignored" [ -z "$(jq -r '.. | strings' <<< "$tj" | grep -x -e git -e libx)" ]
sk2 tools w1 > "$T/tools.txt"
t "R29 agent CLI older shows in text" grep -q 'older   agent: fakeagent --version (host 1.4.2, worker 1.3.9)' "$T/tools.txt"
sk2 tools sync w1 > /dev/null 2> "$T/sync.err"; rc=$?
L=$(cat "$FAKE_ROOT/w1/.fi/log")
t "AC13 sync: npm older pinned, uv newer pinned down, cask installed, tap brew upgraded" eval \
  'grep -qxF "npm i -g @a/cli@2.10.0" <<< "$L" && grep -qxF "uv tool install --force tool-u==0.5.0" <<< "$L" && grep -qxF "brew install --cask iterm2" <<< "$L" && grep -qxF "brew upgrade foo/tap/ffmpeg" <<< "$L"'
t "AC13 sync: newer brew only warns" eval 'grep -q "jq is newer on the worker" "$T/sync.err" && ! grep -q "brew.* jq" <<< "$L"'
t "sync: fixes that did not take exit 1 and name what is left" eval '[ $rc = 1 ] && grep -q "still differs after sync: .*tool-u" "$T/sync.err" && ! grep -q "still differs.*jq" "$T/sync.err"'
t "R29 sync: agent fix gets the host version" grep -qxF "pin 1.4.2" <<< "$L"
t "host never changed by sync" [ ! -e "$H/.fi/log" ]
cp "$FAKE_ROOT/w1/.fi/npm" "$T/npm.w1"; cp "$FAKE_ROOT/w1/.fi/uv" "$T/uv.w1"; cp "$FAKE_ROOT/w1/.fi/agent" "$T/agent.w1"; cp "$FAKE_ROOT/w1/.fi/formula" "$T/formula.w1"; cp "$FAKE_ROOT/w1/.fi/cask" "$T/cask.w1"
cp "$H/.fi/npm" "$H/.fi/uv" "$H/.fi/agent" "$H/.fi/cask" "$FAKE_ROOT/w1/.fi/"; printf 'jq 1.8.0\nffmpeg %s\n' "$(awk '$1=="ffmpeg"{print $2}' "$H/.fi/formula")" > "$FAKE_ROOT/w1/.fi/formula"
sk2 tools sync w1 > /dev/null 2> "$T/sync2.err"; rc=$?
t "sync: only a newer brew left = exit 0" eval '[ $rc = 0 ] && ! grep -q "still differs" "$T/sync2.err"'
for f in npm uv agent formula cask; do cp "$T/$f.w1" "$FAKE_ROOT/w1/.fi/$f"; done
sk2 doctor --json > "$T/dr4.json"
t "doctor: tool, agent and files rows fail with a fix" [ "$(jq -c '[.checks[] | select(.target == "w1" and .ok == false and (.check | startswith("port") | not)) | .check] | sort' "$T/dr4.json")" = '["agent CLI versions","config files","tool versions"]' ]
t "files: differs and missing" [ "$(sk2 files --json w1 | jq -c '[.workers[0].files[] | .state]')" = '["differs","missing"]' ]
sk2 files sync w1 >/dev/null
t "AC13 files sync: same sha, mode 600, backup kept" [ "$(shasum -a 256 < "$FAKE_ROOT/w1/.cfg/a.json")" = "$(shasum -a 256 < "$H/.cfg/a.json")" -a "$(stat -f %Lp "$FAKE_ROOT/w1/.cfg/a.json")" = 600 -a "$(cat "$FAKE_ROOT/w1/.cfg/a.json.sidekick-bak")" = old ]
t "files from: host source differs from worker path" [ "$(cat "$FAKE_ROOT/w1/b")" = per-host ]
t "files: same after sync" [ "$(sk2 files --json w1 | jq -c '[.workers[0].files[] | .state]')" = '["same","same"]' ]
for bad in '~/../x' '/etc/hosts' '~/a/./b' 'x'; do
  jq --arg p "$bad" '.files = [{path: $p}]' "$C2" > "$T/c3.json"
  HOME="$H" SIDEKICK_CONFIG="$T/c3.json" "$SK" files w1 2>/dev/null; rc=$?
  t "AC13 files: '$bad' rejected, exit 2" [ $rc = 2 ]
done

# MCP over stdio.
mcp() { printf '%s\n' "$@" | (cd /tmp && "$SK" mcp); }
req() { local p=${3:-}; printf '{"jsonrpc":"2.0","id":%s,"method":"%s","params":%s}' "$1" "$2" "${p:-"{}"}"; }
out=$(mcp "$(req 1 initialize '{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}')" \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' "$(req 2 tools/list)" \
  "$(req 3 tools/call '{"name":"status","arguments":{}}')" \
  "$(req 4 tools/call '{"name":"run","arguments":{"dir":"/tmp","command":["true"]}}')" \
  "$(req 5 tools/call "$(printf '{"name":"run","arguments":{"dir":"%s/proj","command":["sh","-c","sleep 5"],"timeoutSeconds":1}}' "$D")")" \
  "$(req 6 tools/call '{"name":"run","arguments":{"dir":"/tmp"}}')")
r() { echo "$out" | jq -r "select(.id == $1) | $2"; }
t "MCP answers 6 requests, not the notification" [ "$(echo "$out" | wc -l | tr -d ' ')" = 6 ]
t "MCP initialize" [ "$(r 1 .result.serverInfo.name)" = sidekick -a "$(r 1 .result.protocolVersion)" = 2025-06-18 ]
t "MCP tools/list has 5 tools" [ "$(r 2 '[.result.tools[].name] | sort | join(",")')" = check,run,status,switch,tools ]
t "MCP status returns status JSON" [ "$(r 3 '.result.content[0].text | fromjson | .workers | length')" = 2 -a "$(r 3 .result.isError)" = false ]
has() { r "$1" '.result.content[0].text' | grep -q -- "$2"; }
t "MCP run outside dataRoot refused (exit 3)" [ "$(r 4 .result.isError)" = true ]
t "MCP refusal says why and exit 3" eval "has 4 'outside dataRoot' && has 4 'exit 3'"

t "MCP run timeout" has 5 'timed out after 1s'
t "MCP bad arguments -> -32602" [ "$(r 6 .error.code)" = -32602 ]
# A lock is a pid symlink and a dead pid's link counts as free (locked()), so "released" = no live holder. CI failed
# 2/2 on 1b64443 with the old empty-folder check; poll 5 s for the killed job's trap on a slow runner.
live_lock() { local l; for l in "$SIDEKICK_HOME/state/lock"/*; do [ -L "$l" ] && kill -0 "$(readlink "$l")" 2>/dev/null && return 0; done; return 1; }
no_live_lock() { local i; for i in 1 2 3 4 5 6 7 8 9 10; do live_lock || return 0; sleep 0.5; done; return 1; }
t "locks released after MCP timeout" no_live_lock

# T13 notify (AC10-AC12, R24-R26, R31): fake Telegram = fake-bin/curl, fake Keychain = fake-bin/security.
W="$SIDEKICK_HOME/state/watch"
sent() { ls "$FAKE_TG" | grep -c '^sent-'; }
lastsent() { cat "$FAKE_TG/$(ls "$FAKE_TG" | grep '^sent-' | tail -1)"; }
# sentis <count> [<line in the last message>]
sentis() { [ "$(sent)" = "$1" ] && { [ -z "${2:-}" ] || lastsent | grep -qx -- "$2"; }; }
wonce() { sk2 watch --once >> "$T/watch.log" 2>&1; }
# Daily summary (R26) fires at 21:00 real time and would add a message to every count below; pin noon. AC12 sets its own.
export SIDEKICK_CLOCK="$(date +%Y-%m-%d) 12:00"
jq 'del(.forwardPorts)' "$C2" > "$C2.t" && mv "$C2.t" "$C2"   # port 1 is never open here: no tunnel messages
echo 123:bad | sk2 telegram set 2>/dev/null; rc=$?
t "telegram set: rejected token exits 2, nothing saved" [ $rc = 2 -a ! -e "$FAKE_TG/kc" ]
echo 'not a token' | sk2 telegram set 2>/dev/null; rc=$?
t "telegram set: malformed token exits 2" [ $rc = 2 ]
echo 123:good | sk2 telegram set >/dev/null; rc=$?
t "telegram set saves the token in the Keychain" [ $rc = 0 -a "$(cat "$FAKE_TG/kc/io.github.sidekick.telegram-bot-token")" = 123:good ]
sk2 telegram link 2>/dev/null; rc=$?
t "telegram link without a message exits 1" [ $rc = 1 ]
echo '{"ok":true,"result":[{"message":{"chat":{"id":-5,"type":"group"}}},{"message":{"chat":{"id":42,"type":"private"}}}]}' > "$FAKE_TG/updates"
sk2 telegram link >/dev/null; rc=$?
t "telegram link takes the first private chat" [ $rc = 0 -a "$(plutil -extract telegram.chatId raw -o - "$C2")" = 42 ]
sk2 telegram test; rc=$?
t "telegram test sends one message" [ $rc = 0 -a "$(sent)" = 1 ]
jq '.notify.longJobSeconds = 0' "$C2" > "$C2.t" && mv "$C2.t" "$C2"
wonce
t "R24 first watch run marks old jobs as sent" [ "$(sent)" = 1 ]
sk2 run --label "short" sh -c 'sleep 1' >/dev/null; wonce
t "AC10 job inside one cycle = 1 message (finished)" sentis 2 'Job finished · short'
sleep 900 & P1=$!
c=$(sk2 claim host --label "long" --pid $P1); wonce
t "AC10 long job: start message" sentis 3 'Job started · long'
sk2 release "$c"; wonce
t "AC10 long job: then finish = 2 messages" sentis 4 'Job finished · long'
c=$(sk2 claim host --label "q-ok" --quiet --pid $P1); wonce; sk2 release "$c"; wonce
t "AC10 quiet job that succeeds = 0 messages" [ "$(sent)" = 4 ]
c=$(sk2 claim host --label "q-bad" --quiet --pid $P1); wonce; sk2 release "$c" --exit 2; wonce
t "AC10 quiet job that fails = 1 message with exit code" sentis 5 'Exit: 2'
jq '.notify.longJobSeconds = 60' "$C2" > "$C2.t" && mv "$C2.t" "$C2"
c=$(sk2 claim host --label "u2" --pid $P1); wonce; sk2 release "$c"; wonce
t "U2 longJobSeconds 60: no start, short finish not sent" [ "$(sent)" = 5 ]
touch "$FAKE_TG/down"
sk2 run --label "while-down-1" false >/dev/null; wonce; sk2 run --label "while-down-2" false >/dev/null; wonce
t "AC11 Telegram down: messages wait in the outbox" [ "$(sent)" = 5 -a "$(ls "$W/outbox" | wc -l | tr -d ' ')" = 2 ]
rm "$FAKE_TG/down"; wonce; wonce
t "AC11 back up: all arrive once, in order" sentis 7 'Job failed · while-down-2'
t "AC11 outbox empty after the flush" [ -z "$(ls "$W/outbox")" ]
touch "$FAKE_TG/down"; sk2 run --label old false >/dev/null; wonce
touch -t "$(date -v-25H +%Y%m%d%H%M)" "$W"/outbox/*; rm "$FAKE_TG/down"; wonce
t "AC11 failure older than 24 h is dropped, not sent" [ "$(sent)" = 7 -a -z "$(ls "$W/outbox")" ]

for i in 1 2 3 4 5; do date +%s >> "$SIDEKICK_HOME/state/watch/login-fails"; done
n=$(sent)
wonce; wonce
t "BSD 8.5 locked web login = one Telegram message per lock, key in problems" eval '[ "$(sent)" = $((n+1)) ] && grep -qx web:login "$SIDEKICK_HOME/state/watch/problems" && lastsent | grep -qi "login locked"'
: > "$SIDEKICK_HOME/state/watch/login-fails"; wonce
t "BSD 8.5 lock expired = key gone" eval '! grep -qx web:login "$SIDEKICK_HOME/state/watch/problems"'
for i in 1 2 3 4 5; do date +%s >> "$SIDEKICK_HOME/state/watch/login-fails"; done; wonce
t "BSD 8.5 a new lock after expiry is told again" [ "$(sent)" = $((n+2)) ]
: > "$SIDEKICK_HOME/state/watch/login-fails"; wonce
touch "$FAKE_ROOT/w2.down"; wonce; wonce
t "R25 unreachable worker: one message, not one per cycle" [ "$(grep -l 'w2 is unreachable' "$FAKE_TG"/sent-* | wc -l | tr -d ' ')" = 1 ]
rm "$FAKE_ROOT/w2.down"; wonce
ln -s $P1 "$W/pid"; sk2 watch --once 2>/dev/null; rc=$?; rm -f "$W/pid"
t "R24 a second watch refuses to start" [ $rc = 1 ]
d=$(date +%Y-%m-%d)
SIDEKICK_CLOCK="$d 20:59" sk2 watch --once >/dev/null 2>&1; n=$(sent)
SIDEKICK_CLOCK="$d 21:00" sk2 watch --once >/dev/null 2>&1; SIDEKICK_CLOCK="$d 21:30" sk2 watch --once >/dev/null 2>&1
t "AC12 one summary per day, not before 21:00" sentis $((n + 1)) "Sidekick daily summary $d"
fj=$(jq -s --arg d "$d" '[group_by(.id)[] | select(((map(.ts) | min) // "")[0:10] == $d) | map(select(.event == "end")) | first | select(. != null and (.status | IN("ok","rejected") | not))] | length' "$J")
t "AC12 failed count matches jq over jobs.jsonl" eval 'lastsent | grep -q "^Failed: $fj "'
# R31 U7: parity.auto never touches a locked worker; a free one is claimed as a quiet external job.
jq '.parity.auto = true' "$C2" > "$C2.t" && mv "$C2.t" "$C2"
c=$(sk2 claim w1 --label busy --pid $P1); rm -f "$W/parity-at"; n=$(grep -c . "$FAKE_ROOT/w1/.fi/log"); wonce
t "AC13 auto sync does not run while the worker is locked" [ "$(grep -c . "$FAKE_ROOT/w1/.fi/log")" = "$n" ]
sk2 release "$c"; rm -f "$W/parity-at"; wonce
t "R31 auto sync runs on a free worker" [ "$(grep -c . "$FAKE_ROOT/w1/.fi/log")" -gt "$n" ]
t "U7 auto sync recorded as quiet external 'sidekick: parity'" grep -q '"label":"sidekick: parity","kind":"external","quiet":true' "$J"
kill $P1; wait $P1 2>/dev/null
t "AC10 token not in argv, log, config or jobs" [ -z "$(grep -rlF 123:good "$FAKE_TG/argv" "$T/watch.log" "$C2" "$J" "$W")" ]
HOME="$T/lahome" SIDEKICK_CONFIG="$C2" "$SK" watch install >/dev/null; pl="$T/lahome/Library/LaunchAgents/io.github.sidekick.watch.plist"
t "watch install writes a valid LaunchAgent" eval 'plutil -lint "$pl" >/dev/null && [ "$(plutil -extract ProgramArguments.1 raw -o - "$pl")" = watch ] && grep -q bootstrap "$FAKE_TG/launchctl"'
HOME="$T/lahome" SIDEKICK_CONFIG="$C2" "$SK" watch uninstall >/dev/null
t "watch uninstall removes it" eval '[ ! -e "$pl" ] && grep -q bootout "$FAKE_TG/launchctl"'
unset SIDEKICK_CLOCK

# T14 board (AC14, AC15, R32, R33, U9, U14, U15): one made-up fixture per source under a fake HOME.
B="$T/bh"; N=$(date +%s); iso() { date -u -r "$1" +%Y-%m-%dT%H:%M:%S.000Z; }
mkdir -p "$B/.hermes/profiles/p1" "$B/.hermes/profiles/secret" "$B/.claude/projects/-w-docs" "$B/.omp/agent/sessions/-w-fe-" \
  "$B/.codex/sessions/2026/11/29" "$B/.local/share/opencode" "$B/.gemini/antigravity-cli/conversations"
sqlite3 "$B/.hermes/kanban.db" "create table tasks (id, title, assignee, status, block_kind, created_at, started_at,
  completed_at, last_heartbeat_at); create table task_events (task_id, kind, created_at);
  insert into tasks values ('t_dec', 'Pick a palette', 'design', 'blocked', 'needs_input', $((N - 900)), $((N - 800)), null, null),
   ('t_old', 'Older question', 'design', 'blocked', 'needs_input', $((N - 9000)), $((N - 8000)), null, null),
   ('t_blk', 'No API key', 'backend', 'blocked', 'transient', $((N - 900)), $((N - 800)), null, null),
   ('t_run', 'Add tests', 'backend', 'running', null, $((N - 300)), $((N - 200)), null, $((N - 30))),
   ('t_sil', 'Hung worker', 'backend', 'running', null, $((N - 3000)), $((N - 2900)), null, $((N - 1200))),
   ('t_don', 'Rename keys', 'backend', 'done', null, $((N - 400)), $((N - 300)), $((N - 60)), null);
  insert into task_events values ('t_dec', 'blocked', $((N - 700)))"
for p in p1 secret; do sqlite3 "$B/.hermes/profiles/$p/state.db" "create table sessions (id, source, display_name, title,
  started_at, ended_at, parent_session_id); create table messages (id integer primary key, session_id, role, tool_calls,
  tool_call_id, timestamp);
  insert into sessions values ('s_ask', 'telegram', 'Owner', 'Asks a question', $((N - 900)), null, 's_prev'),
   ('s_talk', 'telegram', 'Owner', 'Talking now', $((N - 900)), null, null),
   ('s_quiet', 'telegram', 'Owner', 'Answered long ago', $((N - 9000)), null, null),
   ('s_cron', 'cron', null, 'A cron run', $((N - 60)), null, null),
   ('s_lead', 'telegram', 'Owner', 'Delegates work', $((N - 3000)), null, null),
   ('s_k1', 'subagent', null, 'Sub busy', $((N - 600)), null, 's_lead'), ('s_k2', 'subagent', null, 'Sub ended', $((N - 600)), $((N - 30)), 's_lead'),
   ('s_k3', 'subagent', null, 'Sub stale', $((N - 9000)), null, 's_lead');
  insert into messages (session_id, role, tool_calls, tool_call_id, timestamp) values
   ('s_ask', 'assistant', '[{\"id\":\"c1\",\"function\":{\"name\":\"clarify\"}}]', null, $((N - 3000))),
   ('s_quiet', 'assistant', '[{\"id\":\"c2\",\"function\":{\"name\":\"clarify\"}}]', null, $((N - 5000))),
   ('s_quiet', 'tool', null, 'c2', $((N - 4900))),
   ('s_talk', 'user', null, null, $((N - 60))), ('s_cron', 'assistant', null, null, $((N - 30))),
   ('s_lead', 'assistant', null, null, $((N - 2000))), ('s_k1', 'assistant', null, null, $((N - 90))),
   ('s_k2', 'assistant', null, null, $((N - 60))), ('s_k3', 'assistant', null, null, $((N - 8000)))"; done
# U143: a Kanban worker (p1 only) whose prompt starts with a preloaded skill, then the task header; one busy sub-agent.
sqlite3 "$B/.hermes/profiles/p1/state.db" "alter table messages add column content;
  insert into sessions values ('s_kw', 'kanban', null, 'Add tests', $((N - 900)), null, null),
   ('s_kws', 'subagent', null, 'Sub of worker', $((N - 300)), null, 's_kw');
  insert into messages (session_id, role, content, timestamp) values
   ('s_kw', 'user', '[IMPORTANT: skill preloaded] # Kanban task t_run: Add tests', $((N - 900))),
   ('s_kws', 'assistant', null, $((N - 45)))"
cc="$B/.claude/projects/-w-docs"
{ echo '{"type":"custom-title","customTitle":"<script>alert(1)</script> \"; rm -rf ~"}'
  echo "{\"type\":\"assistant\",\"sessionId\":\"cc-ask\",\"cwd\":\"/w/docs\",\"timestamp\":\"$(iso $((N - 600)))\",\"message\":{\"stop_reason\":\"tool_use\",\"content\":[{\"type\":\"tool_use\",\"name\":\"AskUserQuestion\",\"id\":\"q1\"}]}}"; } > "$cc/cc-ask.jsonl"
echo "{\"type\":\"assistant\",\"sessionId\":\"cc-done\",\"cwd\":\"/w/docs\",\"timestamp\":\"$(iso $((N - 120)))\",\"message\":{\"stop_reason\":\"end_turn\",\"content\":[{\"type\":\"text\"}]}}" > "$cc/cc-done.jsonl"
{ echo "{\"type\":\"assistant\",\"sessionId\":\"cc-sil\",\"cwd\":\"/w/docs\",\"timestamp\":\"$(iso $((N - 9000)))\",\"message\":{\"stop_reason\":\"tool_use\",\"content\":[{\"type\":\"tool_use\",\"name\":\"Bash\",\"id\":\"b1\"}]}}"
  echo 'not json at all'; } > "$cc/cc-sil.jsonl"
om="$B/.omp/agent/sessions/-w-fe-"
printf '%s\n' '{"type":"title","title":""}' "{\"type\":\"session\",\"id\":\"omp-orca\",\"cwd\":\"/w/fe\",\"timestamp\":\"$(iso $((N - 300)))\"}" \
  "{\"type\":\"message\",\"timestamp\":\"$(iso $((N - 20)))\",\"message\":{\"role\":\"assistant\",\"stopReason\":\"toolUse\"}}" > "$om/a.jsonl"
printf '%s\n' '{"type":"title","title":"Fix button spacing"}' "{\"type\":\"session\",\"id\":\"omp-solo\",\"cwd\":\"/w/solo\",\"timestamp\":\"$(iso $((N - 300)))\"}" \
  "{\"type\":\"message\",\"timestamp\":\"$(iso $((N - 20)))\",\"message\":{\"role\":\"toolResult\"}}" > "$om/b.jsonl"
# U142: omp tasks of the Orca-owned session a: two busy (one nested), one finished, one session_exit, one old, the file log.
mkdir -p "$om/a/Pages" "$om/b"; busy='{"type":"message","message":{"role":"assistant","stopReason":"toolUse"}}'
echo "$busy" > "$om/a/Review.jsonl"; echo "$busy" > "$om/a/Pages/Pages.Inv.jsonl"; echo "$busy" > "$om/a/changes.jsonl"
echo '{"type":"message","message":{"role":"assistant","stopReason":"stop"}}' > "$om/a/Done.jsonl"
echo '{"type":"custom","customType":"session_exit"}' > "$om/a/Exit.jsonl"
echo "$busy" > "$om/a/Old.jsonl"; touch -t "$(date -v-60M +%Y%m%d%H%M)" "$om/a/Old.jsonl"
echo "$busy" > "$om/b/Lint.jsonl"
printf '%s\n' "{\"type\":\"session_meta\",\"timestamp\":\"$(iso $((N - 300)))\",\"payload\":{\"id\":\"cx-1\",\"cwd\":\"/w/billing\"}}" \
  "{\"type\":\"event_msg\",\"timestamp\":\"$(iso $((N - 290)))\",\"payload\":{\"type\":\"user_message\",\"message\":\"Refactor billing\"}}" \
  "{\"type\":\"event_msg\",\"timestamp\":\"$(iso $((N - 280)))\",\"payload\":{\"type\":\"task_started\"}}" > "$B/.codex/sessions/2026/11/29/rollout-cx-1.jsonl"
sqlite3 "$B/.local/share/opencode/opencode.db" "create table session (id, parent_id, title, directory, time_updated, time_archived);
  create table message (id, session_id, time_created, data); create table part (id, session_id, time_created, data);
  insert into session values ('oc-ask', null, 'Review PR 42', '/w/rev', $(((N - 100) * 1000)), null),
   ('oc-done', null, 'Fix typo', '/w/rev', $(((N - 100) * 1000)), null), ('oc-kid', 'oc-ask', 'child', '/w/rev', $((N * 1000)), null);
  insert into message values ('m1', 'oc-done', 1, '{\"role\":\"assistant\",\"finish\":\"stop\"}'),
   ('m2', 'oc-ask', 1, '{\"role\":\"assistant\",\"finish\":\"tool-calls\"}');
  insert into part values ('p1', 'oc-ask', $(((N - 200) * 1000)), '{\"type\":\"tool\",\"tool\":\"question\",\"state\":{\"status\":\"running\"}}')"
touch "$B/.gemini/antigravity-cli/conversations/ag000001.db"
printf '{"ok":true,"result":{"agents":[{"orcaSessionId":"o-1","agent":"omp","state":"waiting","worktreeId":"r1::/w/fe","hostId":"local","title":"Permission to migrate","updatedAt":%s}]}}' "$(((N - 500) * 1000))" > "$FAKE_ROOT/orca.json"
dbsum() { find "$B" -name '*.db' -exec shasum -a 256 {} + | sort; }
sum0=$(dbsum)
bd() { HOME="$B" "$SK" board --json 2>/dev/null; }
b=$(bd); rc=$?
st() { jq -r --arg i "$1" '.cards[] | select(.id == $i) | "\(.state) \(.reason)"' <<< "$b"; }
t "board exits 0, valid JSON, every source present" eval '[ $rc = 0 ] && [ "$(jq -r "[.sources[].name] | join(\" \")" <<< "$b")" = "sidekick hermes-kanban orca hermes-chat claude-code omp codex opencode antigravity" ]'
t "AC14 kanban: needs_input decide, other block stuck, stale heartbeat stuck" eval '[ "$(st hermes-kanban:t_dec)" = "decide needs_input" -a "$(st hermes-kanban:t_blk)" = "stuck blocked" -a "$(st hermes-kanban:t_run)" = "working null" -a "$(st hermes-kanban:t_sil)" = "stuck silent" -a "$(st hermes-kanban:t_don)" = "done null" ]'
t "AC14 kanban open is argv for hermes kanban show" [ "$(jq -c '.cards[] | select(.id == "hermes-kanban:t_dec") | .open' <<< "$b")" = '["hermes","kanban","show","t_dec"]' ]
t "U9 decide: oldest first, before every other state" eval '[ "$(jq -r ".cards[0].id" <<< "$b")" = hermes-kanban:t_old ] && jq -e "[.cards[] | select(.state == \"decide\") | .since] as \$d | \$d == (\$d | sort) and ([.cards[] | .state == \"decide\"] | index(false)) == (\$d | length)" <<< "$b" >/dev/null'
t "AC14 orca waiting -> decide with worktree activate" eval '[ "$(st orca:o-1)" = "decide needs_input" ] && jq -e ".cards[] | select(.id == \"orca:o-1\") | .open[2] == \"activate\"" <<< "$b" >/dev/null'
t "spec §7 omp transcript inside an Orca folder is dropped, the other stays" eval '[ -z "$(st omp:omp-orca)" -a "$(st omp:omp-solo)" = "working null" ]'
t "AC14 hermes chat: open clarify decide (continued session too), talk working, cron hidden" eval '[ "$(st hermes-chat:p1/s_ask)" = "decide needs_input" -a "$(st hermes-chat:p1/s_talk)" = "working null" -a -z "$(st hermes-chat:p1/s_quiet)$(st hermes-chat:p1/s_cron)" ]'
sb() { jq -r --arg i "$1" '.cards[] | select(.id == $i) | .subs' <<< "$b"; }
t "U142 omp tasks: busy ones (nested too) count, done/exit/old/changes do not; an Orca-owned session's go to the Orca card" eval '[ "$(sb orca:o-1)" = 2 -a "$(sb omp:omp-solo)" = 1 -a -z "$(st omp:omp-orca)" ]'
t "U143 Kanban worker sub-agent counts on its task card, the worker session gets no chat card" eval '[ "$(sb hermes-kanban:t_run)" = 1 -a "$(sb hermes-kanban:t_dec)" = null -a -z "$(st hermes-chat:p1/s_kw)" ]'
t "U141 sub-agents: busy one counts on its quiet parent, ended and stale ones do not, no card of their own" eval '[ "$(st hermes-chat:p1/s_lead)" = "working null" -a "$(sb hermes-chat:p1/s_lead)" = 1 -a "$(sb hermes-chat:p1/s_talk)" = null -a -z "$(st hermes-chat:p1/s_k1)" ]'
t "AC14 claude: unanswered AskUserQuestion decide, end_turn done, 2 h silent stuck" eval '[ "$(st claude-code:cc-ask)" = "decide needs_input" -a "$(st claude-code:cc-done)" = "done null" -a "$(st claude-code:cc-sil)" = "stuck silent" ]'
t "AC14 codex task_started working, opencode running question decide, child session hidden" eval '[ "$(st codex:cx-1)" = "working null" -a "$(st opencode:oc-ask)" = "decide needs_input" -a "$(st opencode:oc-done)" = "done null" -a -z "$(st opencode:oc-kid)" ]'
t "AC14 antigravity: fresh conversation file = working" [ "$(st antigravity:ag000001)" = "working null" ]
t "AC15 hostile title kept as plain JSON text" [ "$(jq -r '.cards[] | select(.id == "claude-code:cc-ask") | .title' <<< "$b")" = '<script>alert(1)</script> "; rm -rf ~' ]
t "AC14 fixture databases unchanged (sha256)" [ "$(dbsum)" = "$sum0" ]
jq '.board.exclude = ["hermes-chat:secret", "antigravity"]' "$SIDEKICK_HOME/config.json" > "$T/c3.json"
b=$(HOME="$B" SIDEKICK_CONFIG="$T/c3.json" "$SK" board --json 2>/dev/null)
t "U15 board.exclude drops a source and one agent, keeps the rest" eval '[ -z "$(st hermes-chat:secret/s_talk)$(st antigravity:ag000001)" -a -n "$(st hermes-chat:p1/s_talk)" ]'
echo garbage > "$B/.local/share/opencode/opencode.db"; echo 20 > "$FAKE_ROOT/orca.sleep"
s0=$(date +%s); b=$(HOME="$B" SIDEKICK_BOARD_TIMEOUT=1 "$SK" board --json 2>/dev/null); rc=$?; s1=$(date +%s)
t "AC14 broken and hung sources fail softly, the rest still show" eval '[ $rc = 0 ] && jq -e "(.sources[] | select(.name == \"opencode\") | .ok == false and (.error | length) > 0) and (.sources[] | select(.name == \"orca\") | .error == \"timed out after 1 s\") and ([.cards[] | select(.source == \"hermes-kanban\")] | length) == 6" <<< "$b" >/dev/null'
t "R33 a hung source costs its timeout, not more" [ $((s1 - s0)) -le 10 ]   # the source sleeps 20 s: a slow runner passes, a missing timeout does not
rm -f "$FAKE_ROOT/orca.sleep"; rm -rf "$B/.gemini" "$B/.codex"
t "a source not on this Mac is left out of sources[]" eval '! bd | jq -e ".sources[] | select(.name == \"antigravity\" or .name == \"codex\")" >/dev/null'
rm -f "$SIDEKICK_HOME/state/board.json"; HOME="$B" "$SK" watch --once >/dev/null 2>&1
t "R32 watch writes state/board.json" jq -e '.cards | arrays' "$SIDEKICK_HOME/state/board.json" >/dev/null
bj="$SIDEKICK_HOME/state/board.json"
t "v1.0 workers carry title, kind, up; host carries title" jq -e '(.host.title | strings) and ([.workers[] | (.title | strings) and (.kind | IN("mini", "laptop", "studio")) and (.up | IN("up", "off", "down"))] | length > 0 and all)' "$bj" >/dev/null
"$SK" switch w1 off >/dev/null; touch "$FAKE_ROOT/w2.down"; rm -f "$bj"; HOME="$B" "$SK" watch --once >/dev/null 2>&1
t "v1.0 manual off = up off, unreachable = up down" [ "$(jq -c '[.workers[] | [.name, .title, .kind, .up]]' "$bj")" = '[["w1","MacBook Air","laptop","off"],["w2","Mac mini","mini","down"]]' ]
t "v1.0 failed Sidekick job card has a numeric exit" jq -e '[.cards[] | select(.source == "sidekick" and .reason == "failed") | .exit | numbers] | length > 0' "$bj" >/dev/null
t "v1.0 reason is one fixed code or null" jq -e '[.cards[].reason] | all(. == null or IN("needs_input", "failed", "blocked", "silent"))' "$bj" >/dev/null
jq '(.sources[] | select(.name == "opencode")) |= . + {ok: false, since: "2026-01-01T00:00:00+08:00"}' "$bj" > "$bj.x" && mv "$bj.x" "$bj"
echo garbage > "$B/.local/share/opencode/opencode.db"
b=$(HOME="$B" SIDEKICK_BOARD_TIMEOUT=1 "$SK" board --json 2>/dev/null)
t "v1.0 sources since: first failure kept, ok sources null" eval 'jq -e "(.sources[] | select(.name == \"opencode\") | .since == \"2026-01-01T00:00:00+08:00\") and ([.sources[] | select(.ok) | .since] | all(. == null))" <<< "$b" >/dev/null'

# v1.2 board actions (BSD 8.2, 8.5) with the fake hermes on a made-up Kanban DB under its own HOME.
KH="$T/kh"; mkdir -p "$KH/.hermes"; KD="$KH/.hermes/kanban.db"
sqlite3 "$KD" "create table tasks (id, title, assignee, status, block_kind, created_at, started_at, completed_at, last_heartbeat_at);
  create table task_events (id integer primary key autoincrement, task_id, run_id, kind, payload, created_at);
  create table task_comments (id integer primary key autoincrement, task_id, author, body, created_at);
  create table task_links (parent_id, child_id);
  insert into tasks values ('t_ask', 'Pick a palette', 'design', 'blocked', 'needs_input', $((N - 900)), $((N - 800)), null, null),
   ('t_ans', 'Answered', 'design', 'blocked', 'needs_input', $((N - 900)), $((N - 800)), null, null),
   ('t_old', 'Old question', 'backend', 'blocked', 'needs_input', $((N - 30 * 86400)), null, null, null),
   ('t_blk', 'No API key', 'backend', 'blocked', 'transient', $((N - 900)), null, null, null),
   ('t_par', 'Parent', 'backend', 'blocked', 'needs_input', $((N - 900)), null, null, null),
   ('t_kid', 'Child', 'backend', 'running', null, $((N - 900)), null, null, $((N - 30))),
   ('t_run', 'Busy', 'backend', 'running', null, $((N - 300)), null, null, $((N - 30))),
   ('t_sch', 'Parked until later', 'backend', 'scheduled', null, $((N - 300)), null, null, null);
  insert into task_events (task_id, kind, payload, created_at) values
   ('t_ask', 'blocked', '{\"reason\":\"Palette A or B?\"}', $((N - 700))),
   ('t_ans', 'blocked', '{\"reason\":\"Font?\"}', $((N - 700))), ('t_old', 'blocked', null, $((N - 29 * 86400)));
  insert into task_comments (task_id, author, body, created_at) values ('t_ans', 'owner', 'Inter', $((N - 600)));
  insert into task_links values ('t_par', 't_kid')"
jq '.board.bots = {"design": "design_test_bot"} | .board.staleDays = 7' "$SIDEKICK_HOME/config.json" > "$T/c6.json"
kb() { HOME="$KH" SIDEKICK_CONFIG="$T/c6.json" SIDEKICK_HERMES_PATHS="$HERE/fake-bin" "$SK" board "$@"; }
b=$(kb --json 2>/dev/null)
kc() { jq -c --arg i "hermes-kanban:$1" ".cards[] | select(.id == \$i) | $2" <<< "$b"; }
t "v1.2 board: ask from the last blocked event, actions answer+close" [ "$(kc t_ask '[.ask, .actions, .answered]')" = '["Palette A or B?",["answer","close"],false]' ]
t "v1.2 board: owner comment after the block = answered, actions resume+close" [ "$(kc t_ans '[.answered, .actions]')" = '[true,["resume","close"]]' ]
t "v1.2 board: other block = resume+close; running = no actions" [ "$(kc t_blk .actions)$(kc t_run .actions)" = '["resume","close"][]' ]
t "v1.4 board: a scheduled card waits in Working, no actions" [ "$(kc t_sch '[.state, .reason, .actions]')" = '["working","scheduled",[]]' ]
t "v1.2 board: stale after board.staleDays" [ "$(kc t_old .stale)$(kc t_ask .stale)" = truefalse ]
t "v1.2 board: chat link only for a bot in board.bots" [ "$(kc t_ask .chat)$(kc t_blk .chat)" = '"https://t.me/design_test_bot?text=t_ask%20"null' ]
b=$(HOME="$KH" SIDEKICK_CONFIG="$T/c6.json" SIDEKICK_HERMES_PATHS="$T/none" PATH="/usr/bin:/bin:/usr/sbin:/sbin" "$SK" board --json 2>/dev/null)
t "R62 board: no hermes CLI = no actions anywhere" [ "$(jq -c '[.cards[] | select(.source == "hermes-kanban") | .actions] | unique' <<< "$b")" = '[[]]' ]
mkdir -p "$KH/.fh"; : > "$KH/.fh/log"
o=$(printf 'Pakai palet B' | kb answer hermes-kanban:t_ask --json); rc=$?
t "R50 answer: comment then unblock, status re-read = ready, exit 0" eval '[ $rc = 0 ] && [ "$o" = "{\"id\":\"hermes-kanban:t_ask\",\"action\":\"answer\",\"result\":\"ready\"}" ] && [ "$(sqlite3 "$KD" "select author || \":\" || body from task_comments where task_id = \"t_ask\"")" = "owner:Pakai palet B" ]'
t "R58 actions.jsonl: one line, length not text, mode 600" eval '[ "$(tail -1 "$SIDEKICK_HOME/state/actions.jsonl" | jq -c "[.action, .result, .chars, .via]")" = "[\"answer\",\"ready\",13,\"cli\"]" ] && ! grep -q "palet" "$SIDEKICK_HOME/state/actions.jsonl" && [ "$(stat -f %Lp "$SIDEKICK_HOME/state/actions.jsonl")" = 600 ]'
printf 'lagi' | kb answer hermes-kanban:t_ask >/dev/null 2>&1; rc=$?
t "answer on a task no longer blocked = changed, exit 4" [ $rc = 4 ]
kb resume hermes-kanban:t_old >/dev/null 2>&1; rc=$?
t "PRD Q26: resume on an unanswered question = changed, exit 4, hermes not called" eval '[ $rc = 4 ] && [ "$(sqlite3 "$KD" "select status from tasks where id = \"t_old\"")" = blocked ]'
kb resume hermes-kanban:t_ans >/dev/null; rc=$?
t "resume an answered question = ready" eval '[ $rc = 0 ] && [ "$(sqlite3 "$KD" "select status from tasks where id = \"t_ans\"")" = ready ]'
printf '' | kb close hermes-kanban:t_par >/dev/null 2>&1; rc=$?
t "close with an unfinished child = children, exit 4" [ $rc = 4 ]
printf 'sudah tidak relevan' | kb close hermes-kanban:t_old --json > "$T/cl.out"; rc=$?
t "close: comment then archive = closed" eval '[ $rc = 0 ] && grep -q "\"closed\"" "$T/cl.out" && [ "$(sqlite3 "$KD" "select status from tasks where id = \"t_old\"")" = archived ]'
echo unblock > "$KH/.fh/fail"; printf 'x' | kb answer hermes-kanban:t_par > "$T/pa.out" 2>&1; rc=$?; rm -f "$KH/.fh/fail"
t "comment written, unblock failed = partial, exit 1" eval '[ $rc = 1 ] && grep -q partial "$T/pa.out"'
for bad in "t_ask" "hermes-kanban:T_ASK" "hermes-kanban:t_a;rm" "orca:t_ask"; do printf x | kb answer "$bad" >/dev/null 2>&1; [ $? = 2 ] || echo "bad id accepted: $bad"; done > "$T/badid"
t "bad card ids exit 2" [ ! -s "$T/badid" ]
printf '   ' | kb answer hermes-kanban:t_blk >/dev/null 2>&1; rc=$?
t "empty answer exits 2" [ $rc = 2 ]
t "hermes argv: --board default, --author owner, -- before the id" eval 'grep -qx "kanban --board default comment --author owner -- t_ask Pakai palet B" "$KH/.fh/log" && grep -qx "kanban --board default unblock -- t_ask" "$KH/.fh/log"'
for x in '.board.staleDays = 0' '.board.bots = {"design": "@design"}' '.web.login = "yes"' '.web.sessionMinutes = 1'; do
  jq "$x" "$SIDEKICK_HOME/config.json" | "$SK" config set >/dev/null 2>&1; [ $? = 2 ] || echo "accepted: $x"; done > "$T/badc"
t "v1.2 bad board/web config rejected" [ ! -s "$T/badc" ]

# v1.2 login web server (BSD 8.4) on a free port, fake dscl, tailnet header as tailscale serve would add it.
# /usr/bin/curl: fake-bin/curl is the Telegram mock.
WP=$((20000 + RANDOM % 20000)); WH="$T/wh"; mkdir -p "$WH/.fd" "$SIDEKICK_HOME/state/watch"; echo 'goed-wachtwoord' > "$WH/.fd/pw"
rm -f "$SIDEKICK_HOME/state/watch/login-fails"
HOME="$WH" SIDEKICK_DSCL="$HERE/fake-bin/dscl" SIDEKICK_WEB_USER=tester SIDEKICK_WEB_IDLE=30 HERMES_KANBAN_HOME="$KH/.hermes" SIDEKICK_CONFIG="$T/c6.json" SIDEKICK_HERMES_PATHS="$HERE/fake-bin" \
  /usr/bin/ruby "$HERE/../web/server.rb" "$WP" "$SIDEKICK_HOME/state" "$SK" "$HERE/../web/index.html" 2>"$T/srv.err" &
SRV=$!
for _ in $(seq 50); do /usr/bin/curl -s -o /dev/null "http://127.0.0.1:$WP/session" && break; sleep 0.1; done
U="http://127.0.0.1:$WP"; TS=(-H "Tailscale-User-Login: owner@example.com" -H "Origin: http://127.0.0.1:$WP" -H "Content-Type: application/json")
cu() { /usr/bin/curl -s -o "$T/r.body" -D "$T/r.head" -w '%{http_code}' "$@"; }
code=$(cu "$U/"); body=$(cat "$T/r.body")
code2=$(cu "$U/board.json")
t "web: GET / serves the page, GET /board.json without session = 401" eval '[ "$code" = 200 ] && grep -q "<html" <<< "$body" && [ "$code2" = 401 ]'
code=$(cu -X POST -H "Origin: http://127.0.0.1:$WP" -H "Content-Type: application/json" -d '{"user":"tester","password":"x"}' "$U/login")
t "web: login without the tailnet header = 403, dscl not called" eval '[ "$code" = 403 ] && [ ! -s "$WH/.fd/log" ]'
t "web: foreign Origin = 403" [ "$(cu -X POST -H "Tailscale-User-Login: a@b" -H "Origin: https://evil.example" -H "Content-Type: application/json" -d '{"user":"tester","password":"x"}' "$U/login")" = 403 ]
n=$(grep -c login-denied "$SIDEKICK_HOME/state/actions.jsonl")
cu -X POST -H "Tailscale-User-Login: owner@example.com" -H "Origin: https://evil.example" -H "Content-Type: application/json" -d '{"user":"tester","password":"x"}' "$U/login" >/dev/null
t "R60 login-denied is logged at most once a minute" eval '[ "$(grep -c login-denied "$SIDEKICK_HOME/state/actions.jsonl")" = "$n" ] && [ "$n" -ge 1 ]'
code=$(cu -X POST "${TS[@]}" -d '{"user":"tester","password":"salah"}' "$U/login")
n=$(cat "$WH/.fd/log" 2>/dev/null | wc -l)
code2=$(cu -X POST "${TS[@]}" -d '{"user":"root","password":"salah"}' "$U/login")
t "web: wrong password = 401; other account = same 401 without dscl" eval '[ "$code" = 401 ] && [ "$code2" = 401 ] && [ "$(cat "$WH/.fd/log" | wc -l)" = "$n" ]'
t "web: password never in dscl argv, never in actions.jsonl" eval '! grep -qs salah "$WH/.fd/log" && ! grep -qs salah "$SIDEKICK_HOME/state/actions.jsonl" && grep -qx ". -authonly tester" "$WH/.fd/log"'
code=$(cu -X POST "${TS[@]}" -d '{"user":"tester","password":"goed-wachtwoord"}' "$U/login")
ck=$(sed -n 's/^Set-Cookie: \(__Host-sidekick=[0-9a-f]*\);.*/\1/p' "$T/r.head" | tr -d '\r')
t "web: right password = 204, cookie Secure HttpOnly SameSite=Strict" eval '[ "$code" = 204 ] && grep -q "Secure; HttpOnly; SameSite=Strict" "$T/r.head" && [ -n "$ck" ]'
csrf=$(/usr/bin/curl -s -b "$ck" "$U/session" | jq -r .csrf)
who=$(/usr/bin/curl -s -b "$ck" "$U/session" | jq -r .user)
code=$(cu -b "$ck" "$U/board.json")
t "web: session gives user + csrf; board.json with session = 200, no-store" eval '[ "$who" = tester ] && [ "$code" = 200 ] && grep -qi "Cache-Control: no-store" "$T/r.head"'
t "web: action without CSRF header = 403" [ "$(cu -X POST -b "$ck" "${TS[@]}" -d '{"action":"resume","id":"hermes-kanban:t_x"}' "$U/action")" = 403 ]
t "web: action with a bad id = 400" [ "$(cu -X POST -b "$ck" "${TS[@]}" -H "X-Sidekick-CSRF: $csrf" -d '{"action":"answer","id":"t_x; rm","text":"a"}' "$U/action")" = 400 ]
code=$(cu -X POST -b "$ck" "${TS[@]}" -H "X-Sidekick-CSRF: $csrf" -d '{"action":"resume","id":"hermes-kanban:t_none"}' "$U/action")
_b=$(cu -X POST -b "$ck" "${TS[@]}" -H "X-Sidekick-CSRF: $csrf" -d '{"action":"resume","id":"hermes-kanban:t_a"}' "$U/action")
t "web: resume an unfinished answer = changed, 409 (CLI status is read, not just the exit code)" eval '[ "$_b" = 409 ] && grep -q changed "$T/r.body" && [ "$(tail -1 "$SIDEKICK_HOME/state/actions.jsonl" | jq -r .via)" = web ] && [ "$(tail -1 "$SIDEKICK_HOME/state/actions.jsonl" | jq -r .actor)" = owner@example.com ]'
code=$(cu -X POST -b "$ck" "${TS[@]}" -H "X-Sidekick-CSRF: $csrf" -d "{}" "$U/logout")
code2=$(cu -b "$ck" "$U/board.json")
t "web: logout = 204, session gone" eval '[ "$code" = 204 ] && [ "$code2" = 401 ]'
for i in 1 2 3 4; do cu -X POST "${TS[@]}" -d '{"user":"tester","password":"salah"}' "$U/login" >/dev/null; done
code=$(cu -X POST "${TS[@]}" -d '{"user":"tester","password":"goed-wachtwoord"}' "$U/login")
t "web: 5 failures in 15 min = 429 with Retry-After, even for the right password" eval '[ "$code" = 429 ] && grep -qi "^Retry-After: [0-9]" "$T/r.head"'
kill $SRV; wait $SRV 2>/dev/null
HOME="$WH" SIDEKICK_DSCL="$HERE/fake-bin/dscl" SIDEKICK_WEB_USER=tester HERMES_KANBAN_HOME="$KH/.hermes" SIDEKICK_CONFIG="$T/c6.json" SIDEKICK_HERMES_PATHS="$HERE/fake-bin" /usr/bin/ruby "$HERE/../web/server.rb" "$WP" "$SIDEKICK_HOME/state" "$SK" "$HERE/../web/index.html" 2>>"$T/srv.err" &
SRV=$!; for _ in $(seq 50); do /usr/bin/curl -s -o /dev/null "$U/session" && break; sleep 0.1; done
code=$(cu -X POST "${TS[@]}" -d '{"user":"tester","password":"goed-wachtwoord"}' "$U/login")
t "web: the lock survives a server restart" [ "$code" = 429 ]
kill $SRV; wait $SRV 2>/dev/null; rm -f "$SIDEKICK_HOME/state/watch/login-fails"

# T15 usage (AC17, R36, U10): made-up 9router rows; yesterday's row and the cost column stay out.
mkdir -p "$B/.9router/db"; UD="$B/.9router/db/data.sqlite"
d0=$(date -j -f '%Y-%m-%d %H:%M:%S' "$(date +%Y-%m-%d) 00:00:00" +%s)
sqlite3 "$UD" "create table usageHistory (id integer primary key, timestamp text not null, provider, model,
  promptTokens integer default 0, completionTokens integer default 0, cost real default 0, status, tokens);
  insert into usageHistory (timestamp, provider, model, promptTokens, completionTokens, cost, tokens) values
  ('$(iso $((d0 - 60)))', 'p1', 'm1', 999, 999, 9, '{\"cached_tokens\":999}'),
  ('$(iso $d0)', 'p1', 'm1', 100, 10, 1, '{\"cached_tokens\":40}'),
  ('$(iso $((d0 + 1)))', 'p1', 'm1', 50, 5, 1, 'not json'),
  ('$(iso $((d0 + 2)))', 'p2', 'm2', 7, 3, 1, null)"
u0=$(shasum -a 256 "$UD")
u=$(HOME="$B" "$SK" usage --json 2>/dev/null); rc=$?
t "AC17 usage: today only, per provider+model, cache apart from input, no cost" eval '[ $rc = 0 ] && [ "$(jq -c .rows <<< "$u")" = '\''[{"provider":"p1","model":"m1","requests":2,"input":110,"cached":40,"output":15},{"provider":"p2","model":"m2","requests":1,"input":7,"cached":0,"output":3}]'\'' ] && [ "$(jq -r .since <<< "$u")" = "$(date -r $d0 +%Y-%m-%dT00:00:00)$(date +%z | sed "s/..$/:&/")" ]'
t "AC17 usage database unchanged (sha256)" [ "$(shasum -a 256 "$UD")" = "$u0" ]
rm -f "$bj"; HOME="$B" "$SK" watch --once >/dev/null 2>&1
t "R36 watch puts usage into board.json" [ "$(jq -c '.usage.rows | length' "$bj")" = 2 ]
# 1.3.2: without --json a table, most requests first, k/M units, one total line
sqlite3 "$UD" "insert into usageHistory (timestamp, provider, model, promptTokens, completionTokens, tokens) values
  ('$(iso $((d0 + 3)))', 'p2', 'm2', 2500000, 1500, '{\"cached_tokens\":1200000}'), ('$(iso $((d0 + 4)))', 'p2', 'm2', 1, 1, null)"
u=$(HOME="$B" "$SK" usage 2>/dev/null); rc=$?
t "1.3.2 usage table: header, rows by requests, k/M, total" eval '[ $rc = 0 ] && [ "$(awk "{\$1=\$1; print}" <<< "$u" | tail -n +2)" = "PROVIDER MODEL REQUESTS INPUT CACHED OUTPUT
p2 m2 3 1.3M 1.2M 1.5k
p1 m1 2 110 40 15
total 5 1.3M 1.2M 1.5k" ] && ! jq -e . <<< "$u" >/dev/null 2>&1'
# v1.3.5 T79 (AC89, TRD U102): the title is not part of the table, so the widest provider (11 letters) sets column 1
sqlite3 "$UD" "insert into usageHistory (timestamp, provider, model, promptTokens, completionTokens, tokens) values ('$(iso $((d0 + 5)))', 'provider-11', 'mx', 1, 1, null)"
u=$(HOME="$B" "$SK" usage 2>/dev/null); uj=$(HOME="$B" "$SK" usage --json 2>/dev/null)
mc=$(sed -n 2p <<< "$u"); mc=${mc%%MODEL*}
t "AC89 usage: MODEL starts at column 14 at most (provider 11 letters), title on its own line" eval '[ ${#mc} -le 13 ] && sed -n 1p <<< "$u" | grep -q "^9router usage since "'
t "AC89 usage --json unchanged" [ "$(jq -c '.rows | map(.provider)' <<< "$uj")" = '["p2","p1","provider-11"]' ]
sqlite3 "$UD" "alter table usageHistory rename column promptTokens to prompt"
HOME="$B" "$SK" usage --json >/dev/null 2>&1; rc=$?
rm -f "$bj"; HOME="$B" "$SK" watch --once >/dev/null 2>&1
t "AC17 renamed column: usage exits 1, board still written with usage unavailable" eval '[ $rc = 1 ] && jq -e ".usage.rows == null and (.usage.error | length) > 0 and (.cards | arrays)" "$bj" >/dev/null'
rm -rf "$B/.9router"; HOME="$B" "$SK" usage --json >/dev/null 2>&1; rc=$?
rm -f "$bj"; HOME="$B" "$SK" watch --once >/dev/null 2>&1
t "AC17 no 9router: usage exits 1, board.json usage null" eval '[ $rc = 1 ] && jq -e ".usage == null" "$bj" >/dev/null'

# T16 web (R35, U8, AC16 local part): state/web/ on 127.0.0.1 only; the page itself is checked in a browser.
jq '.web.port = 80' "$SIDEKICK_HOME/config.json" > "$T/cw.json"
SIDEKICK_CONFIG="$T/cw.json" "$SK" check >/dev/null 2>&1; rc=$?
t "web.port below 1024 is a config error (exit 2)" [ $rc = 2 ]
WP=$((20000 + RANDOM % 20000)); jq --argjson p $WP '.web.port = $p | .pollSeconds = 10' "$SIDEKICK_HOME/config.json" > "$T/cw.json"
# Run through a symlink, as installed in ~/.local/bin: index.html must still come from next to the real file.
ln -s "$SK" "$T/sk-link"; rm -rf "$SIDEKICK_HOME/state/web"
(HOME="$B" SIDEKICK_CONFIG="$T/cw.json" exec "$T/sk-link" watch >/dev/null 2>&1) & wpid=$!
for _ in $(seq 40); do /usr/bin/curl -s -o /dev/null "http://127.0.0.1:$WP/" && break; sleep 0.25; done
code() { /usr/bin/curl -s -o /dev/null -m 3 -w '%{http_code}' --path-as-is "http://$1:$WP/$2"; }
t "U8 web: index.html and board.json answer 200 on 127.0.0.1" eval '[ "$(code 127.0.0.1 "")" = 200 -a "$(code 127.0.0.1 board.json)" = 200 ]'
t "R35 symlinked CLI serves the real web/index.html" cmp -s "$HERE/../web/index.html" "$SIDEKICK_HOME/state/web/index.html"
t "U8 web: board.json is the board watch wrote, minus ask/actions/chat (AC41), quota (U53) and session names (U128)" eval '[ "$(jq -c ".cards |= map(del(.ask, .actions, .chat)) | del(.quota, .sessions)" "$bj")" = "$(jq -c . "$SIDEKICK_HOME/state/web/board.json")" ]'
t "U8 web: ../ outside state/web is refused" eval '[ "$(code 127.0.0.1 ../board.json)" != 200 -a "$(code 127.0.0.1 ../../config.json)" != 200 ]'
lan=$(ipconfig getifaddr en0 2>/dev/null || ipconfig getifaddr en1 2>/dev/null)
t "U8 web: not reachable on the LAN address" eval '[ -z "$lan" ] || [ "$(code "$lan" "")" = 000 ]'
kill $wpid; wait $wpid 2>/dev/null; sleep 0.5
t "web server stops with watch" eval '[ "$(code 127.0.0.1 "")" = 000 ]'

# v1.1 clean with the fake mo. HOME is a temp folder: the real ~/.config/mole is never read or written.
"$SK" switch w1 on > /dev/null; "$SK" switch w2 on > /dev/null
CH="$T/cleanhome"; mkdir -p "$CH/.fm" "$CH/Library/Caches/app" "$D/repo/.next" "$D/repo/build" "$FAKE_ROOT/w1/.fm"
git -C "$D/repo" init -q; echo .next > "$D/repo/.gitignore"
printf '%s\n' "$CH/Library/Caches/app  # 2.0MB" "$CH/Library/Logs/Sidekick  # 4KB" "$CH/.Trash/doc  # 1KB" \
  "$D/repo/.next  # 1.5GB" "$D/repo/build  # 300MB" "$CH/Library/Caches/app/x  # 4KB, counted under $CH/Library/Caches/app" > "$CH/.fm/list"
printf '%s\n' "$FAKE_ROOT/w1/Library/Caches/z  # 10MB" > "$FAKE_ROOT/w1/.fm/list"
mkdir -p "$FAKE_ROOT/w1/.config/mole"; : > "$FAKE_ROOT/w1/.config/mole/whitelist"
mkdir -p "$CH/.config/mole"; printf '%s\n' "/mine/keep" > "$CH/.config/mole/whitelist"
skc() { HOME="$CH" "$SK" clean "$@"; }
cj=$(skc check host --json); rc=$?
t "clean check: exit 0, host ok, mole version" [ $rc = 0 -a "$(jq -r '.machines[0] | "\(.state) \(.mole)"' <<< "$cj")" = "ok 1.75.0" ]
t "clean check: logs and Trash protected, user line kept, block marked" eval 'grep -qxF "$CH/Library/Logs" "$CH/.config/mole/whitelist" && grep -qxF "$CH/.Trash" "$CH/.config/mole/whitelist" && grep -qxF /mine/keep "$CH/.config/mole/whitelist" && [ "$(grep -c "^# >>> sidekick" "$CH/.config/mole/whitelist")" = 1 ]'
t "clean check: git-ignored .next and caches are auto, unignored build is reported" \
  [ "$(jq -c '.machines[0] | [.auto.items, .report.items, (.report.bytes / 1048576 | round)]' <<< "$cj")" = '[2,1,300]' ]
t "clean check: deletes nothing" [ ! -e "$CH/.fm/log" ]
t "clean check: state file written" [ "$(jq -r .name "$SIDEKICK_HOME/state/clean/host.json")" = host ]
skc check host > /dev/null; t "clean check twice: still one block" [ "$(grep -c "^# >>> sidekick" "$CH/.config/mole/whitelist")" = 1 ]
skc run host > "$T/cr.out" 2>&1; rc=$?
t "clean run: unignored build protected as an exact path, then mo clean runs" eval '[ $rc = 0 ] && grep -qxF "$D/repo/build" "$CH/.config/mole/whitelist" && grep -q "^clean " "$CH/.fm/log"'
t "clean run: recorded as quiet external 'sidekick: clean'" [ "$(grep '"label":"sidekick: clean"' "$J" | grep -c '"quiet":true')" -ge 1 -a "$(field "$(last)" status)" = ok ]
t "clean run: last kept in the state file" [ "$(jq -r .last.trigger "$SIDEKICK_HOME/state/clean/host.json")" = manual ]
echo 1 > "$CH/.fm/dryrc"; : > "$CH/.fm/log"
skc run host 2> "$T/cr2.err"; rc=$?
t "clean run: incomplete dry run = exit 1, mo clean not run" eval '[ $rc = 1 ] && [ ! -s "$CH/.fm/log" ] && grep -q "incomplete" "$T/cr2.err"'
rm -f "$CH/.fm/dryrc"
t "clean: project-cache stage protected (.next and build patterns in the block)" eval 'grep -qxF "/*/.next/*" "$CH/.config/mole/whitelist" && grep -qxF "/*/build" "$CH/.config/mole/whitelist"'
echo "$D/elsewhere/.next/cache" > "$CH/.fm/extra"   # under no path the dry run listed
skc run host 2> "$T/cr3.err"; rc=$?; rm -f "$CH/.fm/extra"
t "clean run: a path removed but not in the dry run = exit 1, reported" eval '[ $rc = 1 ] && grep -q "did not list" "$T/cr3.err"'
# Mole 1.75+: owner cache commands and a file born after the dry run next to a listed cache file are not divergences
mkdir -p "$CH/Library/Caches/app"; printf '%s\n' "$CH/.npm (owner command: npm cache)" "$CH/.cache/uv (owner command: uv cache)" "$CH/Library/pnpm/store/v10 (owner command: pnpm cache)" "$CH/Library/Caches/new-after-dry.log" "brew cleanup (owner command: 15.3MB)" > "$CH/.fm/extra"
skc run host 2> "$T/cr4.err"; rc=$?
t "clean run: owner cache commands + new file beside a listed cache = ok" eval '[ $rc = 0 ] && ! grep -q "did not list\|outside known" "$T/cr4.err"'
t "v1.4.5 U144: a pathless owner command label (brew cleanup) is not counted as a path" eval '[ $rc = 0 ]'
echo "$CH/Documents (owner command: rogue)" > "$CH/.fm/extra"
skc run host 2> "$T/cr5.err"; rc=$?; rm -f "$CH/.fm/extra"
t "clean run: owner command outside known caches = exit 1" eval '[ $rc = 1 ] && grep -q "outside known caches" "$T/cr5.err"'
skc check w1 > /dev/null; rc=$?
t "clean check worker: over ssh, worker HOME" [ $rc = 0 -a "$(jq -r '.auto.items' "$SIDEKICK_HOME/state/clean/w1.json")" = 1 ]
c=$("$SK" claim w1 --label busy --pid $$); skc run w1 2>/dev/null; rc=$?; "$SK" release "$c"
t "clean run: busy worker = exit 4, nothing run" eval '[ $rc = 4 ] && [ ! -e "$FAKE_ROOT/w1/.fm/log" ]'
touch "$FAKE_ROOT/w2.down"; skc check w2 > /dev/null; rc=$?; rm -f "$FAKE_ROOT/w2.down"
t "clean check: off worker reported off, exit 0" [ $rc = 0 -a "$(jq -r .state "$SIDEKICK_HOME/state/clean/w2.json")" = off ]
mkdir -p "$T/nomo"; for x in ssh jq; do ln -sf "$(command -v $x)" "$T/nomo/$x"; done   # a PATH with no Mole at all
SIDEKICK_MO_PATHS="" PATH="$T/nomo:/usr/bin:/bin:/usr/sbin:/sbin" HOME="$CH" "$SK" clean check host 2>/dev/null >/dev/null; rc=$?
t "clean check: no Mole = no-mole, exit 1" [ $rc = 1 -a "$(jq -r .state "$SIDEKICK_HOME/state/clean/host.json")" = no-mole ]
jq '. + {clean: {auto: true, thresholdGB: 100000, minHours: 6}}' "$SIDEKICK_HOME/config.json" > "$T/c5.json"
: > "$CH/.fm/log"; rm -f "$SIDEKICK_HOME/state/clean/at-"*
"$SK" switch w1 off > /dev/null; "$SK" switch w2 off > /dev/null
sysctl() { case "$*" in "-n vm.loadavg") echo "{ 0.10 0.10 0.10 }" ;; *) command sysctl "$@" ;; esac; }; export -f sysctl
HOME="$CH" SIDEKICK_CONFIG="$T/c5.json" "$SK" watch --once > "$T/cw.log" 2>&1
for _ in $(seq 50); do [ "$(jq -r '.last.trigger // ""' "$SIDEKICK_HOME/state/clean/host.json" 2>/dev/null)" = auto ] && break; sleep 0.2; done
t "R42 watch: disk below threshold -> automatic cleanup on host, recorded as auto" eval '[ "$(jq -r .last.trigger "$SIDEKICK_HOME/state/clean/host.json")" = auto ] && grep -q "^clean " "$CH/.fm/log"'
n=$(grep -c . "$CH/.fm/log"); HOME="$CH" SIDEKICK_CONFIG="$T/c5.json" "$SK" watch --once > /dev/null 2>&1; sleep 1
t "R42 watch: not again within minHours" [ "$(grep -c . "$CH/.fm/log")" = "$n" ]
unset -f sysctl; "$SK" switch w1 on > /dev/null; "$SK" switch w2 on > /dev/null
c=$("$SK" claim w1 --label "CI on w1" --pid $$); skc check host > /dev/null; "$SK" release "$c"
t "clean: a claim on a worker does not make the host busy" [ "$(jq -r .state "$SIDEKICK_HOME/state/clean/host.json")" = ok ]
c=$("$SK" claim host --label "job on host" --pid $$); skc run host 2>/dev/null; rc=$?; "$SK" release "$c"
t "clean: a job on the host = host busy, exit 4" [ $rc = 4 ]
skc nope 2>/dev/null; t "clean: bad subcommand exits 2" [ $? = 2 ]
for bad in '{"clean":{"thresholdGB":0}}' '{"clean":{"minHours":200}}' '{"clean":{"whitelist":["rel/path"]}}' '{"clean":{"whitelist":["~/../x"]}}'; do
  jq --argjson b "$bad" '. + $b' "$SIDEKICK_HOME/config.json" > "$T/c4.json"
  SIDEKICK_CONFIG="$T/c4.json" "$SK" check 2>/dev/null; t "clean config $bad rejected, exit 2" [ $? = 2 ]
done

t "every jobs.jsonl line is valid JSON" sh -c "while IFS= read -r l; do printf '%s' \"\$l\" | plutil -extract id raw -o - - >/dev/null || exit 1; done < '$J'"

# v1.3 T48 (AC52, R78): slots. The base config pins maxJobs 1 and queue.waitMinutes 0 (v1.2); here maxJobs is
# absent = default 2. The queue stays off until the T54 block below.
C6="$T/c6.json"; jq 'del(.workers[].maxJobs)' "$SIDEKICK_HOME/config.json" > "$C6"
sk6() { SIDEKICK_CONFIG="$C6" "$SK" "$@"; }
L6="$SIDEKICK_HOME/state/lock"
sleep 60 & P1=$!
a=$(sk6 claim w1 --label s1 --pid $P1); ra=$?
b=$(sk6 claim w1 --label s2 --pid $P1); rb=$?
t "AC52 no maxJobs: two claims on one worker both get a slot" [ $ra = 0 -a $rb = 0 -a -L "$L6/w1" -a -L "$L6/w1.2" ]
sk6 status --json > "$T/st6.json"
t "AC52 status: running 2, maxJobs 2, busy true" [ "$(jq -c '.workers[0] | [.running, .maxJobs, .busy]' "$T/st6.json")" = '[2,2,true]' ]
t "AC52 idle worker: running 0, busy false" [ "$(jq -c '.workers[1] | [.running, .maxJobs, .busy]' "$T/st6.json")" = '[0,2,false]' ]
sk6 claim w1 --label s3 --pid $P1 >/dev/null 2>&1; rc=$?
t "AC52 third claim on a full worker exits 1" [ $rc = 1 ]
sk6 release "$a"
t "U63 release frees exactly its own slot (same --pid)" [ ! -e "$L6/w1" -a -L "$L6/w1.2" ]
skc run w1 2>/dev/null >/dev/null; rc=$?
t "AC56 clean: one slot taken = busy, exit 4" [ $rc = 4 ]
sk6 release "$b"
c=$(sk6 claim w1 --label ex --exclusive --pid $P1); rc=$?
t "U63 claim --exclusive takes every slot" [ $rc = 0 -a -L "$L6/w1" -a -L "$L6/w1.2" ]
sk6 claim w1 --label s4 --pid $P1 >/dev/null 2>&1; rc=$?
t "U63 nothing else fits next to an exclusive job" [ $rc = 1 ]
sk6 release "$c"
t "U63 release of an exclusive job frees every slot" [ -z "$(ls -A "$L6")" ]
a=$(sk6 claim w1 --label s1 --pid $P1)
sk6 claim w1 --label ex --exclusive --pid $P1 >/dev/null 2>&1; rc=$?
t "U63 --exclusive with one slot taken exits 1, takes nothing" [ $rc = 1 -a "$(ls -A "$L6")" = w1 ]
sk6 release "$a"
kill $P1; wait $P1 2>/dev/null
SIDEKICK_CONFIG="$SIDEKICK_HOME/config.json" "$SK" claim w1 --label one --pid $$ > "$T/m1" && "$SK" claim w1 --label two --pid $$ >/dev/null 2>&1; rc=$?
"$SK" release "$(cat "$T/m1")"
t "AC52 maxJobs 1: the second claim gets no slot" [ $rc = 1 ]
sk6 run sh -c 'sleep 4; pwd' > "$T/o61" &
locks 1
sk6 run sh -c 'sleep 4; pwd' > "$T/o62" &
locks 2
wait
t "AC52 two runs at once, two workers: fewest slots first, so different workers" eval '[ "$(wk "$T/o61")" != "$(wk "$T/o62")" ] && grep -q "$FAKE_ROOT/w" "$T/o61" && grep -q "$FAKE_ROOT/w" "$T/o62"'
# T-32: two runs from one folder on one worker (maxJobs 2) shared ~/.sidekick/work/<name>-<hash>; the first
# finisher deleted it and the second ended pull-failed with its results lost.
rm -f r1.txt r2.txt; echo b > in.txt
sk6 run --on w1 sh -c 'sleep 2; echo a > r1.txt' > /dev/null 2>&1 &
locks 1
sk6 run --on w1 sh -c 'sleep 4; cat in.txt > r2.txt' > /dev/null 2>&1 &
locks 2
wait
t "T-32 two runs, one folder, one worker: both ok" [ "$(grep '"event":"end"' "$J" | tail -2 | grep -c '"status":"ok"')" = 2 ]
t "T-32 both results pulled back to host" [ "$(cat r1.txt r2.txt 2>/dev/null)" = "$(printf 'a\nb')" ]
rm -f r1.txt r2.txt in.txt
jq '.workers[0].maxJobs = 9' "$C6" > "$T/c7.json"
SIDEKICK_CONFIG="$T/c7.json" "$SK" check 2>/dev/null; t "config: maxJobs 9 rejected, exit 2" [ $? = 2 ]

# v1.3 T54 + K21/K22/K24 (AC55-AC58): the queue. maxJobs 1 keeps one claim = one full worker; queue.waitMinutes
# absent = default 60. Waiters run in the background and are awaited through state/queue/, never a fixed sleep.
C8="$T/c8.json"; jq 'del(.queue)' "$SIDEKICK_HOME/config.json" > "$C8"
sk8() { SIDEKICK_CONFIG="$C8" "$SK" "$@"; }
export SIDEKICK_QUEUE_POLL=0.2
Q="$SIDEKICK_HOME/state/queue"; CB="$SIDEKICK_HOME/state/claim-busy.log"
qn() { for _ in $(seq 1 100); do [ "$(ls "$Q" | grep -vc '\.tmp$')" = "$1" ] && return 0; sleep 0.1; done; return 1; }
cbl() { grep -c . "$CB" 2>/dev/null || echo 0; }
sleep 300 & P1=$!
h1=$(sk8 claim w1 --label hold1 --pid $P1); h2=$(sk8 claim w2 --label hold2 --pid $P1)
sk8 run --label q1 pwd > "$T/q1" 2>/dev/null & Q1=$!
qn 1
t "AC55 all slots taken: run waits, no start line, nothing on the host" eval '! grep -q "\"label\":\"q1\",\"kind\":\"run\"" "$J" && [ ! -s "$T/q1" ]'
sk8 status --json > "$T/sq.json"
t "AC55 status queue[]: kind, label, both candidates, since, pos 1, no pid" [ "$(jq -c '.queue | map([.kind, .label, .workers, (.since | length > 0), .pos, has("pid")])' "$T/sq.json")" = '[["run","q1",["w1","w2"],true,1,false]]' ]
t "status workers[].waiting counts the ticket" [ "$(jq -c '[.workers[].waiting]' "$T/sq.json")" = '[1,1]' ]
t "board --json carries queue[] and running/maxJobs/waiting" [ "$(sk8 board --json | jq -c '[(.queue | length), .workers[0].running, .workers[0].maxJobs, .workers[0].waiting]')" = '[1,1,1,1]' ]
t "T57 board --json carries waitMinutes and workers[].reason for the page" [ "$(sk8 board --json | jq -c '[(.waitMinutes | numbers | . >= 0), (.workers[0] | has("reason"))]')" = '[true,true]' ]
n=$(cbl); sk8 claim w1 --label "ci: full" --pid $P1 >/dev/null 2>&1; rc=$?
t "AC56 claim on a full worker: exit 1, no ticket, one claim-busy line 'full'" eval '[ $rc = 1 ] && qn 1 && [ $(cbl) = $((n + 1)) ] && tail -1 "$CB" | grep -q "	w1	full	ci: full$"'
sleep 1.2; sk8 claim w1 --label q2 --wait --pid $P1 > "$T/q2" 2>/dev/null & Q2=$!
qn 2
t "AC56 claim --wait queues as kind external for its one worker, behind the run" [ "$(sk8 status --json | jq -c '.queue | map([.kind, .workers, .pos])')" = '[["run",["w1","w2"],1],["external",["w1"],2]]' ]
sk8 release "$h1"
wait $Q1
t "AC55 a freed slot goes to the oldest ticket: run on w1" grep -q "$FAKE_ROOT/w1" "$T/q1"
s=$(grep '"label":"q1","kind":"run"' "$J" | head -1)
t "AC55 start line has queuedAt and waitMs, pick unchanged" eval '[ -n "$(field "$s" queuedAt)" ] && [ "$(field "$s" waitMs)" -ge 0 ] && [ "$(field "$s" pick)" = idle-load ]'
wait $Q2
q2=$(cat "$T/q2")
t "AC56 claim --wait prints its id once the slot is free" [ -n "$q2" -a -f "$SIDEKICK_HOME/state/running/$q2" ]
t "claim --wait start line has waitMs" [ -n "$(field "$(grep "\"id\":\"$q2\",\"event\":\"start\"" "$J")" waitMs)" ]
# Turn (K22): a waiter with a long poll; the slot is free but it is the run's turn.
SIDEKICK_QUEUE_POLL=4 sk8 run --on w1 --label turn pwd > "$T/q3" 2>/dev/null & Q3=$!
qn 1
sk8 release "$q2"
n=$(cbl); sk8 claim w1 --label "ci: turn" --pid $P1 >/dev/null 2>&1; rc=$?
t "K22 free slot that is a queued run's turn: claim exits 1, line 'turn'" eval '[ $rc = 1 ] && [ $(cbl) = $((n + 1)) ] && tail -1 "$CB" | grep -q "	w1	turn	ci: turn$"'
n=$(cbl); sk8 claim w1 --label ex --exclusive --pid $P1 >/dev/null 2>&1; rc=$?
t "AC56 --exclusive with a ticket waiting for the worker: exit 1, not logged (U75)" [ $rc = 1 -a "$(cbl)" = "$n" ]
wait $Q3
t "the queued run got its turn on w1" grep -q "$FAKE_ROOT/w1" "$T/q3"
# Order: two waiters more than a second apart; the first in gets the slot first.
h1=$(sk8 claim w1 --label hold1 --pid $P1)
sk8 run --on w1 --label q-first pwd >/dev/null 2>&1 & Q4=$!; qn 1; sleep 1.1
sk8 run --on w1 --label q-second pwd >/dev/null 2>&1 & Q5=$!; qn 2
sk8 release "$h1"; wait $Q4 $Q5
t "AC55 two waiters: the one that came first starts first" [ "$(grep '"event":"start"' "$J" | grep -oE '"label":"q-(first|second)"' | tr '\n' ' ')" = '"label":"q-first" "label":"q-second" ' ]
# Waiter dies (AC57): kill -9 skips its trap; the next reader drops the ticket.
h1=$(sk8 claim w1 --label hold1 --pid $P1)
SIDEKICK_CONFIG="$C8" "$SK" run --on w1 --label dies pwd >/dev/null 2>&1 & Q6=$!; qn 1
kill -9 $Q6; wait $Q6 2>/dev/null
t "AC57 dead waiter: its ticket is gone at the next read" eval '[ "$(sk8 status --json | jq ".queue | length")" = 0 ] && qn 0'
SIDEKICK_CONFIG="$C8" "$SK" run --on w1 --label term pwd >/dev/null 2>&1 & Q6=$!; qn 1
kill -TERM $Q6; wait $Q6 2>/dev/null
t "a stopped waiter removes its own ticket" qn 0
# Wait limit (AC57): age comes from the ticket, so the test moves its time back past 60 minutes.
C9="$T/c9.json"; jq 'del(.queue) | .parity.auto = false' "$C2" > "$C9"
sk9() { HOME="$H" SIDEKICK_CONFIG="$C9" "$SK" "$@"; }
sk9 watch --once >/dev/null 2>&1; n=$(sent)
sk8 run --on w1 --label late sh -c 'touch ran-late' 2>"$T/late.err" & Q7=$!; qn 1
touch -t "$(date -v-60M +%Y%m%d%H%M)" "$Q"/*
wait $Q7; rc=$?
e=$(grep '"status":"expired"' "$J" | tail -1)
t "AC57 wait limit: run exits 4, not run anywhere, one expired line, no start line" eval '[ $rc = 4 ] && [ ! -e ran-late ] && [ "$(field "$e" label)" = late ] && [ "$(field "$e" kind)" = run ] && [ "$(field "$e" waitMs)" -ge 3600000 ] && ! grep "\"event\":\"start\"" "$J" | grep -q "\"label\":\"late\""'
t "AC57 expired says why on stderr" grep -q "not run anywhere" "$T/late.err"
sk9 watch --once >/dev/null 2>&1; sk9 watch --once >/dev/null 2>&1
t "AC57 one Telegram message for the expired job" eval '[ "$(sent)" = $((n + 1)) ] && lastsent | grep -qx "Expired · late" && lastsent | grep -qx "Machine: w1"'
t "BSD 9.3 expired today = stuck card, reason expired, machine = the worker it waited for" [ "$(sk8 board --json | jq -c '[.cards[] | select(.agent == "late") | [.state, .reason, .machine]]')" = '[["stuck","expired","w1"]]' ]
sk8 claim w1 --label wl --wait --pid $P1 >/dev/null 2>&1 & Q8=$!; qn 1
touch -t "$(date -v-60M +%Y%m%d%H%M)" "$Q"/*
wait $Q8; rc=$?
t "AC57 claim --wait past the limit exits 1" [ $rc = 1 ]
# Worker gone while waiting (AC58).
sk8 run --on w1 --label gone pwd > "$T/q9" 2>/dev/null & Q9=$!; qn 1
"$SK" switch w1 off >/dev/null
wait $Q9
t "AC58 the only worker switched off while waiting: run on the host, all-off" eval '[ "$(cat "$T/q9")" = "$D/proj" ] && [ "$(field "$(grep "\"label\":\"gone\",\"kind\":\"run\"" "$J")" pick)" = all-off ]'
"$SK" switch w1 on >/dev/null
sk8 claim w1 --label cw --wait --pid $P1 >/dev/null 2>&1 & Q8=$!; qn 1
"$SK" switch w1 off >/dev/null; wait $Q8; rc=$?; "$SK" switch w1 on >/dev/null
t "AC58 claim --wait: worker off while waiting = exit 1" [ $rc = 1 ]
sk8 run --label stay pwd > "$T/q10" 2>/dev/null & Q10=$!; qn 1
"$SK" switch w1 off >/dev/null; sleep 4
t "AC58 another candidate still on: the job keeps waiting" qn 1
sk8 release "$h2"; wait $Q10; "$SK" switch w1 on >/dev/null
t "AC58 then it runs on that candidate" grep -q "$FAKE_ROOT/w2" "$T/q10"
sk8 release "$h1"
SIDEKICK_CONFIG="$SIDEKICK_HOME/config.json" "$SK" claim w1 --label h --pid $P1 > "$T/m1"
"$SK" run --on w1 pwd > "$T/q11" 2>/dev/null
t "AC58 queue.waitMinutes 0: run goes to the host as all-busy (v1.2)" eval '[ "$(cat "$T/q11")" = "$D/proj" ] && [ "$(field "$(starts)" pick)" = all-busy ]'
"$SK" claim w1 --label w0 --wait --pid $P1 >/dev/null 2>&1; rc=$?
t "BSD 9.7 queue.waitMinutes 0: claim --wait does not wait" eval '[ $rc = 1 ] && qn 0'
"$SK" release "$(cat "$T/m1")"
kill $P1; wait $P1 2>/dev/null
jq '.queue.waitMinutes = 2000' "$C8" > "$T/c10.json"
SIDEKICK_CONFIG="$T/c10.json" "$SK" check 2>/dev/null; t "config: queue.waitMinutes 2000 rejected, exit 2" [ $? = 2 ]
unset SIDEKICK_QUEUE_POLL
t "every jobs.jsonl line is still valid JSON" sh -c "while IFS= read -r l; do printf '%s' \"\$l\" | plutil -extract id raw -o - - >/dev/null || exit 1; done < '$J'"

# T42 quota (AC43-AC48): fake providers = fake-bin/curl, fake Keychain = fake-bin/security, fake HOME, made-up tokens.
QH="$T/qh"; QS="$SIDEKICK_HOME/state"; QR="$FAKE_ROOT/quota"; mkdir -p "$QH/.codex" "$QH/.claude" "$QR"
CQ="$T/cq.json"; jq '.quota = {minutes: 5}' "$C9" > "$CQ"
skq() { HOME="$QH" SIDEKICK_CONFIG="$CQ" "$SK" "$@"; }
export SIDEKICK_CLOCK="$(date +%Y-%m-%d) 12:00"
E0=$(date -j -f '%Y-%m-%d %H:%M:%S' "$SIDEKICK_CLOCK:00" +%s)
clk() { SIDEKICK_CLOCK=$(date -r $((E0 + $1 * 60)) '+%Y-%m-%d %H:%M'); }   # clk <minutes after E0>
iso8() { date -r "$1" +%Y-%m-%dT%H:%M:%S%z | sed 's/..$/:&/'; }
reqs() { grep -c . "$QR/requests" 2>/dev/null || echo 0; }
date -v+10y +%s > "$QS/watch/quota-at"   # watch must not start its own quota run in the middle of these checks
skq quota --json > "$T/q0.json"; rc=$?
t "AC45 no login anywhere: exit 0, host has no sources, no request" eval '[ $rc = 0 ] && [ "$(jq -c ".machines[0] | [.name, .sources]" "$T/q0.json")" = "[\"host\",[]]" ] && [ "$(reqs)" = 0 ]'
TOKX=tok-codex-made-up-1 TOKC=tok-claude-made-up-2 TOKK=tok-claude-keychain-3 TOKA=tok-antigravity-made-up-4
printf '{"auth_mode":"chatgpt","last_refresh":"2026-11-20T00:00:00Z","tokens":{"access_token":"%s","account_id":"acct-made-up","refresh_token":"rt-made-up"}}' "$TOKX" > "$QH/.codex/auth.json"
chmod 600 "$QH/.codex/auth.json"
printf '{"plan_type":"example","email":"someone@example.com","user_id":"user-made-up","rate_limit":{"allowed":true,"limit_reached":false,"primary_window":{"used_percent":12,"limit_window_seconds":18000,"reset_after_seconds":18000,"reset_at":%s},"secondary_window":{"used_percent":64,"limit_window_seconds":604800,"reset_at":%s}},"credits":{"has_credits":false,"balance":"0"},"model_usage":{"m":{"available_at":1}}}' \
  $((E0 + 18000)) $((E0 + 3 * 86400)) > "$QR/codex.json"
rm -f "$QS/quota.json"; skq quota --json > "$T/q1.json"
t "AC43 codex ok: 5h and 7d, usedPct, ISO resetAt, limited, plan, credits" [ "$(jq -c '.machines[0].sources[0] | [.name, .state, .plan, .limited, .credits.balance, [.windows[] | [.name, .usedPct, .resetAt]]]' "$T/q1.json")" = \
  "[\"codex\",\"ok\",\"example\",false,0,[[\"5h\",12,\"$(iso8 $((E0 + 18000)))\"],[\"7d\",64,\"$(iso8 $((E0 + 3 * 86400)))\"]]]" ]
t "BSD 9.2 document: ts, minutes, lowPct, machines with host first, workers none" [ "$(jq -c '[.minutes, .lowPct, [.machines[] | [.name, .state]]]' "$T/q1.json")" = '[5,10,[["host","ok"],["w1","none"],["w2","none"]]]' ]
t "U66 allow-list: no email, user id, account id or model_usage in the result" eval '! grep -qE "example.com|user-made-up|acct-made-up|model_usage|available_at" "$T/q1.json" "$QS/quota.json"'
t "state/quota.json mode 600" [ "$(stat -f %Lp "$QS/quota.json")" = 600 ]
t "AC47 codex: one GET to the quota path with the four headers" [ "$(cat "$QR/requests")" = "GET /wham/usage Authorization ChatGPT-Account-ID OpenAI-Beta originator" ]
skq quota --json >/dev/null; clk 4; skq quota >/dev/null; clk 0
t "AC48 two quota calls inside quota.minutes = one request" [ "$(reqs)" = 1 ]
skq quota > "$T/q1.txt"
t "R64 text: one line per machine, source and window" eval 'grep -qx "host codex ok 5h 12% used, resets $(iso8 $((E0 + 18000)))" "$T/q1.txt" && grep -qx "w1 none no CLI logged in" "$T/q1.txt"'
# Claude: file and Keychain, the later expiresAt (ms) wins; Keychain content only with quota.keychain (U67).
printf '{"five_hour":{"utilization":20,"resets_at":"%s"},"seven_day":{"utilization":50.5,"resets_at":null},"seven_day_opus":{"utilization":5,"resets_at":"%s"},"limits":[{"x":1}],"extra_usage":{"y":2}}' \
  "$(date -u -r $((E0 + 3600)) +%Y-%m-%dT%H:%M:%S.000000Z)" "$(iso8 $((E0 + 86400)))" > "$QR/claude.json"
KCC="$FAKE_TG/kc/Claude Code-credentials."
printf '{"claudeAiOauth":{"accessToken":"%s","expiresAt":%s000,"refreshToken":"rt-k"}}' "$TOKK" $((E0 + 7200)) > "$KCC"
rm -f "$QS/quota.json"; : > "$FAKE_TG/kc.log"; skq quota --json > "$T/q2.json"
t "AC44 Keychain item, quota.keychain off, no file: permit, item content never asked (U67)" eval '[ "$(jq -r ".machines[0].sources[] | select(.name == \"claude\") | .state" "$T/q2.json")" = permit ] && ! grep -q "find s w" "$FAKE_TG/kc.log" && ! grep -q "claude.invalid\|/api/oauth" "$QR/requests"'
printf '{"claudeAiOauth":{"accessToken":"%s","expiresAt":%s000,"refreshToken":"rt-f"}}' "$TOKC" $((E0 - 60)) > "$QH/.claude/.credentials.json"
rm -f "$QS/quota.json"; skq quota --json > "$T/q3.json"
t "AC44 file expired and Keychain not allowed: permit" [ "$(jq -r '.machines[0].sources[] | select(.name == "claude") | .state' "$T/q3.json")" = permit ]
n=$(reqs); skq quota --keychain --json > "$T/q4.json"
t "A28 --keychain reads the item once, Keychain token is newer: claude ok" eval '[ "$(jq -c ".machines[0].sources[] | select(.name == \"claude\") | [.state, [.windows[].name]]" "$T/q4.json")" = "[\"ok\",[\"5h\",\"7d\",\"7d opus\"]]" ] && grep -q "find s w" "$FAKE_TG/kc.log"'
t "A28 --keychain turns quota.keychain on" [ "$(plutil -extract quota.keychain raw -o - "$CQ")" = true ]
t "BSD 9.2 claude map: utilization, resets_at to local ISO, null kept; limits and extra_usage dropped" eval '[ "$(jq -c ".machines[0].sources[] | select(.name == \"claude\") | [.windows[] | [.usedPct, .resetAt]]" "$T/q4.json")" = "[[20,\"$(iso8 $((E0 + 3600)))\"],[50.5,null],[5,\"$(iso8 $((E0 + 86400)))\"]]" ] && ! grep -q "extra_usage\|limits" "$QS/quota.json"'
t "AC47 claude: GET with bearer, beta and version headers" grep -qx "GET /api/oauth/usage Authorization anthropic-beta anthropic-version" "$QR/requests"
# U137: the live payload (10-12) has five_hour null, a seven_day_breakdown object without utilization, and limits[]
cp "$QR/claude.json" "$T/claude.old"
printf '{"five_hour":null,"seven_day":{"utilization":100.0,"resets_at":"%s"},"seven_day_breakdown":{"as_of":"x","rows":[],"window_started_at":"y"},"limits":[{"kind":"weekly_all","percent":100,"percent_precise":100.0,"resets_at":"%s","is_active":true},{"kind":"weekly_scoped","percent":40,"resets_at":null,"scope":{"model":{"display_name":"Fable"}},"is_active":false}]}' \
  "$(iso8 $((E0 + 2 * 86400)))" "$(iso8 $((E0 + 2 * 86400)))" > "$QR/claude.json"
rm -f "$QS/quota.json"; skq quota --json > "$T/qreal.json"
t "U137 claude live shape: limits become 7d and 7d fable, seven_day_breakdown ignored" jq -e '[.machines[0].sources[] | select(.name == "claude") | (.state == "ok" and ([.windows[] | [.name, .usedPct]] == [["7d",100],["7d fable",40]]))] | all' "$T/qreal.json"
cp "$T/claude.old" "$QR/claude.json"
# U138: Cloud Code (Antigravity / Gemini Code Assist CLI): oauth_creds.json, POST, buckets -> windows.
mkdir -p "$QH/.gemini"
printf '{"access_token":"%s","expiry":"%s"}' "$TOKA" "$(date -u -r $((E0 + 3600)) +%Y-%m-%dT%H:%M:%SZ)" > "$QH/.gemini/oauth_creds.json"
printf '{"buckets":[{"modelId":"gemini-3-pro","remainingFraction":0.75,"resetTime":"%s"},{"modelId":"claude-sonnet","remainingFraction":0.2,"resetTime":null}]}' \
  "$(date -u -r $((E0 + 86400)) +%Y-%m-%dT%H:%M:%SZ)" > "$QR/antigravity.json"
rm -f "$QS/quota.json"; skq quota --json > "$T/qag.json"
t "U138 antigravity: buckets become windows, usedPct from remainingFraction" jq -e '[.machines[0].sources[] | select(.name == "antigravity") | (.state == "ok" and ([.windows[] | [.name, .usedPct]] == [["claude-sonnet",80],["gemini-3-pro",25]]))] | all' "$T/qag.json"
t "U138 antigravity: one POST to the quota method with bearer and JSON type" grep -qx "POST /v1internal:retrieveUserQuota Authorization Content-Type" "$QR/requests"
echo 403 > "$QR/antigravity.code"; rm -f "$QS/quota.json"; skq quota --json > "$T/qag2.json"
t "U138 antigravity 403 (no licence): error http 403, not login" [ "$(jq -c '.machines[0].sources[] | select(.name == "antigravity") | [.state, .error]' "$T/qag2.json")" = '["error","http 403"]' ]
rm -f "$QR/antigravity.code" "$QH/.gemini/oauth_creds.json"
printf '{"claudeAiOauth":{"accessToken":"%s","expiresAt":%s000}}' "$TOKK" $((E0 - 120)) > "$KCC"
rm -f "$QS/quota.json"; n=$(grep -c oauth "$QR/requests"); skq quota --json > "$T/q5.json"
t "AC44 both expired: login and no request (U52)" eval '[ "$(jq -r ".machines[0].sources[] | select(.name == \"claude\") | .state" "$T/q5.json")" = login ] && [ "$(grep -c oauth "$QR/requests")" = "$n" ]'
printf '{"claudeAiOauth":{"accessToken":"%s","expiresAt":%s000}}' "$TOKC" $((E0 + 7200)) > "$QH/.claude/.credentials.json"
echo 401 > "$QR/claude.code"; rm -f "$QS/quota.json"; skq quota --json > "$T/q6.json"
t "AC44 401 from the provider: login" [ "$(jq -r '.machines[0].sources[] | select(.name == "claude") | .state' "$T/q6.json")" = login ]
rm -f "$QR/claude.code"; touch "$KCC.deny"; : > "$FAKE_TG/kc.log"; rm -f "$QS/quota.json"
SSH_CONNECTION="1 2 3 4" skq quota --json > "$T/q7.json"
t "U67 over ssh the item is never read, even with quota.keychain on" eval '! grep -q "find s w" "$FAKE_TG/kc.log"'
rm -f "$QH/.claude/.credentials.json" "$QS/quota.json"; skq quota --json > "$T/q8.json"
t "A28 Keychain read refused by the user: claude stays permit" [ "$(jq -r '.machines[0].sources[] | select(.name == "claude") | .state' "$T/q8.json")" = permit ]
rm -f "$KCC.deny"; printf '{"claudeAiOauth":{"accessToken":"%s","expiresAt":%s000}}' "$TOKC" $((E0 + 7200)) > "$QH/.claude/.credentials.json"
# AC45: one source 500 or timeout = error, the other ok, exit 0; error keeps the last good values with okAt.
rm -f "$QS/quota.json"; skq quota --json >/dev/null
echo 500 > "$QR/codex.code"; clk 6; skq quota --json > "$T/q9.json"; rc=$?
t "AC45 codex 500: error 'http 500', claude still ok, exit 0" [ $rc = 0 -a "$(jq -c '[.machines[0].sources[] | [.name, .state, .error]]' "$T/q9.json")" = '[["codex","error","http 500"],["claude","ok",null]]' ]
t "BSD 9.2 error keeps the last windows and okAt of the last success" [ "$(jq -c '.machines[0].sources[0] | [(.windows | length), .okAt, .checkedAt != .okAt]' "$T/q9.json")" = "[2,\"$(iso8 $E0)\",true]" ]
echo timeout > "$QR/codex.code"; clk 12; skq quota --json > "$T/q10.json"
t "AC45 timeout: error 'timeout'" [ "$(jq -r '.machines[0].sources[0].error' "$T/q10.json")" = timeout ]
echo 200 > "$QR/codex.code"; echo '{"rate_limit":{"primary_window":{"used_percent":"x"}}}' > "$T/badshape"; cp "$QR/codex.json" "$T/codex.good"; cp "$T/badshape" "$QR/codex.json"
clk 18; skq quota --json > "$T/q11.json"; cp "$T/codex.good" "$QR/codex.json"
t "TRD 15.5 changed shape: error 'shape', last values kept" [ "$(jq -c '.machines[0].sources[0] | [.state, .error, (.windows | length)]' "$T/q11.json")" = '["error","shape",2]' ]
echo 429 > "$QR/codex.code"; clk 24; skq quota --json > "$T/q12.json"; n=$(grep -c wham "$QR/requests")
clk 30; skq quota --json >/dev/null
t "U51 429: retryAt six intervals on, no request before it" eval '[ "$(jq -r ".machines[0].sources[0].retryAt" "$T/q12.json")" = "$(iso8 $((E0 + 24 * 60 + 1800)))" ] && [ "$(grep -c wham "$QR/requests")" = "$n" ]'
rm -f "$QR/codex.code"; clk 0
jq '.quota.exclude = ["codex"]' "$CQ" > "$CQ.t" && mv "$CQ.t" "$CQ"; rm -f "$QS/quota.json"; skq quota --json > "$T/q13.json"
t "U70 quota.exclude: that source is not read and not listed" [ "$(jq -c '[.machines[0].sources[].name]' "$T/q13.json")" = '["claude"]' ]
jq 'del(.quota.exclude)' "$CQ" > "$CQ.t" && mv "$CQ.t" "$CQ"
for x in '.quota.minutes = 4' '.quota.minutes = 1441' '.quota.lowPct = 100' '.quota.lowPct = -1' '.quota.auto = "yes"' '.quota.keychain = 1' '.quota.exclude = ["9router"]'; do
  jq "$x" "$CQ" | skq config set >/dev/null 2>&1; [ $? = 2 ] || echo "accepted: $x"; done > "$T/badq"
t "BSD 9.1 bad quota.* config rejected, exit 2" [ ! -s "$T/badq" ]
t "AC47 every provider request was a GET to a quota path, except the Cloud Code POST (U138)" eval '[ -z "$(grep -vE "^GET (/wham/usage|/api/oauth/usage|/api/v1/key) |^POST /v1internal:retrieveUserQuota " "$QR/requests")" ]'
t "AC47 Keychain: only reads of the Claude item, never a write" eval '! grep -q "write Claude\|other" "$FAKE_TG/kc.log"'
t "AC46 made-up login tokens not in curl argv or under state/" [ -z "$(grep -rlF -e "$TOKX" -e "$TOKC" -e "$TOKK" -e "$TOKA" "$FAKE_TG/argv" "$QS" 2>/dev/null)" ]

# T43 openrouter (R67): key from stdin only, checked with the provider, kept in Sidekick's Keychain.
KOR=sk-or-v1-madeup0123456789abcdef
echo 'not a key!' | skq quota set openrouter 2>/dev/null; rc=$?
t "quota set openrouter: malformed key exits 2, nothing saved" [ $rc = 2 -a ! -e "$FAKE_TG/kc/io.github.sidekick.openrouter-api-key" ]
echo 401 > "$QR/openrouter.code"; echo "$KOR" | skq quota set openrouter 2>/dev/null; rc=$?
t "quota set openrouter: key rejected by the provider exits 2, nothing saved" [ $rc = 2 -a ! -e "$FAKE_TG/kc/io.github.sidekick.openrouter-api-key" ]
rm -f "$QR/openrouter.code"; echo '{"data":{"label":"made-up","usage":1.5,"limit":10,"limit_remaining":8.5,"is_free_tier":false}}' > "$QR/openrouter.json"
echo "$KOR" | skq quota set openrouter >/dev/null; rc=$?
t "quota set openrouter saves the key in Sidekick's Keychain" [ $rc = 0 -a "$(cat "$FAKE_TG/kc/io.github.sidekick.openrouter-api-key")" = "$KOR" ]
skq quota set 2>/dev/null; t "quota set without a source exits 2" [ $? = 2 ]
rm -f "$QS/quota.json"; skq quota --json > "$T/q14.json"
t "AC45 three sources: codex, claude, openrouter with only credits.balance" [ "$(jq -c '[.machines[0].sources[] | [.name, .state]], (.machines[0].sources[2] | [.credits, .windows, .plan])' "$T/q14.json" | tr -d '\n')" = '[["codex","ok"],["claude","ok"],["openrouter","ok"]][{"balance":8.5},[],null]' ]
t "openrouter: GET /api/v1/key with a bearer header" grep -qx "GET /api/v1/key Authorization" "$QR/requests"

# T44 collection (AC49, AC50): the worker writes ~/.sidekick/quota.json itself; the host fetches it over ssh.
WQ="$FAKE_ROOT/w1"; mkdir -p "$WQ/.codex" "$T/tgw"; cp "$QH/.codex/auth.json" "$WQ/.codex/"
printf '{"version":1,"role":"worker","dataRoot":"%s"}' "$D" > "$T/cw1.json"
# the worker has its own (empty) Keychain: the host's Claude item and OpenRouter key are not on it
HOME="$WQ" SIDEKICK_HOME="$WQ/sk" SIDEKICK_CONFIG="$T/cw1.json" FAKE_TG="$T/tgw" "$SK" quota --json > "$T/wq.json"; rc=$?
t "R64 quota on a worker: one machine named local, codex ok" [ $rc = 0 -a "$(jq -c '[.machines[] | [.name, .state, [.sources[].name]]]' "$T/wq.json")" = '[["local","ok",["codex"]]]' ]
t "BSD 9.2 worker file: {ts, sources}, mode 600" eval '[ "$(jq -c "keys" "$WQ/.sidekick/quota.json")" = "[\"sources\",\"ts\"]" ] && [ "$(stat -f %Lp "$WQ/.sidekick/quota.json")" = 600 ]'
rm -f "$QS/quota.json"; skq quota --json > "$T/q15.json"
t "AC49 host machines[] has w1 from its own file, w2 none" [ "$(jq -c '[.machines[] | [.name, .state, [.sources[].name]]]' "$T/q15.json")" = '[["host","ok",["codex","claude","openrouter"]],["w1","ok",["codex"]],["w2","none",[]]]' ]
touch "$FAKE_ROOT/w1.down"; clk 6; skq quota --json > "$T/q16.json"; rm -f "$FAKE_ROOT/w1.down"; clk 0
t "AC49 w1 off: last entry kept, state off" [ "$(jq -c '.machines[1] | [.name, .state, [.sources[].name]]' "$T/q16.json")" = '["w1","off",["codex"]]' ]
"$SK" check w1 >/dev/null
bj="$QS/board.json"; WP=$((20000 + RANDOM % 20000)); jq --argjson p $WP '.web.port = $p' "$CQ" > "$T/cqw.json"
rm -f "$bj"; HOME="$QH" SIDEKICK_CONFIG="$T/cqw.json" "$SK" watch --once >/dev/null 2>&1
t "AC50 watch puts state/quota.json into board.json.quota" [ "$(jq -c '.quota.machines | map(.name)' "$bj")" = '["host","w1","w2"]' ]
t "AC50 web.login off: the public copy has no quota" eval 'jq -e "has(\"quota\") | not" "$QS/web/board.json" >/dev/null && jq -e ".cards | arrays" "$QS/web/board.json" >/dev/null'
jq '.quota.auto = false' "$CQ" > "$T/cqa.json"; rm -f "$bj"; HOME="$QH" SIDEKICK_CONFIG="$T/cqa.json" "$SK" watch --once >/dev/null 2>&1
t "BSD 9.3 quota.auto off: board.json.quota null" jq -e '.quota == null' "$bj"
rm -f "$QS/watch/quota-at"; mv "$QS/quota.json" "$T/q.keep"; HOME="$QH" SIDEKICK_CONFIG="$CQ" "$SK" watch --once >/dev/null 2>&1
for _ in $(seq 50); do [ -f "$QS/quota.json" ] && break; sleep 0.1; done
t "U54 watch starts quota in the background once per quota.minutes" eval '[ -f "$QS/quota.json" ] && [ -s "$QS/watch/quota-at" ]'
sleep 0.5; date -v+10y +%s > "$QS/watch/quota-at"
t "AC46 made-up tokens nowhere: argv, state, worker files, board, logs" [ -z "$(grep -rlF -e "$TOKX" -e "$TOKC" -e "$TOKK" -e "$KOR" "$FAKE_TG/argv" "$T/tgw/argv" "$QS" "$WQ/.sidekick" "$T/watch.log" "$T"/q*.json 2>/dev/null)" ]
s1=$(shasum -a 256 "$QH/.codex/auth.json" "$QH/.claude/.credentials.json"); skq quota --keychain >/dev/null
t "AC47 auth.json and .credentials.json unchanged (sha256)" [ "$(shasum -a 256 "$QH/.codex/auth.json" "$QH/.claude/.credentials.json")" = "$s1" ]

# T55 quota almost used up (AC60, U74): fixtures written straight into state/quota.json, watch --once each cycle.
qdoc() { printf '{"ts":"%s","minutes":5,"lowPct":10,"machines":[%s]}' "$(iso8 $E0)" "$1" > "$QS/quota.json"; }
qm() { printf '{"name":"%s","state":"%s","ts":null,"sources":[{"name":"codex","state":"%s","windows":[{"name":"5h","usedPct":%s,"resetAt":%s}]}]}' "$@"; }
wq() { HOME="$QH" SIDEKICK_CONFIG="$CQ" "$SK" watch --once >> "$T/watch.log" 2>&1; }
R1="\"$(iso8 $((E0 + 2400)))\""
wq; n=$(sent)
qdoc "$(qm host ok ok 90 "$R1")"; wq
t "AC60 sisa 10%: no message" [ "$(sent)" = "$n" ]
echo "$(sed "s/\"usedPct\":90/\"usedPct\":91/" "$QS/quota.json")" > "$QS/quota.json"; wq
t "AC60 sisa 9%: one message with machine, source, window, left and reset" eval '[ "$(sent)" = $((n + 1)) ] && lastsent | grep -qx "Quota almost used up · Codex on host" && lastsent | grep -qx "5-hour window: 9% left" && lastsent | grep -qx "Resets 12:40, in 40 min"'
t "AC60 state/watch/quota-low holds machine, source, window and resetAt" grep -qxF "host	codex	5h	${R1//\"/}" "$QS/watch/quota-low"
wq; wq
t "AC60 next cycles with the same value: no message" [ "$(sent)" = $((n + 1)) ]
qdoc "$(qm host ok ok 85 "$R1")"; wq; qdoc "$(qm host ok ok 92 "$R1")"; wq
t "U74 up and down around the limit before resetAt: no new message" [ "$(sent)" = $((n + 1)) ]
clk 45; R2="\"$(iso8 $((E0 + 45 * 60 + 18000)))\""; qdoc "$(qm host ok ok 95 "$R2")"; wq
t "AC60 after resetAt passed and below again: one more message" [ "$(sent)" = $((n + 2)) ]
clk 0; n=$(sent); : > "$QS/watch/quota-low"
qdoc "$(qm host ok error 95 "$R1"),$(qm w1 off ok 95 "$R1")"; wq
t "AC60 source error or machine off: no message" [ "$(sent)" = "$n" ]
jq '.quota.lowPct = 0' "$CQ" > "$T/cq0.json"; qdoc "$(qm host ok ok 99 "$R1")"; HOME="$QH" SIDEKICK_CONFIG="$T/cq0.json" "$SK" watch --once >/dev/null 2>&1
t "AC60 quota.lowPct 0: no message" [ "$(sent)" = "$n" ]
jq '.telegram.lang = "id"' "$CQ" > "$T/cqi.json"
qdoc "$(qm host ok ok 91 "$R1"),$(qm w1 ok ok 91 "$R1")"; HOME="$QH" SIDEKICK_CONFIG="$T/cqi.json" "$SK" watch --once >/dev/null 2>&1
t "U74 two machines, same source, window and resetAt: one message naming both" eval '[ "$(sent)" = $((n + 1)) ] && lastsent | grep -qx "Kuota hampir habis · Codex di host dan w1" && lastsent | grep -qx "Jendela 5 jam: sisa 9%" && lastsent | grep -qx "Reset 12:40, 40 mnt lagi"'
: > "$QS/watch/quota-low"; qdoc "$(qm host ok ok 91 "$R1"),$(qm w1 ok ok 92 "$R1")"; HOME="$QH" SIDEKICK_CONFIG="$T/cqi.json" "$SK" watch --once >/dev/null 2>&1
t "brief D-31: different left on two machines = one message, one figure per machine" eval '[ "$(sent)" = $((n + 2)) ] && lastsent | grep -qx "Jendela 5 jam: sisa 9% di host, 8% di w1"'
: > "$QS/watch/quota-low"; qdoc "$(qm host ok ok 95 null)"; wq; wq
t "U74 no resetAt: one message, then none while it stays low" [ "$(sent)" = $((n + 3)) ]
qdoc "$(qm host ok ok 50 null)"; wq; qdoc "$(qm host ok ok 95 null)"; wq
t "U74 no resetAt: read above the limit, then below again = one more" [ "$(sent)" = $((n + 4)) ]
t "AC60 quota messages carry no token, email or account id" [ -z "$(grep -lF -e "$TOKX" -e "$TOKC" -e example.com -e acct-made-up "$FAKE_TG"/sent-* 2>/dev/null)" ]
unset SIDEKICK_CLOCK

# v1.3 T49 health (AC51, AC53, U56, U64, U76) and T50 stats (AC54): worker commands are exported functions (like
# sysctl above) and worker files live under $FAKE_ROOT/<name> (fake ssh). No real worker, no launchctl, no sudo.
export SIDEKICK_CLOCK="$(date +%Y-%m-%d) 12:00"
pmset() {
  case "$*" in
    "-g therm") cat "$HOME/.therm" 2>/dev/null || printf 'Note: No thermal warning level has been recorded\nNote: No performance warning level has been recorded\nNote: No CPU power status has been recorded\n' ;;
    "-g batt") cat "$HOME/.batt" 2>/dev/null || printf "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t80%%; AC attached; not charging\n" ;;
    "-g") printf 'SleepDisabled\t%s\n' "$(cat "$HOME/.sleep" 2>/dev/null || echo 0)" ;;
    "-a disablesleep 0" | "-a disablesleep 1") [ "${FAKE_SUDO:-}" = 1 ] && { echo "${3}" > "$HOME/.sleep"; return 0; }
      echo "pmset $*" >> "$FAKE_TG/pmset-write"; return 1 ;;   # not root: real pmset refuses too
    sleepnow) echo sleepnow >> "$HOME/.sleepnow"; echo "Sleeping now..." ;;
    *) echo "pmset $*" >> "$FAKE_TG/pmset-write"; return 1 ;;
  esac
}
ioreg() { [ -f "$HOME/.lid" ] && printf '      "AppleClamshellState" = Yes\n'; return 0; }
fdesetup() { [ -f "$HOME/.nofv" ] && echo "FileVault is Off." || echo "FileVault is On."; }
sw_vers() { [ "${1:-}" = -productVersion ] && echo 27.2.1; }
defaults() {
  [ "${1:-}" = read ] || return 1
  shift
  case "$1" in
    /Library/Preferences/com.apple.SoftwareUpdate) [ "${2:-}" = AutomaticallyInstallMacOSUpdates ] && { cat "$HOME/.autoupdate" 2>/dev/null || echo 0; } ;;
    /Applications/Sidekick.app/Contents/Info.plist) cat "$HOME/.appver" 2>/dev/null || echo 1.2.0 ;;
    *) return 1 ;;
  esac
}
softwareupdate() { echo "$*" >> "$HOME/.su"; printf 'Software Update Tool\n\nFinding available software\nNo new software available.\n'; }
export -f pmset ioreg fdesetup sw_vers defaults softwareupdate
jq '.clean.thresholdGB = 1' "$C2" > "$T/ch2.json"   # 1 GB: the test machine's free disk is never a warning here
skh() { HOME="$H" SIDEKICK_CONFIG="$T/ch2.json" "$SK" "$@"; }
HS="$SIDEKICK_HOME/state/health"; HB=$(($(date +%s) - 100))
for w in w1 w2; do
  mkdir -p "$FAKE_ROOT/$w"; rm -f "$FAKE_ROOT/$w".{therm,batt,sleep,autoupdate,appver,nofv,healthfail,locked,down}
  echo "$HB" > "$FAKE_ROOT/$w/.boot"; : > "$FAKE_ROOT/$w/.su"
done
"$SK" switch w1 on > /dev/null; "$SK" switch w2 on > /dev/null
: > "$FAKE_TG/sudo.log"; rm -f "$FAKE_TG/pmset-write"
skh health --json > "$T/h1.json"; rc=$?
t "AC51 health --json: one document per worker, pmset thermal, sudo never called" eval '[ $rc = 0 ] && [ "$(jq -c "[.workers[] | [.name, .state, .thermal.source, .thermal.level]]" "$T/h1.json")" = "[[\"w1\",\"ok\",\"pmset\",\"Nominal\"],[\"w2\",\"ok\",\"pmset\",\"Nominal\"]]" ] && [ ! -s "$FAKE_TG/sudo.log" ]'
t "BSD 9.4 reading: battery 80 on AC, bootAt, macOS, app, no warn" eval '[ "$(jq -c ".workers[0] | [.battery, .bootAt, .macos, .app, .autoUpdate, .fileVault, .warn]" "$T/h1.json")" = "[{\"pct\":80,\"ac\":true},\"$(iso8 $HB)\",\"27.2.1\",\"1.2.0\",false,true,[]]" ]'
t "BSD 9.4 state/health/<worker>.json and state/health/at" eval '[ "$(jq -r .state "$HS/w1.json")" = ok ] && [ -s "$HS/at" ]'
t "health text: one line per worker" [ "$(skh health | wc -l | tr -d ' ')" = 2 ]
skh health nope > /dev/null 2>&1; t "health: unknown worker exits 2" [ $? = 2 ]
printf 'Thermal warning level: 1\n' > "$FAKE_ROOT/w2/.therm"
skh health --json > "$T/h2.json"
t "U76 pmset warning: thermal in warn[] on that worker only" [ "$(jq -c '[.workers[] | [.name, (.warn | index("thermal") != null)]]' "$T/h2.json")" = '[["w1",false],["w2",true]]' ]
n=$(sent); skh watch --once > /dev/null 2>&1; skh watch --once > /dev/null 2>&1
t "AC51 thermal warn: one Telegram message, the next cycle none" eval '[ "$(sent)" = $((n + 1)) ] && lastsent | grep -qx "Health · w2: heat" && lastsent | grep -qx "Source: macOS slowdown sign"'
rm -f "$FAKE_ROOT/w2/.therm"
printf '#!/bin/bash\nprintf "Current pressure level: Heavy\\nCPU Power: 5000 mW\\n"\n' > "$T/suhu"; chmod +x "$T/suhu"; : > "$FAKE_TG/sudo.log"
SIDEKICK_SUHU="$T/suhu" skh health --json w1 > "$T/h3.json"; rc=$?
t "AC53 script: source script, Heavy, 5.0 W, one sudo argv only" eval '[ $rc = 0 ] && jq -e ".workers[0].thermal == {source: \"script\", level: \"Heavy\", cpuW: 5}" "$T/h3.json" > /dev/null && [ "$(cat "$FAKE_TG/sudo.log")" = "-n $T/suhu" ]'
t "U56 Heavy: thermal in warn[]" [ "$(jq -r '.workers[0].warn | index("thermal") != null' "$T/h3.json")" = true ]
skh health --json w1 > /dev/null; skh watch --once > /dev/null 2>&1   # back to pmset: the key drops, nothing sent
: > "$FAKE_ROOT/w1/.su"
skh health updates w1 > /dev/null; rc=$?
t "AC51 health updates sends only 'softwareupdate -l', installs nothing" eval '[ $rc = 0 ] && [ "$(cat "$FAKE_ROOT/w1/.su")" = "-l" ]'
sleep 300 & PHPID=$!
c=$(skh claim w1 --label busy --pid $PHPID)
skh health updates w1 > /dev/null 2>&1; rc=$?; skh release "$c"
t "health updates: busy worker exits 4, nothing sent" [ $rc = 4 ]
"$SK" switch w2 off > /dev/null; skh health updates w2 > /dev/null 2>&1; rc=$?; "$SK" switch w2 on > /dev/null
t "health updates: off worker exits 4, nothing sent" eval '[ $rc = 4 ] && [ ! -s "$FAKE_ROOT/w2/.su" ]'
echo 1 > "$FAKE_ROOT/w1/.autoupdate"
skh health --json w1 > "$T/h4.json"
t "AC51 update otomatis on: autoUpdate true, warn, no setting written" eval '[ "$(jq -r ".workers[0].autoUpdate" "$T/h4.json")" = true ] && [ "$(jq -r ".workers[0].warn | index(\"autoUpdate\") != null" "$T/h4.json")" = true ] && [ ! -e "$FAKE_TG/pmset-write" ] && ! grep -q write "$FAKE_TG/sudo.log"'
n=$(sent); skh watch --once > /dev/null 2>&1
t "brief A3 automatic-updates message: title, cause, where to turn it off" eval '[ "$(sent)" = $((n + 1)) ] && lastsent | grep -qx "Health · w1: automatic updates" && lastsent | grep -qx "Turn it off in System Settings on w1"'
printf "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t14%%; discharging\n" > "$FAKE_ROOT/w1/.batt"
skh health --json w1 > "$T/h5.json"
t "U56 battery under 20 and not plugged in = warn" [ "$(jq -c '.workers[0] | [.battery, (.warn | index("battery") != null)]' "$T/h5.json")" = '[{"pct":14,"ac":false},true]' ]
n=$(sent); skh watch --once > /dev/null 2>&1
t "brief A3 battery message" eval '[ "$(sent)" = $((n + 1)) ] && lastsent | grep -qx "Health · w1: battery" && lastsent | grep -qx "Battery 14%, not plugged in"'
rm -f "$FAKE_ROOT/w1/.batt"
echo 1 > "$FAKE_ROOT/w1/.sleep"
skh health --json w1 > "$T/h6.json"
t "T-25 SleepDisabled 1: warning only, no pmset write" eval '[ "$(jq -r ".workers[0].warn | index(\"sleepDisabled\") != null" "$T/h6.json")" = true ] && [ ! -e "$FAKE_TG/pmset-write" ]'
n=$(sent); skh watch --once > /dev/null 2>&1
t "T-25 message names the setting and how to turn it off on the worker" eval '[ "$(sent)" = $((n + 1)) ] && lastsent | grep -qx "Health · w1: sleep" && lastsent | grep -q "sudo pmset -a disablesleep 0"'
rm -f "$FAKE_ROOT/w1/.sleep"; echo 1 > "$FAKE_ROOT/w1/.autoupdate"; rm -f "$FAKE_ROOT/w1/.autoupdate"
jq '.clean.thresholdGB = 100000' "$T/ch2.json" > "$T/cdh.json"
HOME="$H" SIDEKICK_CONFIG="$T/cdh.json" "$SK" health --json w1 > "$T/h7.json"
t "U56 disk under clean.thresholdGB = warn" [ "$(jq -r '.workers[0].warn | index("disk") != null' "$T/h7.json")" = true ]
echo $((HB + 500)) > "$FAKE_ROOT/w1/.boot"
skh health --json w1 > "$T/h8.json"; skh health --json w1 > "$T/h9.json"
t "U56 restart since the last reading = warn once" eval '[ "$(jq -r ".workers[0].warn | index(\"rebooted\") != null" "$T/h8.json")" = true ] && [ "$(jq -c ".workers[0].warn" "$T/h9.json")" = "[]" ]'
# U64: a key refused with no earlier contact is not locked; after the worker answered, the same refusal is locked.
rm -f "$HS/w2.seen" "$SIDEKICK_HOME/state/switch/w2"; touch "$FAKE_ROOT/w2.locked"
t "U64 key refused with no earlier contact: unreachable, not locked" [ "$(skh check w2 | cut -d' ' -f2-3)" = "off unreachable" ]
rm -f "$FAKE_ROOT/w2.locked"; skh check w2 > /dev/null; touch "$FAKE_ROOT/w2.locked"
skh check w2 > /dev/null
t "U64 worker that was on and is now refused: reason locked" [ "$(skh check w2 | cut -d' ' -f3)" = locked ]
skh status --json > "$T/st9.json"
t "BSD 9.3 status: switch off, reason locked, since time" [ "$(jq -c '.workers[1] | [.switch, .reason, (.since | length > 0)]' "$T/st9.json")" = '["off","locked",true]' ]
skh health --json w2 > "$T/h10.json"
t "BSD 9.4 health: state locked, last reading kept, no warn" [ "$(jq -c '.workers[0] | [.state, .macos, .warn]' "$T/h10.json")" = '["locked","27.2.1",[]]' ]
n=$(sent); skh watch --once > /dev/null 2>&1; skh watch --once > /dev/null 2>&1
t "AC51/U64 locked: one message with the password screen time, next cycle none" eval '[ "$(sent)" = $((n + 1)) ] && lastsent | grep -qx "Waiting for its password · w2" && lastsent | grep -q "At the password screen since"'
rm -f "$FAKE_ROOT/w2.locked"; skh check w2 > /dev/null
# Audit: the health file still says locked, status says on: the locked key goes (status owns it, with its own time).
skh watch --once > /dev/null 2>&1
t "U64 unlocked worker: no locked key left from an older health reading" eval '! grep -qx w2:locked "$SIDEKICK_HOME/state/watch/problems"'
# Audit: at the FileVault screen the VPN is down too; the LAN refusal must not be hidden by the last path's error.
jq '.workers[1].vpn = "w2vpn"' "$T/ch2.json" > "$T/ch3.json"; touch "$FAKE_ROOT/w2.locked" "$FAKE_ROOT/w2vpn.down"
t "U64 locked with a VPN path that is down: still locked" [ "$(HOME="$H" SIDEKICK_CONFIG="$T/ch3.json" "$SK" check w2 | cut -d' ' -f3)" = locked ]
rm -f "$FAKE_ROOT/w2.locked" "$FAKE_ROOT/w2vpn.down"; skh check w2 > /dev/null
# Audit: keepAwake reads real caffeinate processes only (the reader's own grep once matched itself). Real caffeinate
# lines on the test Mac are hidden; ~/.ps adds made-up ones.
ps() { command ps "$@" | grep -vE '^(/usr/bin/)?caffeinate( |$)'; cat "$HOME/.ps" 2> /dev/null; }; export -f ps
echo '/usr/bin/caffeinate -i -w 1' > "$FAKE_ROOT/w1/.ps"
t "BSD 9.4 keepAwake false without caffeinate -s" [ "$(skh health --json w1 | jq -r '.workers[0].keepAwake')" = false ]
echo '/usr/bin/caffeinate -i -s -w 1' > "$FAKE_ROOT/w1/.ps"
t "BSD 9.4 keepAwake true with caffeinate -i -s" [ "$(skh health --json w1 | jq -r '.workers[0].keepAwake')" = true ]
# Audit F-1: a job runs as `caffeinate -i <cmd>`; an -s in the child's arguments is not caffeinate's own option.
echo '/usr/bin/caffeinate -i curl -sS https://example.invalid' > "$FAKE_ROOT/w1/.ps"
t "F-1 keepAwake false: caffeinate -i curl -sS (the -s belongs to the job)" [ "$(skh health --json w1 | jq -r '.workers[0].keepAwake')" = false ]
echo 'caffeinate -t 5 make -s' > "$FAKE_ROOT/w1/.ps"
t "F-1 keepAwake false: caffeinate -t 5 make -s" [ "$(skh health --json w1 | jq -r '.workers[0].keepAwake')" = false ]
echo '/usr/bin/caffeinate -w 12 -is' > "$FAKE_ROOT/w1/.ps"
t "F-1 keepAwake true: caffeinate -w 12 -is (option after an option value)" [ "$(skh health --json w1 | jq -r '.workers[0].keepAwake')" = true ]
rm -f "$FAKE_ROOT/w1/.ps"; unset -f ps
touch "$FAKE_ROOT/w1.healthfail"
skh health --json w1 > "$T/h11.json"; rc=$?
t "BSD 9.4 reader failed: state failed, exit 1, last values kept" eval '[ $rc = 1 ] && [ "$(jq -c ".workers[0] | [.state, .macos]" "$T/h11.json")" = "[\"failed\",\"27.2.1\"]" ]'
rm -f "$FAKE_ROOT/w1.healthfail"
"$SK" switch w1 off > /dev/null; skh health --json w1 > "$T/h12.json"; "$SK" switch w1 on > /dev/null
t "BSD 9.4 manual off: state off, last reading kept" jq -e '.workers[0] | .state == "off" and .load == 1' "$T/h12.json" > /dev/null
rm -f "$HS/at"; skh watch --once > /dev/null 2>&1
for _ in $(seq 50); do [ -f "$HS/at" ] && break; sleep 0.2; done
t "U61 watch reads health in the background once per 5 min" [ -s "$HS/at" ]
date -v+10y +%s > "$HS/at"

# v1.3 T59 worker sleep (AC61-AC63, U77, U79): the worker is $FAKE_ROOT/w1; pmset is the exported fake above and the
# fake sudo only runs the two R91 argv while the fake rule file exists. No real sudo, pmset or /etc/sudoers.d.
WH="$FAKE_ROOT/w1" AWR="$T/awake-rule"; mkdir -p "$T/awk"; rm -f "$WH/.sleep" "$WH/.batt" "$AWR"
printf '{"version":1,"role":"worker","dataRoot":"%s"}' "$D" > "$T/awk/config.json"
aw() { HOME="$WH" SIDEKICK_HOME="$T/awk" SIDEKICK_AWAKE_RULE="$AWR" "$SK" awake "$@"; }
swj() { mkdir -p "$WH/.sidekick"; printf '{"switch":"%s"}' "$1" > "$WH/.sidekick/switch.json"; }
areason() { jq -r .reason "$WH/.sidekick/awake.json"; }
nsudo() { grep -c disablesleep "$FAKE_TG/sudo.log"; }
: > "$FAKE_TG/sudo.log"
skh awake > /dev/null 2>&1; t "BSD 9.7 awake on a host exits 2" [ $? = 2 ]
l=$(aw rule); u=$(id -u); printf '%s\n' "$l" > "$T/rule.txt"
t "AC63 awake rule: one line, the account id and the two R91 commands, no wildcard" eval '[ "$(printf "%s\n" "$l" | wc -l | tr -d " ")" = 1 ] && [ "$l" = "#$u ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep 0, /usr/bin/pmset -a disablesleep 1" ] && [[ $l != *"*"* ]]'
t "AC63 awake rule passes visudo -cf (read only)" /usr/sbin/visudo -cf "$T/rule.txt"
# K25 on by default since v1.3.1 (T-35 passed on a real worker, owner 03-12): no key = holds with the rule, never sudo without it
swj on; aw > /dev/null
t "K25 worker.disableSleep unset, no rule: no-rule, zero sudo calls" eval '[ "$(areason)" = no-rule ] && [ "$(nsudo)" = 0 ]'
touch "$AWR"; aw > /dev/null
t "K25 worker.disableSleep unset + rule + switch on: disablesleep 1" eval '[ "$(areason)" = on ] && [ "$(cat "$WH/.sleep")" = 1 ]'
aw off > /dev/null; rm -f "$AWR"; : > "$FAKE_TG/sudo.log"
jq '.worker.disableSleep = true' "$T/awk/config.json" > "$T/awk/c2" && mv "$T/awk/c2" "$T/awk/config.json"
swj on; out=$(aw); rc=$?
t "AC61 no rule: nothing changed, exit 0, says the rule is not installed" eval '[ $rc = 0 ] && [ "$(areason)" = no-rule ] && grep -q "not installed" <<< "$out" && [ "$(nsudo)" = 0 ]'
touch "$AWR"; aw > /dev/null; rc=$?
t "AC61 rule + switch on: sudo -n pmset -a disablesleep 1 exactly once" eval '[ $rc = 0 ] && [ "$(cat "$WH/.sleep")" = 1 ] && [ "$(areason)" = on ] && [ "$(nsudo)" = 1 ]'
aw > /dev/null; t "AC61 same state again: no sudo call" [ "$(nsudo)" = 1 ]
t "BSD 9.6 awake.json: ts, want, sleepDisabled, rule, reason" [ "$(jq -c '[.want, .sleepDisabled, .rule, .reason, (.ts | length > 0)]' "$WH/.sidekick/awake.json")" = '[1,true,true,"on",true]' ]
t "BSD 9.3 worker status --json carries awake" [ "$(HOME="$WH" SIDEKICK_HOME="$T/awk" "$SK" status --json | jq -r .awake.reason)" = on ]
swj off; aw > /dev/null; t "AC61 switch off: disablesleep 0" eval '[ "$(cat "$WH/.sleep")" = 0 ] && [ "$(areason)" = off ]'
swj on; aw > /dev/null; touch -t "$(date -v-11M +%Y%m%d%H%M)" "$WH/.sidekick/switch.json"; aw > /dev/null
t "AC61 switch state older than 10 min: disablesleep 0, reason stale" eval '[ "$(cat "$WH/.sleep")" = 0 ] && [ "$(areason)" = stale ]'
rm -f "$WH/.sidekick/switch.json"; echo 1 > "$WH/.sleep"; aw > /dev/null
t "AC61 no switch file: disablesleep 0" [ "$(cat "$WH/.sleep")" = 0 ]
swj on; aw > /dev/null; aw off > /dev/null; rc=$?
t "AC61 awake off: disablesleep 0, reason quit" eval '[ $rc = 0 ] && [ "$(cat "$WH/.sleep")" = 0 ] && [ "$(areason)" = quit ]'
echo 1 > "$WH/.sleep"; swj off; aw > /dev/null
t "AC62 first awake with disablesleep 1 and the switch off: back to 0" [ "$(cat "$WH/.sleep")" = 0 ]
swj on; aw > /dev/null; printf "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t19%%; discharging\n" > "$WH/.batt"; n0=$(nsudo)
aw > /dev/null; t "AC62 battery 19% on battery: first awake only records reason battery" eval '[ "$(areason)" = battery ] && [ "$(cat "$WH/.sleep")" = 1 ] && [ "$(nsudo)" = $n0 ]'
aw > /dev/null; t "AC62 next awake: disablesleep 0" eval '[ "$(cat "$WH/.sleep")" = 0 ] && [ "$(areason)" = battery ]'
rm -f "$WH/.batt"; aw > /dev/null; t "AC62 charger plugged in: disablesleep 1 again" eval '[ "$(cat "$WH/.sleep")" = 1 ] && [ "$(areason)" = on ]'
touch "$WH/.sudo-deny"; swj off; aw > /dev/null; rc=$?; rm -f "$WH/.sudo-deny"
t "BSD 9.7 sudo refused: exit 1, reason failed" eval '[ $rc = 1 ] && [ "$(areason)" = failed ]'
jq '.worker.disableSleep = false' "$T/awk/config.json" > "$T/awk/c2" && mv "$T/awk/c2" "$T/awk/config.json"; n0=$(nsudo)
swj on; aw > /dev/null; swj off; aw > /dev/null; aw off > /dev/null
t "AC61 setting off: zero sudo calls in any state, value left alone" eval '[ "$(nsudo)" = $n0 ] && [ "$(cat "$WH/.sleep")" = 1 ] && [ "$(areason)" = disabled ]'
t "AC61 every sudo argv was one of the two R91 argv" eval '! grep -v -x -e "-n /usr/bin/pmset -a disablesleep 0" -e "-n /usr/bin/pmset -a disablesleep 1" "$FAKE_TG/sudo.log"'
jq '.worker.disableSleep = "x"' "$T/awk/config.json" | HOME="$WH" SIDEKICK_HOME="$T/awk" "$SK" config set > /dev/null 2>&1
t "BSD 9.1 worker.disableSleep must be true or false" [ $? = 2 ]
jq '.worker.disableSleep = true' "$T/awk/config.json" > "$T/awk/c2" && mv "$T/awk/c2" "$T/awk/config.json"
# host side: status writes switch.json on and reads awake.json back; switch off writes off once
rm -f "$WH/.sidekick/switch.json"; skh status --json > "$T/st10.json"
t "U77 host status writes switch.json on in the worker" grep -q '"switch":"on"' "$WH/.sidekick/switch.json"
t "BSD 9.3 status workers[].awake = the worker's awake.json, null without one" [ "$(jq -c '[.workers[] | .awake.reason // null]' "$T/st10.json")" = '["disabled",null]' ]
"$SK" switch w1 off > /dev/null
for _ in $(seq 50); do grep -q '"switch":"off"' "$WH/.sidekick/switch.json" && break; sleep 0.1; done
t "U77 switch off writes switch.json off on the worker" grep -q '"switch":"off"' "$WH/.sidekick/switch.json"
"$SK" switch w1 on > /dev/null
# U79: held by Sidekick = not in warn[] (1.3.2) and no Telegram; battery release = one message under the battery key
echo 1 > "$WH/.sleep"; swj on; aw > /dev/null
skh health --json w1 > "$T/h13.json"
t "U79 health: sleepDisabled and sleepAuto true, not in warn[] (1.3.2)" [ "$(jq -c '.workers[0] | [.sleepDisabled, .sleepAuto, (.warn | index("sleepDisabled") != null)]' "$T/h13.json")" = '[true,true,false]' ]
t "1.3.2 health text: no warn sleepDisabled when Sidekick holds it" eval '! skh health w1 | grep -q sleepDisabled'
n=$(sent); skh watch --once > /dev/null 2>&1
t "U79 sleepDisabled held by Sidekick: no message" [ "$(sent)" = "$n" ]
printf "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t15%%; discharging\n" > "$WH/.batt"; aw > /dev/null
n=$(sent); skh watch --once > /dev/null 2>&1; aw > /dev/null; skh health --json w1 > /dev/null; skh watch --once > /dev/null 2>&1
t "R90 battery release: one message, health battery the next cycle adds none" eval '[ "$(sent)" = $((n + 1)) ] && grep -rlq "sleep is back on" "$FAKE_TG"/sent-*'
rm -f "$WH/.batt" "$WH/.sleep" "$AWR" "$WH/.sidekick/awake.json" "$WH/.sidekick/switch.json"; skh health --json w1 > /dev/null; skh watch --once > /dev/null 2>&1

# v1.3.5 T74 (AC81-AC83, AC92; TRD U94, U96, U107): sleep by power. ~/.batt = pmset -g batt; running.json = host's job list.
b80() { printf "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t80%%; discharging\n" > "$WH/.batt"; }
rj() { mkdir -p "$WH/.sidekick"; printf '{"ts":"x","jobs":[%s]}' "$1" > "$WH/.sidekick/running.json"; }
aj() { jq -c "$1" "$WH/.sidekick/awake.json"; }
touch "$AWR"; swj on; rm -f "$WH/.sidekick/running.json"; aw > /dev/null
t "AC81 plugged in: want 1, reason on, ac true, jobs 0" [ "$(aj '[.want, .reason, .ac, .jobs]')" = '[1,"on",true,0]' ]
b80; : > "$FAKE_TG/sudo.log"; aw > /dev/null
t "AC81 80% on battery, no job: want 0, on-battery, disablesleep 0 called" eval '[ "$(aj "[.want, .reason, .ac, .jobs]")" = "[0,\"on-battery\",false,0]" ] && [ "$(cat "$WH/.sleep")" = 0 ] && grep -qx -- "-n /usr/bin/pmset -a disablesleep 0" "$FAKE_TG/sudo.log"'
rj '{"id":"a"}'; aw > /dev/null
t "AC81 80% on battery, one job in a fresh running.json: want 1, reason job" eval '[ "$(aj "[.want, .reason, .jobs]")" = "[1,\"job\",1]" ] && [ "$(cat "$WH/.sleep")" = 1 ]'
rj ''; aw > /dev/null; t "AC81 job list empty again: 0, on-battery" eval '[ "$(areason)" = on-battery ] && [ "$(cat "$WH/.sleep")" = 0 ]'
# v1.3.6 T-43: lid closed on battery when the job ends -> one pmset sleepnow, reason still on-battery; not again
nsl() { cat "$WH/.sleepnow" 2>/dev/null | wc -l | tr -d ' '; }
t "T-43 lid open at job end: no sleepnow" [ "$(nsl)" = 0 ]
rj '{"id":"a"}'; aw > /dev/null; touch "$WH/.lid"; rj ''; aw > /dev/null
t "T-43 lid closed, job -> on-battery: one sleepnow, reason on-battery" eval '[ "$(nsl)" = 1 ] && [ "$(areason)" = on-battery ]'
aw > /dev/null; t "T-43 next on-battery cycle: no second sleepnow" [ "$(nsl)" = 1 ]
printf "Now drawing from 'AC Power'\n" > "$WH/.batt"; rj '{"id":"a"}'; aw > /dev/null; rj ''; aw > /dev/null
t "T-43 on AC with the lid closed: no sleepnow" [ "$(nsl)" = 1 ]
aw > /dev/null; touch "$WH/.lid"; rj ''; b80; aw > /dev/null
t "Q67 charger pulled with the lid closed, no job: one more sleepnow" eval '[ "$(nsl)" = 2 ] && [ "$(areason)" = on-battery ]'
rj '{"id":"a"}'; aw > /dev/null; swj off; aw > /dev/null
t "Q67 switch off on battery, lid closed, job: one more sleepnow" eval '[ "$(nsl)" = 3 ] && [ "$(cat "$WH/.sleep")" = 0 ]'
rm -f "$WH/.lid"; rj '{"id":"a"}'; swj on; aw > /dev/null; swj off; aw > /dev/null
t "Q67 same release with the lid open: no sleepnow" [ "$(nsl)" = 3 ]
swj on; rj ''
b80; rm -f "$WH/.lid" "$WH/.sleepnow"
rj '{"id":"a"}'; touch -t "$(date -v-11M +%Y%m%d%H%M)" "$WH/.sidekick/running.json"; aw > /dev/null
t "AC81 running.json older than 10 min: no job, 0" eval '[ "$(aj "[.reason, .jobs]")" = "[\"on-battery\",0]" ] && [ "$(cat "$WH/.sleep")" = 0 ]'
printf "Now drawing from 'AC Power'\n" > "$WH/.batt"; aw > /dev/null; t "AC81 Mac without a battery: on" [ "$(areason)" = on ]
rm -f "$AWR"; b80; rj '{"id":"a"}'; aw > /dev/null
t "AC82 no rule: awake.json still carries ac and jobs" [ "$(aj '[.reason, .ac, .jobs]')" = '["no-rule",false,1]' ]
touch "$AWR"; printf "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t19%%; discharging\n" > "$WH/.batt"; echo 1 > "$WH/.sleep"; rm -f "$WH/.sidekick/awake.json"
aw > /dev/null; t "AC83 19% with a job: first cycle reason battery, value unchanged" eval '[ "$(areason)" = battery ] && [ "$(cat "$WH/.sleep")" = 1 ]'
aw > /dev/null; t "AC83 next cycle: disablesleep 0" [ "$(cat "$WH/.sleep")" = 0 ]
rm -f "$WH/.sidekick/running.json"; skh status --json > /dev/null
t "U94 host status rewrites the worker's running.json" jq -e '.jobs | arrays' "$WH/.sidekick/running.json"
b80; rj '{"id":"a"}'; aw > /dev/null; skh health --json w1 > "$T/h14.json"
t "AC83 health: sleepReason job, sleepAuto true" [ "$(jq -c '.workers[0] | [.sleepReason, .sleepAuto]' "$T/h14.json")" = '["job",true]' ]
t "U96 health text: sleep <reason>" eval 'skh health w1 | grep -q "  sleep job  "'
rj ''; aw > /dev/null; skh health --json w1 > "$T/h15.json"; n=$(sent); skh watch --once > /dev/null 2>&1
t "AC83 on-battery: sleepAuto false, no warn[] item, no message" eval '[ "$(jq -c ".workers[0] | [.sleepReason, .sleepAuto, .warn]" "$T/h15.json")" = "[\"on-battery\",false,[]]" ] && [ "$(sent)" = "$n" ]'
touch "$FAKE_ROOT/w1.down"; n=$(sent); skh watch --once > /dev/null 2>&1
t "AC92 unreachable after on-battery: one message, second line may be asleep" eval '[ "$(sent)" = $((n + 1)) ] && [ "$(lastsent | grep -vc "^chat ")" = 2 ] && lastsent | grep -qx "Last seen on battery with no job, so it may be asleep." && grep -q unreachable "$SIDEKICK_HOME/state/switch/w1"'
rm -f "$FAKE_ROOT/w1.down"; skh check w1 > /dev/null; skh watch --once > /dev/null 2>&1
rm -f "$WH/.batt"; aw > /dev/null; skh health --json w1 > /dev/null
touch "$FAKE_ROOT/w1.down"; n=$(sent); skh watch --once > /dev/null 2>&1
t "AC92 sleepReason on: the 1.3.4 message, one line" eval '[ "$(sent)" = $((n + 1)) ] && [ "$(lastsent | grep -vc "^chat ")" = 1 ] && grep -q unreachable "$SIDEKICK_HOME/state/switch/w1"'
rm -f "$FAKE_ROOT/w1.down" "$WH/.batt" "$WH/.sleep" "$AWR" "$WH/.sidekick/awake.json" "$WH/.sidekick/switch.json" "$WH/.sidekick/running.json"
skh check w1 > /dev/null; skh health --json w1 > /dev/null; skh watch --once > /dev/null 2>&1

# v1.3 T52 app push (R81, U57) and `health settings` (R75, T-29). The worker's /Applications is the relative
# "Applications" under its fake home (SIDEKICK_APP_REMOTE), and open, pgrep and osascript are exported fakes that log
# to ~/.gui, so nothing reaches the real /Applications, the owner's running app or System Settings.
open() { echo "open $*" >> "$HOME/.gui"; }
# ~/.apprunning holds the PID (empty = 100); ~/.quitting = pgrep calls left before a quitting app is gone (1.3.1 race)
pgrep() { [ -f "$HOME/.apprunning" ] || return 1; local q; q=$(cat "$HOME/.quitting" 2>/dev/null) && { [ "$q" -le 0 ] && { rm -f "$HOME/.quitting" "$HOME/.apprunning"; return 1; }; echo $((q - 1)) > "$HOME/.quitting"; }
  [ "$1" = -xq ] || { local p; p=$(cat "$HOME/.apprunning"); echo "${p:-100}"; }; }
osascript() { echo "osascript $*" >> "$HOME/.gui"; }
export -f open pgrep osascript
HA="$T/hostapp/Sidekick.app"; mkdir -p "$HA/Contents/MacOS" "$WH/Applications/Sidekick.app/Contents"
plutil -create xml1 "$HA/Contents/Info.plist"; plutil -insert CFBundleShortVersionString -string 1.3.0 "$HA/Contents/Info.plist"
echo new > "$HA/Contents/MacOS/Sidekick"; echo old > "$WH/Applications/Sidekick.app/Contents/marker"; rm -f "$WH/.gui" "$WH/.apprunning"
ap() { SIDEKICK_APP="$HA" SIDEKICK_APP_REMOTE=Applications skh app push "$@"; }
out=$(ap w1); rc=$?
t "AC T52 app push: bundle replaced on the worker, old one kept as Sidekick.app.old" eval '[ $rc = 0 ] && [ "$(cat "$WH/Applications/Sidekick.app/Contents/MacOS/Sidekick")" = new ] && [ "$(cat "$WH/Applications/Sidekick.app.old/Contents/marker")" = old ] && grep -q "app 1.3.0" <<< "$out"'
t "T52 app push: app not running on the worker = not started, nothing opened" [ ! -s "$WH/.gui" ]
t "T52 app push frees every slot and records the job" eval '[ "$(skh status --json | jq ".workers[0].running")" = 0 ] && grep -q "\"label\":\"sidekick: app push\"" "$J"'
touch "$WH/.apprunning"; ap w1 > /dev/null
t "T52 app push with the app running: quit, then open the new bundle" eval 'grep -q "^osascript -e quit app" "$WH/.gui" && grep -qx "open Sidekick.app" "$WH/.gui"'
# Audit F-2 (TRD U57): quitting the worker app runs its quit hook (`awake off`); during app push that must not drop
# disablesleep. The fake quit runs the hook through a wrapper of this CLI; the fake open starts the app again.
WCLI="$T/wcli"; printf '#!/bin/bash\nunset SIDEKICK_CONFIG; HOME=%q SIDEKICK_HOME=%q SIDEKICK_AWAKE_RULE=%q exec %q "$@"\n' "$WH" "$T/awk" "$AWR" "$SK" > "$WCLI"; chmod +x "$WCLI"
mkdir -p "$HA/Contents/Resources"; cp "$WCLI" "$HA/Contents/Resources/sidekick"; export WCLI
jq '.worker.disableSleep = true' "$T/awk/config.json" > "$T/awk/c2" && mv "$T/awk/c2" "$T/awk/config.json"
osascript() { echo "osascript $*" >> "$HOME/.gui"; rm -f "$HOME/.apprunning"; "$WCLI" awake off > /dev/null; }
open() { echo "open $*" >> "$HOME/.gui"; echo 200 > "$HOME/.apprunning"; }; export -f osascript open
touch "$AWR" "$WH/.apprunning"; swj on; aw > /dev/null; ap w1 > /dev/null; rc=$?
t "F-2 app push with disablesleep held: still 1 across the quit, no mark left" eval '[ $rc = 0 ] && [ "$(cat "$WH/.sleep")" = 1 ] && [ "$(areason)" = push ] && [ ! -e "$WH/.sidekick/push" ]'
open() { echo "open $*" >> "$HOME/.gui"; }; sleep() { :; }; export -f open sleep; touch "$WH/.apprunning"; ap w1 > /dev/null; unset -f sleep
t "F-2 app push and the app does not come back: disablesleep released" eval '[ "$(cat "$WH/.sleep")" = 0 ] && [ "$(areason)" = quit ]'
# 1.3.1 bug (03-12): the old app takes a while to exit; open on a dying app does nothing, the push must wait and reopen
osascript() { echo "osascript $*" >> "$HOME/.gui"; echo 3 > "$HOME/.quitting"; "$WCLI" awake off > /dev/null; }
open() { echo "open $*" >> "$HOME/.gui"; [ -f "$HOME/.apprunning" ] || echo 200 > "$HOME/.apprunning"; }; sleep() { :; }; export -f osascript open sleep
swj on; aw > /dev/null; touch "$WH/.apprunning"; ap w1 > /dev/null; rc=$?; unset -f sleep
t "1.3.2 app push with a slow quit: waits for the old app, opens a new one, disablesleep held" eval '[ $rc = 0 ] && [ "$(cat "$WH/.apprunning" 2>/dev/null)" = 200 ] && [ "$(cat "$WH/.sleep")" = 1 ] && [ "$(areason)" = push ] && [ ! -e "$WH/.sidekick/push" ]'
swj on; aw > /dev/null; aw off > /dev/null; t "F-2 awake off without a push mark: releases as before" eval '[ "$(cat "$WH/.sleep")" = 0 ] && [ "$(areason)" = quit ]'
osascript() { echo "osascript $*" >> "$HOME/.gui"; }; export -f osascript
rm -f "$WH/.apprunning" "$AWR"
c=$(skh claim w1 --label busy --pid $PHPID); ap w1 > /dev/null 2>&1; rc=$?; skh release "$c"
t "AC T52 busy worker: app push exits 4" [ $rc = 4 ]
touch "$FAKE_ROOT/w1.locked"; ap w1 > /dev/null 2>&1; rc=$?; rm -f "$FAKE_ROOT/w1.locked"; skh check w1 > /dev/null
t "AC T52 locked worker: app push exits 4" [ $rc = 4 ]
SIDEKICK_APP="$T/none.app" skh app push w1 > /dev/null 2>&1; t "T52 no app on the host: exit 1" [ $? = 1 ]
skh app push nope > /dev/null 2>&1; t "T52 unknown worker: exit 2" [ $? = 2 ]
rm -f "$WH/.gui"; skh health settings w1; rc=$?
t "R75 health settings opens the Software Update pane on the worker, nothing else" eval '[ $rc = 0 ] && [ "$(cat "$WH/.gui")" = "open x-apple.systempreferences:com.apple.Software-Update-Settings.extension" ]'
"$SK" switch w2 off > /dev/null; skh health settings w2 > /dev/null 2>&1; rc=$?; "$SK" switch w2 on > /dev/null
t "health settings: off worker exits 4" eval '[ $rc = 4 ] && [ ! -s "$FAKE_ROOT/w2/.gui" ]'
unset -f open pgrep osascript; rm -rf "$WH/Applications" "$WH/.gui"
# T-24 follow-up (maintainer option, not yet in the docs): quota.claudeConfigDir points Claude Code at another config
# folder; the Keychain item is "Claude Code-credentials-" + sha256(absolute path, no trailing slash)[:8].
CLD="$T/claude-dir"; mkdir -p "$CLD"; HEX=$(printf %s "$CLD" | shasum -a 256 | cut -c1-8)
jq -nc --arg t "$TOKC" --argjson x "$((E0 + 7200))" '{claudeAiOauth: {accessToken: $t, expiresAt: ($x * 1000)}}' > "$CLD/.credentials.json"
printf '{"five_hour":null,"seven_day":{"utilization":42,"resets_at":null}}' > "$QR/claude.json"
mv "$QH/.claude/.credentials.json" "$T/cred.bak"
jq --arg d "$CLD/" '.quota.claudeConfigDir = $d | .quota.keychain = false' "$CQ" > "$T/cqc.json"
rm -f "$QS/quota.json"
HOME="$QH" SIDEKICK_CONFIG="$T/cqc.json" "$SK" quota --json > "$T/q17.json"
t "T-24 quota.claudeConfigDir: .credentials.json from that folder is read (no trailing slash in the hash)" [ "$(jq -c '.machines[0].sources[] | select(.name == "claude") | [.state, .windows[0].usedPct]' "$T/q17.json")" = '["ok",42]' ]
jq -nc --arg t "$TOKK" --argjson x "$((E0 + 7200))" '{claudeAiOauth: {accessToken: $t, expiresAt: ($x * 1000)}}' > "$FAKE_TG/kc/Claude Code-credentials-$HEX."
rm -f "$CLD/.credentials.json" "$QS/quota.json"
HOME="$QH" SIDEKICK_CONFIG="$T/cqc.json" "$SK" quota --keychain --json > "$T/q18.json"
t "T-24 quota.claudeConfigDir: Keychain item Claude Code-credentials-<sha256[:8]>" [ "$(jq -r '.machines[0].sources[] | select(.name == "claude") | .state' "$T/q18.json")" = ok ]
mv "$T/cred.bak" "$QH/.claude/.credentials.json"; rm -f "$FAKE_TG/kc/Claude Code-credentials-$HEX."
for x in 'quota.claudeConfigDir = "rel/path"' 'quota.claudeConfigDir = 7'; do
  jq "$x" "$CQ" | skq config set > /dev/null 2>&1; [ $? = 2 ] || echo "accepted: $x"; done > "$T/badq2"
t "config: quota.claudeConfigDir must be an absolute path" [ ! -s "$T/badq2" ]

# T50 stats (AC54, R80): made-up jobs.jsonl, counted by hand: w1 2100 s over 2 jobs (1 failed), w2 60 s, host left out.
SHOME="$T/stathome"; mkdir -p "$SHOME/state"
jq '.telegram.lang = "id"' "$SIDEKICK_HOME/config.json" > "$SHOME/config.json"
cat > "$SHOME/state/jobs.jsonl" <<'EOF2'
{"id":"o","event":"start","ts":"2026-11-29T08:00:00+08:00","cmd":"o","machine":"host","label":"oldest, on the host"}
{"id":"o","event":"end","ts":"2026-11-29T08:01:00+08:00","exit":0,"durationMs":60000,"status":"ok"}
{"id":"a","event":"start","ts":"2026-11-30T10:00:00+08:00","cmd":"x","machine":"w1","label":"build"}
{"id":"a","event":"end","ts":"2026-11-30T10:30:00+08:00","exit":0,"durationMs":1800000,"status":"ok"}
{"id":"b","event":"start","ts":"2026-11-30T11:00:00+08:00","cmd":"y","machine":"w1","label":"test"}
{"id":"b","event":"end","ts":"2026-11-30T11:05:00+08:00","exit":2,"durationMs":300000,"status":"failed"}
{"id":"c","event":"start","ts":"2026-12-01T09:00:00+08:00","cmd":"z","machine":"w2","label":"render"}
{"id":"c","event":"end","ts":"2026-12-01T09:01:00+08:00","exit":0,"durationMs":60000,"status":"ok"}
{"id":"d","event":"start","ts":"2026-12-01T09:30:00+08:00","cmd":"h","machine":"host","label":"on the host"}
{"id":"d","event":"end","ts":"2026-12-01T09:40:00+08:00","exit":0,"durationMs":600000,"status":"ok"}
EOF2
sst() { HOME="$H" SIDEKICK_HOME="$SHOME" "$SK" "$@"; }
sst stats --json > "$T/s1.json"
t "AC54 stats: jobs, ok, failed, seconds, longest and days per worker" [ "$(jq -c '.workers[] | [.name, .jobs, .ok, .failed, .seconds, .longest.label, .longest.seconds, .longest.day, [.days[] | [.day, .jobs, .seconds, .failed]]]' "$T/s1.json" | tr -d '\n')" = '["w1",2,1,1,2100,"build",1800,"2026-11-30",[["2026-11-30",2,2100,1]]]["w2",1,1,0,60,"render",60,"2026-12-01",[["2026-12-01",1,60,0]]]' ]
t "BSD 9.5 since = oldest job in the file; jobs on the host are left out" eval '[ "$(jq -r .since "$T/s1.json")" = "2026-11-29T08:00:00+08:00" ] && [ "$(jq -c "[.workers[].name]" "$T/s1.json")" = "[\"w1\",\"w2\"]" ]'
sst stats > "$T/s1.txt"
t "R80 text says job time in the worker, never 'saved'" eval 'grep -q "durasi job di worker" "$T/s1.txt" && ! grep -qi "dihemat\|saved" "$T/s1.txt" && grep -q build "$T/s1.txt"'
t "stats <worker> keeps that worker only" [ "$(sst stats w2 --json | jq -c '[.workers[].name]')" = '["w2"]' ]
sst stats nope > /dev/null 2>&1; t "stats: unknown worker exits 2" [ $? = 2 ]
unset SIDEKICK_CLOCK
unset -f pmset fdesetup sw_vers defaults softwareupdate
kill $PHPID 2> /dev/null; wait $PHPID 2> /dev/null

# v1.3.3 T61 update --check (AC64, AC65; TRD U81). Fake GitHub = fake-bin/curl, answers from $FAKE_ROOT/update and
# logs every request; the installed app is a made-up bundle under $T/apps (SIDEKICK_APP), never /Applications.
UD="$FAKE_ROOT/update"; UPH="$T/uph"; UH="$T/uhome"; mkdir -p "$UD/dl" "$UPH" "$UH" "$T/nogit"
jq '.quota.auto = false | del(.telegram)' "$SIDEKICK_HOME/config.json" > "$UPH/config.json"
mkdir -p "$UPH/state/health"; date -v+10y +%s > "$UPH/state/health/at"
cp "$SK" "$T/nogit/sidekick"   # a copy outside the git tree: the installed CLI (TRD U88)
mkapp() { rm -rf "$1"; mkdir -p "$1/Contents/MacOS" "$1/Contents/Resources"; plutil -create xml1 "$1/Contents/Info.plist"
  plutil -insert CFBundleIdentifier -string "${4:-io.github.sidekick}" "$1/Contents/Info.plist"
  plutil -insert CFBundleShortVersionString -string "$2" "$1/Contents/Info.plist"; plutil -insert LSMinimumSystemVersion -string "${5:-14.0}" "$1/Contents/Info.plist"
  printf '#!/bin/bash\nVERSION=%s\necho ran >> %q\n' "${3:-$2}" "$T/ran" > "$1/Contents/Resources/sidekick"; chmod +x "$1/Contents/Resources/sidekick"; echo "app $2" > "$1/Contents/MacOS/Sidekick"; }
APPT="$T/apps/Sidekick.app"; mkapp "$APPT" 1.3.2
# rel <version> [plist version] [cli version] [bundle id] [min macOS] [prerelease]: zip + SHA256SUMS + API answer
rel() { local v=$1 r="$T/rel"; rm -rf "$r"; mkapp "$r/Sidekick.app" "${2:-$v}" "${3:-$v}" "${4:-}" "${5:-}"
  rm -f "$UD/dl"/*; (cd "$r" && ditto -c -k --keepParent Sidekick.app "$UD/dl/Sidekick-$v.zip"); (cd "$UD/dl" && shasum -a 256 "Sidekick-$v.zip" > SHA256SUMS)
  jq -n --arg v "$v" --arg d "sha256:$(cut -c1-64 "$UD/dl/SHA256SUMS")" --argjson p "${6:-false}" '{tag_name: "v\($v)", draft: false, prerelease: $p,
    published_at: "2026-12-05T02:00:00Z", html_url: "https://example.invalid/x", body: "Fixes \($v)\n<a href=\"https://x\">link</a>",
    assets: [{name: "Sidekick-\($v).dmg", digest: "sha256:00"}, {name: "Sidekick-\($v).zip", digest: $d}]}' > "$UD/api.json"; }
ureq() { grep -c 'api.github.com' "$UD/requests" 2>/dev/null || echo 0; }
up() { HOME="$UH" SIDEKICK_HOME="$UPH" SIDEKICK_APP="$APPT" "$T/nogit/sidekick" "$@"; }
upr() { HOME="$UH" SIDEKICK_HOME="$UPH" SIDEKICK_APP="$APPT" "$SK" "$@"; }   # the repo CLI (developer symlink)
rel 1.3.3; rm -f "$UD/requests"
up update --check --json > "$T/u1.json"; rc=$?
t "AC64 newer release: available true, exit 10, current = installed bundle" eval '[ $rc = 10 ] && [ "$(jq -c "[.current, .latest, .available, .error, .blocked, .devCli]" "$T/u1.json")" = "[\"1.3.2\",\"1.3.3\",true,null,null,false]" ]'
t "BSD 10.3 notes are text, url built from the version, not taken from the answer" eval 'jq -e ".notes | startswith(\"Fixes 1.3.3\")" "$T/u1.json" > /dev/null && [ "$(jq -r .url "$T/u1.json")" = https://github.com/air-buddy410/sidekick/releases/tag/v1.3.3 ]'
t "AC64 state/update.json = the --json answer" cmp -s "$T/u1.json" "$UPH/state/update.json"
t "U81 one GET to releases/latest, nothing downloaded" eval '[ "$(cat "$UD/requests")" = "GET https://api.github.com/repos/air-buddy410/sidekick/releases/latest" ]'
rel 1.3.2; up update --check > "$T/u2.txt"; rc=$?
t "AC64 same version: exit 0, says up to date" eval '[ $rc = 0 ] && grep -q "up to date" "$T/u2.txt"'
mkapp "$APPT" 1.3.9; rel 1.3.10; up update --check --json > /dev/null; rc=$?
t "AC64 1.3.10 is newer than 1.3.9 (number by number)" [ $rc = 10 ]
mkapp "$APPT" 1.4.0; up update --check --json > /dev/null; rc=$?
t "AC64 older release than installed: exit 0" [ $rc = 0 ]
mkapp "$APPT" 1.3.2; rel 1.3.3
rm -f "$UPH/state/update.json" "$UPH/state/update/at" "$UD/requests"; export SIDEKICK_CLOCK="2026-12-04 09:00"
up update --check --auto > /dev/null; up update --check --auto > /dev/null; rc=$?
t "AC64 two automatic checks in 24 h: one request, the second answers from the file" eval '[ "$(ureq)" = 1 ] && [ $rc = 10 ]'
SIDEKICK_CLOCK="2026-12-05 09:01" up update --check --auto > /dev/null
t "U81 automatic check again after 24 h" [ "$(ureq)" = 2 ]
echo 500 > "$UD/api.code"; SIDEKICK_CLOCK="2026-12-06 10:00" up update --check --auto --json > "$T/u3.json" 2> "$T/u3.err"; rc=$?
t "AC64 API error: exit 1 with the cause, last values kept with their time" eval '[ $rc = 1 ] && grep -q "http 500" "$T/u3.err" && [ "$(jq -c "[.error, .latest, (.okAt != null)]" "$T/u3.json")" = "[\"http 500\",\"1.3.3\",true]" ]'
SIDEKICK_CLOCK="2026-12-06 10:30" up update --check --auto > /dev/null 2>&1; n=$(ureq)
SIDEKICK_CLOCK="2026-12-06 11:01" up update --check --auto > /dev/null 2>&1
t "U81 after a failure: no retry within the hour, one after it" [ "$n" = 3 -a "$(ureq)" = 4 ]
echo timeout > "$UD/api.code"; up update --check --json > "$T/u4.json" 2>/dev/null; rc=$?
t "AC64 timeout: exit 1, error timeout" eval '[ $rc = 1 ] && [ "$(jq -r .error "$T/u4.json")" = timeout ]'
rm -f "$UD/api.code"; jq '.tag_name = "latest"' "$UD/api.json" > "$UD/a2" && mv "$UD/a2" "$UD/api.json"
up update --check --json > "$T/u5.json" 2>/dev/null; rc=$?
t "AC64 another shape: exit 1, error shape" eval '[ $rc = 1 ] && [ "$(jq -r .error "$T/u5.json")" = shape ]'
jq '.quota.auto = false | .update.auto = false' "$UPH/config.json" > "$T/uc" && mv "$T/uc" "$UPH/config.json"; rm -f "$UD/requests"
SIDEKICK_CLOCK="2026-12-20 09:00" up update --check --auto > /dev/null 2>&1; n=$(ureq); up update --check > /dev/null 2>&1
t "AC65 update.auto false: no automatic request, the manual check still sends one" [ "$n" = 0 -a "$(ureq)" = 1 ]
jq '.update.auto = true' "$UPH/config.json" > "$T/uc" && mv "$T/uc" "$UPH/config.json"; unset SIDEKICK_CLOCK
rel 1.3.3 "" "" "" "" true; rm -f "$UPH/state/update.json"; up update --check --json > "$T/u6.json"; rc=$?
t "Q48 a prerelease from releases/latest is ignored" [ $rc = 0 ]
SIDEKICK_UPDATE_API=https://api.github.com/repos/air-buddy410/sidekick/releases/tags/v1.3.3 up update --check --json > "$T/u6.json"; rc=$?
t "Q48 SIDEKICK_UPDATE_API reads that prerelease" eval '[ $rc = 10 ] && [ "$(tail -1 "$UD/requests")" = "GET https://api.github.com/repos/air-buddy410/sidekick/releases/tags/v1.3.3" ]'
rm -f "$UD/requests"; SIDEKICK_UPDATE_API=https://evil.example/x up update --check > /dev/null 2>&1; rc=$?
t "R103 SIDEKICK_UPDATE_API outside the allow list: refused, no request" eval '[ $rc = 2 ] && [ ! -s "$UD/requests" ]'
rel 1.3.3; upr update --check --json > "$T/u7.json"; rc=$?
t "Q47 devCli: true from the repo CLI, false from the installed copy" eval '[ $rc = 10 ] && [ "$(jq -c "[.devCli, .blocked]" "$T/u7.json")" = "[true,\"git\"]" ] && [ "$(jq .devCli "$T/u1.json")" = false ]'
for x in '.update.auto = "x"' '.update.syncWorkers = 1'; do jq "$x" "$UPH/config.json" | up config set > /dev/null 2>&1; [ $? = 2 ] || echo "accepted: $x"; done > "$T/ubad"
t "BSD 10.2 update.auto and update.syncWorkers must be true or false" [ ! -s "$T/ubad" ]
rm -f "$UD/requests" "$UPH/state/update/at" "$UPH/state/watch/update-at"; HOME="$UH" SIDEKICK_HOME="$UPH" SIDEKICK_APP="$APPT" "$SK" watch --once > /dev/null 2>&1
for _ in $(seq 50); do [ "$(ureq)" = 1 ] && break; sleep 0.1; done
t "A44 watch runs the automatic check (detached)" [ "$(ureq)" = 1 ]

# v1.3.3 T62 update (install; AC66-AC68, AC70, AC74; TRD U82-U86, U88, U90). codesign, pgrep, open and osascript are
# exported fakes; the swap uses the real /usr/bin/ruby on folders under $T, or a failing ruby for the two-move path.
codesign() { [ ! -f "$HOME/.cs-bad" ]; }
pgrep() { [ -f "$HOME/.apprunning" ] || return 1; local q; q=$(cat "$HOME/.quitting" 2>/dev/null) && { [ "$q" -le 0 ] && { rm -f "$HOME/.quitting" "$HOME/.apprunning"; return 1; }; echo $((q - 1)) > "$HOME/.quitting"; }
  cat "$HOME/.apprunning"; }
osascript() { echo "osascript $*" >> "$HOME/.gui"; echo 1 > "$HOME/.quitting"; }
open() { echo "open $*" >> "$HOME/.gui"; [ -f "$HOME/.noopen" ] || echo 200 > "$HOME/.apprunning"; }
export -f codesign pgrep osascript open
uappver() { plutil -extract CFBundleShortVersionString raw -o - "$1/Contents/Info.plist"; }
jq '.update.syncWorkers = false' "$UPH/config.json" > "$T/uc" && mv "$T/uc" "$UPH/config.json"   # sync = T63 below
appsha() { find "$APPT" -type f -exec shasum {} + | awk '{print $1}' | sort | shasum | cut -c1-40; }
clean_ok() { [ ! -e "$APPT.new" ] && [ ! -e "$UPH/state/update/1.3.3" ]; }
mkapp "$APPT" 1.3.2; rel 1.3.3; rm -f "$UD/requests" "$T/ran"; h0=$(appsha)
chmod 555 "$T/apps"; n0=$(cat "$FAKE_TG/sudo.log" 2>/dev/null | wc -l)
up update > "$T/i1.out" 2>&1; rc=$?; chmod 755 "$T/apps"
t "AC68 folder not writable: exit 4, no request, manual download address, no sudo" eval '[ $rc = 4 ] && [ ! -s "$UD/requests" ] && grep -q "releases/latest" "$T/i1.out" && [ "$(cat "$FAKE_TG/sudo.log" 2>/dev/null | wc -l)" = "$n0" ]'
upr update > "$T/i2.out" 2>&1; rc=$?
t "AC70 CLI from a git checkout: exit 4, says git pull, no request" eval '[ $rc = 4 ] && grep -q "git pull" "$T/i2.out" && [ ! -s "$UD/requests" ]'
SIDEKICK_APP="$T/none/Sidekick.app" HOME="$UH" SIDEKICK_HOME="$UPH" "$T/nogit/sidekick" update > /dev/null 2>&1
t "U85 no app installed: exit 4" [ $? = 4 ]
bad() { up update > "$T/ib.out" 2>&1; local r=$?; [ $r = 1 ] && [ "$(appsha)" = "$h0" ] && clean_ok && grep -q "nothing was changed" "$T/ib.out"; }
sed -i '' 's/^./0/' "$UD/dl/SHA256SUMS"; jq '.assets[1].digest = null' "$UD/api.json" > "$UD/a2" && mv "$UD/a2" "$UD/api.json"
t "AC66 sha256 does not match: exit 1, app unchanged, nothing left behind" bad
rel 1.3.3; echo "$(printf %064d 0)  other.zip" > "$UD/dl/SHA256SUMS"; t "AC66 SHA256SUMS without the zip's line: refused" bad
rel 1.3.3; touch "$UD/cut"; t "AC66 cut-off download: refused" bad; rm -f "$UD/cut"
rel 1.3.3; jq '.assets[1].digest = "sha256:\("0" * 64)"' "$UD/api.json" > "$UD/a2" && mv "$UD/a2" "$UD/api.json"; t "U83 API digest differs from the file: refused" bad
rel 1.3.3; rm -f "$UD/requests"; echo https://evil.example/r > "$UD/redirect"; t "AC66 redirect to a host outside the list: refused" bad
t "AC66 the refused host got no request" eval '! grep -q evil.example "$UD/requests"'
echo http://release-assets.githubusercontent.com/r > "$UD/redirect"; t "Q46 redirect to http: refused" bad
rm -f "$UD/redirect"; touch "$UD/redirect2"; t "Q46 a second redirect: refused" bad; rm -f "$UD/redirect2"
rel 1.3.3 1.3.4; t "U84 bundle version not the release: refused" bad
rel 1.3.3 1.3.3 1.3.2; t "U84 CLI VERSION in the bundle not the release: refused" bad
rel 1.3.3 "" "" io.example.other; t "U84 other bundle id: refused" bad
rel 1.3.3 "" "" "" 99.0; t "U84 macOS minimum above this Mac: refused" bad
rel 1.3.3; touch "$UH/.cs-bad"; t "U84 codesign --verify fails: refused" bad; rm -f "$UH/.cs-bad"
rel 1.3.3; (cd "$T/rel" && mkdir -p evil && echo x > evil/x && rm -f "$UD/dl/Sidekick-1.3.3.zip" && zip -qr "$UD/dl/Sidekick-1.3.3.zip" Sidekick.app evil)
(cd "$UD/dl" && shasum -a 256 Sidekick-1.3.3.zip > SHA256SUMS); jq '.assets[1].digest = null' "$UD/api.json" > "$UD/a2" && mv "$UD/a2" "$UD/api.json"
t "U84 zip with a second root: refused" bad
t "AC67 nothing from a download ran before the swap" [ ! -e "$T/ran" ]
t "R103 every download request was https to an allowed host" eval '! grep -v -E "^GET https://(api\.github\.com|github\.com|release-assets\.githubusercontent\.com|objects\.githubusercontent\.com)/" "$UD/requests"'
rel 1.3.3; echo https://objects.githubusercontent.com/o > "$UD/redirect"; rm -f "$UH/.gui" "$UH/.apprunning" "$UD/requests"
up update > "$T/i3.out" 2>&1; rc=$?
t "AC67 installed: bundle = release, Sidekick.app.old = the old one, one-step swap" eval '[ $rc = 0 ] && [ "$(uappver "$APPT")" = 1.3.3 ] && [ "$(plutil -extract CFBundleShortVersionString raw -o - "$APPT.old/Contents/Info.plist")" = 1.3.2 ] && grep -q "(swap)" "$T/i3.out"'
t "Q46 redirect to objects.githubusercontent.com followed" grep -q '^GET https://objects.githubusercontent.com/o/Sidekick-1.3.3.zip' "$UD/requests"
t "U85 app not running: nothing opened; download folder removed; state says up to date" eval '[ ! -s "$UH/.gui" ] && clean_ok && [ "$(jq .available "$UPH/state/update.json")" = false ]'
t "AC67 the new bundle's CLI never ran" [ ! -e "$T/ran" ]
mkapp "$APPT" 1.3.2; rm -rf "$APPT.old"; echo 100 > "$UH/.apprunning"; echo 3 > "$UH/.quitting"; rm -f "$UH/.gui"
mkdir -p "$UH/Library/LaunchAgents"; plutil -create xml1 "$UH/Library/LaunchAgents/io.github.sidekick.watch.plist"
plutil -insert ProgramArguments -json "[\"$APPT/Contents/Resources/sidekick\",\"watch\"]" "$UH/Library/LaunchAgents/io.github.sidekick.watch.plist"
rm -f "$FAKE_TG/launchctl"; up update > "$T/i4.out" 2>&1; rc=$?
t "AC67 app running: quit, opened again only after the old PID is gone" eval '[ $rc = 0 ] && [ "$(cat "$UH/.gui")" = "$(printf "osascript -e quit app \"Sidekick\"\nopen $APPT")" ] && [ "$(cat "$UH/.apprunning")" = 200 ]'
t "U85 watch running the bundle's CLI is restarted" grep -q "kickstart -k gui/.*/io.github.sidekick.watch" "$FAKE_TG/launchctl"
t "BSD 10.4 update.log holds the stages" eval 'grep -q "installed Sidekick 1.3.3" "$UH/Library/Logs/Sidekick/update.log"'
rm -f "$UH/Library/LaunchAgents/io.github.sidekick.watch.plist"
mkapp "$APPT" 1.3.2; echo 100 > "$UH/.apprunning"; touch "$UH/.noopen"; rm -f "$UH/.gui"
sleep() { :; }; export -f sleep; up update > "$T/i5.out" 2>&1; rc=$?; unset -f sleep; rm -f "$UH/.noopen"
t "U86 new app does not start: swapped back, old app opened, exit 1" eval '[ $rc = 1 ] && [ "$(uappver "$APPT")" = 1.3.2 ] && [ "$(uappver "$APPT.old")" = 1.3.3 ] && [ $(grep -c "^open" "$UH/.gui") = 2 ]'
mkapp "$APPT" 1.3.2; rm -f "$UH/.apprunning"
SIDEKICK_RUBY=/usr/bin/false up update > "$T/i6.out" 2>&1; rc=$?
t "Q55 no one-step swap: two moves, same result, the path is said" eval '[ $rc = 0 ] && [ "$(uappver "$APPT")" = 1.3.3 ] && [ "$(uappver "$APPT.old")" = 1.3.2 ] && grep -q "two moves" "$T/i6.out"'
mkapp "$APPT" 1.3.2; rm -rf "$APPT.old"
mv() { [ "${2:-}" = "$APPT" ] && [ "${1:-}" = "$APPT.new" ] && return 1; command mv "$@"; }; export -f mv; export APPT
SIDEKICK_RUBY=/usr/bin/false up update > "$T/i7.out" 2>&1; rc=$?; unset -f mv
t "AC67 Q55 second move fails: old app put back, exit 1" eval '[ $rc = 1 ] && [ "$(uappver "$APPT")" = 1.3.2 ] && [ ! -e "$APPT.old" ] && [ ! -e "$APPT.new" ]'
# U90 (Q52): a live `run` job on this host -> wait; --force skips it; an external job is not waited for
mkapp "$APPT" 1.3.2; mkdir -p "$UPH/state/running"; sleep 300 & JP=$!
printf '{"id":"j","kind":"run","pid":%s}' $JP > "$UPH/state/running/j"
SIDEKICK_UPDATE_POLL=0.2 up update > "$T/i8.out" 2>&1 & UPID=$!
for _ in $(seq 100); do grep -q waiting "$T/i8.out" 2>/dev/null && break; sleep 0.1; done
t "AC74 a run job on the host: update waits with the reason, bundle unchanged" eval 'grep -q "waiting for 1 running or queued job" "$T/i8.out" && [ "$(uappver "$APPT")" = 1.3.2 ]'
kill $JP; wait $JP 2>/dev/null; wait $UPID; rc=$?
t "AC74 the job ends: the swap runs" eval '[ $rc = 0 ] && [ "$(uappver "$APPT")" = 1.3.3 ]'
mkapp "$APPT" 1.3.2; sleep 300 & JP=$!; printf '{"id":"j","kind":"run","pid":%s}' $JP > "$UPH/state/running/j"
up update --force > /dev/null 2>&1; rc=$?
t "AC74 update --force does not wait" eval '[ $rc = 0 ] && [ "$(uappver "$APPT")" = 1.3.3 ]'
mkapp "$APPT" 1.3.2; printf '{"id":"j","kind":"external","pid":%s}' $JP > "$UPH/state/running/j"
up update > /dev/null 2>&1; t "U90 an external job is not waited for" eval '[ $? = 0 ] && [ "$(uappver "$APPT")" = 1.3.3 ]'
mkapp "$APPT" 1.3.2; printf '{"id":"j","kind":"run","pid":%s}' $JP > "$UPH/state/running/j"
SIDEKICK_UPDATE_POLL=0.2 up update > "$T/i9.out" 2>&1 & UPID=$!
for _ in $(seq 100); do grep -q waiting "$T/i9.out" 2>/dev/null && break; sleep 0.1; done
pkill -TERM -P $UPID; wait $UPID; rc=$?   # the CLI is a child of the backgrounded function; its trap takes TERM like INT
t "U90 interrupted while waiting: exit 130, bundle unchanged, download folder removed" eval '[ $rc = 130 ] && [ "$(uappver "$APPT")" = 1.3.2 ] && clean_ok'
kill $JP; wait $JP 2>/dev/null; rm -f "$UPH/state/running/j"
# Q54: a worker installs from its Terminal and never runs update sync
WKH="$T/wkh"; mkdir -p "$WKH"; printf '{"version":1,"role":"worker","dataRoot":"%s"}' "$D" > "$WKH/config.json"
mkapp "$APPT" 1.3.2
HOME="$UH" SIDEKICK_HOME="$WKH" SIDEKICK_APP="$APPT" "$T/nogit/sidekick" update > "$T/i10.out" 2>&1; rc=$?
t "Q54 worker: update installs, no sync" eval '[ $rc = 0 ] && [ "$(uappver "$APPT")" = 1.3.3 ] && ! grep -qi "sync\|app push" "$T/i10.out"'
HOME="$UH" SIDEKICK_HOME="$WKH" "$T/nogit/sidekick" update sync > /dev/null 2>&1; t "BSD 10.5 update sync on a worker: exit 2" [ $? = 2 ]
unset -f codesign pgrep osascript open uappver

# v1.3.3 T63 update sync (AC69, AC71; TRD U87, U89; K29 Q49, Q50). Workers w1, w2 = fake ssh folders; their app is
# Applications/Sidekick.app under the fake home, read by an exported `defaults`. Telegram = the outbox files.
defaults() { [ "$1 $2" = "read /Applications/Sidekick.app/Contents/Info.plist" ] && plutil -extract CFBundleShortVersionString raw -o - "$HOME/Applications/Sidekick.app/Contents/Info.plist"; }
pgrep() { return 1; }; codesign() { :; }; export -f defaults pgrep codesign
uappver() { plutil -extract CFBundleShortVersionString raw -o - "$1/Contents/Info.plist" 2>/dev/null; }
wapp() { uappver "$FAKE_ROOT/$1/Applications/Sidekick.app"; }
hset() { mkdir -p "$UPH/state/health"; printf '{"name":"%s","state":"ok","app":"%s"}' "$1" "$2" > "$UPH/state/health/$1.json"; }
pushes() { grep '"event":"start"' "$UPH/state/jobs.jsonl" 2>/dev/null | grep -c '"label":"sidekick: app push"'; }
msgs() { ls "$UPH/state/watch/outbox" 2>/dev/null | grep -c '\.info$'; }
lastmsg() { cat "$(ls -d "$UPH/state/watch/outbox"/*.info | tail -1)"; }
us() { HOME="$UH" SIDEKICK_HOME="$UPH" SIDEKICK_APP="$APPT" "$T/nogit/sidekick" "$@"; }
jq '.update.syncWorkers = true' "$UPH/config.json" > "$T/uc" && mv "$T/uc" "$UPH/config.json"
mkapp "$APPT" 1.3.3; for w in w1 w2; do mkapp "$FAKE_ROOT/$w/Applications/Sidekick.app" 1.3.2; done; mkapp "$FAKE_ROOT/w2/Applications/Sidekick.app" 1.3.3
hset w1 1.3.2; hset w2 1.3.3; rm -rf "$UPH/state/update" "$UPH/state/watch/outbox"; mkdir -p "$UPH/state/watch/outbox"; p0=$(pushes)
us update sync --json > "$T/s1.json"; rc=$?
t "AC69 older, on, idle worker: one app push; same version untouched" eval '[ $rc = 0 ] && [ "$(wapp w1)" = 1.3.3 ] && [ $(pushes) = $((p0 + 1)) ] && [ "$(jq -c "[.target, [.workers[].state]]" "$T/s1.json")" = "[\"1.3.3\",[\"pushed\",\"same\"]]" ]'
t "AC71 every machine matches: one Telegram with the version and the machines" eval '[ $(msgs) = 1 ] && lastmsg | grep -q "Sidekick 1.3.3 installed on every machine" && lastmsg | grep -q "Host, w1, w2"'
us update sync > /dev/null; t "AC71 next round: no second message, no push" eval '[ $(msgs) = 1 ] && [ $(pushes) = $((p0 + 1)) ]'
hset w2 1.4.0; us update sync --json > "$T/s2.json"
t "AC69 a newer worker is never touched (never downgraded)" eval '[ "$(wapp w2)" = 1.3.3 ] && [ "$(jq -r ".workers[1].state" "$T/s2.json")" = newer ]'
hset w2 1.3.3
# Q50: the host bundle replaced by hand (1.3.4) -> sync; w1 busy -> pending busy, w2 off -> pending off; message held
mkapp "$APPT" 1.3.4; sleep 300 & JP=$!; c=$(us claim w1 --label busy --pid $JP); touch "$FAKE_ROOT/w2.down"
us update sync --json > "$T/s3.json"; s0=$(jq -c '[.workers[].since]' "$T/s3.json"); sleep 1; us update sync --json > "$T/s3.json"
t "AC69 busy worker: pending busy, no push; off worker: pending off; since kept across rounds" eval '[ "$(wapp w1)" = 1.3.3 ] && [ "$(jq -c "[.workers[] | [.state, .reason]]" "$T/s3.json")" = "[[\"pending\",\"busy\"],[\"pending\",\"off\"]]" ] && [ "$(jq -c "[.workers[].since]" "$T/s3.json")" = "$s0" ] && [ "$s0" != "[null,null]" ]'
t "Q49 a busy worker that is on holds the message" [ $(msgs) = 1 ]
us release "$c" > /dev/null; kill $JP; wait $JP 2>/dev/null; us update sync > /dev/null
t "AC69 once idle the next round pushes it" [ "$(wapp w1)" = 1.3.4 ]
t "Q49 message once the workers that are on match, naming the one behind" eval '[ $(msgs) = 2 ] && lastmsg | grep -q "1.3.4" && lastmsg | grep -q "Behind (off or locked): w2"'
rm -f "$FAKE_ROOT/w2.down"; us check w2 > /dev/null; us update sync > /dev/null
t "Q49 the worker comes back: synced, no second message" eval '[ "$(wapp w2)" = 1.3.4 ] && [ $(msgs) = 2 ]'
# watch: one detached round after a health reading; update.syncWorkers false = none (Q50)
mkapp "$APPT" 1.3.5; hset w1 1.3.4; hset w2 1.3.4; p1=$(pushes)
jq '.update.syncWorkers = false' "$UPH/config.json" > "$T/uc" && mv "$T/uc" "$UPH/config.json"
touch -t 203001010000 "$UPH/state/health/at"; us watch --once > /dev/null 2>&1; sleep 2
t "AC69 update.syncWorkers false: watch sends no app push" eval '[ $(pushes) = $p1 ] && [ "$(wapp w1)" = 1.3.4 ]'
jq '.update.syncWorkers = true' "$UPH/config.json" > "$T/uc" && mv "$T/uc" "$UPH/config.json"; us watch --once > /dev/null 2>&1
for _ in $(seq 100); do [ "$(wapp w2)" = 1.3.5 ] && break; sleep 0.2; done
t "A47 watch runs a sync round after a health reading (host bundle installed by hand, Q50)" eval '[ "$(wapp w1)" = 1.3.5 ] && [ "$(wapp w2)" = 1.3.5 ]'
for _ in $(seq 50); do [ -e "$UPH/state/update/sync.pid" ] || break; sleep 0.2; done
hset w1 1.3.5; hset w2 1.3.5; rel 1.3.6; us update > "$T/s4.out" 2>&1; rc=$?
t "R99 sidekick update on the host: installs, then one sync round" eval '[ $rc = 0 ] && [ "$(wapp w1)" = 1.3.6 ] && grep -q "w1: pushed" "$T/s4.out"'
jq '.update.syncWorkers = false' "$UPH/config.json" > "$T/uc" && mv "$T/uc" "$UPH/config.json"; hset w1 1.3.6; hset w2 1.3.6; rel 1.3.7; p1=$(pushes)
us update > /dev/null 2>&1; t "Q50 syncWorkers false: sidekick update installs, no app push" eval '[ "$(uappver "$APPT")" = 1.3.7 ] && [ $(pushes) = $p1 ]'
# U129 (1.4): update back puts Sidekick.app.old back in place and drops the newer app
rel 1.3.8; us update > /dev/null 2>&1
us update back > "$T/ub.out" 2>&1; rc=$?
t "U129 update back: the older app is the app again, the newer one is gone" eval '[ $rc = 0 ] && [ "$(uappver "$APPT")" = 1.3.7 ] && [ ! -e "$APPT.new" ] && [ ! -e "$APPT.old" ]'
rel 1.3.9; us update > /dev/null 2>&1; rm -rf "$APPT.old"
us update back > "$T/ub2.out" 2>&1; rc=$?
t "U129 update back with no older app: exit 4, app untouched" eval '[ $rc = 4 ] && [ "$(uappver "$APPT")" = 1.3.9 ]'
unset -f defaults pgrep codesign uappver

# v1.3.3 T71 (AC76; TRD U92): --ok and --caution in the light and dark blocks of the web page, same values as Theme.swift
TH="$HERE/../../app/Sources/Theme.swift" WEB="$HERE/../web/index.html"
tok() { sed -n "s/.*var $1: Color *{ dark ? hex(0x\([0-9A-F]*\)) : hex(0x\([0-9A-F]*\)) }.*/\\$2/p" "$TH"; }   # $2: 1 dark, 2 light
for k in ok caution caution-fill; do
  [ $k = caution-fill ] && k2=cautionFill || k2=$k
  t "AC76 web --$k light = Theme.swift" eval '[ -n "$(tok $k2 2)" ] && grep -q -- "--$k:#$(tok $k2 2);" "$WEB"'
  t "AC76 web --$k dark = Theme.swift" eval 'sed -n "/prefers-color-scheme:dark){:root/,/}}/p" "$WEB" | grep -qE -- "--$k:#$(tok $k2 1)(;|})"'
done
# design review B-1/B-2 (1.3.3): bar fill uses --caution-fill; the icon inside a window cell takes the number's colour
t "B-1 web caution bar = --caution-fill" grep -q 'b-caution .bar i{background:var(--caution-fill)}' "$WEB"
t "B-2 web cell icon follows the number" eval '! grep -q "lw ? sym(.s-stuck., .c-warn., 11, 11)" "$WEB"'
t "U92 web: band classes on the window cell, failed source dimmed" eval 'grep -q "band(left)" "$WEB" && grep -q "wcell.dim" "$WEB"'
# v1.3.5 T80 B-5 (DBD §19): a source folds only when every window has 30% or more left; the sentence names max(lowPct, 30)
t "B-5 web fold: only sources with every window at 30 or more" grep -q "allAbove(s, 30)" "$WEB"
t "B-5 web fold sentence: the larger of quota.lowPct and 30" grep -q "S.fold(grouped(folded), Math.max(low, 30))" "$WEB"
# design review B-15 (1.3.5): stale sources get their own sentence without a number, never the ok one
t "B-15 web stale sources fold into their own sentence" eval 'grep -q "if (st === .stale.) { old.push(" "$WEB" && grep -q "S.oldFold(grouped(old))" "$WEB"'
t "B-15 web stale sentence words EN + ID" eval 'grep -qF "oldFold: list => \`\${list}: old data.\`" "$WEB" && grep -qF "oldFold: list => \`\${list}: data lama.\`" "$WEB"'

# find-vpn (04-12, MacBook unreachable while on Tailscale): doctor warns without vpn, find-vpn adds alias + config
VH=$(cd "$(mktemp -d "$T/vh.XXXX")" && pwd); VC="$T/vpnhome"; mkdir -p "$VC"
printf '{"version":1,"role":"host","dataRoot":"%s","workers":[{"name":"w1","lan":"w1"}]}\n' "$D" > "$VC/config.json"
vs() { HOME="$VH" SIDEKICK_HOME="$VC" "$SK" "$@"; }
rm -f "$FAKE_ROOT"/w1.down "$FAKE_ROOT"/w1.locked
vs doctor --json > "$T/dv.json"; rc=$?
t "doctor: worker without vpn = warn with fix, still exits 0" eval '[ $rc = 0 ] && [ "$(jq -c "[.checks[] | select(.check == \"vpn path\") | [.ok, .warn, .fix]]" "$T/dv.json")" = "[[true,true,\"sidekick find-vpn w1\"]]" ]'
tailscale() { [ "$*" = "ip -4" ] && echo 192.0.2.9; }; export -f tailscale
out=$(vs find-vpn w1); rc=$?
t "find-vpn: prints alias, writes Host w1-vpn, sets workers[0].vpn" eval '[ $rc = 0 ] && [ "$out" = w1-vpn ] && grep -q "HostName 192.0.2.9" "$VH/.ssh/config" && [ "$(jq -r ".workers[0].vpn" "$VC/config.json")" = w1-vpn ]'
touch "$FAKE_ROOT/w1.down"; out=$(vs check w1); rm -f "$FAKE_ROOT/w1.down"
t "LAN down, vpn up: worker stays on over vpn" [ "$out" = "w1 on vpn" ]
vs doctor > "$T/dv.txt"; t "doctor: no vpn warning once the alias answers" eval '! grep -q "^warn.*vpn" "$T/dv.txt"'
out=$(vs find-vpn w1); t "find-vpn again: no second Host entry" eval '[ "$out" = w1-vpn ] && [ "$(grep -c "^Host w1-vpn" "$VH/.ssh/config")" = 1 ]'
tailscale() { return 1; }   # first CLI found wins, so the real one on this Mac is never asked
printf '{"version":1,"role":"host","dataRoot":"%s","workers":[{"name":"w1","lan":"w1"}]}\n' "$D" > "$VC/config.json"; rm -f "$VH/.ssh/config"
vs find-vpn w1 > /dev/null 2>&1; rc=$?; t "find-vpn without Tailscale on the worker exits 1, config untouched" eval '[ $rc = 1 ] && ! jq -e ".workers[0].vpn" "$VC/config.json" > /dev/null'
touch "$FAKE_ROOT/w1.down"; vs find-vpn w1 > /dev/null 2>&1; rc=$?
t "find-vpn: every path down and no address given exits 1" [ $rc = 1 ]
out=$(vs find-vpn w1 192.0.2.9 2>&1); rc=$?
t "find-vpn <ip> with LAN down: alias added, saved, worker on over vpn" eval '[ $rc = 0 ] && [ "$out" = w1-vpn ] && [ "$(vs check w1)" = "w1 on vpn" ]'
rm -f "$FAKE_ROOT/w1.down"
unset -f tailscale

# v1.3.5 T76 (AC86-AC88; TRD U99-U101, U108): one path record, one retry, ssh fixes, doctor and watch on the vpn path.
PH="$T/pathhome"; mkdir -p "$PH/.ssh"; printf 'Host w1\n  HostName w1.local\n' > "$PH/.ssh/config"
touch "$FAKE_ROOT/w1.noresolve"; HOME="$PH" "$SK" ssh-test w1 > "$T/sr.json"; rc=$?
t "AC86 Host exists, name does not resolve: fix = find-vpn, no add Host, shape and exit kept" eval '[ $rc = 1 ] && [ "$(jq -c "keys" "$T/sr.json")" = "[\"alias\",\"error\",\"fix\",\"ok\"]" ] && jq -r .fix "$T/sr.json" | grep -q "w1.local does not resolve.*sidekick find-vpn" && ! jq -r .fix "$T/sr.json" | grep -q "add Host"'
HOME="$T/nohost" "$SK" ssh-test w1 > "$T/sr2.json"; rc=$?
t "AC86 no Host for the alias: fix still adds Host" eval '[ $rc = 1 ] && jq -r .fix "$T/sr2.json" | grep -q "add Host w1"'
nc() { return 0; }; export -f nc
HOME="$PH" "$SK" doctor --json > "$T/dp.json"
t "AC86 doctor ssh row: same rule, worker name filled" eval 'jq -r ".checks[] | select(.target == \"w1\" and .check == \"ssh\") | .fix" "$T/dp.json" | grep -q "sidekick find-vpn w1$"'
jq '.workers[0].vpn = "w1vpn"' "$SIDEKICK_HOME/config.json" > "$T/cp1.json"; touch "$FAKE_ROOT/w1vpn.down"
SIDEKICK_CONFIG="$T/cp1.json" HOME="$PH" "$SK" doctor --json > "$T/dp2.json"
t "U99 doctor: a worker with a vpn path down everywhere = off, asleep or Tailscale" eval 'jq -r ".checks[] | select(.target == \"w1\" and .check == \"ssh\") | .fix" "$T/dp2.json" | grep -q "asleep" && ! grep -q "add Host" "$T/dp2.json"'
rm -f "$FAKE_ROOT/w1.noresolve" "$FAKE_ROOT/w1vpn.down"
# AC87: w1 on vpn (LAN down), share not mounted (the test dataRoot is never a mount)
jq '.workers = [.workers[0] + {vpn: "w1vpn"}] | .share.url = "smb://my-host.local/Work"' "$SIDEKICK_HOME/config.json" > "$T/cp2.json"
tailscale() { case "$*" in "status --json") echo '{"Self":{"DNSName":"my-host.tail0.ts.net."}}' ;; "ip -4") echo 192.0.2.9 ;; *) return 1 ;; esac; }; export -f tailscale
touch "$FAKE_ROOT/w1.down"; SIDEKICK_CONFIG="$T/cp2.json" "$SK" doctor --json > "$T/dp3.json"; rc=$?
t "AC87 vpn path, share not mounted: mount = warn, no .local, doctor exits 0" eval '[ $rc = 0 ] && [ "$(jq -c "[.checks[] | select(.target == \"w1\" and (.check | startswith(\"mount\"))) | [.ok, .warn]]" "$T/dp3.json")" = "[[true,true]]" ] && ! jq -r ".checks[] | select(.target == \"w1\") | .fix // empty" "$T/dp3.json" | grep -q "\.local"'
t "U101 vpn path: mount and port fixes name the host's Tailscale address" eval '[ "$(jq -r "[.checks[] | select(.target == \"w1\" and ((.check | startswith(\"mount\")) or (.check | startswith(\"port\")))) | .fix // \"\"] | map(select(contains(\"my-host.tail0.ts.net\"))) | length" "$T/dp3.json")" = 1 ]'
tailscale() { return 1; }; SIDEKICK_CONFIG="$T/cp2.json" "$SK" doctor --json > "$T/dp4.json"
t "U101 Tailscale unreadable: mount fix says when it is back on the LAN" eval 'jq -r ".checks[] | select(.target == \"w1\" and (.check | startswith(\"mount\"))) | .fix" "$T/dp4.json" | grep -q "back on the LAN"'
rm -f "$FAKE_ROOT/w1.down"; SIDEKICK_CONFIG="$T/cp2.json" "$SK" doctor --json > "$T/dp5.json"; rc=$?
t "AC87 same worker on lan: mount FAIL with the old fix, exit 1" eval '[ $rc = 1 ] && jq -e ".checks[] | select(.target == \"w1\" and (.check | startswith(\"mount\"))) | .ok == false and (.fix | contains(\"smb://my-host.local/Work\"))" "$T/dp5.json" > /dev/null'
jq '.forwardPorts = []' "$T/cp2.json" > "$T/cp3.json"; touch "$FAKE_ROOT/w1.down"
SIDEKICK_CONFIG="$T/cp3.json" "$SK" watch --once > /dev/null 2>&1
t "AC87/Q63 watch: vpn worker with ssd false = no w1:ssd key" eval '! grep -qx w1:ssd "$SIDEKICK_HOME/state/watch/problems"'
rm -f "$FAKE_ROOT/w1.down"; SIDEKICK_CONFIG="$T/cp3.json" "$SK" watch --once > /dev/null 2>&1
t "AC87/Q63 watch: same worker on lan = w1:ssd key as before" grep -qx w1:ssd "$SIDEKICK_HOME/state/watch/problems"
"$SK" watch --once > /dev/null 2>&1; unset -f tailscale nc
# AC88: one failure on a path that just answered is retried once (ConnectTimeout 8); two in a row = off unreachable
"$SK" check w1 > /dev/null; t "U100 state/path/<worker> holds the path that answered" eval '[ "$(cut -d" " -f1 "$SIDEKICK_HOME/state/path/w1")" = lan ]'
: > "$FAKE_ROOT/ssh.log"; echo 1 > "$FAKE_ROOT/w1.flaky"; out=$("$SK" tools w1 2>&1)
t "AC88 tools: one failure, worker not skipped, never unreachable" eval '! grep -q skipped <<< "$out" && ! grep -q unreachable "$SIDEKICK_HOME/state/switch/w1"'
echo 1 > "$FAKE_ROOT/w1.flaky"; out=$("$SK" check w1)
t "AC88 check: one failure = on, retried with ConnectTimeout 8" eval '[ "$out" = "w1 on lan" ] && grep -qx "w1 8" "$FAKE_ROOT/ssh.log" && ! grep -q unreachable "$SIDEKICK_HOME/state/switch/w1"'
echo 1 > "$FAKE_ROOT/w1.flaky"; t "AC88 status: one failure = switch on" [ "$("$SK" status --json | jq -r '.workers[0].switch')" = on ]
echo 2 > "$FAKE_ROOT/w1.flaky"; t "AC88 two failures in a row: off unreachable" [ "$("$SK" check w1 | cut -d' ' -f2-3)" = "off unreachable" ]
rm -f "$FAKE_ROOT/w1.flaky"; "$SK" check w1 > /dev/null; : > "$FAKE_ROOT/ssh.log"; touch "$FAKE_ROOT/w1.locked"
"$SK" check w1 > /dev/null; t "AC88 key refused: not retried" eval '! grep -q " 8$" "$FAKE_ROOT/ssh.log"'
rm -f "$FAKE_ROOT/w1.locked" "$FAKE_ROOT/ssh.log"; "$SK" check w1 > /dev/null

# v1.3.5 T77 (AC84, AC93; TRD U97, U105, U106): run over vpn. Sparse files (mkfile -n) give exact sizes; the worker
# alias w1vpn is its own folder under $FAKE_ROOT; rsync.log shows what was sent ("w1vpn:" = to the worker).
VD="$D/vp"; mkdir -p "$VD"; C77="$T/c77.json"
jq '.queue.waitMinutes = 0 | del(.forwardPorts) | .workers = [{name: "w1", lan: "w1", vpn: "w1vpn", maxJobs: 1, tags: ["big"]}]' "$SIDEKICK_HOME/config.json" > "$C77"
v7() { (cd "$VD" && SIDEKICK_CONFIG="$C77" "$SK" "$@"); }
mb() { rm -rf "$VD"/*; mkfile -n "${1}m" "$VD/f"; [ -z "${2:-}" ] || { mkdir -p "$VD/node_modules"; mkfile -n "${2}m" "$VD/node_modules/m"; }; : > "$FAKE_ROOT/rsync.log"; }
sentw() { grep -c "${1:-w1vpn}:" "$FAKE_ROOT/rsync.log"; }
touch "$FAKE_ROOT/w1.down"
mb 49; v7 run true 2> "$T/v.err"
t "AC84 vpn, 49 MB after exclude: sent to the worker" eval '[ "$(field "$(starts)" machine)" = w1 ] && [ "$(field "$(starts)" path)" = vpn ] && [ "$(sentw)" -ge 1 ] && [ ! -s "$T/v.err" ]'
mb 50; v7 run true 2> "$T/v.err"
t "AC84 vpn, 50 MB: host, pick vpn-large, fallback, one line with size and limit, nothing sent, slot free" eval '[ "$(field "$(starts)" pick)" = vpn-large ] && [ "$(field "$(starts)" fallback)" = true ] && [ "$(wc -l < "$T/v.err" | tr -d " ")" = 1 ] && grep -q "50 MB to send over vpn (limit 50 MB, run.vpnMaxMB)" "$T/v.err" && [ "$(sentw)" = 0 ] && [ -z "$(ls -A "$SIDEKICK_HOME/state/lock")" ]'
touch "$FAKE_ROOT/rsync.v3"; mb 50; v7 run true 2> /dev/null; t "AC84 rsync 3.x stats line (4,096,000 bytes) read too" [ "$(field "$(starts)" pick)" = vpn-large ]
mb 49; v7 run true 2> /dev/null; rm -f "$FAKE_ROOT/rsync.v3"; t "AC84 rsync 3.x, 49 MB: sent" [ "$(field "$(starts)" machine)" = w1 ]
mb 40 20; v7 run true 2> /dev/null; t "AC84 60 MB with 20 MB in node_modules: sent" [ "$(field "$(starts)" machine)" = w1 ]
mb 60; v7 run --on w1 true 2> "$T/v.err"; t "AC84 K32 --on a vpn worker, 60 MB: host with the same line (Q60)" eval '[ "$(field "$(starts)" pick)" = vpn-large ] && grep -q run.vpnMaxMB "$T/v.err"'
mb 60; v7 run --tag big true 2> /dev/null; t "AC84 K32 --tag, 60 MB over vpn: host (Q60)" [ "$(field "$(starts)" pick)" = vpn-large ]
jq '.run.vpnMaxMB = 100' "$C77" > "$T/c77b.json"; mb 60; (cd "$VD" && SIDEKICK_CONFIG="$T/c77b.json" "$SK" run true 2> /dev/null)
t "AC84 run.vpnMaxMB 100: 60 MB sent" [ "$(field "$(starts)" machine)" = w1 ]
jq '.run.vpnMaxMB = 0' "$C77" > "$T/c77z.json"; mb 60; (cd "$VD" && SIDEKICK_CONFIG="$T/c77z.json" "$SK" run true 2> /dev/null)
t "AC84 run.vpnMaxMB 0: no size limit, nothing measured" eval '[ "$(field "$(starts)" machine)" = w1 ] && ! grep -q -- --dry-run "$FAKE_ROOT/rsync.log"'
for bad in 102401 -1 '"50"' 1.5; do jq ".run.vpnMaxMB = $bad" "$C77" | SIDEKICK_CONFIG="$T/c77x.json" "$SK" config set > /dev/null 2>&1; rc=$?; t "AC84 config set rejects run.vpnMaxMB $bad" [ $rc = 2 ]; done
rm -f "$FAKE_ROOT/w1.down"; mb 60; v7 run true 2> /dev/null
t "AC84 lan path, 60 MB: sent, not measured" eval '[ "$(field "$(starts)" path)" = lan ] && ! grep -q -- --dry-run "$FAKE_ROOT/rsync.log"'
# K32 Q64: the other candidate that is not vpn goes first; w1 picked first by load
jq '.workers = [{name: "w1", lan: "w1", vpn: "w1vpn", maxJobs: 1}, {name: "w2", lan: "w2", maxJobs: 1}]' "$C77" > "$T/c77w.json"
echo 0.5 > "$FAKE_ROOT/w1vpn.load"; echo 5.0 > "$FAKE_ROOT/w2.load"; touch "$FAKE_ROOT/w1.down"
mb 60; (cd "$VD" && SIDEKICK_CONFIG="$T/c77w.json" "$SK" run true 2> "$T/v.err")
t "AC84 K32 two workers, vpn one first: 60 MB goes to the lan worker, no line (Q64)" eval '[ "$(field "$(starts)" machine)" = w2 ] && [ "$(field "$(starts)" pick)" != vpn-large ] && [ ! -s "$T/v.err" ] && [ "$(grep -c -- --dry-run "$FAKE_ROOT/rsync.log")" = 1 ]'
touch "$FAKE_ROOT/w2.down"; mb 60; (cd "$VD" && SIDEKICK_CONFIG="$T/c77w.json" "$SK" run true 2> "$T/v.err")
t "AC84 K32 the lan worker off: host, vpn-large, one line" eval '[ "$(field "$(starts)" pick)" = vpn-large ] && [ "$(wc -l < "$T/v.err" | tr -d " ")" = 1 ]'
rm -f "$FAKE_ROOT/w2.down" "$FAKE_ROOT"/*.load
# U97: every candidate the run would wait for is on vpn and the folder is big: host at once, no queue
jq '.queue.waitMinutes = 5' "$C77" > "$T/c77q.json"; sleep 300 & VP=$!
cq=$(SIDEKICK_CONFIG="$T/c77q.json" "$SK" claim w1 --label hold --pid $VP); mb 60
(cd "$VD" && SIDEKICK_CONFIG="$T/c77q.json" SIDEKICK_QUEUE_POLL=0.2 perl -e 'alarm 20; exec @ARGV' "$SK" run true 2> /dev/null); rc=$?
t "U97 only vpn candidates, full, big folder: host at once (no queue)" eval '[ $rc = 0 ] && [ "$(field "$(starts)" pick)" = vpn-large ]'
SIDEKICK_CONFIG="$T/c77q.json" "$SK" release "$cq" > /dev/null; kill $VP 2>/dev/null; wait $VP 2>/dev/null
# AC93 (Q62): the send over vpn is capped at 120 s; the fake timeout stops it at once (exit 124)
printf '#!/bin/bash\necho "$*" >> "%s/to.log"\nexit 124\n' "$FAKE_ROOT" > "$T/to124"; chmod +x "$T/to124"; rm -f "$FAKE_ROOT/to.log"
mb 1; (cd "$VD" && SIDEKICK_CONFIG="$C77" SIDEKICK_TIMEOUT="$T/to124" "$SK" run true 2> "$T/v.err")
t "AC93 send cut at 120 s: host, vpn-slow, fallback, one line with 120, slot free, folder cleaned" eval '[ "$(field "$(starts)" pick)" = vpn-slow ] && [ "$(field "$(starts)" fallback)" = true ] && [ "$(wc -l < "$T/v.err" | tr -d " ")" = 1 ] && grep -q "120 s" "$T/v.err" && grep -q "^120 rsync" "$FAKE_ROOT/to.log" && [ -z "$(ls -A "$SIDEKICK_HOME/state/lock")" ] && [ -z "$(ls -A "$FAKE_ROOT"/w1vpn/.sidekick/work/vp-* 2>/dev/null)" ]'
touch "$FAKE_ROOT/rsync.partial"; mb 1; v7 run true 2> /dev/null; rm -f "$FAKE_ROOT/rsync.partial"
t "AC93 a send that fails by itself: sync-failed as before" [ "$(field "$(starts)" pick)" = sync-failed ]
rm -f "$FAKE_ROOT/to.log"; mb 1; (cd "$VD" && SIDEKICK_CONFIG="$T/c77z.json" SIDEKICK_TIMEOUT="$T/to124" "$SK" run true 2> /dev/null)
t "Q66 (owner, task 05-12) run.vpnMaxMB 0: no time cap either" eval '[ "$(field "$(starts)" machine)" = w1 ] && [ ! -e "$FAKE_ROOT/to.log" ]'
rm -f "$FAKE_ROOT/w1.down"; mb 1; (cd "$VD" && SIDEKICK_CONFIG="$C77" SIDEKICK_TIMEOUT="$T/to124" "$SK" run true 2> /dev/null)
t "AC93 lan path: send not capped" eval '[ "$(field "$(starts)" path)" = lan ] && [ ! -e "$FAKE_ROOT/to.log" ]'
rm -rf "$VD" "$FAKE_ROOT/w1vpn" "$FAKE_ROOT/rsync.log"; "$SK" check w1 > /dev/null

# v1.3.5 T78 (AC85; TRD U98, K32 Q61 Q65): the worker's run folder after a run that did not end normally.
# C78: one worker w1 on lan; the run folder of $D/wk on w1 is $FAKE_ROOT/w1/.sidekick/work/wk-<hash>.
WD="$D/wk"; mkdir -p "$WD"; C78="$T/c78.json"
jq '.queue.waitMinutes = 0 | del(.forwardPorts) | .workers = [{name: "w1", lan: "w1", maxJobs: 1}]' "$SIDEKICK_HOME/config.json" > "$C78"
k8() { (cd "$WD" && SIDEKICK_CONFIG="$C78" "$SK" "$@"); }
wf() { echo "$FAKE_ROOT/w1/.sidekick/work/wk-$(md5 -q -s "$WD" | cut -c1-8)"; }
reset8() { rm -rf "$WD"/* "$(wf)" "$FAKE_ROOT/w1/.sidekick/work/wk-"*.pid; echo in > "$WD/in.txt"; mkdir -p "$(wf)/node_modules"; touch "$(wf)/node_modules/kept"; }
reset8; touch "$FAKE_ROOT/rsync.partial"; k8 run true 2> /dev/null; rm -f "$FAKE_ROOT/rsync.partial"
t "AC85 (a) send fails after a partial copy: copy removed, job on the host (sync-failed)" eval '[ "$(field "$(starts)" pick)" = sync-failed ] && [ ! -e "$(wf)/in.txt" ]'
t "AC85 (e) K32 Q61 after (a): the syncExclude name is still there, nothing else" [ "$(ls -A "$(wf)" 2>/dev/null)" = node_modules ]
reset8; cd "$WD"; SIDEKICK_CONFIG="$C78" "$SK" run sh -c 'echo part > part.txt; sleep 30; echo late > late.txt' > /dev/null 2>&1 & RP=$!; cd "$D/proj"
for _ in $(seq 100); do [ -e "$(wf)/part.txt" ] && break; sleep 0.1; done; kill -TERM $RP; wait $RP; rc=$?
t "AC85 (b) TERM while the job runs: exit 130, status interrupted" eval '[ $rc = 130 ] && [ "$(field "$(last)" status)" = interrupted ]'
sleep 1; t "AC85 (b) the job's process on the worker is stopped" eval '! pgrep -f "echo late > late.txt" > /dev/null && [ ! -e "$(wf)/late.txt" ]'
t "AC85 (b) K32 Q65 partial result pulled back to the host" [ "$(cat "$WD/part.txt" 2>/dev/null)" = part ]
t "AC85 (b)(e) folder cleaned: only the syncExclude name, no pid file" eval '[ "$(ls -A "$(wf)")" = node_modules ] && ! ls "$FAKE_ROOT"/w1/.sidekick/work/*.pid > /dev/null 2>&1'
reset8; touch "$FAKE_ROOT/rsync.down-after"; k8 run true 2> /dev/null; rm -f "$FAKE_ROOT/rsync.down-after"
t "AC85 (c) worker gone while the folder must go: line in state/cleanup/w1" eval 'grep -qx ".sidekick/work/$(basename "$(wf)")" "$SIDEKICK_HOME/state/cleanup/w1" && [ -e "$(wf)/in.txt" ]'
echo '../../etc' >> "$SIDEKICK_HOME/state/cleanup/w1"; rm -f "$FAKE_ROOT/w1.down"; SIDEKICK_CONFIG="$C78" "$SK" status --json > /dev/null
t "AC85 (c) next contact: cleaned the same way (name kept), bad lines dropped, file emptied" eval '[ "$(ls -A "$(wf)")" = node_modules ] && [ ! -s "$SIDEKICK_HOME/state/cleanup/w1" ]'
reset8; mkdir -p "$WD/sub"; k8 run sh -c 'echo r > r.txt; chmod 000 sub 2>/dev/null; rm -rf sub; mkdir sub; echo x > sub/x; chmod 000 sub' > /dev/null 2> "$T/pf.err"
chmod -R 755 "$(wf)/sub" "$WD/sub" 2>/dev/null
t "AC85 (d) pull fails: folder kept, status pull-failed, message names where" eval '[ "$(field "$(last)" status)" = pull-failed ] && [ -e "$(wf)/r.txt" ] && grep -q "still on w1:~/.sidekick/work/" "$T/pf.err"'
rm -rf "$WD" "$(wf)"

[ $fail = 0 ] && echo "all tests passed" || echo "SOME TESTS FAILED"
exit $fail
