#!/bin/bash
# S-01 on Linux, headless: one compositor (gnome, kde or sway), the window, and Orca. Run inside linux/Dockerfile's image.
D=$1; O=/w/out/linux-$D; mkdir -p $O; rm -f $O/*
export XDG_RUNTIME_DIR=/tmp/run-$D HOME=/tmp/home-$D NO_AT_BRIDGE=0 LIBGL_ALWAYS_SOFTWARE=1 WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman PYTHONUNBUFFERED=1
mkdir -p $XDG_RUNTIME_DIR $HOME; chmod 700 $XDG_RUNTIME_DIR
if [ $D = gnome ]; then mkdir -p /run/dbus; dbus-daemon --system --fork; python3 -m dbusmock --system --template logind >/dev/null 2>&1 & sleep 2; fi
exec dbus-run-session -- bash -c '
gsettings set org.gnome.desktop.interface toolkit-accessibility true; gsettings set org.gnome.desktop.a11y.applications screen-reader-enabled true
/usr/libexec/at-spi-bus-launcher --launch-immediately & sleep 1
case '$D' in
 gnome) gnome-shell --headless --wayland --no-x11 --virtual-monitor 1280x800 --wayland-display wl-s01 > '$O'/compositor.log 2>&1 & export XDG_CURRENT_DESKTOP=GNOME ;;
 kde) kwin_wayland --virtual --width 1280 --height 800 --socket wl-s01 > '$O'/compositor.log 2>&1 & export XDG_CURRENT_DESKTOP=KDE ;;
 sway) printf "exec true\n" > /tmp/sway.conf; sway -c /tmp/sway.conf > '$O'/compositor.log 2>&1 & ;;
esac
sleep 5; S=$(ls $XDG_RUNTIME_DIR | grep -E "^wl-s01$|^wayland-[0-9]$" | head -1); export WAYLAND_DISPLAY=$S; echo "display $S"
busctl --user set-property org.a11y.Bus /org/a11y/bus org.a11y.Status ScreenReaderEnabled b true 2>/dev/null || gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.Set org.a11y.Status ScreenReaderEnabled "<true>" >/dev/null

DISPLAY=:99 python3 /w/linux/silent-orca.py --replace --debug-file='$O'/orca.log > '$O'/orca.out 2>&1 & sleep 6
case '$D' in gnome) python3 /w/linux/keyboard.py > '$O'/keyboard.txt 2>&1 & sleep 3 ;; esac
/t/debug/s01 --seconds 95 > '$O'/window.jsonl 2> '$O'/window.err & sleep 4
timeout 80 python3 /w/linux/drive.py > '$O'/atspi.txt 2>&1
python3 /w/linux/said.py '$O' > '$O'/speech.txt
pkill s01; pkill -f silent-orca; sleep 1'
