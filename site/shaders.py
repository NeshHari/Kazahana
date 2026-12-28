"""The desktop's own shaders, for a browser. Qt's GLSL 4.40 and WebGL 2's are nearly the same: the
block of uniforms becomes single ones, includes are put in, and that is all. So the wallpapers, the
bubbles, the drop, the ring and the bird on the pages are drawn by the same code as on the desktop."""
import re
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
MOTION = REPO / "seseragi/shaders"
EFFECTS = REPO / "seseragi/effects/shaders"
DOOR = REPO / "quickshell/.config/quickshell/island/door/shaders"

USED = {
    "soap": MOTION / "soap.frag", "spray": MOTION / "spray.frag",
    "plunge": EFFECTS / "plunge.frag", "uneri": EFFECTS / "uneri.frag", "brim": EFFECTS / "brim.frag",
    "kasa": EFFECTS / "kasa.frag", "bowl": EFFECTS / "bowl.frag",
    "bird": DOOR / "bird.frag", "air": DOOR / "air.frag",
}


def whole(file, seen):
    out = []
    for line in file.read_text().splitlines():
        got = re.match(r'\s*#include\s+"([^"]+)"', line)
        if got:
            # Never twice: a header may be asked for by two others.
            of = (file.parent / got[1]).resolve()
            if of not in seen:
                seen.add(of)
                out.append(whole(of, seen))
        elif not re.match(r"\s*#(version|extension)\b", line):
            out.append(line)
    return "\n".join(out)


def slim(text):
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    text = re.sub(r"//[^\n]*", "", text)
    text = re.sub(r"[ \t]+", " ", text)
    return "\n".join(l.strip() for l in text.splitlines() if l.strip())


def chosen(text):
    """The branches of #ifdef that hold. They may stand inside the block of uniforms, where the
    rewriting below would trip over them."""
    known = set(re.findall(r"^\s*#define (\w+)\s*$", text, flags=re.M))
    out, on = [], []
    for line in text.splitlines():
        if got := re.match(r"\s*#if(n?)def (\w+)", line):
            on.append((got[2] in known) != bool(got[1]))
        elif re.match(r"\s*#else", line):
            on[-1] = not on[-1]
        elif re.match(r"\s*#endif", line):
            on.pop()
        elif all(on):
            out.append(line)
    return "\n".join(out)


def convert(file, vertex=False):
    text = chosen(slim(whole(file, set())))
    # A browser does not let `?:` choose between structures.
    for kind in re.findall(r"\bstruct (\w+)", text):
        text = re.sub(rf"\b{kind} (\w+) = ([^;?]+) \? ([^;]+?) : ([^;]+);", rf"{kind} \1; if (\2) \1 = \3; else \1 = \4;", text)
    # pow() of something below nothing is left open by GLSL, and in a browser it is often no number.
    inner = r"(?:[^()]|\((?:[^()]|\([^()]*\))*\))"
    text = re.sub(rf"\bpow\(({inner}+?), 2\.0\)", r"square(\1)", text)
    kinds = {}

    def block(got):
        out = []
        for kind, names in re.findall(r"(\w+)\s+([^;]+);", got[1]):
            for name in names.split(","):
                name = name.strip()
                if name == "qt_Matrix":
                    continue
                kinds[name] = kind
                out.append(f"uniform {kind} {name};")
        return "\n".join(out)

    text = re.sub(r"layout\(std140, binding = 0\) uniform \w+ \{(.*?)\};", block, text, flags=re.S)
    for name in re.findall(r"layout\(binding = \d+\) uniform sampler2D (\w+);", text):
        kinds[name] = "sampler2D"
    text = re.sub(r"layout\(binding = \d+\) uniform", "uniform", text)
    if vertex:
        text = re.sub(r"layout\(location = \d+\) in vec4 qt_Vertex;", "layout(location = 0) in vec2 corner;", text)
        text = re.sub(r"layout\(location = \d+\) in vec2 qt_MultiTexCoord0;", "", text)
        text = re.sub(r"layout\(location = \d+\) (flat )?out", r"\1out", text)
        text = text.replace("gl_Position = qt_Matrix * qt_Vertex;", "vec2 qt_MultiTexCoord0 = corner; gl_Position = vec4(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);")
    else:
        text = re.sub(r"layout\(location = \d+\) (flat )?in", r"\1in", text)
        text = re.sub(r"layout\(location = 0\) out", "out", text)
    # Without this a browser that is strict about its numbers refuses the file.
    head = "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;\n"
    if "square(" in text:
        head += "float square(float x) { return x * x; }\n"
    return head + text + "\n", kinds


def all_(scenes):
    """What the pieces draw with, and one for each living wallpaper."""
    out = {}
    for name, file in (USED | {s: MOTION / f"{s}.frag" for s in scenes}).items():
        fragment, kinds = convert(file)
        entry = {"f": fragment, "u": kinds}
        if (mesh := file.with_suffix(".vert")).exists():
            vertex, more = convert(mesh, vertex=True)
            entry["v"] = vertex
            entry["u"] = more | kinds
        out[name] = entry
    return out
