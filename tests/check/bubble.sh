# Drags a tile and releases it, for tests/check/bubble and w-bubble. After common.sh:
#
#   tiles INK three=#… two=#… one=#…   windows of these colours (INK: see window.qml), tiled:
#                                      one on the left, two stacked on the right
#   grab                               lifts the left one and holds it over the upper right one
#   go gentle|thrown|escape 0.1        releases it with the clock at this speed, and takes pictures until it rests:
#                                      $out/NAME-0000.ppm …, NAME-rest.ppm, and NAME.txt with the times
#   carry turn|stop|shake 0.1          carries the left one over its own darkened tile, and takes pictures until it
#                                      rests: $out/NAME-0000.ppm …, and NAME.txt with the pointer's positions
#   place left|right                   the geometry of that tile: x y width height
wide=1600 high=1000
kin() { printf '%s\n' "$@" >"$dir/kin"; }
tiles() {
  local t ink=$1; shift
  for t in "$@"; do
    QT_QUICK_BACKEND=software WINDOW_COLOUR=${t##*=} WINDOW_INK=$ink WINDOW_TITLE=${t%%=*} "$desk" run setsid qs -p "$here/window.qml" >/dev/null 2>&1 &
    # Wait for each window, so that they always tile in the same order.
    for _ in $(seq 200); do grep -q "\"title\": *\"${t%%=*}\"" "$dir/run/xmonad/_DESK" && break; sleep 0.1; done
    grep -q "\"title\": *\"${t%%=*}\"" "$dir/run/xmonad/_DESK" || fail "the window ${t%%=*} did not come"
  done
  sleep 1; rest
}
_wins() {
  python3 - "$dir/run/xmonad/_DESK" "$1" <<'PY'
import json, sys
wins = sorted(json.load(open(sys.argv[1]))["ws"][0]["wins"], key=lambda w: (w["x"], w["y"]))
if sys.argv[2] == "all": print(*(f'{w["title"]}:{w["x"]},{w["y"]},{w["w"]},{w["h"]}' for w in wins))
else:
    w = wins[0 if sys.argv[2] == "left" else 1]
    print(w["x"], w["y"], w["w"], w["h"])
PY
}
# The animation clock at each moment, from the island's trace.
_clock() { grep -a 'trace ' "$dir/island.log" | sed 's/.*trace \([0-9]*\) \([0-9.]*\).*/\1 \2/' >"$out/$1.clock" || true; }
place() { _wins "$1"; }
layout() { _wins all; }
carried() { grep -q "^$1" "$dir/run/xmonad/_CARRY"; }
grab() {
  local x y w h X Y; read -r x y w h < <(place left); read -r X Y _ _ < <(place right)
  from=$((X + 130)) level=$((Y + 150))
  kin "m $((x + w / 2)) $((y + h / 2)) $wide $high" "s 200" "d 125" "s 120" "b 272 1" "s 150" \
    "m $((x + w / 2 + 100)) $((y + h / 2)) $wide $high" "s 160" "m $((X + 60)) $((Y + 120)) $wide $high" "s 120" "m $from $level $wide $high"
  wait_ carried "carry " || fail "the tile was not lifted"
  sleep 1.2; rest
}
go() {
  local name=$1 speed=$2 i=0 t steps=() n end=land X Y W H
  ask speed "$speed"
  if [ "$name" = escape ]; then end=return-tile; read -r X Y W H < <(place left); else read -r X Y W H < <(place right); fi
  "$desk" run grim -t ppm "$out/$name-held.ppm"
  case $name in
  # About 2000 pixels a second by the animation clock.
  thrown) for n in $(seq 12); do steps+=("m $((from + n * 14)) $((level + n * 7)) $wide $high" "s $(awk -v s="$speed" 'BEGIN {printf "%d", 7.8 / s}')"); done
    kin "${steps[@]}" "b 272 0" ;;
  gentle) kin "b 272 0" ;;
  escape) kin "d 1" "s 60" "u 1" ;;
  esac
  for _ in $(seq 1000); do carried $end && break; sleep 0.01; done
  carried $end || fail "$name: it was not released"
  date +"start %s%3N" >"$out/$name.txt"; echo "place $X $Y $W $H" >>"$out/$name.txt"
  # A picture every 10 ms of the animation clock, as far as the machine keeps up.
  local first; first=$(date +%s%3N)
  while :; do
    t=$(date +%s%3N); printf -v n '%s-%04d.ppm' "$name" $i
    "$desk" run grim -t ppm "$out/$n"
    echo "$n $t $(date +%s%3N)" >>"$out/$name.txt"
    i=$((i + 1))
    # Something else may still move, such as the clock at the turn of the minute, so stop after two seconds of animation.
    [ $((i % 5)) -gt 0 ] || [ "$(ask moving)" != 0 ] || break
    [ $((t - first)) -lt "$(awk -v s="$speed" 'BEGIN {printf "%d", 2000 / s}')" ] || break
    sleep "$(awk -v s="$speed" -v t="$(($(date +%s%3N) - t))" 'BEGIN {w = 0.01 / s - t / 1000; print (w > 0 ? w : 0)}')"
  done
  ask speed 1; kin "b 272 0" "u 125"; sleep 0.3; rest
  "$desk" run grim -t ppm "$out/$name-rest.ppm"
  _clock "$name"
}
# Writes the pointer's path. Speeds are pixels a second by the animation clock.
_way() {
  python3 - "$dir/kin" "$wide" "$high" "$@" <<'PY'
import math, sys
kin, wide, high, name, speed, x, y = *sys.argv[1:5], *map(float, sys.argv[5:8])
step, at = 0.01, []
def go(seconds, across, down):
    global x, y
    for _ in range(round(seconds / step)):
        x += across * step; y += down * step; at.append((x, y))
if name == "turn": go(0.18, 1600, 0); go(0.18, 0, 1600)
elif name == "stop": go(0.18, 1600, 0)
else:
    for i in range(70): at.append((x + 150 * math.sin(i * step * 22), y + 90 * math.sin(i * step * 15)))
open(kin, "w").write("".join(f"m {round(a)} {round(b)} {wide} {high}\ns {round(1000 * step / speed)}\n" for a, b in at))
PY
}
carry() {
  local name=$1 speed=$2 x y w h X Y i=0 n a b c last= seen=0 _; read -r x y w h < <(place left)
  X=$((x + w / 2)) Y=$((y + h / 2)); [ "$name" = shake ] || { X=$((x + 230)); Y=$((y + 260)); }
  kin "m $((x + w / 2)) $((y + h / 2)) $wide $high" "s 200" "d 125" "s 120" "b 272 1" "s 150" "m $((x + w / 2 + 60)) $((y + h / 2)) $wide $high" "s 200" "m $X $Y $wide $high"
  wait_ carried "carry " || fail "the tile was not lifted"
  sleep 1.6; rest
  "$desk" run grim -t ppm "$out/$name-held.ppm"
  ask speed "$speed"; echo "place $x $y $w $h" >"$out/$name.txt"
  _way "$name" "$speed" "$X" "$Y" & # in the background: writing blocks until vinput has read it
  while :; do
    printf -v n '%s-%04d.ppm' "$name" $i
    # The pointer's position according to xmonad, before and after the picture.
    read -r _ _ a b _ <"$dir/run/xmonad/_CARRY"; "$desk" run grim -t ppm "$out/$n"; c=$(cut -d' ' -f3,4 "$dir/run/xmonad/_CARRY"); echo "$n $a $b $c $(date +%s%3N)" >>"$out/$name.txt"
    # The pointer has stopped once ten pictures show it in the same place. Under Less motion nothing else tells.
    [ "$c" = "$last" ] && seen=$((seen + 1)) || seen=0; last=$c
    i=$((i + 1)); [ $seen -lt 10 ] || [ $i -lt 20 ] || [ $((i % 5)) -gt 0 ] || [ "$(ask moving)" != 0 ] || break
    [ $i -lt 240 ] || fail "$name: held still, it does not come to rest"
    sleep "$(awk -v s="$speed" 'BEGIN {print 0.008 / s}')"
  done
  ask speed 1; "$desk" run grim -t ppm "$out/$name-rest.ppm"; _clock "$name"
  kin "d 1" "s 60" "u 1" "s 60" "b 272 0" "u 125"; wait_ carried return-tile || fail "Escape did not send it back"; sleep 0.4; rest
}
