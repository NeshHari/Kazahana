# film.py QMP OUT : saves every new frame of the guest's graphics card as
# OUT/MILLISECONDS-0.ppm, until the file OUT/stop exists.
# film.py press QMP KEY... : presses these keys together, for HOLD=300 ms.
# film.py key QMP KEY true|false : one key goes down, or comes up.
# film.py judge OUT [DRAWN] : judges a crossing. DRAWN is when the new island was drawn, in the same
# milliseconds, if it was. Until then the picture of the old desktop may stay on the screen all the
# time. Or the screen is empty for a while (black, or one colour with the pointer on it), and then has
# to show that picture again. Anything else is the picture at a wrong scale or place.
import glob, hashlib, json, os, socket, sys, time

def talk(door):
    s = socket.socket(socket.AF_UNIX); s.connect(door); f = s.makefile("rw")
    def ask(**k):
        f.write(json.dumps(k) + "\n"); f.flush()
        while True:
            a = json.loads(f.readline())
            if "event" not in a: return a
    f.readline(); ask(execute="qmp_capabilities")
    return ask

def press(door, *keys):
    """Presses keys together, by their names on a US keyboard."""
    a = talk(door)(execute="send-key", arguments={"keys": [{"type": "qcode", "data": k} for k in keys], "hold-time": int(os.environ.get("HOLD", 300))})
    if "error" in a: sys.exit(f"FAILED: {a}")
    time.sleep(.5)

def key(door, name, down):
    """One key goes down, "true", or comes up, "false"."""
    a = talk(door)(execute="input-send-event", arguments={"events": [{"type": "key", "data": {"down": down == "true", "key": {"type": "qcode", "data": name}}}]})
    if "error" in a: sys.exit(f"FAILED: {a}")

def film(door, out):
    ask = talk(door)
    tmp, last = out + "/now", None
    while not os.path.exists(out + "/stop"):
        t = time.time()
        if "error" not in ask(execute="screendump", arguments={"filename": tmp}):
            b = open(tmp, "rb").read(); h = hashlib.md5(b).digest()
            if h != last: last = h; open(f"{out}/{int(t * 1000)}-0.ppm", "wb").write(b)
        time.sleep(max(0, .008 - (time.time() - t)))
    os.remove(tmp)

def pointer(p):
    """The size of the pointer in pixels, on a desktop that is otherwise one colour."""
    w, h, d = p; ground = d[:3]
    at = [i for i in range(w * h) if d[3 * i:3 * i + 3] != ground]
    return max(max(i % w for i in at) - min(i % w for i in at), max(at) // w - min(at) // w) + 1 if at else 0

def judge(out, drawn=None):
    from cross import apart, flat, read
    films = sorted(glob.glob(out + "/*-0.ppm")); began = int(os.path.basename(films[0])[:-6])
    pics = [(int(os.path.basename(f)[:-6]) - began, read(f)) for f in films]
    gap = next((i for i, (_, p) in enumerate(pics) if flat(p)), None)
    if gap == 0: sys.exit("FAILED: the screen was empty at the start")
    if gap is None:
        first = pics[0][1]
        if drawn is None or apart(pics[-1][1], first) < .02: sys.exit("FAILED: the old desktop never went away")
        held = [(ms, p) for ms, p in pics if ms < int(drawn) - began]
        off = [ms for ms, p in held if apart(p, first) >= .02]
        if off: sys.exit(f"FAILED: with no empty picture, {len(off)} are not the old desktop where it was, after {off} ms")
        print(f"   ok: no empty picture; the old desktop stood where it was in all {len(held)} pictures until the new one was drawn")
        return
    # The last picture of the old desktop has to match the first: no window was seen closing.
    if apart(pics[gap - 1][1], pics[0][1]) > .1: sys.exit("FAILED: the desktop was not covered while its windows closed")
    still, pics = pics[gap - 1][1], pics[gap:]
    same = [apart(p, still) < .02 for _, p in pics]
    if True not in same: sys.exit("FAILED: the still picture never came back over the new desktop")
    # After the last match the island lifts the picture, so the rest does not count.
    end = len(same) - same[::-1].index(True); pics, same = pics[:end], same[:end]
    off = [ms for (ms, p), s in zip(pics, same) if not s and not flat(p)]
    # Until that picture is there only the pointer shows, and its size must not change.
    sizes = {ms: pointer(p) for ms, p in pics if flat(p)}; sizes = {ms: n for ms, n in sizes.items() if 0 < n < 100}
    off += [ms for ms, n in sizes.items() if n > 1.4 * min(sizes.values())]
    empty = [ms for ms, p in pics if flat(p)]
    print(f"   {len(empty)} empty pictures, after {empty} ms, before the still one is back; {len(off)} at a wrong scale or place{f', after {off} ms' if off else ''}")
    if off: sys.exit("FAILED: the picture is not where the desktop was, or has another size")

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../check"))
judge(*sys.argv[2:]) if sys.argv[1] == "judge" else press(*sys.argv[2:]) if sys.argv[1] == "press" else key(*sys.argv[2:]) if sys.argv[1] == "key" else film(*sys.argv[1:])
