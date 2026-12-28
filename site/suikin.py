"""Suikin's score and numbers, for a browser. The numbers of a drop, the notes, and which drops each
sound is made of are taken from suikin/src as they are written there, and only their Rust is put into
JavaScript. So a sound that is changed or added there is the same on the page. What computes the
samples is suikin.js.

What this does not understand stops the build with the line: teach it that line here."""
import json
import re
from pathlib import Path

SRC = Path(__file__).resolve().parent.parent / "suikin/src"


def numbers(text):
    return {k: float(v) for k, v in re.findall(r"(\w+): (-?[\d.]+)", text)}


def flat(text):
    """What rustfmt spread over several lines, on one line again. The entries of a table stay on lines of their own."""
    out, deep = [], 0
    for line in text.splitlines():
        if deep and line.strip().startswith("//"):
            continue
        if deep or out and re.search(r"\bfor .* in$", out[-1]):
            out[-1] += " " + line.strip()
        elif out and line.strip() == "{":
            out[-1] += " {"
        else:
            out.append(line)
        code = re.sub(r'"[^"]*"|//.*|= \[$|^\];$', "", line)
        deep += len(re.findall(r"[(\[]", code)) - len(re.findall(r"[)\]]", code))
    made = "\n".join(out)
    return re.sub(r", \}", " }", re.sub(r",? ([)\]])", r"\1", re.sub(r"([(\[]) ", r"\1", made)))


def constant(text, name):
    if not (got := re.search(rf"^\s*(?:pub )?const {name}: \w+ = (-?[\d.]+);", text, re.M)):
        raise ValueError(f"suikin/src has no number {name} any more, which site/suikin.py asks for")
    return float(got[1])


def lists(text):
    """Tuples are lists here."""
    return text.replace("(", "[").replace(")", "]")


RULES = [
    (r"//.*$", ""),
    # An arm only for the sets in which nothing slides.
    (r"^ {12}(\S[^=]*?) if v\.flow == 0\.0 => \{$", lambda m: names(m[1], "STILL") + "() => {"),
    # An arm of the match, of one line or with a block: 12 spaces in, as rustfmt has it.
    (r"^ {12}(\S[^=]*?) => \{$", lambda m: names(m[1]) + "() => {"),
    (r"^ {12}(\S[^=]*?) => (.*),$", lambda m: names(m[1]) + f"() => {{ {m[2]}; }};"),
    (r"^ {12}\}$", "};"),
    (r"for \((\w+), \(([^)]*)\)\) in \[(.*)\]\.into_iter\(\)\.enumerate\(\) \{", lambda m: f"for (let [{m[1]}, [{m[2]}]] of [{lists(m[3])}].entries()) {{"),
    (r"for \(([^)]*)\) in \[(.*)\] \{", lambda m: f"for (let [{m[1]}] of [{lists(m[2])}]) {{"),
    (r"let \(([^)]*)\) = if (.*?) \{ (.*?) \} else \{ (.*?) \};", lambda m: f"const [{m[1]}] = {m[2]} ? {lists(m[3])} : {lists(m[4])};"),
    # In a loop, a moment that is moved a little.
    (r"let at = ", "at = "),
    (r"Shape::(\w+) \{ ", r'{ is: "\1", '),
    (r" as f64", ""),
    (r"\.unwrap_or\((\w+)\)", r" ?? \1"),
]


def names(arm, table="NOTES"):
    return "".join(f"{table}[{'BELL' if n == 'BELL' else json.dumps(n.strip(chr(34)))}] = " for n in arm.split(" | "))


def notes(score):
    body = score.split("match name {\n", 1)[1].split("\n        }\n    }\n", 1)[0]
    out = []
    for line in body.splitlines():
        made = line
        for old, new in RULES:
            made = re.sub(old, new, made)
        if re.search(r"::|\blet \(|\blet \w+ =|\bas \w|=> [^{]|\bmatch\b|&|\.iter|\.\.|\bif \w+ \w", made):
            raise ValueError(f"suikin/src/score.rs has a line that site/suikin.py does not understand: {line.strip()}")
        out.append(made.strip())
    return "\n".join(l for l in out if l)


def script():
    voice, score, turns, mixer, lib = (flat((SRC / f"{f}.rs").read_text()) for f in ("voice", "score", "turns", "mixer", "lib"))
    sets = {name: numbers(v) for name, v in re.findall(r'\("(\w+)", Voice \{ (.*?) \}\)', voice)}
    drift = re.search(r"DRIFT: Drift = Drift \{ cents: ([\d.]+), deep: \((.*?)\), long: \((.*?)\) \}", voice)
    pitches = dict(re.findall(r"^const (\w\d): f64 = ([\d.]+);", score, re.M))
    steps = re.search(r"STEPS: \[f64; \d\] = (\[.*?\]);", score)[1]
    loud = {k: float(v) for k, v in re.findall(r'^    \("(\w+)", (-?[\d.]+)\),', score, re.M)}
    beat = re.search(r"const BEAT: f64 = ([\d./ ]+);", score)[1]
    has = {"LOW": constant(voice, "LOW"), "PRESS": constant(lib, "PRESS"), "USUAL": constant(lib, "USUAL"), "MORE": constant(lib, "MORE"),
           "STEP": constant(score, "STEP"), "BELL_LOUD": constant(score, "BELL_LOUD"), "ROOM": constant(mixer, "ROOM"), "JOIN": constant(mixer, "JOIN"), "TAIL": constant(mixer, "TAIL"),
           **{k: constant(turns, k) for k in ("SAME", "SLOW", "QUICK", "REST", "TIRED", "SOFT", "ROW", "CALM", "RIPPLE", "SPLASH", "MIDDLE", "BREATH")}}
    if not (sets and drift and loud and len(pitches) > 7):
        raise ValueError("suikin/src is written in another way than site/suikin.py reads it")
    dump = lambda x: json.dumps(x, separators=(",", ":"))
    return (f"const SUIKIN = (() => {{\nconst {', '.join(f'{k} = {v}' for k, v in pitches.items())}, STEPS = {steps}, BEAT = {beat}, BELL = \"bell\";\n"
            f"const SETS = {dump(sets)}, SOUNDS = {dump(loud)}, DRIFT = {{ cents: {drift[1]}, deep: [{drift[2]}], long: [{drift[3]}] }};\n"
            f"const HAS = {dump(has)};\n"
            # What the lines of the score say by themselves: the sheet they are written on is `self`.
            "const notes = (self, name, drip) => {\nconst v = self.v, long = self.long, NOTES = {}, STILL = {};\n" + notes(score) + "\n((v.flow ? null : STILL[name]) ?? NOTES[name] ?? NOTES._)();\n};\n"
            f"const PITCHES = {{ {', '.join(pitches)} }};\nreturn {{ SETS, SOUNDS, STEPS, BEAT, BELL, DRIFT, PITCHES, HAS, notes }};\n}})();\n")
