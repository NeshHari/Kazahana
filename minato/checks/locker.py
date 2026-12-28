"""A lock program that does what it is told and prints the events it gets:

    locker.py COLOUR             locks, or takes over, with that colour on every screen
    locker.py COLOUR blank       has a surface on every screen and draws nothing until it reads `draw`
    locker.py COLOUR bare        has not even a surface until it reads `draw`
    locker.py COLOUR takes       locks and opens at once, whatever it is told

It reads `draw` and `open` from what comes in. For keys it prints on which of its screens they came."""
import random, select, sys
from wild import Client, Gone, H, W

colour, how = 0xFF000000 | int(sys.argv[1], 16), (sys.argv[2:] or ["draws"])[0]
say = lambda *words: print(*words, flush=True)
c = Client(random.Random(1))
manager = c.bind("ext_session_lock_manager_v1")
c.call(c.bind("wl_seat"), "get_keyboard")
screens, on = {}, [None]  # a screen's global: its surface and lock surface; the screen in use
lock = c.call(manager, "lock")


def cover():
    for name, iface, version in [n for n in c.names if n[1] == "wl_output" and n[0] not in screens]:
        s = c.surface()
        screens[name] = s, c.call(lock, "get_lock_surface", surface=s, output=c.call(c.reg, "bind", name=name, interface=iface, version=version))


def draw():
    c.flush()
    c.listen(0.5)
    for s, face in screens.values():
        c.call(s, "attach", buffer=c.plain(*c.sizes.get(face, (W, H)), colour), x=0, y=0)
        c.call(s, "damage", x=0, y=0, width=1 << 20, height=1 << 20)
        c.call(s, "commit")


def entered(_, serial, surface, keys):
    on[0] = next((n for n, (s, _) in enumerate(screens.values(), 1) if s == surface), "?")


def key(_, serial, time, code, state):
    if state:
        say("key", code, "on", on[0])


c.hooks["ext_session_lock_v1", "locked"] = lambda *_: say("locked")
c.hooks["ext_session_lock_v1", "finished"] = lambda *_: (say("refused"), sys.exit(3))
c.hooks["wl_keyboard", "enter"], c.hooks["wl_keyboard", "key"] = entered, key
if how != "bare":
    cover()
if how == "draws":
    draw()
if how == "blank" and c.roundtrip():
    say("there")
try:
    if how == "takes":
        c.roundtrip()
        c.call(lock, "unlock_and_destroy")
        c.roundtrip()
        say("opened")
        sys.exit()
    ears = [sys.stdin]
    while True:
        c.flush()
        if sys.stdin in select.select([c.s, *ears], [], [], 0.2)[0]:
            word = sys.stdin.readline()
            if not word:
                ears.clear()
            elif word.strip() == "draw":
                cover()
                draw()
            elif word.strip() == "open":
                c.call(lock, "unlock_and_destroy")
                c.roundtrip()
                sys.exit()
        c.listen(0.02)
except Gone:
    say("thrown out")
