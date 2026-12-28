# Finds pointers in pictures, for tests/check/w-pointer.
#   sees PICTURE.ppm THEME X Y SHAPE...    whether the picture has one of these shapes of that pointer theme with
#                                          its tip at X, Y; prints the best match and how much of it is there, 0 to 1.
#                                          DOTS=30: at that size, as on a screen with a scale of 1.25
#   scaled PICTURE.ppm THEME X Y SHAPE...  the same, but shrunk to DOTS from a larger picture, as niri and Hyprland do
#   other THEME THEME                      whether the arrows of two themes differ
#   make FOLDER                            makes a foreign pointer theme: a square of one colour, in two sizes,
#                                          only under the arrow's older name
import os, struct, sys

def ppm(name):
    d = open(name, "rb").read(); f, at = [], 0
    while len(f) < 4:
        e = at
        while d[e:e + 1] not in (b" ", b"\n"): e += 1
        f.append(d[at:e]); at = e + 1
    return int(f[1]), int(f[2]), d[at:]

def pictures(name, size=24):
    """The pictures in a cursor file at this size, one for each frame: (width, height, tip, pixels)."""
    d = open(name, "rb").read(); head, count = struct.unpack_from("<4xI4xI", d)
    for i in range(count):
        kind, of, at = struct.unpack_from("<3I", d, head + 12 * i)
        if kind != 0xfffd0002 or of != size: continue
        long, w, h, x, y = struct.unpack_from("<I12x4I", d, at)
        yield w, h, (x, y), d[at + long:at + long + 4 * w * h]

def smaller(one, k):
    """A picture scaled by k, below 1: each pixel is the mean of the pixels it covers."""
    w, h, (tx, ty), d = one; W, H = int(w * k), int(h * k); out = bytearray()
    for y in range(H):
        for x in range(W):
            xs, ys = range(int(x / k), max(int(x / k) + 1, int((x + 1) / k))), range(int(y / k), max(int(y / k) + 1, int((y + 1) / k)))
            some = [d[4 * (min(j, h - 1) * w + min(i, w - 1)):][:4] for i in xs for j in ys]
            out += bytes(sum(c[n] for c in some) // len(some) for n in range(4))
    return W, H, (round(tx * k), round(ty * k)), bytes(out)

def like(screen, one, X, Y, off=6):
    """The share of its pixels found on the screen. An opaque pixel has to have its colour. Through a
    translucent one, as in glass, the background may show, but no more than its alpha lets through."""
    (W, H, s), (w, h, (tx, ty), d) = screen, one; full, thin = [], []
    for y in range(h):
        for x in range(w):
            b, g, r, a = d[4 * (y * w + x):][:4]; i, j = X - tx + x, Y - ty + y
            if a < 110 or not (0 <= i < W and 0 <= j < H): continue
            (full if a >= 235 else thin).append(all(c - off <= p <= c + 255 - a + off for p, c in zip(s[3 * (j * W + i):][:3], (r, g, b))))
    of = full if len(full) >= 60 else full + thin
    return sum(of) / len(of) if len(of) >= 40 else 0

what, args, dots = sys.argv[1], sys.argv[2:], int(os.environ.get("DOTS", 24))
if what == "sees":
    screen, (X, Y), best = ppm(args[0]), map(int, args[2:4]), (0, "nothing")
    for shape in args[4:]:
        for one in pictures(f"{args[1]}/cursors/{shape}", dots):
            best = max(best, *((like(screen, one, X + i, Y + j), shape) for i in (-1, 0, 1) for j in (-1, 0, 1)))
    print(f"{best[1]} {best[0]:.2f}"); sys.exit(best[0] < .9)
elif what == "scaled":
    screen, (X, Y), best = ppm(args[0]), map(int, args[2:4]), (0, "nothing")
    for shape in args[4:]:
        one = smaller(next(pictures(f"{args[1]}/cursors/{shape}", 48)), dots / 48)
        best = max(best, *((like(screen, one, X + i, Y + j, 40), shape) for i in (-1, 0, 1) for j in (-1, 0, 1)))
    print(f"{best[1]} {best[0]:.2f}"); sys.exit(best[0] < .85)
elif what == "make":
    os.makedirs(f"{args[0]}/cursors"); name = os.path.basename(args[0])
    open(f"{args[0]}/index.theme", "w").write(f"[Icon Theme]\nName={name}\n")
    sizes, body = (24, 32), b""; head = struct.pack("<4s3I", b"Xcur", 16, 0x10000, len(sizes)); at = 16 + 12 * len(sizes)
    for n in sizes:
        head += struct.pack("<3I", 0xfffd0002, n, at + len(body))
        body += struct.pack("<9I", 36, 0xfffd0002, n, 1, n, n, 0, 0, 0) + bytes((200, 20, 230, 255)) * (n * n)
    open(f"{args[0]}/cursors/left_ptr", "wb").write(head + body)
elif what == "other":
    a, b = (next(pictures(f"{t}/cursors/default")) for t in args); sys.exit(a == b)
