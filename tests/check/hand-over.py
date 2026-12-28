"""A stand-in for the desktop portal's file transfer, for w-pointer-small. Programs that
know the portal pass dragged files through it, and the test desktop has none: this
answers on the session bus instead, remembers the files and hands out their paths.

  desk-python tests/check/hand-over.py     until it is stopped
"""
import os
import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

FACE = "org.freedesktop.portal.FileTransfer"


class HandOver(dbus.service.Object):
    given = {}

    @dbus.service.method(FACE, in_signature="a{sv}", out_signature="s")
    def StartTransfer(self, options):
        name = f"hand{len(self.given)}"
        self.given[name] = []
        return name

    @dbus.service.method(FACE, in_signature="saha{sv}", out_signature="")
    def AddFiles(self, name, files, options):
        for f in files:
            fd = f.take()
            self.given[name].append(os.readlink(f"/proc/self/fd/{fd}"))
            os.close(fd)

    @dbus.service.method(FACE, in_signature="sa{sv}", out_signature="as")
    def RetrieveFiles(self, name, options):
        return dbus.Array(self.given.get(str(name), []), signature="s")


DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
owned = dbus.service.BusName("org.freedesktop.portal.Documents", bus)
HandOver(bus, "/org/freedesktop/portal/documents")
GLib.MainLoop().run()
