"""How a play is read, by the hand that plays it (hand.py) and by what is written into the picture (notes.py).

A play is a file of lines: a moment, what happens then, and with what. What stands before the line "film" is
preparation, in seconds, and is not in the film. After it the moments are those of the song: "bars 7 112" says that the film
begins with bar 7, at 112 beats a minute. "bars 32 112 from 35", further down, is for when the song has been wound to another
place: from here on bar 32 begins where bar 35 would have. And then

    8:1            is bar 8, beat 1          8:2.5+0.1     half a beat after beat 2, and a tenth of a second more
    + 0.3 or +0.3  0.3 s after the line before      12.5   that second of the film

    at 700 600                 the pointer is there at once (pixels, or parts of the screen with a % behind)
    move 300 400 0.5           it goes there in half a second, as a hand does
    move @desk.folders 0.5     to the middle of that window, wherever it is then (live only: it is looked up as the hand would look)
    seek desk.folders          Super+H or L, as often as it takes along niri's strip until that window has the keyboard (live only)
    throw 900 300 0.25         the same as move, but it is still quick when it ends
    reach desk.editor caps+e   the key, but only if that window doesn't have the keyboard already: its own key would leave it again (live only)
    sweep 87% 82% 87% 93% 1    in one stroke along a bend: first straight for the first place, then round to the second, as something is carried round a corner
    circle 50% 6% 20% 12% 1    a loose ring in the air around that place, so wide and so high, in a second: "look here"
    greet 50% 6% 20% 12% 1     the same as soon as the next desktop is there, however long that takes: right after its key (live only)
    await 1.9                  what follows waits until the greeted desktop is seen, and then for the next half beat, but at most so many seconds (live only)
    resume                     from here on every line has its own moment again
    key super+ctrl+t | Day     keys, one after the other, and up again. Behind the bar: what it does, in two to four words
    hold super                 and "let super" again later
    press left | Carry it      a button of the pointer, and "let left"
    type hello there | 0.05    letters, about that many seconds apart
    wheel 3                    steps down; below 0 up
    run COMMAND                another program does something on the desktop; what is behind a bar belongs to it
    say Words                  a note with nothing pressed
    mark name                  a word for the cut
    wall garyu night           from here on this is the wallpaper: for the table of live/walls.py, nothing is done by it
    chance 5120                the hand's unevenness goes on from here as after so many throws: what is changed before it moves no letter behind it
    end
"| quiet" behind a key: nothing is said of it. "| meanwhile" behind a move, a press or the wheel: it is meant to come while something
is still being written or the pointer is on its way, which hand.py's check takes for a mistake otherwise. A line that begins with # is a remark.
"""
import os, re

BUTTONS = {"left": 272, "right": 273, "middle": 274}


def halves(path):
    """The preparation, and the film with its bars."""
    text = open(path).read(); m = re.search(r"^film$", text, re.M)
    return (text[:m.start()], text[m.end():]) if m else ("", text)


def read(text):
    """[(second, what, rest, note)], in order. The note is what stands behind the last " | "."""
    out, at, begin, beat, since = [], 0.0, 0, 0.5, 0.0
    for line in text.splitlines():
        line = line.strip()
        if not line or line[0] == "#": continue
        if line.startswith("bars "):
            w = line.split(); since = since + (float(w[4]) - begin) * 4 * beat if len(w) > 4 else 0.0
            begin, tempo = float(w[1]), float(w[2]); beat = 60 / tempo; continue
        if line.startswith("+ "): line = "+" + line[2:]
        when, what, rest = (line.split(None, 2) + ["", ""])[:3]
        m = re.fullmatch(r"(\d+):([\d.]+)([+-][\d.]+)?", when)
        if m: at = ((int(m[1]) - begin) * 4 + float(m[2]) - 1) * beat + since + float(m[3] or 0)
        elif when[0] == "+": at += float(when[1:])
        else: at = float(when)
        # A command may have a pipe of its own, so nothing is said of it.
        rest, _, note = (p.strip() for p in (" " + rest).rpartition(" | ")) if " | " in rest and what != "run" else (rest.strip(), "", "")
        if what == "await": rest = f"{beat / 2:.6f} {rest}"  # the hand knows no beats
        out.append((at, what, rest, note))
    return sorted(out, key=lambda e: e[0])


def where(path, line):
    """A line of the hand's, as it stands in the play, with its number."""
    return next((f"{os.path.basename(path)}:{n}: {l.strip()}" for n, l in enumerate(open(path), 1) if l[0] != "#" and l.strip().endswith(line)), line)


def mix(path):
    """How loud the song is, out of a file like plays/epic.mix: the bars that come once more, [(from, to)], and [(bar, decibels)]."""
    more, steps, named = [], [], {}
    for l in open(path):
        w = l.split()
        if not w or w[0][0] == "#": continue
        if w[0] == "again": more.append((float(w[1]), float(w[2])))
        elif w[0] == "level": named[w[1]] = float(w[2])
        else: steps.append((float(w[0]), named[w[1]] if w[1] in named else float(w[1])))
    return more, steps


def place(word, size): return float(word[:-1]) * size / 100 if word.endswith("%") else float(word)
