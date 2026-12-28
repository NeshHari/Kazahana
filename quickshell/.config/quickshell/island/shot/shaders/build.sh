#!/bin/sh
# The screenshot tool's own shaders for every graphics system Qt draws with, as door/shaders/build.sh.
cd "$(dirname "$0")" || exit
for f in *.frag; do "${QSB:-qsb}" --glsl "300 es,330" --hlsl 50 --msl 12 -o "$f.qsb" "$f" || exit; done
