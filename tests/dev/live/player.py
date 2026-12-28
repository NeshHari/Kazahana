# A made-up music player for the tests: three songs on the bus, with a position that
# can be changed, and next and previous.   player.py COVER [COVER...]
# A cover is a file, or an address on the network.
# PLAYERS=2 adds a second one, a video in a browser: it is paused and can neither
# shuffle nor repeat. PLAYERS=web is a browser alone, with titles as web pages write
# them; its cover may also be a data: address.
import dbus, dbus.service, os, sys, time
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
DBusGMainLoop(set_as_default=True)
P = 'org.mpris.MediaPlayer2.Player'; R = 'org.mpris.MediaPlayer2'
SONGS = [('Window Seat', 'The Test Tones', 'Late Trains', 214), ('Rain on the Conservatory Roof, a Long Title for a Short Song', 'Mira Okonkwo', 'Greenhouse', 187), ('Low Tide', 'The Test Tones', 'Late Trains', 342)]
# ENDLESS=1 says no length, as a radio does.
# SONG="Title|Singer" replaces the title and the singer of the first song.
if os.environ.get('SONG'): SONGS[0] = (*os.environ['SONG'].split('|'), *SONGS[0][2:])
VIDEO = [('How to prune a hedge, part two', 'Garden Hour', '', 1264)]
PAGES = [('(2) The Test Tones - Slow Honey (Official Video) - YouTube', '', '', 201), ('The Test Tones - Low Tide [NCS Release]', 'Some Label', '', 187), ('Slow Honey ' * 40, 'TheTestTonesVEVO', '', 342)]
class Player(dbus.service.Object):
    songs = SONGS; name = 'Test'; entry = 'spotify'; plain = False; first = 0
    status = 'Playing'; at = 0; base = 73.0; began = time.monotonic(); loop = 'None'; shuffle = False; volume = 0.8
    def place(self): return min(self.songs[self.at][3], self.base + (time.monotonic() - self.began if self.status == 'Playing' else 0))
    def go(self, seconds): self.base, self.began = max(0.0, seconds), time.monotonic()
    def song(self):
        title, artist, album, length = self.songs[self.at]
        about = dbus.Dictionary({'mpris:trackid': dbus.ObjectPath(f'/t/{self.at}'), 'xesam:title': title, 'xesam:artist': dbus.Array([artist], signature='s'), 'xesam:album': album,
            'mpris:artUrl': (lambda a: a if '://' in a or a.startswith('data:') else 'file://' + a)(sys.argv[1 + (self.first + self.at) % (len(sys.argv) - 1)]), 'mpris:length': dbus.Int64(length * 1000000)}, signature='sv')
        if os.environ.get('ENDLESS'): del about['mpris:length']
        return about
    def props(self, i):
        all_ = {R: {'Identity': self.name, 'CanQuit': False, 'CanRaise': True, 'HasTrackList': False, 'DesktopEntry': self.entry, 'SupportedUriSchemes': dbus.Array([], signature='s'), 'SupportedMimeTypes': dbus.Array([], signature='s')},
                P: {'PlaybackStatus': self.status, 'LoopStatus': self.loop, 'Shuffle': self.shuffle, 'Metadata': self.song(), 'Rate': 1.0, 'MinimumRate': 1.0, 'MaximumRate': 1.0, 'Volume': self.volume,
                    'Position': dbus.Int64(self.place() * 1e6), 'CanGoNext': True, 'CanGoPrevious': True, 'CanPlay': True, 'CanPause': True, 'CanSeek': True, 'CanControl': True}}
        if self.plain:
            for gone in ('LoopStatus', 'Shuffle', 'Volume'): del all_[P][gone]
            all_[P]['CanGoNext'] = all_[P]['CanGoPrevious'] = False
        return all_.get(i, {})
    @dbus.service.method('org.freedesktop.DBus.Properties', in_signature='ss', out_signature='v')
    def Get(self, i, p): return self.props(i)[p]
    @dbus.service.method('org.freedesktop.DBus.Properties', in_signature='s', out_signature='a{sv}')
    def GetAll(self, i): return self.props(i)
    @dbus.service.method('org.freedesktop.DBus.Properties', in_signature='ssv')
    def Set(self, i, p, v):
        if p == 'Volume': self.volume = float(v)
        elif p == 'LoopStatus': self.loop = str(v)
        elif p == 'Shuffle': self.shuffle = bool(v)
        self.tell(p)
    @dbus.service.signal('org.freedesktop.DBus.Properties', signature='sa{sv}as')
    def PropertiesChanged(self, i, c, n): pass
    @dbus.service.signal(P, signature='x')
    def Seeked(self, at): pass
    def tell(self, *names): all_ = self.props(P); self.PropertiesChanged(P, {n: all_[n] for n in names}, [])
    def flip(self, to): self.go(self.place()); self.status = to; self.tell('PlaybackStatus')
    def turn(self, by): self.at = (self.at + by) % len(self.songs); self.go(0); self.tell('Metadata'); self.Seeked(dbus.Int64(0))
    @dbus.service.method(R)
    def Raise(self): print('raised', self.name, flush=True)
    @dbus.service.method(P)
    def PlayPause(self): self.flip('Paused' if self.status == 'Playing' else 'Playing')
    @dbus.service.method(P)
    def Play(self): self.flip('Playing')
    @dbus.service.method(P)
    def Pause(self): self.flip('Paused')
    @dbus.service.method(P)
    def Next(self): self.turn(1)
    @dbus.service.method(P)
    def Previous(self): self.turn(-1)
    @dbus.service.method(P, in_signature='x')
    def Seek(self, by): self.go(self.place() + by / 1e6); self.Seeked(dbus.Int64(self.place() * 1e6))
    @dbus.service.method(P, in_signature='ox')
    def SetPosition(self, track, at): self.go(at / 1e6); self.Seeked(dbus.Int64(at))
web = os.environ.get('PLAYERS') == 'web'
class Page(Player): songs = PAGES; name = 'Zen Browser'; entry = 'zen'
b = dbus.SessionBus(); n = dbus.service.BusName('org.mpris.MediaPlayer2.' + ('firefox.instance_1_7' if web else 'test'), b); (Page if web else Player)(b, '/org/mpris/MediaPlayer2')
if os.environ.get('PLAYERS') == '2':
    class Video(Player): songs = VIDEO; name = 'Firefox'; entry = 'firefox'; plain = True; first = 1; status = 'Paused'; base = 402.0
    # Its own connection to the bus, as a separate program would have.
    b2 = dbus.SessionBus(private=True); n2 = dbus.service.BusName('org.mpris.MediaPlayer2.video', b2); Video(b2, '/org/mpris/MediaPlayer2')
GLib.MainLoop().run()
