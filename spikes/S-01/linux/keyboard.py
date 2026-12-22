# Gives headless GNOME a keyboard, through Mutter's own remote-desktop service: without one no window is focused.
import time
from gi.repository import Gio, GLib
b = Gio.bus_get_sync(Gio.BusType.SESSION); N = 'org.gnome.Mutter.RemoteDesktop'
def call(path, face, m, a=None): return b.call_sync(N, path, face, m, a, None, 0, -1, None)
s = call('/org/gnome/Mutter/RemoteDesktop', N, 'CreateSession').unpack()[0]
call(s, N + '.Session', 'Start')
def key(k):
    for down in (True, False): call(s, N + '.Session', 'NotifyKeyboardKeysym', GLib.Variant('(ub)', (k, down))); time.sleep(0.1)
key(0xff1b); time.sleep(4); key(0xffe1); time.sleep(110)
