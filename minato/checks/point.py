"""A virtual pointer (zwlr_virtual_pointer_manager_v1, version 2), moved by lines on its input:

  on SCREEN          from here on one that is for that screen alone
  to X Y OF_X OF_Y   there
  by X Y             so much further
  press, release     its left button
  wrong axis, wrong source    what the protocol forbids"""
import struct, sys
from wire import Wire

w = Wire()
registry, done = w.new(), w.new()
w.send(1, 1, registry)
w.send(1, 0, done)
numbers, outputs = [], {}
text = lambda b: b[4 : 3 + struct.unpack_from("<I", b)[0]].decode()


def hear(until):
    for obj, op, b in w.events():
        if obj == registry and op == 0 and text(b[4:]) == "wl_output":
            numbers.append(struct.unpack_from("<I", b)[0])
        elif obj in outputs and op == 4:
            outputs[obj] = text(b)
        elif obj == 1 and op == 0:
            sys.exit(f"error {struct.unpack_from('<II', b)[1]}")
        elif obj == until:
            return


hear(done)
for n in numbers:
    o = w.new()
    w.send(registry, 0, n, b"wl_output", 4, o)
    outputs[o] = ""
manager = w.bind("zwlr_virtual_pointer_manager_v1", 2)
hand = w.new()
w.send(manager, 0, 0, hand)


def sync():
    s = w.new()
    w.send(1, 0, s)
    hear(s)


sync()
for line in sys.stdin:
    what, *about = line.split()
    if what == "on":
        hand = w.new()
        w.send(manager, 2, 0, next(o for o, name in outputs.items() if name == about[0]), hand)
    elif what == "to":
        w.send(hand, 1, 0, *map(int, about))
    elif what == "by":
        w.send(hand, 0, 0, *(round(float(a) * 256) for a in about))
    elif what in ("press", "release"):
        w.send(hand, 2, 0, 0x110, int(what == "press"))
    else:
        # nothing after it: Minato closes the connection once it has sent the error
        w.send(hand, *((3, 0, 7, 256) if about == ["axis"] else (5, 9)))
        hear(None)
    w.send(hand, 4)
    sync()
    print("done", flush=True)
