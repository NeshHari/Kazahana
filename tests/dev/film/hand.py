"""The hand that plays the desktop: hand.py PLAY SIZE CLOCK [before] [LOG] writes vinput's lines (tests/dev/nix/vinput), which are
real key and pointer events, each at its moment by the film's clock. plays.py says what a play is.
hand.py check PLAY says of a play all that a hand cannot do as it is written there (test_hand.py).

It is a hand and not a machine, and the same one each time: the pointer goes in a bow, quick and then soft, a little
too far and back; keys go down one after the other and stay down as long as a finger does; letters come unevenly.
"""
import math, mmap, os, random, struct, subprocess, sys, tempfile, threading, time
import plays

KEYS = dict(zip("1234567890-=", range(2, 14)))
KEYS |= dict(zip("qwertyuiop[]", range(16, 28))) | dict(zip("asdfghjkl;'`", range(30, 42))) | dict(zip("\\zxcvbnm,./", range(43, 54)))
KEYS |= {"volup": 115, "voldown": 114, "brightup": 225, "brightdown": 224, "play": 164, "esc": 1, "back": 14, "tab": 15, "enter": 28, "ctrl": 29, "caps": 58, "shift": 42, "alt": 56, "space": 57, "up": 103, "left": 105,
         "right": 106, "down": 108, "home": 102, "end": 107, "pageup": 104, "pagedown": 109, "delete": 111, "print": 99, "super": 125}
LATE = 0.025  # a key that is this much later than the play says is no longer on its beat
UPPER = {b: a for a, b in zip("1234567890-=[];'`\\,./", "!@#$%^&*()_+{}:\"~|<>?")}


MOVES = ("at", "move", "throw", "sweep", "circle", "greet")


def letter(c):
    if c == " ": return [57], False
    if c in KEYS: return [KEYS[c]], False
    if c in UPPER: return [KEYS[UPPER[c]]], True
    if c.isalpha() and c.lower() in KEYS: return [KEYS[c.lower()]], True
    raise SystemExit(f"hand: no key for {c!r}")


def way(x, y, a, b, long, thrown, chance):
    """Where the pointer is, 125 times a second."""
    far = math.hypot(a - x, b - y); n = max(1, round(long * 125))
    if far < 1: return [(a, b)] * n
    bow = far * chance.uniform(0.03, 0.09) * chance.choice((-1, 1)); past = 0 if thrown or far < 90 else min(11, far * 0.013)
    ux, uy = (a - x) / far, (b - y) / far; out = []
    for i in range(1, n + 1):
        p = i / n
        if thrown: q = p * p * (1.6 - 0.6 * p); r = 0
        else:
            p1 = min(1, p / 0.84); q = p1 ** 3 * (p1 * (6 * p1 - 15) + 10); q = 0.35 * (1 - (1 - p1) ** 3) + 0.65 * q  # early quick, late soft
            back = max(0, (p - 0.84) / 0.16); r = past * (q ** 6) * (1 - back * back * (3 - 2 * back))
        side = math.sin(math.pi * q) * bow * (1 - 0.35 * q)
        out.append((x + (a - x) * q + ux * r - uy * side, y + (b - y) * q + uy * r + ux * side))
    return out


def bend(x, y, u, v, a, b, long):
    """Where the pointer is on its way round a corner: straight for (u, v), and from there to (a, b). 125 times a second."""
    n = max(1, round(long * 125)); out = []
    for i in range(1, n + 1):
        q = i / n; q = q * q * (3 - 2 * q); p = 1 - q
        out.append(tuple(p ** 3 * s + 3 * p * q * c + q ** 3 * e for s, c, e in ((x, u, a), (y, v, b))))
    return out


def ring(x, y, cx, cy, w, h, long, chance):
    """A loose ring in the air around something, as one shows it to somebody: from where the pointer is into it without a corner, once
    and a third around, no turn quite like the one before, and slower at the end. 125 times a second."""
    n = max(1, round(long * 125)); side = chance.choice((-1, 1)); lean = chance.uniform(-0.09, 0.09); out = []
    begun = math.atan2((y - cy) / h, (x - cx) / w)
    for i in range(1, n + 1):
        p = i / n; q = 0.55 * p + 0.45 * p * p * (3 - 2 * p); b = min(1, p / 0.34); b = b * b * (3 - 2 * b)
        a = begun + side * 2 * math.pi * 1.36 * q; r = 1.05 - 0.13 * q
        u, v = w / 2 * r * math.cos(a), h / 2 * r * math.sin(a)
        out.append((x + (cx + u - lean * v - x) * b, y + (cy + v + lean * u - y) * b))
    return out


def run(command, where, said=sys.stderr, **how):
    """Does it beside the play. One that fails is told with its line: a scene without its props is otherwise only seen in the film."""
    err = tempfile.TemporaryFile("w+")  # not a pipe: wl-copy leaves somebody behind who holds on to it
    one = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=err, start_new_session=True, **how)
    def wait():
        if code := one.wait(): err.seek(0); failed.append(where); print(f"hand: this failed with {code}: {where}: {err.read().strip()[-300:]}", file=said, flush=True)
    threading.Thread(target=wait, daemon=True).start()
failed = []


def play(text, wide, high, wrong=None):
    """The lines for vinput, each with its moment in ms. All that is not as the play says goes into the list `wrong`. Without one, a key
    in the middle of a word is an error, and all else is played as well as it can be."""
    out, x, y = [], wide / 2, high / 2; chance = random.Random(7); written, word, free, there = 0.0, "", 0.0, 0.0; lost = False  # where the pointer is, is known only while it is played
    def add(t, line): out.append((round(t * 1000), len(out), line))
    for t, what, rest, note in plays.read(text):
        # Letters come unevenly, so where a word ends is not in the play: what is pressed before that would fall into it.
        if what in ("key", "type", "hold", "reach") and t < written:
            says = f"hand: at {t:.2f} s {what} {rest!r} comes {written - t:.2f} s before {word!r} is written"
            if wrong is None: raise SystemExit(says)
            wrong.append(says)
        # And no letter while a finger is still on the keys before: "V" after ctrl+v would be ctrl+shift+v, and missing.
        if what in ("key", "type", "reach"):
            if wrong is not None and free - t > LATE: wrong.append(f"hand: at {t:.2f} s {what} {rest!r} comes {free - t:.2f} s before the fingers are off the keys")
            t = max(t, free)
        if wrong is not None and note != "meanwhile":
            # One hand writes, and nobody reads a line while the pointer runs about.
            if what in MOVES + ("press", "wheel") and t < written: wrong.append(f"hand: at {t:.2f} s {what} {rest!r} comes {written - t:.2f} s before {word!r} is written")
            if what in MOVES + ("press",) and there - t > LATE: wrong.append(f"hand: at {t:.2f} s {what} {rest!r} comes {there - t:.2f} s before the pointer is there")
        if what in MOVES: w = rest.split(); there = t + (float(w[-1]) if len(w) > (1 if rest[0] == "@" else 4 if what in ("sweep", "circle", "greet") else 2) else 0)
        if what in ("at", "move", "throw"):
            if rest[0] == "@": add(t, "aim " + rest[1:]); lost = True; continue
            if lost: add(t, "go " + rest); w = rest.split(); x, y = plays.place(w[0], wide), plays.place(w[1], high); lost = False; continue
            w = rest.split(); a, b = plays.place(w[0], wide), plays.place(w[1], high); long = float(w[2]) if len(w) > 2 else 0
            if not long: add(t, f"m {round(a)} {round(b)} {wide} {high}")
            else:
                for i, (px, py) in enumerate(way(x, y, a, b, long, what == "throw", chance)): add(t + long * (i + 1) / max(1, round(long * 125)), f"m {round(px)} {round(py)} {wide} {high}")
            x, y = a, b
        elif what == "sweep":
            w = rest.split(); long = float(w[4]); way_ = bend(x, y, *(plays.place(w[i], (wide, high)[i % 2]) for i in range(4)), long)
            for i, (px, py) in enumerate(way_): add(t + long * (i + 1) / len(way_), f"m {round(px)} {round(py)} {wide} {high}")
            x, y = way_[-1]
        elif what == "greet": add(t, "greet " + rest); lost = True
        elif what == "circle":
            if lost: add(t, "ring " + rest); continue
            w = rest.split(); long = float(w[4]); way_ = ring(x, y, plays.place(w[0], wide), plays.place(w[1], high), plays.place(w[2], wide), plays.place(w[3], high), long, random.Random(round(t * 1000)))  # by a chance of its own, so that a new ring moves no letter
            for i, (px, py) in enumerate(way_): add(t + long * (i + 1) / len(way_), f"m {round(px)} {round(py)} {wide} {high}")
            x, y = way_[-1]
        elif what == "key":
            codes, u = [KEYS[k] for k in rest.split("+")], t
            for c in codes: add(u, f"d {c}"); u += chance.uniform(0.012, 0.03)
            u = max(u, t) + chance.uniform(0.07, 0.11)
            for c in reversed(codes): add(u, f"u {c}"); free = u + 0.012; u += chance.uniform(0.008, 0.025)
        elif what == "press": add(t, f"b {plays.BUTTONS[rest]} 1")
        elif what == "let" and rest in plays.BUTTONS: add(t, f"b {plays.BUTTONS[rest]} 0")
        elif what in ("hold", "let"): add(t, f"{'d' if what == 'hold' else 'u'} {KEYS[rest]}")
        elif what == "type":
            # "words⏎": and Enter, as soon as they are written. "␣words": a space first, which a play cannot begin with.
            # The hand is at the seconds that the play gives, however short they are, and no letter is down with the one after it.
            gap, enter = float(note or 0.06), rest.endswith("⏎")
            for c in rest.removesuffix("⏎").replace("␣", " "):
                codes, up = letter(c)
                step = gap * chance.uniform(0.7, 1.35) * (1.5 if c == " " else 1)
                if up: add(t, "d 42")
                add(t + 0.15 * min(step, 0.04), f"d {codes[0]}"); add(t + 0.8 * min(step, 0.0425), f"u {codes[0]}")
                if up: add(t + 0.95 * min(step, 0.042), "u 42")
                t += step
            if enter: t += 0.05; add(t, "d 28"); add(t + 0.07, "u 28"); t += 0.09
            written, word = t + 0.02, rest
        elif what == "wheel":
            for _ in range(abs(int(rest))): add(t, f"w 0 {1 if int(rest) > 0 else -1}"); t += 0.07
        elif what == "mark": add(t, f"t {rest}")
        elif what == "sound": add(t, f"t ~{rest}")
        elif what == "run": add(t, "run " + rest)
        elif what in ("seek", "await", "resume"): add(t, f"{what} {rest}".strip())
        elif what == "reach":
            app, keys = rest.split(); add(t, f"reach {app} " + " ".join(str(KEYS[k]) for k in keys.split("+"))); free = t + 0.25
        # From here on its chance is where the play says, whatever was put in before: so a new scene moves no letter of the next.
        elif what == "chance": chance.seed(7); chance.getrandbits(32 * int(rest) or 1)
        elif what in ("say", "wall"): pass
        elif what == "end": add(t, "t end")
        else: raise SystemExit(f"hand: what is {what!r}?")
    return sorted(out)


if __name__ == "__main__":
    # "check PLAY": says at once whether the hand can play it, before a film is made of it
    if sys.argv[1] == "check":
        wrong = []
        for half in plays.halves(sys.argv[2]): play(half, 2560, 1440, wrong)
        if wrong: raise SystemExit("\n".join(wrong))
        print("ok: the hand can play it"); sys.exit()
    file, size, clockfile = sys.argv[1:4]
    lines = play(open(file).read(), *map(int, size.split("x")))
    # By the clock and not by the line before: vinput waits for the compositor after each, and that adds up.
    with open(clockfile, "rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as clock:
        def film():
            _, real0, film0, rate, _ = struct.unpack_from("=qqqdq", clock)
            return (film0 + (time.clock_gettime_ns(time.CLOCK_MONOTONIC) - real0) * rate) / 1e6, rate
        begun = film()[0]
        for ms, _, line in lines:
            while True:
                now, rate = film(); left = begun + ms - now
                if left <= 0: break
                time.sleep(min(left / rate / 1000, 0.5))
            if line.startswith("run "): run([os.environ["DESK"], "run", "env", "LD_PRELOAD=" + os.environ["SLOW_SO"], *os.environ["DRAWN"].split(), "sh", "-c", line[4:]], plays.where(file, line)); continue
            # Whoever listens in the film hears the song from this moment on, at this second of it.
            # Somebody reads that file again and again, so it is never there half written.
            if line.startswith("t ~song:"):
                at = os.path.join(os.path.dirname(clockfile), "song.at")
                with open(at + ".new", "w") as f: f.write(f"{film()[0]} {line[8:]}")
                os.replace(at + ".new", at)
            print(line, flush=True)
