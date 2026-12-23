#!/bin/bash
# The services of design 04 §4 on Linux: what each desktop's portal offers, and whether a setting's change is told.
# `run.sh gnome|kde`, in a session bus of its own, on a CI machine. Everything it changes is the machine's own.
D=$1; O=out/linux-$D.txt; mkdir -p out; exec > "$O" 2>&1
export XDG_CURRENT_DESKTOP=$([ "$D" = gnome ] && echo GNOME || echo KDE) XDG_SESSION_TYPE=wayland LC_ALL=C.UTF-8
# KDE's half of the portal stops without a compositor, so it is given one with no screen.
if [ "$D" = kde ]; then export KDE_FULL_SESSION=true KDE_SESSION_VERSION=6; kwin_wayland --virtual --width 1280 --height 800 --socket wl-s09 > out/compositor.log 2>&1 & sleep 5; export WAYLAND_DISPLAY=wl-s09 QT_QPA_PLATFORM=wayland; dbus-update-activation-environment WAYLAND_DISPLAY QT_QPA_PLATFORM XDG_CURRENT_DESKTOP XDG_SESSION_TYPE XDG_RUNTIME_DIR LC_ALL KDE_FULL_SESSION KDE_SESSION_VERSION
  mkdir -p "$HOME" "$XDG_RUNTIME_DIR"; pipewire > out/pipewire.log 2>&1 & sleep 1; $(ls /usr/libexec/xdg-desktop-portal-kde /usr/lib/*/libexec/xdg-desktop-portal-kde 2>/dev/null | head -1) > out/portal-backend.log 2>&1 & sleep 5; echo "backend: $(pgrep -f xdg-desktop-portal-kde | wc -l) running; home $HOME"; gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.ListNames | tr ',' '\n' | grep -i portal; fi
P="--session --dest org.freedesktop.portal.Desktop --object-path /org/freedesktop/portal/desktop"
echo "== versions"; for p in xdg-desktop-portal xdg-desktop-portal-gnome xdg-desktop-portal-gtk xdg-desktop-portal-kde gnome-shell plasma-workspace at-spi2-core; do dpkg-query -W -f '${Package} ${Version}\n' $p 2>/dev/null; done
gsettings set org.gnome.desktop.interface color-scheme default
$(ls /usr/libexec/xdg-desktop-portal /usr/lib/*/libexec/xdg-desktop-portal 2>/dev/null | head -1) -r -v > "out/portal-$D.log" 2>&1 & sleep 8
echo "== interfaces and versions"; gdbus introspect $P | grep "interface org.freedesktop.portal" | sed 's/.*portal\.//; s/ {//' | sort | while read -r i; do echo "$i $(gdbus call $P --method org.freedesktop.DBus.Properties.Get org.freedesktop.portal.$i version 2>&1 | head -1 | cut -c1-90)"; done
echo "== settings"; gdbus call $P --method org.freedesktop.portal.Settings.ReadAll '["org.freedesktop.appearance"]'
for k in color-scheme accent-color contrast reduced-motion; do echo "$k: $(gdbus call $P --method org.freedesktop.portal.Settings.ReadOne org.freedesktop.appearance $k 2>&1 | cut -c1-140)"; done
echo "== changes"; gdbus monitor $P > "out/changes-$D.txt" 2>&1 & sleep 1
c() { echo ">> $*"; "$@" 2>&1 | head -2; sleep 1.5; }
if [ "$D" = gnome ]; then c gsettings set org.gnome.desktop.interface color-scheme prefer-dark; c gsettings set org.gnome.desktop.interface enable-animations false; c gsettings set org.gnome.desktop.a11y.interface high-contrast true; c gsettings set org.gnome.desktop.interface text-scaling-factor 1.5; c gsettings set org.gnome.desktop.interface accent-color green
else c plasma-apply-colorscheme BreezeDark; c kwriteconfig6 --notify --file kdeglobals --group KDE --key AnimationDurationFactor 0; c plasma-apply-colorscheme --accent-color green; c kwriteconfig6 --notify --file kdeglobals --group General --key font "Noto Sans,20,-1,5,400,0,0,0,0,0"; fi
sleep 1; grep -i "SettingChanged" "out/changes-$D.txt"; echo "after:"; gdbus call $P --method org.freedesktop.portal.Settings.ReadAll '["org.freedesktop.appearance"]'
for q in "org.kde.kdeglobals.KDE AnimationDurationFactor" "org.gnome.desktop.interface enable-animations" "org.gnome.desktop.interface text-scaling-factor"; do echo "$q: $(gdbus call $P --method org.freedesktop.portal.Settings.ReadOne $q 2>&1 | cut -c1-140)"; done
echo "== other services"; for n in org.freedesktop.UPower.PowerProfiles net.hadess.PowerProfiles org.freedesktop.UPower org.freedesktop.login1; do echo "$n: $(gdbus call --system --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.ListActivatableNames 2>/dev/null | grep -c "'$n'") activatable"; done
for n in org.freedesktop.Notifications org.a11y.Bus org.kde.StatusNotifierWatcher; do echo "$n: $(gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.ListActivatableNames | grep -c "'$n'") activatable"; done
echo "a11y: $(gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.GetAll org.a11y.Status 2>&1 | cut -c1-200)"; c gsettings set org.gnome.desktop.a11y.applications screen-reader-enabled true; echo "a11y: $(gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.GetAll org.a11y.Status 2>&1 | cut -c1-200)"
echo "== done"
