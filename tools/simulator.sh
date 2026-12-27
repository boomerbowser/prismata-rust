#!/bin/bash
# Checks prismata-platform's iPhone, iPad and Apple TV backends in simulators
# made for the run and deleted after it. Nothing is shown on screen.
#
# Then it puts the library's own screen in each, and asks what the system would
# ask of its keyboard and its screen reader (F-11).
#
#   tools/simulator.sh            all three
#   tools/simulator.sh iphone     one of: iphone ipad tv. Two may run at once
#
# The probe also opens one panel: xcrun simctl launch DEVICE test.prismata.probe --open file
# (file folder save photos share print notify confirm).
set -euo pipefail
cd "$(dirname "$0")/.."
TARGET=${CARGO_TARGET_DIR:-target}; OUT=$TARGET/simulator; mkdir -p "$OUT"
DEVICE=""
cleanup() { [ -z "$DEVICE" ] || { xcrun simctl shutdown "$DEVICE" || true; xcrun simctl delete "$DEVICE"; } >/dev/null 2>&1; DEVICE=""; }
trap cleanup EXIT

bundle() { # target family example
  cargo build -q -p prismata-platform --example "$3" --target "$1"
  APP="$OUT/$which/probe.app"; rm -rf "$APP"; mkdir -p "$APP"; cp "$TARGET/$1/debug/examples/$3" "$APP/probe"
  cat > "$APP/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>probe</string><key>CFBundleIdentifier</key><string>test.prismata.probe</string>
<key>CFBundleName</key><string>probe</string><key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0</string><key>CFBundleVersion</key><string>0</string>
<key>MinimumOSVersion</key><string>17.0</string><key>UIDeviceFamily</key><array>$2</array><key>UILaunchScreen</key><dict/>
<key>UIApplicationSceneManifest</key><dict><key>UIApplicationSupportsMultipleScenes</key><false/><key>UISceneConfigurations</key><dict><key>UIWindowSceneSessionRoleApplication</key><array><dict><key>UISceneConfigurationName</key><string>Default</string><key>UISceneDelegateClassName</key><string>PrismataProbeScene</string></dict></array></dict></dict>
</dict></plist>
P
  codesign -s - --force "$APP" 2>/dev/null
}

# Waits for a line of the log to match, from line FROM on.
heard() { # pattern
  for _ in $(seq 1 120); do
    if tail -n "+$FROM" "$LOG" 2>/dev/null | grep -qE "$1"; then return 0; fi
    sleep 0.5
  done
  echo "FAILED: nothing said \"$1\""; tail -n 12 "$LOG" | cut -c1-400; exit 1
}
change() { # pattern command...
  local want=$1; shift; FROM=$(( $(wc -l < "$LOG") + 1 )); "$@" >/dev/null; heard "$want"; echo "  told: $want"
}

check() { # name type target family
  echo "$1"
  bundle "$3" "$4" touch
  DEVICE=$(xcrun simctl create "prismata-rust-$1" "$2")
  xcrun simctl bootstatus "$DEVICE" -b >/dev/null
  # simctl changes nothing on an Apple TV, so there the settings are only read.
  [ "$1" = tv ] || xcrun simctl ui "$DEVICE" appearance light
  xcrun simctl install "$DEVICE" "$APP"
  LOG="$OUT/$1.log"; : > "$LOG"; FROM=1
  xcrun simctl launch --console-pty "$DEVICE" test.prismata.probe >> "$LOG" 2>&1 &
  heard '^ready'
  FROM=1; heard '^settings .*scheme: Some\((Light|Dark)\).*reduced_motion: Some\(false\)'
  if [ "$1" != tv ]; then
    change '^changed .*scheme: Some\(Dark\)' xcrun simctl ui "$DEVICE" appearance dark
    FROM=1; heard '^settings .*text_scale: Some\(1\.0\)'
    change '^changed .*text_scale: Some\((1\.[1-9]|[2-9])' xcrun simctl ui "$DEVICE" content_size accessibility-large
    change '^changed .*more_contrast: Some\(true\)' xcrun simctl ui "$DEVICE" increase_contrast enabled
    [ "$(grep -cE '^cue [a-z-]+ Ok\([1-9]' "$LOG")" = 16 ] || { echo "FAILED: a pattern was not taken"; grep ^cue "$LOG"; exit 1; }
    ! grep -E '^cue .*Failed' "$LOG" || { echo "FAILED: a cue failed"; exit 1; }
    echo "  taken: all 16 patterns"
  else
    FROM=1; heard '^settings .*text_scale: None.*power_saving: None'
    echo "  read: the settings"
    # The system says what a field of its own is only while something reads.
    for key in AccessibilityEnabled ApplicationAccessibilityEnabled; do xcrun simctl spawn "$DEVICE" defaults write com.apple.Accessibility $key -bool true; done
  fi
  xcrun simctl terminate "$DEVICE" test.prismata.probe >/dev/null 2>&1 || true
  bundle "$3" "$4" "$([ "$1" = tv ] && echo tv_screen || echo touch_screen)"
  xcrun simctl install "$DEVICE" "$APP"
  LOG="$OUT/$1-screen.log"; : > "$LOG"; FROM=1
  xcrun simctl launch --console-pty "$DEVICE" test.prismata.probe --script >> "$LOG" 2>&1 &
  heard '^script done|panicked'
  ! grep -A4 panicked "$LOG" || { echo "FAILED: the screen's script"; exit 1; }
  grep '^ok' "$LOG" | sed 's/^/  /'
  cleanup
}

for which in ${1:-iphone ipad tv}; do
  case $which in
    iphone) check iphone "iPhone 17" aarch64-apple-ios-sim "<integer>1</integer>" ;;
    ipad) check ipad "iPad Pro 11-inch (M5)" aarch64-apple-ios-sim "<integer>2</integer>" ;;
    tv) check tv "Apple TV 4K (3rd generation)" aarch64-apple-tvos-sim "<integer>3</integer>" ;;
    *) echo "unknown: $which"; exit 2 ;;
  esac
done
echo "simulator: passed"
