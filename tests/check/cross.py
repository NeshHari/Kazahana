# cross.py FILM: judges the film of a crossing between desktops (watari/examples/film.rs). The last picture of
# the old desktop is the "still picture". The new desktop may be empty at first; then it has to show the still
# picture, pixel for pixel, and change it gradually into its own, never through a flat colour. Prints what is
# wrong, and then exits with 1. Until the picture opens from the middle of the bar, nothing in it may move, and
# where it has opened the old bar is gone.
# cross.py theme FILM: the film of another theme chosen in the launcher: that stands still until the picture opens.
# cross.py pointer HERE AWAY AWAY X Y: judges three screenshots of one desktop. After the first the pointer was
# moved to the lower right corner. In the first it has to be at X, Y, each from 0 to 1 across the screen.
import glob, re, sys

def read(path):
    b = open(path, "rb").read()
    w, h = map(int, b.split(b"\n", 2)[1].split())
    return w, h, b[len(b) - w * h * 3:]

def apart(a, b, step=7, by=12):
    """How much of the screen differs by more than this, 0 to 1, sampled every few pixels."""
    a, b = a[2], b[2]
    if len(a) != len(b): return 1.0
    x, y = a[::step * 3 + 1], b[::step * 3 + 1]
    return sum(abs(p - q) > by for p, q in zip(x, y)) / len(x)

def flat(p, step=97):
    """One colour nearly everywhere: an empty desktop."""
    d = p[2]; seen = {}
    for i in range(0, len(d) - 3, 3 * step): c = tuple(v >> 4 for v in d[i:i + 3]); seen[c] = seen.get(c, 0) + 1
    return max(seen.values()) > 0.97 * sum(seen.values())

def part(p, x0, x1, y0, y1):
    w = p[0]
    return x1 - x0, y1 - y0, b"".join(p[2][(y * w + x0) * 3:(y * w + x1) * 3] for y in range(y0, y1))

def bar(p, y0=2, y1=44): return part(p, p[0] // 2 - 70, p[0] // 2 + 70, y0, y1)

def opens(pics, still):
    """Which picture is the first that has opened, in the middle of the bar."""
    return next((i for i, (_, p) in enumerate(pics) if apart(bar(p), bar(still), 1) > 0.03), len(pics))

def theme(film):
    pics = [(int(re.search(r"(\d+)-\d+\.ppm$", f)[1]), read(f)) for f in sorted(glob.glob(film + "/*.ppm"))]
    began, still = pics[0]
    first = next((i for i, (_, p) in enumerate(pics) if apart(p, still, 1) > 0.002), None)
    if first is None: print("FAILED: nothing changed"); sys.exit(1)
    print(f"   {len(pics)} pictures; it begins to change after {pics[first][0] - began} ms")
    # It opens in the bar first. Until it has, the launcher below may not have moved. By the picture after that
    # the opening itself may be there.
    rows = lambda p: part(p, p[0] // 2 - 200, p[0] // 2 + 200, 180, 300)
    begins = next((i for i, (_, p) in enumerate(pics) if apart(bar(p), bar(still), 1) > 0.6), None)
    if begins is None: print("FAILED: the picture never opens"); sys.exit(1)
    moved = [ms - began for ms, p in pics[:begins] if apart(rows(p), rows(still), 1) > 0.02]
    if moved: print(f"FAILED: the launcher moves before the picture opens, after {moved} ms"); sys.exit(1)

def judge(film):
    films = sorted(glob.glob(film + "/*.ppm"))
    at = [(int(m[1]), int(m[2])) for m in (re.search(r"(\d+)-(\d+)\.ppm$", f) for f in films)]
    old = [f for f, (_, d) in zip(films, at) if d == 0]
    new = [(ms, f) for f, (ms, d) in zip(films, at) if d == max(d for _, d in at)]
    still, begun, wrong = read(old[-1]), new[0][0], []
    pics = [(ms - begun, read(f)) for ms, f in new]
    # The panel it was chosen in was open all the while.
    # At a scale like 1.5 Watari's picture lies half a dot beside the desktop: fine lines differ a little by that.
    moved = sum(apart(read(f), read(old[0]), by=50) > 0.01 for f in old)
    if moved: wrong.append(f"the panel moves in {moved} pictures of the old desktop")
    before = [i for i, (_, p) in enumerate(pics) if apart(p, still) < 0.02]
    if not before: print("FAILED: the new desktop never showed the still picture"); sys.exit(1)
    held = before[0]
    bare = pics[held][0] if held else 0
    print(f"   the still picture after {held} other pictures, {bare} ms; it is {100 - 100 * apart(pics[held][1], still, 1):.2f} % the same")
    if apart(pics[held][1], still, 1) > 0.004: wrong.append("the still picture does not lie where the desktop was")
    # Before it the new desktop may be empty, but not show the picture in a wrong place or size.
    off = [ms for ms, p in pics[:held] if not flat(p)]
    if off: wrong.append(f"{len(off)} pictures at a wrong scale or place, after {off} ms")
    gaps = [ms for ms, p in pics[held:] if flat(p)]
    if gaps: wrong.append(f"the desktop is empty after {gaps} ms")
    first = held + opens(pics[held:], still)
    early = [ms for ms, p in pics[held:first] if apart(p, still, by=50) > 0.01]
    if early: wrong.append(f"something moves over the still picture before it opens, after {early} ms")
    stays = [ms for ms, p in pics[first:] if apart(bar(p), bar(still), 1) < 0.03 and apart(bar(p, 60, 100), bar(still, 60, 100), 1) > 0.2]
    if stays: wrong.append(f"the old bar is still there where the picture has opened, after {stays} ms")
    back = [ms for ms, p in pics[first:] if apart(p, still) < 0.01]
    if back: wrong.append(f"the still picture is there again after {back} ms")
    # An open panel darkens everything a little, and that goes with it: no leap. From the one to the other in a single step is.
    steps = [(apart(a[1], b[1], by=50), b[0]) for a, b in zip(pics[held:], pics[held + 1:])]
    last = pics[-1][1]
    leaps = [ms for part, ms in steps if part > 0.5]
    leaps += [b[0] for a, b in zip(pics[held:], pics[held + 1:]) if apart(a[1], still) < 0.01 and apart(b[1], last) < 0.03]
    if leaps: wrong.append(f"it leaps after {leaps} ms")
    move = [ms for ms, p in pics[held:] if apart(p, still) > 0.01]
    rest = next(ms for i, (ms, p) in enumerate(pics) if all(apart(q, last) < 0.01 for _, q in pics[i:]))
    print(f"   {len(pics) - held} pictures; it begins to change after {move[0] if move else 0} ms and is done after {rest} ms; most at once {100 * max(steps)[0]:.0f} % at {max(steps)[1]} ms, in the last step {100 * steps[-1][0]:.1f} %")
    for w in wrong: print("FAILED:", w)
    sys.exit(bool(wrong))

def pointer(here, away, still_away, x, y):
    (w, h, a), (_, _, b), (_, _, c) = read(here), read(away), read(still_away)
    # The clock may have changed or a fade may still be ending, so only strong differences count, and only
    # where the last two screenshots agree.
    far = lambda p, q, i: max(abs(p[i + k] - q[i + k]) for k in range(3))
    at = [i // 3 for i in range(0, len(a), 3) if a[i:i + 3] != b[i:i + 3] and far(a, b, i) > 40 and far(b, c, i) < 8]
    at = [(i % w, i // w) for i in at if i % w < .9 * w or i // w < .9 * h]
    if not at: print("FAILED: there is no pointer"); sys.exit(1)
    # The middle of the pointer. Its tip is at the upper left, so the middle may be some pixels away.
    left, top = (sorted(v)[len(at) // 2] for v in zip(*at)); off = max(abs(left - x * w), abs(top - y * h))
    print(f"   the pointer is where it was, its middle {off:.0f} pixels from that point" if off < 32 else f"FAILED: the pointer went to {left}, {top}")
    if off >= 32: sys.exit(1)

if __name__ == "__main__":
    if sys.argv[1] == "pointer": pointer(*sys.argv[2:5], *map(float, sys.argv[5:]))
    elif sys.argv[1] == "theme": theme(sys.argv[2])
    else: judge(sys.argv[1])
