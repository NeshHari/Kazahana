"""Commits that wait for their turn. `turns.py fifo N`: N at once, each to be shown after the one
before it. `turns.py time MS`: one that must not be shown before MS are over. It prints when each
was shown, in ms from the start, or `lost` for one that never was. A third argument is how many
seconds it waits before it begins."""
import os, struct, sys, time
from wire import Wire

what, count = sys.argv[1], int(sys.argv[2])
w = Wire(wait=15)
compositor, shm, base = w.bind("wl_compositor", 4), w.bind("wl_shm"), w.bind("xdg_wm_base")
seen = w.bind("wp_presentation")
maker = w.bind("wp_fifo_manager_v1" if what == "fifo" else "wp_commit_timing_manager_v1")
W, H = 2048, 1536
fd = os.memfd_create("picture")
os.write(fd, struct.pack("<I", 0xFFA6E3A1) * (W * H))
pool, surface, xdg, top, turn = (w.new() for _ in range(5))
w.send(shm, 0, pool, W * H * 4, fd=fd)
w.send(compositor, 0, surface)
w.send(base, 2, xdg, surface)
w.send(xdg, 1, top)
w.send(maker, 1, turn, surface)
w.send(surface, 6)
size, waits, start = (640, 480), {}, None


def picture():
    buffer = w.new()
    w.send(pool, 0, buffer, 0, *size, W * 4, 1)
    w.send(surface, 1, buffer, 0, 0)
    w.send(surface, 2, 0, 0, *size)


def go():
    global start
    start = time.monotonic()
    for n in range(count if what == "fifo" else 1):
        picture()
        if what == "fifo":
            w.send(turn, 0)  # set_barrier
            if n:
                w.send(turn, 1)  # wait_barrier
        else:
            at = start + count / 1000
            w.send(turn, 0, 0, int(at), int(at % 1 * 1e9))
        told = w.new()
        w.send(seen, 1, surface, told)
        waits[told] = n
        w.send(surface, 6)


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
        picture()
        w.send(surface, 6)
        if start is None and size != (640, 480):
            time.sleep(float(sys.argv[3]) if len(sys.argv) > 3 else 1)
            go()
    elif obj in waits and op in (1, 2):
        hi, lo, ns = struct.unpack_from("<III", body) if op == 1 else (0, 0, 0)
        print(f"{((hi << 32 | lo) + ns / 1e9 - start) * 1000:.1f}" if op == 1 else "lost", flush=True)
        del waits[obj]
        if not waits:
            break
