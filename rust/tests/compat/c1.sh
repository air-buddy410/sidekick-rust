#!/bin/bash
# C1 (PRD U117, BSD stats row, TRD U117): the weekly compliance report is read by the app and web page, so its JSON
# shape and text layout are a contract. AC100 in v14.sh checks the numbers; this file pins the format.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
SK="$HERE/../sidekick"
T=$(mktemp -d); LP=; trap '[ -n "$LP" ] && { kill $LP; wait $LP; } 2>/dev/null; rm -rf "$T"' EXIT
export SIDEKICK_HOME="$T/home" HOME="$T/userhome" PATH="$HERE/fake-bin:$PATH"
mkdir -p "$SIDEKICK_HOME/state/running" "$SIDEKICK_HOME/state/heavy" "$T/data" "$HOME"
D=$(cd "$T/data" && pwd -P)
cfg() { printf '{"version":1,"role":"host","dataRoot":"%s","telegram":{"lang":"%s"},"workers":[{"name":"w1","lan":"w1","maxJobs":1}]}' "$D" "$1" > "$SIDEKICK_HOME/config.json"; }
fail=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; fail=1; fi; }
N=1800000000
iso() { jq -nr --argjson t "$1" '$t | strflocaltime("%Y-%m-%dT%H:%M:%S%z") | sub("(?<h>[+-][0-9]{2})(?<m>[0-9]{2})$"; "\(.h):\(.m)")'; }
st() { SIDEKICK_STATS_NOW=$N "$SK" stats "$@"; }
cfg en

# a: 600 s auto job on w1; b: still running 200 s (live pid); g: end without start (skipped); heavy: 400 s on the host
{
  printf '{"id":"a","event":"start","ts":"%s","machine":"w1","kind":"run","auto":true,"label":"bot: render"}\n' "$(iso $((N - 3600)))"
  printf '{"id":"a","event":"end","ts":"%s","durationMs":600000,"status":"ok","machine":"w1"}\n' "$(iso $((N - 3000)))"
  printf '{"id":"b","event":"start","ts":"%s","machine":"w1","kind":"run"}\n' "$(iso $((N - 200)))"
  printf '{"id":"g","event":"end","ts":"%s","durationMs":5000,"status":"ok"}\n' "$(iso $((N - 100)))"
} > "$SIDEKICK_HOME/state/jobs.jsonl"
sleep 300 & LP=$!
printf '{"id":"b","machine":"w1","pid":%s,"startedAt":"%s"}' $LP "$(iso $((N - 200)))" > "$SIDEKICK_HOME/state/running/b"
printf '{"name":"ffmpeg","since":"%s","until":"%s","seconds":400,"cpuPct":150,"uid":1,"pid":9,"pgid":9}\n' "$(iso $((N - 9000)))" "$(iso $((N - 8600)))" > "$SIDEKICK_HOME/state/heavy.jsonl"

j=$(st --json)
w=$(jq -c .week <<< "$j")
t "C1 stats --json is valid JSON" eval 'jq -e . <<< "$j" > /dev/null'
t "C1 top level keeps the 1.3 keys and adds week last" [ "$(jq -c keys_unsorted <<< "$j")" = '["since","until","workers","week"]' ]
t "C1 week keys in contract order" [ "$(jq -c keys_unsorted <<< "$w")" = '["since","until","sidekickSeconds","hostHeavySeconds","heavyOverlapSeconds","sharePct","autoJobs","jobs","runningJobs","skipped"]' ]
t "C1 since/until: ISO 8601 with offset, exactly 604800 s apart" \
  eval '[ "$(jq -c "[.since, .until] | map(test(\"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}[+-][0-9]{2}:[0-9]{2}$\"))" <<< "$w")" = "[true,true]" ] && [ "$(jq -r .until <<< "$w")" = "$(iso $N)" ] && [ "$(jq -r .since <<< "$w")" = "$(iso $((N - 604800)))" ]'
t "C1 seconds and counts are whole numbers" [ "$(jq '[.sidekickSeconds, .hostHeavySeconds, .heavyOverlapSeconds, .autoJobs, .jobs, .runningJobs] | all(type == "number" and . == floor and . >= 0)' <<< "$w")" = true ]
t "C1 values: 800 s Sidekick (600 + running 200), 400 s heavy, 2 jobs, 1 auto, 1 running" \
  [ "$(jq -c '[.sidekickSeconds, .hostHeavySeconds, .heavyOverlapSeconds, .jobs, .autoJobs, .runningJobs]' <<< "$w")" = '[800,400,0,2,1,1]' ]
t "C1 sharePct is a number with one decimal at most (66.6, floored)" [ "$(jq .sharePct <<< "$w")" = 66.6 ]
t "C1 skipped is [{id, reason}]" [ "$(jq -c .skipped <<< "$w")" = '[{"id":"g","reason":"end without start"}]' ]

for lg in en id; do
  cfg $lg
  out=$(st); rc=$?
  wt=$(printf '%s\n' "$out" | tail -4)
  if [ $lg = en ]; then h='last 7 days'; s='  Sidekick 13m 20s (2 jobs, 1 auto) · heavy work on the host 6m 40s · share through Sidekick 66.6%'; n='  Job/group-seconds'
  else h='7 hari terakhir'; s='  Sidekick 13m 20s (2 job, 1 auto) · kerja berat di host 6m 40s · bagian lewat Sidekick 66.6%'; n='  Detik job/kelompok'; fi
  t "C1 text ($lg): exit 0, ends with blank line + window + totals + note" \
    eval '[ $rc = 0 ] && [ -z "$(sed -n 1p <<< "$wt")" ] && [ "$(sed -n 2p <<< "$wt")" = "$h $(iso $((N - 604800))) - $(iso $N)" ] && [ "$(sed -n 3p <<< "$wt")" = "$s" ] && [ "$(sed -n 4p <<< "$wt" | cut -c1-${#n})" = "$n" ]'
done

: > "$SIDEKICK_HOME/state/jobs.jsonl"; : > "$SIDEKICK_HOME/state/heavy.jsonl"; rm -f "$SIDEKICK_HOME/state/running/b"; cfg en
t "C1 empty week: sharePct null in JSON, '-' in text" \
  eval '[ "$(st --json | jq -c ".week | [.sharePct, .jobs, .skipped]")" = "[null,0,[]]" ] && st | grep -q "share through Sidekick -$"'

[ $fail = 0 ] && echo "ALL C1 TESTS PASSED" || { echo "SOME C1 TESTS FAILED"; exit 1; }
