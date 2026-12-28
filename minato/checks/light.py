"""Windows that cost next to nothing, for measuring and for stress: light.py COUNT SECONDS [AT_ONCE]
opens COUNT windows one after the other, AT_ONCE of them there together, and closes them."""
import os, struct, sys, time
from wire import Wire

count, seconds, at_once = int(sys.argv[1]), float(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 1
w = Wire(wait=0.002)
compositor, shm, base = w.bind("wl_compositor", 4), w.bind("wl_shm"), w.bind("xdg_wm_base")
W, H = 2048, 1536
fd = os.memfd_create("picture")
os.write(fd, struct.pack("<I", 0xFFFAB387) * (W * H))
pool = w.new()
w.send(shm, 0, pool, W * H * 4, fd=fd)
there, shown, sizes = [], {}, {}


def open_one():
    surface, xdg, top = w.new(), w.new(), w.new()
    w.send(compositor, 0, surface)
    w.send(base, 2, xdg, surface)
    w.send(xdg, 1, top)
    w.send(top, 2, b"light")
    w.send(surface, 6)
    there.append((surface, xdg, top))


def close_one():
    surface, xdg, top = there.pop(0)
    for obj in (top, xdg, surface):
        w.send(obj, 0)
    if xdg in shown:
        w.send(shown.pop(xdg), 0)


def listen(until):
    while time.monotonic() < until:
        try:
            for obj, op, body in w.events():
                if obj == base and op == 0:
                    w.send(base, 3, *struct.unpack("<I", body))
                elif obj == 1 and op == 0:
                    sys.exit(f"error {body!r}")
                for surface, xdg, top in there:
                    if obj == top and op == 0:
                        sizes[xdg] = struct.unpack_from("<ii", body)
                    elif obj == xdg and op == 0:
                        width, height = (max(1, min(v or d, m)) for v, d, m in zip(sizes.get(xdg, (0, 0)), (640, 480), (W, H)))
                        w.send(xdg, 4, *struct.unpack("<I", body))
                        if xdg in shown:
                            w.send(shown[xdg], 0)
                        shown[xdg] = w.new()
                        w.send(pool, 0, shown[xdg], 0, width, height, W * 4, 1)
                        w.send(surface, 1, shown[xdg], 0, 0)
                        w.send(surface, 2, 0, 0, width, height)
                        w.send(surface, 6)
                if time.monotonic() >= until:
                    return
        except TimeoutError:
            pass


for n in range(count):
    open_one()
    listen(time.monotonic() + seconds / count)
    if len(there) >= at_once:
        close_one()
while there:
    close_one()
listen(time.monotonic() + 0.3)
