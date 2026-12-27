#!/bin/bash
# Types into the shell's window on a real desktop of Linux's, inside a container:
# Wayland through Sway, with an input method, and X11 through Xvfb. Nothing of the
# machine it runs on is shown or changed.
#
#   tools/linux-desktop.sh wayland PROBE IME     PROBE is examples/desktop.rs, and
#   tools/linux-desktop.sh x11 PROBE             IME spikes/S-01/linux/ime, built
#   tools/linux-desktop.sh keys PROBE            Wayland on a computer without a mouse
#
# It needs, on Debian: sway wtype wl-clipboard dbus; xvfb xdotool xclip.
set -uo pipefail
KIND=$1; PROBE=$2; IME=${3:-}; O=$(mktemp -d); export O PROBE IME
failed=0
has() { # what, pattern
  if grep -qF -- "$2" "$O/window.txt"; then echo "  ok $1"; else echo "  FAILED $1: nothing said $2"; failed=1; fi
}
export XDG_RUNTIME_DIR=$O/run; mkdir -p "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
if [ "$KIND" = wayland ]; then
  # Inside an X server, which gives it a mouse: winit has no clipboard without one.
  export WLR_BACKENDS=x11 WLR_X11_OUTPUTS=1 WLR_RENDERER=pixman LIBGL_ALWAYS_SOFTWARE=1
  dbus-run-session -- bash -c '
    Xvfb :8 -screen 0 1280x800x24 > $O/x.log 2>&1 & sleep 2; export DISPLAY=:8
    echo "exec true" > $O/sway.conf; sway -c $O/sway.conf > $O/sway.log 2>&1 & sleep 3
    export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E "^wayland-[0-9]$" | head -1)
    unset DISPLAY
    "$PROBE" --seconds 24 > $O/window.txt 2> $O/window.err & sleep 3
    wtype "Tea"; sleep 1
    wtype -M ctrl -k a -m ctrl; sleep 0.3; wtype -M ctrl -k c -m ctrl; sleep 1
    timeout 3 wl-paste -n > $O/pasted.txt; echo -n "Sugar 🍵" | wl-copy; sleep 0.5
    wtype -k Tab; sleep 0.5; wtype -M ctrl -k v -m ctrl; sleep 1
    # What it copied itself comes back to it, too.
    wtype -M ctrl -k a -m ctrl; sleep 0.3; wtype -M ctrl -k c -m ctrl; sleep 0.5
    wtype -k End; sleep 0.3; wtype -M ctrl -k v -m ctrl; sleep 1
    wtype -M shift -k Tab -m shift; sleep 0.3; wtype -k BackSpace; sleep 0.5
    "$IME" > $O/ime.txt 2>&1; sleep 1; wait %3'
  has "a key writes" 'name="Tea"'
  grep -qx Tea "$O/pasted.txt" && echo "  ok copies to others" || { echo "  FAILED copies to others: $(cat "$O/pasted.txt")"; failed=1; }
  has "pastes from others" 'notes="Sugar 🍵"'
  has "pastes its own" 'notes="Sugar 🍵Sugar 🍵"'
  has "composes" 'name="日本"'
  has "takes an emoji with nothing composed" 'name="日本شاي🍵"'
  has "corrects what is there" 'name="日本茶"'
  grep -q "told the surrounding text: '日本茶' 9 9" "$O/ime.txt" && echo "  ok says what is around the caret" || { echo "  FAILED says what is around the caret"; failed=1; }
  [ "$(grep -c 'told the surrounding text' "$O/ime.txt")" -lt 60 ] || { echo "  FAILED: it goes on telling"; failed=1; }
elif [ "$KIND" = keys ]; then
  # winit has no clipboard here, and what was copied stays in the application.
  export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman LIBGL_ALWAYS_SOFTWARE=1
  dbus-run-session -- bash -c '
    echo "exec true" > $O/sway.conf; sway -c $O/sway.conf > $O/sway.log 2>&1 & sleep 3
    export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E "^wayland-[0-9]$" | head -1)
    # A seat with no keyboard gives nobody the focus. This one holds a key that is nothing.
    wtype -s 60000 -k F13 & sleep 1
    "$PROBE" --seconds 9 > $O/window.txt 2> $O/window.err & P=$!; sleep 3
    wtype "Tea"; sleep 0.5; wtype -M ctrl -k a -m ctrl; sleep 0.3; wtype -M ctrl -k c -m ctrl; sleep 0.5
    wtype -k Tab; sleep 0.3; wtype -M ctrl -k v -m ctrl; sleep 0.5; wtype -M ctrl -k v -m ctrl; wait $P; pkill wtype'
  has "a key writes" 'name="Tea"'
  has "pastes its own" 'notes="Tea"'
  has "and again" 'notes="TeaTea"'
else
  dbus-run-session -- bash -c '
    Xvfb :7 -screen 0 800x600x24 > $O/x.log 2>&1 & sleep 2; export DISPLAY=:7; unset WAYLAND_DISPLAY
    "$PROBE" --seconds 14 > $O/window.txt 2> $O/window.err & sleep 3
    W=$(xdotool search --name "Prismata Rust" | tail -1); xdotool windowfocus $W; sleep 0.5
    xdotool type "Tea"; sleep 0.5; xdotool key ctrl+a; xdotool key ctrl+c; sleep 0.5
    timeout 3 xclip -o -selection clipboard > $O/pasted.txt; echo -n "Sugar" | xclip -selection clipboard; sleep 0.5
    xdotool key Tab; sleep 0.3; xdotool key ctrl+v; sleep 1
    eval $(xdotool getwindowgeometry --shell $W); xdotool mousemove $((X + 5)) $((Y + 60)) click 1; sleep 0.5; wait %2; pkill xclip'
  has "a key writes" 'name="Tea"'
  grep -qx Tea "$O/pasted.txt" && echo "  ok copies to others" || { echo "  FAILED copies to others: $(cat "$O/pasted.txt")"; failed=1; }
  has "pastes from others" 'notes="Sugar"'
  has "a click presses" 'pressed=1'
fi
has "ends by itself" ended
[ $failed = 0 ] || { sort "$O/window.txt" | uniq -c | tail -40; tail -5 "$O/window.err"; [ -f "$O/ime.txt" ] && tail -30 "$O/ime.txt"; exit 1; }
echo "linux-desktop $KIND: passed"
