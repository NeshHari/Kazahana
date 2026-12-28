"""Turns the output of `drm_info -j` on a real card into a small file that gives a stand-in its shape.

    python3 record.py DUMP.json 'What card, driver' 'where from' >cards/NAME

It keeps only the shape: objects, properties, formats, limits. Nothing about the computer, its
kernel's build or its screens (no EDID, no modes, no names) goes in.
"""
import json, re, sys

d = json.load(open(sys.argv[1]))
driver, v = d["driver"], d["driver"]["version"]
kernel = re.match(r"[\d.]*\d", (driver.get("kernel") or {}).get("release", "?"))
print(f"# {sys.argv[2]}; Linux {kernel.group() if kernel else 'unknown'}")
if len(sys.argv) > 3:
    print(f"# from {sys.argv[3]}")
print(f"driver {driver['name']}|{driver['desc']}|{v['major']} {v['minor']} {v['patch']}")
for k, x in driver["caps"].items():
    print("cap", k, x or 0)
for k, x in driver["client_caps"].items():
    print("client", k, int(bool(x)))

groups, props, lines = [], {}, []


def group(plane):
    """The number of the plane's list of formats, without and with modifiers. Planes with the same list share it."""
    blobs = tuple((n, tuple((m["modifier"], tuple(m["formats"])) for m in (plane["properties"].get(n) or {}).get("data") or []))
                  for n in ("IN_FORMATS", "IN_FORMATS_ASYNC") if n in plane["properties"])
    g = (tuple(plane["formats"]), blobs)
    if g not in groups:
        groups.append(g)
    return groups.index(g)


def told(obj, new=()):
    said = []
    for name, p in obj["properties"].items():
        flags = p["type"] | (4 if p["immutable"] else 0) | (0x80000000 if p["atomic"] else 0)
        spec = p.get("spec")
        if p["type"] == 2 or p["type"] == 128:
            values = f"{spec['min']},{spec.get('max', spec.get('Max'))}" if isinstance(spec, dict) else ""
        elif isinstance(spec, list):
            values = ";".join(f"{e['value']}={e['name']}" for e in spec)
        else:
            values = ""
        # the same name can have other limits on another object
        props.setdefault((p["id"], name, flags, values), None)
        # numbers of blobs and objects mean nothing here
        raw = 0 if p["type"] in (16, 64) else p["raw_value"]
        said.append(f"{p['id']}={raw}")
    return " ".join(said)


for c in d["crtcs"]:
    lines.append(f"crtc {c['id']} {c['gamma_size']} {told(c)}")
for e in d["encoders"]:
    lines.append(f"encoder {e['id']} {e['type']} {e['possible_crtcs']} {e['possible_clones']}")
for c in d["connectors"]:
    lines.append(f"connector {c['id']} {c['type']} {','.join(map(str, c['encoders']))} {told(c)}")
for p in d["planes"]:
    lines.append(f"plane {p['id']} {p['possible_crtcs']} {group(p)} {told(p)}")
for n, (plain, blobs) in enumerate(groups):
    print("formats", n, "plain", *(f"{f:08x}" for f in plain))
    for name, mods in blobs:
        for m, fs in mods:
            print("formats", n, name, f"{m:x}", *(f"{f:08x}" for f in fs))
for id_, name, flags, values in props:
    print(f"prop {id_} {flags}|{name}|{values}")
print("\n".join(lines))
