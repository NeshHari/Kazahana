"""For tests/check/w-calm: calm.py FOLDER MOMENT calm|springs SECONDS NAME

Judges the pictures of one movement, MILLISECONDS.ppm, which was triggered at MOMENT. Each window has one
colour with a fine grid over it. That sets it apart from the wallpaper, whose blur changes and does not count.
Under Less motion every picture has to show each window as the first picture does or as the last. Anything else
is a window in motion: in another place, of another size, or half faded (its grid is faint)."""
import glob, sys
folder, moment, how, seconds, name = sys.argv[1], int(sys.argv[2]), sys.argv[3], float(sys.argv[4]), sys.argv[5]
PANES = [(0x3a, 0x5a, 0x8a), (0x8a, 0x3a, 0x5a), (0x3a, 0x8a, 0x5a)]

def read(path):
    b = open(path, "rb").read(); w, h = map(int, b.split(b"\n", 2)[1].split()); d = b[len(b) - w * h * 3:]
    return [tuple(d[i:i + 3]) for y in range(0, h, 5) for i in range(y * w * 3, (y + 1) * w * 3 - 2, 9)]
def pane(p): return next((n for n, c in enumerate(PANES) if max(abs(a - b) for a, b in zip(p, c)) <= 6), -1)

files = sorted(glob.glob(folder + "/*.ppm"))
pics = [(int(f.rsplit("/", 1)[1][:-4]) - moment, read(f)) for f in files]
first, last = ([pane(p) for p in pics[n][1]] for n in (0, -1))
where = [i for i, (a, b) in enumerate(zip(first, last)) if a != b]
if len(where) < len(first) / 50: print(f"FAILED: {name}: nothing changed"); sys.exit(1)

# The grid lines of a window that comes or goes where nothing else takes its place.
def lines(kinds, other, pic):
    at = [i for i in range(1, len(kinds) - 1) if kinds[i] < 0 and kinds[i - 1] == kinds[i + 1] >= 0 and other[i - 1] < 0 and other[i + 1] < 0
          and sum(pic[i]) > sum(pic[i - 1]) + 60]
    return at if len(at) > 50 else []
grid = lines(first, last, pics[0][1]) + lines(last, first, pics[-1][1])
def strong(p): return sum(sum(p[i]) - (sum(p[i - 1]) + sum(p[i + 1])) / 2 for i in grid) / len(grid) if grid else 0
ends = sorted((strong(pics[0][1]), strong(pics[-1][1])))

# For each window: where the first and the last picture disagree about its colour.
own = [(n, w) for n, w in ((n, [i for i in where if n in (first[i], last[i])]) for n in range(len(PANES))) if len(w) > 50]
def like(k, other, n, w): return sum((k[i] == n) == (other[i] == n) for i in w) / len(w) > 0.97
# A window can vanish a picture or so before the others take its place. Every window is then in a right
# place, so these pictures are counted separately (mixed). Three are allowed, or as many as fit into 45 ms: a
# fast machine takes 100 pictures a second.
half, mixed, there = [], [], None
for ms, p in pics:
    k = [pane(q) for q in p]
    old, new = ([like(k, other, *w) for w in own] for other in (first, last))
    faint = grid and ends[0] + 0.1 * (ends[1] - ends[0]) < strong(p) < ends[1] - 0.1 * (ends[1] - ends[0])
    if all(new) and not faint: there = ms if there is None else there; continue
    there = None
    if faint or not all(a or b for a, b in zip(old, new)): half.append(ms)
    elif not all(old): mixed.append(ms)
said = f"{name}: {len(pics)} pictures, {len(half)} with a window halfway{f' ({half[0]} to {half[-1]} ms)' if half else ''}, {len(mixed)} with one there before the others, all there after {there} ms"
brief = len(mixed) <= 3 or mixed[-1] - mixed[0] <= 45
good = not half and brief and there is not None and there <= seconds * 1000 if how == "calm" else len(half) >= 3
print(("   " if good else "FAILED: ") + said + ("" if good else f", and that is not {how}"))
sys.exit(not good)
