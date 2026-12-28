#!/usr/bin/env python3
"""Tells VMware's graphics driver how large its screens are meant to be, as VMware's own tools do when the window changes: then that is a
size the screen has, and the one it prefers. screen.py 2560x1440 (root; until the next start of the machine)
With several sizes there are as many screens, side by side: screen.py 2560x1440 1920x1080 plugs a second one in, and with one size it is pulled out."""
import fcntl, os, struct, sys, ctypes
sizes = [tuple(map(int, s.split("x"))) for s in sys.argv[1:]]
rects = b"".join(struct.pack("iiII", sum(w for w, _ in sizes[:n]), 0, *size) for n, size in enumerate(sizes))
rect = ctypes.create_string_buffer(rects); asked = struct.pack("IIQ", len(sizes), 0, ctypes.addressof(rect))
card = os.open("/dev/dri/renderD128", os.O_RDWR)
fcntl.ioctl(card, 1 << 30 | len(asked) << 16 | ord("d") << 8 | 0x40 + 20, asked)
