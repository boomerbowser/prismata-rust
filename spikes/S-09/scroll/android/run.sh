#!/bin/bash
# Runs each case on the phone emulator and keeps what it says, and a picture of each held stretch.
D="/opt/homebrew/bin/adb -s ${DEVICE:-emulator-5580}"; cd "$(dirname "$0")"; mkdir -p out; : > out/log.txt
go() { $D shell am force-stop test.prismata.scroll; $D logcat -c; $D shell am start -W -n test.prismata.scroll/.Main --es mode $1 --ei value $2 >/dev/null; sleep $3; [ $1 = hold ] && $D exec-out screencap -p > out/hold-$2.png; $D logcat -d -s S09:I | sed -n 's/.*S09 *: //p' >> out/log.txt; }
for v in 500 2000 8000 20000; do go fling $v 7; done
for p in 0 100 300 600 1000; do go hold $p 3; done
for p in 300 1000; do go release $p 4; done
for v in 1000 5000 15000; do go absorb $v 4; done
