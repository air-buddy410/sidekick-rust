#!/bin/bash
# v1.4 tests (PRD §43.6 AC95-AC106), same fakes as cli.sh but a fresh home so it runs alone in seconds.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
SK="$HERE/../sidekick"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
export SIDEKICK_HOME="$T/home" FAKE_ROOT="$T/remote" FAKE_TG="$T/tg" PATH="$HERE/fake-bin:$PATH"
export SIDEKICK_QUOTA_API_CODEX=https://codex.invalid SIDEKICK_QUOTA_API_CLAUDE=https://claude.invalid SIDEKICK_QUOTA_API_OPENROUTER=https://openrouter.invalid
export SIDEKICK_APP="$T/noapp/Sidekick.app" SIDEKICK_APP_REMOTE=Applications HOME="$T/userhome"
mkdir -p "$SIDEKICK_HOME/state/health" "$FAKE_ROOT" "$FAKE_TG" "$T/data/proj" "$HOME"
date -v+10y +%s > "$SIDEKICK_HOME/state/health/at"
D=$(cd "$T/data" && pwd -P)
J="$SIDEKICK_HOME/state/jobs.jsonl"
cat > "$SIDEKICK_HOME/config.json" <<EOF
{"version":1,"role":"host","dataRoot":"$D","pollSeconds":30,"queue":{"waitMinutes":0},"quota":{"auto":false},
 "update":{"auto":false,"syncWorkers":false},
 "workers":[{"name":"w1","kind":"MacBook Air","lan":"w1","maxJobs":1},{"name":"w2","kind":"Mac mini","lan":"w2","maxJobs":2}]}
EOF
fail=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; fail=1; fi; }
cd "$D/proj"

# --- T91 AC95 (U110, U111): machines[] in board --json
b=$("$SK" board --json 2>/dev/null)
t "AC95 machines[]: host first, then workers in config order" [ "$(jq -c '[.machines[] | [.name, .role]]' <<< "$b")" = '[["host","host"],["w1","worker"],["w2","worker"]]' ]
t "AC95 idle worker: load/cpuPct/memFreePct present, running 0, maxJobs, jobs []" \
  [ "$(jq -c '.machines[2] | [(.load | numbers | . >= 0), has("cpuPct"), has("memFreePct"), .running, .maxJobs, .jobs, .up]' <<< "$b")" = '[true,true,true,0,2,[],"up"]' ]
t "D-40a role line data: latencyMs/iface/since on every machine (null on the host)" \
  [ "$(jq -c '([.machines[] | has("latencyMs") and has("iface") and has("since")] | all), (.machines[0] | [.latencyMs, .iface, .since])' <<< "$b" | tr -d '\n')" = 'true[null,null,null]' ]
t "AC95 machinesAt is the status ts; workers[] still written" eval '[ -n "$(jq -r ".machinesAt // empty" <<< "$b")" ] && [ "$(jq ".workers | length" <<< "$b")" = 2 ]'
t "BSD 12.2 board --json: host heavy [] (only watch fills it)" [ "$(jq -c '.machines[0].heavy' <<< "$b")" = '[]' ]
"$SK" run --label render sh -c 'sleep 3' > /dev/null 2>&1 & RP=$!
for _ in $(seq 50); do ls "$SIDEKICK_HOME/state/running/"* > /dev/null 2>&1 && break; sleep 0.1; done
b=$("$SK" board --json 2>/dev/null)
t "AC95 a labelled job on a worker shows in that worker's jobs" [ "$(jq -c '[.machines[] | select(.jobs != []) | [.name, .jobs[0].label, .jobs[0].kind, (.jobs[0].since | length > 0)]]' <<< "$b")" = '[["w1","render","run",true]]' ]
wait $RP
"$SK" switch w1 off > /dev/null
b=$("$SK" board --json 2>/dev/null)
t "AC95 worker switched off stays, up off" [ "$(jq -c '.machines[1] | [.name, .up, .load]' <<< "$b")" = '["w1","off",null]' ]
"$SK" switch w1 on > /dev/null

# --- T91 AC96 groundwork (U112): watch rewrites board.json at once when the machine summary changes, not after 60 s.
BJ="$SIDEKICK_HOME/state/board.json"
"$SK" watch --once > /dev/null 2>&1
t "U112 watch writes machines[] into board.json" [ "$(jq '.machines | length' "$BJ" 2>/dev/null)" = 3 ]
"$SK" switch w2 off > /dev/null; "$SK" watch --once > /dev/null 2>&1
t "U112 a worker going off is written within the same minute" [ "$(jq -r '.machines[2].up' "$BJ")" = off ]
m0=$(stat -f %m "$BJ"); touch -t 202001010000 "$BJ"; cp "$BJ" "$T/bj0"; touch -t 202001010000 "$T/bj0"; touch -r "$T/bj0" "$BJ"
"$SK" watch --once > /dev/null 2>&1   # 20 s passed (mtime 2020): the periodic write still happens
t "U112 periodic 20 s write kept" [ "$(stat -f %m "$BJ")" -gt "$(stat -f %m "$T/bj0")" ]
touch -t "$(date -v-10S +%Y%m%d%H%M.%S)" "$BJ"; m1=$(stat -f %m "$BJ")
"$SK" watch --once > /dev/null 2>&1   # nothing changed, 10 s old: left alone
t "U112 no change within 60 s: board.json not rewritten" [ "$(stat -f %m "$BJ")" = "$m1" ]
"$SK" switch w2 on > /dev/null

# --- T98 AC105 AC106 (U122-U124): heavy work on the host. A fake ps answers the one ps call from $T/ps (and logs it);
# SIDEKICK_HEAVY_NOW fakes the clock so 5 minutes of 30 s samples take no real time.
PSF="$T/ps" PSL="$T/ps.log"; export PSF PSL
ps() { if [ "$*" = "-Ao uid=,pid=,ppid=,pgid=,%cpu=,comm=" ]; then echo x >> "$PSL"; cat "$PSF" 2>/dev/null; else command ps "$@"; fi; }
export -f ps
U=$(id -u) HB="$SIDEKICK_HOME/state/heavy.jsonl"
# one group 4122 (node 120% + its child 80%), another account's 9000 at 300%, a small group, an excluded name
cat > "$PSF" <<EOF
$U 4122 1 4122 120.0 /opt/homebrew/bin/node
$U 4123 4122 4122 80.0 /usr/bin/esbuild --serve
0 9000 1 9000 300.0 /usr/sbin/WindowServer
$U 5000 1 5000 20.0 /bin/zsh
$U 6000 1 6000 250.0 /Applications/Sky Light.app/Contents/MacOS/skylight
EOF
jq '.heavy = {cpuPct: 100, minutes: 5, exclude: ["skylight"]}' "$SIDEKICK_HOME/config.json" > "$T/ch.json"
skc() { SIDEKICK_CONFIG="$T/ch.json" "$SK" "$@"; }
hw() { SIDEKICK_HEAVY_NOW=$1 skc watch --once > /dev/null 2>&1; }
T0=1800000000
for k in $(seq 0 9); do hw $((T0 + k * 30)); done   # 4.5 minutes of samples: not yet
t "AC105 under heavy.minutes: no heavy[] yet" [ "$(jq -c '.machines[0].heavy' "$BJ")" = '[]' ]
hw $((T0 + 300))
t "AC105 5 min at >=100%: heavy[] has name/cpuPct/since/pgid, no path, no args" \
  [ "$(jq -c '.machines[0].heavy | map([.name, .cpuPct, .pgid, (.since | length > 0)])' "$BJ")" = '[["node",200,4122,true]]' ]
t "AC105 other account, small group and heavy.exclude name left out" [ "$(jq -c '[.machines[0].heavy[].pgid]' "$BJ")" = '[4122]' ]
sed -i '' 's/ 120.0 / 10.0 /; s/ 80.0 / 10.0 /' "$PSF"
hw $((T0 + 330))
t "AC105 one low sample keeps the mark" [ "$(jq '.machines[0].heavy | length' "$BJ")" = 1 ]
hw $((T0 + 360))
t "AC105 two low samples: mark gone, one interval in heavy.jsonl ending at the last high sample" \
  [ "$(jq -c '[.name, .seconds, .pgid, .pid, .uid == '"$U"', (.since | length > 0), (.until | length > 0)]' "$HB" 2>/dev/null)" = "[\"node\",300,4122,4122,true,true,true]" ]
t "AC105 heavy[] empty again" [ "$(jq -c '.machines[0].heavy' "$BJ")" = '[]' ]
# a gap longer than two cycles breaks the run
sed -i '' 's/ 10.0 / 120.0 /' "$PSF"; rm -rf "$SIDEKICK_HOME/state/heavy"
for k in 0 1 2 3 4; do hw $((T0 + 1000 + k * 30)); done; for k in 0 1 2 3 4 5; do hw $((T0 + 1400 + k * 30)); done
t "AC105 a gap breaks the count (two runs of 2-2.5 min are not 5 min)" [ "$(jq -c '.machines[0].heavy' "$BJ")" = '[]' ]
# PID/PGID reused by another program: a new interval, not one long one
rm -rf "$SIDEKICK_HOME/state/heavy"
for k in $(seq 0 10); do hw $((T0 + 2000 + k * 30)); done
sed -i '' 's#/opt/homebrew/bin/node#/usr/local/bin/ffmpeg#' "$PSF"
hw $((T0 + 2330))
t "AC105 reused pgid with another leader: old interval closed, new one not yet heavy" \
  eval '[ "$(tail -1 "$HB" | jq -r .name)" = node ] && [ "$(jq -c ".machines[0].heavy" "$BJ")" = "[]" ]'
# a host job and its children are left out; an unrelated process in the same group still counts
rm -rf "$SIDEKICK_HOME/state/heavy"; : > "$HB"
sleep 300 & JP=$!
printf '{"id":"hj","machine":"host","pid":%s,"startedAt":"x"}' $JP > "$SIDEKICK_HOME/state/running/hj"
cat > "$PSF" <<EOF
$U $JP 1 777 50.0 /bin/sh
$U 7001 $JP 777 150.0 /usr/local/bin/ffmpeg
$U 7002 1 777 110.0 /usr/bin/python3
EOF
for k in $(seq 0 10); do hw $((T0 + 3000 + k * 30)); done
t "AC105 host job pid + child excluded, unrelated process in the same pgid counted" [ "$(jq -c '.machines[0].heavy | map([.pgid, .cpuPct])' "$BJ")" = '[[777,110]]' ]
kill $JP; wait $JP 2>/dev/null; rm -f "$SIDEKICK_HOME/state/running/hj"
# T99 T-53 finding: macOS ps shows one busy core as 95-99.7%, never 100; one full core still counts (10% margin)
rm -rf "$SIDEKICK_HOME/state/heavy"; printf '%s 8100 1 8100 95.7 /usr/bin/yes\n%s 8200 1 8200 89.0 /usr/bin/other\n' $U $U > "$PSF"
for k in $(seq 0 10); do hw $((T0 + 5000 + k * 30)); done
t "T-53 one busy core at 95.7% for 5 min is heavy; 89% is not" [ "$(jq -c '[.machines[0].heavy[].pgid]' "$BJ")" = '[8100]' ]
# AC106: heavy.minutes 0 = ps never called, heavy[] empty
jq '.heavy.minutes = 0' "$T/ch.json" > "$T/ch0.json"; : > "$PSL"
SIDEKICK_CONFIG="$T/ch0.json" SIDEKICK_HEAVY_NOW=$((T0 + 4000)) "$SK" watch --once > /dev/null 2>&1
t "AC106 heavy.minutes 0: no ps call, heavy[] empty" eval '[ ! -s "$PSL" ] && [ "$(jq -c ".machines[0].heavy" "$BJ")" = "[]" ]'
for bad in '.heavy.cpuPct = 5' '.heavy.cpuPct = 4000' '.heavy.minutes = -1' '.heavy.minutes = 2000' '.heavy.exclude = "node"' '.heavy.exclude = ["a/b"]' '.board.toWorkers = "yes"'; do
  jq "$bad" "$T/ch.json" | SIDEKICK_CONFIG="$T/cset.json" "$SK" config set > /dev/null 2>&1; rc=$?
  t "AC106 config set rejects $bad (exit 2)" [ $rc = 2 ]
done
unset -f ps

# --- T93 AC99 (U113): the filtered board copy for workers rides the status ssh. Fake ssh: worker home = $FAKE_ROOT/<w>.
WB="$FAKE_ROOT/w1/.sidekick/board.json"
jq '.cards = [{id: "a:1", source: "a", agent: "x", title: "Fix login", state: "decide", ask: "SECRET QUESTION",
      actions: ["answer"], chat: "c", open: ["x"], since: "2026-12-07T10:00:00+08:00"},
    {id: "a:2", source: "a", agent: "y", title: "Render", state: "working", since: "2026-12-07T10:00:00+08:00"}]
  | .usage = {rows: 1} | .quota = {codex: 1}' "$BJ" > "$T/b.json" && cp "$T/b.json" "$BJ"
"$SK" watch --once > /dev/null 2>&1; "$SK" status --json > /dev/null
t "AC99 worker got board.json: cards kept, no ask/actions/chat/open/quota/usage, readOnly" \
  [ "$(jq -c '[(.cards | length), ([.cards[] | keys[]] | map(select(IN("ask","actions","chat","open"))) | length), has("quota"), has("usage"), .readOnly, (.machines | length)]' "$WB" 2>/dev/null)" = '[2,0,false,false,true,3]' ]
t "AC99 copy mode 600 in a 700 folder, no temp file left" \
  eval '[ "$(stat -f %Lp "$WB")" = 600 ] && [ "$(stat -f %Lp "$(dirname "$WB")")" = 700 ] && [ -z "$(ls "$(dirname "$WB")" | grep tmp)" ]'
t "AC99 host keeps state/board-worker.json (600) and a sent mark per worker" \
  eval '[ "$(stat -f %Lp "$SIDEKICK_HOME/state/board-worker.json")" = 600 ] && [ -f "$SIDEKICK_HOME/state/board-sent/w1" ]'
grep -q SECRET "$WB" "$SIDEKICK_HOME/state/board-worker.json"; t "AC99 question text never reaches the copy" [ $? != 0 ]
# B (allow-list): every leak category on every level, plus fields nobody has named yet, must stay on the host.
jq '.cards[0] += {answered: false, stale: true, newCardField: "LEAK-NEW"} | .usage = {since: "s", rows: [{provider: "9router", model: "m"}]}
  | .quota = {claude: {five_hour: 50}} | .hermes = true | .router = "9router LEAK" | .newTop = "LEAK-NEW"
  | .host += {newHostField: "LEAK-NEW"} | .sources[0] += {newSrcField: "LEAK-NEW"}
  | .machines[0] += {quota: 1, newMachineField: "LEAK-NEW"} | .machines[0].heavy = [{name: "node", cpuPct: 180, since: "s", pgid: 7, ask: "LEAK-NEW"}]
  | .machines[1].jobs = [{id: "j1", label: "render", cmd: "ffmpeg", since: "s", kind: "run", auto: true, actions: ["x"]}]' "$T/b.json" > "$BJ"
"$SK" watch --once > /dev/null 2>&1; rm -rf "$SIDEKICK_HOME/state/board-sent"; "$SK" status --json > /dev/null
t "B worker copy: no question, actions, quota, 9router or unnamed field anywhere (any depth)" \
  [ "$(jq -c '[paths | map(strings) | .[] | select(IN("ask","actions","answered","stale","chat","open","quota","usage","hermes","router") or startswith("new"))] | unique' "$WB")" = '[]' ]
t "B worker copy: no question text, 9router or new-field value" eval '! grep -qiE "SECRET|9router|LEAK" "$WB" "$SIDEKICK_HOME/state/board-worker.json"'
t "B machine data copied whole: machines[] equals the host board minus unnamed fields" \
  [ "$(jq -c '.machines | map(del(.quota, .newMachineField) | .heavy |= map(del(.ask)) | .jobs |= map(del(.actions)))' "$BJ")" = "$(jq -c .machines "$WB")" ]
t "B machine fields kept: load/cpuPct/memFreePct/slots, jobs[] with auto, heavy[], machinesAt" \
  [ "$(jq -c '[.machinesAt != null, (.machines[0] | has("load") and has("cpuPct") and has("memFreePct") and has("running") and has("maxJobs")), .machines[0].heavy[0].cpuPct, .machines[1].jobs[0].auto, (.cards[0] | keys)]' "$WB")" = '[true,true,180,true,["agent","id","since","source","state","title"]]' ]
cp "$T/b.json" "$BJ"; "$SK" watch --once > /dev/null 2>&1; rm -rf "$SIDEKICK_HOME/state/board-sent"; "$SK" status --json > /dev/null
echo '{"bogus":1}' > "$WB"; "$SK" status --json > /dev/null
t "U113 not resent while unchanged (sent mark newer than the copy)" [ "$(cat "$WB")" = '{"bogus":1}' ]
# truncation: 600 cards -> 512 at most, truncated true; machines and queue whole
jq '.cards = [range(600) | {id: "z:\(.)", source: "z", title: ("t\(.)"), state: "working", since: "2026-12-07T10:00:00+08:00"}]' "$T/b.json" > "$BJ"
"$SK" watch --once > /dev/null 2>&1; "$SK" status --json > /dev/null
t "U113 more than 512 cards: 512 kept in board order, truncated true, machines whole" \
  [ "$(jq -c '[(.cards | length), .cards[0].id, .truncated, (.machines | length)]' "$WB")" = '[512,"z:0",true,3]' ]
# byte cap: SIDEKICK_BOARD_MAXBYTES fakes a small ARG_MAX/4
jq '.cards = [range(50) | {id: "y:\(.)", source: "y", title: ("x" * 200), state: "working", since: "s"}]' "$T/b.json" > "$BJ"
SIDEKICK_BOARD_MAXBYTES=6000 "$SK" watch --once > /dev/null 2>&1; "$SK" status --json > /dev/null
t "U113 byte cap: cut from the end until it fits, truncated true" \
  eval 'n=$(jq ".cards | length" "$WB"); [ "$n" -gt 0 ] && [ "$n" -lt 50 ] && [ "$(jq .truncated "$WB")" = true ] && [ "$(LC_ALL=C wc -c < "$WB")" -le 6000 ]'
# off: host drops its copy and marks, and the worker copy is removed at the next contact
jq '.board.toWorkers = false' "$SIDEKICK_HOME/config.json" > "$T/cw.json"
SIDEKICK_CONFIG="$T/cw.json" "$SK" watch --once > /dev/null 2>&1; SIDEKICK_CONFIG="$T/cw.json" "$SK" status --json > /dev/null
t "U113 board.toWorkers false: worker copy and host copy/marks removed" \
  eval '[ ! -e "$WB" ] && [ ! -e "$SIDEKICK_HOME/state/board-worker.json" ] && [ -z "$(ls "$SIDEKICK_HOME/state/board-sent" 2>/dev/null)" ]'
cp "$T/b.json" "$BJ"

# --- T97 AC101-AC104 (U118-U121): auto on/off/status, shims, run --auto. Made-up "real" programs in $T/bin log each
# call to $RANLOG ("<name> <args> @<dir> job=<SIDEKICK_JOB>"). perl setsid drops the controlling terminal (U118).
mkdir -p "$T/bin"; RANLOG="$T/ran"; export RANLOG
for p in npm npx ffmpeg blender; do printf '#!/bin/sh\necho "%s $* @$(pwd -P) job=${SIDEKICK_JOB:-}" >> "$RANLOG"\nexit ${FAKE_RC:-0}\n' "$p" > "$T/bin/$p"; chmod +x "$T/bin/$p"; done
mkdir -p "$FAKE_ROOT/w1/.local/bin"; cp "$T/bin/"* "$FAKE_ROOT/w1/.local/bin/"   # the worker runs its own copies
SH="$HOME/.sidekick/shims"; P0="$PATH"; export PATH="$SH:$T/bin:$P0"
nt() { perl -MPOSIX -e 'POSIX::setsid(); exec @ARGV' "$@" < /dev/null; }
ran() { tail -1 "$RANLOG" 2>/dev/null; }
autos() { grep '"event":"start"' "$J" | grep -c '"auto":true'; }
t "AC104 before auto on: no shim folder" [ ! -e "$SH" ]
t "K36 Q68 default off: status enabled false, ffmpeg runs here, no job line" \
  eval '[ "$("$SK" auto status --json | jq .enabled)" = false ] && nt ffmpeg pre > /dev/null 2>&1 && [ "$(autos)" = 0 ] && ran | grep -q "^ffmpeg pre @$D/proj job=$"'
jq '.workers = [{name: "w1", lan: "w1", maxJobs: 1}]' "$SIDEKICK_HOME/config.json" > "$T/ca.json"
export SIDEKICK_CONFIG="$T/ca.json"
out=$("$SK" auto on 2>&1); rc=$?
t "AC101 auto on: exit 0, prints the shim folder and the PATH line" eval '[ $rc = 0 ] && grep -qF "$SH" <<< "$out" && grep -q "PATH=" <<< "$out"'
t "U118 auto on: shims for npx ffmpeg blender (not npm), 755 in a 700 folder, .on last" \
  eval '[ "$(ls "$SH")" = "$(printf "blender\nffmpeg\nnpx")" ] && [ "$(stat -f %Lp "$SH/npx")" = 755 ] && [ "$(stat -f %Lp "$SH")" = 700 ] && [ -e "$SH/.on" ]'
t "U118 shim holds absolute paths, no eval, no sh -c" eval 'grep -qF "$T/bin/ffmpeg" "$SH/ffmpeg" && grep -qF "$(readlink -f "$SK")" "$SH/ffmpeg" && ! grep -qE "eval|sh -c" "$SH/ffmpeg"'
n=$(autos); nt ffmpeg -i in.mov out.mp4 > /dev/null 2>&1; rc=$?
t "AC101 default pattern ffmpeg: one run job auto true on w1" eval '[ $rc = 0 ] && [ "$(autos)" = $((n + 1)) ] && ran | grep -q "/remote/w1/" && ran | grep -q "job=[0-9a-f]"'
nt npx remotion render x > /dev/null 2>&1
t "AC101 default pattern npx remotion render sent" eval '[ "$(autos)" = $((n + 2)) ] && ran | grep -q "^npx remotion render x @.*/remote/w1/"'
nt npx hyperframes render > /dev/null 2>&1; nt blender -b scene.blend -a > /dev/null 2>&1
t "K36 Q70 default patterns npx hyperframes render and blender -b sent" eval '[ "$(autos)" = $((n + 4)) ] && ran | grep -q "^blender -b scene.blend -a @.*/remote/w1/"'
nt blender scene.blend > /dev/null 2>&1
t "K36 Q70 blender without -b (window): local" eval '[ "$(autos)" = $((n + 4)) ] && ran | grep -q "^blender scene.blend @$D/proj job=$"'
n=$((n + 2))
nt npx eslint . > /dev/null 2>&1; nt npm test > /dev/null 2>&1
t "AC101 npx eslint (outside the pattern) and npm test (no shim yet): local, no job line" eval '[ "$(autos)" = $((n + 2)) ] && ran | grep -q "^npm test @$D/proj job=$"'
jq --arg p "$D/proj" '.auto.projects = {($p): ["npm test", "npm run build:*"]}' "$T/ca.json" > "$T/ca2.json" && mv "$T/ca2.json" "$T/ca.json"
"$SK" auto on > /dev/null 2>&1; nt npm test > /dev/null 2>&1
t "AC101 auto.projects npm test in this project: sent, auto true, machine w1" \
  eval '[ "$(autos)" = $((n + 3)) ] && [ "$(grep "\"event\":\"start\"" "$J" | tail -1 | jq -r "[.machine, .auto, .kind] | map(tostring) | join(\" \")")" = "w1 true run" ]'
nt npm run build:prod > /dev/null 2>&1
t "U118 word-end wildcard build:* matches build:prod" [ "$(autos)" = $((n + 4)) ]
mkdir -p "$D/other"; (cd "$D/other" && nt npm test > /dev/null 2>&1)
t "AC101 another project: npm test stays local" eval '[ "$(autos)" = $((n + 4)) ] && ran | grep -q "@$D/other job=$"'
(cd "$D/other" && nt npm run build:prod > /dev/null 2>&1)
t "K36 build outside auto.projects: local" eval '[ "$(autos)" = $((n + 4)) ] && ran | grep -q "^npm run build:prod @$D/other job=$"'
# AC102: the local exceptions run the real program in place, no job line, exit code passed through
(cd /tmp && FAKE_RC=7 nt ffmpeg -y x > /dev/null 2>&1); rc=$?
t "AC102 outside dataRoot: real program here, exit 7 passed, no line" eval '[ $rc = 7 ] && [ "$(autos)" = $((n + 4)) ] && ran | grep -q "@/private/tmp job=$"'
SIDEKICK_AUTO=0 nt ffmpeg a > /dev/null 2>&1; t "AC102 SIDEKICK_AUTO=0: local" eval '[ "$(autos)" = $((n + 4)) ] && ran | grep -q "@$D/proj job=$"'
SIDEKICK_JOB=abc nt ffmpeg a > /dev/null 2>&1; t "AC102 inside a job (SIDEKICK_JOB): local" [ "$(autos)" = $((n + 4)) ]
touch .sidekick-local; FAKE_RC=3 nt ffmpeg a > /dev/null 2>&1; rc=$?; rm -f .sidekick-local
t "AC102 .sidekick-local: local, the program's own exit 3 passed through" eval '[ $rc = 3 ] && [ "$(autos)" = $((n + 4)) ]'
nt npm install > /dev/null 2>&1; t "AC102 npm install (outside the pattern): local" [ "$(autos)" = $((n + 4)) ]
script -q /dev/null ffmpeg tty > /dev/null 2>&1 < /dev/null; t "U118 a terminal on stdio: local" [ "$(autos)" = $((n + 4)) ]
"$SK" switch w1 off > /dev/null; nt ffmpeg off > /dev/null 2>&1; "$SK" switch w1 on > /dev/null
t "AC102 every worker off: host, fallback true, auto true" \
  [ "$(grep '"event":"start"' "$J" | tail -1 | jq -c '[.machine, .fallback, .auto, .pick]')" = '["host",true,true,"all-off"]' ]
# full slot + queue.waitMinutes 0: exit 4, nothing run, no start line (not the host, unlike a typed run)
sleep 60 & HP=$!; h=$("$SK" claim w1 --label hold --pid $HP); m=$(wc -l < "$J"); : > "$RANLOG"
nt ffmpeg busy > /dev/null 2> "$T/a.err"; rc=$?
t "AC102 slot full, queue 0: exit 4, queue disabled, not run, no start line" \
  eval '[ $rc = 4 ] && grep -q "queue disabled" "$T/a.err" && [ ! -s "$RANLOG" ] && ! tail -n +$((m + 1)) "$J" | grep -q "\"event\":\"start\""'
jq '.queue.waitMinutes = 1' "$T/ca.json" > "$T/cq.json"; export SIDEKICK_QUEUE_POLL=0.2
(SIDEKICK_CONFIG="$T/cq.json" nt ffmpeg queued > /dev/null 2>&1; echo $? > "$T/q.rc") &
for _ in $(seq 50); do ls "$SIDEKICK_HOME/state/queue" | grep -q . && break; sleep 0.1; done
t "AC102 slot full: one ticket in state/queue, program not started yet" eval '[ "$(ls "$SIDEKICK_HOME/state/queue" | grep -vc tmp)" = 1 ] && [ ! -s "$RANLOG" ]'
"$SK" release "$h" > /dev/null; wait
t "AC102 slot freed: queued job starts on w1, auto true, pick not all-busy" \
  eval '[ "$(cat "$T/q.rc")" = 0 ] && ran | grep -q "ffmpeg queued @.*/remote/w1/" && [ "$(grep "\"event\":\"start\"" "$J" | tail -1 | jq -c "[.auto, .pick, (.queuedAt | length > 0)]")" = "[true,\"idle-load\",true]" ]'
sleep 60 & HP=$!; h=$("$SK" claim w1 --label hold --pid $HP); rm -f "$T/q.rc"
(SIDEKICK_CONFIG="$T/cq.json" nt ffmpeg late > /dev/null 2> "$T/late.err"; echo $? > "$T/q.rc") &
for _ in $(seq 50); do ls "$SIDEKICK_HOME/state/queue" | grep -q . && break; sleep 0.1; done
touch -t "$(date -v-2M +%Y%m%d%H%M)" "$SIDEKICK_HOME/state/queue"/*; for _ in $(seq 100); do [ -s "$T/q.rc" ] && break; sleep 0.2; done
t "AC102 wait limit: exit 4, queue expired, end expired, no start" \
  eval '[ "$(cat "$T/q.rc")" = 4 ] && grep -q "queue expired" "$T/late.err" && [ "$(grep "\"status\":\"expired\"" "$J" | tail -1 | jq -r .cmd)" = "ffmpeg late" ] && ! grep "\"event\":\"start\"" "$J" | grep -q "ffmpeg late"'
"$SK" release "$h" > /dev/null; kill $HP; wait $HP 2>/dev/null
touch "$FAKE_ROOT/rsync.partial"; : > "$RANLOG"; m=$(wc -l < "$J")
nt ffmpeg sendfail > /dev/null 2> "$T/sf.err"; rc=$?; rm -f "$FAKE_ROOT/rsync.partial"
t "AC102 send fails with the worker up: exit 1, not run on the host, no start line" \
  eval '[ $rc = 1 ] && [ ! -s "$RANLOG" ] && grep -q "sync failed" "$T/sf.err" && ! tail -n +$((m + 1)) "$J" | grep -q "\"event\":\"start\""'
# AC103: the caller's environment never reaches the worker command line (fake ssh logs argv to $FAKE_ROOT/ssh.argv)
: > "$FAKE_ROOT/ssh.argv"; SECRET_X=hunter2 nt ffmpeg envtest > /dev/null 2>&1
t "AC103 caller variable not in the ssh command; SIDEKICK_JOB is" eval '! grep -q hunter2 "$FAKE_ROOT/ssh.argv" && grep -q "SIDEKICK_JOB=" "$FAKE_ROOT/ssh.argv"'
rm -f "$FAKE_ROOT/ssh.argv"
s=$("$SK" auto status --json)
t "AC104 auto status --json: enabled, shimDir, onPath, shims ok" \
  [ "$(jq -c --arg d "$SH" '[.enabled, .shimDir == $d, .onPath, ([.shims[] | .state] | unique)]' <<< "$s")" = '[true,true,true,["ok"]]' ]
"$SK" auto off > /dev/null; rc=$?; : > "$RANLOG"; n=$(autos)
nt ffmpeg after > /dev/null 2>&1
t "AC104 auto off: shims stay, call goes to the real program, no sidekick, status off" \
  eval '[ $rc = 0 ] && [ -x "$SH/ffmpeg" ] && [ ! -e "$SH/.on" ] && [ "$(autos)" = $n ] && ran | grep -q "@$D/proj job=$" && [ "$("$SK" auto status --json | jq .enabled)" = false ]'
mkdir "$SH/.lock"; "$SK" auto on > /dev/null 2>&1; rc=$?; rmdir "$SH/.lock"
t "U118 auto on while another on/off runs: exit 1, still off" eval '[ $rc = 1 ] && [ ! -e "$SH/.on" ]'
jq '.auto.patterns = ["rm -rf"]' "$T/ca.json" > "$T/cb.json"; SIDEKICK_CONFIG="$T/cb.json" "$SK" auto on > /dev/null 2>&1; rc=$?
t "U118 pattern outside the four defaults: exit 2, nothing written" eval '[ $rc = 2 ] && [ ! -e "$SH/.on" ]'
jq --arg p "$D/proj" '.auto.projects = {($p): ["npm te*st"]}' "$T/ca.json" > "$T/cb.json"; SIDEKICK_CONFIG="$T/cb.json" "$SK" auto on > /dev/null 2>&1; rc=$?
t "U118 wildcard inside a word: exit 2" [ $rc = 2 ]
jq '.auto.projects = {"/etc": ["npm test"]}' "$T/ca.json" > "$T/cb.json"; SIDEKICK_CONFIG="$T/cb.json" "$SK" auto on > /dev/null 2>&1; rc=$?
t "U118 project outside dataRoot: exit 2" [ $rc = 2 ]
# own PATH: a real blender elsewhere on the machine must not stand in for the one removed here
PB="$SH:$T/bin:/usr/bin:/bin:/usr/sbin:/sbin"; mv "$T/bin/blender" "$T/blender.x"; out=$(PATH="$PB" "$SK" auto on 2>&1); rc=$?
t "U118 a program not found: warned, skipped, the rest on; status says missing" \
  eval '[ $rc = 0 ] && grep -q blender <<< "$out" && [ -e "$SH/.on" ] && [ "$(PATH="$PB" "$SK" auto status --json | jq -r ".shims[] | select(.name == \"blender\") | .state")" = missing ]'
mv "$T/blender.x" "$T/bin/blender"; "$SK" auto off > /dev/null
export PATH="$P0"; unset SIDEKICK_CONFIG
# --- T96/T97 tampilan (t_eca80f9b): no screen exists for `auto status` or the weekly report (AFD §24, A59), so the
# per-job mark ` · auto` is the only auto surface. Guard: it is read from the data and never printed on its own.
APPS="$HERE/../../app/Sources"; WI="$(dirname "$SK")/web/index.html"
t "T97 app: · auto mark only when jobs[].auto is true (Machines cell)" \
  grep -Fq 'j.auto == true ? String(localized: " · auto") : ""' "$APPS/Machines.swift"
t "T97 app: · auto mark only when JobRecord.auto is true (History)" \
  grep -Fq 'r.auto ? String(localized: " · auto") : ""' "$APPS/Window.swift"
t "T97 no other app source prints the mark" test "$(grep -oh ' · auto' "$APPS"/*.swift | wc -l | tr -d ' ')" = 2
t "T97 web: · auto mark only when j.auto is true, one render site" \
  grep -Fq "j.auto ? h('span', {class: 'au'}, S.auto) : null" "$WI"
# --- T96 AC100 (U117): stats week. Made-up jobs.jsonl / heavy.jsonl in a separate home; SIDEKICK_STATS_NOW = epoch.
SW="$T/sw"; mkdir -p "$SW/state/running"; cp "$SIDEKICK_HOME/config.json" "$SW/config.json"
N=1800000000; iso() { jq -nr --argjson t "$1" '$t | strflocaltime("%Y-%m-%dT%H:%M:%S%z") | sub("(?<h>[+-][0-9]{2})(?<m>[0-9]{2})$"; "\(.h):\(.m)")'; }
W0=$((N - 604800))
{ # a: 600 s inside, auto; b: crosses the week start (only 300 s count); c and d: parallel 600 s each; e: claim 100 s
  # f: start without end, pid dead (skipped); g: end without start (skipped); h: start without end, still running
  printf '{"id":"a","event":"start","ts":"%s","machine":"w1","kind":"run","auto":true}\n' "$(iso $((N - 3600)))"
  printf '{"id":"a","event":"end","ts":"%s","durationMs":600000,"status":"ok"}\n' "$(iso $((N - 3000)))"
  printf '{"id":"b","event":"start","ts":"%s","machine":"w1","kind":"run"}\n' "$(iso $((W0 - 300)))"
  printf '{"id":"b","event":"end","ts":"%s","durationMs":600000,"status":"ok"}\n' "$(iso $((W0 + 300)))"
  printf '{"id":"c","event":"start","ts":"%s","machine":"w1","kind":"run"}\n' "$(iso $((N - 7200)))"
  printf '{"id":"d","event":"start","ts":"%s","machine":"w2","kind":"run"}\n' "$(iso $((N - 7200)))"
  printf '{"id":"c","event":"end","ts":"%s","durationMs":600000,"status":"ok"}\n' "$(iso $((N - 6600)))"
  printf '{"id":"d","event":"end","ts":"%s","durationMs":null,"status":"interrupted"}\n' "$(iso $((N - 6600)))"
  printf '{"id":"e","event":"start","ts":"%s","machine":"host","kind":"external"}\n' "$(iso $((N - 9000)))"
  printf '{"id":"e","event":"end","ts":"%s","durationMs":100000,"status":"ok"}\n' "$(iso $((N - 8900)))"
  printf '{"id":"f","event":"start","ts":"%s","machine":"w1","kind":"run"}\n' "$(iso $((N - 5000)))"
  printf '{"id":"g","event":"end","ts":"%s","durationMs":5000,"status":"ok"}\n' "$(iso $((N - 4000)))"
  printf '{"id":"h","event":"start","ts":"%s","machine":"w2","kind":"run"}\n' "$(iso $((N - 200)))"
  printf '{"id":"old","event":"start","ts":"%s","machine":"w1","kind":"run"}\n' "$(iso $((W0 - 9000)))"
  printf '{"id":"old","event":"end","ts":"%s","durationMs":1000000,"status":"ok"}\n' "$(iso $((W0 - 8000)))"
} > "$SW/state/jobs.jsonl"
sleep 300 & LP=$!; printf '{"id":"h","machine":"w2","pid":%s,"startedAt":"%s"}' $LP "$(iso $((N - 200)))" > "$SW/state/running/h"
{ # heavy: 1000 s and an overlapping 500 s of the same group (merged to 1200), another group 400 s crossing the start
  printf '{"name":"node","since":"%s","until":"%s","seconds":1000,"cpuPct":200,"uid":1,"pid":5,"pgid":5}\n' "$(iso $((N - 20000)))" "$(iso $((N - 19000)))"
  printf '{"name":"node","since":"%s","until":"%s","seconds":500,"cpuPct":200,"uid":1,"pid":5,"pgid":5}\n' "$(iso $((N - 19300)))" "$(iso $((N - 18800)))"
  printf '{"name":"ffmpeg","since":"%s","until":"%s","seconds":400,"cpuPct":150,"uid":1,"pid":9,"pgid":9}\n' "$(iso $((W0 - 200)))" "$(iso $((W0 + 200)))"
} > "$SW/state/heavy.jsonl"
mkdir -p "$SW/state/heavy"; printf '{"pgid":11,"pid":11,"name":"python3","firstHigh":%s,"lastHigh":%s,"heavy":true,"cpuPct":120}\n' $((N - 900)) $((N - 300)) > "$SW/state/heavy/11"
printf '{"pgid":12,"pid":12,"name":"x","firstHigh":%s,"lastHigh":%s,"heavy":false,"cpuPct":120}\n' $((N - 100)) $((N - 50)) > "$SW/state/heavy/12"
w=$(SIDEKICK_HOME="$SW" SIDEKICK_STATS_NOW=$N "$SK" stats --json | jq -c .week)
# job seconds: a 600 + b 300 + c 600 + d 600 (end ts, null duration) + e 100 + h 200 (running, to until) = 2400
t "AC100 week window [now - 7 d, now) written as since/until" [ "$(jq -c '[.since, .until]' <<< "$w")" = "[\"$(iso $W0)\",\"$(iso $N)\"]" ]
t "AC100 job seconds: paired by id, clipped to the week, parallel jobs both count, running job to until" [ "$(jq .sidekickSeconds <<< "$w")" = 2400 ]
t "AC100 jobs = ids touching the week (a b c d e h), autoJobs 1, runningJobs 1" [ "$(jq -c '[.jobs, .autoJobs, .runningJobs]' <<< "$w")" = '[6,1,1]' ]
t "AC100 orphan start (dead pid) and end without start in skipped" [ "$(jq -c '[.skipped[].id] | sort' <<< "$w")" = '["f","g"]' ]
# heavy: node merged 1200 + ffmpeg clipped 200 + active python3 600 (to its last high sample); x below threshold out
t "AC100 heavy seconds: same group merged, clipped, active group counted, not-yet-heavy left out" [ "$(jq .hostHeavySeconds <<< "$w")" = 2000 ]
t "AC100 sharePct = 100 x 2400 / 4400, overlap 0" [ "$(jq -c '[.sharePct, .heavyOverlapSeconds]' <<< "$w")" = '[54.5,0]' ]
: > "$SW/state/jobs.jsonl"; : > "$SW/state/heavy.jsonl"; rm -rf "$SW/state/heavy" "$SW/state/running/h"
t "AC100 nothing at all: sharePct null, not 0 or 100" [ "$(SIDEKICK_HOME="$SW" SIDEKICK_STATS_NOW=$N "$SK" stats --json | jq -c '.week | [.sharePct, .sidekickSeconds, .hostHeavySeconds]')" = '[null,0,0]' ]
txt=$(SIDEKICK_HOME="$SW" SIDEKICK_STATS_NOW=$N "$SK" stats)
t "AC100 text says job/group-seconds, not CPU time, not complete" eval 'grep -q "group-seconds" <<< "$txt" && grep -qi "not CPU" <<< "$txt" && grep -qi "not.*complete" <<< "$txt"'
kill $LP; wait $LP 2>/dev/null
# BSD 12.4: jobs.jsonl keeps 8 days when it is pruned (not just 2000 lines)
for k in $(seq 2500); do printf '{"id":"p%s","event":"start","ts":"%s","machine":"w1","kind":"run"}\n' $k "$(date -v-1d +%Y-%m-%dT%H:%M:%S+08:00)"; done > "$SW/state/jobs.jsonl"
dd if=/dev/zero bs=1 count=0 seek=0 2>/dev/null; printf '%*s\n' 1100000 '' | tr ' ' x | sed 's/^/{"id":"pad","event":"note","ts":"2020-01-01T00:00:00+08:00","x":"/; s/$/"}/' >> "$SW/state/jobs.jsonl"
(cd "$D/proj" && SIDEKICK_HOME="$SW" "$SK" run true > /dev/null 2>/dev/null)
t "BSD 12.4 prune keeps every line from the last 8 days" [ "$(grep -c '"id":"p[0-9]' "$SW/state/jobs.jsonl")" = 2500 ]
# --- T93 worker side (U113-U115): watch on a worker only serves the host's copy; web static/login read nothing else.
WH="$T/wh"; WS="$T/wsk"; mkdir -p "$WH/.sidekick" "$WS"
printf '{"version":1,"role":"worker","dataRoot":"%s","web":{"port":18999}}\n' "$D" > "$WS/config.json"
skw() { HOME="$WH" SIDEKICK_HOME="$WS" "$SK" "$@"; }
skw watch --once > /dev/null 2>&1; rc=$?
t "U113 watch runs on a worker (exit 0), nothing to serve without a copy" eval '[ $rc = 0 ] && [ ! -e "$WS/state/board.json" ] && [ ! -e "$WS/state/web/board.json" ]'
cp "$WB.sent" "$WH/.sidekick/board.json" 2>/dev/null || jq '.readOnly = true | del(.quota, .usage, .sessions) | .cards |= map(del(.ask, .actions, .chat, .open))' "$T/b.json" > "$WH/.sidekick/board.json"
skw watch --once > /dev/null 2>&1
t "U113 worker web copy = the host's copy (static mode), never the local harness" \
  eval 'cmp -s <(jq -S "del(.ts)" "$WH/.sidekick/board.json") <(jq -S "del(.ts)" "$WS/state/web/board.json") && [ "$(jq .readOnly "$WS/state/board.json")" = true ]'
rm -f "$WH/.sidekick/board.json"; skw watch --once > /dev/null 2>&1
t "U115 copy removed by the host: worker web copy and state copy emptied" eval '[ ! -e "$WS/state/board.json" ] && [ ! -e "$WS/state/web/board.json" ]'
t "D-42c worker page is marked data-role=worker, the host page is not" eval 'grep -q "<html lang=\"en\" data-role=\"worker\">" "$WS/state/web/index.html" && grep -q "^<html lang=\"en\">$" "$(dirname "$SK")/web/index.html"'
# --- Budi 08-12: worker switch from the phone page = POST /action {"action":"switch"} on the host login server
WP=$((20000 + RANDOM % 20000)); WL="$T/wl"; mkdir -p "$WL/.fd" "$SIDEKICK_HOME/state/watch"; echo 'pw-uji' > "$WL/.fd/pw"
rm -f "$SIDEKICK_HOME/state/watch/login-fails"
HOME="$WL" SIDEKICK_DSCL="$HERE/fake-bin/dscl" SIDEKICK_WEB_USER=tester /usr/bin/ruby "$HERE/../web/server.rb" "$WP" "$SIDEKICK_HOME/state" "$SK" "$HERE/../web/index.html" 2>"$T/srv.err" &
SRV=$!
for _ in $(seq 50); do /usr/bin/curl -s -o /dev/null "http://127.0.0.1:$WP/session" && break; sleep 0.1; done
U="http://127.0.0.1:$WP"; TS=(-H "Tailscale-User-Login: owner@example.com" -H "Origin: http://127.0.0.1:$WP" -H "Content-Type: application/json")
cu() { /usr/bin/curl -s -o "$T/r.body" -D "$T/r.head" -w '%{http_code}' "$@"; }
cu -X POST "${TS[@]}" -d '{"user":"tester","password":"pw-uji"}' "$U/login" > /dev/null
ck=$(sed -n 's/^Set-Cookie: \(__Host-sidekick=[0-9a-f]*\);.*/\1/p' "$T/r.head" | tr -d '\r')
csrf=$(/usr/bin/curl -s -b "$ck" "$U/session" | jq -r .csrf)
sw() { cu -X POST -b "$ck" "${TS[@]}" -H "X-Sidekick-CSRF: $csrf" -d "$1" "$U/action"; }
code=$(cu -X POST -b "$ck" "${TS[@]}" -d '{"action":"switch","worker":"w1","to":"off"}' "$U/action")
t "web switch: no CSRF = 403, switch file untouched" eval '[ "$code" = 403 ] && [ "$(head -1 "$SIDEKICK_HOME/state/switch/w1" 2>/dev/null || echo on)" = on ]'
code=$(sw '{"action":"switch","worker":"w1","to":"off"}')
t "web switch off = 200 {result: off}, state/switch/w1 off manual" eval '[ "$code" = 200 ] && [ "$(jq -r .result "$T/r.body")" = off ] && [ "$(head -1 "$SIDEKICK_HOME/state/switch/w1")" = off ]'
t "web switch logged in actions.jsonl (via web, actor, action switch, id w1, result off)" \
  [ "$(tail -1 "$SIDEKICK_HOME/state/actions.jsonl" | jq -c '[.via, .actor, .action, .id, .result]')" = '["web","owner@example.com","switch","w1","off"]' ]
code=$(sw '{"action":"switch","worker":"w1","to":"on"}')
t "web switch on = 200, worker back on" eval '[ "$code" = 200 ] && [ "$(head -1 "$SIDEKICK_HOME/state/switch/w1")" = on ]'
bad=""; for b in '{"action":"switch","worker":"w1;rm","to":"off"}' '{"action":"switch","worker":"W1","to":"off"}' '{"action":"switch","worker":"w1","to":"maybe"}' '{"action":"switch","worker":"nope","to":"off"}' '{"action":"switch","to":"off"}'; do
  [ "$(sw "$b")" = 400 ] || bad="$bad $b"; done
t "web switch: bad or unknown worker, bad state = 400" [ -z "$bad" ]
kill $SRV; wait $SRV 2>/dev/null
WR="$T/wrk"; mkdir -p "$WR/state/watch"; printf '{"version":1,"role":"worker","dataRoot":"%s"}\n' "$D" > "$WR/config.json"
HOME="$WL" SIDEKICK_HOME="$WR" SIDEKICK_DSCL="$HERE/fake-bin/dscl" SIDEKICK_WEB_USER=tester /usr/bin/ruby "$HERE/../web/server.rb" "$WP" "$WR/state" "$SK" "$HERE/../web/index.html" 2>>"$T/srv.err" &
SRV=$!; for _ in $(seq 50); do /usr/bin/curl -s -o /dev/null "$U/session" && break; sleep 0.1; done
cu -X POST "${TS[@]}" -d '{"user":"tester","password":"pw-uji"}' "$U/login" > /dev/null
ck=$(sed -n 's/^Set-Cookie: \(__Host-sidekick=[0-9a-f]*\);.*/\1/p' "$T/r.head" | tr -d '\r'); csrf=$(/usr/bin/curl -s -b "$ck" "$U/session" | jq -r .csrf)
code=$(SIDEKICK_HOME="$WR" sw '{"action":"switch","worker":"w1","to":"off"}')
t "web switch on a worker's page = 400 (CLI: host only), nothing written" eval '[ "$code" = 400 ] && [ ! -e "$WR/state/switch/w1" ]'
kill $SRV; wait $SRV 2>/dev/null
WI="$(dirname "$SK")/web/index.html"
t "D-44 web switch: role=switch for workers of a signed-in host only, never on a worker page or a read-only copy" eval 'grep -q "action: .switch., worker: m.name, to" "$WI" && grep -q "role: .switch., class: .sw." "$WI" && grep -q "const canSwitch = m.role === .worker. && auth && typeof auth === .object. && auth.user && auth.csrf && data.readOnly !== true && !WORKER;" "$WI"'
t "D-44 B-26 switch = owner's wish: off only when switch off AND reason manual" grep -q "wanted = !(m.switch === 'off' && m.reason === 'manual')" "$WI"
t "D-44 B-25 B-27 release asks first; own result and failure words, not the card answer sentence" eval 'grep -q "wanted ? confirmRelease(m) : switchWorker(m, .on.)" "$WI" && grep -q "Saklar \${t} belum berubah" "$WI" && ! grep -q "S.sendFail(r.code === 502 ? 1 : r.code)}; *$" <(sed -n "/^async function switchWorker/,/^}/p" "$WI")'
t "B-22 web announces a new heavy-work name once in #live; B-20 no job line before machines are read" eval 'grep -q "prevHeavy.has(str(p.name))" "$WI" && grep -q "S.heavyNews(" "$WI" && grep -q "st === .up. && data.machinesAt) x.push" "$WI"'

# --- T104 AC107 (U126): `web url` reads the phone address from `tailscale serve status`; never runs serve itself.
# Fake tailscale: $T/ts/state = notrunning | running; $T/ts/serve = serve status --json answer; calls logged.
TSD="$T/ts"; mkdir -p "$TSD"; export TSD
tailscale() { echo "$*" >> "$TSD/log"; case "$*" in
  "status --json") [ "$(cat "$TSD/state" 2>/dev/null)" = running ] && echo '{"BackendState":"Running"}' || { echo '{"BackendState":"Stopped"}'; return 1; } ;;
  "serve status --json") cat "$TSD/serve" 2>/dev/null || echo '{}' ;;
  *) return 1 ;; esac; }; export -f tailscale
UP=$((20000 + RANDOM % 20000)); UC="$T/url.json"
jq --argjson p "$UP" '.web = {port: $p}' "$SIDEKICK_HOME/config.json" > "$UC"
wu() { SIDEKICK_CONFIG="$UC" "$SK" web url "$@"; }
SIDEKICK_CONFIG="$SIDEKICK_HOME/config.json" "$SK" web url --json > /dev/null 2>&1; rc=$?
t "AC107 web url without web.port = exit 2" [ $rc = 2 ]
echo notrunning > "$TSD/state"; o=$(wu --json); rc=$?
t "AC107 Tailscale not running: state notailscale, no url, exit 0" eval '[ $rc = 0 ] && [ "$(jq -c "[.state, .url, .port]" <<< "$o")" = "[\"notailscale\",null,$UP]" ]'
echo running > "$TSD/state"; echo '{"Web":{"m.tail-x.ts.net:9999":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:9999"}}}}}' > "$TSD/serve"
o=$(wu --json)
t "AC107 serve not on for this port: state off, command for this port, no url" \
  [ "$(jq -c '[.state, .url, .command]' <<< "$o")" = "[\"off\",null,\"tailscale serve --bg --https=$UP http://127.0.0.1:$UP\"]" ]
printf '{"Web":{"m.tail-x.ts.net:%s":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:%s"}}}}}' "$UP" "$UP" > "$TSD/serve"
o=$(wu --json); t "AC107 serve on, page not answering: state down, url kept" [ "$(jq -c '[.state, .url]' <<< "$o")" = "[\"down\",\"https://m.tail-x.ts.net:$UP\"]" ]
mkdir -p "$T/www"; echo ok > "$T/www/index.html"
(cd "$T/www" && exec /usr/bin/ruby -run -e httpd . -p "$UP" -b 127.0.0.1 2>/dev/null) & HP=$!
for _ in $(seq 50); do /usr/bin/curl -s -o /dev/null "http://127.0.0.1:$UP/" && break; sleep 0.1; done
o=$(wu --json); t "AC107 serve on and page 200: state ready with the .ts.net url" [ "$(jq -c '[.state, .url]' <<< "$o")" = "[\"ready\",\"https://m.tail-x.ts.net:$UP\"]" ]
t "AC107 text mode prints the url alone" [ "$(wu)" = "https://m.tail-x.ts.net:$UP" ]
printf '{"Web":{"m.tail-x.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:%s"}}}}}' "$UP" > "$TSD/serve"
o=$(wu --json); t "AC107 served on 443: url without :443" [ "$(jq -r .url <<< "$o")" = "https://m.tail-x.ts.net" ]
kill $HP; wait $HP 2>/dev/null
echo '{}' > "$TSD/serve"; wu > /dev/null 2>&1; rc=$?
t "AC107 text mode, not ready: exit 1" [ $rc = 1 ]
t "AC107 web url never runs serve (read only)" eval '! grep -v "^serve status" "$TSD/log" | grep -v "^status --json" | grep -q .'
unset -f tailscale

# --- T103 (U127): a job log stops at 50 MB; the job's own output is never cut, and the last 1 MB is kept at the end.
LM=52428800
"$SK" run --label big sh -c 'head -c 62914560 /dev/zero | tr "\0" y; echo END-OUT; echo END-ERR >&2' > "$T/big.out" 2> "$T/big.err"; rc=$?
JL="$SIDEKICK_HOME/state/logs/$(grep '"event":"start"' "$J" | tail -1 | jq -r .id).log"
t "T103 job exit 0, terminal got every byte (60 MB + END-OUT)" eval '[ $rc = 0 ] && [ "$(wc -c < "$T/big.out")" -ge 62914560 ] && tail -1 "$T/big.out" | grep -q "END-OUT$"'
t "T103 log at most 50 MB + one 64 KB read and one 1 MB tail per stream" [ "$(stat -f %z "$JL")" -le $((LM + 2 * (1048576 + 65536) + 4096)) ]
t "T103 log says it was cut, and keeps the end of the output" eval 'grep -aq "sidekick: log cut at 50 MB" "$JL" && grep -aq "END-OUT" "$JL" && grep -aq "END-ERR" "$JL"'
"$SK" run --label small sh -c 'echo hi; echo oops >&2' > /dev/null 2>&1
JL="$SIDEKICK_HOME/state/logs/$(grep '"event":"start"' "$J" | tail -1 | jq -r .id).log"
t "T103 small job log unchanged: both streams, no marker" eval 'grep -qx hi "$JL" && grep -qx oops "$JL" && ! grep -q "log cut" "$JL"'

# --- T105 AC109 (U128), matrix T-56.01-17: a hint for long, still-open Telegram sessions, from every local profile.
# Fixed clock: SIDEKICK_CLOCK pins the board's NOW to NH, so the 172800 s boundaries are checked exactly.
HH="$T/sesi"; CK=$(date '+%Y-%m-%d %H:%M'); NH=$(date -j -f '%Y-%m-%d %H:%M:%S' "$CK:00" +%s); D2=172800
mkdir -p "$HH/.hermes/profiles/yupus" "$HH/.hermes/profiles/baru-7" "$HH/.hermes/profiles/banyak" "$HH/.hermes/profiles/default"
printf 'ui_meta:\n  hermes-bots:\n    title: Max Uji\n' > "$HH/.hermes/profile.yaml"
ln -s ../../state.db "$HH/.hermes/profiles/default/state.db"   # file alias to the root database
ln -s "$HH/.hermes" "$HH/.hermes/profiles/akar"                # folder alias to ~/.hermes itself
sdb() { sqlite3 "$1" "create table sessions (id text primary key, source text, display_name text, title text, started_at real,
  ended_at real, parent_session_id text, message_count integer default 0, last_activity_at real, chat_id text, thread_id text,
  archived integer default 0, hidden integer default 0, chat_type text);
  create table messages (id integer primary key autoincrement, session_id text, role text, content text, tool_calls text,
  tool_call_id text, timestamp real); $2"; }
# 13 columns in table order: id, source, display_name, title, started_at, ended_at, parent_session_id, message_count,
# last_activity_at, chat_id, thread_id, archived, hidden.
sdb "$HH/.hermes/state.db" "insert into sessions values
  ('d1','telegram','Budi','Kerja papan',$(($NH-9000)),null,null,301,$((NH-60)),'@perumnet_labs',null,0,0,null),
  ('d300','telegram','Budi','d300',$(($NH-9000)),null,null,300,$((NH-60)),'-100123',null,0,0,null),
  ('dnul','telegram','Budi','dnul',$(($NH-9000)),null,null,null,$((NH-60)),null,null,0,0,null),
  ('cut0','telegram','Budi','cut0',$(($NH-9000)),null,null,400,$((NH-D2)),null,null,0,0,null),
  ('cutm','telegram','Budi','cutm',$(($NH-9000)),null,null,400,$((NH-D2))-0.25,null,null,0,0,null),
  ('cutp','telegram','Budi','cutp',$(($NH-9000)),null,null,400,$((NH-D2))+0.25,null,null,0,0,null),
  ('now','telegram','Budi','now',$(($NH-9000)),null,null,400,$NH,null,null,0,0,null),
  ('fut','telegram','Budi','fut',$(($NH-9000)),null,null,400,$((NH+86400)),null,null,0,0,null),
  ('fb0','telegram','Budi','fb0',$(($NH-D2)),null,null,400,null,null,null,0,0,null),
  ('fb1','telegram','Budi','fb1',$(($NH-D2-60)),null,null,400,null,null,null,0,0,null),
  ('fb2','telegram','Budi','fb2',null,null,null,400,null,null,null,0,0,null),
  ('fb3','telegram','Budi','fb3',$(($NH-60)),null,null,400,$((NH-3*86400)),null,null,0,0,null),
  ('end','telegram','Budi','end',$(($NH-9000)),$((NH-10)),null,400,$((NH-60)),null,null,0,0,null),
  ('cron','cron',null,'cron',$(($NH-60)),null,null,900,$((NH-60)),null,null,0,0,null),
  ('cli','cli',null,'cli',$(($NH-60)),null,null,900,$((NH-60)),null,null,0,0,null),
  ('arch','telegram','Budi','arch',$(($NH-9000)),null,null,400,$((NH-60)),null,null,1,0,null),
  ('hid','telegram','Budi','hid',$(($NH-9000)),null,null,400,$((NH-60)),null,null,0,1,null),
  ('nulflag','telegram','Budi','nulflag',$(($NH-9000)),null,null,301,$((NH-60)),null,null,null,null,null),
  ('notitle','telegram','Budi',null,$(($NH-9000)),null,null,301,$((NH-60)),'-100777',null,0,0,null),
  ('emptytitle','telegram','Budi','',$(($NH-9000)),null,null,301,$((NH-60)),'@grup_uji','77',0,0,null),
  ('mark','telegram','Budi','MARKER-SESI-UNIK <img src=x onerror=alert(1)> & \"x\"',$(($NH-9000)),null,null,301,$((NH-60)),null,null,0,0,null);
  insert into sessions (id, source, display_name, title, started_at, message_count, last_activity_at, chat_type) values
   ('grp','telegram','PerumNet Enterprise Agents','alias grup',$(($NH-9000)),500,$((NH-60)),'group'),
   ('krm','telegram','Budi Prabhawa','alias pribadi',$(($NH-9000)),450,$((NH-60)),'dm');
  insert into messages (session_id, role, content, timestamp) values ('d1','user','RAHASIA-ISI-PESAN',$((NH-60)))"
sdb "$HH/.hermes/profiles/yupus/state.db" "insert into sessions values
  ('y1','telegram','Budi','Grup uji',$(($NH-9000)),null,null,400,$((NH-3600)),'@grup_uji','77',0,0,null)"
sdb "$HH/.hermes/profiles/baru-7/state.db" "insert into sessions values
  ('b4','telegram','Budi','Baru',$(($NH-9000)),null,null,999,$((NH-60)),'@baru7',null,0,0,null)"
q=""; for i in $(seq 1 21); do q="$q insert into sessions values ('q$i','telegram','Budi','q$i',$(($NH-9000)),null,null,$((400+i)),$((NH-60)),null,null,0,0,null);"; done
for i in $(seq 1 25); do q="$q insert into sessions values ('x$i','telegram','Budi','x$i',$(($NH-2*86400)),null,null,$((999+i)),$((NH-3*86400)),null,null,0,0,null);"; done
sdb "$HH/.hermes/profiles/banyak/state.db" "$q"
ss() { HOME="$HH" SIDEKICK_CLOCK="$CK" "$SK" board --json 2>/dev/null; }
titles() { jq -c "[.sessions[] | select(.profile != \"banyak\" and (.title | startswith(\"MARKER\") | not)) | .title] | sort" <<< "$1"; }
b=$(ss); rc=$?

t "T-56.01 only 301+ messages count: 300 and null stay out, 301 keeps its metadata count" eval '
  [ $rc = 0 ] && [ "$(jq -c "[.sessions[] | select(.title == \"d300\" or .title == \"dnul\")] | length" <<< "$b")" = 0 ] &&
  [ "$(jq -c ".sessions[] | select(.title == \"Kerja papan\") | .messages" <<< "$b")" = 301 ]'
t "T-56.02/03/04 the 2-day window is a rolling 172800 s, inclusive, unrounded: cutoff, -0.25, +0.25" eval '
  [ "$(jq -c "[.sessions[] | select(.title | IN(\"cut0\",\"cutp\"))] | length" <<< "$b")" = 2 ] &&
  [ "$(jq -c "[.sessions[] | select(.title == \"cutm\")] | length" <<< "$b")" = 0 ]'
t "T-56.05 now counts, a future timestamp does not" eval '
  [ "$(jq -c "[.sessions[] | select(.title | IN(\"now\",\"fut\")) | .title]" <<< "$b")" = "[\"now\"]" ]'
t "T-56.06 last_activity_at falls back to started_at; activity wins; null/null stays out" eval '
  [ "$(jq -c "[.sessions[] | select(.title | IN(\"fb0\",\"fb1\",\"fb2\",\"fb3\")) | .title]" <<< "$b")" = "[\"fb0\"]" ]'
t "T-56.07 closed, cron, cli, archived and hidden stay out; null flags count as 0" eval '
  [ "$(jq -c "[.sessions[] | select(.title | IN(\"end\",\"cron\",\"cli\",\"arch\",\"hid\"))] | length" <<< "$b")" = 0 ] &&
  [ "$(jq -c "[.sessions[] | select(.title == \"nulflag\")] | length" <<< "$b")" = 1 ]'
t "T-56.08 default, yupus, an arbitrary new profile: found from folders; file and folder aliases add no second default" eval '
  [ "$(jq -c "[.sessions[] | select(.profile == \"default\")] | length" <<< "$b")" = 11 ] &&
  [ "$(jq -c "[.sessions[] | select(.profile | IN(\"yupus\",\"baru-7\",\"akar\")) | .profile]" <<< "$b")" = "[\"baru-7\",\"yupus\"]" ]'
t "T-56.09 all 21 qualifying rows survive; 25 higher but stale rows stay out; longest first" eval '
  [ "$(jq -c "[.sessions[] | select(.profile == \"banyak\")] | length" <<< "$b")" = 21 ] &&
  [ "$(jq -c "[.sessions[] | select(.profile == \"banyak\") | .title] | [.[0], .[20]]" <<< "$b")" = "[\"q21\",\"q1\"]" ]'
t "T-56.10 no title is invented; no guessed t.me link from a handle or numeric chat id" eval '
  [ "$(titles "$b")" = "[\"\",\"\",\"Baru\",\"Grup uji\",\"Kerja papan\",\"alias grup\",\"alias pribadi\",\"cut0\",\"cutp\",\"fb0\",\"now\",\"nulflag\"]" ] &&
  [ "$(jq -c "[.sessions[] | select(.link != null)] | length" <<< "$b")" = 0 ]'
t "T-56.14 markup in a title stays text in the board JSON, not escaped or interpreted" \
  [ "$(jq -r ".sessions[] | select(.title | startswith(\"MARKER\")) | .title" <<< "$b")" = 'MARKER-SESI-UNIK <img src=x onerror=alert(1)> & "x"' ]
t "T-56.18 alias and chat: bot name from the profile file, group vs private apart, an unknown profile names itself" eval '
  [ "$(jq -r "[.sessions[] | select(.title == \"alias grup\")] | .[0] | [.alias, .kind, .chat] | join(\"|\")" <<< "$b")" = "Max Uji|group|PerumNet Enterprise Agents" ] &&
  [ "$(jq -r "[.sessions[] | select(.title == \"alias pribadi\")] | .[0] | [.alias, .kind] | join(\"|\")" <<< "$b")" = "Max Uji|dm" ] &&
  [ "$(jq -c "[.sessions[] | select(.profile == \"yupus\")] | .[0].alias" <<< "$b")" = "\"yupus\"" ]'
before=$(cat "$HH/.hermes/state.db" "$HH/.hermes/profiles/yupus/state.db" "$HH/.hermes/profiles/baru-7/state.db" | shasum | cut -d' ' -f1)
find "$HH/.hermes" | sort > "$T/htree0"
b=$(ss)
t "T-56.16 read-only: no message body on the board, no file changed or created under ~/.hermes" eval '
  ! grep -q RAHASIA-ISI-PESAN <<< "$b" && ! grep -q "RAHASIA-ISI-PESAN" "$SIDEKICK_HOME/state/board.json" &&
  [ "$before" = "$(cat "$HH/.hermes/state.db" "$HH/.hermes/profiles/yupus/state.db" "$HH/.hermes/profiles/baru-7/state.db" | shasum | cut -d" " -f1)" ] &&
  [ "$(find "$HH/.hermes" | sort)" = "$(cat "$T/htree0")" ]'

# T-56.17: the host snapshot carries the list; the worker copy, the public page copy and a worker `board` do not.
HOME="$HH" "$SK" watch --once > /dev/null 2>&1
WP=$((32000 + RANDOM % 2000)); jq --argjson p "$WP" '.web = {port: $p}' "$SIDEKICK_HOME/config.json" > "$T/cweb.json"
HOME="$HH" SIDEKICK_CONFIG="$T/cweb.json" "$SK" watch --once > /dev/null 2>&1
for p in $(lsof -ti tcp:"$WP" 2>/dev/null); do kill "$p" 2>/dev/null; done
BJ="$SIDEKICK_HOME/state/board.json"; WB="$SIDEKICK_HOME/state/board-worker.json"; WEBJ="$SIDEKICK_HOME/state/web/board.json"
t "T-56.17 the host snapshot has the list, the allow-listed worker copy keeps no session field or name" eval '
  [ "$(jq -c ".sessions | length" "$BJ")" -ge 10 ] &&
  [ "$(jq -c "[.sessions[] | select(.title | startswith(\"MARKER\"))] | length" "$BJ")" = 1 ] &&
  [ -f "$WB" ] && ! jq -e "has(\"sessions\")" "$WB" > /dev/null && ! grep -q "MARKER-SESI" "$WB"'
t "T-56.17 the public page copy drops the list too" eval '
  [ -f "$WEBJ" ] && ! jq -e "has(\"sessions\")" "$WEBJ" > /dev/null && ! grep -q "MARKER-SESI" "$WEBJ"'
WTH="$T/wh2"; mkdir -p "$WTH"
printf '{"version":1,"role":"worker","dataRoot":"%s","web":{"port":18998}}\n' "$D" > "$WTH/config.json"
b=$(HOME="$HH" SIDEKICK_HOME="$WTH" SIDEKICK_CONFIG="$WTH/config.json" "$SK" board --json 2>/dev/null)
t "T-56.17 a worker running board reads no session list, even with a local Hermes of its own" eval '
  [ "$(jq -c ".sessions" <<< "$b")" = "[]" ] && ! grep -q "MARKER-SESI" <<< "$b"'

# T-56.12: one corrupt file and one without the mandatory columns lose their own rows only.
echo garbage > "$HH/.hermes/profiles/baru-7/state.db"
mkdir -p "$HH/.hermes/profiles/tanpa-kolom"
sqlite3 "$HH/.hermes/profiles/tanpa-kolom/state.db" "create table sessions (id text primary key, source text, title text); insert into sessions values ('t1','telegram','t1')"
b=$(ss); rc=$?
t "T-56.12 a corrupt or incompatible database drops that source only; board exit 0, machines intact" eval '
  [ $rc = 0 ] && [ "$(jq -c "[.sessions[] | select(.profile | IN(\"baru-7\",\"tanpa-kolom\"))] | length" <<< "$b")" = 0 ] &&
  [ "$(jq -c "[.sessions[].profile] | unique" <<< "$b")" = "[\"banyak\",\"default\",\"yupus\"]" ] &&
  [ "$(jq ".machines | length" <<< "$b")" = 3 ]'

# T-56.11/T-56.13: no Hermes at all, the rest of the board is unchanged and nothing is created.
mv "$HH/.hermes" "$HH/gone"
b=$(ss); rc=$?
t "T-56.11/13 without Hermes: sessions [], no database created, cards/machines/queue still there, exit 0" eval '
  [ $rc = 0 ] && [ "$(jq -c ".sessions" <<< "$b")" = "[]" ] && [ ! -e "$HH/.hermes" ] &&
  [ "$(jq ".machines | length" <<< "$b")" = 3 ] &&
  [ "$(jq "[.sources[] | select(.name == \"hermes-chat\")] | length" <<< "$b")" = 0 ] &&
  [ "$(jq ".cards | length" <<< "$b")" = "$(jq "[.sources[].cards] | add // 0" <<< "$b")" ]'

# T-56.15: the web renders a link only for a proven https t.me chat URL. Runs the page function as is.
sed -n '/^\/\/ tg:start/,/^\/\/ tg:end/p' "$HERE/../web/index.html" > "$T/tg.js"
cat >> "$T/tg.js" <<'EOF'
function eq(want, got) { if (want !== got) throw new Error("tgURL: " + got + " !== " + want); }
eq("https://t.me/grup_uji/77", tgURL("https://t.me/grup_uji/77"));
eq("https://t.me/perumnet_labs", tgURL("https://t.me/perumnet_labs"));
eq(null, tgURL("http://t.me/grup_uji")); eq(null, tgURL("https://t.me.evil.com/x")); eq(null, tgURL("https://user@t.me/x"));
eq(null, tgURL("https://t.me:8443/x")); eq(null, tgURL("https://t.me/")); eq(null, tgURL("https://evil.com/t.me/x"));
eq(null, tgURL("https://t.me/grup_uji/77?x=1")); eq(null, tgURL("https://t.me/a b")); eq(null, tgURL("t.me/x"));
eq(null, tgURL(null)); eq(null, tgURL("")); eq(null, tgURL(42));
EOF
JSC=/System/Library/Frameworks/JavaScriptCore.framework/Versions/Current/Helpers/jsc
[ -x "$JSC" ] || JSC=$(command -v node || echo /nonexistent)
t "T-56.15 web link: only a proven https t.me chat URL becomes a link, no substitute is built" eval '"$JSC" "$T/tg.js"'

[ $fail = 0 ] && echo "v14 tests passed" || echo "SOME v14 TESTS FAILED"
exit $fail
