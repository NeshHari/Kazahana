"""A program that is not the window manager says how fast keys repeat: 1 a second."""
import struct
from wire import Wire

w = Wire()
manager, end = w.bind("river_input_manager_v1"), w.new()
w.send(1, 0, end)
for obj, op, body in w.events():
    if obj == manager and op == 1:  # input_device
        w.send(struct.unpack("<I", body)[0], 2, 1, 1000)  # set_repeat_info
    elif obj == end:
        break
w.send(1, 0, w.new())
next(w.events())
print("said")
