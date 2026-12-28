"""A window that reports exactly the damage it draws: patch.py TITLE KIND BLINK [APP_ID]
KIND is `board`, black and white by turns pixel by pixel, drawn for the very scale it is
told, or `glass`, a dark one that can be seen through, or eight digits: another colour, as ARGB
with the alpha already in it. A patch of 20 by 10 pixels at 40, 40
changes every BLINK milliseconds (0: never), and nothing but that is given as changed.
On SIGUSR1 it asks for fullscreen, and on SIGUSR2 to leave it; it says `heard` once Minato has read that.
On SIGHUP it gets lower by itself, by 4 pixels every 30 ms, 60 times, and on the next one higher again."""
import mmap, os, signal, struct, sys, time
from wire import Wire

title, kind, blink = sys.argv[1], sys.argv[2], int(sys.argv[3]) / 1000
app = sys.argv[4] if len(sys.argv) > 4 else title
w = Wire()
w.s.settimeout(0.005)
compositor, shm, base = w.bind("wl_compositor", 4), w.bind("wl_shm"), w.bind("xdg_wm_base")
views, scales = w.bind("wp_viewporter"), w.bind("wp_fractional_scale_manager_v1")
W, H = 2048, 1536
fd = os.memfd_create("picture")
os.ftruncate(fd, W * H * 8)
memory = mmap.mmap(fd, W * H * 8)
if kind == "board":
    even, odd = struct.pack("<II", 0xFF000000, 0xFFFFFFFF) * (W // 2), struct.pack("<II", 0xFFFFFFFF, 0xFF000000) * (W // 2)
else:
    even = odd = struct.pack("<I", 0x60181825 if kind == "glass" else int(kind, 16)) * W
one = (even + odd) * (H // 2)
memory[: W * H * 4] = memory[W * H * 4 :] = one
for y in range(40, 50) if blink else ():
    for n, colour in enumerate((0xFFF38BA8, 0xFFA6E3A1)):
        at = (n * W * H + y * W + 40) * 4
        memory[at : at + 80] = struct.pack("<I", colour) * 20
pool = w.new()
w.send(shm, 0, pool, W * H * 8, fd=fd)


def make(maker, op, *about):
    """One more object. Their ids have to be used in order."""
    obj = w.new()
    w.send(maker, op, obj, *about)
    return obj


surface = make(compositor, 0)
view, scale = make(views, 1, surface), make(scales, 1, surface)
xdg = make(base, 2, surface)
top = make(xdg, 1)
w.send(top, 2, title.encode())
w.send(top, 3, app.encode())
w.send(surface, 6)
by, size, buffers, which, due = 1.0, (640, 480), None, 0, time.monotonic() + blink


def show(all_of_it):
    if all_of_it:
        # halves are rounded up, as the protocol says
        px = [max(1, int(v * by + 0.5)) for v in size]
        for b in buffers or ():
            w.send(b, 0)
        made = [make(pool, 0, n * W * H * 4, px[0], px[1], W * 4, 1 if kind == "board" else 0) for n in (0, 1)]
        w.send(view, 2, *size)
        w.send(surface, 1, made[which], 0, 0)
        w.send(surface, 9, 0, 0, *px)
        w.send(surface, 6)
        return made
    w.send(surface, 1, buffers[which], 0, 0)
    w.send(surface, 9, 40, 40, 20, 10)
    w.send(surface, 6)
    return buffers


# a signal may come in the middle of a request, so it only leaves a note
told, asked = [], []
signal.signal(signal.SIGUSR1, lambda *_: told.append((11, 0)))
signal.signal(signal.SIGUSR2, lambda *_: told.append((12,)))
steps, way, step, wanted = 0, 4, 0, None
def itself(*_):
    global steps, way
    steps, way = 60, -way
signal.signal(signal.SIGHUP, itself)
end = time.monotonic() + 600  # it ends with its desktop; this is only for when that hangs
while time.monotonic() < end:
    while told:
        w.send(top, *told.pop(0))
        asked.append(make(1, 0))
    try:
        for obj, op, body in w.events():
            if obj == base and op == 0:
                w.send(base, 3, *struct.unpack("<I", body))
            elif obj == 1 and op == 0:
                sys.exit(f"error {body!r}")
            elif obj in asked:
                print("heard", flush=True)
            elif obj == scale and op == 0:
                by = struct.unpack("<I", body)[0] / 120
                if buffers:
                    buffers = show(True)
            elif obj == top and op == 0:
                # told the same again, it keeps the size it has chosen
                before, wanted = wanted, struct.unpack_from("<ii", body)
                if wanted != before:
                    size = tuple(v or d for v, d in zip(wanted, size))
            elif obj == top and op == 1:
                sys.exit(0)
            elif obj == xdg and op == 0:
                w.send(xdg, 4, *struct.unpack("<I", body))
                buffers = show(True)
            if blink and time.monotonic() >= due or steps and time.monotonic() >= step:
                break
        else:
            sys.exit(0)
    except TimeoutError:
        pass
    if blink and buffers and time.monotonic() >= due:
        due, which = time.monotonic() + blink, 1 - which
        buffers = show(False)
    if steps and buffers and time.monotonic() >= step:
        steps, step, size = steps - 1, time.monotonic() + 0.03, (size[0], size[1] + way)
        buffers = show(True)
