#!/bin/bash
# Builds an application against the library's packaged crates, in release mode, and
# launches it: `verify-bundled`. The crates are unpacked from what `cargo package`
# makes, so a file that is not packaged is missed here and not by a customer.
#
#   tools/bundled.sh macos|windows|linux|iphone|ipad|tv|android|androidtv
#
# What it builds is removed again. KEEP=1 leaves it. SHOWN=file.png writes what is on the
# screen of a simulator, an emulator or a phone there, to be looked at. On a Mac the application is
# never seen and never comes to the front; the simulators and the emulators have no
# window. With ANDROID_SERIAL set, that device is used as it is and left running.
set -euo pipefail
cd "$(dirname "$0")/.."; ROOT=$PWD; WHICH=$1
OUT=$ROOT/target/bundled/$WHICH; DEVICE=""; EMULATOR=""
export CARGO_TARGET_DIR=$OUT/target CARGO_INCREMENTAL=0
cleanup() {
  [ -z "$DEVICE" ] || { xcrun simctl shutdown "$DEVICE" || true; xcrun simctl delete "$DEVICE"; } >/dev/null 2>&1
  [ -z "$EMULATOR" ] || { "$ADB" emu kill >/dev/null 2>&1 || true; wait "$EMULATOR" 2>/dev/null || true; }
  [ -n "${KEEP:-}" ] || rm -rf "$OUT"
}
trap cleanup EXIT
rm -rf "$OUT"; mkdir -p "$OUT/crates"
LOG=$OUT/said.txt; : > "$LOG"
heard() { # seconds
  for _ in $(seq 1 $(($1 * 2))); do
    if tr -d '\r' < "$LOG" | grep -E '^bundled: first frame [1-9][0-9]*x[1-9][0-9]*@[0-9.]+ things=([4-9]|[1-9][0-9]+) core='; then return 0; fi
    sleep 0.5
  done
  echo "FAILED: it did not draw"; tail -n 20 "$LOG"; exit 1
}

echo "packaging"
cargo package --workspace --exclude xtask --locked --no-verify --exclude-lockfile --allow-dirty --quiet
for file in "$CARGO_TARGET_DIR"/package/*.crate; do tar xzf "$file" -C "$OUT/crates"; done
APP=$OUT/app; cp -R tools/bundled "$APP"; cp Cargo.lock rust-toolchain.toml "$APP/"
{
  echo; echo "[patch.crates-io]"
  for crate in "$OUT"/crates/*/; do
    name=$(basename "$crate"); echo "${name%-0.1.0*} = { path = \"../crates/$name\" }"
  done
} >> "$APP/Cargo.toml"

build() { # target
  echo "building for $1"
  (cd "$APP" && cargo build --quiet --release --target "$1")
  BUILT=$CARGO_TARGET_DIR/$1/release
}
size() { echo "  $(du -k "$1" | cut -f1) KB: $(basename "$1")"; }

apple() { # device type, target, family
  build "$2"
  local app=$OUT/Tea.app; mkdir -p "$app"; cp "$BUILT/bundled" "$app/bundled"; size "$app/bundled"
  cat > "$app/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>bundled</string><key>CFBundleIdentifier</key><string>test.prismata.bundled</string>
<key>CFBundleName</key><string>Tea</string><key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0</string><key>CFBundleVersion</key><string>0</string>
<key>MinimumOSVersion</key><string>17.0</string><key>UIDeviceFamily</key><array><integer>$3</integer></array><key>UILaunchScreen</key><dict/>
<key>UIApplicationSceneManifest</key><dict><key>UIApplicationSupportsMultipleScenes</key><false/></dict>
</dict></plist>
P
  codesign -s - --force "$app" 2>/dev/null
  DEVICE=$(xcrun simctl create "prismata-bundled-$WHICH" "$1" 2>/dev/null)
  xcrun simctl bootstatus "$DEVICE" -b >/dev/null
  xcrun simctl install "$DEVICE" "$app"
  xcrun simctl launch --console-pty "$DEVICE" test.prismata.bundled >> "$LOG" 2>&1 &
  heard 90
  [ -z "${SHOWN:-}" ] || { sleep 2; xcrun simctl io "$DEVICE" screenshot "$SHOWN" >/dev/null 2>&1; }
}

android() { # virtual device, port
  local sdk=${ANDROID_HOME:-$HOME/Library/Android/sdk}; local tools=$sdk/build-tools/36.0.0
  local jar=$sdk/platforms/android-37.0/android.jar; ADB=$sdk/platform-tools/adb
  local ndk=${ANDROID_NDK_HOME:-$(ls -d "$sdk"/ndk/* | tail -1)}; local bin; bin=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)
  export JAVA_HOME="${JAVA_HOME:-/Applications/Android Studio.app/Contents/jbr/Contents/Home}"; PATH="$JAVA_HOME/bin:$PATH"
  export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$bin/aarch64-linux-android30-clang
  build aarch64-linux-android
  local apk=$OUT/apk; mkdir -p "$apk/classes" "$apk/lib/arm64-v8a"
  # The Java half comes out of the packages, too.
  find "$OUT/crates" -path '*/android/java/*' -name '*.java' ! -path '*/examples/*' > "$apk/java.txt"
  javac --release 17 -Xlint:-options -nowarn -cp "$jar" -d "$apk/classes" @"$apk/java.txt" 2>&1 | grep -v "^Note" || true
  find "$apk/classes" -name '*.class' -print0 | xargs -0 "$tools/d8" --release --min-api 30 --lib "$jar" --output "$apk"
  cp "$BUILT/libbundled.so" "$apk/lib/arm64-v8a/"; size "$apk/lib/arm64-v8a/libbundled.so"
  "$tools/aapt2" link -o "$apk/raw.apk" -I "$jar" --manifest "$APP/android/AndroidManifest.xml"
  (cd "$apk" && zip -q raw.apk classes.dex && zip -q -0 raw.apk lib/arm64-v8a/libbundled.so)
  "$tools/zipalign" -P 16 -f 4 "$apk/raw.apk" "$apk/tea.apk"
  "$tools/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android "$apk/tea.apk" 2>/dev/null
  if [ -z "${ANDROID_SERIAL:-}" ]; then
    export ANDROID_SERIAL=emulator-$2
    "$ADB" devices | grep -q "$ANDROID_SERIAL" && { echo "port $2 is in use"; exit 1; }
    "$sdk/emulator/emulator" -avd "$1" -port "$2" -read-only -no-window -no-audio -no-snapshot -no-boot-anim -gpu host -memory 4096 > "$OUT/emulator.log" 2>&1 &
    EMULATOR=$!
    "$ADB" wait-for-device
    until [ "$("$ADB" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do kill -0 "$EMULATOR"; sleep 2; done
  fi
  "$ADB" install -r "$apk/tea.apk" >/dev/null; "$ADB" logcat -c
  "$ADB" shell am start -n prismata.bundled/prismata.shell.PrismataActivity >/dev/null
  for _ in $(seq 1 60); do "$ADB" logcat -d -s bundled:I | sed 's/^.*\(bundled: first frame\)/\1/' > "$LOG"; grep -q "first frame" "$LOG" && break; sleep 0.5; done
  heard 1 || { "$ADB" logcat -d -s AndroidRuntime:E | tail -20; exit 1; }
  [ -z "${SHOWN:-}" ] || { sleep 2; "$ADB" exec-out screencap -p > "$SHOWN"; }
  # Nothing of it stays on a device that was there before.
  "$ADB" uninstall prismata.bundled >/dev/null
}

waits() { # seconds pattern
  for _ in $(seq 1 $(($1 * 4))); do tr -d '\r' < "$LOG" | grep -qE "$2" && return 0; sleep 0.25; done
  echo "FAILED: nothing said \"$2\""; tail -n 20 "$LOG"; exit 1
}
# How long the processor has worked for it, in hundredths of a second.
worked() { # process
  case $WHICH in
    windows) powershell.exe -NoProfile -Command '[int]((Get-Process bundled).TotalProcessorTime.TotalMilliseconds / 10)' | tr -d '\r' ;;
    linux) awk '{ print $14 + $15 }' "/proc/$1/stat" ;;
    *) ps -o cputime= -p "$1" | tr -d ' ' | awk -F'[:.]' '{ print $1 * 6000 + $2 * 100 + $3 }' ;;
  esac
}

desktop() { # target, environment...
  build "$1"; shift
  local file=$BUILT/bundled; [ -f "$file" ] || file=$file.exe; size "$file"
  env BUNDLED_RESTS=1 "$@" "$file" > "$LOG" 2>&1 & local running=$!
  heard 60
  # Ten seconds at rest: no frame, and next to no work (verify-idle).
  waits 30 '^bundled: rests'; local work; work=$(worked $running)
  waits 15 '^bundled: rested'; work=$(( $(worked $running) - work ))
  tr -d '\r' < "$LOG" | grep -q '^bundled: rested frames=0$' || { echo "FAILED at rest"; grep rested "$LOG"; exit 1; }
  [ "$work" -le 5 ] || { echo "FAILED at rest: it worked for $work hundredths of a second"; exit 1; }
  echo "  at rest for ten seconds: no frame, and $work hundredths of a second of work"
  # And it ends by itself, without a fault.
  for _ in $(seq 1 40); do kill -0 $running 2>/dev/null || break; sleep 0.5; done
  kill -0 $running 2>/dev/null && { echo "FAILED: it did not end"; kill $running; exit 1; }
  wait $running || { echo "FAILED: it ended with a fault"; tail -n 20 "$LOG"; exit 1; }
}

HOST=$(rustc -vV | sed -n 's/^host: //p')
case $WHICH in
  macos) desktop "$HOST" BUNDLED_BEHIND=1 ;;
  windows) desktop "$HOST" ;;
  linux) desktop "$HOST" ;;
  iphone) apple "iPhone 17" aarch64-apple-ios-sim 1 ;;
  ipad) apple "iPad Pro 11-inch (M5)" aarch64-apple-ios-sim 2 ;;
  tv) apple "Apple TV 4K (3rd generation)" aarch64-apple-tvos-sim 3 ;;
  android) android Medium_Phone_API_37.0 5596 ;;
  androidtv) android Prismata_TV 5598 ;;
  *) echo "unknown: $WHICH"; exit 2 ;;
esac
echo "bundled $WHICH: passed"
