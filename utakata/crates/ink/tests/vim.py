#!/usr/bin/env python3
"""Asks a real Vim (9.1) what it makes of many commands, and writes vim.txt: python3 vim.py > vim.txt
A case is: text, caret as a byte, keys, text after, caret after. The settings are what Neovim begins with."""
import random, subprocess, tempfile, os
from concurrent.futures import ThreadPoolExecutor
R = random.Random(int(os.environ.get("SEED", "11")))
TEXTS = ["one two  three.four, five", "foo(bar, [baz qux]) + {a: 1}", "  if (x) {\n    call(a, b);\n    more\n  }\nend", "a\n\nb b\nb\n\n\nc d", "say \"hello there\" and 'x' \"y\"",
         "über gröste 你好 word", "x", "", "one\ntwo two\n  three\nfour", "n 7 and -12 007", "aXbXcXd", "word   \n  next line\n\n", "a_b-c d.e  f\nlast one"]
GO = "h l j k w b e W B E 0 ^ $ gg G ge gE g_ { } % fX tX FX TX fa ta 2w 3e 2b 2j 2k 3l 2h 2G 5| + - _ 2fX /b\\r ?o\\r".split()
OBJ = [a + o for a in "ia" for o in "wWp\"'`([{b"]
OPS = ["d", "c", "y", ">", "<", "gu", "gU", "g~"]
def cmd():
    k = R.random()
    if k < .20: return R.choice(GO)
    if k < .45: return R.choice(["", "", "", "2"]) + R.choice(OPS) + R.choice(GO + ["2w", "3w", "w", "e", "b"])
    if k < .60: return R.choice(OPS) + R.choice(OBJ)
    if k < .68: return R.choice(["", "2", "3"]) + R.choice(["dd", "yy", "cc", ">>", "<<", "guu", "gUU", "g~~"])
    if k < .80: return R.choice(["", "", "2", "3"]) + R.choice(["x", "X", "D", "s", "S", "C", "J", "~", "rZ", "^A", "^X", "p", "P", "yyp", "ywP", "Y"])
    if k < .90: return R.choice(["", "3"]) + R.choice("iaIA") + R.choice(["new", "a b", "q\\rr", "xy\\b"]) + "\\e"
    if k < .93: return R.choice("oO") + "line\\e"
    return R.choice(["v", "V"]) + R.choice(GO + ["iw", "ip", "i("]) + R.choice(["d", "y", "c", "~", "u", "U", "J", ">", "<", "rQ", "D", "x", "ohd", "p"])
def keys():
    s = ""
    for _ in range(R.choice([1, 1, 1, 2, 3])):
        c = cmd()
        s += c
        op = c.lstrip("0123456789") or c
        if (op[0] in "csSC" and not op.endswith("\\e")) or (op[0] in "vV" and op.endswith("c")): s += R.choice(["new", "", "a b"]) + "\\e"
        if R.random() < .25: s += R.choice([".", "j.", "w.", "2."])
    return s
cases = []
while len(cases) < int(os.environ.get("N", "6000")):
    t = R.choice(TEXTS)
    k = keys()
    places = [i for i in range(len(t.encode())) if (t.encode()[i] & 0xc0) != 0x80 and t.encode()[i] != 10] or [0]
    cases.append((t, R.choice(places), k))
KEY = {"\\e": "\\<Esc>", "\\r": "\\<CR>", "\\b": "\\<BS>", "^A": "\\<C-A>", "^X": "\\<C-X>"}
def viml(k):
    k = k.replace('"', '\\"')
    for a, b in KEY.items(): k = k.replace(a, b)
    return '"' + k + '"'
def ask(cases):
    with tempfile.TemporaryDirectory() as d:
        script = ["set nocp enc=utf-8 cpo&vim nosol ai et sw=2 ts=4 sts=0 bs=indent,eol,start nojs nf=bin,hex noswf vi= ww=b,s fo= noek belloff=all ul=1000 nois nohls", "nnoremap Y y$", "let g:out = []",
                  "func! Case(t, at, k)", "  silent! %d _", "  call setline(1, a:t)", "  let @\" = 'zz'", "  let l = byte2line(a:at + 1)", "  call cursor(l < 1 ? 1 : l, l < 1 ? 1 : a:at + 2 - line2byte(l))",
                  "  call feedkeys(a:k . \"\\<Esc>\", 'xt')", "  let p = line2byte('.') + col('.') - 2", "  call add(g:out, join(getline(1, '$'), '\\n') . \"\\t\" . (p < 0 ? 0 : p))", "endfunc"]
        for t, at, k in cases:
            lines = "[" + ",".join("'" + l.replace("'", "''") + "'" for l in t.split("\n")) + "]"
            script.append(f"call Case({lines}, {at}, {viml(k)})")
        script += [f"call writefile(g:out, '{d}/out')", "qa!"]
        open(d + "/s.vim", "w", encoding="utf-8").write("scriptencoding utf-8\n" + "\n".join(script))
        subprocess.run(["vim", "-u", "NONE", "-i", "NONE", "-N", "-n", "--not-a-term", "-T", "dumb", "-S", d + "/s.vim"], timeout=60, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env={**os.environ, "LC_ALL": "en_US.UTF-8", "TERM": "dumb"})
        return open(d + "/out", encoding="utf-8").read().split("\n")[:len(cases)]
# Vim waits a little after each one, so several wait at once.
with ThreadPoolExecutor(12) as pool: outs = sum(pool.map(ask, [cases[i:i + 500] for i in range(0, len(cases), 500)]), [])
assert len(outs) == len(cases)
print("# What Vim 9.1 answers, by tests/vim.py: text, caret, keys, text after, caret after.")
seen = set()
for (t, at, k), o in zip(cases, outs):
    line = "\t".join([t.replace("\n", "\\n"), str(at), k, o])
    if line not in seen: print(line)
    seen.add(line)
