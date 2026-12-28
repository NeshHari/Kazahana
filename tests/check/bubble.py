"""Measures the released bubble and makes contact sheets, from the pictures of tests/check/bubble and w-bubble.

    bubble.py measure FOLDER NAME...     one line of numbers for each release; the full data goes to NAME.json
    bubble.py check FOLDER NAME...       checks those numbers against the limits; exits 1 if one is over
    bubble.py wobble FOLDER NAME...      checks how the carried ball stretches and swings; exits 1 if it is wrong
    bubble.py calm FOLDER NAME...        the same under Less motion, where it must not stretch at all
    bubble.py carried FOLDER FILE NAME...  a sheet of the carried ball, at even intervals
    bubble.py frames FOLDER              how evenly the island drew, from FOLDER/frames.clock
    bubble.py sheet FOLDER FILE NAME...  a sheet with one row for each release, all at the same moments

Ripples are counted along lines from the point of contact to the edges: the
brightness minus that of the same tile at rest, and how often it changes direction
by more than STEP. A thin ring makes two turns, and rings come in groups. A thick
front is a single hill, so it makes few turns however large it is."""
import json, subprocess, sys
from pathlib import Path

STEP = 2.5    # of 255: anything less is grain, invisible to the eye
FONT = str(next((Path(__file__).resolve().parent / ".tools/share/fonts").rglob("Inter*.ttc"), "DejaVu-Sans"))
SHOWN = [0, 60, 120, 180, 240, 320, 400, 500, 620, 800]    # milliseconds after the release

BUBBLE = 0.2  # share of the tile: a little more than the bubble itself covers

# Limits for a thick front. Thin rings are far above them.
MOST = dict(ripples=3, again=2, back=0.03)


class Picture:
    def __init__(self, path):
        kind, size, most, self.dots = path.read_bytes().split(b"\n", 3)
        assert kind == b"P6" and most == b"255", path
        self.wide, self.high = map(int, size.split())

    def at(self, x, y):
        i = 3 * (int(y) * self.wide + int(x))
        return self.dots[i:i + 3]

    def light(self, x, y):
        """The brightness there, averaged over a small square to ignore grain."""
        total = 0
        for dy in (-2, 0, 2):
            for dx in (-2, 0, 2):
                r, g, b = self.at(x + dx, y + dy)
                total += 0.2126 * r + 0.7152 * g + 0.0722 * b
        return total / 9


def turns(values, step=STEP):
    """How often a series changes direction by more than a step."""
    n, way, low, high = 0, 0, values[0], values[0]
    for v in values:
        low, high = min(low, v), max(high, v)
        if way >= 0 and high - v > step:
            n, way, low, high = n + (way > 0), -1, v, v
        elif way <= 0 and v - low > step:
            n, way, low, high = n + (way < 0), 1, v, v
    return n


def middle(values):
    s = sorted(values)
    return s[len(s) // 2] if s else 0


class Release:
    def __init__(self, folder, name):
        self.name, self.folder = name, Path(folder)
        lines = [l.split() for l in (self.folder / f"{name}.txt").read_text().splitlines()]
        self.start = int(lines[0][1])
        self.place = tuple(map(int, lines[1][1:]))
        clock = [(int(a), float(b)) for a, b in (l.split() for l in (self.folder / f"{name}.clock").read_text().splitlines())]
        self.steps = [s for s in clock if s[0] >= self.start]
        # Timed by the animation clock, not the wall clock: a busy machine drops frames.
        self.shots = [(self.folder / n, 1000 * sum(d for t, d in self.steps if t <= (int(a) + int(b)) / 2)) for n, a, b in lines[2:]]
        self.rest = Picture(self.folder / f"{name}-rest.ppm")

    def measure(self):
        x, y, w, h = self.place
        cx, cy, edge = x + w / 2, y + h / 2, 16
        # Eight lines from the middle to the edges and corners.
        lines = []
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)):
            ex, ey = dx * (w / 2 - edge), dy * (h / 2 - edge)
            n = int(max(abs(ex), abs(ey)) / 3)
            lines.append([(cx + ex * i / n, cy + ey * i / n) for i in range(n + 1)])
        still = [[self.rest.light(*p) for p in line] for line in lines]
        grid = [(x + edge + (w - 2 * edge) * i / 39, y + edge + (h - 2 * edge) * j / 29) for i in range(40) for j in range(30)]
        home = [self.rest.at(*p) for p in grid]
        rows, points = [], [[] for _ in range(6 * len(lines))]
        for path, ms in self.shots:
            p = Picture(path)
            off = [[p.light(*q) - s for q, s in zip(line, base)] for line, base in zip(lines, still)]
            there = sum(max(abs(a - b) for a, b in zip(p.at(*q), c)) <= 24 for q, c in zip(grid, home)) / len(grid)
            rows.append(dict(ms=round(ms), turns=[turns(o) for o in off], there=round(there, 3), most=round(max(abs(v) for o in off for v in o), 1)))
            for i, o in enumerate(off):
                for j in range(6):
                    points[i * 6 + j].append(o[len(o) * (j + 1) // 8])
        # A flash: the window is visible before the bubble has come down, and then disappears.
        hidden = next((i for i, r in enumerate(rows) if r["there"] < BUBBLE), 0)
        # The bubble has the colour of its window, so only what exceeds its own size counts as spread.
        touch = next((i for i, r in enumerate(rows) if i >= hidden and r["there"] > BUBBLE), len(rows) - 1)
        # At rest from the last picture that still shows a difference.
        still_at = next((i for i in range(len(rows), 0, -1) if rows[i - 1]["most"] > 1), 0)
        after = rows[touch:max(touch + 1, still_at)]
        # How far the window draws back after it has appeared: it should not.
        best = back = 0
        for r in after:
            best = max(best, r["there"])
            back = max(back, best - r["there"])
        return dict(name=self.name, pictures=len(after), flash=hidden, touch=rows[touch]["ms"], whole=next((r["ms"] for r in rows if r["there"] >= 0.99), None),
                    end=rows[min(still_at, len(rows) - 1)]["ms"], ripples=max(middle(r["turns"]) for r in after), worst=max(max(r["turns"]) for r in after),
                    mean=round(sum(sum(r["turns"]) / 8 for r in after) / len(after), 2),
                    again=middle([turns(p[touch:]) for p in points]), back=round(back, 3), last=rows[-1]["there"], rows=rows)

    def row(self, wide=400):
        """The pictures nearest to the moments in SHOWN, as arguments for magick."""
        x, y, w, h = self.place
        left, top = max(0, x - 60), max(0, y - 40)
        across, down = min(self.rest.wide - left, w + 100), min(self.rest.high - top, h + 80)
        out = []
        for ms in SHOWN:
            path, at = min(self.shots, key=lambda s: abs(s[1] - ms))
            out += ["(", str(path), "-crop", f"{across}x{down}+{left}+{top}", "+repage", "-resize", f"{wide}x300", "-background", "#808080", "-gravity", "center", "-extent", f"{wide}x300",
                    "-gravity", "northwest", "-fill", "white", "-undercolor", "#000000a0", "-font", FONT, "-pointsize", "15", "-annotate", "+4+4", f" {self.name} {at:.0f} ms ", ")"]
        return out


class Carried:
    """A ball carried over its own darkened tile: its bounding box in each picture, against the pointer."""
    def __init__(self, folder, name):
        self.name, self.folder = name, Path(folder)
        lines = [l.split() for l in (self.folder / f"{name}.txt").read_text().splitlines()]
        self.place = tuple(map(int, lines[0][1:]))
        clock = [l.split() for l in (self.folder / f"{name}.clock").read_text().splitlines()]
        clock = [(int(a), 1000 * float(b)) for a, b in clock if int(a) >= int(lines[1][5])]
        self.shots = [(self.folder / l[0], *map(int, l[1:5]), sum(d for at, d in clock if at <= int(l[5]))) for l in lines[1:]]

    def box(self, path):
        x, y, w, h = self.place
        p, wide, tall = Picture(path), {}, {}
        for j in range(y + 12, y + h - 12, 3):
            for i in range(x + 12, x + w - 12, 3):
                r, g, b = p.at(i, j)
                if r > 130 and g > 120:    # the window's yellow, gloss included; the background and frame are darker
                    wide[i] = wide.get(i, 0) + 1; tall[j] = tall.get(j, 0) + 1
        # Rows and columns with only a few pixels belong to the small arrow beside it.
        a, b = [i for i, n in wide.items() if n > 8], [j for j, n in tall.items() if n > 8]
        x, y = (min(a) + max(a)) / 2, (min(b) + max(b)) / 2
        return x, y, max(a) - min(a), max(b) - min(b)

    def measure(self):
        cx, cy, wide, tall = self.box(self.folder / f"{self.name}-rest.ppm")
        size, px, py = (wide + tall) / 2, *self.shots[-1][3:5]
        rest = max(abs(cx - px), abs(cy - py))
        off = long = after = 0
        stood = next((t for _, ax, ay, bx, by, t in self.shots if (ax, ay) == (bx, by) == (px, py) and t > 100), 0); small, large = 1, 1
        for path, ax, ay, bx, by, t in self.shots:
            x, y, w, h = self.box(path)
            # The distance to the nearest place the pointer had while the picture was taken.
            dx, dy = max(min(ax, bx) - x, x - max(ax, bx), 0), max(min(ay, by) - y, y - max(ay, by), 0)
            off = max(off, (dx * dx + dy * dy) ** 0.5 / size)
            # How long it goes on swinging after the pointer stops, by the animation clock.
            if t > stood and max(abs(w - size), abs(h - size), abs(x - cx), abs(y - cy)) > 0.01 * size: after = t - stood
            long = max(long, w / h, h / w)
            small, large = min(small, w / size, h / size), max(large, w / size, h / size)
        return dict(pictures=len(self.shots), size=round(size), round=round(max(wide, tall) / min(wide, tall), 3), rest=round(rest, 1), off=round(off, 3), after=round(after), long=round(long, 3), least=round(small, 3), most=round(large, 3))

    def row(self, wide=400):
        x, y, w, h = self.place
        out = []
        for i in range(10):
            path = self.shots[i * (len(self.shots) - 1) // 9][0]
            out += ["(", str(path), "-crop", f"{w}x{h}+{x}+{y}", "+repage", "-resize", f"{wide}x", "-font", FONT, "-fill", "white", "-undercolor", "#000000a0", "-pointsize", "15", "-gravity", "northwest", "-annotate", "+4+4", f" {self.name} {path.stem[-4:]} ", ")"]
        return out


if __name__ == "__main__":
    what, folder, *rest = sys.argv[1:]
    if what == "measure":
        for name in rest:
            m = Release(folder, name).measure()
            (Path(folder) / f"{name}.json").write_text(json.dumps(m))
            print(" ".join(f"{k}={v}" for k, v in m.items() if k != "rows"))
    elif what in ("wobble", "calm"):
        bad = 0
        for name in rest:
            m, why = Carried(folder, name).measure(), []
            if m["round"] > 1.06: why.append("held still, it is not round")
            if m["rest"] > 6: why.append("held still, its middle is not under the pointer")
            if what == "calm" and m["long"] > 1.06: why.append("it stretches under Less motion")
            if what == "wobble":
                if m["long"] < 1.08: why.append("it does not stretch")
                if m["least"] < 0.7 or m["most"] > 1.35: why.append("it stretches or shrinks too much")
                if not 250 < m["after"] < 2000: why.append("it does not swing on after the pointer stops, or swings too long")
                # Even without a wobble the same shake gives 0.31, because taking a picture takes time.
                if m["off"] > 0.38: why.append("it is not under the pointer")
            print(f"{'FAILED' if why else 'ok'}: {name}: {'; '.join(why) + ': ' if why else ''}{' '.join(f'{k}={v}' for k, v in m.items())}")
            bad += bool(why)
        sys.exit(bad > 0)
    elif what == "carried":
        file, *names = rest
        words = [w for n in names for w in ["(", *Carried(folder, n).row(), "+append", ")"]]
        subprocess.run(["magick", *words, "-append", "-quality", "88", file], check=True)
    elif what == "frames":
        # The word "start" begins each release; a gap is the time between two steps.
        gaps, steps = [], []
        for part in (Path(folder) / "frames.clock").read_text().split("start\n")[1:]:
            at = [int(l.split()[0]) for l in part.splitlines()]
            gaps += [b - a for a, b in zip(at, at[1:]) if b - a < 200]
            steps.append(len(at))
        gaps.sort()
        print(f"{len(steps)} releases, {sum(steps)} steps: middle {gaps[len(gaps) // 2]} ms, slowest twentieth {gaps[len(gaps) * 19 // 20]} ms, "
              f"worst {gaps[-1]} ms, over 20 ms {sum(g > 20 for g in gaps)}, on average {len(gaps) * 1000 / sum(gaps):.1f} a second")
    elif what == "check":
        bad = 0
        for name in rest:
            m = json.loads((Path(folder) / f"{name}.json").read_text())
            why = [f"{k} is {m[k]}, more than {most}" for k, most in MOST.items() if m[k] > most]
            if m["pictures"] < 8: why.append(f"only {m['pictures']} pictures: too few to tell")
            if m["last"] < 1: why.append(f"at the end only {m['last']} of the window is right")
            if m["flash"]: why.append(f"the window was visible before its cover, in {m['flash']} pictures: xmonad did not wait for the island")
            print(f"FAILED: {name}: {'; '.join(why)}" if why else f"ok: {name}: one front, which only spreads")
            bad += bool(why)
        sys.exit(bad > 0)
    else:
        file, *names = rest
        words = [w for n in names for w in ["(", *Release(folder, n).row(), "+append", ")"]]
        subprocess.run(["magick", *words, "-append", "-quality", "88", file], check=True)
