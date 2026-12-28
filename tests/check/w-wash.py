#!/usr/bin/env python3
"""Films a change of the theme for w-wash, and says what is seen in it.

  film FOLDER SECONDS [LINES]    pictures as fast as Minato gives them, from a press on; LINES go to vinput. For each
                                 one line: its number, the ms since the press, a name for what is on it
  flows FOLDER                   whether the picture never stands still from its first change to its last
  lies FOLDER X Y X2 Y2          whether that part is done as soon as the ring has gone over it
  plain FOLDER X Y X2 Y2         whether nothing is drawn there that is neither of the old picture nor of the new
  same FILE FILE X Y X2 Y2       whether that part of two pictures (ppm) is the same
"""
import hashlib, os, sys, time
do, folder, *rest = sys.argv[1:]

def shot(n):
    path = f"{folder}/{n:03}.ppm"
    with open(os.environ["XDG_RUNTIME_DIR"] + "/minato", "w") as to: to.write(f"shot {path} {os.environ.get('SCREEN', '')}".strip() + "\n")
    end = time.time() + 5
    while time.time() < end:
        try:
            d = open(path, "rb").read()
            w, h = map(int, d.split(None, 3)[1:3])
            if len(d) >= w * h * 3 + 15: return time.time(), d
        except (OSError, ValueError, IndexError): pass
        time.sleep(0.001)
    sys.exit(f"no picture {n}")

def film(long, press=""):
    os.makedirs(folder, exist_ok=True)
    shot(0); began = time.time()
    if press:
        with open(os.path.dirname(os.environ["XDG_RUNTIME_DIR"]) + "/kin", "w") as to: to.write(press.replace("\\n", "\n") + "\n")
    n = 1
    while time.time() - began < float(long):
        at, d = shot(n)
        print(n, round((at - began) * 1000), hashlib.md5(d).hexdigest()[:8], flush=True); n += 1

def frames(): return [(int(n), int(t), name) for n, t, name in (l.split() for l in open(folder + ".txt"))]
def part(path, box, step=2):
    """Every second dot of a part of a picture, as one row of numbers."""
    d = open(path, "rb").read(); w, h = map(int, d.split(None, 3)[1:3]); d = d[-w * h * 3:]; x, y, x2, y2 = map(int, box)
    rows = [d[(r * w + x) * 3:(r * w + x2) * 3] for r in range(y, y2, step)]
    return b"".join(bytes(v for i in range(0, len(row), 3 * step) for v in row[i:i + 3]) for row in rows)
def alike(a, b, near=10): return sum(abs(x - y) <= near for x, y in zip(a, b)) / len(a)

def flows():
    f = frames(); changes = [t for (_, t, a), (_, _, b) in zip(f[1:], f) if a != b]
    if len(changes) < 8: return print(f"   only {len(changes)} pictures of the change") or False
    long, at = max((b - a, a) for a, b in zip(changes, changes[1:]))
    print(f"   {os.path.basename(folder)}: {changes[0]} to {changes[-1]} ms, {len(changes)} pictures, still for {long} ms at the most, from {at}")
    # Drawn in software one frame takes 40 ms and more, and the change itself holds the island for some.
    return long < 400

def lies(*box):
    f = frames(); last = part(f"{folder}/{f[-1][0]:03}.ppm", box); passed = done = None
    for n, t, _ in f:
        share = alike(part(f"{folder}/{n:03}.ppm", box), last)
        if share > 0.9 and passed is None: passed = t
        if share < 0.9995: done = None
        elif done is None: done = t
    print(f"   {os.path.basename(folder)}: behind the ring at {passed} ms, as it stays at {done} ms")
    return passed is not None and done is not None and done - passed < 200

def plain(*box):
    f = frames(); a, b = (part(f"{folder}/{n:03}.ppm", box) for n in (f[0][0], f[-1][0])); worst = (0, 0)
    for n, _, _ in f:
        p = part(f"{folder}/{n:03}.ppm", box)
        worst = max(worst, (sum(not min(x, y) - 12 <= v <= max(x, y) + 12 for v, x, y in zip(p, a, b)) / len(p), n))
    # The card itself may lie a part of a dot elsewhere for a moment; a drop covers all of it.
    print(f"   at most {worst[0]:.1%} of it is of neither, in picture {worst[1]}"); return worst[0] < 0.25

def same(other, *box): return alike(part(folder, box), part(other, box)) > 0.999

sys.exit(0 if {"film": film, "flows": flows, "lies": lies, "plain": plain, "same": same}[do](*rest) in (None, True) else 1)
