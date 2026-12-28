#!/usr/bin/env python3
"""The music player of the film: "Slow Honey" on the bus like any player's, and it really sounds. song.py SONG.wav COVER.png SECOND [MIX] (no COVER: "";
MIX, a file like plays/epic.mix, says in which bar the song steps back for the desktop's own sounds, and which bars come once more).
It waits at that second; kill -USR1 plays it, kill -USR2 takes it from the bus while it sounds on, for a picture without its sign, and
the next one brings it back. Wound to another place it stays in time: it goes to the nearest place that is as far
into its bar as the song is now, and without a gap. Whoever listens hears one beat go on.
For tests/check/w-fade, PAUSED=silence goes on with silence in a pause, as a browser does, and PAUSED=gone ends the stream and
makes a new one to play."""
import dbus, dbus.service, fcntl, math, os, signal, subprocess, sys, threading, time
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
import array
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import plays
DBusGMainLoop(set_as_default=True)
P, R = "org.mpris.MediaPlayer2.Player", "org.mpris.MediaPlayer2"
HZ, BAR, BLOCK, SOFT = 48000, 4 * 60 / 112, 480, 480
data = open(sys.argv[1], "rb").read(); data = data[data.index(b"data") + 8:]
MORE, MIX = plays.mix(sys.argv[4]) if len(sys.argv) > 4 else ([], [])
def again(data, first, last):
    """The bars from `first` up to `last` once more, joined on the bar with a short crossfade (as longer.py does)."""
    d = array.array("h", data[:len(data) // 4 * 4]); a, b = (round(n * BAR * HZ) * 2 for n in (first, last)); n = 576 * 2
    if b >= len(d): return data
    turn = [i // 2 / (n // 2) * math.pi / 2 for i in range(n)]
    soft = (max(-32768, min(32767, round(d[b - n + i] * math.cos(t) + d[a - n + i] * math.sin(t)))) for i, t in enumerate(turn))
    return (d[:b - n] + array.array("h", soft) + d[a:]).tobytes()
for bars in MORE: data = again(data, *bars)
LONG = len(data) // 4 / HZ
def mixed(second):
    """What the mix wants at this place, as a factor. Without one, full in the player leaves room for the desktop's own sounds beside it."""
    bar = second / BAR; db = [d for b, d in MIX if b <= bar] or [d for _, d in MIX[:1]]
    return 10 ** (db[-1] / 20) if db else 0.8
AHEAD = 0.055  # what the loudspeaker is still behind what was written

class Player(dbus.service.Object):
    status, frame, wish, volume = "Paused", int(float(sys.argv[3]) * HZ), None, 1.0
    def place(self): return max(0.0, self.frame / HZ - (AHEAD if self.status == "Playing" else 0))
    def go(self, at):
        now = self.frame / HZ
        if self.status == "Playing": at = now + round((at - now) / BAR) * BAR
        self.wish = int(max(0.0, min(LONG - 1, at)) * HZ)
        if self.status != "Playing": self.frame, self.wish = self.wish, None
        GLib.timeout_add(30, lambda: self.Seeked(dbus.Int64(self.place() * 1e6)) and False)
    def feed(self):
        rests = os.environ.get("PAUSED", "")
        if rests == "gone":
            while self.status != "Playing": time.sleep(0.004)
        out = subprocess.Popen(["pw-cat", "-p", "-a", "--format", "s16", "--rate", str(HZ), "--channels", "2", "--latency", "20ms", "-P",
                                '{ application.name="Music" application.id="music" media.name="Slow Honey" node.name="music" }', "-"], stdin=subprocess.PIPE)
        mix = mixed(self.frame / HZ)
        fcntl.fcntl(out.stdin, 1031, 8192 if rests else 4096)
        while True:
            if self.status != "Playing" and rests == "gone": out.kill(); out.wait(); return self.feed()
            if self.status != "Playing" and rests == "silence": out.stdin.write(bytes(BLOCK * 4)); out.stdin.flush(); continue
            if self.status != "Playing": time.sleep(0.004); continue
            a = self.frame; block = data[a * 4:(a + BLOCK) * 4]
            if len(block) < BLOCK * 4: self.status = "Paused"; self.tell("PlaybackStatus"); continue
            if self.wish is not None:
                b, self.wish = self.wish, None; one = array.array("h", block); two = array.array("h", data[b * 4:(b + BLOCK) * 4])
                block = array.array("h", (int(x + (y - x) * (i // 2) / SOFT) for i, (x, y) in enumerate(zip(one, two)))).tobytes(); self.frame = b
            # a third of a bar brings it two thirds of the way: nobody hears a hand at a slider
            mix += (mixed(a / HZ) - mix) * BLOCK / HZ / (BAR / 3); full = self.volume * mix
            block = array.array("h", (int(x * full) for x in array.array("h", block))).tobytes()
            out.stdin.write(block); out.stdin.flush(); self.frame += BLOCK
    def song(self):
        return dbus.Dictionary({"mpris:trackid": dbus.ObjectPath("/t/0"), "xesam:title": "Slow Honey", "xesam:artist": dbus.Array(["Kazahana"], signature="s"),
            **({"mpris:artUrl": "file://" + os.path.abspath(sys.argv[2])} if sys.argv[2] else {}), "mpris:length": dbus.Int64(LONG * 1e6)}, signature="sv")
    def props(self, i):
        return {R: {"Identity": "Music", "CanQuit": False, "CanRaise": False, "HasTrackList": False, "DesktopEntry": "music", "SupportedUriSchemes": dbus.Array([], signature="s"), "SupportedMimeTypes": dbus.Array([], signature="s")},
                P: {"PlaybackStatus": self.status, "LoopStatus": "None", "Shuffle": False, "Metadata": self.song(), "Rate": 1.0, "MinimumRate": 1.0, "MaximumRate": 1.0, "Volume": self.volume,
                    "Position": dbus.Int64(self.place() * 1e6), "CanGoNext": True, "CanGoPrevious": True, "CanPlay": True, "CanPause": True, "CanSeek": True, "CanControl": True}}.get(i, {})
    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="ss", out_signature="v")
    def Get(self, i, p): return self.props(i)[p]
    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="s", out_signature="a{sv}")
    def GetAll(self, i): return self.props(i)
    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="ssv")
    def Set(self, i, p, v):
        if p == "Volume": self.volume = max(0.0, min(1.0, float(v)))
        self.tell(p)
    @dbus.service.signal("org.freedesktop.DBus.Properties", signature="sa{sv}as")
    def PropertiesChanged(self, i, c, n): pass
    @dbus.service.signal(P, signature="x")
    def Seeked(self, at): pass
    def tell(self, *names): a = self.props(P); self.PropertiesChanged(P, {n: a[n] for n in names if n in a}, [])
    def turn(self, to): self.status = to; self.tell("PlaybackStatus"); self.Seeked(dbus.Int64(self.place() * 1e6)); return False
    @dbus.service.method(P)
    def PlayPause(self): self.turn("Paused" if self.status == "Playing" else "Playing")
    @dbus.service.method(P)
    def Play(self): self.turn("Playing")
    @dbus.service.method(P)
    def Pause(self): self.turn("Paused")
    @dbus.service.method(P)
    def Next(self): pass
    @dbus.service.method(P)
    def Previous(self): self.go(0)
    @dbus.service.method(P, in_signature="x")
    def Seek(self, by): self.go(self.place() + by / 1e6)
    @dbus.service.method(P, in_signature="ox")
    def SetPosition(self, track, at): self.go(at / 1e6)

bus = dbus.SessionBus(); name = dbus.service.BusName("org.mpris.MediaPlayer2.music", bus); it = Player(bus, "/org/mpris/MediaPlayer2")
NAME = "org.mpris.MediaPlayer2.music"
def seen():
    bus.release_name(NAME) if bus.name_has_owner(NAME) else bus.request_name(NAME)
    return True
GLib.unix_signal_add(GLib.PRIORITY_HIGH, signal.SIGUSR1, lambda: it.turn("Playing") or True)
GLib.unix_signal_add(GLib.PRIORITY_HIGH, signal.SIGUSR2, seen)
print(f"the song has {LONG / BAR:.1f} bars", flush=True)
threading.Thread(target=it.feed, daemon=True).start(); GLib.MainLoop().run()
