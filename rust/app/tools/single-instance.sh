#!/bin/bash
# One instance per bundle copy (DECISIONS.md): two direct launches of one executable leave one process,
# `open -n` twice on one bundle leaves one, a copy at another path runs beside it. Demo mode, temp SIDEKICK_HOME.
# Usage: rust/app/tools/single-instance.sh [Sidekick.app]   (default: rust/app/build/Sidekick.app)
set -euo pipefail
APP=$(cd "${1:-$(dirname "$0")/../build/Sidekick.app}" && pwd)
TMP=$(cd "$(mktemp -d -t sidekick-single)" && pwd -P)   # /private/var: the path `open` launches from
export SIDEKICK_HOME=$TMP/home
mkdir -p "$SIDEKICK_HOME"
cp -R "$APP" "$TMP/Copy.app"
COPY=$TMP/Copy.app
pids() { pgrep -f "^$1/Contents/MacOS/Sidekick( |$)" | tr '\n' ' ' || true; }
stop() { pkill -f "^$APP/Contents/MacOS/Sidekick( |$)" || true; pkill -f "^$COPY/Contents/MacOS/Sidekick( |$)" || true; sleep 1; }
trap 'stop; mv "$TMP" ~/.Trash/' EXIT
fail=0
check() { # name, want, bundle...
  local name=$1 want=$2 got="" n
  shift 2
  for b in "$@"; do got+=$(pids "$b"); done
  n=$(wc -w <<<"$got" | tr -d ' ')
  if [ "$n" = "$want" ]; then echo "ok   $name: $n process(es), PID $got"; else echo "FAIL $name: $n process(es), want $want, PID $got"; fail=1; fi
}
[ -z "$(pids "$APP")" ] || { echo "single-instance: $APP already runs, quit it first" >&2; exit 2; }

# 1 s apart: two launches in the same instant both quit (main.rs another_copy_runs shortcut)
"$APP/Contents/MacOS/Sidekick" -demo 3w-normal &
sleep 1; "$APP/Contents/MacOS/Sidekick" -demo 3w-normal &
sleep 3; check "two direct launches, same executable" 1 "$APP"; stop

open -n --env SIDEKICK_HOME="$SIDEKICK_HOME" "$APP" --args -demo 3w-normal
sleep 1; open -n --env SIDEKICK_HOME="$SIDEKICK_HOME" "$APP" --args -demo 3w-normal
sleep 3; check "open -n twice, same bundle" 1 "$APP"; stop

open -n --env SIDEKICK_HOME="$SIDEKICK_HOME" "$APP" --args -demo 3w-normal
open -n --env SIDEKICK_HOME="$SIDEKICK_HOME" "$COPY" --args -demo 3w-normal
sleep 3; check "two bundles, different paths" 2 "$APP" "$COPY"
exit $fail
