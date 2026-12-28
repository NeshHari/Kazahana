"""What the pages of the XMonad Starter Kit are made from: versions.toml, xmonad/modules.toml, the recipes and
the config itself. Nothing in here is written down twice, and what is missing stops the build with a sentence
that says which file it is. Used by site/build."""
import datetime
import html
import re
import tomllib
from collections import Counter

CONFIG = "xmonad/.config/xmonad"
LIB = f"{CONFIG}/lib/Custom"
PACKAGES = {"core": ("xmonad", "xmonad"), "contrib": ("xmonad-contrib", "contrib"), "extras": ("xmonad-extras", "extras"), "port": ("Added by the port", "port")}
# What the site calls a state, and what that means.
STATES = {
    "works": ("Works", "does what its documentation says"),
    "differs": ("Works differently", "does its job, but something is not as on X11. The entry says what"),
    "nothing": ("Does nothing", "compiles, so a config that imports it does too, but Wayland has no such thing"),
    "part": ("Used by others", "types and helpers for other modules. It was tried through those"),
    "config": ("Someone's config", "the config of one person, kept as an example, or a draft"),
    "text": ("Documentation", "has no code in it"),
    "not-built": ("Not built", "is in the package, but the kit does not install it"),
}
esc = html.escape


class Missing(ValueError):
    pass


def begin(repo, inline, code):
    """Reads all of it. `inline` and `code` are the build's own, for words with marks and for code."""
    global REPO, INLINE, CODE, VERSIONS, MODULES, RECIPES
    REPO, INLINE, CODE = repo, inline, code
    VERSIONS = read_versions()
    RECIPES = read_recipes()
    MODULES = read_modules()


def text_of(path, what):
    file = REPO / path
    if not file.is_file():
        raise Missing(f"{path} is not there: {what}")
    return file.read_text()


def table_of(path, what):
    try:
        return tomllib.loads(text_of(path, what))
    except tomllib.TOMLDecodeError as e:
        raise Missing(f"{path} cannot be read: {e}") from e


def needs(path, it, keys):
    for k in keys:
        if not it.get(k):
            raise Missing(f"{path}: {it.get('name', 'an entry without a name')} has no {k}")


def day(text, short=False):
    try:
        d = datetime.date.fromisoformat(str(text))
    except ValueError as e:
        raise Missing(f"{text} is no date like 2026-12-27") from e
    return f"{d.day} {d:%b} {d.year}" if short else f"{d.day} {d:%B} {d.year}"


# ---------------------------------------------------------------- Versions
def read_versions():
    path, out = "versions.toml", {}
    for kind, all_ in table_of(path, "the site takes the supported versions from it").items():
        for v in all_ if isinstance(all_, list) else []:
            needs(path, v, ("name", "version"))
            out[v["name"]] = {**v, "kind": kind}
    for name in ("xmonad", "xmonad-contrib", "xmonad-extras", "Minato", "niri", "Hyprland"):
        if name not in out:
            raise Missing(f"{path} has no {name}")
    return out


def version(name):
    if name not in VERSIONS:
        raise Missing(f"versions.toml has no {name}")
    return VERSIONS[name]["version"]


def versions():
    """The supported versions as windows in the kit's own layout: xmonad is the main one. The day on which they were tried is
    said once, and again only with one that was tried on another day, or not yet. A desktop that can be added and has no day
    is left out of that sentence."""
    first = ["xmonad", "xmonad-contrib", "xmonad-extras", "Minato"]
    shown = first + [n for n, v in VERSIONS.items() if v["kind"] == "wm" and n not in first]
    dates = Counter(str(v["tried"]) for v in VERSIONS.values() if v.get("tried"))
    most = dates.most_common(1)[0][0] if dates else ""
    added = [n for n in shown if n not in first]   # not in the kit until somebody adds it
    other = lambda v: "" if not most or v["name"] in added and not v.get("tried") or str(v.get("tried", "")) == most else f"Tried on {day(v['tried'])}" if v.get("tried") else "Not tried yet"

    def tile(v):
        about = INLINE(v["also"][0].upper() + v["also"][1:]) if v.get("also") else ROLES.get(v["name"], "")
        return (f'<li><b>{esc(v["name"])}</b> <strong style="--n:{len(v["version"])}">{esc(v["version"])}</strong>' + (f" <span>{about}</span>" if about else "")
                + (f" <small>{other(v)}</small>" if other(v) else "") + "</li>")
    tools = [v for v in VERSIONS.values() if v["kind"] == "tool"]
    rest = "".join(f'<li>{esc(v["name"])} <b>{esc(v["version"])}</b>{f" ({other(v).lower()})" if other(v) else ""}</li>' for v in tools)
    whole = all(VERSIONS[n].get("tried") for n in added)
    tried = f'{", " if whole else ". What the kit installs was "}tried here on <time datetime="{most}">{day(most)}</time>' if most else ""
    return (f'<div class="versions_"><p class="tried">The newest releases{tried}.</p>'
            f'<ul class="tall">{"".join(tile(VERSIONS[n]) for n in shown)}</ul>' + (f'<ul class="tools" aria-label="Built with">{rest}</ul>' if rest else "") + "</div>")


# Beside a number there is room for a few words only; "about" in versions.toml is a sentence.
ROLES = {"xmonad": "Window manager", "xmonad-contrib": "Layouts, actions, hooks and prompts", "xmonad-extras": "More modules",
         "Minato": "Our Wayland compositor", "niri": "To add, if you like", "Hyprland": "To add, if you like"}


# ---------------------------------------------------------------- Modules
def camel(name):
    """"PerScreen" as "Per Screen", for searching."""
    return re.sub(r"(?<=[a-z])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])", " ", name)


def read_modules():
    path = "xmonad/modules.toml"
    got = table_of(path, "the site takes the list of modules from it").get("module", [])
    if not got:
        raise Missing(f"{path} has no [[module]] in it")
    seen = set()
    for m in got:
        needs(path, m, ("name", "package", "state", "about"))
        if m["package"] not in PACKAGES:
            raise Missing(f"{path}: {m['name']} has the package {m['package']}, and the site knows {', '.join(PACKAGES)}")
        if m["state"] not in STATES:
            raise Missing(f"{path}: {m['name']} has the state {m['state']}, and the site knows {', '.join(STATES)}")
        if m["state"] in ("differs", "nothing") and not m.get("note"):
            raise Missing(f"{path}: {m['name']} has the state {m['state']}, and no note says why")
        if m["name"] in seen:
            raise Missing(f"{path} has {m['name']} twice")
        seen.add(m["name"])
    return got


def count(what):
    """How many modules a package or a state has, or all of them."""
    if what == "modules":
        return len(MODULES)
    if what == "recipes":
        return sum(not r["helps"] for r in RECIPES)
    return sum(m[("package" if what in PACKAGES else "state")] == what for m in MODULES) if what in PACKAGES or what in STATES else None


# Hackage has a page only for what a package exposes. site/check --outside finds a name that is missing here.
UPSTREAM = {"XMonad.Hooks.Qubes"}
NO_PAGE = {"XMonad.Config." + n for n in ("Example", "LXQt", "Monad", "Prime", "Saegesser", "Alt", "Alt.Desktop", "Alt.Internal", "Alt.QQ", "Alt.Sample1", "Alt.Types")} | {"XMonad.Hooks.EvalServer"}


def docs(m):
    """Where its documentation is. What only the port has is in none."""
    if m["package"] == "port" or m["name"] in NO_PAGE:
        return ""
    package = PACKAGES[m["package"]][0]
    if m["name"] in UPSTREAM:   # newer than the release, so Hackage does not have it yet
        return f"https://xmonad.github.io/xmonad-docs/{package}/{m['name'].replace('.', '-')}.html"
    return f"https://hackage.haskell.org/package/{package}-{version(package)}/docs/{m['name'].replace('.', '-')}.html"


def ended(text):
    """A note is a sentence, with or without its full stop."""
    text = text.strip()
    return text if text[-1] in ".!?" else text + "."


def section_of(m):
    parts = m["name"].split(".")
    return parts[1] if len(parts) > 2 else ""


def modules(heading):
    """Every module, by package and kind. `heading` makes a heading with its own address."""
    most = Counter(str(m["tried"]) for m in MODULES if m.get("tried")).most_common(1)
    most = most[0][0] if most else ""
    uses = {}
    for r in (r for r in RECIPES if not r["helps"]):
        for name in r["imports"]:
            uses.setdefault(name, []).append(r)

    def row(m):
        before, _, last = m["name"].rpartition(".")
        name = (f"<span>{esc(before)}.<wbr></span>" if before else "") + esc(last)
        to = docs(m)
        name = f'<a href="{to}">{name}</a>' if to else f'<b tabindex="-1">{name}</b>'
        says = [ended(m["note"])] if m.get("note") else []
        if m.get("tried") and str(m["tried"]) != most:
            says.append(f'Tried on {day(m["tried"])}.')
        note = f'<p>{INLINE(" ".join(says))}</p>' if says else ""
        recipe = "".join(f' <a class="uses" href="recipes.html#{r["id"]}">Recipe: {esc(r["title"])}</a>' for r in uses.get(m["name"], []))
        return f'<li id="{esc(m["name"])}" data-s="{m["state"]}">{name} <span>{INLINE(m["about"])}{recipe}</span> <i>{STATES[m["state"]][0]}</i>{note}</li>'

    out = []
    for package, (title, _) in PACKAGES.items():
        mine = [m for m in MODULES if m["package"] == package]
        if not mine:
            continue
        kinds = {}
        for m in mine:
            kinds.setdefault(section_of(m), []).append(m)
        out.append(f'<section data-of="{package}">{heading(2, title, "all-" + package)}')
        for kind, them in sorted(kinds.items()):
            if len(kinds) > 1 and kind and package != "port":
                out.append(heading(3, kind, f"{package}-{kind.lower()}"))
            out.append(f'<ul class="mods">{"".join(map(row, sorted(them, key=lambda m: m["name"])))}</ul>')
        out.append("</section>")
    return f'<div class="list_"><p class="with-js">If you have a config already, copy all its imports into the field.</p><div data-piece="modules"></div>{"".join(out)}</div>'


def states():
    """What the words mean, how often each is there, and which modules are not as on X11."""
    rows, names = [], []
    there = [p for p in PACKAGES if count(p)]
    for s, (name, means) in STATES.items():
        mine = [m for m in MODULES if m["state"] == s]
        if not mine:
            continue
        cells = "".join(f'<td role="cell" data-of="{PACKAGES[p][1]}">{sum(m["package"] == p for m in mine) or "–"}</td>' for p in there)
        rows.append(f'<tr role="row"><td role="cell"><strong>{name}</strong> <span class="near">{esc(means)}</span></td>{cells}</tr>')
        if s in ("differs", "nothing", "not-built"):
            links = ", ".join(f'<a href="#{esc(m["name"])}">{esc(m["name"].removeprefix("XMonad."))}</a>' for m in mine)
            names.append(f"<p><strong>{name}:</strong> {links}.</p>")
    head = "".join(f'<th role="columnheader">{h}</th>' for h in ("State", *(PACKAGES[p][1] for p in there)))
    return (f'<div class="scroll" tabindex="0" role="region" aria-label="The states"><table class="many states" role="table"><thead role="rowgroup"><tr role="row">{head}</tr></thead><tbody role="rowgroup">{"".join(rows)}</tbody></table></div>'
            + how_tried() + "".join(names))


def how_tried():
    """Which of them were run by themselves on Minato, and how the others were tried."""
    did = Counter(str(m["tried"]) for m in MODULES if m.get("tried"))
    before = "tried in December 2026 on River, whose protocols Minato speaks, or through the modules that use them"
    if not did:
        return f"<p>They were {before}.</p>"
    days = sorted(did)
    when = f"on {day(days[0])}" if len(days) == 1 else f"between {day(days[0])} and {day(days[-1])}"
    rest = any(not m.get("tried") and m["state"] in ("works", "differs", "nothing") for m in MODULES)
    return f"<p>{sum(did.values())} of them were run by themselves on Minato {when}." + (f" The others were {before}." if rest else "") + "</p>"


def found():
    """What the search of the site knows of the modules."""
    return [{"u": f"modules.html#{m['name']}", "t": m["name"].removeprefix("XMonad.") or m["name"], "p": "Modules", "s": re.sub(r"[`*]", "", f"{m['about']}. {m.get('note', '')}".strip()),
             "w": f"{camel(m['name'].rpartition('.')[2])} xmonad {PACKAGES[m['package']][1]} module"} for m in MODULES]


# ---------------------------------------------------------------- The config
def said(text):
    """The first haddock comment of a module, as lines, and the text without it."""
    lines = text.split("\n")
    at = next((i for i, l in enumerate(lines) if l.startswith("-- |")), None)
    head = next((i for i, l in enumerate(lines) if re.match(r"module\b", l)), len(lines))
    if at is None or at > head:
        return [], text   # some written files have a plain comment there
    end = at
    while end < len(lines) and lines[end].startswith("--"):
        end += 1
    return [re.sub(r"^-- ?\|? ?", "", l) for l in lines[at:end]], "\n".join(lines[:at] + lines[end:]).strip("\n")


def sentences(lines):
    """The first paragraph of a comment, and what follows it."""
    text = "\n".join(lines).strip()
    first, _, rest = text.partition("\n\n")
    first = " ".join(first.split())
    return first[:-1] + "." if first.endswith(":") else first, rest   # what followed the colon is code


def haddock(text):
    """The marks of Haddock as those of the pages."""
    text = re.sub(r"@([^@\n]+)@", r"`\1`", text)
    text = re.sub(r"(?<![\w'])'([A-Za-z][\w.]*)'(?!\w)", r"`\1`", text)
    return re.sub(r"(?<![\w`./\"])((?:XMonad|Custom)(?:\.[A-Z]\w*)+|~/[\w./-]*\w|M-(?:[A-Z]1?-)*(?:[a-z0-9]|Space|Escape|Tab)\b)(?!`)", r"`\1`", text)


def customs(groups):
    """Each module of lib/Custom with what it is for, from its own first comment. groups: lines of `Heading | MyA MyB`;
    what no line names comes last, so that a new module is there by itself."""
    files = {f.stem: f for f in sorted((REPO / LIB).glob("*.hs"))}
    left, out = dict(files), []
    lines = [[c.strip() for c in l.split("|")] for l in groups if l.strip()]
    for title, names in [*lines, ("Also there", None)]:
        them = list(left) if names is None else names.split()
        if gone := [n for n in them if n not in files]:
            raise Missing(f"{LIB} has no {', '.join(gone)}.hs")
        rows = ""
        for n in them:
            left.pop(n, None)
            about = sentences(said(files[n].read_text())[0])[0] or WRITTEN.get(n) or "Written by a script of the repository; change its source instead."
            rows += f'<tr role="row" id="{n}"><td role="cell"><code>{n}.hs</code></td><td role="cell">{INLINE(haddock(about))}</td></tr>'
        if rows:
            out.append(f'<table class="pair files" role="table"><caption>{esc(title)}</caption><tbody role="rowgroup">{rows}</tbody></table>')
    return "".join(out)


# Files that a script writes have no comment for a reader.
WRITTEN = {"MyCatppuccin": "The colours of the theme in use. `themes/build` writes it from `themes/*.toml`.",
           "MyKeyList": "Every key and what it does. `keys/build` writes it from `keys/keys.toml`."}


def excerpt(file, begins, ends=""):
    """Some lines of a file of the config: from the one that has `begins` to the next empty one, or to the one that has `ends`."""
    path = file if "/" in file else f"{LIB}/{file}" if file.startswith("My") else f"{CONFIG}/{file}"
    lines = text_of(path, "a chapter of the config shows lines of it").split("\n")
    at = next((i for i, l in enumerate(lines) if begins in l), None)
    if at is None:
        raise Missing(f"{path} has no line with {begins!r} any more: a chapter of the config shows it")
    end = at
    while end < len(lines) and (ends or lines[end].strip()):
        end += 1
        if ends and ends in lines[end - 1]:
            break
    else:
        if ends:
            raise Missing(f"{path} has no line with {ends!r} after {begins!r}: a chapter of the config shows it")
    got = "\n".join(l.replace(" ||| ", "\n  ||| ") if len(l) > 88 else l for l in lines[at:end]).split("\n")
    margin = min(len(l) - len(l.lstrip()) for l in got if l.strip())
    kind = {"hs": "haskell", "toml": "toml", "yaml": "toml"}.get(path.rsplit(".", 1)[-1], "text")
    short = path.removeprefix(f"{CONFIG}/")
    return f'<figure class="lines"><figcaption><code>{esc(short)}</code></figcaption>{CODE(chr(10).join(l[margin:] for l in got), kind)}</figure>'


def demo(keys):
    """The lines of the config that the demo runs on: these keys. The demo lights the one in use."""
    known = {k: line for line, k in re.findall(r'^\s*[\[,] (\("([^"]+)", .*\))$', text_of(f"{LIB}/MyKeyList.hs", "the demo shows its keys"), re.M)}
    rows = []
    for k in keys.split():
        if k not in known:
            raise Missing(f"{LIB}/MyKeyList.hs has no key {k}: the demo shows it")
        key = re.sub(r"^M-(S-)?", "", k)
        in_demo = ("Shift+" if k.startswith("M-S-") else "") + {"<Return>": "Enter", "<Space>": "Space"}.get(key, key)
        rows.append(f'<i data-key="{esc(in_demo)}">{esc(known[k])}</i>')
    file = "lib/Custom/MyKeyList.hs"
    return f'<figure class="lines runs"><figcaption><code>{file}</code></figcaption><pre class="plain" tabindex="0" role="region" aria-label="{file}"><code>{"".join(rows)}</code></pre></figure>'


# ---------------------------------------------------------------- Recipes
def read_recipes():
    """Each file in recipes/ begins with a comment: what it does, then where its two lines go, a paragraph that ends with a
    colon, then the lines, each after '-- > ', then 'Keys: …'. What the recipes share begins with 'Not a recipe:'."""
    folder = f"{CONFIG}/recipes"
    files = sorted((REPO / folder).glob("*.hs"))
    if not files:
        raise Missing(f"{folder} has no recipe: the site makes a card from each")
    out = []
    for f in files:
        comment, code_ = said(f.read_text())
        on = [l[1:].removeprefix(" ") for l in comment if l.startswith(">")]
        paragraphs = [" ".join(p.split()) for p in "\n".join(l for l in comment if not l.startswith(">")).split("\n\n") if p.strip()]
        helps = bool(paragraphs) and paragraphs[0].startswith("Not a recipe:")
        if not paragraphs or not on and not helps:
            raise Missing(f"{folder}/{f.name}: its first comment has to say what it does, and the lines that switch it on, each after '-- > '")
        name = camel(re.sub(r"^My", "", f.stem))
        first, rest = paragraphs[0].removeprefix("Not a recipe:").strip(), paragraphs[1:]
        # "Topic spaces: a workspace for …" has its title in front.
        title, colon, says = first.partition(": ")
        if not colon or len(title) > 40 or "," in title:
            title, says = name[0] + name[1:].lower(), first
        out.append({"id": re.sub(r"[^a-z0-9]+", "-", name.lower()), "title": title, "file": f.name, "helps": helps, "on": on, "code": code_,
                    "says": [says[0].upper() + says[1:], *(p for p in rest if not p.endswith(":") and not p.startswith("Keys:"))],
                    "where": next((p[:-1] for p in rest if p.endswith(":")), "In `xmonad.hs`, with the other imports and in the list `parts`"),
                    "keys": next((p[5:].strip() for p in rest if p.startswith("Keys:")), ""),
                    "imports": re.findall(r"^import (?:qualified )?(XMonad\.[\w.]+)", code_, re.M), "own": re.findall(r"^import (?:qualified )?(\w+)\b(?!\.)", code_, re.M)})
    return out


def recipes(heading):
    known, helps = {m["name"] for m in MODULES}, {r["file"].removesuffix(".hs"): r for r in RECIPES if r["helps"]}
    cards = [r for r in RECIPES if not r["helps"]]
    file_names = lambda text: re.sub(r"(?<![\w`/])((?:lib/Custom/)?\w+\.hs)\b(?!`)", r"`\1`", text)
    words = lambda text: INLINE(haddock(file_names(text)))
    out = ['<ul class="jump">' + "".join(f'<li><a href="#{r["id"]}">{esc(r["title"])}</a></li>' for r in cards) + "</ul>"]
    for r in cards:
        uses = [f'<a href="modules.html#{n}">{n.removeprefix("XMonad.")}</a>' for n in dict.fromkeys(r["imports"]) if n in known]
        with_ = [f'<a href="#{helps[n]["id"]}">{n}.hs</a>' for n in dict.fromkeys(r["own"]) if n in helps]
        foot = ([f"Uses {', '.join(uses)}."] if uses else []) + ([f"Needs {', '.join(with_)} from the same folder."] if with_ else [])
        out.append(f'<section class="recipe">{heading(2, r["title"], r["id"])}{"".join(f"<p>{words(p)}</p>" for p in r["says"])}'
                   + (f'<p><strong>Keys:</strong> {words(ended(r["keys"]))}</p>' if r["keys"] else "")
                   + f'<figure class="lines"><figcaption>{words(r["where"])}:</figcaption>{CODE(chr(10).join(r["on"]), "haskell")}</figure>'
                   f'<details><summary>The recipe, <code>recipes/{esc(r["file"])}</code></summary>{CODE(r["code"], "haskell")}</details>'
                   + (f'<p class="uses">{" ".join(foot)}</p>' if foot else "") + "</section>")
    for r in helps.values():
        out.append(f'<section class="recipe">{heading(2, "What they share", r["id"])}{"".join(f"<p>{words(p)}</p>" for p in r["says"])}'
                   f'<details><summary><code>recipes/{esc(r["file"])}</code></summary>{CODE(r["code"], "haskell")}</details></section>')
    return "".join(out)
