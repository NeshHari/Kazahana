# For tests/check/w-guests: reads its pictures, and works the guest's keyboard and pointer. X and Y are in hundredths of the screen.
#   sees PICTURE "X Y COLOUR"...    whether those points have that colour; else says what is there
#   same PICTURE PICTURE            whether they are the same below the island, where a clock runs
#   grab QMP PICTURE                a picture of what leaves the guest's graphics card
#   keys QMP NAME...                presses and releases them one after another; a+b holds a
#   go QMP X Y                      moves the pointer
#   click QMP X Y
import colorsys, json, socket, sys, time

def read(name):
    d = open(name, "rb").read(); f, at = [], 0
    while len(f) < 4:
        e = at
        while d[e:e + 1] not in (b" ", b"\n"): e += 1
        f.append(d[at:e]); at = e + 1
    return int(f[1]), int(f[2]), d[at:]

def colour(p, x, y):
    """The colour's name, by hue: the shine on a bubble and the veil over the desktop do not change that."""
    w, h, d = p; X, Y = int(x * w / 100), int(y * h / 100)
    some = [d[3 * (j * w + i):][:3] for i in range(X - 3, X + 4) for j in range(Y - 3, Y + 4)]
    r, g, b = (sum(c[i] for c in some) / len(some) / 255 for i in range(3)); hue, _, v = colorsys.rgb_to_hsv(r, g, b)
    return "grey" if max(r, g, b) - min(r, g, b) < .3 * v else ["red", "yellow", "green", "cyan", "blue", "magenta"][round(hue * 6) % 6]

def ask(door, *all):
    s = socket.socket(socket.AF_UNIX); s.connect(door); f = s.makefile("rw"); f.readline()
    for one in ({"execute": "qmp_capabilities"}, *all):
        if isinstance(one, float): time.sleep(one); continue
        f.write(json.dumps(one) + "\n"); f.flush()
        while "event" in (a := json.loads(f.readline())): pass
        if "error" in a: sys.exit(str(a["error"]))

def send(*events): return {"execute": "input-send-event", "arguments": {"events": [{"type": t, "data": d} for t, d in events]}}
def at(x, y): return send(*(("abs", {"axis": a, "value": int(v * 32767 / 100)}) for a, v in (("x", x), ("y", y))))

what, args = sys.argv[1], sys.argv[2:]
if what == "sees":
    p = read(args[0]); wrong = [f"{c} and not {k} at {x}, {y}" for x, y, k in map(str.split, args[1:]) if (c := colour(p, float(x), float(y))) != k]
    print(", ".join(wrong)); sys.exit(bool(wrong))
elif what == "same":
    a, b = map(read, args); sys.exit(a[2][3 * a[0] * (a[1] // 9):] != b[2][3 * b[0] * (b[1] // 9):])
elif what == "grab": ask(args[0], {"execute": "screendump", "arguments": {"filename": args[1]}})
elif what == "keys":
    ask(args[0], *(e for k in args[1:] for down in (True, False) for c in k.split("+")[::1 if down else -1]
        for e in (send(("key", {"down": down, "key": {"type": "qcode", "data": c}})), .06)))
elif what == "go": ask(args[0], at(*map(float, args[1:])))
elif what == "click":
    x, y = map(float, args[1:]); press = lambda down: send(("btn", {"down": down, "button": "left"}))
    ask(args[0], at(x - 1, y), .1, at(x, y), .3, press(True), .1, press(False), .1)
