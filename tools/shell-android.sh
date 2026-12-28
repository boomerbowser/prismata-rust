#!/bin/bash
# Runs prismata-shell's probe as an application on Android, in an emulator with no
# window, opened read-only. It types, leaves and comes back, turns the device,
# goes back and begins again, and counts frames: at rest none is drawn in ten
# seconds (verify-idle).
#
#   tools/shell-android.sh AVD phone|tv      AVD is one of `emulator -list-avds`
#
# With ANDROID_SERIAL set, that device is used as it is, and left running.
set -euo pipefail
cd "$(dirname "$0")/.."
AVD=$1; KIND=$2
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}; TOOLS=$SDK/build-tools/36.0.0
JAR=$SDK/platforms/android-37.0/android.jar; ADB=$SDK/platform-tools/adb
NDK=${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | tail -1)}; BIN=$(echo "$NDK"/toolchains/llvm/prebuilt/*/bin)
export JAVA_HOME="${JAVA_HOME:-/Applications/Android Studio.app/Contents/jbr/Contents/Home}"; PATH="$JAVA_HOME/bin:$PATH"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$BIN/aarch64-linux-android30-clang
TARGET=${CARGO_TARGET_DIR:-$PWD/target}; OUT=$TARGET/shell/android-$KIND; S=crates/prismata-shell
PORT=$([ "$KIND" = tv ] && echo 5594 || echo 5592); WIRE=$((PORT + 100))
RUNNING=${ANDROID_SERIAL:-}; export ANDROID_SERIAL=${RUNNING:-emulator-$PORT}
APP=prismata.shell.probe; ACTIVITY=$APP/prismata.shell.PrismataActivity

echo "android $KIND"
cargo build -q -p prismata-shell --example android --target aarch64-linux-android
rm -rf "$OUT"; mkdir -p "$OUT/classes" "$OUT/lib/arm64-v8a"
javac --release 17 -Xlint:-options -cp "$JAR" -d "$OUT/classes" crates/prismata-platform/android/java/prismata/platform/*.java $S/android/java/prismata/shell/*.java
find "$OUT/classes" -name '*.class' -print0 | xargs -0 "$TOOLS/d8" --min-api 30 --lib "$JAR" --output "$OUT"
"$BIN/llvm-strip" -o "$OUT/lib/arm64-v8a/libshell_probe.so" "$TARGET/aarch64-linux-android/debug/examples/libandroid.so"
"$TOOLS/aapt2" link -o "$OUT/raw.apk" -I "$JAR" --manifest $S/examples/android/AndroidManifest.xml
(cd "$OUT" && zip -q raw.apk classes.dex && zip -q -0 raw.apk lib/arm64-v8a/libshell_probe.so)
"$TOOLS/zipalign" -P 16 -f 4 "$OUT/raw.apk" "$OUT/probe.apk"
"$TOOLS/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android "$OUT/probe.apk"

if [ -z "$RUNNING" ]; then
  "$ADB" devices | grep -q "$ANDROID_SERIAL" && { echo "port $PORT is in use"; exit 1; }
  "$SDK/emulator/emulator" -avd "$AVD" -port $PORT -read-only -no-window -no-audio -no-snapshot -no-boot-anim -gpu host -memory 4096 > "$OUT/emulator.log" 2>&1 &
  EMULATOR=$!
  trap '"$ADB" emu kill >/dev/null 2>&1 || true; wait $EMULATOR 2>/dev/null || true' EXIT
  "$ADB" wait-for-device
  until [ "$("$ADB" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do kill -0 $EMULATOR || { tail -5 "$OUT/emulator.log"; exit 1; }; sleep 2; done
fi

said() { "$ADB" logcat -d -s prismata:I | sed 's/^.*prismata: //' | tr -d '\r' > "$OUT/said.txt"; }
heard() { # what pattern
  for _ in $(seq 1 60); do said; grep -qE "$2" "$OUT/said.txt" && { echo "  ok $1"; return 0; }; sleep 0.5; done
  echo "FAILED $1: nothing said \"$2\""; tail -n 25 "$OUT/said.txt" | cut -c1-300; "$ADB" logcat -d -s AndroidRuntime:E | tail -20; exit 1
}
mark() { "$ADB" logcat -c; }
frames() { said; grep -c ': frame ' "$OUT/said.txt" || true; }
tell() { mark; echo "$1" | nc -w 1 localhost $WIRE; }
quiet() { # what seconds
  local n; mark; sleep "$2"; n=$(frames); [ "$n" = 0 ] || { echo "FAILED $1: $n frames"; cat "$OUT/said.txt"; exit 1; }; echo "  ok $1"
}
# How long the processor has worked for it, in hundredths of a second.
worked() { "$ADB" shell "cat /proc/\$(pidof $APP)/stat" | awk '{ print $14 + $15 }'; }
sizes() { grep -oE '[0-9]+x[0-9]+@' "$OUT/said.txt" | uniq; }
rests() { # what
  local n=1 try before work
  for try in 1 2 3; do
    before=$(sizes | tail -1)
    n=1; while [ "$n" != 0 ]; do mark; sleep 3; n=$(frames); [ "$n" = 0 ] || before=$(sizes | tail -1); done
    work=$(worked); mark; sleep 10; n=$(frames); work=$(( $(worked) - work ))
    # A system that has just begun may show or hide its keyboard, and then the
    # window has another size. That is no rest, and it is measured again.
    [ "$n" != 0 ] && [ "$try" != 3 ] && [ -n "$(sizes | grep -vx "$before")" ] && continue
    break
  done
  [ "$n" = 0 ] || { echo "FAILED $1: $n frames in ten seconds"; cat "$OUT/said.txt"; exit 1; }
  # A display's clock that is left running draws nothing, and wakes the device all the same.
  [ $work -le 5 ] || { echo "FAILED $1: it worked for $work hundredths of a second"; exit 1; }
  echo "  ok $1: no frame in ten seconds, and $work hundredths of a second of work"
}
# The keys go to a window once it has the focus. Android loses one now and then while
# its keyboard comes back, from a field of its own as well.
settled() {
  for _ in $(seq 1 20); do "$ADB" shell dumpsys window | grep -q "mCurrentFocus.*$APP" && break; sleep 0.5; done; sleep 1.5
}
begin() { "$ADB" shell am start -n $ACTIVITY >/dev/null; }

"$ADB" shell settings put global hide_error_dialogs 1
"$ADB" install -r "$OUT/probe.apk" >/dev/null
"$ADB" shell am force-stop $APP; "$ADB" shell cmd uimode night no >/dev/null
"$ADB" shell settings put system accelerometer_rotation 0; "$ADB" shell settings put system user_rotation 0
"$ADB" forward tcp:$WIRE localabstract:prismata-shell >/dev/null

"$ADB" shell cmd locale set-app-locales $APP --locales ja-JP >/dev/null
mark; begin
heard "a window with a surface" '^one: surface true'
heard "draws it" '^one: frame [0-9]+ [1-9][0-9]+x[1-9][0-9]+@[0-9.]+ dark='
heard "knows the person's language" '^one: frame .* reads=ja-JP'
sleep 3
rests "rests"
mark; "$ADB" shell am send-trim-memory $APP RUNNING_LOW >/dev/null
heard "is told that memory is short" '^one: spares memory'
tell Milk
heard "takes work from another thread" '^one: name="" notes="Milk"'
heard "and draws it" '^one: frame'
mark; "$ADB" shell input text Tea
heard "types" '^one: name="Tea" notes="Milk"'
mark; "$ADB" shell cmd uimode night yes >/dev/null
heard "goes dark" '^one: frame .*dark=true'
if [ "$KIND" = phone ]; then
  mark; "$ADB" shell settings put system user_rotation 1
  heard "turns, in another activity" '^one: surface true'
  heard "and is as wide" '^one: frame [0-9]+ [0-9]{3,4}x[0-9]{2,3}@'
fi
settled
# In Japanese the keyboard composes it, and a letter may be a wide one. What was
# composed before the device was turned is not to be taken for the new one's.
mark; "$ADB" shell input text s
heard "keeps what was typed" '^one: name="Tea.+" notes="Milk"'
if [ "$KIND" = phone ]; then
  mark; "$ADB" shell settings put system user_rotation 0
  heard "turns back" '^one: frame [0-9]+ [0-9]{3}x[0-9]{3}@'
fi
mark; "$ADB" shell input keyevent HOME; sleep 3; mark
echo Eggs | nc -w 1 localhost $WIRE
quiet "draws nothing in the background" 3
mark; begin
heard "comes back, with a surface" '^one: surface true'
heard "and draws it" '^one: frame'
settled
mark; "$ADB" shell input text x
heard "with what it held" '^one: name="Tea.+" notes="Eggs"'
sleep 3
rests "rests again"
if [ "$KIND" = phone ]; then
  # A finger, where Android's own tree has the button.
  "$ADB" shell input keyevent BACK; sleep 3
  "$ADB" shell uiautomator dump /sdcard/tree.xml >/dev/null; "$ADB" shell cat /sdcard/tree.xml > "$OUT/tree.xml"
  read -r L T R B < <(sed 's/<node/\n<node/g' "$OUT/tree.xml" | grep -E '(text|content-desc)="Press"' | head -1 | sed -E 's/.*bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]".*/\1 \2 \3 \4/')
  mark; "$ADB" shell input tap $(((L + R) / 2)) $(((T + B) / 2))
  heard "a finger presses" 'pressed=1'
  # Nothing here goes back, so Back is the system's.
  "$ADB" shell input keyevent BACK; sleep 2
  "$ADB" shell dumpsys window | grep "mCurrentFocus" | grep -q $APP && { echo "FAILED: Back did not leave"; exit 1; }
  echo "  ok Back leaves"
  begin; sleep 2
fi
tell end
for n in $(seq 1 20); do
  "$ADB" shell dumpsys activity activities | grep -q "Hist .*$APP" || break
  [ "$n" != 20 ] || { echo "FAILED: it did not end"; exit 1; }; sleep 0.5
done
echo "  ok ends by itself"
was=$("$ADB" shell pidof $APP | tr -d '\r' || true); mark; begin
heard "begins again, with nothing in it" '^one: name="" notes="" pressed=0'
heard "and draws it" '^one: frame 1 '
[ -n "$was" ] && [ "$was" = "$("$ADB" shell pidof $APP | tr -d '\r')" ] && echo "  ok in the process that was there"
"$ADB" logcat -d -s AndroidRuntime:E | grep -A12 $APP && { echo FAILED; exit 1; }
echo "shell-android $KIND: passed"
