#!/bin/bash
# Checks prismata-platform's Android backend in an emulator with no window. The
# virtual device is opened read-only, so nothing done here is kept in it.
#
#   tools/emulator.sh AVD [phone|tv|panels]     an AVD of `emulator -list-avds`;
#                                               `panels` is a phone's panels alone
# With ANDROID_SERIAL set, that emulator is used as it is, and left running.
set -euo pipefail
cd "$(dirname "$0")/.."
AVD=$1; KIND=${2:-phone}
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}; TOOLS=$SDK/build-tools/36.0.0
JAR=$SDK/platforms/android-37.0/android.jar; ADB=$SDK/platform-tools/adb
NDK=${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | tail -1)}; BIN=$(echo "$NDK"/toolchains/llvm/prebuilt/*/bin)
export JAVA_HOME="${JAVA_HOME:-/Applications/Android Studio.app/Contents/jbr/Contents/Home}"; PATH="$JAVA_HOME/bin:$PATH"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$BIN/aarch64-linux-android30-clang
OUT=$PWD/target/emulator; P=crates/prismata-platform
PORT=5590; RUNNING=${ANDROID_SERIAL:-}; export ANDROID_SERIAL=${RUNNING:-emulator-$PORT}

echo "building"
cargo build -q -p prismata-platform --example android --target aarch64-linux-android
rm -rf "$OUT/app"; mkdir -p "$OUT/app/classes" "$OUT/app/lib/arm64-v8a"
javac --release 17 -Xlint:-options -cp "$JAR" -d "$OUT/app/classes" $P/android/java/prismata/platform/*.java $P/examples/android/java/prismata/probe/*.java
find "$OUT/app/classes" -name '*.class' -print0 | xargs -0 "$TOOLS/d8" --min-api 30 --lib "$JAR" --output "$OUT/app"
"$BIN/llvm-strip" -o "$OUT/app/lib/arm64-v8a/libandroid_probe.so" target/aarch64-linux-android/debug/examples/libandroid.so
"$TOOLS/aapt2" link -o "$OUT/app/raw.apk" -I "$JAR" --manifest $P/examples/android/AndroidManifest.xml
(cd "$OUT/app" && zip -q raw.apk classes.dex && zip -q -0 raw.apk lib/arm64-v8a/libandroid_probe.so)
"$TOOLS/zipalign" -P 16 -f 4 "$OUT/app/raw.apk" "$OUT/app/probe.apk"
"$TOOLS/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android "$OUT/app/probe.apk"

if [ -z "$RUNNING" ]; then
"$ADB" devices | grep -q "$ANDROID_SERIAL" && { echo "port $PORT is in use"; exit 1; }
"$SDK/emulator/emulator" -avd "$AVD" -port $PORT -read-only -no-window -no-audio -no-snapshot -no-boot-anim -gpu host -memory 4096 > "$OUT/emulator.log" 2>&1 &
EMULATOR=$!
trap '"$ADB" emu kill >/dev/null 2>&1 || true; wait $EMULATOR 2>/dev/null || true' EXIT
echo "starting $AVD"
"$ADB" wait-for-device
fi
until [ "$("$ADB" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do kill -0 $EMULATOR || { tail -5 "$OUT/emulator.log"; exit 1; }; sleep 2; done

said() { "$ADB" logcat -d -s prismata:I | sed 's/^.*prismata: //' | tr -d '\r'; }
heard() { # pattern
  for _ in $(seq 1 120); do said > "$OUT/said.txt"; grep -qE "$1" "$OUT/said.txt" && return 0; sleep 0.5; done
  echo "FAILED: nothing said \"$1\""; tail -n 8 "$OUT/said.txt" | cut -c1-400; "$ADB" logcat -d -s AndroidRuntime:E | tail -15; exit 1
}
change() { # pattern command...
  local want=$1; shift; "$ADB" logcat -c; "$@" >/dev/null; heard "$want"; echo "  told: $want"
}
tell() { "$ADB" shell am start -n prismata.probe/.Probe "$@" >/dev/null; }

# A busy Mac makes a slow emulator, whose own warnings would cover the panels.
"$ADB" shell settings put global hide_error_dialogs 1
"$ADB" install -r "$OUT/app/probe.apk" >/dev/null
# An emulator that was running may have been left as an earlier run made it.
"$ADB" shell am force-stop prismata.probe; "$ADB" shell pm clear prismata.probe >/dev/null
"$ADB" shell settings put global animator_duration_scale 1; "$ADB" shell settings put system font_scale 1.0
"$ADB" shell settings put secure contrast_level 0; "$ADB" shell settings put secure high_text_contrast_enabled 0
"$ADB" shell cmd uimode night no >/dev/null
"$ADB" logcat -c; tell; heard '^ready'
grep -E '^(capabilities|settings)' "$OUT/said.txt" | sed 's/^/  /'
heard '^settings .*scheme: Some\(Light\).*reduced_motion: Some\(false\)'
[ "$KIND" = tv ] && heard '^capabilities .*AndroidTv' || heard '^capabilities .*system: Android,'
if [ "$KIND" != panels ]; then
change '^changed .*scheme: Some\(Dark\)' "$ADB" shell cmd uimode night yes
change '^changed .*reduced_motion: Some\(true\)' "$ADB" shell settings put global animator_duration_scale 0
change '^changed .*text_scale: Some\(1\.[23]' "$ADB" shell settings put system font_scale 1.3
"$ADB" shell dumpsys battery unplug >/dev/null
# Android refuses battery saver while it still believes it is charging.
[ "$KIND" = tv ] || until "$ADB" shell dumpsys power | grep -q 'mIsPowered=false'; do sleep 1; done
[ "$KIND" = tv ] || change '^changed .*power_saving: Some\(true\)' "$ADB" shell cmd power set-mode 1
[ "$KIND" = tv ] || change '^changed .*heat: Some\(Hot\)' "$ADB" shell cmd thermalservice override-status 3
"$ADB" shell settings put secure high_text_contrast_enabled 0
change '^changed .*more_contrast: Some\(true\)' "$ADB" shell settings put secure high_text_contrast_enabled 1
if [ "$KIND" != tv ]; then # A television has no contrast level, no battery and no heat to override.
  change '^changed .*more_contrast: Some\(false\)' "$ADB" shell settings put secure high_text_contrast_enabled 0
  change '^changed .*more_contrast: Some\(true\)' "$ADB" shell settings put secure contrast_level 0.5
fi

"$ADB" logcat -c; tell --es play all; heard '^played'
grep '^cue' "$OUT/said.txt" | sed 's/^/  /'
"$ADB" shell dumpsys vibrator_manager > "$OUT/vibrator.txt"
echo "  vibrations the system lists as this probe's touch feedback: $(grep -c 'prismata.probe' "$OUT/vibrator.txt" || true)"

fi

# Presses what has this text or description, once it is on the screen and holds still.
press() {
  local at before=""
  for _ in $(seq 1 45); do
    "$ADB" exec-out uiautomator dump /dev/tty 2>/dev/null | tr '>' '\n' > "$OUT/screen.txt" || true
    at=$(grep -E "(text|content-desc)=\"$1\"" "$OUT/screen.txt" | head -1 | sed -nE 's/.*bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]".*/\1 \2 \3 \4/p' || true)
    if [ -n "$at" ] && [ "$at" = "$before" ]; then set -- $at; "$ADB" shell input tap $((($1 + $3) / 2)) $((($2 + $4) / 2)); return 0; fi
    before=$at; sleep 1
  done
  echo "FAILED: \"$1\" is not on the screen"; "$ADB" exec-out screencap -p > "$OUT/screen.png"; grep -oE '(text|content-desc)="[^"]+"' "$OUT/screen.txt" | head -30; exit 1
}
# Waits until something stands in front of the probe.
covered() {
  for _ in $(seq 1 20); do "$ADB" shell dumpsys window | grep mCurrentFocus | grep -q 'prismata.probe/' || { sleep 1; return 0; }; sleep 1; done
}
panel() { # name pattern [what to press...]
  local name=$1 want=$2; shift 2; "$ADB" logcat -c; tell --es open "$name"; sleep 3
  for what in "$@"; do if [ "$what" = back ]; then covered; "$ADB" shell input keyevent BACK; sleep 1; else press "$what"; sleep 2; fi; done
  heard "$want"; echo "  $name: $(grep -E '^(reply|used)' "$OUT/said.txt" | tr '\n' ' ' | cut -c1-260)"
}
if [ "$KIND" != tv ]; then
  "$ADB" shell cmd thermalservice reset >/dev/null; "$ADB" shell cmd power set-mode 0 >/dev/null; "$ADB" shell dumpsys battery reset >/dev/null
  "$ADB" shell settings put global animator_duration_scale 0
  panel notify '^reply notify Ok\(Done\)' Allow
  panel save '^used List.*txt Ok\("5 bytes' SAVE
  panel file '^used List.*txt Ok\("5 bytes' List.txt
  panel file '^reply file Err\(Cancelled\)' back
  panel share '^reply share Err\(Cancelled\)' back
  panel share '^reply share Ok\(Done\)' Chrome; tell; sleep 2
  panel print '^reply print Err\(Cancelled\)' back
  panel confirm '^reply confirm Err\(NothingSetUp\)'
fi

"$ADB" logcat -c; tell --es stop now; heard '^stopped'
"$ADB" shell cmd uimode night no >/dev/null; sleep 2; said > "$OUT/said.txt"
! grep -q '^changed' "$OUT/said.txt" || { echo "FAILED: told after it stopped"; exit 1; }
echo "  silent once stopped"
echo "emulator: passed"
