#!/bin/bash
# run.sh <simulator> <picture prefix> "name|arguments"... : one picture per case, in both modes.
D=$1; P=$2; shift 2; cd "$(dirname "$0")"; mkdir -p out
for m in light dark; do for c in "$@"; do n=${c%%|*}; a=${c#*|}
  xcrun simctl terminate $D test.prismata.s14 2>/dev/null; xcrun simctl launch $D test.prismata.s14 --mode $m $a >/dev/null
  sleep 3.5; xcrun simctl io $D screenshot out/$P-$m-$n.png >/dev/null 2>&1; done; done
