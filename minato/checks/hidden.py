"""A window that draws at every frame callback, as a game does.
Every second it prints how many there were: `second N`.
With `patient` it draws a new size only after the frame callback of its last picture, as Qt does, and
prints how long that took: `after N ms`."""
import os, struct, sys, time
from wire import Wire

w = Wire(wait=0.2)
compositor, shm, base = w.bind("wl_compositor", 4), w.bind("wl_shm"), w.bind("xdg_wm_base")
W, H = 2048, 1536
fd = os.memfd_create("picture")
os.write(fd, struct.pack("<I", 0xFFA6E3A1) * (W * H))
pool, surface, xdg, top = (w.new() for _ in range(4))
w.send(shm, 0, pool, W * H * 4, fd=fd)
w.send(compositor, 0, surface)
w.send(base, 2, xdg, surface)
w.send(xdg, 1, top)
w.send(top, 2, b"hidden")
if sys.argv[1:] == ["full"]:  # before it shows anything, as many games do
    w.send(top, 11, 0)
w.send(surface, 6)
size, buffer, told, frame, since = (640, 480), None, 0, None, time.monotonic()
patient, asked = sys.argv[1:] == ["patient"], None


def draw():
    global frame
    frame = w.new()
    w.send(surface, 3, frame)
    w.send(surface, 1, buffer, 0, 0)
    w.send(surface, 2, 0, 0, 8, 8)
    w.send(surface, 6)


while time.monotonic() - since < 60:
    try:
        for obj, op, body in w.events():
            if obj == base and op == 0:
                w.send(base, 3, *struct.unpack("<I", body))
            elif obj == 1 and op == 0:
                sys.exit(f"error {body!r}")
            elif obj == top and op == 0:
                a, b = struct.unpack_from("<ii", body)
                size = (min(a or 640, W), min(b or 480, H))
            elif obj == xdg and op == 0:
                w.send(xdg, 4, *struct.unpack("<I", body))
                if patient and buffer:
                    asked = asked or time.monotonic()
                    continue
                buffer = w.new()
                w.send(pool, 0, buffer, 0, *size, W * 4, 1)
                draw()
            elif obj == frame and op == 0:
                told += 1
                if asked:
                    print("after", round((time.monotonic() - asked) * 1000), "ms", flush=True)
                    sys.exit()
                draw()
            if time.monotonic() - since >= 1:
                print("second", told, flush=True)
                told, since = 0, time.monotonic()
    except TimeoutError:
        if time.monotonic() - since >= 1:
            print("second", told, flush=True)
            told, since = 0, time.monotonic()
