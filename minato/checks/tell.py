"""A window of one colour that prints the input it gets: tell.py TITLE COLOUR WHAT..., WHAT being
gestures, touch, tablet, keys, text (it has a text field), all (it wants every key for itself),
drag (a finger on it drags something that looks like a green square),
pull (the same with the pointer's button),
drop (something can be dropped on it),
grow (on a click it says that it cannot be smaller than 900 by 700, and is that large)."""
import os, struct, sys
from wire import Wire

title, colour, *wants = sys.argv[1:]
w = Wire(wait=120)
say = lambda *a: print(*a, flush=True)
F = lambda n: round(n / 256)
compositor, shm, base, seat = w.bind("wl_compositor", 4), w.bind("wl_shm"), w.bind("xdg_wm_base"), w.bind("wl_seat", 5)
# ids have to be used in the order they are given out
surface, xdg, top, pointer = (w.new() for _ in range(4))
keyboard = touch = swipe = pinch = rest = pens = text = all_keys = -1
w.send(compositor, 0, surface)
w.send(base, 2, xdg, surface)
w.send(xdg, 1, top)
w.send(top, 2, title.encode())
w.send(surface, 6)
w.send(seat, 0, pointer)
if "gestures" in wants:
    g = w.bind("zwp_pointer_gestures_v1", 3)
    swipe, pinch, rest = w.new(), w.new(), w.new()
    w.send(g, 0, swipe, pointer); w.send(g, 1, pinch, pointer); w.send(g, 3, rest, pointer)
if "tablet" in wants:
    m = w.bind("zwp_tablet_manager_v2")
    pens = w.new()
    w.send(m, 0, pens, seat)
if "text" in wants:
    m = w.bind("zwp_text_input_manager_v3")
    text = w.new()
    w.send(m, 1, text, seat)
if "keys" in wants or "text" in wants or "all" in wants:
    keyboard = w.new()
    w.send(seat, 1, keyboard)
if "all" in wants:
    m = w.bind("zwp_keyboard_shortcuts_inhibit_manager_v1")
    all_keys = w.new()
    w.send(m, 1, all_keys, surface, seat)
device = icon = source = -1
picture = None
if "drag" in wants or "drop" in wants or "pull" in wants:
    m = w.bind("wl_data_device_manager", 3)
    device = w.new()
    w.send(m, 1, device, seat)
has_touch, size, least, drawn, pen, pen_objects, writes = False, (900, 700), (0, 0), None, None, [], ""


def drag(serial):
    """Starts a drag with a green icon under the finger or the pointer."""
    global source, icon
    source = w.new()
    w.send(m, 0, source)
    w.send(source, 0, b"text/plain"); w.send(source, 2, 1)
    icon = w.new()
    w.send(compositor, 0, icon)
    w.send(device, 0, source, surface, icon, serial)
    fd = os.memfd_create("icon")
    os.write(fd, struct.pack("<I", 0xFF00FF00) * 1600)
    pool, buffer = w.new(), w.new()
    w.send(shm, 0, pool, 6400, fd=fd)
    w.send(pool, 0, buffer, 0, 40, 40, 160, 1)
    w.send(icon, 1, buffer, 0, 0)
    w.send(icon, 6)


def draw():
    global picture
    W, H = size
    fd = os.memfd_create("picture")
    os.write(fd, struct.pack("<I", 0xFF000000 | int(colour.lstrip("#"), 16)) * (W * H))
    old, pool, buffer = picture, w.new(), w.new()
    picture = buffer
    w.send(shm, 0, pool, W * H * 4, fd=fd)
    w.send(pool, 0, buffer, 0, W, H, W * 4, 1)
    w.send(pool, 1)
    os.close(fd)
    w.send(surface, 1, buffer, 0, 0)
    w.send(surface, 9, 0, 0, W, H)
    if old:
        w.send(old, 0)


def string(b):
    n = struct.unpack_from("<I", b)[0]
    return b[4 : 3 + n].decode() if n else None


for obj, op, b in w.events():
    n = struct.unpack(f"<{len(b) // 4}I", b[: len(b) // 4 * 4])
    i = struct.unpack(f"<{len(b) // 4}i", b[: len(b) // 4 * 4])
    if obj == base and op == 0:
        w.send(base, 3, n[0])
    elif obj == top and op == 0 and n[0] and n[1]:
        size = max(n[0], least[0]), max(n[1], least[1])
    elif obj == xdg:
        w.send(xdg, 4, n[0])
        if size != drawn:
            drawn = size
            draw()
        w.send(surface, 6)
    elif obj == seat and op == 0 and "touch" in wants:
        if n[0] & 4 and not has_touch:
            touch = w.new()
            w.send(seat, 2, touch)
            has_touch = True
        say("seat touch", bool(n[0] & 4))
    elif obj == swipe or obj == pinch or obj == rest:
        name = {swipe: "swipe", pinch: "pinch", rest: "rest"}[obj]
        if op == 0:
            say(name, "begins", n[3])
        elif op == 1 and obj != rest:
            say(name, F(i[1]), F(i[2]), *([i[3] / 256, F(i[4])] if obj == pinch else []))
        else:
            say(name, "ends", "cancelled" if n[2] else "well")
    elif obj == touch and has_touch:
        if op == 0:
            say("finger", i[3], "down", F(i[4]), F(i[5]))
            if "move" in wants:
                w.send(top, 5, seat, n[0])
            if "drag" in wants and source < 0:
                drag(n[0])
        elif op == 1:
            say("finger", i[2], "up")
        elif op == 2:
            say("finger", i[1], "at", F(i[2]), F(i[3]))
        elif op == 4:
            say("fingers cancelled")
    elif obj == device:
        if op == 1:
            say("drag enters", F(i[2]), F(i[3]))
            w.send(n[4], 0, n[0], b"text/plain"); w.send(n[4], 4, 1, 1)
        elif op == 2: say("drag leaves")
        elif op == 4: say("drag is dropped")
    elif obj == source:
        if op == 2: say("source cancelled")
        elif op == 3: say("source dropped")
    elif obj == pens:
        pen_objects.append(n[0])
        if op == 1:
            pen = n[0]
    elif obj == pen:
        if op == 6: say("pen near", n[1] in pen_objects)
        elif op == 7: say("pen away")
        elif op == 8: say("pen down")
        elif op == 9: say("pen up")
        elif op == 10: say("pen at", F(i[0]), F(i[1]))
        elif op == 11: say("pen pressure", round(n[0] / 65535, 2))
        elif op == 13: say("pen tilt", F(i[0]), F(i[1]))
        elif op == 17: say("pen button", hex(n[1]), n[2])
    elif obj == pointer:
        if op == 0: say("pointer enters", F(i[2]), F(i[3]))
        elif op == 1: say("pointer leaves")
        elif op == 3:
            say("button", hex(n[2]), n[3])
            if "pull" in wants and n[3]:
                drag(n[0])
            if "grow" in wants and n[3]:
                least = 900, 700
                size = drawn = max(size[0], 900), max(size[1], 700)
                w.send(top, 8, *least)
                draw()
                w.send(surface, 6)
        elif op == 4: say("scroll", n[1], F(i[2]))
        elif op == 7: say("scroll", n[1], "stops")
        elif op == 8: say("steps", n[0], i[1])
    elif obj == keyboard:
        if op == 0: say("keymap")
        elif op == 1: say("keys enter", *n[3:])
        elif op == 2: say("keys leave")
        elif op == 3: say("key", n[2], n[3])
        elif op == 4: say("modifiers", n[1], n[3], n[4])
        elif op == 5: say("repeat", *i)
    elif obj == all_keys and "all" in wants:
        say("all keys" if op == 0 else "not all keys")
    elif obj == text and "text" in wants:
        if op == 0:
            say("text enters")
            w.send(text, 1); w.send(text, 5, 0, 0); w.send(text, 6, 40, 50, 2, 20); w.send(text, 7)
            # values that do not exist, which Minato must survive
            w.send(text, 4, 77); w.send(text, 5, 0xFFFFFFFF, 99); w.send(text, 7)
        elif op == 1: say("text leaves")
        elif op == 2: say("text may be", string(b))
        elif op == 3: writes += string(b) or ""; say("text is", writes)
    elif obj == 1 and op == 0:
        sys.exit(f"error {b!r}")
