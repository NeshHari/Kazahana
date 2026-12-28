#!/usr/bin/env python3
"""A keyboard and a mouse in the kernel, for trying Minato on a real screen: they reach it as
real ones do, through libinput. Needs /dev/uinput, so root. Lines on stdin:
    key logo+shift+j | move 40 -10 | click | press logo / release logo | wait 0.5
With the argument `all` there are also a touchpad of 100 by 60 mm, a touch screen, a
tablet with a pen and a second keyboard, and more lines:
    pad 3 0 -30 200       three fingers down, 30 mm up in 200 ms, and lifted
    tap 2 | rest 3 0.5 | pinch 1.8
    glass 0 down 0.5 0.5 | glass 0 by 0.6 0.5 | glass 0 up      where on it, from 0 to 1
    pen 0.5 0.5 0 | pen 0.5 0.5 0.7 | penbutton 1 | penaway     where, and how hard
    second a              a key of the second keyboard
    unplug glass          or pad, pen, second
    say WORD              prints WORD once every line before it is done"""
import fcntl, os, struct, sys, time

KEYS = dict(esc=1, backspace=14, tab=15, enter=28, ctrl=29, shift=42, alt=56, space=57, logo=125, left=105, right=106, up=103, down=108)
KEYS.update({c: 2 + i for i, c in enumerate("1234567890")})
for first, row in ((16, "qwertyuiop"), (30, "asdfghjkl"), (44, "zxcvbnm")):
    KEYS.update({c: first + i for i, c in enumerate(row)})
KEYS.update({f"f{i}": 58 + i for i in range(1, 11)})
SYN, KEY, REL, LEFT = 0, 1, 2, 0x110


def device(name, keys, rels=(), axes={}, props=()):
    """axes: number -> (maximum, units per mm), or (minimum, maximum, units per mm)"""
    fd = os.open("/dev/uinput", os.O_WRONLY | os.O_NONBLOCK)
    for bit in [KEY] + ([REL] if rels else []) + ([ABS] if axes else []):
        fcntl.ioctl(fd, 0x40045564, bit)
    for k in keys:
        fcntl.ioctl(fd, 0x40045565, k)
    for r in rels:
        fcntl.ioctl(fd, 0x40045566, r)
    for p in props:
        fcntl.ioctl(fd, 0x4004556E, p)
    for a, reach in axes.items():
        least, most, fine = reach if len(reach) == 3 else (0, *reach)
        fcntl.ioctl(fd, 0x40045567, a)
        fcntl.ioctl(fd, 0x401C5504, struct.pack("HHiiiiii", a, 0, 0, least, most, 0, 0, fine))
    fcntl.ioctl(fd, 0x405C5503, struct.pack("HHHH80sI", 3, 0x1209, 0x0001 + len(made), 1, name.encode(), 0))
    fcntl.ioctl(fd, 0x5501)
    made.append(fd)
    return fd


def send(fd, *events):
    for kind, code, value in (*events, (SYN, 0, 0)):
        os.write(fd, struct.pack("llHHi", 0, 0, kind, code, value))


ABS, SLOT, MX, MY, TRACK, TOUCHING = 3, 0x2F, 0x35, 0x36, 0x39, 0x14A
TOOLS = {1: 0x145, 2: 0x14D, 3: 0x14E, 4: 0x14F, 5: 0x148}
made, track = [], 0
keyboard, mouse = device("minato test keyboard", range(1, 128)), device("minato test mouse", [LEFT, 0x111, 0x112], [0, 1, 8])
if "all" in sys.argv:
    fingers = {SLOT: (4, 0), TRACK: (65535, 0)}
    more = {
        "pad": device("minato test touchpad", [LEFT, TOUCHING, *TOOLS.values()], axes={0: (4000, 40), 1: (2400, 40), MX: (4000, 40), MY: (2400, 40), **fingers}, props=[0, 2]),
        "glass": device("minato test glass", [TOUCHING], axes={0: (10000, 40), 1: (10000, 40), MX: (10000, 40), MY: (10000, 40), **fingers}, props=[1]),
        "pen": device("minato test tablet", [0x140, 0x141, TOUCHING, 0x14B, 0x14C], axes={0: (10000, 40), 1: (10000, 40), 0x18: (1000, 0), 0x1A: (-60, 60, 57), 0x1B: (-60, 60, 57)}),
        "second": device("minato test second", range(1, 128)),
    }
time.sleep(1.5)


def down(fd, spots):
    """Puts a finger down at each of these places."""
    global track
    events = []
    for n, (x, y) in enumerate(spots):
        track += 1
        events += [(ABS, SLOT, n), (ABS, TRACK, track), (ABS, MX, int(x)), (ABS, MY, int(y))]
    send(fd, *events, (KEY, TOUCHING, 1), (KEY, TOOLS[len(spots)], 1), (ABS, 0, int(spots[0][0])), (ABS, 1, int(spots[0][1])))


def by(fd, spots):
    send(fd, *(e for n, (x, y) in enumerate(spots) for e in ((ABS, SLOT, n), (ABS, MX, int(x)), (ABS, MY, int(y)))), (ABS, 0, int(spots[0][0])), (ABS, 1, int(spots[0][1])))


def up(fd, n):
    send(fd, *(e for i in range(n) for e in ((ABS, SLOT, i), (ABS, TRACK, -1))), (KEY, TOUCHING, 0), (KEY, TOOLS[n], 0))


def along(fd, start, end, ms):
    """Moves fingers from start to end in ms, a report every 8 ms, and lifts them."""
    down(fd, start)
    steps = max(1, ms // 8)
    for k in range(1, steps + 1):
        time.sleep(0.008)
        by(fd, [(a + (c - a) * k / steps, b + (d - b) * k / steps) for (a, b), (c, d) in zip(start, end)])
    time.sleep(0.008)
    up(fd, len(start))


pen_near = pen_down = False
on_glass = set()
for line in sys.stdin:
    word, *rest = line.split() or [""]
    if word in ("key", "second"):
        board = keyboard if word == "key" else more["second"]
        chord = [KEYS[k] for k in rest[0].split("+")]
        for k in chord:
            send(board, (KEY, k, 1))
        time.sleep(0.03)
        for k in reversed(chord):
            send(board, (KEY, k, 0))
    elif word in ("press", "release"):
        send(keyboard, (KEY, KEYS[rest[0]], int(word == "press")))
    elif word == "move":
        send(mouse, (REL, 0, int(rest[0])), (REL, 1, int(rest[1])))
    elif word == "click":
        send(mouse, (KEY, LEFT, 1)); time.sleep(0.03); send(mouse, (KEY, LEFT, 0))
    elif word == "wait":
        time.sleep(float(rest[0]))
    elif word == "say":
        print(rest[0], flush=True)
    elif word == "pad":
        n, x, y, ms = (int(r) for r in rest)
        start = [(1200 + 500 * i, 1200 - y * 20) for i in range(n)]
        along(more["pad"], start, [(a + x * 40, b + y * 40) for a, b in start], ms)
    elif word == "tap":
        n = int(rest[0])
        down(more["pad"], [(1200 + 500 * i, 1200) for i in range(n)]); time.sleep(0.04); up(more["pad"], n)
        time.sleep(0.4)
    elif word == "rest":
        n = int(rest[0])
        down(more["pad"], [(1200 + 500 * i, 1200) for i in range(n)]); time.sleep(float(rest[1])); up(more["pad"], n)
    elif word == "pinch":
        a, b = 400, 400 * float(rest[0])
        along(more["pad"], [(2000 - a, 1200 + a / 2), (2000 + a, 1200 - a / 2)], [(2000 - b, 1200 + b / 2), (2000 + b, 1200 - b / 2)], 400)
    elif word == "glass":
        n, how = int(rest[0]), rest[1]
        place = [(ABS, MX, int(float(rest[2]) * 10000)), (ABS, MY, int(float(rest[3]) * 10000))] if how != "up" else []
        track += 1
        first = how == "down" and not on_glass
        (on_glass.add if how != "up" else on_glass.discard)(n)
        send(more["glass"], (ABS, SLOT, n), *([(ABS, TRACK, track if how == "down" else -1)] if how != "by" else []), *place, *([(KEY, TOUCHING, 1)] if first else []), *([(KEY, TOUCHING, 0)] if not on_glass else []))
    elif word == "pen":
        x, y, hard = (float(r) for r in rest)
        events = [(ABS, 0, int(x * 10000)), (ABS, 1, int(y * 10000)), (ABS, 0x18, int(hard * 1000)), (ABS, 0x1A, 30), (ABS, 0x1B, -15)]
        if not pen_near: events.append((KEY, 0x140, 1))
        if (hard > 0) != pen_down: events.append((KEY, TOUCHING, int(hard > 0)))
        pen_near, pen_down = True, hard > 0
        send(more["pen"], *events)
    elif word == "penbutton":
        send(more["pen"], (KEY, 0x14B, int(rest[0])))
    elif word == "penaway":
        send(more["pen"], (ABS, 0x18, 0), (KEY, TOUCHING, 0), (KEY, 0x140, 0))
        pen_near = pen_down = False
    elif word == "unplug":
        os.close(more.pop(rest[0]))
    time.sleep(0.01)
