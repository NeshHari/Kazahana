"""A program that commits another buffer without any damage, and then needs the first one back,
as many do that have only two. Prints whether the buffers were released."""
import os, struct, time
from wire import Wire

w = Wire()
w.s.settimeout(0.1)
compositor, shm, base = w.bind("wl_compositor", 4), w.bind("wl_shm"), w.bind("xdg_wm_base")
W, H = 2048, 1536
fd = os.memfd_create("picture")
os.write(fd, struct.pack("<I", 0xFFFAB387) * (W * H))
pool = w.new()
w.send(shm, 0, pool, W * H * 4, fd=fd)
surface = w.new()
w.send(compositor, 0, surface)
xdg = w.new()
w.send(base, 2, xdg, surface)
top = w.new()
w.send(xdg, 1, top)
w.send(top, 2, b"quiet")
w.send(surface, 6)
size, made, free, back, due = (640, 480), [], [], 0, 0


def show(damage):
    b = free.pop(0)
    w.send(surface, 1, b, 0, 0)
    if damage:
        w.send(surface, 9, 0, 0, *size)
    w.send(surface, 6)


end = time.monotonic() + 9
while time.monotonic() < end:
    try:
        for obj, op, body in w.events():
            if obj == base and op == 0:
                w.send(base, 3, *struct.unpack("<I", body))
            elif obj == 1 and op == 0:
                raise SystemExit(f"error {body!r}")
            elif obj == top and op == 0:
                size = tuple(v or d for v, d in zip(struct.unpack_from("<ii", body), size))
            elif obj == xdg and op == 0:
                w.send(xdg, 4, *struct.unpack("<I", body))
                made, free, back = [], [], 0
                for _ in range(2):
                    made.append(w.new())
                    w.send(pool, 0, made[-1], 0, *size, W * 4, 1)
                free = made[:]
                show(True)
                due = time.monotonic() + 0.7
            elif obj in made and op == 0:
                free.append(obj)
                back += 1
            if due and time.monotonic() > due:
                break
    except TimeoutError:
        pass
    if due and free and time.monotonic() > due:
        show(False)
        due = time.monotonic() + 0.2
print("back" if back >= 10 else f"back {back} times")
