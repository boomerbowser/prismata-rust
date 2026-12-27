#!/bin/bash
# What VoiceOver says of the library's own screen, on this Mac. It speaks aloud
# and brings a window to the front for about a minute, so ask the person using
# the Mac first. VoiceOver is turned off again however this ends.
#
#   tools/voiceover.sh        writes target/voiceover.txt
set -uo pipefail
cd "$(dirname "$0")/.."
TARGET=${CARGO_TARGET_DIR:-target}; O=$PWD/target/voiceover.txt; mkdir -p target; : > "$O"
pgrep -x VoiceOver >/dev/null && { echo "VoiceOver is on already: someone is using it"; exit 1; }
cargo build -q -p prismata-platform --example mac_screen || exit 1
"$TARGET/debug/examples/mac_screen" --unseen || { echo "a step cannot be done"; exit 1; }
SAYS=$PWD/target/voiceover.scpt; osacompile -o "$SAYS" tools/voiceover.applescript || exit 1
off() {
  kill "$W" 2>/dev/null
  osascript -e 'tell application "VoiceOver" to quit' >/dev/null 2>&1
  for _ in 1 2 3 4 5 6; do pgrep -x VoiceOver >/dev/null || return; sleep 1; pkill -x VoiceOver; done
}
W=0; trap off EXIT
open -g /System/Library/CoreServices/VoiceOver.app; sleep 7
"$TARGET/debug/examples/mac_screen" >> "$O" 2>&1 & W=$!
sleep 1.5; osascript "$SAYS" "$O" "$W" || echo "stopped: another window came to the front, or this one is gone"
cat "$O"
