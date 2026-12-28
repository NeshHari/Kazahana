# Made-up programs in the tray, for tests/check/w-items.   w-items.py LOG NAME...
# Each has a plain round icon in a colour of its own; "sync" names one that does not exist, and has two lines for a title. LOG gets a line for each click: "activate mail".
import dbus, dbus.service, sys
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
DBusGMainLoop(set_as_default=True)
ITEM = 'org.kde.StatusNotifierItem'
HUES = [(243, 139, 168), (250, 179, 135), (166, 227, 161), (137, 180, 250), (203, 166, 247), (148, 226, 213), (249, 226, 175), (180, 190, 254)]


def dot(hue, size=32):
    out = bytearray()
    for y in range(size):
        for x in range(size):
            far = ((x - size / 2 + 0.5) ** 2 + (y - size / 2 + 0.5) ** 2) ** 0.5
            out += bytes((round(255 * max(0, min(1, size / 2 - 2 - far))), *hue))
    return dbus.Struct((size, size, dbus.ByteArray(bytes(out))), signature='iiay')


class Program(dbus.service.Object):
    def __init__(self, bus, path, name, hue):
        super().__init__(bus, path)
        self.name, self.icon = name, dbus.Array([dot(hue)], signature='(iiay)')
    def props(self):
        none = dbus.Array([], signature='(iiay)'); bad = self.name == 'sync'
        return {'Id': self.name, 'Title': 'Sync\nall' if bad else self.name.capitalize(), 'Category': 'ApplicationStatus', 'Status': 'Active', 'WindowId': 0, 'IconName': 'no-such-icon' if bad else '', 'IconPixmap': none if bad else self.icon, 'OverlayIconName': '', 'OverlayIconPixmap': none,
                'AttentionIconName': '', 'AttentionIconPixmap': none, 'AttentionMovieName': '', 'IconThemePath': '', 'ItemIsMenu': False, 'Menu': dbus.ObjectPath('/none'), 'ToolTip': dbus.Struct(('', none, self.name, ''), signature='sa(iiay)ss')}
    @dbus.service.method('org.freedesktop.DBus.Properties', in_signature='ss', out_signature='v')
    def Get(self, i, p): return self.props()[p]
    @dbus.service.method('org.freedesktop.DBus.Properties', in_signature='s', out_signature='a{sv}')
    def GetAll(self, i): return self.props()
    @dbus.service.method(ITEM, in_signature='ii')
    def Activate(self, x, y): self.say('activate')
    @dbus.service.method(ITEM, in_signature='ii')
    def SecondaryActivate(self, x, y): self.say('second')
    @dbus.service.method(ITEM, in_signature='ii')
    def ContextMenu(self, x, y): self.say('menu')
    def say(self, what):
        with open(sys.argv[1], 'a') as f: f.write(f'{what} {self.name}\n')


bus = dbus.SessionBus()
all_ = [Program(bus, f'/item/{i}', n, HUES[i % len(HUES)]) for i, n in enumerate(sys.argv[2:])]


def tell(owner):  # again when the island has started again, as programs do
    if not owner: return
    watcher = dbus.Interface(bus.get_object('org.kde.StatusNotifierWatcher', '/StatusNotifierWatcher'), 'org.kde.StatusNotifierWatcher')
    for i, _ in enumerate(all_): watcher.RegisterStatusNotifierItem(f'/item/{i}')


bus.watch_name_owner('org.kde.StatusNotifierWatcher', tell)
GLib.MainLoop().run()
