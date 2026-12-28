#!/usr/bin/env python3
"""The film's sound: made as loud as it has to be, and measured. Only ffmpeg is needed. Every number has its reason in TARGETS.
master.py make SOUND SECOND LENGTH OUT.wav
    the film's part of a recording, from SECOND on: one gain for all of it, and a limiter that only sees the tips. It is encoded for a
    trial, and if the encoder makes a tip higher than allowed, the limiter goes down by that much. Nothing in it follows the loudness
master.py check FILM PLAY
    the finished file, as people get it: loudness and peak of every scene of the play
master.py stands SOUND SECOND PLAY SONG.wav MIX
    how far each sound of the desktop stands above the song. The player plays the song's file bit by bit, so the song can be taken out of
    the recording and the desktop's own sounds are left. It also finds holes in the recording, and what the hand did to the volume
master.py try SOUND SECOND SONG.wav MIX NEW.mix OUT.wav
    the same recording as it would have been with another mix, so that a mix can be judged without filming
SECOND is where the film begins in SOUND, to half a second for "stands" and "try". Each says FAILED and ends with 1 if a target is missed."""
import array, cmath, math, os, re, statistics, subprocess, sys, tempfile, wave
from operator import mul, sub
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import plays

HZ, BAR, BLOCK = 48000, 4 * 60 / 112, 480
# TARGETS. AES77 has music at -16 LUFS; YouTube turns down what is louder than about -14 and nothing up; X, Reddit and GitHub promise nothing.
# A little below it: the song stands at one level through the whole film, and the desktop's own sounds need the room above it
LOUD, NEAR = -16.7, 0.5
# EBU R 128: no more than -1 dBTP; after the encoder, since each of these places encodes once more
PEAK = -1.0
# EBU R 128 s1, for short pieces: no three seconds louder than the whole by more than 5
OVER = 5.0
# Our own: no three seconds softer by more than 10, or a phone in a room loses the song; and a range below 10
UNDER, RANGE = 10.0, 10.0
# Our own: where the mix takes the song this far down, it is meant to leave the desktop's sounds alone, and that is not too soft
ALONE = -20.0
# Our own: the limiter is for tips. More than this, or for longer, and the mix has to change instead
CUT, SHARE = 3.0, 0.01
# ISO 7731, 4.2.2.4: a signal is clearly audible 13 dB above the masked threshold in one third of an octave
CLEAR = 13.0
# Our own: how long the end takes to go down, and how much softer its last tenth of a second is than the film at least
RINGS, GONE = 1.8, 30.0
# Our own: the hand at the slider halves the loudness to the ear at least once, which is 6 to 10 dB
HAND = 6.0

db = lambda x: 20 * math.log10(max(x, 1e-9))


def ffmpeg(*words):
    done = subprocess.run(["ffmpeg", "-nostdin", "-hide_banner", "-y", *map(str, words)], capture_output=True)
    if done.returncode: raise SystemExit("ffmpeg: " + done.stderr.decode()[-600:])
    return done


def pcm(path): return array.array("h", ffmpeg("-v", "error", "-i", path, "-vn", "-ac", 2, "-ar", HZ, "-f", "s16le", "-").stdout)


def write(path, data):
    with wave.open(path, "wb") as w: w.setnchannels(2); w.setsampwidth(2); w.setframerate(HZ); w.writeframes(data.tobytes())


# --- loudness

def measure(path):
    """{loud, range, peak} of a file, and [(second, momentary, short-term, peak)] ten times a second."""
    said = ffmpeg("-nostats", "-i", path, "-vn", "-af", "ebur128=peak=true:framelog=info", "-f", "null", "-").stderr.decode()
    line = re.compile(r"t:\s*([\d.]+)\s.*?M:\s*(\S+)\s+S:\s*(\S+).*?FTPK:\s*(\S+)\s+(\S+)"); steps = []
    for m in line.finditer(said):
        t, now, short, *tips = (float(v) if v not in ("nan", "-inf") else -120.0 for v in m.groups()); steps.append((t, now, short, max(tips)))
    end = said[said.rindex("Integrated loudness"):]; one = lambda name: float(re.search(name + r":\s*(-?[\d.]+|-inf)", end)[1])
    return {"loud": one("I"), "range": one("LRA"), "peak": one("Peak")}, steps


def together(steps):
    """The loudness of a part, gated as ITU-R BS.1770 has it."""
    power = lambda v: 10 * math.log10(sum(10 ** (x / 10) for x in v) / len(v)) if v else -120.0
    v = [s[1] for s in steps if s[1] > -70]; gate = power(v) - 10; return power([x for x in v if x > gate])


def scenes(path):
    """[(second, name)], out of the play's lines "# --- 16 to 20: the first point"."""
    text = open(path).read(); m = re.search(r"^bars ([\d.]+) ([\d.]+)", text, re.M); first, bar = float(m[1]), 240 / float(m[2])
    found = [((int(a) - first) * bar, a, words) for a, words in re.findall(r"^# --- (\d+)(?: to \d+)?: (.*)", text, re.M)]
    return [(t, f"{a:>3} " + re.split(r"[.,;:]", words)[0][:38]) for t, a, words in sorted(found)] or [(0.0, "all")]


def left_alone(play):
    """[(from, to)], in seconds of the film: where the song is as good as gone, by the mix of the same name beside the play, or where the hand
    has turned it down on the screen, between the play's marks "quiet" and "back"."""
    path = play.removesuffix(".play") + ".mix"; steps = plays.mix(path)[1] if os.path.exists(path) else []
    marks = {e[2]: e[0] for e in plays.read(plays.halves(play)[1]) if e[1] == "mark"}; hand = [(marks["quiet"], marks["back"])] if {"quiet", "back"} <= marks.keys() else []
    return hand + [((a - steps[0][0]) * BAR, (b - steps[0][0]) * BAR) for (a, v), (b, _) in zip(steps, steps[1:]) if v <= ALONE]


def check(film, play):
    all_, steps = measure(film); parts = scenes(play); wrong = []; end = steps[-1][0]; alone = left_alone(play)
    print(f"{'bar and scene':43}{'from':>6} {'LUFS':>6} {'3 s least':>9} {'and most':>8} {'dBTP':>6}")
    for (a, name), (b, _) in zip(parts, parts[1:] + [(end, "")]):
        part = [s for s in steps if a < s[0] <= b]
        # the first three seconds of the film are not yet three seconds of sound
        short = [s[2] for s in part if 3 <= s[0]] or [together(part)]
        if part: print(f"{name:43}{int(a) // 60}:{int(a) % 60:02d} {together(part):8.1f} {min(short):9.1f} {max(short):8.1f} {max(s[3] for s in part):6.1f}")
    most, least = max((s[2], s[0]) for s in steps if s[0] >= 3), min((s[2], s[0]) for s in steps if 3 <= s[0] <= end - 3 and not any(a < s[0] < b + 3.5 for a, b in alone))
    print(f"the whole: {all_['loud']:.1f} LUFS, range {all_['range']:.1f} LU, peak {all_['peak']:.1f} dBTP; three seconds: most {most[0]:.1f} at {most[1]:.0f} s, least {least[0]:.1f} at {least[1]:.0f} s")
    if abs(all_["loud"] - LOUD) > NEAR: wrong.append(f"it is {all_['loud']:.1f} LUFS and has to be {LOUD:.1f}, {NEAR} more or less")
    if all_["peak"] > PEAK: wrong.append(f"its peak is {all_['peak']:.1f} dBTP, above {PEAK:.0f}")
    if most[0] > all_["loud"] + OVER: wrong.append(f"at {most[1]:.0f} s it is {most[0] - all_['loud']:.1f} louder than the whole, more than {OVER:.0f}")
    if least[0] < all_["loud"] - UNDER: wrong.append(f"at {least[1]:.0f} s it is {all_['loud'] - least[0]:.1f} softer than the whole, more than {UNDER:.0f}")
    # Momentary loudness looks 0.4 s back, so the end is heard in the samples themselves
    tail = pcm(film); n = HZ // 10 * 2; last = db(math.sqrt(sum(map(mul, tail[-n:], tail[-n:])) / n) / 32768)
    if last > all_["loud"] - GONE: wrong.append(f"its last tenth of a second is at {last:.0f} dB, so it is cut off and has not rung out")
    if all_["range"] > RANGE: wrong.append(f"its range is {all_['range']:.1f} LU, more than {RANGE:.0f}")
    return wrong


def make(sound, second, length, out):
    second, length = float(second), float(length); wrong = []
    with tempfile.TemporaryDirectory() as d:
        raw, trial = d + "/raw.wav", d + "/trial.m4a"
        # The film begins in the middle of the song, so it comes in softly but at once. At the end the song goes down in its own last bar, and
        # what is left of it, and of the bell, in RINGS seconds along a quarter of a circle: to nothing, so that the film can begin again
        ffmpeg("-v", "error", "-ss", second, "-t", length, "-i", sound, "-ac", 2, "-ar", HZ, "-af", f"afade=t=in:d=0.3,afade=t=out:st={length - RINGS}:d={RINGS}:curve=qsin", "-c:a", "pcm_f32le", raw)
        before = measure(raw)[0]; gain, top = LOUD - before["loud"], PEAK - 0.5
        for _ in range(5):
            # At four times the rate the limiter sees the tips between the samples. It looks 5 ms ahead and is back after 80
            ffmpeg("-v", "error", "-i", raw, "-af", f"volume={gain}dB,aresample={4 * HZ},alimiter=limit={10 ** (top / 20)}:attack=5:release=80:level=0:latency=1,aresample={HZ}", "-c:a", "pcm_s24le", out)
            tips = []
            for rate in ("256k", "128k"): ffmpeg("-v", "error", "-i", out, "-c:a", "aac", "-b:a", rate, trial); tips.append(measure(trial)[0]["peak"])
            after = measure(out)[0]; off = LOUD - after["loud"]
            if max(tips) <= PEAK and abs(off) < 0.1: break
            gain += off; top -= max(0.0, max(tips) - PEAK + 0.1 if max(tips) > PEAK else 0)
        a, b = pcm(raw), pcm(out); n = 2 * BLOCK; less = []; power = lambda x: math.sqrt(sum(map(mul, x, x)) / n)
        for i in range(0, min(len(a), len(b)) - n, n):
            loud = power(a[i:i + n]); less.append(gain + db(loud) - db(power(b[i:i + n])) if loud > 100 else 0.0)
    share = sum(x > 0.5 for x in less) / len(less)
    print(f"before {before['loud']:.1f} LUFS, peak {before['peak']:.1f} dBTP; gain {gain:+.1f} dB, limiter at {top:.1f} dBTP: at most {max(less):.1f} dB, at work in {share:.2%} of the time")
    print(f"after {after['loud']:.1f} LUFS, peak {after['peak']:.1f} dBTP, as AAC of 256k {tips[0]:.1f} and of 128k {tips[1]:.1f}")
    if max(tips) > PEAK: wrong.append(f"the encoder makes a peak of {max(tips):.1f} dBTP")
    if max(less) > CUT or share > SHARE: wrong.append(f"the limiter takes away {max(less):.1f} dB, {share:.2%} of the time: at most {CUT:.0f} dB and {SHARE:.0%}. Make the mix softer where it is loudest")
    return wrong


# --- the song, taken out of the recording

def longer(song, first, last):
    """As song.py plays "again FIRST LAST" of the mix."""
    a, b = (round(n * BAR * HZ) * 2 for n in (first, last)); n = 576 * 2
    if b >= len(song): return song
    turn = [i // 2 / (n // 2) * math.pi / 2 for i in range(n)]
    soft = (max(-32768, min(32767, round(song[b - n + i] * math.cos(t) + song[a - n + i] * math.sin(t)))) for i, t in enumerate(turn))
    return song[:b - n] + array.array("h", soft) + song[a:]


def mixed(path, long):
    """The factor of a mix for each block of the song, eased from one line to the next as song.py does it."""
    steps = [(b, 10 ** (v / 20)) for b, v in plays.mix(path)[1]]
    out, now, at = [], steps[0][1], 0
    for i in range(long):
        while at + 1 < len(steps) and steps[at + 1][0] <= i * BLOCK / HZ / BAR: at += 1
        now += (steps[at][1] - now) * BLOCK / HZ / (BAR / 3); out.append(now)
    return out


def alike(x, y): return sum(map(mul, x, y)) / math.sqrt((sum(map(mul, x, x)) + 1) * (sum(map(mul, y, y)) + 1))


class Parts:
    """The recording as two: self.song and self.rest, together exactly what was heard; self.hand is what the player's slider did."""
    def __init__(self, sound, second, song, mix):
        self.heard = h = pcm(sound); s = pcm(song); first = plain(mix)
        for bars in plays.mix(mix)[0]: s = longer(s, *bars)
        # what one sample is above the one before: that is sharp in time, while the bass is alike far around
        edge = lambda d, at, n: (lambda m: list(map(sub, m[1:], m)))(d[2 * at:2 * (at + n) + 2:2])
        def best(at, around, wide, n, step=1):
            y = edge(s, at, n)[::step]; far = edge(h, at + around - wide, n + 2 * wide)
            return max((alike(far[k:k + n:step], y), k + around - wide) for k in range(2 * wide + 1))
        begin = round(first * BAR * HZ); at = begin + 3 * HZ; guess = round(float(second) * HZ) - begin
        # to half a second by the sums of 24 samples, and then exactly
        thick = lambda d, a, n: [sum(d[2 * (a + i):2 * (a + i) + 48:2]) for i in range(0, n, 24)]
        wide = HZ // 2; y = thick(s, at, 2 * HZ); far = thick(h, at + guess - wide, 2 * HZ + 2 * wide)
        k = max(range(len(far) - len(y)), key=lambda k: alike(far[k:k + len(y)], y)); fit, o = best(at, guess - wide + 24 * k, 60, 12000)
        if fit < 0.5: raise SystemExit(f"FAILED: the song is not found around second {second} ({fit:.2f} of 1 alike)")
        self.begin, blocks = begin + o, min(len(s) // 2, len(h) // 2 - o) // BLOCK; base = mixed(mix, blocks); start = begin // BLOCK
        # Where the recording lost some milliseconds the song goes on from another place
        places, self.leaps = [o] * blocks, []
        for t in range(start, blocks - 100, 100):
            f = t * BLOCK
            if alike(edge(h, f + o, 24000), y := edge(s, f, 24000)) > 0.8 or max(map(abs, y)) < 30: continue
            fit, new = best(f, o, 2200, 6000)
            if new == o or fit < 0.9: continue
            def left(b, o):
                x, y = h[2 * (b * BLOCK + o):2 * (b * BLOCK + o + BLOCK)], s[2 * b * BLOCK:2 * (b + 1) * BLOCK]
                return sum(map(mul, x, x)) - sum(map(mul, x, y)) ** 2 / (sum(map(mul, y, y)) + 1)
            total = lowest = 0.0; turn = max(start, t - 200)
            for b in range(turn, t + 100):
                total += left(b, o) - left(b, new)
                if total < lowest: lowest, turn = total, b + 1
            places[turn:] = [new] * (blocks - turn); self.leaps.append((turn * BLOCK / HZ - begin / HZ, (o - new) / HZ)); o = new
        part = lambda d, a: d[2 * a:2 * (a + BLOCK)]; ratio = []
        for b in range(blocks):
            y = part(s, b * BLOCK); p = sum(map(mul, y, y)); ratio.append(sum(map(mul, part(h, b * BLOCK + places[b]), y)) / p / base[b] if b >= start and p > 1e5 else None)
        # The median over 0.2 s: a drop of water does not pull the song's level with it
        self.hand = []
        for b in range(blocks): v = [r for r in ratio[max(0, b - 10):b + 11] if r is not None]; self.hand.append(statistics.median(v) if v else 0.0)
        self.song, self.rest, self.base, self.places = array.array("h", bytes(2 * len(h))), array.array("h", h), base, places
        for b in range(start, blocks):
            a = 2 * (b * BLOCK + places[b]); g = self.hand[b] * base[b]; self.song[a:a + 2 * BLOCK] = y = array.array("h", (round(v * g) for v in part(s, b * BLOCK)))
            self.rest[a:a + 2 * BLOCK] = array.array("h", (max(-32768, min(32767, v)) for v in map(sub, h[a:a + 2 * BLOCK], y)))
        self.start = start

    def holes(self):
        """[(second, how long)]: nothing at all, in the middle of the film. A pause of the song is never exactly nothing."""
        zero, out, run = bytes(4 * 48), [], 0; raw = self.heard.tobytes(); size = 4 * 48; last = self.begin + len(self.places) * BLOCK - self.start * BLOCK
        for i in range(self.begin, last - 48, 48):
            if raw[4 * i:4 * i + size] == zero: run += 1; continue
            if run >= 5 and i - self.begin > 0.1 * HZ: out.append(((i - self.begin) / HZ - run / 1000, run / 1000))
            run = 0
        return out


def plain(mix): return plays.mix(mix)[1][0][0]


# --- what is heard above it

N = 2048
TURN = {2 ** p: [cmath.exp(-2j * math.pi * k / 2 ** p) for k in range(2 ** p // 2)] for p in range(1, 12)}
SOFT = [0.5 - 0.5 * math.cos(2 * math.pi * i / N) for i in range(N)]
THIRDS = [1000 * 2 ** (k / 3) for k in range(-6, 10)]
WITHIN = [[k for k in range(1, N // 2) if f * 2 ** (-1 / 6) <= k * HZ / N < f * 2 ** (1 / 6)] for f in THIRDS]


def fft(x):
    n = len(x)
    if n == 1: return x
    a, b = fft(x[::2]), fft(x[1::2]); b = list(map(mul, b, TURN[n])); return [p + q for p, q in zip(a, b)] + [p - q for p, q in zip(a, b)]


def thirds(one, two, at):
    """The power of two sounds in each third of an octave, 43 ms from frame `at` on."""
    z = fft([complex(a + b, c + d) * w for a, b, c, d, w in zip(one[2 * at:2 * (at + N):2], one[2 * at + 1:2 * (at + N):2], two[2 * at:2 * (at + N):2], two[2 * at + 1:2 * (at + N):2], SOFT)])
    p = [(abs(z[k] + z[-k].conjugate()) ** 2 / 4, abs(z[k] - z[-k].conjugate()) ** 2 / 4) for k in range(1, N // 2)]
    return [[sum(p[k - 1][i] for k in ks) for ks in WITHIN] for i in (0, 1)]


def begins(rest, begin, end):
    """The frames at which a sound of the desktop begins."""
    out, e = [], [0.0] * 3
    for i in range(begin, end - BLOCK, BLOCK):
        m = rest[2 * i:2 * (i + BLOCK):2]; d = list(map(sub, m[1:], m)); e.append(10 * math.log10(sum(map(mul, d, d)) / BLOCK + 1))
        # what is 20 dB below the last half second is the end of a sound that was there before
        if e[-1] > max(e[-4:-2]) + 7 and e[-1] > max(19, max(e[-55:]) - 20) and (not out or i - out[-1] > 0.08 * HZ): out.append(i)
    return out


def above(parts, at):
    """dB above the masked threshold, and at how many Hz, for the sound that begins there; and the same for a phone, which has hardly anything below 500 Hz."""
    frames = [thirds(parts.rest, parts.song, at - BLOCK + j * N // 2) for j in range(14)]; ten = lambda v: 10 * math.log10(v + 1)
    # ISO 7731, annex B: the threshold falls by no more than 2.5 dB from one third to the next, since what is low covers what is higher
    mask = []
    for b in range(len(THIRDS)): mask.append(max(ten(sum(f[1][b] for f in frames) / len(frames)), mask[-1] - 2.5 if mask else 0))
    each = [(ten(max(f[0][b] for f in frames)) - mask[b], THIRDS[b]) for b in range(len(THIRDS))]
    return max(each), max(v for v in each if v[1] > 450)


def stands(sound, second, play, song, mix):
    parts = Parts(sound, second, song, mix); wrong = []; found = scenes(play); events = [e for e in plays.read(plays.halves(play)[1]) if e[1] in ("key", "press", "let") or "notify-send" in e[2]]
    print(f"the film begins at {parts.begin / HZ:.3f} s of the recording")
    for t, long in parts.holes(): wrong.append(f"at {t:.2f} s nothing at all is heard for {long * 1000:.0f} ms: the recording has a hole")
    for t, long in parts.leaps: wrong.append(f"at {t:.2f} s the song leaps by {long * 1000:.0f} ms")
    end = max(t for t, *_ in plays.read(plays.halves(play)[1])); last = min(len(parts.heard) // 2 - 16 * N, parts.begin + round(end * HZ)); tell, before = [], 0.0
    for i in begins(parts.rest, parts.begin + round(0.3 * HZ), last):
        t = (i - parts.begin) / HZ; name = [n for a, n in found if a <= t + 0.2][-1]; (much, hz), (phone, _) = above(parts, i)
        # its key: the nearest one, up to half a second before. The sound may be there a little sooner than the song of that moment
        near = [e for e in events if -0.15 < t - e[0] < 0.5]; why = " ".join(min(near, key=lambda e: abs(t - e[0]))[1:3])[:30] if near else ""
        # a colour that falls sounds two or three times for one key, and a click goes down and up: one sound, as loud as its loudest part
        same = tell and t - before < 0.6 and (not why or why.split()[1:] == tell[-1][5].split()[1:]); before = t
        if same and much > tell[-1][2]: tell[-1] = (*tell[-1][:2], much, hz, phone, tell[-1][5])
        elif not same: tell.append((name, t, much, hz, phone, why))
    for name in dict.fromkeys(x[0] for x in tell):
        print(name)
        for _, t, much, hz, phone, why in (x for x in tell if x[0] == name):
            print(f"  {int(t) // 60}:{t % 60:05.2f}  {much:5.1f} dB above the song at {hz:5.0f} Hz, on a phone {phone:5.1f}  {why}" + ("" if much >= CLEAR else "  FAILED"))
    low = [x for x in tell if x[2] < CLEAR]
    if low: wrong.append(f"{len(low)} of {len(tell)} sounds stand less than {CLEAR:.0f} dB above the song, the lowest {min(x[2] for x in low):.1f} dB at {min(low, key=lambda x: x[2])[1]:.1f} s")
    tabs = [x for x in tell if x[5] == "key tab"]; asked = sum(e[1:3] == ("key", "tab") for e in events)
    if asked:
        print(f"the walk: {len(tabs)} of {asked} drops are there" + (f", {min(x[2] for x in tabs):.1f} to {max(x[2] for x in tabs):.1f} dB above the song, on a phone {min(x[4] for x in tabs):.1f} to {max(x[4] for x in tabs):.1f}" if tabs else ""))
        if len(tabs) < asked: wrong.append(f"{asked - len(tabs)} of the {asked} drops of the walk are not found")
    marks = {e[2]: e[0] for e in plays.read(plays.halves(play)[1]) if e[1] == "mark"}
    hand = [db(g) for g in parts.hand[parts.start:]]
    for first, last in (("loud", "full"), ("quiet", "back")):
        if not {first, last} <= marks.keys(): continue
        # at "quiet" the hand is down already: measured against 2.5 seconds before it, and a second after "back"
        a, b = (round(marks[m] * HZ / BLOCK) for m in (first, last)); low = min(hand[a:b]); a, b = (a, b) if first == "loud" else (a - 250, b + 100)
        print(f"the hand at the slider, {first} to {last}: {hand[a]:+.1f} dB before, {low:+.1f} at the lowest, {hand[b]:+.1f} after")
        if hand[a] - low < HAND or hand[b] - low < HAND: wrong.append(f"the slider changes the song by {min(hand[a], hand[b]) - low:.1f} dB, which has to be {HAND:.0f} to be heard")
    return wrong


def try_(sound, second, song, mix, new, out):
    parts = Parts(sound, second, song, mix); to = mixed(new, len(parts.places)); all_ = parts.heard
    if plays.mix(mix)[0] != plays.mix(new)[0]: raise SystemExit("FAILED: both mixes have to repeat the same bars")
    for b in range(parts.start, len(parts.places)):
        a = 2 * (b * BLOCK + parts.places[b]); g = to[b] / parts.base[b]
        all_[a:a + 2 * BLOCK] = array.array("h", (max(-32768, min(32767, round(r + v * g))) for r, v in zip(parts.rest[a:a + 2 * BLOCK], parts.song[a:a + 2 * BLOCK])))
    write(out, all_); return []


if __name__ == "__main__":
    what = {"make": (make, 4), "check": (check, 2), "stands": (stands, 5), "try": (try_, 6)}.get(sys.argv[1] if len(sys.argv) > 1 else "")
    if not what or len(sys.argv) != what[1] + 2: raise SystemExit(__doc__)
    wrong = what[0](*sys.argv[2:])
    for w in wrong: print("FAILED:", w)
    sys.exit(bool(wrong))
