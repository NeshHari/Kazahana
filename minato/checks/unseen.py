"""A window that draws at every frame callback and only then, as many programs do: also a new size and a
new theme. It prints each new one that it draws, `drew WIDTHxHEIGHT THEME`, with the time since it was
asked for that size, and at every line on its input `frames N`, how many it drew since the last."""
import os, select, struct, sys, time
from wire import Wire

w = Wire(wait=0.02)
compositor, shm, base = w.bind("wl_compositor", 4), w.bind("wl_shm"), w.bind("xdg_wm_base")
W, H = 2048, 1536
fd = os.memfd_create("picture")
os.write(fd, struct.pack("<I", 0xFFA6E3A1) * (W * H))
pool, surface, xdg, top = (w.new() for _ in range(4))
w.send(shm, 0, pool, W * H * 4, fd=fd)
w.send(compositor, 0, surface)
w.send(base, 2, xdg, surface)
w.send(xdg, 1, top)
w.send(top, 2, b"patient")
w.send(surface, 6)
size, frame, serial, asked, shown, frames = (640, 480), None, None, time.monotonic(), None, 0
file = os.environ["XDG_STATE_HOME"] + "/xw/theme"


def draw():
    global frame, serial, shown, frames
    if serial is not None:
        w.send(xdg, 4, serial)
        serial = None
    buffer, frame = w.new(), w.new()
    w.send(pool, 0, buffer, 0, *size, W * 4, 1)
    w.send(surface, 3, frame)
    w.send(surface, 1, buffer, 0, 0)
    w.send(surface, 2, 0, 0, 8, 8)
    w.send(surface, 6)
    frames += 1
    now = "%dx%d %s" % (*size, open(file).read().strip() if os.path.exists(file) else "none")
    if now != shown:
        print("drew", now, round((time.monotonic() - asked) * 1000), flush=True)
        shown = now


def answer():
    global frames
    if select.select([0], [], [], 0)[0]:
        if not sys.stdin.readline():
            sys.exit()
        print("frames", frames, flush=True)
        frames = 0


while True:
    answer()
    try:
        # While it draws, the events never pause for long enough to end this loop.
        for obj, op, body in w.events():
            answer()
            if obj == base and op == 0:
                w.send(base, 3, *struct.unpack("<I", body))
            elif obj == 1 and op == 0:
                sys.exit(f"error {body!r}")
            elif obj == top and op == 0:
                a, b = struct.unpack_from("<ii", body)
                size = (min(a or 640, W), min(b or 480, H))
            elif obj == xdg and op == 0:
                (serial,), asked = struct.unpack("<I", body), time.monotonic()
                if frame is None:
                    draw()
            elif obj == frame and op == 0:
                draw()
        else:  # the compositor is gone
            sys.exit()
    except TimeoutError:
        pass
