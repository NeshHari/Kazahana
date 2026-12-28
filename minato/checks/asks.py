"""A red window that asks for attention by xdg_activation_v1, once, when it gets SIGUSR1."""
import mmap, os, signal, socket, struct, sys
from wire import Wire

w = Wire(wait=0.1)
compositor, shm, base, activation = (w.bind(i) for i in ("wl_compositor", "wl_shm", "xdg_wm_base", "xdg_activation_v1"))
surface, role, window, token = w.new(), w.new(), w.new(), 0
w.send(compositor, 0, surface)
w.send(base, 2, role, surface)
w.send(role, 1, window)
w.send(window, 2, b"asks")
w.send(surface, 6)
size, wishes = (400, 300), []
signal.signal(signal.SIGUSR1, lambda *_: wishes.append(1))


def show(wide, high):
    fd = os.memfd_create("asks")
    os.truncate(fd, wide * high * 4)
    with mmap.mmap(fd, wide * high * 4) as m:
        m[:] = b"\0\0\xff\xff" * (wide * high)
    pool, buffer = w.new(), w.new()
    w.send(shm, 0, pool, wide * high * 4, fd=fd)
    w.send(pool, 0, buffer, 0, wide, high, wide * 4, 1)
    w.send(surface, 1, buffer, 0, 0)
    w.send(surface, 2, 0, 0, wide, high)
    w.send(surface, 6)


while True:
    if wishes:
        wishes.clear()
        token = w.new()
        w.send(activation, 1, token)
        w.send(token, 3)
    try:
        for obj, op, b in w.events():
            if obj == window and op == 0:
                size = tuple(n or old for n, old in zip(struct.unpack_from("<ii", b), size))
            elif obj == window and op == 1:
                sys.exit()
            elif obj == role and op == 0:
                w.send(role, 4, *struct.unpack("<I", b))
                show(*size)
            elif obj == base and op == 0:
                w.send(base, 3, *struct.unpack("<I", b))
            elif token and obj == token and op == 0:
                w.send(activation, 2, b[4 : 3 + struct.unpack_from("<I", b)[0]], surface)
            elif obj == 1 and op == 0:
                sys.exit(f"error {b!r}")
        sys.exit()
    except socket.timeout:
        pass
