#!/bin/bash
# Build Sidekick.app from Rust without Xcode or swiftc: cargo → bundle → icons (actool) → ad-hoc signature → selftest.
set -euo pipefail
cd "$(dirname "$0")"
B=build; APP=$B/Sidekick.app; C=$APP/Contents; T=../target/release
(cd .. && cargo build --release --workspace)   # the CLI and the app
rm -rf "$APP"; mkdir -p "$C/MacOS" "$C/Resources"
# bin name sidekick-app: on a case-insensitive volume target/release/Sidekick would be the CLI's file
cp "$T/sidekick-app" "$C/MacOS/Sidekick"
cp Resources/Info.plist "$C/"
# Assets.car (AccentColor, layered AppIcon for macOS 26); without actool the hand-drawn .icns still carries the icon
xcrun actool Resources/Assets.xcassets Resources/AppIcon.icon --app-icon AppIcon --compile "$C/Resources" --platform macosx \
  --minimum-deployment-target 14.0 --output-partial-info-plist "$B/assets.plist" >/dev/null \
  || echo "actool failed: AppIcon.icns only" >&2
# macOS 14-15 read CFBundleIconFile: actool's fallback .icns stops at 256 px, so ship the hand-drawn one over it
cp Resources/AppIcon.icns "$C/Resources/"
cp Resources/Localizable.xcstrings "$C/Resources/"   # t() reads the catalog itself
# the app runs its own copy of the CLI: a CLI on an external drive would need the removable-volume permission first
cp "$T/sidekick" "$C/Resources/sidekick"
mkdir -p "$C/Resources/web"; cp ../web/index.html ../web/server.rb "$C/Resources/web/"   # watch serves web/ next to the CLI
codesign --force --sign - --options runtime "$APP"
"$C/MacOS/Sidekick" --selftest
echo "ok $APP"
