"""Prints where the text cursor is, as Minato tells a window manager: caret X Y WIDTH HEIGHT, or gone."""
import struct
from wire import Wire

w = Wire(wait=120)
looks = w.bind("minato_looks_v1", 1)
for obj, op, b in w.events():
    if obj == looks and op == 0:
        print("caret", *struct.unpack("<4i", b), flush=True)
    elif obj == looks and op == 1:
        print("gone", flush=True)
