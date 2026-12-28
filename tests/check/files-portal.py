# A stand-in for the desktop portal's file transfer, for w-shelf: Qt registers a
# dragged or copied file here, and the receiving program asks for its path. On a
# real desktop xdg-desktop-portal does this.
import dbus, dbus.service, os
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
DBusGMainLoop(set_as_default=True)
F = 'org.freedesktop.portal.FileTransfer'
class Portal(dbus.service.Object):
    files = {}
    @dbus.service.method(F, in_signature='a{sv}', out_signature='s')
    def StartTransfer(self, options):
        key = str(len(self.files) + 1); self.files[key] = []; return key
    @dbus.service.method(F, in_signature='saha{sv}')
    def AddFiles(self, key, fds, options):
        for f in fds:
            fd = f.take(); self.files[key].append(os.readlink(f'/proc/self/fd/{fd}')); os.close(fd)
    @dbus.service.method(F, in_signature='sa{sv}', out_signature='as')
    def RetrieveFiles(self, key, options): return dbus.Array(self.files[key], signature='s')
    @dbus.service.method(F, in_signature='s')
    def StopTransfer(self, key): self.files.pop(key, None)
    @dbus.service.method('org.freedesktop.DBus.Properties', in_signature='ss', out_signature='v')
    def Get(self, interface, name): return dbus.UInt32(1)
    @dbus.service.method('org.freedesktop.DBus.Properties', in_signature='s', out_signature='a{sv}')
    def GetAll(self, interface): return dbus.Dictionary({'version': dbus.UInt32(1)}, signature='sv')
bus = dbus.SessionBus()
name = dbus.service.BusName('org.freedesktop.portal.Documents', bus)
portal = Portal(bus, '/org/freedesktop/portal/documents')
GLib.MainLoop().run()
