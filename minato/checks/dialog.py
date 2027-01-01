"""A window and, when it gets SIGUSR1, its dialog of 400 by 300 pixels: dialog.py"""
import mmap, os, signal, struct, sys
from wire import Wire

w = Wire(wait=0.1)
compositor, shm, base = (w.bind(i) for i in ("wl_compositor", "wl_shm", "xdg_wm_base"))
wins, wishes = {}, []
signal.signal(signal.SIGUSR1, lambda *_: wishes.append(1))


def opens(title, size, colour, parent=0):
    surface, role, window = w.new(), w.new(), w.new()
    w.send(compositor, 0, surface)
    w.send(base, 2, role, surface)
    w.send(role, 1, window)
    w.send(window, 2, title)
    if parent:
        w.send(window, 1, parent)
    w.send(surface, 6)
    wins[window] = dict(surface=surface, role=role, size=size, colour=colour)
    return window


def show(surface, size, colour, **_):
    wide, high = size
    fd = os.memfd_create("dialog")
    os.truncate(fd, wide * high * 4)
    with mmap.mmap(fd, wide * high * 4) as m:
        m[:] = colour * (wide * high)
    pool, buffer = w.new(), w.new()
    w.send(shm, 0, pool, wide * high * 4, fd=fd)
    os.close(fd)
    w.send(pool, 0, buffer, 0, wide, high, wide * 4, 1)
    w.send(surface, 1, buffer, 0, 0)
    w.send(surface, 2, 0, 0, wide, high)
    w.send(surface, 6)


main = opens(b"main", (640, 480), b"\xfa\xb4\x89\xff")
while True:
    if wishes:
        wishes.clear()
        opens(b"its dialog", (400, 300), b"\xa1\xe3\xa6\xff", main)
    try:
        for obj, op, b in w.events():
            if obj in wins and op == 0:
                it = wins[obj]
                it["size"] = tuple(n or old for n, old in zip(struct.unpack_from("<ii", b), it["size"]))
            elif obj == main and op == 1:
                sys.exit()
            elif obj in wins and op == 1:
                it = wins.pop(obj)
                for gone in (obj, it["role"], it["surface"]):
                    w.send(gone, 0)
            elif obj == base and op == 0:
                w.send(base, 3, *struct.unpack("<I", b))
            elif obj == 1 and op == 0:
                sys.exit(f"error {b!r}")
            elif op == 0:
                for it in wins.values():
                    if it["role"] == obj:
                        w.send(obj, 4, *struct.unpack("<I", b))
                        show(**it)
        sys.exit()
    except TimeoutError:
        pass
