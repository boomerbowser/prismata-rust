#!/bin/bash
# Runs prismata-shell's probe as an application on a phone, a tablet and a
# television, in simulators made for the run and deleted after it. It types,
# leaves and comes back, turns the device, and counts frames: at rest none is
# drawn in ten seconds (verify-idle). Nothing is shown on this machine's screen.
#
#   tools/shell.sh iphone|ipad|tv      they may run at once
set -euo pipefail
cd "$(dirname "$0")/.."
which=$1; TARGET=${CARGO_TARGET_DIR:-$PWD/target}; OUT=$TARGET/shell/$which; mkdir -p "$OUT"
LOG=$OUT/said.log; : > "$LOG"; DEVICE=""; FROM=1
cleanup() { exec 3>&- || true; [ -z "$DEVICE" ] || { xcrun simctl shutdown "$DEVICE" || true; xcrun simctl delete "$DEVICE"; } >/dev/null 2>&1; }
trap cleanup EXIT

heard() { # what pattern
  for _ in $(seq 1 60); do
    if tail -n "+$FROM" "$LOG" | tr -d '\r' | grep -qE "$2"; then echo "  ok $1"; return 0; fi
    sleep 0.5
  done
  echo "FAILED $1: nothing said \"$2\""; tail -n 25 "$LOG" | cut -c1-300; exit 1
}
mark() { FROM=$(( $(wc -l < "$LOG") + 1 )); }
tell() { mark; echo "$1" >&3; }
frames() { grep -c ': frame ' "$LOG" || true; }
# How long the processor has worked for it, in hundredths of a second.
worked() { ps -o cputime= -p "$(pgrep -f "$DEVICE.*probe.app/probe" | head -1)" | tr -d ' ' | awk -F'[:.]' '{ print $1 * 6000 + $2 * 100 + $3 }'; }
idle() { # what
  local before=-1; until [ "$(frames)" = "$before" ]; do before=$(frames); sleep 2; done; local work; work=$(worked); sleep 10; local after; after=$(frames)
  work=$(( $(worked) - work ))
  # A display's clock that is left running draws nothing, and wakes the device all the same.
  [ $work -le 3 ] || { echo "FAILED $1: it worked for $work hundredths of a second"; exit 1; }
  [ "$before" = "$after" ] || { echo "FAILED $1: $((after - before)) frames in ten seconds"; exit 1; }
  echo "  ok $1: no frame in ten seconds, and $work hundredths of a second of work"
}

case $which in
  iphone) TYPE="iPhone 17"; TRIPLE=aarch64-apple-ios-sim; FAMILY="<integer>1</integer>"; MANY=false ;;
  ipad) TYPE="iPad Pro 11-inch (M5)"; TRIPLE=aarch64-apple-ios-sim; FAMILY="<integer>2</integer>"; MANY=true ;;
  tv) TYPE="Apple TV 4K (3rd generation)"; TRIPLE=aarch64-apple-tvos-sim; FAMILY="<integer>3</integer>"; MANY=false ;;
  *) echo "unknown: $which"; exit 2 ;;
esac
echo "$which"
cargo build -q -p prismata-shell --example touch --target $TRIPLE
APP=$OUT/probe.app; rm -rf "$APP"; mkdir -p "$APP"; cp "$TARGET/$TRIPLE/debug/examples/touch" "$APP/probe"
cat > "$APP/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>probe</string><key>CFBundleIdentifier</key><string>test.prismata.shell</string>
<key>CFBundleName</key><string>probe</string><key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0</string><key>CFBundleVersion</key><string>0</string>
<key>MinimumOSVersion</key><string>17.0</string><key>UIDeviceFamily</key><array>$FAMILY</array><key>UILaunchScreen</key><dict/>
<key>UISupportedInterfaceOrientations</key><array><string>UIInterfaceOrientationPortrait</string><string>UIInterfaceOrientationPortraitUpsideDown</string><string>UIInterfaceOrientationLandscapeLeft</string><string>UIInterfaceOrientationLandscapeRight</string></array>
<key>UIApplicationSceneManifest</key><dict><key>UIApplicationSupportsMultipleScenes</key><$MANY/></dict>
</dict></plist>
P
codesign -s - --force "$APP" 2>/dev/null
DEVICE=$(xcrun simctl create "prismata-shell-$which" "$TYPE")
xcrun simctl bootstatus "$DEVICE" -b >/dev/null
[ $which = tv ] || xcrun simctl ui "$DEVICE" appearance light
xcrun simctl install "$DEVICE" "$APP"
rm -f "$OUT/in"; mkfifo "$OUT/in"
xcrun simctl launch --console-pty "$DEVICE" test.prismata.shell "$OUT/in" -AppleLanguages "(ja-JP)" >> "$LOG" 2>&1 &
exec 3<> "$OUT/in"

heard "a window with a surface" '^one: surface true'
heard "draws it" '^one: frame [0-9]+ [1-9][0-9]+x[1-9][0-9]+@[23] dark='
heard "knows the person's language" '^one: frame .* reads=ja-JP'
idle "rests"
tell "work Milk"
heard "takes work from another thread" '^one: name="" notes="Milk"'
heard "and draws it" '^one: frame'
if [ $which != tv ]; then
  tell "type Tea"
  heard "types" '^one: name="Tea" notes="Milk"'
  mark; xcrun simctl ui "$DEVICE" appearance dark
  heard "goes dark" '^one: frame .*dark=true'
fi
tell short
heard "is told that memory is short" '^one: spares memory'
# An iPad does not turn for an application whose windows can be of any size.
if [ $which = iphone ]; then
  tell turn
  heard "turns, and keeps what was typed" '^one: frame [0-9]+ [0-9]{3,4}x[0-9]{2,3}@'
fi
if [ $which = ipad ]; then
  tell open
  heard "opens a second window" '^two: surface true'
  heard "and draws it" '^two: frame'
fi
# Another application is in front, and this one is not seen.
mark; xcrun simctl launch "$DEVICE" com.apple.$([ $which = tv ] && echo TVSettings || echo Preferences) >/dev/null
for n in $(seq 1 60); do
  echo where >&3; sleep 0.5
  tail -n "+$FROM" "$LOG" | grep -q '^behind' && break
  [ "$n" != 60 ] || { echo "FAILED: it does not go to the background"; exit 1; }
done
sleep 1; before=$(frames)
tell "work Eggs"; sleep 3
[ "$(frames)" = "$before" ] || { echo "FAILED: it draws what nobody sees"; exit 1; }
echo "  ok draws nothing in the background"
mark; xcrun simctl launch "$DEVICE" test.prismata.shell >/dev/null
# An iPad shows the window that was in front last.
heard "comes back, and is drawn" '^(one|two): frame'
idle "rests again"
grep -q panicked "$LOG" && { echo FAILED; grep -A4 panicked "$LOG"; exit 1; }
tail -n 1 "$LOG" | cut -c1-200
echo "shell $which: passed"
