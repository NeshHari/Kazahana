# Deep focus on niri and on Hyprland, for tests/check/w-focus. It runs on the desktop itself, with
# windows of one colour each (watari/examples/pane.rs). What the desktop says of every window has
# to be the same before and after. So does the picture, as niri does not say how far its strip is
# scrolled.
#   w-focus.py FOLDER SLOW [CASE...]     2/5 instead of names: the second of five shares of them
import json, os, re, signal, subprocess, sys, time

out, slow, asked = sys.argv[1], float(sys.argv[2]), sys.argv[3:]
niri = bool(os.environ.get("NIRI_SOCKET"))
run_dir, state = os.environ["XDG_RUNTIME_DIR"], os.environ.get("XDG_STATE_HOME") or os.environ["HOME"] + "/.local/state"
display = os.environ["WAYLAND_DISPLAY"]
COLOURS = {"one": "3a5a8a", "two": "8a3a5a", "three": "3a8a5a", "four": "8a8a3a", "five": "5a3a8a", "six": "aa6622", "seven": "22aa66", "ask": "cc2222"}
panes = {}


class Wrong(Exception): pass
def run(*a, ok=True):
    r = subprocess.run(a, capture_output=True, text=True, timeout=60)
    if ok and r.returncode: raise Wrong(f"{' '.join(a)}: {(r.stderr or r.stdout).strip()}")
    return r.stdout
def until(what, so, wait=4.0):
    end = time.time() + wait * slow
    while True:
        try: got = so()
        except (Wrong, OSError, ValueError, KeyError, StopIteration) as e: got = None; why = e
        if got: return got
        if time.time() > end: raise Wrong(f"not so in time: {what}" + (f" ({why})" if "why" in locals() else ""))
        time.sleep(0.03 * slow)
def rest(s): time.sleep(s * min(slow, 4))
def own(what):
    """The processes of this desktop that match: another one under test beside it has its own bridge and island."""
    mine, here = f"XDG_RUNTIME_DIR={run_dir}".encode(), []
    for p in filter(str.isdigit, os.listdir("/proc")):
        try: said, told = (open(f"/proc/{p}/{f}", "rb").read().split(b"\0") for f in ("cmdline", "environ"))
        except OSError: continue
        if int(p) != os.getpid() and mine in told and re.search(what, b" ".join(said).decode(errors="replace")): here.append(int(p))
    return here
# Under Nix "qs" is a small script that becomes ".../bin/quickshell".
ISLAND = r"(^|/)(qs|quickshell) -c island"
def age(p):
    began = int(open(f"/proc/{p}/stat").read().rsplit(")", 1)[1].split()[19]) / os.sysconf("SC_CLK_TCK")
    return float(open("/proc/uptime").read().split()[0]) - began
def send(what, how=signal.SIGTERM, ok=True):
    pids = own(what)
    if ok and not pids: raise Wrong(f"{what} does not run")
    for p in pids:
        try: os.kill(p, how)
        except ProcessLookupError: pass


# --- What the desktop says ---
def ask(what): return json.loads(run("niri", "msg", "-j", what) if niri else run("hyprctl", "-j", what))
def act(*a): return run("niri", "msg", "action", *map(str, a)) if niri else said_ok(run("hyprctl", "dispatch", a[0]))
def said_ok(s):
    if s.strip() != "ok": raise Wrong(s)
def raw():
    return {w["title"]: w for w in ask("windows" if niri else "clients") if w["title"] in COLOURS}
def place(w):
    """Everything that has to be the same afterwards."""
    if niri:
        l = w["layout"]
        return dict(ws=names()[w["workspace_id"]], floats=w["is_floating"], column=l["pos_in_scrolling_layout"], size=l["tile_size"], at=l["tile_pos_in_workspace_view"], border=l["window_offset_in_tile"], front=w["is_focused"])
    return dict(ws=w["workspace"]["id"], floats=w["floating"], at=w["at"], size=w["size"], full=w["fullscreen"], client=w["fullscreenClient"], group=[t for t in raw_titles(w["grouped"])], front=w["focusHistoryID"] == 0)
def raw_titles(addresses):
    all_ = {w["address"]: w["title"] for w in ask("clients")}
    return [all_.get(a, a) for a in addresses]
def names(): return {w["id"]: w["name"] or w["idx"] for w in ask("workspaces")}
def places(): return {t: place(w) for t, w in sorted(raw().items())}
def front(): return next((t for t, w in raw().items() if (w["is_focused"] if niri else w["focusHistoryID"] == 0)), None)
def of(t): return raw()[t]["id" if niri else "address"]
def screen():
    if niri: l = next(iter(ask("outputs").values()))["logical"]; return l["width"], l["height"]
    m = next(m for m in ask("monitors") if m["focused"]); return round(m["width"] / m["scale"]), round(m["height"] / m["scale"])
def large(t):
    w = raw()[t]
    return w["layout"]["tile_size"] if niri else [w["size"][0] + 4, w["size"][1] + 4]
def middle(size=80):
    w, h = screen(); return [round(w * size / 100), round(h * size / 100)]


# --- What the island is told, and what one sees ---
def desk(): return json.load(open(f"{run_dir}/watari/desk-{display}"))
def layout(): d = desk(); return d["ws"][d["screens"][d["focus"]]["ws"]].get("layout", d["layout"] if not niri else "")
def deep(): return layout().startswith("Focus")
def picture(name):
    run("grim", "-t", "ppm", f"{out}/{name}.ppm")
    d = open(f"{out}/{name}.ppm", "rb").read(); f, at = [], 0
    while len(f) < 4:
        e = at
        while d[e:e + 1] not in (b" ", b"\n"): e += 1
        f.append(d[at:e]); at = e + 1
    subprocess.run(["magick", f"{out}/{name}.ppm", f"{out}/{name}.png"]); os.remove(f"{out}/{name}.ppm")
    return int(f[1]), int(f[2]), d[at:]
def hues(p, part):
    """Which windows show in a part of the picture (in hundredths), by colour, each with its share."""
    w, h, d = p; (x0, y0, x1, y1), n, seen = part, 0, {}
    for y in range(int(h * y0 / 100), int(h * y1 / 100), 5):
        for x in range(int(w * x0 / 100), int(w * x1 / 100), 5):
            i = 3 * (y * w + x); c = d[i:i + 3]; n += 1
            for t, k in COLOURS.items():
                if all(abs(c[j] - int(k[2 * j:2 * j + 2], 16)) < 4 for j in range(3)): seen[t] = seen.get(t, 0) + 1; break
    return {t: s / max(1, n) for t, s in seen.items() if s / max(1, n) > 0.01}
def alone(t, size=80, over=()):
    """It is in the middle, and nothing shows of the others."""
    until(f"{t} is {middle(size)} large", lambda: all(abs(a - b) <= 1 for a, b in zip(large(t), middle(size))))
    until("the island knows", lambda: layout() == f"Focus {size}")
    until("nothing moves any more", settled, 8)
    p = picture(f"{case}-in"); m = (100 - size) / 2
    w, h = screen(); gaps = [(0, 0, 100, m - 1), (0, 101 - m, 100, 94), (0, 0, m - 1, 94), (101 - m, 0, 100, 94)] if m > 2 else []
    for part in gaps:
        if (seen := {k: v for k, v in hues(p, part).items() if k not in over}): raise Wrong(f"beside {t} one sees {seen} in {part}")
    seen = hues(p, (m + 1, m + 1, 99 - m, 99 - m))
    if set(seen) - {t, *over} or t not in seen: raise Wrong(f"in the middle one sees {seen}, not {t}")
    if over and not set(over) <= set(seen): raise Wrong(f"{over} is not over {t}: {seen}")
def settled():
    """Two pictures some time apart are the same, except for the bar and the dock."""
    def part(): w, h, d = picture("now"); return d[3 * w * (h // 12):3 * w * (h * 9 // 10)]
    a = part(); rest(0.25); return a == part()


# --- Windows ---
def pane(t):
    panes[t] = subprocess.Popen(["pane", t, COLOURS[t]], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    until(f"{t} is open", lambda: t in raw()); until(f"{t} has the keyboard", lambda: front() == t)
def focus(t):
    act("focus-window", "--id", of(t)) if niri else act(f'hl.dsp.focus({{ window = "address:{of(t)}" }})')
    until(f"{t} has the keyboard", lambda: front() == t)
def go(n):
    names_ = ["one", "two", "three", "four", "five"]
    act("focus-workspace", names_[n - 1] if n < 6 else n) if niri else act(f"hl.dsp.focus({{ workspace = {n} }})")
def close(t):
    act("close-window", "--id", of(t)) if niri else act(f'hl.dsp.window.close({{ window = "address:{of(t)}" }})')
    until(f"{t} is gone", lambda: t not in raw()); panes.pop(t, None)
def clear():
    run("watari", "focus", "out", ok=False); run("watari", "focus", "reset")
    for t in list(raw()): close(t)
    go(1); until("the island sees none", lambda: not deep()); rest(0.3)
def toggle(): run("watari", "focus", "toggle")
def order():
    """Five in a chosen order. niri: one at 40 in 100, two by itself, three over five, four; two in use."""
    for t in ("one", "two", "three", "four", "five"): pane(t)
    if niri:
        act("move-column-left"); act("consume-or-expel-window-left"); act("focus-column-first"); act("set-column-width", "40%"); act("focus-column-right")
        until("two has the keyboard", lambda: front() == "two")
    else: focus("two")
    rest(1)
def still(before, name, but=()):
    """Every window is where it was, by what the desktop says and by the picture."""
    was = {t: p for t, p in before[0].items() if t not in but}
    try: until("all is as before", lambda: {t: p for t, p in places().items() if t not in but} == was)
    except Wrong:
        now = places(); raise Wrong("not as before: " + "; ".join(f"{t} was {p}, is {now.get(t)}" for t, p in was.items() if now.get(t) != p))
    until("the island is out of it", lambda: not deep()); until("nothing moves any more", settled, 8)
    p = picture(f"{case}-{name}")
    if before[1] and not but:
        # Below the bar, where a clock runs; up to four pixels in a thousand may differ, for the end of a movement.
        w, h, a, b = p[0], p[1], before[1][2], p[2]; k = 3 * w * (h // 12)
        far = sum(1 for i in range(k, len(a), 21) if abs(a[i] - b[i]) > 24) / ((len(a) - k) / 21)
        if far > 0.004: raise Wrong(f"it does not look as before: {far:.1%} of it differs ({case}-before.png, {case}-{name}.png)")
def now():
    until("nothing moves any more", settled, 8)
    return places(), picture(f"{case}-before")
def there_and_back(t, over=()):
    b = now(); toggle(); alone(t, over=over); toggle(); still(b, "after")


# --- The cases ---
def plain():
    "a window by itself in its column, the strip scrolled halfway" if niri else "one of five"
    order(); there_and_back("two"); focus("four"); there_and_back("four"); focus("one"); there_and_back("one")
def unasked():
    "those away are not told another size, where niri has a choice"
    order(); was = places(); toggle(); alone("two"); now_ = places()
    for t in ("four",):
        if now_[t]["size"] != was[t]["size"]: raise Wrong(f"{t} was {was[t]['size']} and is {now_[t]['size']} meanwhile")
    toggle(); rest(0.5)
def shares():
    "a width that is a share stays a share, and one in pixels stays in pixels"
    order(); own = os.environ["HOME"] + "/.config/niri/own.kdl"
    def elsewhere():
        """How wide they are with less room: that alone tells a share from a width in pixels."""
        open(own, "w").write("layout {\n    struts {\n        left 300\n    }\n}\n"); act("load-config-file"); rest(1.2); w = {t: p["size"] for t, p in places().items()}
        os.remove(own); act("load-config-file"); rest(1.2); return w
    focus("four"); act("set-column-width", "700"); focus("one"); act("maximize-column"); rest(0.6)
    was, less = places(), elsewhere()
    for t in ("one", "two", "four"): focus(t); rest(0.6); toggle(); alone(t); toggle(); until("out of it", lambda: not deep()); rest(0.6)
    focus("one"); rest(0.5)
    if places() != was: raise Wrong(f"was {was}, is {places()}")
    if (n := elsewhere()) != less: raise Wrong(f"with less room they were {less}, now {n}")
    act("maximize-column"); rest(0.6)
    share = (screen()[0] - 10) * .4 - 10 # of what the gaps of 10 leave
    if abs(large("one")[0] - share) > 1: raise Wrong(f"under maximize-column it is {large('one')} and not 40%, which is {share:.0f}")
def edges():
    "a strip that ends just before the edge of the screen, and one beyond it"
    order(); focus("two"); act("set-column-width", "57%"); rest(0.6); there_and_back("two"); act("set-column-width", "56%"); rest(0.6); there_and_back("two")
    focus("four"); act("set-column-width", "100%"); act("set-column-width", "-3%"); rest(0.6); there_and_back("four")
def twice():
    "in and out five times in a row"
    order(); b = now()
    for _ in range(5): toggle(); rest(0.35); toggle(); rest(0.35)
    still(b, "after")
def shared():
    "a window that shares its column, with its own height" if niri else "a window in a group of tabs"
    order()
    if niri: focus("five"); act("set-window-height", 300); rest(0.5); there_and_back("five"); focus("three"); there_and_back("three")
    else:
        focus("two"); act("hl.dsp.group.toggle()"); focus("three"); act('hl.dsp.window.move({ into_group = "l" })'); act('hl.dsp.window.move({ into_group = "r" })'); rest(1)
        there_and_back("three")
def tabs():
    "a column that already shows its windows as tabs"
    order(); focus("five"); act("toggle-column-tabbed-display"); rest(0.6); there_and_back("five")
def weights():
    "three in a column, each as high as it was made"
    for t in ("one", "two", "three", "four"): pane(t)
    for _ in range(2): act("consume-or-expel-window-left"); rest(0.2)
    act("set-window-height", 200); focus("two"); act("set-window-height", 450); rest(0.6)
    there_and_back("two"); focus("four"); there_and_back("four")
def floats():
    "with floating windows, one over the other"
    order(); put_above(); focus("two"); there_and_back("two"); focus("seven"); there_and_back("seven")
def put_above():
    for t, x, y, w, h in (("six", 700, 333, 500, 400), ("seven", 900, 500, 300, 300)):
        pane(t)
        if niri:
            i = of(t); act("move-window-to-floating", "--id", i); act("set-window-width", "--id", i, w); act("set-window-height", "--id", i, h); act("move-floating-window", "--id", i, "-x", x, "-y", y)
        else:
            sw, sh = screen(); a = f'window = "address:{of(t)}"'
            act(f"hl.dsp.window.float({{ {a} }})"); act(f"hl.dsp.window.resize({{ x = {w * sw // 1600}, y = {h * sh // 1000}, {a} }})"); act(f"hl.dsp.window.move({{ x = {x * sw // 1600}, y = {y * sh // 1000}, {a} }})")
        rest(0.4)
def whole():
    "a fullscreen window"
    order(); act("fullscreen-window") if niri else act('hl.dsp.window.fullscreen({ mode = "fullscreen" })'); rest(1); there_and_back("two")
def maximised():
    "a maximised window, each way there is"
    order(); act("maximize-column") if niri else act('hl.dsp.window.fullscreen({ mode = "maximized" })'); rest(1); there_and_back("two")
    if niri: act("maximize-column"); rest(0.5); act("maximize-window-to-edges"); rest(1); there_and_back("two")
def single():
    "the only window there is"
    pane("one"); rest(0.5); there_and_back("one")
def nothing():
    "an empty workspace, and a window that opens there"
    toggle(); until("the island knows", deep); pane("one"); alone("one"); toggle(); until("the island is out of it", lambda: not deep()); rest(0.5)
    if large("one") == middle(): raise Wrong("it is still as large as in the middle")
def closes():
    "the window in the middle closes and the next takes its place; then another gets the focus"
    order(); b = now(); toggle(); alone("two"); close("two"); n = until("another has the keyboard", front); alone(n)
    focus("four" if n != "four" else "one"); alone("four" if n != "four" else "one"); toggle()
    until("the island is out of it", lambda: not deep()); rest(0.5); a = places()
    for t in a:
        if a[t]["size"][0] != b[0][t]["size"][0] and niri: raise Wrong(f"{t} was {b[0][t]}, is {a[t]}")
def gone_to():
    "another window gets the focus and takes its place, and back; afterwards all is as before"
    order(); b = now(); toggle(); alone("two"); focus("three"); alone("three"); focus("one"); alone("one"); focus("two"); alone("two"); toggle(); still(b, "after")
def opens():
    "a new window takes its place and closes again; afterwards all is as before"
    order(); b = now(); toggle(); alone("two"); pane("six"); alone("six"); close("six"); until("two is back", lambda: front()); focus("two"); alone("two"); toggle(); still(b, "after")
def spaces():
    "another workspace is unchanged, and this one is still in deep focus on coming back"
    order(); go(2); pane("six"); pane("seven"); two = {t: p for t, p in places().items() if t in ("six", "seven")}; go(1); until("back", lambda: front() == "two")
    b = now(); toggle(); alone("two"); go(2); until("the island shows the other", lambda: not deep()); rest(0.6)
    if {t: {k: v for k, v in p.items()} for t, p in places().items() if t in two} != two: raise Wrong(f"the other workspace has changed: {places()}, before {two}")
    go(1); until("back", lambda: front() == "two"); alone("two"); toggle(); still(b, "after")
def unnamed():
    "a workspace without a name"
    go(6); pane("one"); pane("two"); pane("three"); act("focus-column-left"); until("two", lambda: front() == "two"); b = now(); toggle(); alone("two"); toggle(); still(b, "after")
    if any(str(n).startswith("deep") for n in names().values()): raise Wrong(f"a workspace still has watari's name: {names()}")
def question():
    "a dialog of the window comes over it, and one that was already open stays there"
    order(); act("focus-column-first") if niri else None; qml = os.path.join(os.path.dirname(os.path.abspath(__file__)), "w-focus.qml")
    ask_ = lambda what: until(f"ask {what}", lambda: subprocess.run(["qs", "ipc", "-p", qml, "call", "ask", what], capture_output=True).returncode == 0)
    p = subprocess.Popen(["qs", "-p", qml], env={**os.environ, "QT_QUICK_BACKEND": "software"}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    try:
        until("six is open", lambda: front() == "six", 10); rest(1); b = now()
        toggle(); alone("six"); ask_("open"); until("ask has the keyboard", lambda: front() == "ask"); alone("six", over=["ask"])
        ask_("close"); until("six again", lambda: front() == "six"); alone("six"); toggle(); still(b, "after")
        ask_("open"); until("ask has the keyboard", lambda: front() == "ask"); focus("six"); rest(0.5); there_and_back("six", over=["ask"])
    finally: p.kill(); until("they are gone", lambda: "six" not in raw())
def screens():
    "a second screen changes nothing, and the workspace can move there and back"
    order(); was = now(); toggle(); alone("two"); run("hyprctl", "output", "create", "headless", "B2"); rest(2)
    try:
        until("two is where it was", lambda: raw()["two"]["fullscreen"] == 1); first = next(m["name"] for m in ask("monitors") if m["name"] != "B2")
        other = next(m for m in ask("monitors") if m["name"] == "B2"); free = [other["width"] / other["scale"], other["height"] / other["scale"]]
        act('hl.dsp.workspace.move({ workspace = "1", monitor = "B2" })')
        until("it is in the middle of the other screen", lambda: all(abs(a - 0.8 * f) <= 1.5 for a, f in zip(large("two"), free)), 8)
        act(f'hl.dsp.workspace.move({{ workspace = "1", monitor = "{first}" }})'); rest(1)
    finally: run("hyprctl", "output", "remove", "B2")
    rest(1); go(1); focus("two"); alone("two"); toggle(); still(was, "after")
def sizes():
    "other sizes in deep focus, from the smallest to the whole screen"
    order(); b = now(); toggle(); alone("two")
    for s in (60, 40, 100, 70): run("watari", "focus", "size", str(s)); alone("two", s)
    run("watari", "focus", "reset"); alone("two"); toggle(); still(b, "after")
def anew():
    "the bridge and the island restart in deep focus"
    order(); put_above(); focus("two"); b = now(); toggle(); alone("two")
    send("watari bridge"); send(ISLAND)
    until("the bridge is back", lambda: subprocess.run(["watari", "focus", "size", "80"], capture_output=True).returncode == 0 and deep(), 10); rest(2.5)
    alone("two"); toggle(); still(b, "after")
def looks():
    "another theme in deep focus, and back"
    was = open(state + "/xw/theme").read().strip(); order(); b = now(); toggle(); alone("two")
    run("watari", "theme", "ukiyo-light" if was != "ukiyo-light" else "dark"); rest(2.5); alone("two"); picture("light"); run("watari", "theme", was); rest(2.5); alone("two"); toggle(); still(b, "after")
def reread():
    "the desktop reloads its settings in deep focus"
    order(); b = now(); toggle(); alone("two"); run("watari", "reload"); rest(1.5); alone("two"); focus("three"); alone("three"); focus("two"); alone("two"); toggle(); still(b, "after")
def sent():
    "the window in the middle and a floating one are sent to another workspace: there they are ordinary windows"
    order(); put_above(); focus("two"); toggle(); alone("two"); other = lambda t: place(raw()[t])
    for t in ("two", "seven"):
        act("move-window-to-workspace", "--window-id", of(t), "--focus", "false", "two") if niri else act(f'hl.dsp.window.move({{ workspace = 2, window = "address:{of(t)}", follow = false }})')
        until(f"{t} is there", lambda: other(t)["ws"] in (2, "two"))
        until(f"{t} is an ordinary window there", lambda: other(t)["floats"] == (t == "seven") and (niri or other(t)["full"] == 0) and large(t) != middle())
    n = until("another has the keyboard", front); alone(n); toggle(); until("out of it", lambda: not deep())
def mates():
    "three in a column, and the one in the middle closes: no tabs are left"
    for t in ("one", "two", "three", "four"): pane(t)
    act("focus-column-first"); act("consume-window-into-column"); act("consume-window-into-column"); rest(0.6); focus("two"); toggle(); alone("two"); close("two")
    n = until("another has the keyboard", front); alone(n); toggle(); until("out of it", lambda: not deep())
    until("one stands above the other", lambda: large("one")[1] + large("three")[1] <= screen()[1])
def empty():
    "an unnamed workspace that is empty when it is left goes, as usual"
    go(6); pane("one"); toggle(); alone("one"); close("one"); go(1)
    until("no workspace has watari's name", lambda: not any(str(n).startswith("deep") for n in names().values()))
def stale():
    "a layout that a power cut left behind"
    order(); was = places(); path = os.environ["HOME"] + "/.config/niri/deep.kdl"
    open(path, "w").write('workspace "one" {\n    layout {\n        gaps 200\n    }\n}\n'); act("load-config-file")
    until("it is gone", lambda: not os.path.exists(path)); until("all is as before", lambda: places() == was)
def crash():
    "the bridge ends on the way in, and on the way out"
    order(); was = places()
    for out_ in (False, True):
        # Watari waits longer each time before it restarts what keeps ending, half a minute at the seventh time in a row
        # (parts.rs, pause). The count starts again once the bridge has run for a while, so wait for that.
        until("the bridge has lived for a while", lambda: any(age(p) > 14 for p in own("watari bridge")), 15)
        for wait in (0.03, 0.08, 0.15, 0.3):
            if out_: toggle(); alone("two")
            p = subprocess.Popen(["watari", "focus", "toggle"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(wait); send("watari bridge", signal.SIGKILL, ok=False); p.wait(60)
            until("the bridge is back", lambda: subprocess.run(["watari", "focus", "out"], capture_output=True).returncode == 0, 10); until("out of it", lambda: not deep())
            try: until("all is as before", lambda: places() == was)
            except Wrong: raise Wrong(f"ended {wait} s on the way {'out' if out_ else 'in'}: was {was}, is {places()}")
            if niri and os.path.exists(os.environ["HOME"] + "/.config/niri/deep.kdl"): raise Wrong("watari's layout is left")
def reread_empty():
    "the settings are reloaded on an empty workspace, and then a window opens"
    toggle(); until("the island knows", deep); run("watari", "reload"); rest(1.5); pane("one"); alone("one"); toggle(); until("out of it", lambda: not deep())
def dead():
    "watari and the island are gone: the desktop's own keys still find every window"
    order(); put_above(); focus("two"); toggle(); alone("two"); send("watari parts", signal.SIGSTOP); send("watari bridge"); send(ISLAND); rest(1)
    if niri:
        seen = set(); act("focus-column-first")
        for _ in range(12):
            rest(0.5); act("focus-window-top"); rest(0.2); seen.add(front()); act("focus-window-bottom"); rest(0.2); seen.add(front()); act("focus-column-right")
    else:
        act('hl.dsp.window.fullscreen({ mode = "maximized" })'); rest(2); seen = set(hues(picture("dead"), (0, 0, 100, 100)))
    send("watari parts", signal.SIGCONT)
    if len(seen & set(COLOURS)) < 7: raise Wrong(f"only {seen} are to be found")
    until("the bridge is back", lambda: subprocess.run(["watari", "focus", "out"], capture_output=True).returncode == 0, 10); until("out of it", lambda: not deep())
def keys():
    "the keys themselves, and the dock's sliders by the pointer"
    order(); b = now(); press("super+ctrl+f"); alone("two"); press("super+ctrl+equal"); alone("two", 85); press("super+ctrl+minus"); alone("two")
    press("super+ctrl+shift+f"); until("the sliders are there", lambda: run("qs", "ipc", "-c", "island", "call", "island", "panel").strip() == "adjust"); press("esc")
    press("super+ctrl+f"); still(b, "after")
def press(k):
    codes = {"super": 125, "ctrl": 29, "shift": 42, "f": 33, "equal": 13, "minus": 12, "esc": 1}; all_ = [codes[c] for c in k.split("+")]
    kin(*(f"d {c}" for c in all_), "s 60", *(f"u {c}" for c in reversed(all_)), "s 60")
def kin(*lines): open(os.environ["KIN"], "w").write("".join(l + "\n" for l in lines))

ONLY_NIRI = {"unasked", "shares", "edges", "tabs", "weights", "unnamed", "mates", "empty", "stale"}
# niri in a window has one screen and no more.
ONLY_HYPRLAND = {"screens"}
CASES = [plain, unasked, shares, edges, twice, shared, tabs, weights, floats, whole, maximised, single, nothing, closes, gone_to, opens, question, spaces, unnamed, screens, sizes, anew, reread, reread_empty, sent, mates, empty, stale, crash, looks, dead] + ([keys] if os.environ.get("KIN") else [])
if __name__ == "__main__":
    wrong = 0
    todo = [c for c in CASES if c.__name__ not in (ONLY_HYPRLAND if niri else ONLY_NIRI)]
    if asked and "/" in asked[0]: at, of_ = map(int, asked[0].split("/")); todo = todo[at - 1::of_]
    elif asked: todo = [c for c in todo if c.__name__ in asked]
    for c in todo:
        case = c.__name__
        begun = time.time()
        try:
            clear(); c(); print(f"ok: {'niri' if niri else 'Hyprland'}: {c.__doc__ or case} ({time.time() - begun:.0f} s)", flush=True)
        except (Wrong, subprocess.SubprocessError, OSError) as e:
            wrong = 1; print(f"FAILED: {'niri' if niri else 'Hyprland'}: {case}: {e}", flush=True)
            try: picture(f"{case}-failed"); print(json.dumps(places()), open(f"{run_dir}/watari/focus-{display}").read() if os.path.exists(f"{run_dir}/watari/focus-{display}") else "", flush=True)
            except Exception: pass
    try: clear()
    except Exception: pass
    sys.exit(wrong)
