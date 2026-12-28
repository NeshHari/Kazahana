"""How the windows are arranged on a desktop, in a form that can be compared before and after a crossing.

    w-places.py stands xmonad DESK CROSSING     for the check w-places: the windows by title, in
    w-places.py stands niri DESK                their order, with the state of each, and each
                                                workspace's layout as the desktop describes it
    w-places.py same A B                        prints what differs between the two; numbers may be off by one
"""
import json, re, sys

def stands(which, desk, said=""):
    names = {}
    # After a crossing a terminal's title is the folder it is in, so it gets a fixed name.
    title = lambda w: "pad" if "ghostty" in w["app"] else w["title"]
    for s in desk["ws"] + [{"wins": desk.get("pads", [])}]:
        for w in s["wins"]:
            w["title"] = names[w["id"]] = title(w)
    known = lambda text: re.sub(r"#(\d{10})", lambda m: "#" + names.get(m[1], "gone"), text)
    layouts, floats, away = {}, {}, []
    for l in said.splitlines():
        l = l.split("\t")
        if l[0] == "space": layouts[l[1]] = known(l[2])
        if l[0] == "float": floats[l[1]] = l[2]
        if l[0] == "away": away.append(names.get(l[1]))
    out = {"shown": [desk["ws"][s["ws"]]["name"] for s in desk["screens"]], "used": desk["focus"], "away": away, "spaces": {}}
    for s in desk["ws"] + [{"name": "pads", "wins": desk.get("pads", [])}]:
        wins = []
        for w in s["wins"]:
            is_ = {"title": w["title"], "is": sorted(k for k in ("focus", "front", "float", "full", "min") if w.get(k))}
            if w["id"] in floats: is_["place"] = floats[w["id"]]
            if which == "niri": is_["at"] = w["tile"] if w.get("float") else [None, None] + w["tile"][2:]; is_["column"] = w.get("column"); is_["tabs"] = len(w.get("tabs", []))
            if which == "hyprland": is_["at"] = w["tile"]; is_["tabs"] = [names.get(t) for t in w.get("tabs", [])]
            wins.append(is_)
        if which == "hyprland": wins.sort(key=lambda w: (w["at"][:2], w["title"]))
        # niri reports no order for floating windows. Which one is on top can only be guessed from which had
        # the keyboard last, so w-cross-over checks that on a picture.
        if which == "niri": wins.sort(key=lambda w: (w["column"] or [99, 0], w["title"]))
        # An empty workspace other than these five may be there or not.
        if wins or s["name"] in ("one", "two", "three", "four", "five"):
            out["spaces"][s["name"]] = {"called": s.get("layout"), "layout": layouts.get(s["name"]), "wins": wins}
    return out

def differ(a, b, at=""):
    if isinstance(a, str) and isinstance(b, str) and a != b:
        i = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
        yield f"{at}: ...{a[max(0, i - 60):i + 240]} is now ...{b[max(0, i - 60):i + 240]}"; return
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(set(a) | set(b)): yield from differ(a.get(k), b.get(k), f"{at}/{k}")
    elif isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
        for i, (x, y) in enumerate(zip(a, b)): yield from differ(x, y, f"{at}/{x['title'] if isinstance(x, dict) else i}")
    elif isinstance(a, (int, float)) and isinstance(b, (int, float)) and abs(a - b) <= 1: pass
    elif a != b: yield f"{at}: {json.dumps(a)[:600]} is now {json.dumps(b)[:600]}"

if sys.argv[1] == "stands":
    desk = json.load(open(sys.argv[3]))
    print(json.dumps(stands(sys.argv[2], desk, open(sys.argv[4]).read() if len(sys.argv) > 4 else "")))
else:
    wrong = list(differ(json.load(open(sys.argv[2])), json.load(open(sys.argv[3]))))
    print(*wrong, sep="\n"); sys.exit(bool(wrong))
