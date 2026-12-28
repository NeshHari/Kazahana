#!/usr/bin/env python3
"""test_hand.py: whether the hand does what a play says, and whether its check finds what a hand cannot do."""
import os, re, tempfile, time
import hand, plays

def wrong(text): found = []; hand.play(text, 1000, 1000, found); return found
def lines(text): return hand.play(text, 1000, 1000)
def fails(text, *words):
    found = wrong(text); assert len(found) == 1 and all(w in found[0] for w in words), (text, found)
def fine(text): assert not wrong(text), (text, wrong(text))

# Letters come as quickly as the line says, unevenly, and each is up before the next is down: two alike would be one.
for gap in (0.02, 0.036, 0.06, 0.2):
    out = [(ms, l) for ms, _, l in lines(f"1 type aabbAABBaabb | {gap}")]; downs = [ms for ms, l in out if l in ("d 30", "d 48")]
    gaps = [(b - a) / 1000 for a, b in zip(downs, downs[1:])]; assert abs(sum(gaps) / len(gaps) / gap - 1) < 0.15, (gap, gaps)
    assert max(gaps) > 1.2 * min(gaps); held = set()
    for _, l in out:
        what, key = l.split()
        if what == "d": assert key not in held and not held - {"42"}, l; held.add(key)
        else: held.remove(key)
    assert not held

fails("1 type hello | 0.05\n1.1 key esc", "'esc'", "'hello'")
fails("1 type hello | 0.05\n1.1 move 5 5 0.4", "move", "'hello'")
fails("1 type hello | 0.05\n1.1 press left", "press", "'hello'")
fails("1 type hello | 0.05\n1.1 wheel 3", "wheel", "'hello'")
fine("1 type hello | 0.05\n1.1 move 5 5 0.4 | meanwhile")
fine("1 type hello | 0.05\n1.5 key esc\n1.9 move 5 5 0.4")
# A play that is only played goes on as well as it can, but no key falls into a word.
assert lines("1 type hello | 0.05\n1.1 move 5 5 0.4")
try: lines("1 type hello | 0.05\n1.1 key esc"); raise AssertionError("a key fell into a word")
except SystemExit: pass

fails("1 key super+ctrl+a\n1.08 key b", "'b'", "off the keys")
fine("1 key super+ctrl+a\n1.3 key b")
fails("1 move 5 5 0.5\n1.3 move 9 9 0.5", "'9 9 0.5'", "pointer is there")
fails("1 move 5 5 0.5\n1.3 press left", "press", "pointer is there")
fails("1 circle 5 5 9 9 1\n1.9 move 9 9 0.5", "pointer is there")
fine("1 press left\n1.1 throw 5 5 0.5\n1.5 let left\n1.6 move 9 9 0.2")

# Carried round a corner it never leaves the corner's two sides behind, and ends where it is said.
way = [tuple(map(int, l.split()[1:3])) for _, _, l in lines("1 at 500 800\n2 sweep 900 800 900 950 1")]; assert way[0] == (500, 800) and way[-1] == (900, 950)
assert all(800 <= y for _, y in way) and all(y < 815 for x, y in way if x < 800) and max(x for x, _ in way) <= 900, way
fails("1 at 500 800\n2 sweep 900 800 900 950 1\n2.5 let left\n2.6 press left", "press", "pointer is there")

# A key that is pressed only if it is needed has its time in the play all the same.
assert [l for _, _, l in lines("1 reach desk.editor caps+e")] == ["reach desk.editor 58 18"]
fails("1 type hello | 0.05\n1.1 reach desk.editor caps+e", "reach", "'hello'")
fails("1 reach desk.editor caps+e\n1.1 type o", "'o'", "off the keys")

# Letters fall as they did, whatever comes in before "chance": here the first word is 5 letters, two throws each.
last = lambda text: [(ms, l) for ms, _, l in lines(text) if ms >= 5000]
assert last("1 type hello | 0.05\n4 chance 10\n5 type water | 0.05") == last("1 type hello | 0.05\n5 type water | 0.05") == last("1 key tab\n2 move 9 9 0.5\n4 chance 10\n5 type water | 0.05")
assert last("1 key tab\n5 type water | 0.05") != last("1 type hello | 0.05\n5 type water | 0.05")

# A command that fails is told with its line, also when it leaves somebody behind who still has its error output.
play = tempfile.NamedTemporaryFile("w", suffix=".play"); play.write("film\n# run false\n2.5 run sleep 5 & echo no such thing >&2; exit 3\n"); play.flush(); said = tempfile.TemporaryFile("w+")
hand.run(["true"], "nothing", said); hand.run(["sh", "-c", "sleep 5 & echo no such thing >&2; exit 3"], plays.where(play.name, "run sleep 5 & echo no such thing >&2; exit 3"), said)
end = time.monotonic() + 3
while not hand.failed and time.monotonic() < end: time.sleep(0.02)
time.sleep(0.05); said.seek(0); text = said.read(); assert re.search(r"failed with 3: \S+\.play:3: 2\.5 run sleep .*: no such thing\n$", text) and text.count("\n") == 1, text
# What waits for a desktop is told how long half a beat is.
assert [l for _, _, l in lines("bars 7 120\n7:1 await 1.9\n7:2 resume")] == ["await 0.250000 1.9", "resume"]
# The film is a live demo: nothing changes the song's loudness but a hand on the screen.
here = os.path.dirname(os.path.abspath(__file__)); assert len(plays.mix(here + "/plays/epic.mix")[1]) == 1, "epic.mix changes the song's loudness unseen"
print("ok: the hand and its check")
