#!/usr/bin/env python3
"""How even the last take was: Minato's own count of its frames, from mark to mark, out of what play.py wrote down. late.py PLAY.minato [all]
A wait of more than one and a half beats of the screen is a picture that somebody can miss."""
import re, sys
log = open(sys.argv[1], errors="replace").read(); log = log[log.rindex("film-begin"):]
frames = late = 0; longest = 0.0; stats = None
for line in log.splitlines():
    if line.startswith("stats"): stats = line
    mark = re.match(r"film-(\S+)", line)
    if not mark or not stats or mark[1] == "begin": continue
    n, wait, over = int(re.search(r"frames (\d+)", stats)[1]), float(re.search(r"longest ([\d.]+) ms, \d+ over", stats)[1]), int(re.search(r"(\d+) over 1.5", stats)[1])
    frames += n; late += over; longest = max(longest, wait)
    if over or "all" in sys.argv: print(f"until {mark[1]:12} {n:4} frames, {over} late, the longest wait {wait:.1f} ms")
print(f"{frames} frames, {late} late, the longest wait {longest:.1f} ms")
