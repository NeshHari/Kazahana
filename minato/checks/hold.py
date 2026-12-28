"""A window that locks the pointer while it is over it, as a game does, and prints its relative motion."""
import os, struct, sys
from wire import Wire

w = Wire(wait=60)
W, H = 900, 700
compositor, shm, base, seat = w.bind("wl_compositor", 4), w.bind("wl_shm"), w.bind("xdg_wm_base"), w.bind("wl_seat")
holds, moves = w.bind("zwp_pointer_constraints_v1"), w.bind("zwp_relative_pointer_manager_v1")
fd = os.memfd_create("picture")
os.write(fd, struct.pack("<I", 0xFFFAB387) * (W * H))
pool, buffer, surface, xdg, top, pointer, rel, held = (w.new() for _ in range(8))
w.send(shm, 0, pool, W * H * 4, fd=fd)
w.send(pool, 0, buffer, 0, W, H, W * 4, 1)
w.send(compositor, 0, surface)
w.send(base, 2, xdg, surface)
w.send(xdg, 1, top)
w.send(top, 2, b"hold")
w.send(surface, 6)  # commit
w.send(seat, 0, pointer)
w.send(moves, 1, rel, pointer)
w.send(holds, 1, held, surface, pointer, 0, 2)  # lock_pointer, persistent
shown = False
for obj, op, body in w.events():
    if obj == base and op == 0:
        w.send(base, 3, *struct.unpack("<I", body))
    elif obj == xdg and op == 0:
        w.send(xdg, 4, *struct.unpack("<I", body))
        if not shown:
            w.send(surface, 1, buffer, 0, 0)
        shown = True
        w.send(surface, 6)
    elif obj == held:
        print("held" if op == 0 else "let go", flush=True)
    elif obj == rel:
        dx, dy = struct.unpack_from("<ii", body, 8)
        print("moved", dx // 256, dy // 256, flush=True)
    elif obj == 1 and op == 0:
        sys.exit(f"error {body!r}")
