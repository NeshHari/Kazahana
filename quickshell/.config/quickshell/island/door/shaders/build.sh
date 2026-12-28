#!/bin/sh
# The door's shaders for every graphics system Qt draws with. The result is the same on
# every processor, so it is kept next to the source. Needs qsb (qt6-shadertools).
cd "$(dirname "$0")" || exit
for f in *.frag *.vert; do "${QSB:-qsb}" --glsl "300 es,330" --hlsl 50 --msl 12 -o "$f.qsb" "$f" || exit; done
