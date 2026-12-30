# whole-card.py card|panel FILM: judges the film of a crossing whose windows come late (w-whole-card). FILM-bare.ppm is
# the old desktop before the card hung there. The card is where the still picture differs from it. Once the picture has
# opened, and before the windows are back, nothing of it may be left.
import glob, re, sys

def read(path):
    b = open(path, "rb").read()
    w, h = map(int, b.split(b"\n", 2)[1].split())
    return w, h, b[len(b) - w * h * 3:]

def dot(p, x, y):
    at = (y * p[0] + x) * 3
    return p[2][at:at + 3]

def far(a, b, by=40): return max(abs(p - q) for p, q in zip(a, b)) > by

way, film = sys.argv[1:]
files = [(int(m[1]), int(m[2]), f) for f in sorted(glob.glob(film + "/*.ppm")) if (m := re.search(r"(\d+)-(\d+)\.ppm$", f))]
old = [f for _, d, f in files if d == 0]
new = [(ms, f) for ms, d, f in files if d == max(d for _, d, _ in files)]
bare, still = read(film + "-bare.ppm"), read(old[-1])
W, H, _ = still
spots = [(x, y) for y in range(56, H, 3) for x in range(0, W, 3)]
card = [s for s in spots if far(dot(still, *s), dot(bare, *s))]
print(f"   the {way} covers {100 * len(card) / len(spots):.1f} % of the screen below the bar")
if len(card) < 300: print("FAILED: the still picture has no card on it"); sys.exit(1)
# What differs in the card as it stands there: where it is like the still picture, and unlike the bare desktop.
left = lambda p, all: sum(not far(dot(p, *s), dot(still, *s), 12) for s in all) / max(1, len(all))
# Before the window around it has its size, a desktop draws a smaller picture or two.
seen = [(ms, p) for ms, f in new if (p := read(f))[:2] == (W, H)]
began = next((i for i, (_, p) in enumerate(seen) if left(p, card) > 0.97), None)
if began is None: print("FAILED: the new desktop never showed the still picture"); sys.exit(1)
gone = next((i for i in range(began, len(seen)) if left(seen[i][1], card) < 0.9), len(seen) - 1)
start = seen[gone][0]
# The ring has gone over it, and the windows are not back. Only pictures that differ are kept, so the one before counts.
after = [(ms - start, p) for ms, p in seen[gone:] if ms - start < 2300]
calm = [a for a in after if a[0] <= 1300][-1:] + [a for a in after if a[0] > 1300]
worst = max(left(p, card) for _, p in calm)
print(f"   once it has opened {100 * worst:.0f} % of the {way} are left, in {len(calm)} pictures")
wrong = []
if worst > 0.25: wrong.append(f"{100 * worst:.0f} % of the {way} still lie on the windows' pictures")
if way == "card":
    # The windows are there as they were, and between them nothing of the next card is seen.
    whole = min(sum(not far(dot(p, *s), dot(bare, *s)) for s in card) / len(card) for _, p in calm)
    print(f"   {100 * whole:.0f} % of what was under it are seen")
    if whole < 0.9: wrong.append(f"only {100 * whole:.0f} % of what was under the card are seen")
    light = max(sum(min(dot(p, *s)) > 170 and far(dot(p, *s), dot(bare, *s)) for s in card) for _, p in calm)
    if light > 2: wrong.append(f"something is written between the windows, {light} dots")
for w in wrong: print("FAILED:", w)
sys.exit(1 if wrong else 0)
