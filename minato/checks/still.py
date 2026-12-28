"""Something that opens under a still pointer: a layer over the whole screen.

  still.py       it has its mouse before it shows anything
  still.py late  it asks for its mouse only when it has been seen for half a second

It prints `pointer X Y` when the pointer enters it, and ends after two seconds."""
import os, socket, struct, sys, time
from wire import Wire

w = Wire(wait=0.1)
compositor, shm, layers, seat = (w.bind(i) for i in ("wl_compositor", "wl_shm", "zwlr_layer_shell_v1", "wl_seat"))
surface, layer, mouse = w.new(), w.new(), 0
w.send(compositor, 0, surface)
w.send(layers, 0, layer, surface, 0, 3, b"still")
w.send(layer, 1, 15)
w.send(layer, 2, -1)
w.send(surface, 6)


def ask():
    global mouse
    mouse = w.new()
    w.send(seat, 0, mouse)


def show(wide, high):
    fd = os.memfd_create("still")
    os.truncate(fd, wide * high * 4)
    pool, buffer = w.new(), w.new()
    w.send(shm, 0, pool, wide * high * 4, fd=fd)
    w.send(pool, 0, buffer, 0, wide, high, wide * 4, 1)
    w.send(surface, 1, buffer, 0, 0)
    w.send(surface, 2, 0, 0, wide, high)
    w.send(surface, 6)


if sys.argv[1:] != ["late"]:
    ask()
began, seen = time.monotonic(), None
while time.monotonic() < began + 2:
    if seen and not mouse and time.monotonic() > seen + 0.5:
        ask()
    try:
        for obj, op, b in w.events():
            if obj == layer and op == 0:
                serial, wide, high = struct.unpack("<3I", b)
                w.send(layer, 6, serial)
                show(wide, high)
                seen = time.monotonic()
            elif mouse and obj == mouse and op == 0:
                x, y = struct.unpack("<ii", b[8:16])
                print("pointer", x // 256, y // 256, flush=True)
            elif obj == 1 and op == 0:
                sys.exit(f"error {b!r}")
    except socket.timeout:
        pass
