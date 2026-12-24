#!/bin/bash
# Everything the spikes still want from the Pixel, in one visit: pixel.sh push | draw | speed | apps | clean.
# `speed` wants the phone lying still, unlocked and unused; the rest does not mind. Nothing on the phone is changed: the
# programs run from its temporary folder, and `clean` takes them and the three test applications away.
cd "$(dirname "$0")"; A=${ADB:-/opt/homebrew/bin/adb}; W=${WORK:?a folder with data/, ref/ and fonts/}; R=/data/local/tmp/prismata; O=$W/out; mkdir -p $O
T=S-05/target/aarch64-linux-android/release; N=S-05/target/patched/aarch64-linux-android/release
heat() { echo "$($A shell 'dumpsys battery | grep temperature | tr -dc 0-9; echo -n /; dumpsys thermalservice 2>/dev/null | grep -m1 "Thermal Status" | tr -dc 0-9')"; }
sh_() { $A shell "cd $R; $1"; }
case $1 in
push) $A shell mkdir -p $R/out $R/s05 $R/s05n; $A push -q $W/data $W/ref $W/fonts S-04/target/aarch64-linux-android/release/s04 $T/s05-probe $T/s05-run $R/; $A push -q $N/s05-run $R/s05-run-n; sh_ 'chmod 755 s04 s05-*; ls' ;;
draw)
  sh_ 'for b in vulkan gl; do for n in $(./s05-probe); do ./s05-probe $b $n >o.txt 2>&1; r=$?; echo "$b $n exit $r $(grep -m1 -E "LLVM|panicked" o.txt | cut -c1-120)"; done; done' | tee $O/probe.txt
  sh_ 'export S05_FONTS=fonts; for t in smoke blend calibrate glyphs; do for p in "s05-run gpu vulkan s05" "s05-run gpu gl s05" "s05-run cpu none s05" "s05-run-n gpu vulkan s05n" "s05-run-n gpu gl s05n"; do set -- $p; timeout 200 ./$1 $t $2 $3 $4 >o.txt 2>&1; echo "$t $1 $2 $3 exit $?"; done; done' | tee $O/draw.txt
  $A pull -q $R/s05 $O/; $A pull -q $R/s05n $O/ ;;
speed)
  : > $O/speed.txt; for i in $(seq 15); do h=$(heat); [ ${h%%/*} -le 370 ] && break; sleep 20; done; echo "start at $h, idle $($A shell top -b -n 1 -m 1 | grep -o '[0-9]*%idle')" | tee -a $O/speed.txt
  for k in "vulkan 1.74" "gl 1.74" "vulkan 1.3"; do set -- $k; for t in own lite; do for c in rest dialog menu list; do a=$(heat); r=$(sh_ "WGPU_BACKEND=$1 timeout 100 ./s04 bench data x x $t 8 $2 scene-$c-light 2>&1 | grep ^scene | tr -s ' '"); echo "$1 $2 $t | $r | heat $a to $(heat)" | tee -a $O/speed.txt; sleep 5; done; done; done
  for p in "s05-run gpu gl" "s05-run-n gpu vulkan" "s05-run cpu none" "s05-run cpu gl" "s05-run cpu-mt none"; do set -- $p; a=$(heat); r=$(sh_ "S05_FONTS=fonts timeout 100 ./$1 frame $2 $3 s05 2>&1 | grep frame | tail -1"); echo "$1 $2 $3 | $r | heat $a to $(heat)" | tee -a $O/speed.txt; sleep 5; done ;;
apps)
  for a in S-02/android/build/s02.apk S-09/android/build/s09.apk S-09/scroll/android/build/scroll.apk; do $A install -r $a | tail -1; done
  $A logcat -c; $A shell am start -W -n test.prismata.s09/.Main >/dev/null; sleep 4; $A logcat -d -s s09:I | sed -n 's/.*s09 *: //p' | tee $O/services.txt; $A shell am force-stop test.prismata.s09
  DEVICE=${DEVICE:-$($A devices | awk '$2=="device" && $1 !~ /emulator/ {print $1; exit}')} bash S-09/scroll/android/run.sh; cp S-09/scroll/android/out/log.txt $O/scroll.txt
  $A logcat -c; $A shell am start -W -n test.prismata.s02/.Main | tee $O/host.txt; sleep 5; $A exec-out screencap -p > $O/host.png; $A shell uiautomator dump /data/local/tmp/prismata/tree.xml >/dev/null; $A pull -q $R/tree.xml $O/host.xml; $A logcat -d | grep -iE "s02|test.prismata" | grep -E " [EF] |s02 *:" | tail -20 | tee -a $O/host.txt ;;
clean) for a in s02 s09 scroll; do $A uninstall test.prismata.$a; done; $A shell rm -rf /data/local/tmp/prismata; $A shell ls /data/local/tmp ;;
esac
