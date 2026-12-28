# The pointer, for checks on the desktop. After common.sh:
#   go 700 400            moves there, in screen coordinates
#   go $(spot hour)       … or to a place the widget reports: says({ at: { hour: [x, y] } })
#   click [X Y] [right]   one click; twice X Y: a double click; drag X Y X2 Y2 (slowly, released at the end)
#   wheel 3               three steps down, -3 up
#   with ctrl COMMAND…    while the key is held
vin() { printf "$1\n" >"$dir/kin"; }
# Waits for the first answer: there is none while things move, and a click without a place would land wherever the pointer is.
place() { local p i; for i in $(seq 60); do p=$("$@") && [ -n "$p" ] && { echo "$p"; return; }; sleep 0.1; done; fail "no place: $*" >&2; }
spot() { place _spot "$1"; }
_spot() { ask stream | python3 -c 'import json,sys; p=json.load(sys.stdin)["says"]["at"][sys.argv[1]]; print(*p)' "$1" 2>/dev/null; }
go() { vin "m $(($1 - 3)) $2 ${screen:-1600 1000}\ns 30\nm $1 $2 ${screen:-1600 1000}"; sleep 0.12; }
click() { [ $# -lt 2 ] || go "$1" "$2"; local b=272; [ "${3:-}" != right ] || b=273; vin "b $b 1\ns 50\nb $b 0"; sleep 0.15; }
twice() { go "$1" "$2"; vin "b 272 1\ns 40\nb 272 0\ns 90\nb 272 1\ns 40\nb 272 0"; sleep 0.25; }
drag() {
  local i s="m $1 $2 ${screen:-1600 1000}\ns 60\nb 272 1\ns 80\n"
  for i in $(seq 12); do s+="m $(($1 + ($3 - $1) * i / 12)) $(($2 + ($4 - $2) * i / 12)) ${screen:-1600 1000}\ns 25\n"; done
  vin "${s}s ${hold:-60}\nb 272 0"; sleep "${took:-0.7}"
}
wheel() { "$desk" run python3 "$here/wheel.py" "$@"; }
with() { local k; case $1 in ctrl) k=29 ;; shift) k=42 ;; esac; shift; vin "d $k"; sleep 0.05; "$@"; vin "u $k"; sleep 0.05; }
clip() { timeout 3 "$desk" run wl-paste -n 2>/dev/null; }
copied() { [ "$(clip)" = "$1" ]; }
