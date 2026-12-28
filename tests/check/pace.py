#!/usr/bin/env python3
"""How quickly the island's stream answers fast input: pace.py [WAY ...]

Input comes by keys, wheel, touchpad, pointer and names (tests/dev/nix/vinput), in single
steps, in bursts, to and fro, reversed halfway, and with opening and closing in between.
For each it prints, in ms: the time from an input to the first frame that shows it (median and
worst), the longest wait between two frames, how many waits were late, how much main-thread
time a step took, and how many inputs were lost. It exits with 1 if an input was lost.

    KIN=FIFO  vinput's input         SAID=FILE  vinput's output
    SIZE=WxH  the screen             QS="qs -c island"
    LATE=25   longer waits are late  JSON=FILE  saves the numbers
    SHOW=50   prints the frames around a wait longer than that
    WORK=55   also exits with 1 if a step in a burst takes more main-thread time than that,
              or a single step more than three times that, each time out of three
"""
import json, os, signal, statistics as st, subprocess, sys, time
E = os.environ.get
KIN, SAID, W, H = E("KIN"), E("SAID"), *map(int, E("SIZE", "1600x1000").split("x"))
QS, LATE, WORK = E("QS", "qs -c island").split(), float(E("LATE", 25)), float(E("WORK") or 0)
kin = open(KIN, "w", buffering=1)
TAB, SHIFT, LEFT = 15, 42, 272

def ipc(*a):
    return subprocess.run([QS[0], "ipc", *QS[1:], "call", *a], capture_output=True, text=True, timeout=20).stdout.strip()
def send(*lines): kin.write("".join(l + "\n" for l in lines))
def pid():
    for p in os.listdir("/proc"):
        if not p.isdigit(): continue
        try:
            if "quickshell" in os.readlink(f"/proc/{p}/exe") and open(f"/proc/{p}/environ", "rb").read().find(("XDG_RUNTIME_DIR=" + E("XDG_RUNTIME_DIR", "") + "\0").encode()) >= 0 and b"island\0" in open(f"/proc/{p}/cmdline", "rb").read(): return p
        except OSError: pass
PID = pid()
# CPU time of the island's main thread so far. Other load on the machine makes the same work take up to twice as long.
def worked(): return int(open(f"/proc/{PID}/task/{PID}/schedstat").read().split()[0]) / 1e6
def memory(): return {k: int(v.split()[0]) // 1024 for k, v in (l.split(":", 1) for l in open(f"/proc/{PID}/smaps_rollup") if ":" in l and "kB" in l) if k in ("Rss", "Pss", "Private_Dirty")}
def held(ms, do=lambda: None):
    """Freezes the island for this long, as if it had too much to draw. It gets the input of that time afterwards."""
    os.kill(int(PID), signal.SIGSTOP)
    try: do(); time.sleep(ms / 1000)
    finally: os.kill(int(PID), signal.SIGCONT)
def rest():
    calm = 0
    for _ in range(200):
        calm = calm + 1 if ipc("island", "moving") == "0" else 0
        if calm > 2: return
        time.sleep(0.05)
    sys.exit("FAILED: it does not come to rest")
def state(): return json.loads(ipc("island", "stream") or "{}")

NAMES = subprocess.run([os.path.join(os.path.dirname(os.path.abspath(__file__)), "contracts"), "--names", "widgets"], capture_output=True, text=True).stdout.split() if not E("NAMES") else E("NAMES").split()
N = len(NAMES)
MID = (W // 2, 330)
number = 0
def do(way, by):
    """vinput's lines for one step, `by` 1 forward or -1 back, with a mark that records its time."""
    global number; number += 1
    t = [f"t i{number}"]
    if way == "keys": return t + ([f"d {TAB}", f"u {TAB}"] if by > 0 else [f"d {SHIFT}", f"d {TAB}", f"u {TAB}", f"u {SHIFT}"])
    if way == "wheel": return t + [f"w {by} 0"]
    if way == "swipe": return [f"f {by * 45} 0", "s 8", f"f {by * 60} 0", "s 8", f"f {by * 60} 0", "s 8"] + [f"f {by * 45} 0", "s 6"] + t + ["e"]
    if way == "drag":
        x, y = MID; out = [f"m {x} {y} {W} {H}", f"b {LEFT} 1", "s 6"]
        for i in range(1, 7): out += [f"m {x - by * i * 34} {y} {W} {H}", "s 7"]
        return out + t + [f"b {LEFT} 0"]
def hung(lines, ms, after=0):
    """Freezes the island for `ms` during this input, or starting `after` ms into it."""
    def go():
        if after: send(*lines); time.sleep(after / 1000); held(ms)
        else: held(ms, lambda: send(*lines))
        return []
    return go
def heard(name, lines):
    """Sends these lines and waits until the island has reached this widget."""
    def go():
        send(*lines)
        for _ in range(100):
            if ipc("island", "panel") == name: return []
            time.sleep(0.01)
        sys.exit(f"FAILED: a swipe does not go to {name}")
    return go
def click(i):
    global number; number += 1
    x, y = json.loads(ipc("pace", "places"))[i]
    return [f"m {round(x)} {round(y)} {W} {H}", f"t i{number}", f"b {LEFT} 1", "s 15", f"b {LEFT} 0"]

def to(name):
    """Opens a widget by name, or closes the island if the name is empty."""
    def go():
        global number; number += 1; send(f"t i{number}"); ipc("island", *(["open", name] if name else ["close"])); return []
    return go

results, lost_all, heavy, too_slow = {}, 0, [], []
def scene(name, steps, start="today", want=None, opened=True, answers=0, told_only=False):
    """steps: [(lines, or a function that returns them; the wait after them in ms)]."""
    how = (name, steps, start, want, opened, answers, told_only); ms, limit = once(*how)
    if WORK and ms > limit: too_slow.append((how, ms))
def scenes_again():
    """Other load only ever adds to the work. So what took too long is done twice more, after everything else
    and not in the same busy moment, and the least of the three counts."""
    left = too_slow
    for last in (False, True):
        now, left = left, []
        for how, least in now:
            name, opened = how[0], how[4]
            if not opened: ipc("island", "close"); rest(); time.sleep(2.5)
            ms, limit = once(*how); least = min(least, ms)
            if least > limit: left.append((how, least))
            if least > limit and last: heavy.append(f"{name}: {least} ms")
def once(name, steps, start, want, opened, answers, told_only):
    """Returns the work a step took, and how much it may take."""
    global lost_all
    # Opening what is already open would close it.
    if opened and ipc("island", "panel") != start: ipc("island", "open", start)
    rest(); time.sleep(0.3); before_said = len(open(SAID).read())
    before_ = state().get("times"); ipc("pace", "begin"); a = worked()
    for lines, wait in steps:
        send(*(lines() if callable(lines) else lines), f"s {wait}")
        if callable(lines): time.sleep(wait / 1000)
    send("t end");
    for _ in range(400):
        # this scene's own end: the one before it left one too
        if "end" in open(SAID).read()[before_said:]: break
        time.sleep(0.02)
    time.sleep(0.1); rest(); work = worked() - a
    d = json.loads(ipc("pace", "end")); sent = [float(l.split()[1]) for l in open(SAID).read()[before_said:].split("\n") if l.startswith("i") and l[1].isdigit()]
    fr = d["frames"]; seen = []
    # The first frame after an input that differs from the last frame before it.
    for t in sent:
        before = [f for f in fr if f[0] <= t]; still = before[-1][1:] if before else None
        # While something is already moving every frame differs, so this is simply the next frame.
        for f in fr:
            if f[0] > t and (still is None or f[1:] != still): seen.append(f[0] - t); break
    moved = [i for i in range(1, len(fr)) if fr[i][1:] != fr[i - 1][1:]]
    # Movements that have almost arrived may skip frames; those gaps do not count.
    pairs = [i for i in moved if i - 1 in moved and max(abs(x - y) for x, y in zip(fr[i][1:], fr[i - 1][1:])) > 0.005]; gaps = [fr[i][0] - fr[i - 1][0] for i in pairs]
    if E("SHOW") and gaps and max(gaps) > float(E("SHOW")):
        i = pairs[gaps.index(max(gaps))]; print("   inputs", [round(t - fr[0][0]) for t in sent], "frames", [[f[0] - fr[0][0], *f[1:]] for f in fr[max(0, i - 4):i + 3]])
    s = state(); made = AHEAD and s["times"] - before_
    if made: heavy.append(f"{name}: {made} widgets were created on demand")
    got = ipc("island", "panel"); lost = 0
    if want is not None and got != want:
        lost = min((NAMES.index(want) - NAMES.index(got)) % N, (NAMES.index(got) - NAMES.index(want)) % N) if got in NAMES and want in NAMES else 1
    # The marks move while they are being clicked, so here it is enough that each click got an answer.
    if answers: lost = max(0, answers - len(d["asked"]))
    if not told_only: lost_all += lost
    n = max(1, len(sent))
    r = dict(inputs=len(sent), first=round(st.median(seen)) if seen else None, worst_first=round(max(seen)) if seen else None, gap=max(gaps, default=0),
             late=sum(g > LATE for g in gaps), frames=len(gaps), work=round(work / n, 1), lost=lost)
    steps_of(name, d)
    results.setdefault(name, []).append(r)
    print(f"{name:22} first frame {str(r['first']):>4} worst {str(r['worst_first']):>4}   longest wait {r['gap']:>4}   late {r['late']:>3} of {r['frames']:<4} work a step {r['work']:>6}   lost {lost} of {n}{'' if want is None or not lost else '  (' + got + ', not ' + want + ')'}", flush=True)
    # Steps in a burst share one movement; a single step pays for a whole one.
    return r["work"], WORK * (1 if n > 3 else 3)

each_step = []
def steps_of(name, d):
    """What each step of the movement took of the main thread, and what was asked for before it: the worst twelve
    are told at the end, TOP=40 for more."""
    w = d["worked"]; asked = d["asked"]
    for a, b in zip(w, w[1:]):
        last = [x for x in asked if x[0] <= b[0]]
        since = b[0] - last[-1][0] if last else -1
        each_step.append((round(b[1] - a[1], 2), name, last[-1][1] if last else "", since, b[0] - a[0]))
def told_steps():
    all_ = sorted((s[0] for s in each_step)); n = len(all_)
    if not n: return
    print("steps", n, "  ".join(f"{q}%: {all_[min(n - 1, int(n * q / 100))]:.1f}" for q in (50, 75, 90, 95, 99, 100)), "ms;", sum(x > 4 for x in all_), "over 4 ms,", sum(x > 8 for x in all_), "over 8 ms")
    for s in sorted(each_step, reverse=True)[:int(E("TOP", 12))]: print("   %6.2f ms  %-24s to %-14s %5d ms after it was asked, %4d ms after the step before" % s)
def at(i): return NAMES[(NAMES.index("today") + i) % N]
ways = sys.argv[1:] or ["each", "keys", "wheel", "swipe", "drag", "click", "names", "open", "rest"]
send(f"m {MID[0]} {MID[1]} {W} {H}")
# Some time after the start all widgets are ready. An older island, without "times", creates them on demand.
AHEAD = "times" in state()
def ready():
    for _ in range(300 if AHEAD else 0):
        if len(state()["made"]) == N: return
        time.sleep(0.1)
    if AHEAD: sys.exit("FAILED: not all widgets were created in advance: " + str(state()))
ready()
print("memory", memory())
for w in ways:
    if w == "each":
        ipc("island", "open", "today"); rest()
        for i in range(N): scene(f"to {at(i + 1)}", [(do("keys", 1), 700)], start=at(i), want=at(i + 1))
    elif w in ("keys", "wheel", "swipe", "drag"):
        # Between swipes the fingers have to lift, go back and touch down again: seven a second is quick.
        q = 110 if w == "swipe" else 10 if w == "drag" else 70
        scene(f"{w}: one", [(do(w, 1), 700)], want=at(1))
        scene(f"{w}: burst", [(do(w, 1), q) for _ in range(6)] + [([], 500)], want=at(6))
        scene(f"{w}: fro", [(do(w, 1 if i % 2 == 0 else -1), q) for i in range(8)] + [([], 500)], want=at(0))
        scene(f"{w}: turned", [(do(w, 1), 90), (do(w, 1), 110), (do(w, -1), 120), (do(w, -1), 700)], want=at(0))
    elif w == "hung":
        # A swipe is one step however late the island learns of it, of its end or of the next one.
        # (It cannot tell two swipes within one freeze from one long one: Qt only passes on the sum.)
        for ms in (60, 120, 200):
            scene(f"hung {ms}: the next one", [(heard(at(1), do("swipe", 1)), 0), (hung(do("swipe", 1), ms), 700)], want=at(2))
            scene(f"hung {ms}: as it lifts", [(heard(at(1), do("swipe", 1)), 0), (hung(do("swipe", 1), ms, after=27), 700)], want=at(2))
            scene(f"hung {ms}: the way back", [(heard(at(1), do("swipe", 1)), 0), (hung(do("swipe", -1), ms), 700)], want=at(0))
        scene("hung 200: to and fro", [(hung([*do("swipe", 1), "s 60", *do("swipe", -1)], 200), 700)], want=at(0))
        # Without a freeze: fingers that touch a moving stream and push it a little further do not turn it back.
        scene("hung: a little on", [([*do("swipe", 1), "s 110", *do("swipe", 1), "s 30", "f 20 0", "s 8", "f 20 0", "s 90", "e"], 700)], want=at(2))
        # Fingers that rest before they lift have stopped: that is no throw.
        scene("hung: at rest", [(["f 45 0", "s 8", "f 60 0", "s 8", "f 60 0", "s 400", "e"], 700)], want=at(0))
    elif w == "click":
        scene("click: beside", [(lambda: click(1), 700)], want=NAMES[1])
        scene("click: far", [(lambda: click(9), 700)], want=NAMES[9])
        scene("click: burst", [(lambda i=i: click(i), 60) for i in (3, 9, 1, 12, 5, 8)] + [([], 500)], answers=6)
    elif w == "names":
        scene("names: burst", [(to(n), 40) for n in ("weather", "clock", "links", "music", "today", "monitor", "convert")] + [([], 500)], want="convert")
    elif w == "open":
        for n in ("today", "music", "sound"):
            ipc("island", "close"); rest(); time.sleep(2.5)
            scene(f"open {n}", [(to(n), 900)], opened=False, want=n)
        ipc("island", "close"); rest()
        scene("open and close", [(to(n), 90) for n in ("today", "", "today", "", "today")] + [([], 600)], opened=False, want="today")
        # A key as soon as a hand could press it, and one at the same instant. The second may still go to
        # the window that had the keyboard before, so its loss is printed but does not count.
        for name, ms in (("a key after 120 ms", 120), ("a key as it opens", 0)):
            ipc("island", "close"); rest(); time.sleep(2.5)
            def quick(ms=ms):  # its own: it may run again after the loop
                global number; ipc("island", "open", "today"); return [f"s {ms}", *do("keys", 1)] if ms else do("keys", 1)
            scene(name, [(quick, 900)], opened=False, want=at(1), told_only=not ms)
    elif w == "rest":
        ipc("island", "close"); rest(); time.sleep(3); ipc("pace", "begin"); a = worked(); time.sleep(8)
        d = json.loads(ipc("pace", "end")); print(f"closed, 8 s: {len(d['frames'])} frames, {worked() - a:.1f} ms of work")
        ipc("island", "open", "convert"); rest(); time.sleep(3); ipc("pace", "begin"); a = worked(); time.sleep(8)
        d = json.loads(ipc("pace", "end")); print(f"open, 8 s: {len(d['frames'])} frames, {worked() - a:.1f} ms of work")
    elif w == "build":
        for n in NAMES: print("build", n, ipc("pace", "build", n), flush=True)
scenes_again()
told_steps()
print("memory", memory())
if E("JSON"): json.dump(results, open(E("JSON"), "w"))
if heavy: print("FAILED: a step does too much work:", ", ".join(heavy))
if lost_all: print(f"FAILED: {lost_all} inputs were lost")
sys.exit(1 if lost_all or heavy else 0)
