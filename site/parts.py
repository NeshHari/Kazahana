"""The parts with Japanese names: one picture of how they belong together, the opening of
each of their pages, and a way to a part wherever a text names it.

The picture is a harbour, in which every name stands for what the word means: the island is an
island, the stream runs down from it, the swell goes through the sea. What the parts do for each
other is in the head of their pages (gives:), and both the picture and the pages are made from that."""
import html
import re

# Where things stand in the picture, wide and on a phone: x, y and size of the drawing, x and y of the name.
WIDE, TALL = (1200, 700), (400, 1060)
PLACES = {
    "kazahana": ((0, 0, 1), (56, 44), (0, 0, 1), (20, 24)),
    "onogoro": ((600, 92, 1), (712, 66), (200, 126, 0.86), (20, 196)),
    "enaga": ((600, 318, 1), (668, 238), (200, 380, 0.9), (262, 318)),
    "shabon": ((930, 214, 1), (990, 148), (318, 232, 0.62), (240, 46)),
    "shibuki": ((452, 372, 1), (228, 300), (96, 420, 0.8), (20, 326)),
    "watari": ((872, 402, 1), (930, 372), (286, 520, 0.8), (236, 540)),
    "minato": ((176, 470, 1), (56, 528), (92, 600, 0.72), (20, 640)),
    "uneri": ((600, 520, 1), (372, 470), (200, 720, 0.7), (228, 672)),
    "seseragi": ((600, 380, 1), (642, 426), (200, 446, 0.9), (20, 468)),
    "utakata": ((816, 594, 1), (892, 566), (92, 868, 0.8), (150, 862)),
    "suikin": ((250, 634, 1), (322, 600), (320, 800, 0.8), (20, 770)),
    "yutori": ((1112, 560, 1), (978, 634), (340, 950, 0.8), (150, 966)),
}
NAMES, GIVES, SIGNS = [], {}, {}   # SIGNS: how many letters each has


def read(pages, order):
    """The parts in the order of their pages, and what each gives to the others: {part: {other: what}}."""
    NAMES[:] = [n for n in order if n in PLACES]
    if strange := {n for n in order if "said" in pages[n].head} ^ set(PLACES):
        raise ValueError(f"in the picture of the parts or among the pages, but not in both: {', '.join(sorted(strange))}")
    for n in NAMES:
        GIVES[n] = {}
        SIGNS[n] = len(pages[n].head.get("sign", ""))
        for bit in filter(None, (x.strip() for x in pages[n].head.get("gives", "").split(";"))):
            to, _, what = bit.partition(" ")
            if to not in NAMES or not what:
                raise ValueError(f"pages/{n}.page gives something to {to!r}, which is no part")
            GIVES[n][to] = what
        for need in ("sign", "said", "word", "why", "try"):
            if need not in pages[n].head:
                raise ValueError(f"pages/{n}.page has no {need}: in its head")


def role(p):
    """What a part is, in a word or two of English, for wherever its name alone would not say it."""
    return p.head["what"].partition(": ")[0]


def sign(p):
    return f'<span lang="ja">{p.head["sign"]}</span>'


# ---------------------------------------------------------------- The picture
def flakes(w, h, n):
    """Snow, always the same: scattered evenly, by the golden ratio."""
    out = []
    for i in range(n):
        x, y = (i * 0.618034 + 0.13) % 1 * w, ((i * 0.754877 + 0.31) % 1) ** 1.35 * h
        out.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{1.2 + (i * 7 % 5) * 0.5:.1f}" style="--n:{i % 5}"/>')
    return "".join(out)


def wave(w, y, up, step, down):
    """A band of sea with a rolling edge."""
    d, x = f"M{-step} {y}", -step
    while x < w + step:
        d += f"q{step / 2} {-up} {step} 0t{step} 0"
        x += 2 * step
    return d + f"V{down}H{-step}Z"


def window(x, y, w, h, lit=False):
    bars = "".join(f'<rect class="bar" x="{x + 7}" y="{y + 9 + 8 * i}" width="{(w - 14) * k:.0f}" height="3" rx="1.5"/>' for i, k in enumerate((0.8, 0.55)) if h > 28 + 8 * i)
    return f'<rect class="win{" lit" if lit else ""}" x="{x}" y="{y}" width="{w}" height="{h}" rx="6"/>{bars}'


DRAWN = {
    # The pill at the top of the screen, and the drops that fell from it and became the island.
    "onogoro": '<g class="pill"><rect class="glow" x="-84" y="-21" width="168" height="42" rx="21"/><rect class="body" x="-84" y="-21" width="168" height="42" rx="21"/>'
               '<circle class="dot" cx="-58" cy="0" r="7"/><rect class="bar" x="-40" y="-4" width="62" height="8" rx="4"/><circle class="soft" cx="44" cy="0" r="4"/><circle class="soft" cx="60" cy="0" r="4"/></g>'
               '<g class="fell"><path d="M0 34c7 10 10 15 10 20a10 10 0 0 1-20 0c0-5 3-10 10-20z"/><path d="M0 84c5 8 7 11 7 15a7 7 0 0 1-14 0c0-4 2-7 7-15z"/><path d="M0 130c4 6 5 8 5 11a5 5 0 0 1-10 0c0-3 1-5 5-11z"/></g>',
    "shabon": "".join(f'<g class="b" style="--n:{i}"><circle class="film" cx="{x}" cy="{y}" r="{r}"/><g clip-path="url(#ID-b{i})"><use href="#ID-hills" x="{x}" y="{y}"/></g><circle class="rim" cx="{x}" cy="{y}" r="{r}"/><path class="shine" d="M{x - r * 0.62:.0f} {y - r * 0.3:.0f}a{r * 0.7:.0f} {r * 0.7:.0f} 0 0 1 {r * 0.42:.0f} {-r * 0.4:.0f}"/></g>'
                      for i, (x, y, r) in enumerate(((0, 0, 58), (-92, -72, 32), (44, -110, 22)))),
    "shibuki": '<g class="spray">' + "".join(f'<ellipse cx="{x}" cy="{y}" rx="{r}" ry="{r * 1.25:.1f}" transform="rotate({a} {x} {y})" style="--dx:{x};--dy:{y}"/>' for x, y, r, a in
               ((-8, -20, 9, -10), (-34, -36, 6, -40), (12, -54, 7, 12), (-20, -70, 4.5, -18), (36, -34, 5, 40), (-52, -14, 4, -65), (30, -78, 3.5, 22), (-46, -62, 3, -38), (2, -96, 3, 0))) + "</g>"
               '<path class="foam" d="M-70 14c12-22 30-26 42-12 6-20 30-24 38-4 10-14 30-10 34 8 10-6 22-2 26 8z"/>',
    "watari": '<path class="wake" d="M-560 96C-400 40-190 34-40 8"/><path class="wake far" d="M44 0C96-10 142-26 176-44"/><g class="boat"><path class="hull" d="M-44 0h88c-6 16-18 22-32 22h-26c-14 0-24-6-30-22z"/>' + window(-26, -50, 52, 42, True) + '<path class="mast" d="M0-8V0"/></g>'
              '<g class="birds" transform="translate(250 20)"><path d="M-86-118q9-9 16 0q7-9 16 0"/><path d="M-50-136q8-8 14 0q6-8 14 0"/><path d="M-60-98q7-7 12 0q5-7 12 0"/></g>',
    "minato": '<path class="shore" d="M-260 60V-18C-190-44-140-34-104-14-84-2-70 4-52 8L-46 60z"/><path class="pier" d="M-70 16H132M-30 16V56M30 16V58M90 16V60"/>'
              '<g class="moored">' + "".join(f'<g style="--n:{i}">{window(x, y, w, h, i == 0)}</g>' for i, (x, y, w, h) in enumerate(((-34, -62, 72, 72), (44, -62, 58, 34), (44, -22, 58, 32)))) + "</g>",
    "uneri": '<path class="swell" d="M-760 24C-600-34-470-34-330 8S-90 58 60 10 330-40 480 4 700 46 760 20V92C600 118 470 96 330 78S60 92-90 104-470 70-760 100z"/><path class="crest" d="M-760 24C-600-34-470-34-330 8S-90 58 60 10 330-40 480 4 700 46 760 20"/>',
    "seseragi": '<path class="stream" d="M-6-42c10 16-16 24-8 40s34 14 28 34-46 20-44 44 60 26 54 56-60 34-40 78"/><path class="run" pathLength="1" d="M-6-42c10 16-16 24-8 40s34 14 28 34-46 20-44 44 60 26 54 56-60 34-40 78"/>',
    "utakata": "".join(f'<circle class="foam" cx="{x}" cy="{y}" r="{r}" style="--n:{i}"/>' for i, (x, y, r) in enumerate(((0, 0, 15), (24, 8, 10), (-24, 9, 11), (8, -20, 8), (-12, -17, 6), (44, 3, 6), (-44, 5, 7), (28, -14, 4.5), (60, 10, 3.5), (-60, 11, 4)))),
    # A pole in the water: how high the tide may come is how much room there is.
    "yutori": '<path class="pole" d="M0-112V66"/>' + "".join(f'<path class="notch" d="M0 {y}h{w}"/>' for y, w in ((-96, 16), (-62, 24), (-28, 16), (6, 24))) + '<g class="tide"><path d="M-120 0q15-9 30 0t30 0 30 0 30 0 30 0 30 0 30 0 30 0"/><circle cx="0" cy="0" r="8"/></g>',
    # The jar in the ground, a drop that falls into it, and how it rings.
    "suikin": '<path class="clay" d="M-6-50h12v7c32 3 47 25 47 48 0 18-6 31-13 41h-80c-7-10-13-23-13-41 0-23 15-45 47-48z"/>'
              '<path class="air" d="M-2-52h4v14c30 1 45 21 45 43 0 15-5 26-11 35h-72c-6-9-11-20-11-35 0-22 15-42 45-43z"/><path class="pool" d="M-43 24h86c-2 6-4 11-7 16h-72c-3-5-5-10-7-16z"/>'
              '<g class="ring">' + "".join(f'<path style="--n:{i}" d="M{-r} 24a{r} {r} 0 0 1 {2 * r} 0"/>' for i, r in enumerate((13, 24, 35))) + '</g><path class="bead" d="M0-30c4 6 6 9 6 12a6 6 0 0 1-12 0c0-3 2-6 6-12z"/>',
    "enaga": "",
    "kazahana": "",
}


def scene(size, at, id_, kind):
    w, h = size
    put = lambda n: "translate({} {}) scale({})".format(*PLACES[n][at])
    tall = at == 2
    sea = 392 if not tall else 470
    ix, iy, ik = (600, 392, 1) if not tall else (200, 470, 0.82)
    land = '<path class="rock" d="M-250 10C-214-6-196-34-150-42-116-48-104-78-58-84-22-90 26-92 64-80 104-68 112-44 156-36 200-28 214-4 256 10z"/><path class="rock near" d="M-190 10C-150-10-120-6-84-26-50-44-20-40 6-22 40 0 96-12 130-2 160 4 176 6 190 10z"/><path class="pine" d="M118-46v-34M96-66q22-34 46 0zM102-84q16-28 34 0z"/>'
    shores = f'<path class="far" d="M{w * 0.74:.0f} {sea}c30-34 60-40 96-22 30-34 76-38 {w * 0.26 - 90:.0f} -6V{sea}z"/>'
    text = f'<text x="{w * 0.795 if not tall else 340:.0f}" y="{sea - 34 if not tall else sea - 14}">niri</text><text x="{w * 0.905 if not tall else 358:.0f}" y="{sea - 44 if not tall else sea - 48}">Hyprland</text><text x="{20 if tall else 26}" y="{PLACES["minato"][at][1] - (54 if tall else 34)}">xmonad</text>'
    clips = "".join(f'<clipPath id="{id_}-b{i}"><circle cx="{x}" cy="{y}" r="{r}"/></clipPath>' for i, (x, y, r) in enumerate(((0, 0, 58), (-92, -72, 32), (44, -110, 22))))
    part = lambda n: f'<g class="p p-{n}" data-p="{n}" transform="{put(n)}">{DRAWN[n].replace("ID-", id_ + "-")}</g>'
    under = ("seseragi", "shibuki", "watari", "minato", "uneri")   # the nearest water goes over these; the others are drawn on it
    over = "".join(part(n) for n in ["utakata", "yutori", *(n for n, d in DRAWN.items() if d and n not in (*under, "utakata", "yutori", "shabon", "onogoro")), "shabon", "onogoro"])
    flows = "".join(flow(a, b, at, w) for a, b in kind)
    return (f'<svg class="scene {"tall" if tall else "wide"}" viewBox="0 0 {w} {h}" aria-hidden="true" focusable="false"><defs>{clips}'
            f'<g id="{id_}-hills"><rect class="s0" x="-60" y="-60" width="120" height="120"/><circle class="s1" cx="18" cy="-16" r="13"/><path class="s2" d="M-60 14q26-26 50-6t70-8V60H-60z"/><path class="s3" d="M-60 30q34-18 60 0t60-4V60H-60z"/></g></defs>'
            f'<circle class="sun" cx="{ix}" cy="{sea - (150 if not tall else 118)}" r="{150 if not tall else 112}"/>{shores}'
            f'<path class="sea a" d="{wave(w, sea, 5, 40, h)}"/>'
            f'<g transform="translate({ix} {iy}) scale({ik})">{land}</g>{part(under[0])}'
            f'<path class="sea b" d="{wave(w, sea + (h - sea) * 0.2, 9, 62, h)}"/>{"".join(map(part, under[1:]))}'
            f'<path class="sea c" d="{wave(w, sea + (h - sea) * 0.62, 12, 90, h)}"/>{over}'
            f'<g class="p p-kazahana">{flakes(w, sea + 40, 46 if not tall else 34)}</g><g class="shores">{text}</g><g class="flows">{flows}</g></svg>')


def flow(a, b, at, w):
    """What one part gives another, as a line of water between them."""
    (x1, y1, _), (x2, y2, _) = PLACES[a][at], PLACES[b][at]
    if a == "kazahana":
        x1, y1 = PLACES[a][at + 1]
    if b == "kazahana":
        x2, y2 = PLACES[b][at + 1][0] + (150 if at == 0 else 60), PLACES[b][at + 1][1] + 20
    if a == "seseragi":
        y1 += 130 if at == 0 else 110
    if b == "seseragi":
        y2 += 130
    mx, my = (x1 + x2) / 2, (y1 + y2) / 2 + abs(x2 - x1) * 0.16 + 14
    return f'<path class="flow from-{a} to-{b}" pathLength="1" d="M{x1:.0f} {y1:.0f}Q{mx:.0f} {my:.0f} {x2:.0f} {y2:.0f}"/>'


COUNT = [0]


def picture(pages):
    """All of them in one picture. A name leads to its page; under the hand or the Tab key it shows what it gives."""
    COUNT[0] += 1
    id_ = f"s{COUNT[0]}"
    kind = [(a, b) for a in NAMES for b in GIVES[a]]
    names, tells = [], [f'<p class="t-">{html.escape(pages["kazahana"].head["try"])}</p>']
    for n in NAMES:
        p = pages[n]
        (x, y), (u, v) = PLACES[n][1], PLACES[n][3]
        names.append(f'<li style="--x:{x / WIDE[0] * 100:.2f}%;--y:{y / WIDE[1] * 100:.2f}%;--u:{u / TALL[0] * 100:.2f}%;--v:{v / TALL[1] * 100:.2f}%"><a href="{p.url}" data-p="{n}"><b>{html.escape(p.title)}</b> {sign(p)}<small>{html.escape(p.head["what"].split(":")[0])}</small></a></li>')
        does = "; ".join(f"{html.escape(pages[b].title)} with {html.escape(w)}" for b, w in GIVES[n].items())
        tells.append(f'<p class="t-{n}"><b>{html.escape(p.title)}</b>: {html.escape(p.head["what"].partition(": ")[2])}.{f" Provides {does}." if does else ""}</p>')
    return (f'<div class="parts full" data-piece="parts"><div class="bay">{scene(WIDE, 0, id_ + "w", kind)}{scene(TALL, 2, id_ + "t", kind)}'
            f'<div class="nest" data-piece="perch" aria-hidden="true"></div><ul class="labels">{"".join(names)}</ul></div><div class="tale" aria-hidden="true">{"".join(tells)}</div></div>')


# ---------------------------------------------------------------- One after the other
def family(now, pages):
    """All of them in a row, on every one of their pages. The mark goes along from one to the next."""
    return '<nav class="family" data-piece="family" aria-label="The parts"><ul>' + "".join(
        f'<li><a href="{pages[n].url}"{" aria-current=page" if n == now else ""} title="{html.escape(role(pages[n]))}"><b>{html.escape(pages[n].title)}</b>{sign(pages[n])}</a></li>' for n in NAMES) + "</ul></nav>"


def roll(pages):
    """All of them, one under the other, with the word and the reason."""
    out = []
    for n in NAMES[1:]:
        p = pages[n]
        got = "".join(f"<li>{html.escape(pages[b].title)}: {html.escape(w)}</li>" for b, w in GIVES[n].items())
        out.append(f'<li><a href="{p.url}"><span class="sign" lang="ja" aria-hidden="true">{p.head["sign"]}</span><b>{html.escape(p.title)}</b> <i>{p.head["said"]}</i></a><div><p>{html.escape(p.head["says"])}</p><p class="word">{html.escape(p.head["word"])} {html.escape(p.head["why"])}</p>'
                   + (f"<p class=\"for\">Provides</p><ul>{got}</ul>" if got else "") + "</div></li>")
    return f'<ol class="roll">{"".join(out)}</ol>'


def opening(page, pages):
    """The word, the thing itself, and the reason. Every part has the same three, each in its own order (look/75-parts.css)."""
    h = page.head
    tries = "" if page.name == "kazahana" else f'<p class="try">{html.escape(h["try"])}</p>'   # the picture says it itself
    return f"""<header class="hero part">{family(page.name, pages)}
<div class="name"><h1 tabindex="-1"><span>{html.escape(page.title)}</span> <span class="sign" lang="ja">{h["sign"]}</span></h1>
<p class="said" aria-hidden="true">{h["said"]}</p>
<p class="says">{html.escape(h["says"])}</p></div>
<div class="alive_">{page.stage}{tries}</div>
<div class="origin"><p>{html.escape(h["word"])}</p><p>{html.escape(h["why"])}</p></div>
</header>"""


def between(page, pages):
    """What a part gives, what it gets, and the way to the next one."""
    rows = lambda pairs, way: "".join(f'<li><a href="{pages[o].url}"><b>{html.escape(pages[o].title)}</b> {sign(pages[o])}</a> <span>{html.escape(w)}</span></li>' for o, w in pairs)
    now = page.name
    out, back = list(GIVES[now].items()), [(a, GIVES[a][now]) for a in NAMES if now in GIVES[a]]
    made = '<section class="between" aria-labelledby="between"><h2 id="between">Connections</h2><div>'
    if out:
        made += f"<div><h3>Provides</h3><ul>{rows(out, 1)}</ul></div>"
    if back:
        made += f"<div><h3>Uses</h3><ul>{rows(back, 0)}</ul></div>"
    n = NAMES.index(now)
    to = pages[NAMES[(n + 1) % len(NAMES)]]
    made += "</div></section>" if out or back else ""
    return ("" if not (out or back) else made) + (f'<a class="onward" href="{to.url}" rel="next"><small>Next</small><b>{html.escape(to.title)}</b> <span class="sign" lang="ja">{to.head["sign"]}</span><span class="what">{html.escape(to.head["what"].partition(": ")[2])}</span></a>')


# ---------------------------------------------------------------- Where a text names one
def linked(body, page, pages):
    """Every name of a part in the text leads to its page, the first one with its sign."""
    find = re.compile(r"\b(" + "|".join(pages[n].title for n in NAMES) + r")\b(?!\s*<span lang)")
    by = {pages[n].title: n for n in NAMES}
    seen, shut, out = {page.name}, [], []
    for bit in re.split(r"(<[^>]+>)", body):
        if bit.startswith("<"):
            tag = re.match(r"</?(\w+)", bit)[1]
            if tag in ("a", "code", "pre", "h2", "h3", "h4", "kbd", "svg", "button", "nav", "script", "th") and not bit.endswith("/>"):
                shut = shut[:-1] if bit.startswith("</") else shut + [tag]
        elif not shut:
            def put(m):
                n = by[m[1]]
                if n == page.name:
                    return m[1]
                first = "" if n in seen else f' <span lang="ja">{pages[n].head["sign"]}</span>'
                seen.add(n)
                return f'<a class="part" href="{pages[n].url}" title="{html.escape(role(pages[n]))}">{m[1]}{first}</a>'
            bit = find.sub(put, bit)
        out.append(bit)
    return "".join(out)


def css():
    """A name under the hand, or while the picture wakes, moves its drawing and shows what it gives and gets."""
    out = []
    for n in PLACES:
        on = f".parts:is([data-at={n}],:has(a[data-p={n}]:is(:hover,:focus-visible)))"
        out.append(f"{on} .p-{n},.parts[data-wakes={n}] .p-{n}{{--p:1}}{on} .from-{n}{{stroke-dashoffset:0;opacity:.95}}{on} .to-{n}{{stroke-dashoffset:0;opacity:.45}}{on} .t-{n}{{opacity:1}}{on} a[data-p={n}]{{background:var(--ground)}}")
    for n in NAMES:
        out.append(f"[data-page={n}]{{--tall:{SIGNS[n]}}}")
    return "".join(out) + "\n"
