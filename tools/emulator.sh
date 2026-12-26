#!/bin/bash
# Checks prismata-platform's Android backend in an emulator with no window. The
# virtual device is opened read-only, so nothing done here is kept in it.
#
#   tools/emulator.sh AVD [phone|tv]     an AVD of `emulator -list-avds`
set -euo pipefail
cd "$(dirname "$0")/.."
AVD=$1; KIND=${2:-phone}
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}; TOOLS=$SDK/build-tools/36.0.0
JAR=$SDK/platforms/android-37.0/android.jar; ADB=$SDK/platform-tools/adb
NDK=${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | tail -1)}; BIN=$(echo "$NDK"/toolchains/llvm/prebuilt/*/bin)
export JAVA_HOME="${JAVA_HOME:-/Applications/Android Studio.app/Contents/jbr/Contents/Home}"; PATH="$JAVA_HOME/bin:$PATH"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$BIN/aarch64-linux-android30-clang
OUT=$PWD/target/emulator; P=crates/prismata-platform
PORT=5590; export ANDROID_SERIAL=emulator-$PORT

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

"$ADB" devices | grep -q "$ANDROID_SERIAL" && { echo "port $PORT is in use"; exit 1; }
"$SDK/emulator/emulator" -avd "$AVD" -port $PORT -read-only -no-window -no-audio -no-snapshot -no-boot-anim > "$OUT/emulator.log" 2>&1 &
EMULATOR=$!
trap '"$ADB" emu kill >/dev/null 2>&1 || true; wait $EMULATOR 2>/dev/null || true' EXIT
echo "starting $AVD"
"$ADB" wait-for-device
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

"$ADB" install -r "$OUT/app/probe.apk" >/dev/null
"$ADB" shell cmd uimode night no >/dev/null
"$ADB" logcat -c; tell; heard '^ready'
grep -E '^(capabilities|settings)' "$OUT/said.txt" | sed 's/^/  /'
heard '^settings .*scheme: Some\(Light\).*reduced_motion: Some\(false\)'
[ "$KIND" = tv ] && heard '^capabilities .*AndroidTv' || heard '^capabilities .*system: Android,'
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

"$ADB" logcat -c; tell --es stop now; heard '^stopped'
"$ADB" shell cmd uimode night no >/dev/null; sleep 2; said > "$OUT/said.txt"
! grep -q '^changed' "$OUT/said.txt" || { echo "FAILED: told after it stopped"; exit 1; }
echo "  silent once stopped"
echo "emulator: passed"
