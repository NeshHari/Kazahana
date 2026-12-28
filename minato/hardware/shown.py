"""A program that fills the screen with dma-bufs, as a game or a film does.

    shown.py XR24|NV12 WIDTH HEIGHT SECONDS     smaller than the screen: the compositor makes it larger

The buffers are plain memory; the stand-in (minato/hardware/src/card/buffers.rs) recognises them by their name.
The upper half of the picture is light, the lower half dark, with a stripe down both. Every 8 frames it
sends another buffer with the same picture, so what the card shows can be compared with what the compositor draws.
"""
import mmap, os, struct, sys, time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../checks"))
from wire import Wire

kind, width, height, seconds = sys.argv[1].encode(), *map(int, sys.argv[2:5])
code, film = struct.unpack("<I", kind)[0], kind == b"NV12"
w = Wire(wait=20)
compositor, dmabuf, base, view = w.bind("wl_compositor", 4), w.bind("zwp_linux_dmabuf_v1", 3), w.bind("xdg_wm_base"), w.bind("wp_viewporter")
surface, xdg, top, port = (w.new() for _ in range(4))
w.send(compositor, 0, surface)
w.send(base, 2, xdg, surface)
w.send(xdg, 1, top)
w.send(view, 1, port, surface)
w.send(top, 11, 0)  # fullscreen, on whichever screen
w.send(surface, 6)
layouts, buffers, frame, size, said, turn, end = [], [], None, None, False, 0, time.monotonic() + seconds


def picture(stripe):
    line = width if film else width * 4
    line = (line + 255) // 256 * 256
    at = line * height
    fd = os.memfd_create("played buffer")
    os.ftruncate(fd, at + (line * height // 2 if film else 0))
    m = mmap.mmap(fd, 0)
    for half, light in ((0, 200), (1, 60)):
        row = bytearray(bytes([light]) * line)
        a, b = stripe * width // 8, (stripe + 1) * width // 8
        row[a * line // width if film else a * 4 : b if film else b * 4] = bytes([120]) * ((b - a) * (1 if film else 4))
        m[half * (height // 2) * line : (half + 1) * (height // 2) * line] = bytes(row) * (height // 2)
    if film:
        m[at:] = bytes([128]) * (line * height // 2)
    params, buffer = w.new(), w.new()
    w.send(dmabuf, 1, params)
    high, low = (0, 0) if (0, 0) in layouts else (0x00FFFFFF, 0xFFFFFFFF)
    w.send(params, 1, 0, 0, line, high, low, fd=fd)
    if film:
        w.send(params, 1, 1, at, line, high, low, fd=fd)
    w.send(params, 3, buffer, width, height, code, 0)
    return buffer


def show():
    global frame, turn
    frame = w.new()
    w.send(surface, 3, frame)
    w.send(surface, 1, buffers[turn // 8 % len(buffers)], 0, 0)
    w.send(surface, 2, 0, 0, width, height)
    w.send(surface, 6)
    turn += 1


for obj, op, body in w.events():
    if obj == dmabuf and op == 1:
        form, high, low = struct.unpack("<III", body)
        layouts += [(high, low)] if form == code else []
    elif obj == base and op == 0:
        w.send(base, 3, *struct.unpack("<I", body))
    elif obj == 1 and op == 0:
        sys.exit(f"error {body!r}")
    elif obj == top and op == 0:
        size = struct.unpack_from("<ii", body)
    elif obj == xdg and op == 0:
        w.send(xdg, 4, *struct.unpack("<I", body))
        if size and size[0] > 0:
            w.send(port, 2, *size)
        if not buffers:
            if not layouts:
                sys.exit(f"no {kind.decode()} is taken here")
            buffers = [picture(3) for _ in range(4)]
        show()
    elif obj == frame and op == 0:
        if not said:
            said = True
            print("shown", size, flush=True)
        if time.monotonic() > end:
            break
        show()
