"""Finds jumps in the island's trace: jolts.py SCENES LOG SPEED

On a spring the velocity changes little from one step to the next. So the next
position can be predicted from the last two, and the error is what the spring's
force adds in one step: little in slow motion. More than LIMIT is no spring."""
import json, re, sys
scenes = [(n, int(t)) for n, t in (l.split() for l in open(sys.argv[1]))]
speed = float(sys.argv[3])
LIMIT = {"seenOne": 0.2, "seenTwo": 0.2, "seenPick": 0.2, "dropSeen": 0.2, "veil": 0.03, "blank": 9}
steps = []
for line in open(sys.argv[2]):
    m = re.search(r"trace (\d+) ([\d.]+) (\{.*\})", line)
    if m:
        v = json.loads(m[3])
        # The panel's right and bottom edges: at or below 1 it is off the screen (see hidden).
        v["panelR"], v["panelB"] = v["panelX"] + v["panelW"], v["panelY"] + v["panelH"]
        steps.append((int(m[1]), float(m[2]), v))
def hidden(k, v):
    # None: another panel is open, so the stream has no position.
    if v[k] is None: return True
    if k.startswith(("panel", "seen", "flow")): return v["panelB"] <= 1 or v["panelR"] <= 1
    if k.startswith("drop"): return v["dropH"] == 0
    return False
bad = 0
for i, (name, start) in enumerate(scenes):
    end = scenes[i + 1][1] if i + 1 < len(scenes) else 1 << 60
    part = [s for s in steps if start <= s[0] < end]
    # Before the scene everything rested where the last step left it. Only the bar
    # may jump, when it changes edges: it leaves one and eases in from the other.
    before = [s for s in steps if s[0] < start][-1:]
    if name in ("left", "top"): part = part[3:]
    elif before: part = [(start, 1, before[0][2]), (start, 1, before[0][2])] + part
    worst = {}
    # The speed is taken over at least as long a time as the step it predicts:
    # positions are whole pixels, so a much shorter time gives a wrong speed.
    for n, (tc, dc, c) in enumerate(part[2:], 2):
        b, first, span = part[n - 1][2], n - 1, 0
        while first > 0 and (span < dc or first == n - 1):
            span += part[first][1]; first -= 1
        a = part[first][2]
        for k in c:
            if any(hidden(k, s[2]) for s in part[first:n + 1]): continue
            off = abs(c[k] - b[k] - (b[k] - a[k]) * (dc / span if span > 0 else 0))
            # In the first two steps there is no speed yet, only the spring's force, whose effect
            # grows with the square of the step: without this a missed frame would count as a jump.
            if n < 4: off /= max(1, dc / speed * 60) ** 2
            if off > worst.get(k, (0,))[0]: worst[k] = (off, tc - start, b[k], c[k])
    # In "hand" the pointer drags it, so it may jump.
    leaps = {k: w for k, w in worst.items() if w[0] > LIMIT.get(k, 6) and name != "hand"}
    calm = max(((w[0], k) for k, w in worst.items() if k not in LIMIT), default=(0, "-"))
    print(f"{'FAILED' if leaps else 'ok'}: {name}: {len(part)} steps, most off course {calm[0]:.2f} px ({calm[1]})")
    for k, (off, at, was, now) in sorted(leaps.items(), key=lambda x: -x[1][0]):
        print(f"    {k} leaps {was:g} -> {now:g} at {at * speed:.0f} ms of the movement")
    # At rest the panel must show its content.
    if name in ("open", "swap", "swapback", "swaplist") and part and max(max(s[2][k] for k in ("seenOne", "seenTwo", "seenPick")) for s in part[-len(part) // 2:]) < 0.98:
        print("    nothing is written on the panel"); bad += 1
    if any(s[2].get("blank") for s in part): print("    there is a moment with no widget in the middle"); bad += 1
    if name.startswith("part"):
        # An activity comes and goes: the time has to stay in the middle.
        middles = [s["pillX"] + s["pillW"] / 2 for tc, dt, s in part]
        if max(middles) - min(middles) > 1: print(f"    the clock leaves the middle: {min(middles):g} to {max(middles):g}"); bad += 1
    if len(part) < 10: print("    too few steps to tell"); bad += 1
    bad += len(leaps)
sys.exit(1 if bad else 0)
