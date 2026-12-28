#!/usr/bin/env bash
# The round bird as a picture: awake, from the front, with nothing behind it.
#   still.sh SIZE THEME [OUT.png]    SIZE pixels to a side; THEME is one of ../themes, like dark or rose-pine
# The square is the logo's: the bird stands in it where it stands in docs/art/logo-*.svg.
# It needs qs and a running desktop, and no graphics card: without one it takes longer.
set -eu
fail() { echo "still.sh: $*" >&2; exit 1; }
size=${1:-} theme=${2:-} out=${3:-bird-${2:-}-${1:-}.png}
[[ $size =~ ^[1-9][0-9]{1,3}$ ]] && [ "$size" -ge 16 ] && [ "$size" -le 4096 ] || fail "usage: still.sh SIZE THEME [OUT.png], with a SIZE from 16 to 4096"
command -v qs >/dev/null || fail "qs (quickshell) is not in PATH"
[ -d "$(dirname "$out")" ] || fail "there is no folder $(dirname "$out")"
island=$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)
# The light on the bird is that of the theme's wallpapers, which may be those of another theme (`walls`).
walls=
[[ ! $theme =~ ^[a-z-]+$ ]] || [ ! -e "$island/themes/$theme.json" ] || walls=$(sed -n 's/^ "walls": "\(.*\)",$/\1/p' "$island/themes/$theme.json")
[ -n "$walls" ] || fail "no theme \"$theme\" in $island/themes"
# Quickshell finds imports only below the folder of the main file, so what the bird needs is copied together.
room=$(mktemp -d); trap 'rm -rf "$room"' EXIT
for f in Theme.qml Look.qml Watched.qml sky.mjs themes seseragi door; do cp -rL "$island/$f" "$room/"; done
printf 'import Quickshell\nimport qs.door\nShellRoot { Still {} }\n' >"$room/shell.qml"

try() { # with these variables set as well
  rm -f "$room/bird.png"
  env -u QT_QUICK_BACKEND QSG_RHI_BACKEND=opengl XDG_STATE_HOME="$room/state" SIZE="$size" THEME="$walls" OUT="$room/bird.png" "$@" \
    timeout -k 5 240 qs -p "$room/shell.qml" --no-color >"$room/log" 2>&1 || true
  [ -s "$room/bird.png" ] && ! grep -Eqi 'ShaderEffect.*(fail|error)|is not a type|TypeError|ReferenceError' "$room/log"
}
draw() {
  local scale; try "$@" && return
  scale=$(sed -n 's/.*STILL scale \([0-9.]*\).*/\1/p' "$room/log"); [ -n "$scale" ] || return 1
  try QT_SCALE_FACTOR="$(awk -v s="$scale" -v had="${QT_SCALE_FACTOR:-1}" 'BEGIN { printf "%.8f", had / s }')" "$@"
}
# If the graphics card fails, the processor draws it.
draw || draw LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe || { tail -n 8 "$room/log" >&2; fail "the picture was not written"; }
# A PNG has its width and height in bytes 17 to 24.
read -r a b c d e f g h < <(od -An -tu1 -j16 -N8 "$room/bird.png")
w=$(((a << 24) + (b << 16) + (c << 8) + d)) high=$(((e << 24) + (f << 16) + (g << 8) + h))
[ "$w" = "$size" ] && [ "$high" = "$size" ] || fail "the picture came out as ${w}x$high, not ${size}x$size"
cp "$room/bird.png" "$out" || fail "$out was not written"
echo "$out"
