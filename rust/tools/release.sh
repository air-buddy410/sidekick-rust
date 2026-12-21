#!/bin/bash
# Build the Sidekick release: Sidekick-<V>.zip, Sidekick-<V>.dmg (ad hoc signed, not notarized) + SHA256SUMS.
# Usage: rust/tools/release.sh [out-dir]   (default: rust/app/build/release). Version (V) comes from
# rust/app/Resources/Info.plist; rust/Cargo.toml (CLI) and rust/app/Cargo.toml (app) must match it.
set -euo pipefail

RUST=$(cd "$(dirname "$0")/.." && pwd)
ROOT=$(git -C "$RUST" rev-parse --show-toplevel)
cd "$ROOT"
fail() { echo "release contract: $*" >&2; exit 1; }

V=$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" rust/app/Resources/Info.plist) || fail "cannot read CFBundleShortVersionString"
[[ $V =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "version $V is not X.Y.Z (tag must be v$V)"
cargo_v() { sed -n 's/^version = "\([^"]*\)"$/\1/p' "$1" | head -1; }
for f in rust/Cargo.toml rust/app/Cargo.toml; do
  c=$(cargo_v "$f")
  [ "$c" = "$V" ] || fail "$f version '$c' != Info.plist $V"
done

OUT=${1:-rust/app/build/release}
[ -n "$OUT" ] && [ "$OUT" != / ] || fail "bad out dir: '$OUT'"
rm -rf -- "$OUT"; mkdir -p "$OUT"
rust/app/build.sh
APP=rust/app/build/Sidekick.app
codesign --verify --deep --strict "$APP" || fail "codesign --verify --deep --strict failed for $APP"
"$APP/Contents/MacOS/Sidekick" --selftest || fail "Sidekick --selftest failed"
rust/tools/verify-sidekick.sh "$APP" || fail "verify-sidekick failed for $APP"

ditto -c -k --keepParent --norsrc "$APP" "$OUT/Sidekick-$V.zip"
S=$(mktemp -d); trap 'rm -rf "$S"' EXIT
ditto --norsrc "$APP" "$S/Sidekick.app"; ln -s /Applications "$S/Applications"
hdiutil create -quiet -volname "Sidekick $V" -srcfolder "$S" -fs HFS+ -format UDZO -ov "$OUT/Sidekick-$V.dmg"
(cd "$OUT" && shasum -a 256 Sidekick-"$V".zip Sidekick-"$V".dmg > SHA256SUMS && cat SHA256SUMS)

# What `sidekick update` will accept (update.rs, U82-U84), checked before anyone uploads it:
T=$(git tag --points-at HEAD | grep '^v' || true)
[ -z "$T" ] || [ "$T" = "v$V" ] || fail "HEAD is tagged $T, not v$V"
[ "$(ls "$OUT" | tr '\n' ' ')" = "SHA256SUMS Sidekick-$V.dmg Sidekick-$V.zip " ] || fail "assets must be exactly Sidekick-$V.zip, Sidekick-$V.dmg, SHA256SUMS"
[ "$(wc -l < "$OUT/SHA256SUMS" | tr -d ' ')" = 2 ] \
  && grep -Eq "^[0-9a-f]{64}  Sidekick-$V\.zip$" "$OUT/SHA256SUMS" \
  && grep -Eq "^[0-9a-f]{64}  Sidekick-$V\.dmg$" "$OUT/SHA256SUMS" \
  || fail "SHA256SUMS lines must be '<sha256>  Sidekick-$V.zip|dmg'"
Z=$OUT/Sidekick-$V.zip
L=$(zipinfo -1 "$Z")
[ -n "$L" ] && [ "$(printf '%s\n' "$L" | cut -d/ -f1 | sort -u)" = Sidekick.app ] || fail "the zip must hold Sidekick.app only"
printf '%s\n' "$L" | awk -F/ '{for (i=1; i<=NF; i++) if ($i == "..") exit 1}' || fail "the zip has a .. path"
if zipinfo "$Z" | grep -q '^l'; then fail "the zip has a symlink"; fi
echo "release contract ok: tag v$V, assets, SHA256SUMS"
