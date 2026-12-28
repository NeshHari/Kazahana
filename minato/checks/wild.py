"""Clients and window managers no one should meet: they know every protocol Minato offers from its
XML file and send what is right, what is nearly right and what is broken, in any order.

    wild.py client SEED REQUESTS [AT_ONCE]     on the Minato of WAYLAND_DISPLAY
    wild.py manager SEED [HOW]                 as the window manager: any, slow, stuck, dying
    wild.py heal [SECONDS [COLOUR]]            locks, or takes over a lock that was left on, and opens it

The same seed makes the same choices as far as Minato answers in the same order. The last line of
`client` says how many requests went out before Minato closed a connection, and what it said."""
import array, collections, fcntl, glob, os, pwd, random, shutil, signal, socket, struct, subprocess, sys, time
import xml.etree.ElementTree as ET

here = os.path.dirname(os.path.abspath(__file__))
Arg = collections.namedtuple("Arg", "name kind iface null enum")
Msg = collections.namedtuple("Msg", "name op since args end")


def read_protocols():
    """The files Minato was built from: cargo keeps them where it keeps the sources."""
    home = os.environ.get("CARGO_HOME") or os.path.join(pwd.getpwuid(os.getuid()).pw_dir, ".cargo")
    places = [f"{home}/registry/src/*/wayland-server-0.31*/wayland.xml", f"{home}/registry/src/*/wayland-protocols-*/**/*.xml", f"{here}/../protocols/*.xml"]
    files = [f for p in places for f in sorted(glob.glob(p, recursive=True))]
    protocols, enums = {}, {}
    for f in files:
        for i in ET.parse(f).getroot().iter("interface"):
            name, sides = i.get("name"), {"request": [], "event": []}
            for m in i:
                if m.tag in sides:
                    args = [Arg(a.get("name"), a.get("type"), a.get("interface"), a.get("allow-null") == "true", a.get("enum")) for a in m.iter("arg")]
                    sides[m.tag].append(Msg(m.get("name"), len(sides[m.tag]), int(m.get("since", 1)), args, m.get("type") == "destructor"))
                elif m.tag == "enum":
                    enums[name, m.get("name")] = [int(e.get("value"), 0) for e in m.iter("entry")]
            protocols[name] = sides["request"], sides["event"]
    if "wl_surface" not in protocols or "xdg_toplevel" not in protocols:
        sys.exit(f"no protocol files under {home}/registry: is Minato built here?")
    return protocols, enums


PROTOCOLS, ENUMS = read_protocols()
BY_NAME = {(i, m.name): m for i, (reqs, _) in PROTOCOLS.items() for m in reqs}
MAX, MIN = 2**31 - 1, -(2**31)
NUMBERS = [0, 1, -1, 2, 3, 7, 16, 100, 255, 256, 640, 1000, 4096, 16384, 65535, 65536, 1 << 24, 1 << 30, MAX - 1, MAX, MIN, MIN + 1]
STRINGS = [b"", b"a", b"light", b"../../../etc/passwd", b"%s%n%x", "漢字 🚢 \u202e".encode(), b"\xff\xfe\xc0\x80", b"x" * 200, b"y" * 3900, b"text/plain", b"text/plain;charset=utf-8"]
W, H = 512, 400
# With random arguments these nearly always get the client disconnected, so they are sent less often.
TOUCHY = set("""create_buffer create_pool resize ack_configure get_toplevel_decoration key modifiers set_buffer_scale set_destination set_source
    get_shell_surface get_layer_surface get_xdg_surface get_lock_surface get_popup get_subsurface get_fractional_scale get_viewport set_parent set_size set_user_time
    set_app_id set_serial set_surface commit_token construct invert create_params add create create_immed set_buffer_transform attach place_above place_below""".split())


def memory(size, colour=0xFF88CCAA):
    fd = os.memfd_create("wild")
    os.write(fd, struct.pack("<I", colour) * (max(0, size) // 4))
    return fd


class Gone(Exception):
    """Minato closed this client's connection."""


def worked(pid):
    """The CPU time of Minato's main thread, in seconds."""
    used = open(f"/proc/{pid}/task/{pid}/stat").read().rsplit(")", 1)[1].split()[11:13]
    return sum(map(int, used)) / os.sysconf("SC_CLK_TCK")


def door(client):
    """The process at the other end: Minato."""
    return struct.unpack("3i", client.s.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))[0]


class Fell(Exception):
    """Minato is gone, or does not answer."""


class Client:
    def __init__(self, dice, bad=0.0, reads=True, acks=True):
        self.dice, self.bad, self.reads, self.acks = dice, 0, reads, acks
        self.s = socket.socket(socket.AF_UNIX)
        self.s.settimeout(10)
        self.s.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"]))
        self.out, self.fds, self.buf, self.last, self.free = b"", [], b"", 1, []
        self.objs, self.kinds, self.dead, self.serials, self.names = {1: ("wl_display", 1)}, collections.defaultdict(list), [], [0], []
        self.sent = self.unsure = 0
        self.over = False
        self.error, self.events_seen = None, collections.Counter()
        self.sizes, self.keymap, self.hooks = {}, None, {}
        self.reg = self.call(1, "get_registry")
        self.greet()
        self.bad = bad

    # ---- the wire

    def flush(self):
        fds, self.fds, out, self.out = self.fds, [], self.out, b""
        try:
            while out:
                self.s.settimeout(3)
                n = self.s.sendmsg([out], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", fds))] if fds else [])
                for f in fds:
                    os.close(f)
                fds, out = [], out[n:]
        except OSError:
            for f in fds:
                os.close(f)
            if not self.over:  # what it reads now may need an answer, which ends up here again
                self.over = True
                self.listen(0)
            raise Gone(self.error)
        self.sent += self.unsure
        self.unsure = 0

    def listen(self, wait=0.0):
        """Reads what has come in; waits up to that long for the first of it."""
        self.s.settimeout(wait) if wait else self.s.setblocking(False)
        try:
            while True:
                more, anc, _, _ = self.s.recvmsg(1 << 16, 1024)
                for _, _, data in anc:
                    got = array.array("i")
                    got.frombytes(data[: len(data) // 4 * 4])
                    for f in got:
                        if self.keymap is None:
                            self.keymap = f
                        else:
                            os.close(f)
                if not more:
                    raise Gone(self.error)
                self.buf += more
                self.s.setblocking(False)
        except (BlockingIOError, TimeoutError):
            pass
        except ConnectionError:
            self.take()
            raise Gone(self.error)
        finally:
            self.take()

    def take(self):
        at = 0
        while len(self.buf) - at >= 8:
            obj, w = struct.unpack_from("<II", self.buf, at)
            if len(self.buf) - at < w >> 16:
                break
            body = self.buf[at + 8 : at + (w >> 16)]
            at += w >> 16
            try:
                self.event(obj, w & 0xFFFF, body)
            except (IndexError, struct.error):
                pass  # meant for the object that had this id before
        self.buf = self.buf[at:]

    def event(self, obj, op, body):
        iface, version = self.objs.get(obj) or next(((i, v) for o, i, v in self.dead if o == obj), (None, 0))
        if iface is None:
            return
        m, at, vals = PROTOCOLS[iface][1][op], 0, []
        for a in m.args:
            if a.kind == "fd":
                continue
            v = struct.unpack_from("<i" if a.kind in ("int", "fixed") else "<I", body, at)[0]
            at += 4
            if a.kind in ("string", "array"):
                raw = body[at : at + v]
                at += (v + 3) & ~3
                v = raw[:-1] if a.kind == "string" else raw
            elif a.kind == "new_id":
                self.objs[v] = (a.iface, version)
                self.kinds[a.iface].append(v)
            elif a.name == "serial":
                self.serials = self.serials[-20:] + [v]
            vals.append(v)
        self.events_seen[iface, m.name] += 1
        if (iface, m.name) == ("wl_display", "error"):
            self.error = f"{(self.objs.get(vals[0]) or ('?',))[0]} {vals[1]}: {vals[2].decode(errors='replace')}"
        elif (iface, m.name) == ("wl_display", "delete_id"):
            self.forget(vals[0])
            self.free.append(vals[0])
        elif (iface, m.name) == ("wl_registry", "global"):
            self.names.append((vals[0], vals[1].decode(), vals[2]))
        elif (iface, m.name) == ("ext_session_lock_surface_v1", "configure"):
            self.sizes[obj] = vals[1:]
        elif (iface, m.name) == ("xdg_toplevel", "configure"):
            self.sizes[obj] = vals[:2]
        elif (iface, m.name) == ("xdg_wm_base", "ping") and self.acks:
            self.call(obj, "pong", serial=vals[0])
        if m.name == "configure" and self.acks and iface in ("xdg_surface", "zwlr_layer_surface_v1", "ext_session_lock_surface_v1") and obj in self.objs:
            self.call(obj, "ack_configure", serial=vals[0])
        hook = self.hooks.get((iface, m.name))
        if hook:
            hook(obj, *vals)

    def forget(self, obj):
        if obj in self.objs and obj != 1:
            iface, version = self.objs.pop(obj)
            if obj in self.kinds[iface]:
                self.kinds[iface].remove(obj)
            self.dead = self.dead[-30:] + [(obj, iface, version)]

    def greet(self):
        """Waits for the first answer: at most WILD_PATIENCE seconds of Minato's own CPU time, however
        busy the machine is, and a minute in any case."""
        pid = door(self)
        asked, before, where = time.monotonic(), worked(pid), ""
        patience = float(os.environ.get("WILD_PATIENCE", 5))
        while not self.roundtrip(0.2):
            work, wait = worked(pid) - before, time.monotonic() - asked
            if shutil.which("eu-stack") and work > patience / 5:
                where = subprocess.run(["eu-stack", "-1", "-p", str(pid)], capture_output=True, text=True).stdout
            if work > patience or wait > 60:
                print(where, file=sys.stderr)
                raise Fell(f"Minato is there and says nothing for {wait:.0f} s, of which it worked {work:.1f} s")
        Client.slowest = max(Client.slowest, worked(pid) - before)

    slowest = 0.0

    def roundtrip(self, wait=5.0):
        back = self.call(1, "sync")
        self.flush()
        until = time.monotonic() + wait
        while back in self.objs and time.monotonic() < until:
            self.listen(0.2)
        return back not in self.objs

    # ---- requests

    def number(self, a, iface):
        d = self.dice
        if a.enum:
            values = ENUMS.get(tuple(a.enum.split(".")) if "." in a.enum else (iface, a.enum), [0])
            if d.random() > self.bad:
                return d.choice(values) | (d.choice(values) if d.random() < 0.2 else 0)
        if a.name == "serial" and d.random() < 0.9:
            return d.choice(self.serials)
        return d.choice(NUMBERS) if d.random() < 0.25 else d.randint(-20, 900)

    def value(self, a, iface, given):
        d = self.dice
        if a.name in given:
            return given[a.name]
        if a.kind in ("int", "uint"):
            return self.number(a, iface)
        if a.kind == "fixed":
            return d.choice(NUMBERS) if d.random() < 0.2 else d.randint(-10, 900) * 256 + d.randint(0, 255)
        if a.kind == "string":
            return None if a.null and d.random() < 0.3 or d.random() < self.bad else d.choice(STRINGS)
        if a.kind == "array":
            return bytes(d.randrange(256) for _ in range(d.choice([0, 4, 7, 64])))
        if a.kind == "object":
            if a.null and d.random() < 0.2 or d.random() < self.bad:
                return 0
            if d.random() < self.bad:
                return d.choice([d.choice(list(self.objs)), d.choice(self.dead)[0] if self.dead else 77, 0xFF000000, 0xFFFFFFFF, 123456])
            right = self.kinds[a.iface]
            return d.choice(right[-6:] if d.random() < 0.7 else right) if right else 0 if a.null else None
        raise ValueError(a)

    def some_fd(self, size):
        d, n = self.dice, self.dice.random()
        if n < 0.75:
            return memory(max(4, min(size, 1 << 22)))
        if n < 0.80:
            return memory(16)
        if n < 0.85:
            r, w = os.pipe()
            os.close(d.choice([r, w]) if n < 0.83 else w)
            return next(f for f in (r, w) if fcntl_ok(f))
        if n < 0.90:
            return os.open(d.choice(["/dev/null", "/dev/zero", here, "/proc/self/maps"]), os.O_RDONLY)
        if n < 0.95:
            a, b = socket.socketpair()
            b.close()
            return a.detach()
        return os.dup(self.keymap) if self.keymap is not None else memory(4096)

    def call(self, obj, what, /, **given):
        """One request. Returns the object it makes, None if nothing fits its arguments."""
        if obj not in self.objs:
            return None  # the object it is for was never made
        iface, version = self.objs[obj]
        if (iface, what) not in BY_NAME:
            return None
        m, parts, new, fds = BY_NAME[iface, what], [], None, []
        if m.since > version and self.dice.random() > self.bad:
            return None
        if self.bad == 0 and any(a.kind == "object" and not a.null and a.name not in given and not self.kinds[a.iface] for a in m.args):
            return None
        for a in m.args:
            if a.kind == "new_id":
                new = (self.free.pop() if self.free and self.dice.random() < 0.8 else self.fresh())
                if self.dice.random() < self.bad / 4:
                    new = self.dice.choice([0, 1, new + 5, 0xFF000001, self.dice.choice(list(self.objs))])
                kind, at = a.iface or given["interface"], self.version(given, version)
                if a.iface is None:
                    parts += [text(kind.encode()), struct.pack("<I", at)]
                parts.append(struct.pack("<I", new))
            elif a.kind == "fd":
                fds.append(given.get("fd") if "fd" in given else self.some_fd(given.get("size", 4096)))
            else:
                v = self.value(a, iface, given)
                if v is None and a.kind == "object":
                    for f in fds:
                        os.close(f)
                    if new == self.last:
                        self.last -= 1  # ids have to be used without gaps
                    elif new:
                        self.free.append(new)
                    return None
                parts.append(text(v) if a.kind == "string" else struct.pack("<I", len(v)) + v + b"\0" * (-len(v) % 4) if a.kind == "array" else struct.pack("<I", v & 0xFFFFFFFF))
        body = b"".join(parts)
        if m.end:
            self.forget(obj)
        if new:
            self.forget(new)
            self.objs[new] = (kind, at)
            self.kinds[kind].append(new)
        self.raw(obj, m.op, body, fds)
        return new or 0

    def version(self, given, version):
        return given.get("version", version)

    def fresh(self):
        self.last += 1
        return self.last

    def raw(self, obj, op, body, fds=()):
        self.out += struct.pack("<II", obj, (len(body) + 8) << 16 | op) + body
        self.fds += fds
        self.unsure += 1
        if len(self.out) > 3000 or len(self.fds) > 10:
            self.flush()

    def bind(self, iface, version=None):
        found = [(n, v) for n, i, v in self.names if i == iface]
        if not found:
            return None
        name, best = self.dice.choice(found)
        reg = PROTOCOLS["wl_registry"][0][0]
        return self.call(self.reg, reg.name, name=name, interface=iface, version=version or best)

    # ---- sequences that make sense, so that later requests get past the first checks

    def one(self, iface, bind=True):
        have = self.kinds[iface]
        return self.dice.choice(have) if have else self.bind(iface) if bind else None

    def surface(self):
        return self.call(self.one("wl_compositor"), "create_surface")

    def buffer(self, w=None, h=None):
        d = self.dice
        if d.random() < 0.1 and self.one("wp_single_pixel_buffer_manager_v1"):
            return self.call(self.one("wp_single_pixel_buffer_manager_v1"), "create_u32_rgba_buffer")
        if not self.kinds["wl_shm_pool"] or d.random() < 0.1:
            fd = memory(W * H * 4)
            again = os.dup(fd)
            self.call(self.one("wl_shm"), "create_pool", fd=fd, size=W * H * 4)
            if d.random() < 0.05:
                # shorter than it said, once Minato has it
                self.flush()
                os.ftruncate(again, d.choice([0, 1, 4096, W * H * 2]))
            os.close(again)
        w, h = w or d.choice([1, 2, 64, W]), h or d.choice([1, 3, 64, H])
        w, h = max(1, min(w, W)), max(1, min(h, H))
        if not self.kinds["wl_shm_pool"]:
            return 0
        return self.call(d.choice(self.kinds["wl_shm_pool"]), "create_buffer", offset=0, width=w, height=h, stride=W * 4, format=d.choice([0, 1]))

    def plain(self, w, h, colour):
        """A picture of one colour, of whatever size."""
        pool = self.call(self.one("wl_shm"), "create_pool", fd=memory(w * h * 4, colour), size=w * h * 4)
        return self.call(pool, "create_buffer", offset=0, width=w, height=h, stride=w * 4, format=1)

    def show(self, surface, w=None, h=None):
        d = self.dice
        self.call(surface, "attach", buffer=self.buffer(w, h), x=0, y=0)
        self.call(surface, "damage", x=0, y=0, width=d.choice([1, W, MAX]), height=d.choice([1, H, MAX]))
        if d.random() < 0.3:
            self.call(surface, "frame")
        self.call(surface, "commit")

    def window(self):
        s = self.surface()
        x = self.call(self.one("xdg_wm_base"), "get_xdg_surface", surface=s)
        t = self.call(x, "get_toplevel")
        self.call(t, "set_title")
        if self.dice.random() < 0.3 and self.one("zxdg_decoration_manager_v1"):
            self.call(self.one("zxdg_decoration_manager_v1"), "get_toplevel_decoration", toplevel=t)
        self.call(s, "commit")
        self.answered()
        self.show(s, *self.sizes.get(t, (None, None)))
        return s, x, t

    def answered(self):
        if self.reads:
            self.flush()
            self.listen(0.004)

    def popup(self, deep):
        parents = self.kinds["xdg_surface"]
        if not parents:
            return
        parent, base = self.dice.choice(parents), self.one("xdg_wm_base")
        for _ in range(deep):
            s = self.surface()
            x = self.call(base, "get_xdg_surface", surface=s)
            p = self.call(base, "create_positioner")
            self.call(p, "set_size", width=self.dice.choice([1, 50, 5000, MAX]), height=self.dice.choice([1, 50, MAX]))
            self.call(p, "set_anchor_rect", x=self.dice.choice(NUMBERS), y=3, width=5, height=5)
            self.call(p, "set_constraint_adjustment", constraint_adjustment=self.dice.randrange(64))
            if self.dice.random() < 0.3:
                self.call(p, "set_offset")
            self.call(x, "get_popup", parent=parent, positioner=p)
            self.call(s, "commit")
            self.answered()
            self.show(s)
            parent = x

    def tree(self, deep):
        have = self.kinds["wl_surface"]
        parent, beside = self.dice.choice(have) if have else self.surface(), {}
        for _ in range(deep):
            s = self.surface()
            sub = self.call(self.one("wl_subcompositor"), "get_subsurface", surface=s, parent=parent)
            if self.dice.random() < 0.5:
                self.call(sub, "set_desync")
            self.call(sub, "set_position")
            if self.dice.random() < 0.3:
                self.call(sub, self.dice.choice(["place_above", "place_below"]), sibling=self.dice.choice([parent, parent, beside.get(parent, parent)]))
            beside[parent] = s
            self.show(s)
            if self.dice.random() < 0.7:
                parent = s

    def bar(self):
        if not self.one("zwlr_layer_shell_v1"):
            return
        s, d = self.surface(), self.dice
        l = self.call(self.one("zwlr_layer_shell_v1"), "get_layer_surface", surface=s, layer=d.randrange(4))
        self.call(l, "set_size", width=d.choice([1, 100, 9999]), height=d.choice([1, 30, 9999]))
        self.call(l, "set_anchor", anchor=d.randrange(16))
        self.call(l, "set_exclusive_zone")
        self.call(l, "set_margin")
        self.call(l, "set_keyboard_interactivity", keyboard_interactivity=d.randrange(3))
        self.call(s, "commit")
        self.answered()
        self.show(s)

    def lock(self):
        """Locks, draws or not, and unlocks or leaves it."""
        m, d = self.one("ext_session_lock_manager_v1"), self.dice
        if not m:
            return
        l = self.call(m, "lock")
        for name, iface, version in [n for n in self.names if n[1] == "wl_output"]:
            o = self.call(self.reg, "bind", name=name, interface=iface, version=version)
            s = self.surface()
            self.call(l, "get_lock_surface", surface=s, output=o)
            self.answered()
            if d.random() < 0.7:
                self.show(s, W, H)
        if d.random() < 0.7:
            self.flush()
            self.listen(0.3)
            if self.events_seen["ext_session_lock_v1", "locked"]:
                self.call(l, "unlock_and_destroy")
                self.events_seen["ext_session_lock_v1", "locked"] = 0

    def picture(self):
        m, o = self.one("zwlr_screencopy_manager_v1"), self.one("wl_output")
        if m and o:
            f = self.call(m, "capture_output", output=o)
            if f:
                self.call(f, "copy", buffer=self.buffer())

    def anything(self):
        """A request at random to an object at random."""
        obj = self.dice.choice(list(self.objs)) if self.dice.random() < 0.5 else self.dice.choice(list(self.objs)[-12:])
        iface, version = self.objs[obj]
        reqs = [m for m in PROTOCOLS[iface][0] if m.since <= version] if self.bad < 0.01 else PROTOCOLS[iface][0]
        if iface == "wl_registry":
            return self.bind(self.dice.choice(self.names)[1])
        if not reqs or iface == "wl_display" and self.dice.random() < 0.9:
            return
        # a client may become the window manager, which may end Minato
        reqs = [m for m in reqs if m.name != "exit_session"]
        # destructors are rarer, or nothing would live long
        m = self.dice.choices(reqs, [0.15 if m.end else 1 for m in reqs])[0]
        if m.name in TOUCHY and self.dice.random() > 0.05 + 20 * self.bad:
            return
        given = {}
        if m.name in ("create_pool", "resize"):
            given["size"] = self.dice.choice([4096, W * H * 4, 1 << 22])
        if m.name == "keymap":
            # of a virtual keyboard: a right one, or one whose size is wrong
            given = {"format": 1, "size": self.dice.choice([0, 1, 4096, 60000, 1 << 24, MAX])}
            if self.keymap is not None and self.dice.random() < 0.6:
                given["fd"] = os.dup(self.keymap)
        if m.name == "get_toplevel" and self.dice.random() < 0.9 or (iface, m.name) == ("ext_session_lock_manager_v1", "lock"):
            return
        self.call(obj, m.name, **given)

    def broken(self):
        """Not even a request."""
        d = self.dice
        obj, body = d.choice(list(self.objs)), bytes(d.randrange(256) for _ in range(d.choice([0, 4, 12, 40])))
        n = d.randrange(6)
        if n == 0:
            self.raw(obj, d.choice([31, 255, 65535]), body)
        elif n == 1:
            self.raw(d.choice([0, 99999, 0xFFFFFFFF, 0xFEFFFFFF]), 0, body)
        elif n == 2:
            self.out += struct.pack("<II", obj, d.choice([0, 4, 7, 9, 65532]) << 16)
        elif n == 3:
            self.out += bytes(d.randrange(256) for _ in range(300))
        elif n == 4:
            self.raw(obj, d.randrange(4), body)
        else:
            self.raw(obj, 1, struct.pack("<I", d.choice([0xFFFFFFFF, 0x7FFFFFFF, 5000])) + body)
        self.flush()

    def end(self):
        self.s.close()
        if self.keymap is not None:
            os.close(self.keymap)
        for f in self.fds:
            os.close(f)
        self.fds = []


def fcntl_ok(fd):
    try:
        fcntl.fcntl(fd, fcntl.F_GETFD)
        return True
    except OSError:
        return False


def text(s):
    return struct.pack("<I", 0) if s is None else struct.pack("<I", len(s) + 1) + s + b"\0" * (4 - len(s) % 4)


def life(seed, budget):
    """One client from its start to its end, a few steps at a time."""
    d = random.Random(seed)
    try:
        c = Client(d, bad=d.choice([0, 0, 0, 0.0003, 0.002, 0.02]), reads=d.random() < 0.9, acks=d.random() < 0.9)
    except (Gone, OSError) as e:
        raise Fell from e  # nothing wrong was said yet
    try:
        for iface in {i for _, i, _ in c.names} - {"wl_output", "ext_session_lock_manager_v1"}:
            if d.random() < 0.7:
                c.bind(iface)
        steps = [
            (4, c.window), (2, lambda: c.popup(d.choice([1, 2, 8]))), (3, lambda: c.tree(d.choice([1, 3, 30]))), (2, c.bar), (0.15, c.lock), (1, c.picture),
            (60, c.anything), (0.02 if c.bad == 0 else 0.3, c.broken), (3, c.answered),
            (8, lambda: c.kinds["wl_surface"] and c.show(d.choice(c.kinds["wl_surface"]))),
            (0.03, lambda: [c.surface() for _ in range(2000)]),
        ]
        weights, acts = [n for n, _ in steps], [a for _, a in steps]
        until = d.choice([40, 400, 3000, 6000])
        while c.sent < min(until, budget):
            for _ in range(20):
                d.choices(acts, weights)[0]()
            c.flush()
            if c.reads:
                c.listen()
            yield c
        if d.random() < 0.5:
            c.roundtrip(1)
    except Gone:
        pass
    finally:
        c.end()
    yield c


def clients(seed, budget, at_once):
    dice, running, told, total, lives = random.Random(seed), [], collections.Counter(), 0, 0
    while total < budget or running:
        while len(running) < at_once and total < budget:
            running.append([life(f"{seed}:{lives}", budget - total), None, 0])
            lives += 1
        one = dice.choice(running)
        try:
            one[1] = next(one[0])
            total += one[1].sent - one[2]
            one[2] = one[1].sent
        except StopIteration:
            running.remove(one)
            if one[1]:
                told[one[1].error or "no error"] += 1
        except Fell as e:
            sys.exit(f"fell after {total} requests: nobody answers the door: {e.__cause__ or e!r}")
    for what, n in told.most_common(int(os.environ.get("WILD_TOP", 0))):
        print(f"{n:6} {what[:150]}", file=sys.stderr)
    heal()
    print(f"survived {total} requests of {lives} clients, seed {seed}; the slowest answer took {Client.slowest:.2f} s of Minato's work")


def heal(seconds=0.0, colour=0xFF313244):
    """If a lock was left on, takes it over properly and unlocks after so many seconds."""
    c = Client(random.Random(1))
    manager, seen = c.bind("ext_session_lock_manager_v1"), c.events_seen
    pid, begun, asked = door(c), time.monotonic(), 0
    before = worked(pid)

    def late():
        return worked(pid) - before > 5 or time.monotonic() - begun > 60

    l = c.call(manager, "lock")
    covered = set()

    def cover():
        """Every screen, those too that come later."""
        for n in [n for n in c.names if n[1] == "wl_output" and n[0] not in covered]:
            covered.add(n[0])
            face(*n)

    def face(name, iface, version):
        s = c.surface()
        face = c.call(l, "get_lock_surface", surface=s, output=c.call(c.reg, "bind", name=name, interface=iface, version=version))
        c.flush()
        c.listen(0.5)
        size = c.sizes.get(face, (W, H))
        c.call(s, "attach", buffer=c.plain(*size, colour), x=0, y=0)
        c.call(s, "damage", x=0, y=0, width=MAX, height=MAX)
        c.call(s, "commit")

    cover()
    while not seen["ext_session_lock_v1", "locked"] and not late():
        c.flush()
        c.listen(0.2)
        if seen["ext_session_lock_v1", "finished"] > asked:  # another client has it, or Minato has not yet noticed that it is gone
            asked += 1
            time.sleep(0.2)
            l, covered = c.call(manager, "lock"), set()
            cover()
    if not seen["ext_session_lock_v1", "locked"]:
        sys.exit(f"fell: a proper lock was never told that it is on, in {time.monotonic() - begun:.0f} s of which Minato worked {worked(pid) - before:.1f} s; {asked} times another had it")
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        cover()
        c.flush()
        c.listen(0.2)
    c.call(l, "unlock_and_destroy")
    c.roundtrip()
    c.end()


def keymaps():
    """Keymaps whose size is wrong, and one that is not a keymap."""
    for size, inside in ((1 << 24, 16), (0, 16), (MAX, 1 << 21), (1 << 20, 1 << 20)):
        c = Client(random.Random(1))
        k = c.call(c.bind("zwp_virtual_keyboard_manager_v1"), "create_virtual_keyboard", seat=c.bind("wl_seat"))
        c.call(k, "keymap", format=1, fd=memory(inside), size=size)
        if not c.roundtrip(20):
            sys.exit(f"nobody answers after a layout of {inside} bytes that was to have {size}")
        c.end()
    print("still there")


def giveup():
    """Asks for the lock and destroys it at once, without unlocking."""
    c = Client(random.Random(1))
    c.call(c.call(c.bind("ext_session_lock_manager_v1"), "lock"), "destroy")
    try:
        c.roundtrip()
        print("gave up")
    except Gone:
        print("thrown out")


def pointer(colour, seconds):
    """A window with a large cursor, which it goes on drawing whatever happens."""
    c = Client(random.Random(1))
    s = c.surface()
    x = c.call(c.bind("xdg_wm_base"), "get_xdg_surface", surface=s)
    t = c.call(x, "get_toplevel")

    def draw(*_):
        c.call(s, "attach", buffer=c.plain(*[v or 300 for v in c.sizes.get(t, (0, 0))], colour), x=0, y=0)
        c.call(s, "commit")

    c.hooks["xdg_surface", "configure"] = draw
    c.call(s, "commit")
    mouse, picture = c.call(c.bind("wl_seat"), "get_pointer"), c.surface()
    c.hooks["wl_pointer", "enter"] = lambda _, serial, *rest: c.call(mouse, "set_cursor", serial=serial, surface=picture, hotspot_x=200, hotspot_y=200)
    big, until = c.plain(400, 400, colour), time.monotonic() + seconds
    while time.monotonic() < until:
        c.call(picture, "attach", buffer=big, x=0, y=0)
        c.call(picture, "damage", x=0, y=0, width=400, height=400)
        c.call(picture, "commit")
        c.flush()
        c.listen(0.05)


def manager(seed, how):
    d = random.Random(seed)
    c = Client(d, bad=d.choice([0, 0, 0.0005, 0.01]) if how == "any" else 0)
    c.hooks["river_window_manager_v1", "unavailable"] = lambda *_: sys.exit("there is a window manager already")
    wm = c.bind("river_window_manager_v1")
    for i in ("river_xkb_bindings_v1", "river_layer_shell_v1", "minato_looks_v1", "river_input_manager_v1", "wl_compositor", "wl_shm"):
        c.bind(i)
    end, turns, looks = time.monotonic() + d.uniform(5.5, 9), 0, {}
    sequence = []
    c.hooks["river_window_manager_v1", "manage_start"] = lambda *_: sequence.append("manage_finish")
    c.hooks["river_window_manager_v1", "render_start"] = lambda *_: sequence.append("render_finish")

    def proper():
        # enough for windows to open and be shown
        for w in c.kinds["river_window_v1"]:
            c.call(w, "propose_dimensions", width=d.randint(1, 700), height=d.randint(1, 500))
            c.call(w, "show")
            if d.random() < 0.3 and c.kinds["minato_looks_v1"]:
                if looks.get(w) not in c.objs:
                    looks[w] = c.call(c.kinds["minato_looks_v1"][0], "window_look", window=w)
                c.call(looks[w], "spring", stiffness=d.choice([0, 400 * 256, MAX, -5]), damping=d.choice([0, 30 * 256, MAX, MIN]))
        if c.kinds["river_seat_v1"] and c.kinds["river_window_v1"] and d.random() < 0.5:
            c.call(c.kinds["river_seat_v1"][0], "focus_window", window=d.choice(c.kinds["river_window_v1"]))

    def wild():
        ours = [o for o, (i, _) in c.objs.items() if i.startswith(("river", "minato"))]
        obj = d.choice(ours)
        m = d.choice(PROTOCOLS[c.objs[obj][0]][0])
        if m.name in ("stop", "exit_session", "manage_finish", "render_finish") or m.end and d.random() < 0.9:
            return
        given = {"surface": c.surface()} if m.name == "get_shell_surface" else {}
        if m.name in ("propose_dimensions", "set_borders") and d.random() > c.bad:
            given = {n: abs(d.choice(NUMBERS)) & MAX for n in ("width", "height")}
        c.call(obj, m.name, **given)
        if "surface" in given:
            c.show(given["surface"])

    try:
        while how != "dying" or time.monotonic() < end:
            c.flush()
            c.listen(0.05)
            for _ in range(d.randrange(30) if how == "any" else 0):
                wild()
            for finish in sequence[:]:
                turns += 1
                proper()
                if how == "slow":
                    time.sleep(d.choice([0.02, 0.1, 0.5]))
                if how == "stuck" and turns > 6:
                    c.flush()
                    time.sleep(3600)
                if d.random() < 0.05 and how == "any":
                    # out of turn
                    c.call(wm, d.choice(["manage_finish", "render_finish"]))
                c.call(wm, finish)
                sequence.remove(finish)
        # ends in the middle of a message
        c.out += b"\1\0"
        c.flush()
    except Gone:
        pass
    print(f"the manager is gone after {turns} turns, {c.sent} requests: {c.error}", flush=True)
    os._exit(1)


if __name__ == "__main__":
    signal.signal(signal.SIGPIPE, signal.SIG_IGN)
    what = sys.argv[1]
    if what == "client":
        clients(int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]) if len(sys.argv) > 4 else 4)
    elif what == "manager":
        manager(sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else "any")
    elif what == "keymaps":
        keymaps()
    elif what == "giveup":
        giveup()
    elif what == "pointer":
        pointer(int("ff" + sys.argv[2], 16), float(sys.argv[3]))
    else:
        heal(float(sys.argv[2]) if len(sys.argv) > 2 else 0, int("ff" + (sys.argv[3] if len(sys.argv) > 3 else "313244"), 16))
