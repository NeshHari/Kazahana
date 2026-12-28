#!/usr/bin/env python3
"""A keyboard and a pointer made in the kernel (uinput), so that the desktop, and the keycaster too, get what real devices give.
Needs root. Reads lines: "k CODE 1|0", "b CODE 1|0", "m X Y" (0 to 32767, over the whole screen), "w DOWN", "q"."""
import fcntl, os, struct, sys

def event(fd, *triples):
    for t, c, v in (*triples, (0, 0, 0)): os.write(fd, struct.pack("llHHi", 0, 0, t, c, v))

def make(name, keys, place=False):
    fd = os.open("/dev/uinput", os.O_WRONLY); ask = lambda n, v: fcntl.ioctl(fd, 0x40045500 | n, v)
    for kind in (0, 1, *((2, 3) if place else ())): ask(100, kind)
    for k in keys: ask(101, k)
    most = [0] * 64
    if place:
        ask(102, 8)  # the wheel
        for a in (0, 1): ask(103, a); most[a] = 32767
    os.write(fd, struct.pack("80sHHHHI", name.encode(), 3, 0x1D1, 2 if place else 1, 1, 0) + struct.pack("64i", *most) + bytes(256) + bytes(512))
    fcntl.ioctl(fd, 0x5501); return fd

keys, pointer = make("Film keyboard", range(1, 249)), make("Film pointer", (272, 273, 274), True)
print("ready", flush=True)
for line in sys.stdin:
    w = line.split()
    if not w: continue
    if w[0] == "q": break
    n = [int(x) for x in w[1:]]
    if w[0] == "k": event(keys, (1, *n))
    elif w[0] == "b": event(pointer, (1, *n))
    elif w[0] == "m": event(pointer, (3, 0, n[0]), (3, 1, n[1]))
    elif w[0] == "w": event(pointer, (2, 8, -n[0]))
