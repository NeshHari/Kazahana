"""Reads the output of `magick PICTURE -crop WIDTHx1+0+Y txt:-` for several pictures: each a line of
pixels through a green translucent window on a white wallpaper. From the right there must be the
wallpaper, the border, and then green at once. White there is a window without its content."""
import re, sys

rows, row = [], []
for line in sys.stdin:
    m = re.match(r"(\d+),0: \S+\s+#(\w\w)(\w\w)(\w\w)", line)
    if m:
        if m[1] == "0": rows.append([])
        rows[-1].append(tuple(int(v, 16) for v in m.groups()[1:]))
bad = 0
for row in rows:
    white = [min(p) > 215 for p in reversed(row)]
    border = next((n for n in range(len(row)) if not white[n]), 0)
    inside = [n for n in range(border, len(row)) if n > border + 1 and row[-1 - n][1] > row[-1 - n][2] + 25]
    bad += sum(white[border : inside[0] if inside else None]) > 3
print(f"{len(rows)} pictures, {bad or 'none'} with a stripe")
