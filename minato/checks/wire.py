"""Just enough of the Wayland wire protocol for programs that ask a compositor for odd things."""
import array, os, socket, struct


class Wire:
    def __init__(self, wait=3.0):
        self.s = socket.socket(socket.AF_UNIX)
        self.s.settimeout(wait)
        self.s.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"]))
        self.buf, self.last, self.globals = b"", 1, {}
        self.files = None  # set to a list to keep the file descriptors that arrive
        reg, done = self.new(), self.new()
        self.reg = reg
        self.send(1, 1, reg)  # wl_display.get_registry
        self.send(1, 0, done)  # wl_display.sync
        for obj, op, body in self.events():
            if obj == reg and op == 0:
                name, n = struct.unpack_from("<II", body)
                self.globals[body[8 : 8 + n - 1].decode()] = name
            elif obj == done:
                break

    def new(self):
        self.last += 1
        return self.last

    def send(self, obj, op, *args, fd=None):
        parts = [struct.pack("<i" if a < 0 else "<I", a) if isinstance(a, int) else struct.pack("<I", len(a) + 1) + a + b"\0" * (4 - len(a) % 4) for a in args]
        body = b"".join(parts)
        with_fd = [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", fd if isinstance(fd, list) else [fd]))] if fd is not None else []
        self.s.sendmsg([struct.pack("<II", obj, (len(body) + 8) << 16 | op) + body], with_fd)

    def bind(self, interface, version=1):
        obj = self.new()
        self.send(self.reg, 0, self.globals[interface], interface.encode(), version, obj)
        return obj

    def events(self):
        while True:
            while len(self.buf) >= 8 and len(self.buf) >= struct.unpack_from("<I", self.buf, 4)[0] >> 16:
                obj, w = struct.unpack_from("<II", self.buf)
                body, self.buf = self.buf[8 : w >> 16], self.buf[w >> 16 :]
                yield obj, w & 0xFFFF, body
            if self.files is None:
                more = self.s.recv(65536)
            else:
                more, files, *_ = socket.recv_fds(self.s, 65536, 16)
                self.files += files
            if not more:
                return
            self.buf += more
