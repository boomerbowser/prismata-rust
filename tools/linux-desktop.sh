#!/bin/bash
# Checks prismata-platform's Linux settings against a real desktop's portal, on
# a machine made for it: a container of Debian with that desktop's portal.
#
#   dbus-run-session -- tools/linux-desktop.sh gnome|kde TEST
#
# TEST is the built `linux` test of the crate. It changes the machine's own
# settings, so it is never for a person's own computer.
set -uo pipefail
DESK=$1; TEST=$2; OUT=$(mktemp -d)
export XDG_CURRENT_DESKTOP=$([ "$DESK" = gnome ] && echo GNOME || echo KDE) XDG_SESSION_TYPE=wayland LC_ALL=C.UTF-8 XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-$OUT}
if [ "$DESK" = kde ]; then # Its half of the portal stops without a compositor, so it has one with no screen.
  export KDE_FULL_SESSION=true KDE_SESSION_VERSION=6 WAYLAND_DISPLAY=wl-prismata QT_QPA_PLATFORM=wayland
  mkdir -p "$HOME"; env -u WAYLAND_DISPLAY -u QT_QPA_PLATFORM kwin_wayland --virtual --width 1280 --height 800 --socket wl-prismata >"$OUT/kwin.txt" 2>&1 & sleep 5
  dbus-update-activation-environment WAYLAND_DISPLAY QT_QPA_PLATFORM XDG_CURRENT_DESKTOP XDG_SESSION_TYPE XDG_RUNTIME_DIR LC_ALL KDE_FULL_SESSION KDE_SESSION_VERSION
  pipewire >/dev/null 2>&1 & sleep 1
  $(ls /usr/libexec/xdg-desktop-portal-kde /usr/lib/*/libexec/xdg-desktop-portal-kde 2>/dev/null | head -1) >"$OUT/kde.txt" 2>&1 & sleep 5
fi
gsettings set org.gnome.desktop.interface color-scheme default
$(ls /usr/libexec/xdg-desktop-portal /usr/lib/*/libexec/xdg-desktop-portal 2>/dev/null | head -1) -r >"$OUT/portal.txt" 2>&1 & sleep 8

said=$OUT/said.txt
PRISMATA_DESKTOP=real PRISMATA_SECONDS=60 stdbuf -oL "$TEST" >"$said" 2>&1 & sleep 3
grep -q '^settings' "$said" || { echo "FAILED: nothing was read"; cat "$said"; exit 1; }
sed 's/^/  /' "$said"
FAILED=0
change() { # pattern command...
  local want=$1 from; shift; from=$(($(wc -l <"$said") + 1)); "$@" >/dev/null 2>&1
  for _ in $(seq 20); do tail -n "+$from" "$said" | grep -qE "^changed .*$want" && { echo "  told: $want"; return; }; sleep 0.25; done
  echo "  NOT told: $want ($*)"; FAILED=1
}
if [ "$DESK" = gnome ]; then
  I=org.gnome.desktop.interface
  change 'scheme: Some\(Dark\)' gsettings set $I color-scheme prefer-dark
  change 'reduced_motion: Some\(true\)' gsettings set $I enable-animations false
  change 'more_contrast: Some\(true\)' gsettings set org.gnome.desktop.a11y.interface high-contrast true
  change 'text_scale: Some\(1\.5\)' gsettings set $I text-scaling-factor 1.5
  change 'accent: Some\(' gsettings set $I accent-color green
  change 'screen_reader: Some\(true\)' gsettings set org.gnome.desktop.a11y.applications screen-reader-enabled true
else
  change 'scheme: Some\(Dark\)' plasma-apply-colorscheme BreezeDark
  change 'reduced_motion: Some\(true\)' kwriteconfig6 --notify --file kdeglobals --group KDE --key AnimationDurationFactor 0
  echo "after: "; PRISMATA_DESKTOP=real "$TEST" | grep ^settings
fi
[ $FAILED = 0 ] && echo "$DESK: every change was told"
exit 0
