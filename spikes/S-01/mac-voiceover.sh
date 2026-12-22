#!/bin/bash
# VoiceOver's own words while the window walks through itself. It talks aloud and brings a window to the front, so ask
# the person using the Mac first. VoiceOver is quit again however this ends, but macOS may keep its switch in System
# Settings on: check it (Accessibility, VoiceOver).
cd "$(dirname "$0")"; mkdir -p out; O=$PWD/out/voiceover.txt; : > $O; : > out/voiceover.jsonl
off() { osascript -e 'tell application "VoiceOver" to quit' 2>/dev/null; kill $W $M 2>/dev/null; for i in 1 2 3 4 5 6; do pgrep -x VoiceOver >/dev/null || break; sleep 1; pkill -x VoiceOver; done; }
trap off EXIT
open -g /System/Library/CoreServices/VoiceOver.app; sleep 7
(tail -f out/voiceover.jsonl 2>/dev/null | while read -r l; do case $l in *'"walk"'*) echo "-- $(sed 's/.*doing":"//; s/"}//' <<< "$l")" >> $O;; esac; done) & M=$!
./target/debug/s01 --show --walk --seconds 75 >> out/voiceover.jsonl 2>/dev/null & W=$!
osascript mac-voiceover.applescript "$O"
