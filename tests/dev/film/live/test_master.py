#!/usr/bin/env python3
"""test_master.py: whether master.py finds what was put into a recording made up here, and makes a sound as loud as it says. A few seconds."""
import array, contextlib, io, math, os, random, tempfile
import master
from master import BAR, HZ, db

BEGIN, LONG, LATE = round(7 * BAR * HZ), 13, 70001  # the film's first frame in the song, its seconds, and where the song begins in the recording
dice = random.Random(3)

def song():
    out, low = array.array("h"), 0.0
    for i in range(BEGIN + (LONG + 1) * HZ):
        if i % 12000 == 0: notes = [dice.choice((110, 131, 165, 196, 220, 262, 330)) for _ in range(3)]
        low += 0.2 * (dice.uniform(-1, 1) - low); v = sum(math.sin(math.tau * f * i / HZ) for f in notes) * 2500 + low * 6000; out.extend((round(v), round(v * 0.8)))
    return out

def drop(to, at, loud, hz=700):
    for i in range(HZ // 4):
        v = round(loud * math.sin(math.tau * hz * i / HZ) * math.exp(-i / 2500)); to[2 * (at + i)] += v; to[2 * (at + i) + 1] += v

def said(what, *words):
    with contextlib.redirect_stdout(io.StringIO()) as out: wrong = what(*map(str, words))
    return wrong, out.getvalue()

PLAY = """film
bars 7 112
# --- 7 to 9: the first scene
0 key a
2 key tab
4 mark loud
5 mark full
# --- 10: the second, quieter
9 key tab
12.5 end"""

with tempfile.TemporaryDirectory() as d:
    play, mix, new, tune, heard, out = (f"{d}/{n}" for n in ("p.play", "a.mix", "b.mix", "song.wav", "heard.wav", "out.wav"))
    open(play, "w").write(PLAY); open(mix, "w").write("# a remark\n7 -8\n10 -14\n"); open(new, "w").write("7 -8\n10 -20\n"); s = song(); master.write(tune, s)
    base = master.mixed(mix, len(s) // 2 // 480 + 1); rec = array.array("h", bytes(4 * LATE)); hand = lambda t: 0.4 if 4.2 < t < 4.8 else 1.0
    for f in range(0, len(s) // 2 - 480, 480): g = base[f // 480] * hand((f - BEGIN) / HZ); rec.extend(round(v * g) if f >= BEGIN else 0 for v in s[2 * f:2 * f + 960])
    at = lambda t: LATE + BEGIN + round(t * HZ)
    drop(rec, at(2), 6000); drop(rec, at(9), 6000)
    whole = array.array("h", rec); master.write(heard, whole); second = (LATE + BEGIN) / HZ + 0.2

    # The song is found and taken out, the drops are left, and the hand at the slider is seen
    p = master.Parts(heard, second, tune, mix); assert p.begin == LATE + BEGIN and not p.leaps and not p.holes(), (p.begin, p.leaps, p.holes())
    quiet = [abs(v) for v in p.rest[2 * at(6):2 * at(8)]]; assert max(quiet) <= 60, max(quiet)
    wrong, text = said(master.stands, heard, second, play, tune, mix); assert not wrong and "2 of 2 drops" in text, (wrong, text)
    # A drop that is hardly there is said to be so
    faint = array.array("h", rec); drop(faint, at(6), 900, 200); master.write(heard, faint)
    wrong, text = said(master.stands, heard, second, play, tune, mix); assert len(wrong) == 1 and "1 of 3 sounds" in wrong[0], (wrong, text)
    # So is a hole in the recording, and that the song goes on from another place behind it
    holed = whole[:2 * at(7)] + array.array("h", bytes(4 * 2048)) + whole[2 * (at(7) + 3072):]; master.write(heard, holed)
    wrong, text = said(master.stands, heard, second, play, tune, mix); assert any("a hole" in w and w.startswith("at 7.0") for w in wrong) and any("leaps by 21 ms" in w for w in wrong), wrong
    # Another mix is tried without filming: 6 dB less from bar 10 on, and the drop as loud as before
    master.write(heard, whole); said(master.try_, heard, second, tune, mix, new, out); a, b = master.pcm(out), whole
    power = lambda x, t: math.sqrt(sum(v * v for v in x[2 * at(t):2 * at(t + 1)]) / 2 / HZ)
    assert abs(db(power(a, 11) / power(b, 11)) + 6) < 0.2 and abs(db(power(a, 1) / power(b, 1))) < 0.1

    # One gain for all of it: as loud as it has to be, no peak above what is allowed, and what was quieter stays as much quieter
    wrong, text = said(master.make, heard, at(0) / HZ, 12, out); assert not wrong, (wrong, text)
    end, _ = master.measure(out); assert abs(end["loud"] - master.LOUD) < 0.15 and end["peak"] <= master.PEAK, end
    m = master.pcm(out); less = lambda x, o: db(power(x, 0.6 - o) / power(x, 9.2 - o)); assert len(m) // 2 == 12 * HZ and abs(less(m, at(0) / HZ) - less(b, 0)) < 0.1, (len(m), less(m, at(0) / HZ), less(b, 0))
    # It goes down to nothing at its end, and an end that is cut off is found
    ends = lambda w: any("not rung out" in x for x in w); assert not ends(said(master.check, out, play)[0])
    master.write(new + ".wav", m[:2 * 9 * HZ + HZ]); assert ends(said(master.check, new + ".wav", play)[0])
    # Where the mix beside the play takes the song away, nothing is too soft
    open(d + "/p.mix", "w").write("again 1 2\nlevel gone -36\n7 -8\n8.4 gone\n9.33 -8\n"); assert [round(t / BAR, 6) for t in master.left_alone(play)[0]] == [1.4, 2.33]
    # So it is where the hand has turned it down on the screen
    open(d + "/q.play", "w").write(PLAY.replace("# --- 10:", "6 mark quiet\n8 mark back\n# --- 10:")); assert master.left_alone(d + "/q.play") == [(6.0, 8.0)]
    # The recording as it was is too soft, and the check says so
    wrong, _ = said(master.check, heard, play); assert any("LUFS" in w for w in wrong), wrong
print("ok: master.py")
