"""bindings.py LOG LINE: the key bindings pressed (+) and released (-) from this line on, according to
WAYLAND_DEBUG=server: "+KEYSYM MODIFIERS;" for each, in order."""
import re
import sys

log, first = sys.argv[1], int(sys.argv[2])
made = re.compile(r"\.get_xkb_binding, \(\d+, (\d+), (\d+), (\d+)\)")
told = re.compile(r"river_xkb_binding_v1@(\d+)\.(pressed|released)\(")
names, out = {}, []
for n, line in enumerate(open(log, errors="replace"), 1):
    if m := made.search(line):
        names[m[1]] = f"{m[2]} {m[3]}"
    elif n >= first and (m := told.search(line)):
        out.append(("+" if m[2] == "pressed" else "-") + names.get(m[1], "unknown") + ";")
print("".join(out))
