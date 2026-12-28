#!/usr/bin/env python3
"""How long each of the four scenes is on the wall, in whichever theme, by night and by day: walls.py PLAY, out of the play's lines "wall NAME night|day".
play.py says the same out of what really was on the wall. The first second belongs to the title and counts for none."""
import os, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import plays

def table(spans, whole):
    names = ["nagisa", "garyu", "yoake", "susuki"]; got = {(n, t): 0.0 for n in names for t in ("night", "day")}
    for name, time, long in spans:
        if (name, time) in got: got[name, time] += long
    say = [f"{'':8}{'night':>7}{'day':>7}{'both':>7}   seconds of {whole:.1f}"]
    say += [f"{n:8}{got[n, 'night']:7.1f}{got[n, 'day']:7.1f}{got[n, 'night'] + got[n, 'day']:7.1f}" for n in names]
    say += [f"{'all':8}{sum(got[n, 'night'] for n in names):7.1f}{sum(got[n, 'day'] for n in names):7.1f}"]
    return "\n".join(say)

def planned(text):
    events = plays.read(text); end = next(t for t, what, _, _ in events if what == "end"); walls = [(t, *rest.split()[:2]) for t, what, rest, _ in events if what == "wall"]
    return [(n, d, (walls[i + 1][0] if i + 1 < len(walls) else end) - t) for i, (t, n, d) in enumerate(walls)], end

if __name__ == "__main__": print(table(*planned(plays.halves(sys.argv[1])[1])))
