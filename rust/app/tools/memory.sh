#!/bin/bash
# The open Board must not pile up memory: every poll draws the window again, and on macOS 27 a view that is refilled
# keeps a record of each subview it ever had (ui.rs `fresh`). Runs the built app beside a fake CLI with made-up cards
# in a temp SIDEKICK_HOME and compares the live allocations after a warm-up with those `secs` later.
# Usage: rust/app/tools/memory.sh [secs] [sidekick-app]   (default: 180 rust/target/release/sidekick-app)
set -euo pipefail
SECS=${1:-180} WARM=30 MAX=50000
BIN=${2:-$(dirname "$0")/../../target/release/sidekick-app}
[ -x "$BIN" ] || { echo "memory: $BIN is not built" >&2; exit 2; }
TMP=$(mktemp -d -t sidekick-memory)
APP=
trap '[ -z "$APP" ] || { kill "$APP"; wait "$APP"; } 2>/dev/null || true; mv "$TMP" ~/.Trash/' EXIT
mkdir -p "$TMP/bin" "$TMP/home/state/watch"
cp "$BIN" "$TMP/bin/sidekick-app"   # a bare binary looks for the CLI and the strings in its own folder
cp "$(dirname "$0")/../Resources/Localizable.xcstrings" "$TMP/bin/"
cp "$(dirname "$0")/../tests/fixtures/status-host.json" "$TMP/status.json"
ln -s $$ "$TMP/home/state/watch/pid"   # a live pid: the app reads board.json as if `watch` wrote it
echo '{"version":1,"role":"host","pollSeconds":10,"workers":[{"name":"macbook","kind":"MacBook Air","lan":"macbook"}]}' \
  > "$TMP/home/config.json"
now=$(date +%Y-%m-%dT%H:%M:%S%z | sed 's/\(..\)$/:\1/')
jq -n --arg t "$now" '{ts: $t, sources: [{name: "claude-code", ok: true, error: null, cards: 40, since: null}],
  cards: [range(40) | {id: "c\(.)", source: "claude-code", harness: "claude-code", agent: "agent \(. % 5)", machine: "host",
    title: "Made-up card \(.)", state: ["decide", "working", "done", "stuck"][. % 4], since: $t, reason: null,
    exit: null, open: [], ask: null, answered: null, actions: [], stale: false, chat: null}]}' > "$TMP/home/state/board.json"
cat > "$TMP/bin/sidekick" <<EOF
#!/bin/sh
case "\$1" in
  status) cat "$TMP/status.json" ;;
  board) cat "$TMP/home/state/board.json" ;;
  version) echo "sidekick 0.0.0" ;;
  *) echo '{}' ;;
esac
EOF
chmod +x "$TMP/bin/sidekick"

SIDEKICK_HOME="$TMP/home" "$TMP/bin/sidekick-app" -open papan > /dev/null 2>&1 &
APP=$!
allocs() { vmmap --summary "$APP" | awk '/^DefaultMallocZone/ {print $6}'; }   # ALLOCATION COUNT
sleep "$WARM"; a=$(allocs)
sleep "$SECS"; b=$(allocs)
case "$a:$b" in (:* | *: | *[!0-9:]*) echo "FAIL no allocation count from vmmap (got '$a', '$b')" >&2; exit 1 ;; esac
echo "allocations: $a after $WARM s, $b after $SECS s more ($((b - a)), limit $MAX)"
[ $((b - a)) -le "$MAX" ] || { echo "FAIL memory grows while the Board is open"; exit 1; }
echo ok
