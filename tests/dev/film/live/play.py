#!/usr/bin/env python3
"""The hand, live: play.py PLAY [WIDTHxHEIGHT] plays a play (../plays.py) on the desktop it is started on, in real time, through a
keyboard and a pointer in the kernel (devices.py). Every key has its moment by one clock that starts with the song; nothing is
added up. Beside it, for afterwards: PLAY.marks (when each mark was), and in PLAY.minato what Minato says of its
frames from mark to mark (late.py). SHOTS=FOLDER takes a picture at each mark: to look at, not to film."""
import atexit, json, math, os, random, re, subprocess, sys, threading, time
here = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.dirname(here)); sys.path.insert(0, here)
import hand, plays, walls

file, size = sys.argv[1], (sys.argv[2] if len(sys.argv) > 2 else "1920x1080"); wide, high = map(int, size.split("x"))
name = os.path.basename(file).removesuffix(".play"); run = os.environ["XDG_RUNTIME_DIR"]
before, film = plays.halves(file)
devices = subprocess.Popen(["sudo", "-n", sys.executable, os.path.join(here, "devices.py")], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
assert devices.stdout.readline() == "ready\n"; time.sleep(1.2)

# The keycaster (keys.py) is there as long as this is.
take = run + "/film-take"
with open(take, "w") as f: f.write(str(os.getpid()))
atexit.register(lambda: [os.remove(f) for f in (take, run + "/film-label") if os.path.exists(f)])

one = threading.Lock(); at = [wide / 2, high / 2]
def do(line):
    with one: devices.stdin.write(line + "\n"); devices.stdin.flush()
def point(x, y): at[:] = x, y; do(f"m {round(x * 32767 / wide)} {round(y * 32767 / high)}")
def travel(a, b, long):
    """As the moves that are worked out before, but from where the pointer is now."""
    begun, steps = time.monotonic(), hand.way(*at, a, b, long, False, random.Random(int(a + b)))
    for i, (x, y) in enumerate(steps): time.sleep(max(0, begun + long * (i + 1) / len(steps) - time.monotonic())); point(x, y)

def ring(cx, cy, w, h, long):
    begun, steps = time.monotonic(), hand.ring(*at, plays.place(cx, wide), plays.place(cy, high), plays.place(w, wide), plays.place(h, high), float(long), random.Random(5))
    for i, (x, y) in enumerate(steps): time.sleep(max(0, begun + float(long) * (i + 1) / len(steps) - time.monotonic())); point(x, y)
there = threading.Event()  # the greeted desktop is seen
def greet(*a):
    """The name of the new desktop is on the screen as soon as it is seen. Watari writes that into `way` while the windows still open, and
    a line into `timeline`, instead of `way`, when all is done."""
    line = os.path.expanduser("~/.local/state/watari/timeline"); was = os.stat(line).st_mtime_ns; end = time.monotonic() + 6
    def seen():
        try: return any(l.endswith(" seen\n") for l in open(os.path.join(os.path.dirname(line), "way")))
        except FileNotFoundError: return False
    while os.stat(line).st_mtime_ns == was and not seen():
        if time.monotonic() > end: raise TimeoutError("no other desktop came")
        time.sleep(0.01)
    there.set(); ring(*a)

def ask(*command):
    env = dict(os.environ); newest = lambda d: max((os.path.join(d, n) for n in os.listdir(d)), key=os.path.getmtime)
    if command[0] == "hyprctl": env["HYPRLAND_INSTANCE_SIGNATURE"] = os.path.basename(newest(run + "/hypr"))
    else: env["NIRI_SOCKET"] = newest_socket()
    return json.loads(subprocess.run(command, env=env, capture_output=True, text=True, timeout=2).stdout)
def display():
    """The surroundings of a program that belongs on the desktop which is there now: after a crossing that is another display than at the start.
    What lies beside this file, such as point, is found by its name."""
    shown = [n for n in os.listdir(run) if re.fullmatch(r"wayland-\d+", n)]
    return dict(os.environ, PATH=here + ":" + os.environ["PATH"], **({"WAYLAND_DISPLAY": max(shown, key=lambda n: os.path.getmtime(os.path.join(run, n)))} if shown else {}))
def newest_socket(): return max((os.path.join(run, n) for n in os.listdir(run) if n.startswith("niri.") and n.endswith(".sock")), key=os.path.getmtime)
def aim(app, long):
    """Looks where a window of Hyprland's is, by its program or a word of its title, and goes there."""
    w = next(w for w in ask("hyprctl", "clients", "-j") if (w["class"] == app or app in w["title"]) and w["workspace"]["id"] > 0); scale = ask("hyprctl", "monitors", "-j")[0]["scale"]
    travel((w["at"][0] + w["size"][0] / 2) * scale, (w["at"][1] + w["size"][1] / 2) * scale, long)
def seek(app):
    """Looks how far along niri's strip a window is, and steps there."""
    all_ = ask("niri", "msg", "-j", "windows"); col = lambda w: w["layout"]["pos_in_scrolling_layout"][0]
    # In the overview none has the keyboard: then it is the one that had it last.
    last = lambda w: (w["is_focused"], *((w.get("focus_timestamp") or {}).get(k, 0) for k in ("secs", "nanos")))
    here, there = max(all_, key=last), next(w for w in all_ if w["app_id"] == app); n = col(there) - col(here); key = 38 if n > 0 else 35
    for _ in range(abs(n)): do("k 125 1"); time.sleep(0.03); do(f"k {key} 1"); time.sleep(0.08); do(f"k {key} 0"); time.sleep(0.02); do("k 125 0"); time.sleep(0.3)
def reach(app, *codes):
    """Looks which window has the keyboard, on any of the three desktops, and presses its key if it is another."""
    desks = [run + "/xmonad/_DESK"] + [os.path.join(run, "watari", n) for n in os.listdir(run + "/watari") if n.startswith("desk-")]
    with open(max(filter(os.path.exists, desks), key=os.path.getmtime)) as f: desk = json.load(f)
    if any(w.get("focus") and w["app"] == app for s in desk["ws"] for w in s["wins"]): return
    for c in codes: do(f"k {c} 1"); time.sleep(0.02)
    time.sleep(0.08)
    for c in reversed(codes): do(f"k {c} 0"); time.sleep(0.01)
def looks(f, *a):
    def go():
        try: f(*a)
        except Exception as e: print(f"the hand did not find it: {f.__name__} {a}: {e!r}", flush=True)
    threading.Thread(target=go, daemon=True).start()

def order(word):
    """To Minato, where the session lets orders in (MINATO_ORDERS=1)."""
    try: fd = os.open(run + "/minato", os.O_WRONLY | os.O_NONBLOCK)
    except OSError: return False
    os.write(fd, (word + "\n").encode()); os.close(fd); return True

def perform(text, log=None):
    lines = hand.play(text, wide, high); begun = time.monotonic() + 0.5; worst = 0.0; down = set(); shots = 0; behind = 0.0
    for ms, _, line in lines:
        if line == "resume": behind = 0.0; continue
        ms += behind * 1000
        while (left := begun + ms / 1000 - time.monotonic()) > 0: time.sleep(left if left < 0.002 else left - 0.001)
        worst = max(worst, -left); w = line.split(None, 1); what, rest = w[0], (w[1] if len(w) > 1 else "")
        if what in "du" and len(what) == 1: do(f"k {rest} {int(what == 'd')}"); (down.add if what == "d" else down.discard)(rest)
        elif what == "b": do(line)
        elif what == "m": x, y, _, _ = map(int, rest.split()); point(x, y)
        elif what == "aim": app, long = rest.split(); looks(aim, app, float(long))
        elif what == "go": a, b, long = rest.split(); looks(travel, plays.place(a, wide), plays.place(b, high), float(long))
        elif what == "seek": looks(seek, rest)
        elif what == "reach": looks(reach, *rest.split())
        elif what == "await":
            step, most = map(float, rest.split()); n = int(most / step + 0.001)
            # Nothing is written under the picture of the desktop before. By whole half beats, so that the keys stay in the song.
            if not there.is_set(): there.wait(n * step); behind = min(n, math.ceil((time.monotonic() - begun - ms / 1000) / step)) * step; print(f"the hand waited {behind:.2f} s for the desktop", flush=True)
        elif what in ("ring", "greet"):
            if what == "greet": there.clear()
            looks(ring if what == "ring" else greet, *rest.split())
        elif what == "w": do("w " + rest.split()[1])
        elif what == "run": hand.run(["sh", "-c", rest], plays.where(file, line), sys.stdout, env=display())
        elif what == "t" and rest.startswith("~song:"): hand.run(["pkill", "-USR1", "-f", "live/[s]ong.py"], "the song at the beginning", sys.stdout)
        elif what == "t" and log:
            print(rest, round(ms / 1000, 3), file=log, flush=True)
            if os.environ.get("SHOTS"): subprocess.Popen(["grim", "-t", "jpeg", "-q", "88", os.path.join(os.environ["SHOTS"], f"{name}.{shots:02}-{rest}.jpg")]); shots += 1
            if order("stats"): order(f"echo film-{rest}")
    for k in down: do(f"k {k} 0")
    return worst

def watch(seen, going):
    """What really is on the wall, ten times a second: its name, and whether the theme is one of the day."""
    state = os.path.expanduser("~/.local/state/xw/theme")
    while going.is_set():
        try:
            wall = os.path.basename(open(os.path.expanduser("~/.cache/wallpaper/current")).read().strip())
            now = (wall.rsplit(".", 1)[0], "day" if "light" in open(state).read() else "night")
        except OSError: now = None
        if now and (not seen or seen[-1][1] != now): seen.append((time.monotonic(), now))
        time.sleep(0.1)

if before.strip(): perform(before); time.sleep(1.5)
said = subprocess.Popen(["tail", "-n", "0", "-F", os.path.expanduser("~/.local/state/watari/xmonad.log")], stdout=open(name + ".minato", "w"), stderr=subprocess.DEVNULL)
time.sleep(0.2); order("stats"); order("echo film-begin")
seen, going = [], threading.Event(); going.set(); threading.Thread(target=watch, args=(seen, going), daemon=True).start()
with open(name + ".marks", "w") as log: worst = perform(film, log)
going.clear(); ended = time.monotonic()
print(walls.table([(n, d, (seen[i + 1][0] if i + 1 < len(seen) else ended) - t) for i, (t, (n, d)) in enumerate(seen)], ended - seen[0][0]) if seen else "nobody says what was on the wall")
print(f"{f'{len(hand.failed)} commands failed, see above' if hand.failed else 'ok'}: {name}, the hand at most {worst * 1000:.1f} ms late"); do("q"); time.sleep(0.3); said.terminate()
