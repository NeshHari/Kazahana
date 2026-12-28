#!/usr/bin/env python3
"""What every program of the desktop takes at rest, and again after each busy moment (tests/check/w-rest).

    w-rest.py RUN LOG OUT [MOMENT ...]     measures and judges; the moments are the functions under MOMENTS
    w-rest.py play                         keeps the played /proc/meminfo and /proc/stat true
    w-rest.py plain COMMAND ...            runs it, and all it starts, without huge pages

For each program, all processes of one name together:
    own    MB that are its own: Pss without the files (program code, whose share changes with whoever else runs)
    pss    MB with them
    cpu    ms of processor time a second
    wake   how often a second one of its threads was woken
    files  how many files it has open
    drawn  how often a second it drew: wakings of llvmpipe's first thread, which has a part in every picture drawn
           without a graphics card
"""
import ctypes, json, os, re, statistics, subprocess, sys, time
E = os.environ.get


def read(path):
    try: return open(path, "rb").read().decode(errors="replace")
    except OSError: return ""


# --- The played machine: only its own processors, and as much free as its size leaves.
def play():
    folder, gb = E("REST_PLAYED"), int(E("REST_GB"))
    low, high = map(int, E("REST_CPUS").split("-")); cpus, began, idle = high - low + 1, time.monotonic(), 0
    rest = [l for l in read(folder + "/stat").splitlines() if not l.startswith("cpu")]
    group = "/sys/fs/cgroup" + read("/proc/self/cgroup").strip().split("::")[1]
    parent = os.getppid()
    while os.getppid() == parent:
        held = {k: int(v) for k, v in (l.split() for l in read(group + "/memory.stat").splitlines())}
        used = (held.get("anon", 0) + held.get("shmem", 0) + held.get("kernel", 0)) // 1024
        total = gb * 1024 * 1024 * 96 // 100
        free = max(0, total - 900 * 1024 - used)  # 900 MB for the system and a small program or two
        say(folder + "/meminfo", f"MemTotal:       {total:8d} kB\nMemFree:        {free:8d} kB\nMemAvailable:   {free:8d} kB\nBuffers:               0 kB\nCached:                0 kB\nSwapTotal:             0 kB\nSwapFree:              0 kB\n")
        # Busy is only what this desktop used: others may be at work on the same processors here.
        used = int(re.search(r"usage_usec (\d+)", read(group + "/cpu.stat"))[1]) // 10000
        idle = max(idle, int((time.monotonic() - began) * 100) * cpus - used)
        each = [f"cpu{n} {used // cpus} 0 0 {idle // cpus} 0 0 0 0 0 0" for n in range(cpus)]
        say(folder + "/stat", "\n".join([f"cpu  {used} 0 0 {idle} 0 0 0 0 0 0", *each, *rest]) + "\n")
        time.sleep(1)


def say(path, text):
    """In one write, and no shorter than before: a mounted file cannot be replaced."""
    f = os.open(path, os.O_WRONLY)
    try: os.write(f, text.encode()); os.ftruncate(f, len(text.encode()))
    finally: os.close(f)


def plain(command):
    if ctypes.CDLL(None, use_errno=True).prctl(41, 1, 0, 0, 0): sys.exit("FAILED: huge pages cannot be turned off")  # PR_SET_THP_DISABLE, which children keep
    os.execvp(command[0], command)


# --- What may stay above the first rest. Measured on 26 December in some 190 looks with 2, 4 and 8 processors, beside other work: at most
# 0.7 ms, 2 wake-ups and no picture more. A slower machine has room in that, and one timer or one movement that goes on has none.
LIMIT = {"own": 8, "cpu": 4, "wake": 4, "drawn": .5, "files": 3}
# xmonad once kept two more with every theme. The island opens a few for what it shows, the first time.
FILES = {"island": 20, "minato": 8}
# Minato had up to 18 MB more, just after a theme. The island keeps what it has opened once: up to 137 MB after the first round, 192 in the twenty.
OWN = {"island": (160, 210), "minato": (25, 25)}  # in the first round, and later
# In the long form: how much higher the lowest of the last third of the rounds may lie than that of the third before. A leak lifts the
# lowest, too; the island's swings of 50 MB do not.
GROWTH = {"island": 25, "minato": 6}  # 3 for all others
UNIT = {"own": "MB", "cpu": "ms of processor a second", "wake": "wake-ups a second", "drawn": "pictures a second", "files": "open files"}
def judge(seen):
    """one line for each program and kind, with the moment that first took it over the limit"""
    bad, told, over, first = [], set(), {}, seen[0]["rows"]
    for look in seen[1:]:
        name, n = re.match(r"(\w+), round (\d+)", look["what"]).groups(); n = int(n)
        for who, r in look["rows"].items():
            for k, most in LIMIT.items():
                if k == "files" and (who not in first or name == "crossing"): continue
                more = r[k] - first.get(who, {k: 0})[k]
                if more > (OWN.get(who, (most, most))[n > 1] if k == "own" else FILES.get(who, most) if k == "files" else most) and (who, k) not in told:
                    told.add((who, k)); bad.append(f"{who} after {name}, round {n}: {r[k]:.1f} {UNIT[k]}, {more:.1f} more than at rest")
            # A crossing starts the island and Minato anew, so they cannot grow over many; for the others those rounds are a series of their own.
            if name == "crossing" and who in OWN: continue
            over.setdefault((who, name == "crossing"), {}).setdefault(n, []).append(r["own"])
    for (who, crossed), rounds in over.items():
        last = max(rounds); third = last // 3
        if third < 3 or len(rounds) < last: continue
        lowest = lambda a, b: min(statistics.median(rounds[n]) for n in range(a + 1, b + 1))
        if (more := lowest(last - third, last) - lowest(last - 2 * third, last - third)) > GROWTH.get(who, 3):
            bad.append(f"{who} grows{' over crossings' if crossed else ''}: {more:.1f} MB more in rounds {last - third + 1} to {last} than in the {third} before them")
    return bad


if sys.argv[1] == "play": sys.exit(play())
if sys.argv[1] == "judge": sys.exit("\n".join(judge(json.loads(read(sys.argv[2])))) or 0)  # a rest.json of an earlier run
if sys.argv[1] == "plain": plain(sys.argv[2:])
RT, LOG, OUT, ASKED = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]


# --- Who belongs to the desktop, and what they take.
NOT = ("pane", "sleep", "timeout", "cat", "desk-python", "dbus-daemon")
def ours():
    mine, here = {}, os.getpid()
    for p in filter(str.isdigit, os.listdir("/proc")):
        if int(p) == here or "XDG_RUNTIME_DIR=" + RT not in read(f"/proc/{p}/environ").split("\0"): continue
        words = [w for w in read(f"/proc/{p}/cmdline").split("\0") if w]
        if not words: continue
        name = os.path.basename(words[0]).strip(".").removesuffix("-wrapped")
        if name in ("bash", "sh", "python3") and len(words) > 1: name = os.path.basename(next((w for w in words[1:] if not w.startswith("-")), name))
        if name in NOT or name.startswith("w-rest"): continue
        if name in ("qs", "quickshell"): name = "uneri" if any("uneri" in w for w in words) else "ipc" if "ipc" in words else "island"
        if name in ("watari", "utakata") and len(words) > 1: name += " " + words[1]
        if name != "ipc": mine[p] = name
    return mine
def takes(p):
    """nanoseconds of processor, wakings, drawings, of all threads"""
    cpu = wake = drawn = 0
    for t in os.listdir(f"/proc/{p}/task") if os.path.isdir(f"/proc/{p}/task") else []:
        at = f"/proc/{p}/task/{t}/"
        spent, woken = read(at + "schedstat").split(), re.search(r"^voluntary_ctxt_switches:\s+(\d+)", read(at + "status"), re.M)
        if not spent or not woken: continue
        cpu += int(spent[0]); wake += int(woken[1])
        if read(at + "comm").strip() == "llvmpipe-0": drawn += int(woken[1])
    return cpu, wake, drawn
def spent(): return [sum(k) for k in zip(*(takes(p) for p in ours()))]
def weighs(p):
    roll = read(f"/proc/{p}/smaps_rollup"); of = lambda k: int((re.search(rf"^{k}:\s+(\d+)", roll, re.M) or [0, 0])[1]) / 1024
    return of("Pss_Anon") + of("Pss_Shmem"), of("Pss")
KEYS = ("own", "pss", "cpu", "wake", "drawn", "files")
def stepped():
    """when Yutori last left something out or took it back, since the pictures came late: the wallpaper is then drawn anew once"""
    try: return json.loads(island("yutori", "state"))["at"] / 1000
    except ValueError: return 0
def look(seconds):
    while (at := stepped()) + 15 > time.time(): time.sleep(1)
    out = count(seconds)
    return out if stepped() == at else look(seconds)
def count(seconds):
    # Once a minute the clock in the bar is drawn anew. That is no leftover of anything, so it is never counted.
    while time.time() % 60 > 58 - seconds or time.time() % 60 < 2: time.sleep(.1)
    who = ours(); before = {p: takes(p) for p in who}; began = time.monotonic(); time.sleep(seconds)
    after = {p: takes(p) for p in who}; took = time.monotonic() - began; out = {}
    for p, name in who.items():
        own, pss = weighs(p)
        if not pss: continue  # it has ended
        d = [max(0, b - a) / took for a, b in zip(before[p], after[p])]
        row = out.setdefault(name, dict.fromkeys(KEYS, 0.0))
        try: files = len(os.listdir(f"/proc/{p}/fd"))
        except OSError: files = 0
        for k, v in zip(KEYS, (own, pss, d[0] / 1e6, d[1], d[2], files)): row[k] += v
    return out


# --- The busy moments.
def door(): return max((e for e in os.scandir(RT) if re.fullmatch(r"wayland-\d+", e.name)), key=lambda e: e.stat(follow_symlinks=False).st_mtime_ns).name
def run(*a, wait=20, may=False, **k):
    """its words. It has to succeed, or a moment that did nothing would count as one that left nothing"""
    done = subprocess.run(a, env=dict(os.environ, WAYLAND_DISPLAY=door()), capture_output=True, text=True, timeout=wait, **k)
    if done.returncode and not may: sys.exit(f"FAILED: {' '.join(a)[:200]}: {(done.stderr or done.stdout).strip()[-400:]}")
    return done.stdout.strip()
def start(*a): return subprocess.Popen(a, env=dict(os.environ, WAYLAND_DISPLAY=door()), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
def island(*a): return run("qs", "ipc", "-c", "island", "call", *a, may=True)  # none is there for a while in a crossing; until() waits
def until(what, holds, seconds=10):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if holds(): return
        time.sleep(.05)
    sys.exit(f"FAILED: {what}")
def still(): until("the island does not come to rest", lambda: island("island", "moving") == "0", 20)
def rested():
    """Until the desktop has nothing left to do: Watari lets work ahead be done only once the processors are
    free, some 20 s after a start or a crossing, and it would count for whatever comes next. Where memory is
    short, work is left waiting for good. Last of all the wallpapers' scenes and the bubbles are drawn once ahead."""
    free, last, end = 0, None, time.monotonic() + 120
    while time.monotonic() < end:
        time.sleep(1); drawn = {p: takes(p)[2] for p in ours()}
        try: brain, isle = json.loads(read(RT + "/watari/yutori")), json.loads(island("yutori", "state"))
        except ValueError: free = 0; continue
        warm = brain["room"] in ("tight", "none") or '"warmed":0' not in island("island", "backdropState") and len(set(island("shabon", "ready").split(" of "))) == 1
        done = warm and isle["begun"] and isle["waits"] == 0 and brain["work"] == "free" and (isle["later"] == 0 or brain["room"] in ("tight", "none"))
        # The change of the minute draws a little, too.
        free = free + 1 if done and (drawn == last or time.time() % 60 < 2) else 0; last = drawn
        if free >= 5: return
    sys.exit(f"FAILED: two minutes later it still is not at rest: {read(RT + '/watari/yutori').strip()} {island('yutori', 'state')}")
def word(*w):
    """as xmonad says it to the island after a key"""
    path = RT + "/xmonad/_ISLAND"; lines = read(path).splitlines()[-7:]
    open(path + ".said", "w").write("\n".join([*lines, f"{' '.join(w)} @{int(time.time() * 1000)}"]) + "\n"); os.rename(path + ".said", path)
def opens(name, stays=.5):
    island("island", "open", name); until(f"{name} does not open", lambda: island("island", "panel") != ""); time.sleep(stays)
    island("island", "close"); until(f"{name} does not close", lambda: island("island", "panel") == ""); time.sleep(.15)

def nothing():
    """the control: whatever differs after it is the measuring, or work of its own accord"""
def panels():
    for p in ("launcher", "today", "control", "calendar", "weather", "overview", "files", "settings", "clipboard", "power"): opens(p, .35)
def bubbles():
    island("island", "open", "wallpapers"); until("the bubbles do not open", lambda: '"there":false' not in island("shabon", "state")); time.sleep(1)
    for _ in range(6): run("wtype", "-k", "Right"); time.sleep(.2)
    island("island", "close"); until("the bubbles do not close", lambda: island("island", "panel") == "")
def theme():
    for t in ("ukiyo-light", "ukiyo"): run("watari", "theme", t); time.sleep(1.2)
def accent():
    for a in ("sky", "theme"): word("accent", a); time.sleep(1.6)
def song():
    player = start("desk-python", E("PLAYER"), E("HOME") + "/wallpapers/ukiyo/susuki.png")
    ring = f"{E('HOME')}/.config/quickshell/island/uneri.qml"; start("qs", "-n", "-p", ring)
    say = lambda *a, may=False: run("qs", "ipc", "-p", ring, "call", "uneri", *a, may=may)
    try:
        until("Uneri does not open", lambda: "title" in say("state", may=True))
        for i in range(25): say("hear", " ".join(map(str, (500, 500 + i % 7 * 60, i % 5 // 4 * 999, 700, *(max(0, 650 - 11 * k * (k % 3)) for k in range(31)))))); time.sleep(.08)
    finally: run("qs", "-p", ring, "kill", may=True); player.kill(); player.wait()
def notices():
    ids = []
    for i in range(30):
        said = run("gdbus", "call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", "org.freedesktop.Notifications.Notify",
                   f"Program {i % 5}", "0", "", f"Notice {i}", "What it has to say, in a line or two of text. " * 3, "[]", "{}", "1500")
        ids += re.findall(r"uint32 (\d+)", said); time.sleep(.05)
    if len(ids) != 30: sys.exit(f"FAILED: {len(ids)} of 30 notices were taken")
    time.sleep(1)
    for i in ids: run("gdbus", "call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", "org.freedesktop.Notifications.CloseNotification", i)
    until("the notices do not go", lambda: island("island", "notices") == "")
def note():
    """the same one each time: a new one would be more to keep, and rightly so"""
    if not run("utakata", "search", "A long note", may=True):
        run("utakata", "new", "--quiet", input="A long note\n" + "\n".join(f"line {i}: {i} EUR * 3 =  and some words that go on for a while" for i in range(3000)))
    run("utakata", "show", "A long note"); time.sleep(1.2)
    run("wtype", "-M", "ctrl", "-k", "End", "-m", "ctrl")
    for _ in range(10): run("wtype", "more words "); time.sleep(.08)
    # Each word is a step of its own; what is undone too often does nothing.
    for _ in range(25): run("wtype", "-M", "ctrl", "-k", "z", "-m", "ctrl"); time.sleep(.02)
    run("utakata", "hide")
def crossing():
    for to in ("niri", "xmonad"):
        n = read(LOG).count(f"watari: {to} is ready, "); run("watari", "to", to, wait=60)
        until(f"{to} is not ready", lambda: read(LOG).count(f"watari: {to} is ready, ") > n, 40)
        until(f"the picture stays over {to}", lambda: island("island", "covered") == "0", 20)
MOMENTS = {f.__name__: f for f in (nothing, panels, bubbles, theme, accent, song, notices, note, crossing)}


def line(name, r): return "  %-20s own %6.1f  pss %6.1f  cpu %6.2f  wake %6.1f  drawn %5.1f  files %3d" % (name, *(r[k] for k in KEYS))
def show(what, rows):
    print(what + "\n" + "\n".join(line(n, r) for n, r in sorted(rows.items(), key=lambda x: -x[1]["own"]))); seen.append({"what": what, "at": round(time.time() - began), "rows": rows, "room": read(RT + "/watari/yutori").strip()})
    json.dump(seen, open(OUT + "/rest.json", "w"))
seen, began = [], time.time()
CALM, COUNT, ROUNDS = 8, 7, int(E("ROUNDS", 1))
# 2/3 instead of names: the second of three shares of them.
if ASKED and "/" in ASKED[0]: at, of_ = map(int, ASKED[0].split("/")); ASKED = [m for m in MOMENTS if m != "nothing"][at - 1::of_]
unknown = [a for a in ASKED if a not in MOMENTS]
if unknown: sys.exit(f"FAILED: no such moment: {', '.join(unknown)}. There are {', '.join(MOMENTS)}")
rested(); first = look(COUNT); show("at rest", first)
# Each crossing starts most programs anew, and would hide what grows in them: so those come last.
asked = ASKED or [m for m in MOMENTS if m != "nothing" or ROUNDS > 1]
plan = [(n, m) for n in range(1, ROUNDS + 1) for m in asked if m != "crossing"] + [(n, m) for n in range(1, ROUNDS + 1) for m in asked if m == "crossing"]
for n, name in plan:
    before, t = spent(), time.monotonic(); MOMENTS[name](); still(); took = time.monotonic() - t
    busy = [b - a for a, b in zip(before, spent())]
    if name not in ("nothing", "crossing") and not busy[2] > 0: sys.exit(f"FAILED: {name}: nothing was drawn, so it did not happen, or the drawings are not counted")
    if name == "crossing": rested()
    else: time.sleep(CALM)
    now = look(COUNT)
    # Once in a few hundred looks something short falls into the seconds that are counted. What does not come to rest is there in the next look, too.
    if stirs := [f"{who} {r[k]:.1f} {UNIT[k]}" for who, r in now.items() for k in ("cpu", "wake", "drawn") if r[k] - first.get(who, {k: 0})[k] > LIMIT[k]]:
        print(f"after {name}, round {n}, counted again: {', '.join(stirs)}"); now = look(COUNT)
    show(f"{name}, round {n} ({took:.0f} s{'' if name == 'crossing' else f', {busy[0] / 1e6:.0f} ms of processor, {busy[2]} drawings'})", now)
group = "/sys/fs/cgroup" + read("/proc/self/cgroup").strip().split("::")[1]
print(f"the most at once: {int(read(group + '/memory.peak') or 0) >> 20} MB of {E('REST_GB')} GB with files; ended for want of memory: {re.search(r'oom_kill (.*)', read(group + '/memory.events'))[1]}")
bad = judge(seen)
for b in bad: print("does not come back: " + b)
sys.exit(1 if bad and E("JUDGE", "1") != "0" else 0)
