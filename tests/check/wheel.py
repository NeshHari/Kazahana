#!/usr/bin/env python3
"""The mouse wheel, for checks: wheel.py STEPS [ACROSS] turns it that many steps down (up if negative)
or sideways, where the pointer is. It connects to the compositor directly, as a separate mouse."""
import os, socket, struct, sys, time
s = socket.socket(socket.AF_UNIX); s.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"])); s.settimeout(5)
def send(to, what, body=b""): s.sendall(struct.pack("=IHH", to, what, 8 + len(body)) + body)
def word(t): b = t.encode() + b"\0"; return struct.pack("=I", len(b)) + b.ljust((len(b) + 3) // 4 * 4, b"\0")
held = b""
def until(done):
    """Reads until the compositor has answered this sync; returns {interface: (number, version)}."""
    global held
    send(1, 0, struct.pack("=I", done)); found = {}
    while True:
        while len(held) >= 8 and len(held) >= (n := struct.unpack("=H", held[6:8])[0]):
            to, what, _ = struct.unpack("=IHH", held[:8]); body, held = held[8:n], held[n:]
            if to == done: return found
            if to == 1 and what == 0: sys.exit("the compositor does not take it: %r" % body)
            if to == 2 and what == 0: name, size = struct.unpack("=II", body[:8]); found[body[8:7 + size].decode()] = name
        held += s.recv(65536)
send(1, 1, struct.pack("=I", 2)); there = until(3)
who = "zwlr_virtual_pointer_manager_v1"
send(2, 0, struct.pack("=I", there[who]) + word(who) + struct.pack("=II", 1, 4)); send(4, 0, struct.pack("=II", 0, 5)); until(6)
down, across = int(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 0
for axis, n in ((0, down), (1, across)):
    for _ in range(abs(n)):
        way = 1 if n > 0 else -1
        send(5, 5, struct.pack("=I", 0)); send(5, 7, struct.pack("=IIii", int(time.monotonic() * 1000) & 0xffffffff, axis, way * 15 * 256, way)); send(5, 4); time.sleep(0.05)
until(7); time.sleep(0.1)
