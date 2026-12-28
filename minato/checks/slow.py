"""Clients that hold others up without breaking a rule: slow.py KIND [NUMBER]. Each prints one line.

    flood      talks without a pause; how long does another wait meanwhile?
    deaf       binds everything and never reads; is it let go, and not kept for ever?
    crowd      NUMBER programs that say nothing; how long does another wait?
    files      takes every file Minato may have; can anyone get in afterwards?
    unready    a window that never answers its sizes; does another get its own?
    half       half a request, and then nothing
    titles     a window that changes its title without a pause, for NUMBER seconds
    pieces     a window whose region has a hundred thousand small pieces; how long does another wait?"""
import os, random, socket, struct, sys, threading, time
from wild import Client, Gone, memory


def wait_of(tries=5):
    """The longest another program waits to be let in, and then for an answer, in ms."""
    t = time.monotonic()
    c = Client(random.Random(1))
    worst = time.monotonic() - t
    for _ in range(tries):
        t = time.monotonic()
        if not c.roundtrip(20):
            return 99999
        worst = max(worst, time.monotonic() - t)
        time.sleep(0.02)
    c.end()
    return round(worst * 1000)


def flood():
    c, stop = Client(random.Random(2)), []
    c.bind("wl_compositor")
    c.surface()
    c.flush()
    # wl_surface.damage, for ever
    word = struct.pack("<IIiiii", c.kinds["wl_surface"][0], 24 << 16 | 2, 0, 0, 5, 5) * 2000
    sent = [0]

    def talk():
        c.s.settimeout(5)
        while not stop:
            try:
                sent[0] += c.s.send(word)
            except OSError:
                return
    t = threading.Thread(target=talk)
    t.start()
    time.sleep(0.5)
    ms = wait_of(20)
    stop.append(1)
    t.join()
    print(f"flood {ms} ms while {sent[0] >> 20} MB came in")


def deaf():
    c = Client(random.Random(3))
    for i in {i for _, i, _ in c.names} - {"ext_session_lock_manager_v1", "river_window_manager_v1"}:
        c.bind(i)
    c.flush()
    n = 0
    try:
        while n < 400000:
            c.call(1, "sync")
            n += 1
            if n % 100 == 0:
                c.flush()
    except Gone:
        pass
    print(f"deaf {'let go' if n < 400000 else 'kept'}, another waited {wait_of()} ms")


def crowd(n):
    all_ = [Client(random.Random(i)) for i in range(n)]
    ms = wait_of()
    [c.end() for c in all_]
    print(f"crowd {ms} ms with {n} there")


def files(n):
    c, inside = Client(random.Random(4)), []
    shm = c.bind("wl_shm")
    try:
        for _ in range(n):
            c.call(shm, "create_pool", fd=memory(4096), size=4096)
        c.roundtrip()
    except Gone:
        pass
    # and some that connect meanwhile
    for _ in range(40):
        s = socket.socket(socket.AF_UNIX)
        s.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"]))
        inside.append(s)
    time.sleep(0.5)
    [s.close() for s in inside]
    c.end()
    time.sleep(0.5)
    print(f"files: the next one waited {wait_of()} ms")


def unready():
    bad = Client(random.Random(5), acks=False)
    bad.window()
    bad.flush()
    good = Client(random.Random(6))
    s, x, t = good.window()
    until = time.monotonic() + 5
    while not good.sizes.get(t, [0])[0] and time.monotonic() < until:
        good.flush()
        good.listen(0.05)
    print("unready: the other one " + ("has its size" if good.sizes.get(t, [0])[0] else "got nothing"))
    good.end()
    bad.end()


def titles(seconds):
    c = Client(random.Random(9))
    s, x, t = c.window()
    until, n = time.monotonic() + seconds, 0
    while time.monotonic() < until and c.roundtrip(20):
        n += 1
        c.call(t, "set_title", title=b"title %d" % n)
    c.end()
    print(f"titles {n}", flush=True)


def pieces(n=100000):
    c = Client(random.Random(8))
    s, x, t = c.window()
    until = time.monotonic() + 5
    while not c.sizes.get(t, [0])[0] and time.monotonic() < until:
        c.flush()
        c.listen(0.05)
    w, h = c.sizes[t][:2]
    squares = [(k * 2 % w, k * 2 // w * 2 % h) for k in range(n)]  # every second one in every second row
    region = c.call(c.one("wl_compositor"), "create_region")
    for at in squares:
        c.call(region, "add", x=at[0], y=at[1], width=1, height=1)
    c.call(s, "set_opaque_region", region=region)
    c.call(s, "set_input_region", region=region)
    worst, buffer = 0, c.plain(w, h, 0xFF88CCAA)
    for _ in range(3):
        c.call(s, "attach", buffer=buffer, x=0, y=0)
        for at in squares:
            c.call(s, "damage", x=at[0], y=at[1], width=1, height=1)
        drawn = c.call(s, "frame")
        c.call(s, "commit")
        c.flush()
        until = time.monotonic() + 20
        while drawn in c.objs and time.monotonic() < until:
            worst = max(worst, wait_of(1))
            c.listen(0.01)
    c.end()
    print(f"pieces {worst} ms")


def half():
    c = Client(random.Random(7))
    c.out += b"\1\0\0\0\0\0"
    c.flush()
    ms = wait_of()
    c.end()
    print(f"half {ms} ms")


if __name__ == "__main__":
    what, numbers = sys.argv[1], [int(a) for a in sys.argv[2:]]
    globals()[what](*numbers)
