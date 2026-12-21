#!/bin/bash
# Local release check for Sidekick.app (no network): bundle exists, signature, versions, app selftest,
# bundled CLI == root CLI, and no server.rb / ruby-python web server leftovers in the bundle.
# Usage: rust/tools/verify-sidekick.sh [Sidekick.app]   (default: rust/app/build/Sidekick.app)
set -euo pipefail

RUST=$(cd "$(dirname "$0")/.." && pwd)
APP=${1:-$RUST/app/build/Sidekick.app}
fail() { echo "verify-sidekick: $*" >&2; exit 1; }

[ -d "$APP" ] || fail "bundle not found: $APP"
INFO=$APP/Contents/Info.plist
[ -f "$INFO" ] || fail "bundle has no Info.plist: $INFO"
plist() { /usr/libexec/PlistBuddy -c "Print :$1" "$INFO" 2>/dev/null; }
V=$(plist CFBundleShortVersionString) || fail "Info.plist has no CFBundleShortVersionString"
[[ $V =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "Info.plist version '$V' is not X.Y.Z"
BUNDLE_ID=$(plist CFBundleIdentifier || true)
[ "$BUNDLE_ID" = io.github.sidekick ] || fail "CFBundleIdentifier is '$BUNDLE_ID', not io.github.sidekick"
codesign --verify --deep --strict "$APP" 2>/dev/null || fail "codesign --verify --deep --strict failed"

APPBIN=$APP/Contents/MacOS/Sidekick
CLI=$APP/Contents/Resources/sidekick
[ -x "$APPBIN" ] || fail "app binary missing: $APPBIN"
[ -x "$CLI" ] || fail "bundled CLI missing: $CLI"
GV=$("$CLI" version 2>/dev/null) || fail "bundled CLI version failed"
[ "$GV" = "sidekick $V" ] || fail "bundled CLI says '$GV', Info.plist version is $V"
ROOT_CLI=$RUST/target/release/sidekick
[ -x "$ROOT_CLI" ] || fail "root CLI missing: $ROOT_CLI (run rust/app/build.sh first)"
RV=$("$ROOT_CLI" version 2>/dev/null) || fail "root CLI version failed"
[ "$RV" = "$GV" ] || fail "bundled CLI ($GV) != root CLI ($RV)"
"$APPBIN" --selftest >/dev/null || fail "Sidekick --selftest failed"

RUBY=$(find "$APP" -iname 'server.rb' -print 2>/dev/null | head -1)
[ -z "$RUBY" ] || fail "bundle still ships server.rb: $RUBY"

RE='/usr/bin/(ruby|python)|/usr/bin/env (ruby|python)|/usr/local/bin/(ruby|python)|/opt/homebrew/bin/(ruby|python)|python3? -m http\.server|-run -e httpd'
for b in "$APPBIN" "$CLI"; do
  HIT=$(strings -a "$b" | grep -E "$RE" | head -1 || true)
  [ -z "$HIT" ] || fail "release binary mentions a ruby/python server: $b: $HIT"
done

SRC_RE='Command::new\("(/usr/(local/)?bin/)?(ruby|python3?)"\)|/usr/(local/)?bin/(ruby|python3?)|/opt/homebrew/bin/(ruby|python3?)|-run -e httpd|python3? -m http\.server'
HIT=$(grep -rnE "$SRC_RE" "$RUST/src" "$RUST/app/src" | head -1 || true)
[ -z "$HIT" ] || fail "release source spawns a ruby/python web server: $HIT"

echo "verify-sidekick ok: Sidekick $V ($BUNDLE_ID), codesign, selftest, bundled CLI == root CLI ($RV), no server.rb, no ruby/python server spawn"
