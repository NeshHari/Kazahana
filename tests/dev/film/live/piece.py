#!/usr/bin/env python3
"""A piece of a play, to look at a scene without the rest: piece.py PLAY FROM TO [BEFORE...] >OUT.play. FROM and TO are beginnings of
lines as they stand in the play ("58:3.4 "); BEFORE are lines for its preparation, in seconds."""
import os, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import plays
text, a, b = open(sys.argv[1]).read(), sys.argv[2], sys.argv[3]
film = plays.halves(sys.argv[1])[1]; bars = [l for l in film.splitlines() if l.startswith("bars ")]
i, j = film.index("\n" + a) + 1, film.index("\n" + b) + 1
head = [l for l in film[:i].splitlines() if l.startswith("bars ")][-1].split()[:3]; bar, beat = a.split()[0].split(":"); beat = beat.split("+")[0].split("-")[0]
print("\n".join(sys.argv[4:])); print("film"); print(f"bars {int(bar) - 1} {head[2]}"); print(f"0.05 sound song:{int(bar) * 4 * 60 / float(head[2]) - 2.1:.2f}"); print('0.1 run touch "$XDG_RUNTIME_DIR/film-label"')
print(film[i:j]); print("+ 1.2 end")
