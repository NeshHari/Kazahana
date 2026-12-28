"""What a program in a sandbox can see of Minato (security-context-v1), without a Wayland library.

  boxed.py            makes a socket as a sandbox does, connects through it, and says what it finds
  boxed.py door PATH  makes one at PATH and keeps it as long as Minato runs"""
import os, socket, sys
from wire import Wire

# All that a sandbox must not see. Every new global has to be put here or into ORDINARY.
KEPT = set("""zwlr_screencopy_manager_v1 ext_image_copy_capture_manager_v1 ext_output_image_capture_source_manager_v1
    ext_foreign_toplevel_image_capture_source_manager_v1 zwlr_data_control_manager_v1 ext_data_control_manager_v1
    zwp_virtual_keyboard_manager_v1 zwlr_virtual_pointer_manager_v1 zwp_input_method_manager_v2 zwlr_layer_shell_v1
    ext_session_lock_manager_v1 zwlr_output_manager_v1 zwlr_output_power_manager_v1 zwlr_gamma_control_manager_v1
    ext_foreign_toplevel_list_v1 zwlr_foreign_toplevel_manager_v1 ext_idle_notifier_v1 wp_security_context_manager_v1
    river_window_manager_v1 river_xkb_bindings_v1 river_layer_shell_v1 river_input_manager_v1 minato_looks_v1""".split())
# What a program needs for its own windows, and what concerns only those.
ORDINARY = set("""wl_compositor wl_subcompositor wl_shm wl_seat wl_output wl_data_device_manager wl_drm xdg_wm_base
    zwp_primary_selection_device_manager_v1 zwp_linux_dmabuf_v1 wp_linux_drm_syncobj_manager_v1 zxdg_output_manager_v1 zxdg_decoration_manager_v1
    wp_viewporter wp_fractional_scale_manager_v1 wp_cursor_shape_manager_v1 wp_single_pixel_buffer_manager_v1 wp_presentation
    wp_fifo_manager_v1 wp_commit_timing_manager_v1 xdg_activation_v1 xdg_system_bell_v1 zwp_idle_inhibit_manager_v1
    zwp_relative_pointer_manager_v1 zwp_pointer_constraints_v1 zwp_pointer_gestures_v1 zwp_tablet_manager_v2
    zwp_text_input_manager_v3 zwp_keyboard_shortcuts_inhibit_manager_v1""".split())
MANAGER = "wp_security_context_manager_v1"


def enter(path):
    os.environ["WAYLAND_DISPLAY"] = path
    return Wire()


def answer(w):
    """`fine`, or `thrown out`, whether or not the error itself still arrived."""
    done = w.new()
    try:
        w.send(1, 0, done)
        for obj, op, b in w.events():
            if obj == 1 and op == 0:
                break
            if obj == done:
                return "fine"
    except OSError:
        pass
    return "thrown out"


def door(w, path):
    """Makes the socket and returns our end of `close_fd`: closing it closes the socket. By then only
    Minato holds the listening socket."""
    if os.path.exists(path):
        os.unlink(path)
    s = socket.socket(socket.AF_UNIX)
    s.bind(path)
    s.listen()
    ours, theirs = socket.socketpair()
    m, c = w.bind(MANAGER), w.new()
    w.send(m, 1, c, fd=[s.fileno(), theirs.fileno()])
    w.send(c, 1, b"org.minato.check")
    w.send(c, 2, b"a.program")
    w.send(c, 4)
    w.send(c, 0)
    if answer(w) != "fine":
        sys.exit("no door")
    s.close()
    theirs.close()
    return ours


def opens(path):
    try:
        return "open" if enter(path).globals else "empty"
    except OSError:
        return "shut"


if __name__ == "__main__":
    outside = Wire(wait=None)
    if sys.argv[1:2] == ["door"]:
        closes = door(outside, sys.argv[2])
        print("there", flush=True)
        list(outside.events())
        sys.exit()
    path = os.path.join(os.environ["XDG_RUNTIME_DIR"], "boxed")
    closes = door(outside, path)
    inside = enter(path)
    a, b = set(outside.globals), set(inside.globals)
    print("outside is missing:", *sorted(KEPT - a))
    print("nobody has decided about:", *sorted(a - KEPT - ORDINARY))
    print("inside sees too much:", *sorted(b - ORDINARY))
    print("inside sees too little:", *sorted((a & ORDINARY) - b))
    # The name of a global is a small number, and can be guessed.
    got = []
    for name in sorted(KEPT & a):
        w = enter(path)
        w.globals[name] = outside.globals[name]
        w.bind(name)
        got += [name] if answer(w) == "fine" else []
    print("inside gets by guessing:", *got)
    closes.send(b"x")
    print("something written shuts nothing:", answer(outside), opens(path))
    outside.s.close()
    print("nor does the end of who made it:", opens(path))
    closes.close()
    for _ in range(20):
        if opens(path) == "shut":
            break
    print("closed:", opens(path), "and who is in stays:", answer(inside))
    os.environ["WAYLAND_DISPLAY"] = first = sys.argv[1]
    for what in "a file", "a socket nobody listens at", "a socket of the network":
        w = enter(first)
        fd = os.memfd_create("x") if what == "a file" else socket.socket(socket.AF_UNIX if "nobody" in what else socket.AF_INET)
        if "network" in what:
            fd.bind(("127.0.0.1", 0))
            fd.listen()
        number = fd if isinstance(fd, int) else fd.fileno()
        w.send(w.bind(MANAGER), 1, w.new(), fd=[number, number])
        print(what + ":", answer(w))
    # A socket that its maker breaks, and one that cannot be polled, must not end Minato.
    s, end = socket.socket(socket.AF_UNIX), socket.socketpair()
    s.bind(path + "-2")
    s.listen()
    w = enter(first)
    m, c = w.bind(MANAGER), w.new()
    w.send(m, 1, c, fd=[s.fileno(), end[0].fileno()])
    w.send(c, 4)
    answer(w)
    s.shutdown(socket.SHUT_RDWR)
    m, c = w.bind(MANAGER), w.new()
    w.send(m, 1, c, fd=[os.dup(s.fileno()), os.memfd_create("y")])
    w.send(c, 4)
    print("a broken door:", "still there" if opens(first) == "open" else "Minato is gone")
