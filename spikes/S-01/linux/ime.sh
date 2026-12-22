#!/bin/bash
# Japanese and Arabic composed by a scripted input method (linux/ime) on Sway, which gives one the protocol Fcitx uses.
O=/w/out/linux-ime; mkdir -p $O; rm -f $O/*
export XDG_RUNTIME_DIR=/tmp/run-ime HOME=/tmp/home-ime WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman LIBGL_ALWAYS_SOFTWARE=1
mkdir -p $XDG_RUNTIME_DIR $HOME/.config/fcitx5; chmod 700 $XDG_RUNTIME_DIR
exec dbus-run-session -- bash -c '
echo "exec true" > /tmp/sway.conf; sway -c /tmp/sway.conf > '$O'/sway.log 2>&1 & sleep 4; export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E "^wayland-[0-9]$" | head -1)
# a headless seat has no keyboard, and without one nothing has the focus: this holds one down on nothing
wtype -s 28000 -k F13 & sleep 1
/t/debug/s01-ime > '$O'/ime.txt 2>&1 & sleep 1
/t/debug/s01 --seconds 14 > '$O'/window.jsonl 2> '$O'/window.err; sleep 1'
