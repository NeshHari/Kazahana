"""Judges the frames Minato drew in tests/check/w-windows and minato/checks/moves: windows.py FOLDER WIDTHxHEIGHT

Each line of the trace: fx REAL MOVEMENT NAME:x,y,width,height,opacity,shadow ... (times in us)."""
import json, os, re, sys
folder = sys.argv[1]
W, H = map(int, sys.argv[2].split("x"))
scenes = [(n, int(t)) for n, t in (l.split() for l in open(f"{folder}/scenes"))]
steps = []
for line in open(f"{folder}/trace.log", errors="replace"):
    m = re.match(r"fx (\d+) (\d+)(.*)", line)
    if m:
        w = {k: tuple(map(float, v.split(","))) for k, v in (x.rsplit(":", 1) for x in m[3].split())}
        steps.append((int(m[1]), int(m[2]), w))
play = {n: [s for s in steps if t <= s[0] < end] for (n, t), end in zip(scenes, [t for _, t in scenes[1:]] + [1 << 62])}
bad = []
def check(ok, what):
    print(("ok: " if ok else "FAILED: ") + what)
    if not ok: bad.append(what)
def edges(b): return (b[0], b[1], b[0] + b[2], b[1] + b[3])

# 1. No jumps. On a spring an edge keeps about the same speed; what the force adds in one step
# is at most the stiffness times the distance times the square of the step.
for name, part in play.items():
    if name in ("end", "hand"): continue
    if not part: check(False, f"{name}: nothing moved"); continue
    worst = (0, "")
    for a, b, c in zip(part, part[1:], part[2:]):
        dt1, dt2 = (b[1] - a[1]) / 1e6, (c[1] - b[1]) / 1e6
        for w in set(a[2]) & set(b[2]) & set(c[2]) - {"closed"}:
            if dt1 <= 0 or not dt2: continue
            for p, q, r in zip(edges(a[2][w]), edges(b[2][w]), edges(c[2][w])):
                off = abs(r - q - (q - p) * dt2 / dt1)
                # In "grip" the pointer moves it as well, two pixels at a time and several times a step.
                allowed = (8 if name == "grip" else 2) + 260 * max(W, H) * max(dt1, dt2) ** 2
                if off / allowed > worst[0]: worst = (off / allowed, f"{w} {p:g} {q:g} {r:g}")
    check(worst[0] <= 1 and len(part) > 10, f"{name}: {len(part)} steps, {(part[-1][1] - part[0][1]) / 1000:.0f} ms, no leap ({worst[0]:.2f} of what a spring may) {worst[1] if worst[0] > 1 else ''}")

# 2. Neighbours move as one body: the gap between them stays the same all the way.
def tiles(file):
    d = json.load(open(f"{folder}/{file}.json"))
    return {w["title"]: w for w in d["ws"][int(d["screens"][int(d["focus"])]["ws"])]["wins"] if w.get("w")}
for name in ("resize", "resizeback"):
    if name not in play: continue
    # The main window on the left, the others in a column on the right.
    off = []
    for _, _, w in play[name]:
        if len(w) < 3: continue
        left = min(w.values(), key=lambda b: b[0]); rest = [b for b in w.values() if b is not left]
        off.append({b[0] - left[0] - left[2] for b in rest})
    gaps = {g for o in off for g in o}
    check(gaps and max(gaps) - min(gaps) <= 1, f"{name}: the neighbours move as one body (gap {min(gaps, default=0):g} to {max(gaps, default=0):g} px)")

# 3. A minimised window shrinks into the middle of the strip, and comes back out of it.
if "minimise" in play:
    def far(part): return min((w for s in part for w in s[2].values()), key=lambda b: b[2])
    for name in ("minimise", "restore"):
        b = far(play[name]); x, y = b[0] + b[2] / 2, b[1] + b[3] / 2
        check(abs(x - W / 2) < 90 and 10 < y < 40 and b[2] < W / 6, f"{name}: {'into' if name == 'minimise' else 'out of'} the island (at its smallest {b[2]:g}x{b[3]:g} at {x:g},{y:g})")
    small = far(play["minimiseturn"])
    check(small[2] > W / 20, f"minimiseturn: it turns round on its way ({small[2]:g} wide at least)")

# 4. Switching tabs changes no sizes.
if "tab" in play:
    sizes = {w[:4] for s in play["tab"] for w in s[2].values()}
    check(len(sizes) == 1, f"tab: fades over, in its place ({len(sizes)} sizes)")

# 5. Focus: one window's shadow grows while the other's shrinks, over several steps.
if "focus" in play:
    seen = {}
    for s in play["focus"]:
        for n, w in s[2].items(): seen.setdefault(n, []).append(w[5])
    ups = [v for v in seen.values() if v[-1] > v[0]]; downs = [v for v in seen.values() if v[-1] < v[0]]
    check(len(ups) == 1 and len(downs) == 1 and len(set(ups[0])) > 4, "focus: one window rises and one sinks, bit by bit")

# 6. A closing window and those that take its place are one movement: they start together,
# and the closed one is gone before the others arrive.
if "close" in play:
    part = play["close"]
    ghost = [i for i, s in enumerate(part) if "closed" in s[2]]
    boxes = [{n: b[:4] for n, b in s[2].items() if n != "closed"} for s in part]
    moved = [i for i in range(1, len(part)) if any(boxes[i][n] != boxes[0].get(n) for n in boxes[i])]
    check(ghost and moved and abs(ghost[0] - moved[0]) <= 1, f"close: the others set out with it (it on step {ghost[:1]}, they on {moved[:1]})")
    check(ghost and moved and ghost[-1] <= moved[-1], f"close: it is gone (step {ghost[-1:]}) before they are there ({moved[-1:]})")
    check((part[-1][1] - part[0][1]) / 1000 < 700, "close: its place is filled in one movement")

# 7. The swipe changes the workspace, and stops at the first.
if os.path.exists(f"{folder}/swiped.json"):
    at = [json.load(open(f"{folder}/{f}.json")) for f in ("swiped", "swipedback")]
    at = [int(d["screens"][int(d["focus"])]["ws"]) for d in at]
    check(at == [1, 0], f"swipe: the next workspace, back, and no further than the first ({at})")

# 8. A dragged window ends exactly where the pointer took it, and nothing else moves.
if os.path.exists(f"{folder}/after-hand.json"):
    a, b = (tiles(f)["three"] for f in ("before-hand", "after-hand"))
    went = (b["x"] - a["x"], b["y"] - a["y"], b["w"] - a["w"], b["h"] - a["h"])
    check(went == (-200, 0, 0, 0) and not any(w[:4] != b2[:4] for s, t in zip(play["hand"], play["hand"][1:]) for w, b2 in zip(s[2].values(), t[2].values())), f"hand: moved by {went}, and nothing swings after it")
    early = [s for s in play["grip"] if "three" in s[2]]
    check(len({s[2]["three"][2:4] for s in early}) > 10, "grip: taken while it glides, it goes on gliding")

# 9. Full screen: the shadow fades out and in gradually.
if "full" in play:
    for name in ("full", "unfull"):
        dark = [s[2]["three"][5] for s in play[name] if "three" in s[2]]
        check(max((abs(a - b) for a, b in zip(dark, dark[1:])), default=99) < 6, f"{name}: the shadow does not blink")
sys.exit(1 if bad else 0)
