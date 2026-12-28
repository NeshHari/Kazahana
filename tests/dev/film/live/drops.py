#!/usr/bin/env python3
"""A drop of glass on each beat of some bars of the song, as the colours fall in the film: drops.py IN.wav OUT.wav BAR=NOTES…
drops.py song.wav out.wav 64=72,76,79,81 65=79,83,86,91     one note a beat, as MIDI numbers, at 112 beats a minute
Each falls in pitch like a drop does, has a little spray, and an echo from side to side. Nothing else of the song is touched."""
import array, math, random, sys, wave

BEAT = 60 / 112

def drop(note, side, rate, dice):
    """One of them, 1.6 s: [(left, right)], at most about 1."""
    f, out, phase, air = 440 * 2 ** ((note - 69) / 12), [], 0.0, 0.0
    for i in range(int(1.6 * rate)):
        t = i / rate
        phase += f * (1 + 0.9 * math.exp(-t * 55)) / rate
        glass = math.sin(math.tau * phase + 1.1 * math.exp(-t * 9) * math.sin(math.tau * 2 * phase)) * math.exp(-t * 4.2)
        low = math.sin(math.tau * 62 * t + 5 * (1 - math.exp(-t * 30))) * math.exp(-t * 11) * 0.7
        air += 0.55 * (dice.uniform(-1, 1) - air)
        v = (glass * 0.75 + low + air * math.exp(-t * 16) * 0.5) * min(1, t * 700) * min(1, (1.6 - t) * 20)
        out.append((v * (1 - 0.35 * side), v * (1 + 0.35 * side)))
    return out

def main(source, target, *bars):
    with wave.open(source) as w: about, rate, data = w.getparams(), w.getframerate(), array.array("h", w.readframes(w.getnframes()))
    assert about.nchannels == 2 and about.sampwidth == 2, "two channels of 16 bits"
    more, dice = {}, random.Random(5)
    for word in bars:
        bar, notes = word.split("=")
        for beat, note in enumerate(notes.split(",")):
            side = 1 if beat % 2 else -1; one = drop(float(note), side, rate, dice); at = round((int(bar) * 4 + beat) * BEAT * rate)
            for late, loud, turned in ((0, 0.21, False), (0.75 * BEAT, 0.075, True), (1.5 * BEAT, 0.03, False)):
                begin = at + round(late * rate)
                for i, (a, b) in enumerate(one):
                    l, r = more.get(begin + i, (0.0, 0.0)); more[begin + i] = (l + (b if turned else a) * loud, r + (a if turned else b) * loud)
    most = 0.0
    for i, pair in more.items():
        for side in (0, 1):
            v = data[2 * i + side] / 32768 + pair[side]
            # What would be too loud bends, and is not cut.
            if abs(v) > 0.8: v = math.copysign(0.8 + 0.19 * math.tanh((abs(v) - 0.8) / 0.19), v)
            most = max(most, abs(v)); data[2 * i + side] = round(v * 32767)
    with wave.open(target, "w") as w: w.setparams(about); w.writeframes(data.tobytes())
    print(f"{len(more) / rate:.1f} s touched, at most {most:.2f}")

if __name__ == "__main__": main(*sys.argv[1:])
