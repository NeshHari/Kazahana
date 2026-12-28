"""What is written into the picture, so that one sees that a hand is at it: notes.py PLAY OUT.ass W H LENGTH [SIGN]

All of it comes from the play that the hand plays, out of the same lines, so nothing is early, late or wrong:
- the keys on caps, low in the middle, that go down and come up with the finger, and beside them in a few words what they do
- "typing" while letters are typed into a field
- a ring that closes at each press of the pointer, stays while it is held, and opens as it is let go
- in the corner a dot and the time of the take, its tenths running
They wear the colours of the theme (Ukiyo by night and by day) and change with it, when super+ctrl+t is pressed.
"""
import sys
import hand, plays

file, out, wide, high, long = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), float(sys.argv[5])
sign = sys.argv[6] if len(sys.argv) > 6 else "one take"
u = high / 1080
NIGHT = dict(face="1B3547", edge="556E80", under="07131C", text="EBE3D2", soft="B9B1A2", mark="ECD386", plate="07131C", ring="F4EBD6")
DAY = dict(face="FAF6EE", edge="BBB3A8", under="A79E90", text="2B2830", soft="5B5660", mark="B3321F", plate="EFE8DA", ring="2B2830")
NAMES = {"super": "Super", "shift": "Shift", "ctrl": "Ctrl", "alt": "Alt", "enter": "Enter", "space": "Space", "tab": "Tab", "esc": "Esc", "left": "←", "right": "→", "up": "↑", "down": "↓", "home": "Home", "end": "End",
         "print": "Print", "delete": "Del", "back": "⌫", "volup": "Vol +", "voldown": "Vol −", "brightup": "Light +", "brightdown": "Light −", "play": "Play"}
AFTER = 0.95  # how long a note stays after the last finger is up

film = plays.halves(file)[1]; events = plays.read(film)
turns = [0.0] + [t + 0.12 for t, what, rest, _ in events if what == "key" and rest == "super+ctrl+t"]
def look(t): return DAY if sum(t >= x for x in turns[1:]) % 2 else NIGHT
bgr = lambda c: f"&H{c[4:6]}{c[2:4]}{c[0:2]}&"
stamp = lambda t: f"{int(t // 3600)}:{int(t // 60 % 60):02}:{max(t, 0) % 60:05.2f}"
lines = []
def say(layer, a, b, tags, words, style="k"):
    if b > a and a < long: lines.append((a, f"Dialogue: {layer},{stamp(a)},{stamp(min(b, long))},{style},,0,0,0,,{{{tags}}}{words}"))
def box(w, h, r):
    c = r * .45
    return (f"m {r:.1f} 0 l {w-r:.1f} 0 b {w-c:.1f} 0 {w:.1f} {c:.1f} {w:.1f} {r:.1f} l {w:.1f} {h-r:.1f} b {w:.1f} {h-c:.1f} {w-c:.1f} {h:.1f} {w-r:.1f} {h:.1f} "
            f"l {r:.1f} {h:.1f} b {c:.1f} {h:.1f} 0 {h-c:.1f} 0 {h-r:.1f} l 0 {r:.1f} b 0 {c:.1f} {c:.1f} 0 {r:.1f} 0")
def circle(r): k = r * .5523; return f"m 0 {-r:.1f} b {k:.1f} {-r:.1f} {r:.1f} {-k:.1f} {r:.1f} 0 b {r:.1f} {k:.1f} {k:.1f} {r:.1f} 0 {r:.1f} b {-k:.1f} {r:.1f} {-r:.1f} {k:.1f} {-r:.1f} 0 b {-r:.1f} {-k:.1f} {-k:.1f} {-r:.1f} 0 {-r:.1f}"
# How wide words are in M PLUS Rounded Bold, near enough to centre them.
def width(s, size): return .93 * size * sum(.30 if c in "il.,'|:; " else .42 if c in "frtj-" else .92 if c in "mwMW" else .70 if c.isupper() or c in "←→↑↓⌫+−" else .60 for c in s)

# --- The notes: what is down from when to when. The very moments are those that the hand gives out.
raw = hand.play(film, wide, high); codes = {v: k for k, v in hand.KEYS.items()}
notes, held, i = [], {}, 0
def ups(t, names):
    """When each of these keys goes down and up, from the hand's own lines."""
    r = []
    for n in names:
        c = hand.KEYS[n]; d = next((ms for ms, _, l in raw if l == f"d {c}" and ms >= round(t * 1000) - 1), t * 1000); up = next((ms for ms, _, l in raw if l == f"u {c}" and ms > d), d + 100)
        r.append([NAMES.get(n, n.upper()), d / 1000, up / 1000])
    return r
for t, what, rest, note in events:
    if what == "key" and note != "quiet": notes.append([t, ups(t, rest.split("+")), note])
    elif what == "hold": held[rest] = ups(t, [rest])[0]
    elif what == "let" and rest in held: held.pop(rest)
    elif what == "press" and note != "quiet":
        end = next((e[0] for e in events if e[0] > t and e[1] == "let" and e[2] == rest), t + .2)
        notes.append([min([t] + [h[1] for h in held.values()]), list(held.values()) + [["drag" if end - t > .3 else "click", t, end]], note])
    elif what == "type" and note != "quiet":
        gap = float(note or .06); notes.append([t, [], ("typing", t + len(rest) * gap * 1.1)])
    elif what == "say": notes.append([t, [], rest])
notes.sort(key=lambda n: n[0])
cap, pad, gap, size = 70 * u, 24 * u, 10 * u, 36 * u; base = high - 34 * u - cap
for n, (t, keys, note) in enumerate(notes):
    typing = isinstance(note, tuple); words = note[0] if typing else note
    done = note[1] if typing else max([k[2] for k in keys] + [t + (1.6 if not keys else 0)])
    end = done + (.35 if typing else AFTER)
    if n + 1 < len(notes): end = min(end, max(notes[n + 1][0], t + .16))
    c = look(t + .35); w = [max(cap, 2 * pad + width(k[0], size)) for k in keys]
    word = width(words, size) if words else 0; all_ = sum(w) + gap * max(0, len(w) - 1) + (word + 22 * u if words and w else word); x = (wide - all_) / 2; y = base
    fade = rf"\fad({30 if n and notes[n - 1][0] > t - 1.2 else 90},130)"
    m = 16 * u; say(0, t, end, rf"{fade}\an7\pos({x - m:.0f},{y - m * .75:.0f})\1c{bgr(c['plate'])}\1a&H46&\bord0\p1", box(all_ + 2 * m + (6 * u if words else 0), cap + 1.5 * m + 5 * u, 26 * u))
    for (name, down, up), kw in zip(keys, w):
        d0, d1 = max(0, (down - t) * 1000), max(0, (up - t) * 1000); deep = 6 * u
        # The cap goes down with the finger, and comes up with it: the edge below it is gone meanwhile.
        say(1, t, end, rf"{fade}\an7\pos({x:.1f},{y + deep:.1f})\1c{bgr(c['under'])}\1a&H10&\bord0\p1", box(kw, cap, 16 * u))
        for a, b, low in ((t, down, 0), (max(t, down), min(up, end), 1), (max(t, min(up, end)), end, 0)):
            first, last = a <= t + .001, b >= end - .001; f = rf"\fad({(30 if n and notes[n - 1][0] > t - 1.2 else 90) if first else 0},{130 if last else 0})"
            yy = y + (deep - 1 * u if low else 0); face = c["mark"] if low else c["face"]; ink = (c["under"] if c is NIGHT else "FAF6EE") if low else c["text"]
            say(2, a, b, rf"{f}\an7\pos({x:.1f},{yy:.1f})\1c{bgr(face)}\3c{bgr(c['mark'] if low else c['edge'])}\bord{1.5 * u:.1f}\p1", box(kw, cap, 16 * u))
            say(3, a, b, rf"{f}\an5\pos({x + kw / 2:.1f},{yy + cap / 2 - 1 * u:.1f})\fs{size:.0f}\1c{bgr(ink)}\bord0", name)
        x += kw + gap
    if words: say(3, t, end, rf"{fade}\an4\pos({x + (12 * u if w else 0):.1f},{y + cap / 2 + 2 * u:.1f})\fs{size:.0f}\1c{bgr(c['text'] if not typing else c['soft'])}\bord0", words + ("…" if typing else ""))

# --- The pointer: a ring at each press
at = [(0, wide / 2, high / 2)] + [(ms / 1000, *map(int, l.split()[1:3])) for ms, _, l in raw if l[0] == "m"]
def where(t):
    p = at[0]
    for q in at:
        if q[0] > t: break
        p = q
    return p[1], p[2]
for t, what, rest, note in events:
    if what != "press": continue
    end = next((e[0] for e in events if e[0] > t and e[1] == "let" and e[2] == rest), t + .12); c = look(t); r = 26 * u
    ring = lambda a, b, x, y, tags: say(5, a, b, rf"\an7\pos({x:.0f},{y:.0f})\1a&HFF&\3c{bgr(c['mark'])}\bord{4 * u:.1f}{tags}\p1", circle(r))
    x, y = where(t); ring(t - .14, t, x, y, r"\fscx190\fscy190\3a&HB0&\t(\fscx100\fscy100\3a&H00&)")
    k = t
    while k < end: x, y = where(k); ring(k, min(k + 1 / 60, end), x, y, ""); k += 1 / 60
    x, y = where(end); ring(end, end + .3, x, y, r"\3a&H00&\t(\fscx210\fscy210\3a&HFF&)")

# --- The sign: the take's own time
k = 0
while k / 10 < long:
    t = k / 10; c = look(t); bright = "FF5C4D" if int(t * 2) % 2 == 0 else "C8483C"
    say(4, t, t + .1, rf"\an6\pos({wide - 34 * u:.0f},{high - 40 * u:.0f})\fs{25 * u:.0f}\1c{bgr(c['text'])}\3c{bgr(c['plate'])}\3a&H40&\bord{2.4 * u:.1f}\1a&H18&", rf"{{\1c{bgr(bright)}}}●{{\1c{bgr(c['text'])}}} {int(t // 60)}:{t % 60:04.1f}  {sign + (', every key is really pressed' if t < 4 else '')}")
    k += 1
with open(out, "w") as f:
    f.write(f"[Script Info]\nScriptType: v4.00+\nPlayResX: {wide}\nPlayResY: {high}\nScaledBorderAndShadow: yes\nWrapStyle: 2\n\n[V4+ Styles]\n"
            "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n"
            f"Style: k,Rounded Mplus 1c,{size:.0f},&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,0,0,7,0,0,0,1\n\n"
            "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n" + "\n".join(l for _, l in sorted(lines, key=lambda l: l[0])) + "\n")
print(f"{len(notes)} notes, {sum(e[1] == 'press' for e in events)} presses")
