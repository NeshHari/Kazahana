"""A program that says by explicit sync when its buffers are ready. `explicit.py MS`: the first
is ready at once, the second only after MS. It says when the second was shown, in ms, and whether
the first was released by then. `explicit.py never`: the second is never ready."""
import fcntl, os, struct, sys, threading, time
from wire import Wire

late = sys.argv[1]
card = os.open("/dev/dri/card0", os.O_RDWR | os.O_CLOEXEC)


def ask(number, form, *values):
    b = bytearray(struct.pack(form, *values))
    fcntl.ioctl(card, number, b)
    return struct.unpack(form, b)


def points(number, point):
    import ctypes
    handle, value = (ctypes.c_uint32 * 1)(line), (ctypes.c_uint64 * 1)(point)
    ask(number, "QQII", ctypes.addressof(handle), ctypes.addressof(value), 1, 0)
    return value[0]


signal, done = lambda p: points(0xC01864CD, p), lambda: points(0xC01864CB, 0)
line, _ = ask(0xC00864BF, "II", 0, 0)
line_fd = ask(0xC01064C1, "IIiI", line, 0, -1, 0)[2]

w = Wire(wait=20)
compositor, dmabuf, base = w.bind("wl_compositor", 4), w.bind("zwp_linux_dmabuf_v1", 3), w.bind("xdg_wm_base")
seen, manager = w.bind("wp_presentation"), w.bind("wp_linux_drm_syncobj_manager_v1")
XRGB = 0x34325258
surface, xdg, top, timeline, sync = (w.new() for _ in range(5))
w.send(compositor, 0, surface)
w.send(base, 2, xdg, surface)
w.send(xdg, 1, top)
w.send(manager, 2, timeline, fd=line_fd)
w.send(manager, 1, sync, surface)
w.send(surface, 6)
kinds, size, turn, start, told = [], (640, 480), 0, None, None


def picture(ready, free):
    """A dmabuf in memory, with its acquire point and its release point."""
    height, width, _, _, handle, pitch, _ = ask(0xC02064B2, "IIIIIIQ", size[1], size[0], 32, 0, 0, 0, 0)
    fd = ask(0xC00C642D, "IIi", handle, os.O_CLOEXEC | os.O_RDWR, -1)[2]
    params, buffer = w.new(), w.new()
    w.send(dmabuf, 1, params)
    high, low = (0, 0) if (0, 0) in kinds or not kinds else kinds[0]
    w.send(params, 1, 0, 0, pitch, high, low, fd=fd)
    w.send(params, 3, buffer, width, height, XRGB, 0)
    w.send(surface, 1, buffer, 0, 0)
    w.send(surface, 2, 0, 0, width, height)
    w.send(sync, 1, timeline, 0, ready)
    w.send(sync, 2, timeline, 0, free)


for obj, op, body in w.events():
    if obj == dmabuf and op == 1:
        form, high, low = struct.unpack("<III", body)
        kinds += [(high, low)] if form == XRGB else []
    elif obj == base and op == 0:
        w.send(base, 3, *struct.unpack("<I", body))
    elif obj == 1 and op == 0:
        sys.exit(f"error {body!r}")
    elif obj == top and op == 0:
        a, b = struct.unpack_from("<ii", body)
        size = (a or 640, b or 480)
    elif obj == xdg and op == 0:
        w.send(xdg, 4, *struct.unpack("<I", body))
        turn += 2
        signal(turn - 1)
        picture(turn - 1, turn)
        w.send(surface, 6)
        if start is None and size != (640, 480):
            time.sleep(0.5)
            first, start, told = turn, time.monotonic(), w.new()
            turn += 2
            picture(turn - 1, turn)
            w.send(seen, 1, surface, told)
            w.send(surface, 6)
            print("sent", flush=True)
            if late != "never":
                threading.Timer(int(late) / 1000, signal, [turn - 1]).start()
    elif told and obj == told and op in (1, 2):
        time.sleep(0.1)
        print(f"seen {(time.monotonic() - start) * 1000 - 100:.0f}, the first {'given back' if done() >= first else 'kept'}", flush=True)
        break
