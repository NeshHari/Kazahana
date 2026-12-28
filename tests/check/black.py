#!/usr/bin/env python3
# How many pictures in a film of the screen are black, or bare: one flat colour.
"""On the way from one desktop to another no picture may be black, and only a few bare.

    tests/check/black.py FILM.mp4            a recording of the screen, in any format ffmpeg reads
    tests/check/black.py --from 12 --to 20   only that part of it, in seconds
    tests/check/black.py DIR                 the pictures of watari/examples/film.rs (w-cross-black)
    tests/check/black.py --bare 9 ...        fails if more than 9 bare pictures come in a row
    tests/check/black.py --black 1 ...       allows one black picture in all
    tests/check/black.py --test              tests itself, on made-up pictures

Black: at least nine tenths of the picture. A few lines of console text therefore still count as black,
and are named. Bare: nearly all of it is one other colour, like a desktop on which nothing has been drawn
yet. A dark wallpaper is neither. Exits with 1 if there is too much of either.
"""
import argparse, collections, contextlib, glob, io, os, re, subprocess, sys

W, H = 160, 90
DARK = 10  # of 255: encoding a film can turn 0 into a little more

def kind(rgb):
    """What a picture is: "black", "black with something on it", "bare RRGGBB" or None."""
    dots = len(rgb) // 3
    if not dots: return None
    light = [i for i in range(dots) if max(rgb[i * 3:i * 3 + 3]) > DARK]
    if not light: return "black"
    if len(light) <= dots / 10:
        size = lambda all_: max(all_) - min(all_) < 7
        return "black with a pointer" if size([i % W for i in light]) and size([i // W for i in light]) else "black with something on it"
    seen = collections.Counter(rgb[i:i + 3] for i in range(0, dots * 3, 3))
    most = seen.most_common(1)[0][0]
    near = sum(n for c, n in seen.items() if all(abs(a - b) <= 8 for a, b in zip(c, most)))
    return "bare " + most.hex() if near > 0.97 * dots else None

def over(last, now):
    return now if str(now).endswith(" ms") else last

def runs(pictures):
    """[(first, last, kind, how many)] for each run of black or bare pictures. film.rs leaves out a
    picture that equals the one before, so there "last" is the time of the next different one."""
    out = []
    for at, rgb in pictures:
        k = kind(rgb)
        if k and out and out[-1][4] and out[-1][2].split()[0] == k.split()[0]:
            first, _, old, n, _ = out[-1]
            out[-1] = (first, at, max(old, k, key=len), n + 1, True)
        elif k:
            if out and out[-1][4]: out[-1] = (out[-1][0], over(out[-1][1], at)) + out[-1][2:4] + (False,)
            out.append((at, at, k, 1, True))
        elif out and out[-1][4]:
            out[-1] = (out[-1][0], over(out[-1][1], at)) + out[-1][2:4] + (False,)
    return [r[:4] for r in out]

def film(path, start, end):
    """Yields each picture with its time, scaled down. Pixels are dropped, not averaged, or text would fade away."""
    rate = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=avg_frame_rate", "-of", "csv=p=0", path], capture_output=True, text=True, check=True).stdout.strip().strip(",")
    a, b = (rate.split("/") + ["1"])[:2]
    each = float(b) / float(a)
    cut = (["-ss", str(start)] if start else []) + (["-to", str(end)] if end else [])
    p = subprocess.Popen(["ffmpeg", "-v", "error", *cut, "-i", path, "-map", "0:v:0", "-fps_mode", "cfr", "-vf", f"scale={W}:{H}:flags=neighbor", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], stdout=subprocess.PIPE)
    n = 0
    while len(rgb := p.stdout.read(W * H * 3)) == W * H * 3:
        yield f"{(start or 0) + n * each:.3f} s", rgb
        n += 1
    if p.wait() or not n: sys.exit(f"FAILED: {path} could not be read")

def drawn(folder):
    """The same for the pictures of film.rs, of the new desktop only."""
    all_ = [(int(m[2]), int(m[1]), f) for f in glob.glob(folder + "/*.ppm") if (m := re.search(r"(\d+)-(\d+)\.ppm$", f))]
    if not all_: sys.exit(f"FAILED: there are no pictures in {folder}")
    all_.sort()
    begun = min(ms for d, ms, _ in all_ if d == all_[-1][0])
    for d, ms, f in all_:
        if d != all_[-1][0]: continue
        b = open(f, "rb").read()
        w, h = map(int, b.split(b"\n", 2)[1].split())
        b = b[len(b) - w * h * 3:]
        yield f"{ms - begun} ms", b"".join(b[(y * h // H * w + x * w // W) * 3:][:3] for y in range(H) for x in range(W))

def judge(name, pictures, most_bare, most_black=0):
    found, wrong = runs(pictures), False
    black = sum(n for *_, k, n in found if k.startswith("black"))
    for first, last, k, n in found:
        bad = k.startswith("black") and black > most_black or not k.startswith("black") and most_bare is not None and n > most_bare
        wrong |= bad
        print(f"   {name}: {n} {'picture' if n == 1 else 'pictures'} {k}, {first}{'' if first == last else ' to ' + last}{'  <- wrong' if bad else ''}")
    bare = sum(n for *_, k, n in found if k.startswith("bare"))
    print(f"{'FAILED' if wrong else 'ok'}: {name}: {black} black, {bare} bare")
    return wrong

def test():
    size = W * H
    flat = lambda *c: bytes(c) * size
    wall = b"".join(bytes((x, y * 2, 60)) for y in range(H) for x in range(W))
    night = b"".join(bytes((8 + x // 6, 12 + y // 5, 30 + x // 4)) for y in range(H) for x in range(W))
    text = bytearray(flat(0, 0, 0)); text[W * 3 * 2:W * 3 * 2 + 150] = b"\xaa" * 150
    arrow = bytearray(flat(0, 0, 0)); arrow[W * 3 * 9 + 90:W * 3 * 9 + 99] = arrow[W * 3 * 11 + 90:W * 3 * 11 + 96] = b"\xff" * 9
    arrow = bytes(arrow[:W * H * 3])
    window = bytearray(flat(16, 19, 30)); window[:size] = b"\x90" * size
    assert kind(flat(0, 0, 0)) == kind(flat(3, 2, 4)) == "black"
    assert kind(bytes(text)) == "black with something on it"
    assert kind(flat(16, 19, 30)) == "bare 10131e", "the ground of a dark theme is not black"
    assert kind(wall) is kind(night) is kind(bytes(window)) is None
    way = [wall, flat(0, 0, 0), bytes(text), wall, flat(16, 19, 30), flat(16, 19, 31), wall]
    assert runs(enumerate(way)) == [(1, 2, "black with something on it", 2), (4, 5, "bare 10131e", 2)], runs(enumerate(way))
    assert runs(enumerate([flat(0, 0, 0), wall, flat(0, 0, 0)])) == [(0, 0, "black", 1), (2, 2, "black", 1)]
    assert kind(arrow) == "black with a pointer"
    once = [("0", wall), ("1", flat(0, 0, 0)), ("2", wall)]
    with contextlib.redirect_stdout(io.StringIO()):
        assert judge("one", once, None) and not judge("one that is allowed", once, None, 1) and judge("two, one with a pointer", once + [("3", arrow), ("4", wall)], None, 1)
    print("ok: black.py tells black, text on the console, one flat colour and a dark wallpaper apart")

if __name__ == "__main__":
    a = argparse.ArgumentParser(); a.add_argument("films", nargs="*"); a.add_argument("--test", action="store_true")
    a.add_argument("--from", dest="start", type=float, default=0); a.add_argument("--to", dest="end", type=float); a.add_argument("--bare", type=int); a.add_argument("--black", type=int, default=0)
    a = a.parse_args()
    if a.test: test(); sys.exit()
    if not a.films: sys.exit("black.py FILM...")
    sys.exit(any([judge(os.path.basename(f.rstrip("/")), drawn(f) if os.path.isdir(f) else film(f, a.start, a.end), a.bare, a.black) for f in a.films]))
