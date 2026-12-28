"""An input method that writes X for every a, takes every other key and shows a green
square beside the text: method.py [stay] [back]. With back it types the other keys itself, as fcitx5
does with those it has no use for. It prints the events it gets."""
import os, struct, sys
from wire import Wire

w = Wire(wait=120)
say = lambda *a: print(*a, flush=True)
compositor, shm, seat, manager, keys = w.bind("wl_compositor", 4), w.bind("wl_shm"), w.bind("wl_seat"), w.bind("zwp_input_method_manager_v2"), w.bind("zwp_virtual_keyboard_manager_v1")
method, pool, buffer, surface, shows = (w.new() for _ in range(5))
w.send(manager, 0, seat, method)
W, H = 120, 60
fd = os.memfd_create("picture")
os.write(fd, struct.pack("<I", 0xFF00FF00) * (W * H))
w.send(shm, 0, pool, W * H * 4, fd=fd)
w.send(pool, 0, buffer, 0, W, H, W * 4, 1)
w.send(compositor, 0, surface)
w.send(method, 4, shows, surface)
w.send(surface, 1, buffer, 0, 0)
w.send(surface, 6)
grab, done, on = None, 0, False
back = "back" in sys.argv
if back:
    w.files, board = [], w.new()
    w.send(keys, 0, seat, board)
for obj, op, b in w.events():
    n = struct.unpack(f"<{len(b) // 4}I", b[: len(b) // 4 * 4])
    if obj == method:
        if op == 0: on = True
        elif op == 1: on = False
        elif op == 5:
            done += 1
            if on and not grab:
                grab = w.new()
                w.send(method, 5, grab)
                say("on")
            elif not on and grab and "stay" not in sys.argv:
                w.send(grab, 0)
                grab = None
                say("off")
        elif op == 6: say("unavailable")
    elif obj == shows and op == 0:
        say("text at", *n)
    elif obj == grab and op == 0 and back:
        w.send(board, 0, n[0], n[1], fd=w.files[0])
        os.close(w.files.pop(0))
    elif obj == grab and op == 2 and back:
        w.send(board, 2, *n[1:5])
    elif obj == grab and op == 1:
        say("key", n[2], n[3])
        if n[2] == 30 and n[3] == 1:
            w.send(method, 0, b"X")
            w.send(method, 3, done)
        elif back and n[2] != 30:
            w.send(board, 1, n[1], n[2], n[3])
    elif obj == 1 and op == 0:
        sys.exit(f"error {b!r}")
