"""What a dock or `wlrctl toplevel` does, by zwlr_foreign_toplevel_manager_v1: dock.py [VERSION]

It prints a line for every `done`: TITLE APP_ID [STATES] on N screens, `child of TITLE` if it is one;
`closed TITLE`; and `heard`, once Minato has read what a line on its input asked for. Such a line is
an action and the title of the window it is for:
maximize, unmaximize, minimize, unminimize, activate, close, fullscreen, unfullscreen."""
import struct, sys, threading
from wire import Wire

version = int(sys.argv[1]) if len(sys.argv) > 1 else 3
w = Wire(wait=None)
say = lambda *a: print(*a, flush=True)
# binds every output, not only the last
registry = w.new()
w.send(1, 1, registry)
seat = w.bind("wl_seat", 1)
manager = w.bind("zwlr_foreign_toplevel_manager_v1", version)
lock, windows, asked, names = threading.Lock(), {}, set(), ["maximized", "minimized", "activated", "fullscreen"]
WORDS = {"maximize": 0, "unmaximize": 1, "minimize": 2, "unminimize": 3, "activate": 4, "close": 5, "fullscreen": 8, "unfullscreen": 9}


def orders():
    for line in sys.stdin:
        word, title = line.split()
        with lock:
            for h, about in windows.items():
                if about["title"] == title:
                    w.send(h, WORDS[word], *([seat] if word == "activate" else [0] if word == "fullscreen" else []))
            asked.add(w.new())
            w.send(1, 0, w.last)


def text(b):
    return b[4 : 3 + struct.unpack_from("<I", b)[0]].decode()


threading.Thread(target=orders, daemon=True).start()
for obj, op, b in w.events():
    n = struct.unpack(f"<{len(b) // 4}I", b[: len(b) // 4 * 4])
    with lock:
        if obj == registry and op == 0 and text(b[4:]) == "wl_output":
            w.send(registry, 0, n[0], b"wl_output", 1, w.new())
        elif obj == manager and op == 0:
            windows[n[0]] = {"title": "", "app": "", "states": [], "on": set(), "parent": 0}
        elif obj == manager:
            say("finished")
        elif obj in windows:
            a = windows[obj]
            if op == 0: a["title"] = text(b)
            elif op == 1: a["app"] = text(b)
            elif op == 2: a["on"].add(n[0])
            elif op == 3: a["on"].discard(n[0])
            elif op == 4: a["states"] = [names[s] for s in n[1:]]
            elif op == 5:
                child = [f"child of {windows[a['parent']]['title']}"] if a["parent"] else []
                say(a["title"], a["app"], f"[{' '.join(a['states'])}]", f"on {len(a['on'])}", *child)
            elif op == 6: say("closed", a["title"]); del windows[obj]
            elif op == 7: a["parent"] = n[0]
        elif obj in asked:
            asked.discard(obj)
            say("heard")
        elif obj == 1 and op == 0:
            sys.exit(f"error {b!r}")
