#!/usr/bin/env python3
"""What the hand did to the song's loudness: loud.py HEARD SONG.wav BAR [BARS]. HEARD is mono, 16 bit, 8000 a second, taken behind the
desktop's volume. It is laid over the song itself where the two fit best, so the bars are the song's own; then one line a beat."""
import array, math, subprocess, sys
heard, song, first = sys.argv[1], sys.argv[2], int(sys.argv[3]); bars = int(sys.argv[4]) if len(sys.argv) > 4 else 4
BEAT, STEP = 60 / 112, 80  # a step is 10 ms
def steps(raw):
    a = array.array("h", raw[:len(raw) // 2 * 2]); return [math.sqrt(sum(x * x for x in a[i:i + STEP]) / STEP) for i in range(0, len(a) - STEP, STEP)]
begin = 14.0
true = steps(subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-ss", str(begin), "-t", "40", "-i", song, "-ac", "1", "-ar", "8000", "-f", "s16le", "-"], capture_output=True).stdout); got = steps(open(heard, "rb").read())
db = lambda x: 20 * math.log10(max(x, 1) / 32768)
def fit(o):
    p = [(got[i + o], true[i]) for i in range(100, 900, 3) if 0 <= i + o < len(got)]
    if len(p) < 200: return -1
    ma, mb = (sum(x[k] for x in p) / len(p) for k in (0, 1)); return sum((a - ma) * (b - mb) for a, b in p) / math.sqrt(sum((a - ma) ** 2 for a, b in p) * sum((b - mb) ** 2 for a, b in p) or 1)
o = max(range(0, len(got) - 900), key=fit); mean = lambda l, i, n: math.sqrt(sum(x * x for x in l[i:i + n]) / n)
level = sum(db(mean(got, i + o, 50)) - db(mean(true, i, 50)) for i in range(200, 900, 50)) / 14
print(f"laid over each other: {fit(o):.3f} of 1 alike, level {level:+.1f} dB")
def line(at, long, name):
    i = round((at - begin) * 100); n = round(long * 100); h, t = db(mean(got, i + o, n)), db(mean(true, i, n)); d = h - t - level
    print(f"{name:9} song {t:6.1f} dB   heard {h - level:6.1f} dB   the hand {d:+5.1f} dB  " + "#" * max(0, round(50 + (h - level))))
for b in range(bars * 4): line((first * 4 + b) * BEAT, BEAT, f"{first + b // 4}:{b % 4 + 1}")
print("around 16:1, 60 ms each:")
for k in range(-10, 6): line(64 * BEAT + k * 0.06, 0.06, f"{k * 60:+d} ms")
