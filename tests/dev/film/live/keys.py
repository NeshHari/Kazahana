#!/usr/bin/env python3
"""The keycaster of a take: Seekey, in the accent that is on and the font of the theme, and in the new accent as soon as it changes.
While film-label says "up", because the dock of deep focus is below, it stands as much higher as the label does (seekey-row.patch).
It is a part of the desktop meanwhile (~/.config/watari/parts, "stage" writes that), because Seekey asks the system whose session it is in.

Seekey reads every key. It stops where the system says that the session is locked. That is not all there is to rely on: it is there
only while play.py plays: that writes its number down, and as soon as there is no such process any more, or the real lock is on
the screen, Seekey is ended."""
import json, os, signal, subprocess, time
here = os.path.dirname(os.path.abspath(__file__)); mine = os.path.expanduser("~/film"); state = os.path.expanduser("~/.local/state/xw/theme")
themes = os.path.expanduser("~/.config/quickshell/island/themes"); palette, config = mine + "/seekey-colours.json", mine + "/seekey.ini"
take = os.environ["XDG_RUNTIME_DIR"] + "/film-take"; label = os.environ["XDG_RUNTIME_DIR"] + "/film-label"  # there: "Live demo" is on the screen (label.qml)
def data(name): return json.load(open(f"{themes}/{name}.json"))
def theme():
    try: return open(state).read().strip() or "dark"
    except OSError: return "dark"
def playing():
    try: return b"play.py" in open(f"/proc/{int(open(take).read())}/cmdline", "rb").read()
    except (OSError, ValueError): return False
def raised():
    try: return open(label).read().strip() == "up"
    except OSError: return False
def locked(): return subprocess.run(["pgrep", "-f", "island/[l]ock.qml"], stdout=subprocess.DEVNULL).returncode == 0
def accent():
    """Its name, its colour, what is written on it, and its companion: watari keeps them in the first line."""
    try: a = open(os.path.dirname(state) + "/accent").readline().split()
    except OSError: a = []
    return a if len(a) == 4 else None
def own():
    """The theme's own accent, out of its file, until watari has written one. A new theme needs nothing here."""
    d = data(theme()); i = d["accents"].index(d["accent"])
    return [d["accentNames"][i], d["accent"], d["roles"]["ground"], d["companionMarks"][i]]
def paint(a):
    with open(palette + ".new", "w") as f: json.dump({"colors": {"primary": a[1], "on_primary": a[2], "secondary": a[3]}}, f)
    os.replace(palette + ".new", palette)  # Seekey looks at it by itself
def join_session():
    """Seekey reads keys only for a program that the system counts to the login at the screen. The desktop has a scope of its own beside
    it (watari, first.rs), so this one process, and Seekey after it, goes back into the login's."""
    session = subprocess.run(["loginctl", "show-user", str(os.getuid()), "-p", "Display", "--value"], capture_output=True, text=True).stdout.strip()
    group = f"/sys/fs/cgroup/user.slice/user-{os.getuid()}.slice/session-{session}.scope/cgroup.procs"  # systemd itself moves nobody into a session
    subprocess.run(["sudo", "-n", "tee", group], input=str(os.getpid()), text=True, check=True, stdout=subprocess.DEVNULL)
join_session()
seekey, sign, was, high, turn, shut = None, None, None, False, 0, locked()
try:
    while True:
        time.sleep(0.008)
        a = accent()  # it turns with the windows, so this is looked at far more often than the rest
        if seekey and a and a != was: was = a; paint(a)
        if seekey and seekey.poll() is None and raised() != high: high = not high; seekey.send_signal(signal.SIGUSR1 if high else signal.SIGUSR2)
        turn += 1
        if turn % 12: continue
        if turn % 36 == 0: shut = locked()
        wanted = playing() and os.path.exists(label)
        if wanted and not (sign and sign.poll() is None): sign = subprocess.Popen(["qs", "-p", here + "/label.qml", "--no-color"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        elif sign and not wanted: sign.terminate(); sign.wait(); sign = None
        if shut or not playing():
            if seekey: seekey.terminate(); seekey.wait(); seekey, high = None, False
            continue
        a = accent() or was or own()
        if a != was: was = a; paint(a)
        if not seekey:
            now = theme(); font = (data(now).get("fonts") or data(data(now).get("pair", now)).get("fonts") or {}).get("text", "inherit")
            with open(config, "w") as f: f.write(open(here + "/seekey.ini").read().replace("[style]\n", f"[style]\nfont-family={font}\n"))
            seekey = subprocess.Popen([mine + "/seekey/Seekey-0.3.3/seekey", "--config", config, "--matugen", palette], stdout=open(mine + "/seekey.log", "w"), stderr=subprocess.STDOUT)
finally:
    for p in (seekey, sign):
        if p: p.terminate()
