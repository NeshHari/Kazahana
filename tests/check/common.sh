# The shared start of every check that runs on the desktop:
#
#   here=$(cd "$(dirname "$0")" && pwd); . "$here/common.sh"
#   begin 1600x1000                 a desktop, stopped again when the check ends; DESK_… as in tests/check/desk
#   ask open weather; shown weather asks the island, and waits until the widget is in the middle
#   key -k Down; says "s['at']==1"  presses a key, then waits until this Python holds; s is Widget.says
#   ok "Down chooses the next"      or: fail "why", which takes a picture and ends the check
#   theme light; shot full          a picture of it, $out/full-light.png
#   clean                           no error in the island's log
#
# $out is the check's own folder for pictures and logs, $dir the desktop's.
set -eu
# Without this, set -e would end the check without saying which step failed.
trap 'echo "FAILED at line $LINENO of ${0##*/}: $BASH_COMMAND"' ERR
desk=$here/desk dir=${DESK_DIR:-/tmp/xmonad-wayland-desk} repo=$(cd "$here/../.." && pwd)
out=${CHECK_OUT:-$(mktemp -d)}/$(basename "$0")
PATH="$here/.tools/bin:$PATH"
. "$here/alive.sh"
themed=dark middle=

# What Watari wrote into the island for an earlier check (watari/src/compiled.rs): in a copy it leads back here.
find "$repo/quickshell" -name qmldir -exec grep -q "^prefer /" {} \; -delete

begin() {
  rm -rf "$out"; mkdir -p "$out"
  trap '"$desk" stop' EXIT
  "$desk" start "${1:-1600x1000}" >"$out/desk.log" 2>&1 || { tail -20 "$out/desk.log"; exit 1; }
}
ok() { echo "ok: $1"; }
fail() { echo "FAILED: $*"; "$desk" shot "$out/failed.png" || true; cp "$dir/island.log" "$out/" || true; exit 1; }
ask() { timeout 10 "$desk" run qs ipc -c island call island "$@"; }
key() { "$desk" key "$@"; }
# Repeats a command until it succeeds, for up to three seconds.
wait_() { for _ in $(seq 60); do "$@" && return; sleep 0.05; done; return 1; }
# Waits until nothing moves and the last frame has reached the compositor. On a slow machine that frame comes
# later, and a screenshot taken before it would still show the previous step.
rest() {
  local said= n
  for _ in $(seq 200); do
    said=$(_pace settle) || said=
    if [ "$said" = asked ]; then
      for n in $(seq 100); do
        said=$(_pace settled) || said=
        case $said in yes) return 0 ;; moving) break ;; esac
        [ "$n" -lt 100 ] || fail "nothing moves, but the last frame does not arrive"
        sleep 0.05
      done
    fi
    sleep 0.05
  done
  [ "$said" = moving ] || fail "the island does not say whether it is at rest (pace, ISLAND_PACE): $said"
  fail "it does not come to rest: $(ask movers)"
}
_pace() { timeout 10 "$desk" run qs ipc -c island call pace "$@" 2>/dev/null; }
# After the start the island creates all its widgets in advance, one by one. It is not at rest
# until the last one is there and its pictures have loaded.
_quiet() { local still=0; for _ in $(seq 300); do if [ "$(ask moving)" = 0 ]; then still=$((still + 1)); else still=0; fi; [ $still -lt 20 ] || return 0; sleep 0.1; done; fail "it does not come to rest after the start: $(ask movers)"; }
made() {
  local n; n=$("$here/contracts" --names widgets | wc -w)
  for _ in $(seq 300); do ask stream | python3 -c 'import json,sys; s=json.load(sys.stdin); sys.exit(0 if s["ready"] and s["times"] >= int(sys.argv[1]) else 1)' "$n" && { _quiet; return; }; sleep 0.1; done
  fail "the widgets were not all created in advance: $(ask stream)"
}
# Shabon.qml also draws the textures of the wallpaper bubbles in advance, some seconds after that.
ahead() {
  local r=; for _ in $(seq 300); do r=$(timeout 10 "$desk" run qs ipc -c island call shabon ready 2>/dev/null) || r=; [ "$r" = "0 of 0" ] || [ "${r% of *}" != "${r#* of }" ] || return 0; sleep 0.2; done
  fail "the bubbles were not all drawn in advance: $r"
}
is_open() { answers "$1" panel; }
# Waits until this panel or widget is open; "" means none. A crashed island does not count as none.
opened() { wait_ is_open "$1" || { survived || fail "the island crashed; '$1' should be open"; fail "'$1' is not open, but '$(ask panel)'"; }; }
_says() { ask stream | python3 -c 'import json,sys; d=json.load(sys.stdin); s=d.get("says"); sys.exit(0 if d.get("name")==sys.argv[1] and not d.get("flowing") and eval(sys.argv[2]) else 1)' "$middle" "$1" 2>/dev/null; }
# Waits until this widget is in the middle and at rest.
shown() { middle=$1; wait_ _says True || fail "$1 is not in the middle: $(ask stream)"; }
says() { wait_ _says "$1" || fail "this does not hold: $1. The widget says $(ask stream)"; }
# light 10 "what" 'ask open windows' 'ask close': no picture after the first command may take more processor time of the
# island's main thread than so many ms. Other load only adds to that, so the least of five counts.
light() {
  local least=999 now
  for _ in 1 2 3 4 5; do
    rest; _pace begin; eval "$3"; sleep 0.7
    now=$(_pace end | python3 -c 'import json,sys; w=json.load(sys.stdin)["worked"][1:]; print(round(max((b[1]-a[1] for a,b in zip(w,w[1:])), default=999)))')
    [ "$now" -ge "$least" ] || least=$now
    eval "${4:-:}"; sleep 0.5
  done
  [ "$least" -le "$1" ] || fail "$2: one picture takes $least ms of the island's main thread, and may take $1"
  ok "$2: $least ms at most for a picture"
}
theme() { themed=$1; mkdir -p "$dir/home/.local/state/xw"; echo "$1" >"$dir/home/.local/state/xw/theme"; "$desk" say theme "$1"; sleep 0.6; }
shot() { rest; "$desk" shot "$out/$1-$themed.png"; }
clean() { if grep -Ei 'binding loop|TypeError|ReferenceError|failed to load|is not a type|Cannot assign|was dropped' "$dir/island.log"; then fail "errors in the island's log"; fi; }
