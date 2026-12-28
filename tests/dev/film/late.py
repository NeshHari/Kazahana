"""Whether every picture came when a 60 Hz screen would have wanted it: late.py LOG

reel writes when each picture was there. While something moves they are one sixtieth apart. A gap of two to
five of them is a late frame: the machine was too busy, so film again with a larger SLOW. A longer one is rest.
"""
import sys
rows = [l.split() for l in open(sys.argv[1]).read().splitlines()[1:]]
gaps = [int(r[2]) for r in rows[1:]]
start = int(rows[0][1])
late = [(int(r[1]) - start) / 60 for r, g in zip(rows[1:], gaps) if 2 <= g <= 5]
double = sum(g == 0 for g in gaps)
where = f" at {', '.join(f'{t:.2f}' for t in late[:12])}{' …' if len(late) > 12 else ''} s" if late else ""
print(f"{len(rows)} pictures, {len(late)} late{where}, {double} twice in a sixtieth")
