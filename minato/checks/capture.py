"""Films a screen, a window or the pointer through ext-image-copy-capture, without a Wayland library.

  capture.py list                               every window: its name, program and title
  capture.py film WHAT SECONDS [OUT.png [pointer]]   WHAT: a window's title, screen:NAME, or
                                                    wlr:NAME for a screen by wlr-screencopy
  capture.py pointer WHAT SECONDS [OUT.png]     where the pointer is on it, and its picture
  capture.py lock COLOUR WHAT...                locks and unlocks while it films: may COLOUR be seen?
  capture.py sizes COLOUR WHAT STOP             films a window of one colour that changes its size,
                                                until there is a file STOP:
                                                does every picture have it in all its corners?
  capture.py wrong WHAT                         what a badly written program does

A film uses one buffer over and over and never reports damage of its own, so what is in it at
the end is right only if Minato reported and copied every change. With GBM=PATH_OF_LIBGBM the
buffer is a dmabuf, which needs a real card (not for wlr:)."""
import ctypes, mmap, os, struct, subprocess, sys, time
from wire import Wire

u = lambda b, n=1: struct.unpack_from("<" + "I" * n, b)


def text(b):
    n = u(b)[0]
    return b[4 : 4 + n - 1].decode()


class Film:
    def __init__(self):
        self.w = w = Wire()
        w.s.settimeout(0.05)
        self.outputs, self.windows, self.on = {}, {}, {}
        # all screens, not only the last one
        reg = w.new()
        w.send(1, 1, reg)
        self.on[reg] = lambda op, b: op == 0 and text(b[4:]) == "wl_output" and self.output(reg, u(b)[0])
        self.shm = w.bind("wl_shm")
        self.manager = w.bind("ext_image_copy_capture_manager_v1")
        self.of_screens = w.bind("ext_output_image_capture_source_manager_v1")
        self.of_windows = w.bind("ext_foreign_toplevel_image_capture_source_manager_v1")
        self.on[w.bind("ext_foreign_toplevel_list_v1")] = lambda op, b: op == 0 and self.window(u(b)[0])
        self.round(), self.round()

    def output(self, reg, name):
        o = self.w.new()
        self.w.send(reg, 0, name, b"wl_output", 4, o)
        self.on[o] = lambda op, b: op == 4 and self.outputs.__setitem__(text(b), o)

    def window(self, h):
        about = self.windows[h] = {}
        names = {2: "title", 3: "app", 4: "name"}
        self.on[h] = lambda op, b: about.__setitem__(names[op], text(b)) if op in names else about.__setitem__("closed", op == 0)

    def round(self):
        done, end = self.w.new(), []
        self.w.send(1, 0, done)
        self.on[done] = lambda op, b: end.append(1)
        self.listen(lambda: end, 5)

    def listen(self, end, seconds):
        until = time.monotonic() + seconds
        while not end() and time.monotonic() < until:
            try:
                for obj, op, body in self.w.events():
                    if obj == 1 and op == 0:
                        print("error", u(body, 2)[1], flush=True)
                        sys.exit(0)
                    if obj in self.on:
                        self.on[obj](op, body)
                    if end() or time.monotonic() > until:
                        break
                else:
                    sys.exit("Minato is gone")
            except TimeoutError:
                pass

    def source(self, what):
        s = self.w.new()
        if what.startswith("screen:"):
            self.w.send(self.of_screens, 0, s, self.outputs[what[7:]])
        else:
            self.w.send(self.of_windows, 0, s, next(h for h, a in self.windows.items() if a.get("title") == what))
        return s

    def card_buffer(self, width, height):
        """A dmabuf in a modifier that Minato said it can fill."""
        gbm = ctypes.CDLL(os.environ["GBM"])
        for f in ("gbm_create_device", "gbm_bo_create", "gbm_bo_create_with_modifiers", "gbm_bo_map"):
            getattr(gbm, f).restype = ctypes.c_void_p
        gbm.gbm_bo_get_modifier.restype = ctypes.c_uint64
        kind = 0x34325258  # XR24
        mods = self.card[kind]
        node = next(n for n in sorted(os.listdir("/dev/dri"), reverse=True) if n.startswith("renderD"))
        dev = ctypes.c_void_p(gbm.gbm_create_device(os.open("/dev/dri/" + node, os.O_RDWR | os.O_CLOEXEC)))
        some = [m for m in mods if m != 0x00FFFFFFFFFFFFFF]
        bo = some and gbm.gbm_bo_create_with_modifiers(dev, width, height, kind, (ctypes.c_uint64 * len(some))(*some), len(some))
        bo = ctypes.c_void_p(bo or gbm.gbm_bo_create(dev, width, height, kind, 4))
        mod = gbm.gbm_bo_get_modifier(bo) if some else 0x00FFFFFFFFFFFFFF
        assert bo.value and gbm.gbm_bo_get_plane_count(bo) == 1
        maker, params, b = self.w.bind("zwp_linux_dmabuf_v1", 3), self.w.new(), self.w.new()
        self.w.send(maker, 1, params)
        fd = gbm.gbm_bo_get_fd(bo)
        self.w.send(params, 1, 0, gbm.gbm_bo_get_offset(bo, 0), gbm.gbm_bo_get_stride(bo), mod >> 32, mod & 0xFFFFFFFF, fd=fd)
        self.w.send(params, 3, b, width, height, kind, 0)
        self.w.send(params, 0)
        os.close(fd)

        def pixels():
            stride, data = ctypes.c_uint32(), ctypes.c_void_p()
            at = gbm.gbm_bo_map(bo, 0, 0, width, height, 1, ctypes.byref(stride), ctypes.byref(data))
            return b"".join(ctypes.string_at(at + y * stride.value, width * 4) for y in range(height))

        self.pixels, self.format = pixels, 1
        print("in the card's memory, laid out as %x, one of %d ways" % (mod, len(mods)), flush=True)
        return b

    def buffer(self, width, height):
        self.pixels = lambda: self.memory[:]
        fd = os.memfd_create("picture")
        os.ftruncate(fd, width * height * 4)
        pool, b = self.w.new(), self.w.new()
        self.w.send(self.shm, 0, pool, width * height * 4, fd=fd)
        self.w.send(pool, 0, b, 0, width, height, width * 4, self.format)
        self.w.send(pool, 1)
        self.memory = mmap.mmap(fd, width * height * 4)
        os.close(fd)
        return b

    def session(self, s, out=None, say=print):
        w = self.w
        self.size, self.buf, self.over, self.frame, self.formats, self.count, self.format = None, None, False, None, [], 0, 0

        def told(op, b):
            if op == 0:
                self.size, self.formats, self.card = u(b, 2), [], {}
            elif op == 1:
                self.formats.append(u(b)[0])
            elif op == 3:
                self.card[u(b)[0]] = struct.unpack_from("<%dQ" % (u(b[4:])[0] // 8), b, 8)
            elif op == 4:
                self.format = self.formats[0]
                say("size %dx%d" % self.size)
                self.buf = None
                if self.frame is None:
                    ask()
            elif op == 5:
                self.over = True
                say("stopped")

        def ask():
            f = self.frame = w.new()
            w.send(s, 0, f)
            if self.buf is None:
                self.buf = (self.card_buffer if "GBM" in os.environ else self.buffer)(*self.size)
                w.send(f, 2, 0, 0, *self.size)
            w.send(f, 1, self.buf)
            w.send(f, 3)
            # what this frame goes into, also when another size is told before it comes
            self.into = (self.size, self.pixels)
            changed = []

            def got(op, b):
                if op == 1:
                    changed.append(struct.unpack("<4i", b))
                elif op == 3:
                    self.count += 1
                    say("frame changed %d of %d" % (sum(c[2] * c[3] for c in changed), self.size[0] * self.size[1]))
                elif op == 4:
                    say("failed %d" % u(b))
                if op in (3, 4):
                    w.send(f, 0)
                    self.frame = None
                    if op == 4 and u(b)[0] != 1:
                        self.over = True
                    elif not self.over:
                        ask()

            self.on[f] = got

        self.on[s] = told

    def wlr(self, name, pointer, say=print):
        """The same of a screen, through wlr-screencopy."""
        w, first = self.w, True
        manager = w.bind("zwlr_screencopy_manager_v1", 3)
        self.size, self.buf, self.over, self.count, self.format = None, None, False, 0, 1

        def ask():
            nonlocal first
            f = w.new()
            w.send(manager, 0, f, pointer, self.outputs[name])
            changed = []

            def got(op, b):
                nonlocal first
                if op == 0:
                    size = u(b, 4)
                    if size[1:3] != self.size:
                        self.size, self.buf = size[1:3], None
                elif op == 6:
                    self.buf = self.buf or self.buffer(*self.size)
                    w.send(f, 0 if first else 2, self.buf)
                    first = False
                elif op == 4:
                    changed.append(u(b, 4))
                elif op == 2:
                    self.count += 1
                    say("frame changed %d of %d" % (sum(c[2] * c[3] for c in changed), self.size[0] * self.size[1]))
                elif op == 3:
                    say("failed")
                    self.over = True
                if op in (2, 3):
                    w.send(f, 1)
                    self.over or ask()

            self.on[f] = got

        ask()

    def film(self, what, pointer=0, say=print):
        if what.startswith("wlr:"):
            return self.wlr(what[4:], pointer, say)
        of, s = self.source(what), self.w.new()
        self.w.send(self.manager, 0, s, of, pointer)
        self.session(s, say=say)
        return s

    def save(self, out):
        if out and self.buf:
            subprocess.run(["magick", "-size", "%dx%d" % self.size, "-depth", "8", "bgra:-", *(["-alpha", "off"] if self.format else []), out], input=self.pixels(), check=True)


f = Film()
kind, args = sys.argv[1], sys.argv[2:]
say = lambda *a: print(*a, flush=True)
if kind == "list":
    for a in f.windows.values():
        say(a["name"], a["app"] or "-", a["title"])
elif kind == "film":
    f.film(args[0], int(args[3:] == ["pointer"]), say if args[2:] else lambda *a: None)
    # for that long, or until somebody makes a file there
    f.listen(lambda: f.over or args[2:] and os.path.exists(args[2] + ".stop"), float(args[1]))
    f.save(args[2] if args[2:] else None)
    say("frames", f.count)
elif kind == "pointer":
    p = f.w.bind("wl_seat", 5)
    pointer = f.w.new()
    f.w.send(p, 0, pointer)
    of, c, s = f.source(args[0]), f.w.new(), f.w.new()
    f.w.send(f.manager, 1, c, of, pointer)
    f.on[c] = lambda op, b: say(["enter", "leave", "position", "hotspot"][op], *(struct.unpack("<%di" % (len(b) // 4), b)))
    f.w.send(c, 1, s)
    f.session(s, say=say)
    f.listen(lambda: f.over, float(args[1]))
    f.save(args[2] if args[2:] else None)
elif kind == "lock":
    # All of it goes over one connection. A picture that arrives after the answer to a request made
    # after the lock was therefore taken after the lock.
    colour = bytes.fromhex(args[0])[::-1]
    for what in args[1:]:
        before = late = again = other = 0
        for n in range(8):
            f = Film()
            locker = f.w.bind("ext_session_lock_manager_v1")
            f.locked = False
            seen = []
            f.film(what, 0, lambda *a: seen.append((f.locked, str(a[0]), bool(f.buf) and colour in f.memory[:])))
            # The first time before there is any picture, then while the second one is drawn, read back or sent.
            n and f.listen(lambda: any(s[1].startswith("frame") for s in seen), 2)
            f.listen(lambda: False, n * 0.005)
            lock, done, told = f.w.new(), f.w.new(), []
            f.w.send(locker, 1, lock)
            f.on[lock] = lambda op, b: told.append(op)
            f.w.send(1, 0, done)
            f.on[done] = lambda op, b: setattr(f, "locked", True)
            f.listen(lambda: told, 5)
            f.listen(lambda: False, 0.4)
            frames = [s for s in seen if s[1].startswith("frame")]
            before += sum(not s[0] for s in frames)
            late += sum(s[0] and s[2] for s in frames)
            other += sum(s[0] and not s[2] for s in frames)
            assert told == [0], "the lock was refused"
            seen.clear()
            f.w.send(lock, 2)
            f.locked = False
            f.listen(lambda: any(s[2] for s in seen), 2)
            again += any(s[2] for s in seen)
        say("%s: %s before, %d of the desktop while locked, %s of the lock, %d of 8 go on after it" % (what, "some" if before else "none", late, "some" if other else "none", again))
elif kind == "sizes":
    colour, sizes, torn = bytes.fromhex(args[0])[::-1], [], []

    def look(*a):
        if str(a[0]).startswith("frame"):
            (w, h), data = f.into[0], f.into[1]()
            sizes.append((w, h))
            # near the four corners, as the window has its title in the middle
            corners = [data[(y * w + x) * 4 :][:3] == colour for x in (4, w - 5) for y in (4, h - 5)]
            if not all(corners):
                torn.append("%dx%d %s" % (w, h, corners))
    f.film(args[1], 0, look)
    f.listen(lambda: f.over or os.path.exists(args[2]), 120)
    changes = sum(a != b for a, b in zip(sizes, sizes[1:]))
    say("%s changes of size, %s" % ("many" if changes >= 8 else changes, "torn: " + " ".join(torn) if torn else "every picture whole"))
elif kind == "wrong":
    def one(what):
        global f
        f = Film()
        of, s, fr = f.source(args[0]), f.w.new(), f.w.new()
        f.w.send(f.manager, 0, s, of, 7 if what == "option" else 0)
        if what == "option":
            return f.listen(lambda: False, 0.4)
        f.w.send(s, 0, fr)
        f.format = 0  # ARGB8888: with alpha
        f.on[fr] = lambda op, b: op == 4 and say(what, "failed", *u(b))
        b = f.buffer(8, 8)
        if what == "size":
            f.w.send(fr, 1, b)
            f.w.send(fr, 3)
        elif what == "damage":
            f.w.send(fr, 2, -1, 0, 5, 5)
        elif what == "nothing":
            f.w.send(fr, 3)
        elif what == "twice":
            f.w.send(s, 0, f.w.new())
        elif what == "gone":
            # destroys everything at once while a picture is on its way
            b = f.buffer(*map(int, args[1].split("x")))
            f.w.send(fr, 1, b)
            f.w.send(fr, 3)
            for obj, op in ((fr, 0), (b, 0), (s, 1)):
                f.w.send(obj, op)
            say("gone")
        f.listen(lambda: False, 0.4)
    for what in args[2:]:
        if os.fork() == 0:
            sys.stdout.write(what + ": ")
            one(what)
            sys.stdout.flush()
            os._exit(0)
        os.wait()
