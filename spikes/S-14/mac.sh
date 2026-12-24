#!/bin/bash
# mac.sh "name|arguments"... : each case in a window behind every other one, in both modes.
cd "$(dirname "$0")"; mkdir -p out
for m in light dark; do for c in "$@"; do n=${c%%|*}; a=${c#*|}
  build/macosx-prism/S14.app/Contents/MacOS/S14 --mode $m $a > out/win.txt 2>/dev/null & P=$!
  sleep 2.5; screencapture -x -o -l$(awk '{print $2}' out/win.txt) out/mac-$m-$n.png; kill $P; wait $P 2>/dev/null; done; done
