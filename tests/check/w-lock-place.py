# Compares the pictures that "place" in w-lock takes: the island's first frame with the lock's last,
# and the desktop before the lock with the desktop after it.
import glob, os, sys
out, scale = sys.argv[1:3]
def read(f):
    b = open(f, "rb").read(); head = b.split(b"\n", 3); w, h = map(int, head[1].split()); return w, h, head[3]
def off(a, b):
    # How many pixels differ visibly (by more than 6 of 255), the largest difference, and the box around them.
    if a[:2] != b[:2]: return a[0] * a[1], 255, None
    if a[2] == b[2]: return 0, 0, None
    w = a[0]; n = worst = 0; box = [1e9, 1e9, -1, -1]
    for y in range(a[1]):
        p, q = a[2][y * w * 3:(y + 1) * w * 3], b[2][y * w * 3:(y + 1) * w * 3]
        if p == q: continue
        for x in range(w):
            i = x * 3
            if p[i:i + 3] == q[i:i + 3]: continue
            d = max(abs(p[i + k] - q[i + k]) for k in (0, 1, 2)); worst = max(worst, d)
            if d > 6: n += 1; box = [min(box[0], x), min(box[1], y), max(box[2], x), max(box[3], y)]
    return n, worst, box if n else None
films = sorted(glob.glob(f"{out}/place-[0-9]*.ppm")); state = [open(f[:-3] + "txt").read().split() for f in films]
last = max(i for i, s in enumerate(state) if s[1] == "locked")
stood = read(films[last]); total = stood[0] * stood[1]; seen = []
for f in films[last + 1:]:
    p = read(f)
    if not seen or p[2] != seen[-1][0][2]: seen.append((p, off(stood, p)))
for i, (p, (n, w, box)) in enumerate(seen[:5]): print(f"scale {scale}: the island's picture {i + 1} against the lock's last: {n} pixels differ, by {w} of 255 at most, in {box}")
# On a second screen no window covers the wallpaper, and a living one keeps moving: only the first screen counts here.
def first(p):
    w = int(os.environ.get("SIZE", "1600x1000").split("x")[0])
    return p if not os.environ.get("DESK_SECOND") else (w, p[1], b"".join(p[2][y * p[0] * 3:(y * p[0] + w) * 3] for y in range(p[1])))
end = off(first(read(f"{out}/place-before.ppm")), first(read(f"{out}/place-end.ppm")))
print(f"scale {scale}: the desktop before the lock and after it: {end[0]} pixels differ, in {end[2]}")
# The clock, a timer and a living wallpaper go on meanwhile, so 1% of that may differ.
# A window learns a scale like 1.5 only once it is on the screen, so its first frames there may be
# soft, and the first sharp one counts. By then the wings have begun to beat, however slowly.
whole = float(scale).is_integer() and not os.environ.get("DESK_SECOND")
# A picture without any difference may still be the lock's own, so the first one that differs is judged.
other = [s[1][0] for s in seen[:6] if s[1][1]]
tried = other[:1] if whole else other[:5]
if not tried: print(f"scale {scale}: no picture of the island was caught")
sys.exit(not tried or min(tried) > total * (0.0002 if whole else 0.001) or end[0] > total * 0.01)
