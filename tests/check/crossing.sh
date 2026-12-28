# The shared start of the checks that switch desktops: a whole Watari session, with xmonad and niri in a window
# of a bare Minato. With CROSSING=guest it runs in a virtual machine (tests/guest) instead, about twenty times
# slower, but with a graphics card that Hyprland accepts. The functions are the same for both:
#
#   here=$(cd "$(dirname "$0")" && pwd); . "$here/crossing.sh"
#   crossing_ready                    makes a home, $h, and a runtime folder, $rt; the check can still change them
#   crossing_begin [xmonad]           starts the session with that desktop; it is stopped when the check ends
#   inside COMMAND...                 runs a command on the current desktop
#   terminal one 'cd /usr; sleep 600' opens Ghostty with that title and command, and waits for its window
#   pane one 3a5a8a [moves]           the same with a small window of one colour (watari/examples/pane.rs)
#   windows                           the desktop's windows, one a line: workspace, program, title
#   desk_says "w['app'] for w in wins"  evaluates this Python; desk is the desktop's state, wins its windows, each with "ws"
#   go niri [now]                     switches, and waits for every window and for the picture to lift; $took in ms
#   go_only niri [now]                switches, and waits only until the desktop is ready
#   lifted                            waits until the picture of the last desktop is gone and the new one shows
#   shot FILE                         a picture of the screen
#   said "is ready, "                 how many lines of Watari's log have this; timeline: the last line of its timeline
#   ok "it works"                     or: fail "why", which also prints the end of Watari's log
#
# $out is the check's own folder. Set before crossing_begin: SIZE=1280x800, SCALE=1.5, LAYOUT=us for the guest, which is French, and anything Watari
# itself reads, such as WATARI_SLOW or WATARI_HYPRLAND.
# -E: the trap also works inside functions, or a step that fails there would end the check without a message.
set -Eeu
trap 'echo "FAILED at line $LINENO of ${0##*/}: $BASH_COMMAND"' ERR
repo=$(cd "$here/../.." && pwd) crossing=${CROSSING:-desk}
out=${CHECK_OUT:-$(mktemp -d)}/$(basename "$0") session= around= took=0
_tools=$here/.tools _dir=${DESK_DIR:-/tmp/xmonad-wayland-desk} _built=${DESK_BUILT:-${DESK_DIR:-/tmp/xmonad-wayland-desk}-built}

ok() { echo "ok: $1"; }
_last() { if [ "$crossing" = guest ]; then in_guest "grep -a ^watari /tmp/watari.log | tail -n 6"; else grep -a '^watari' "$log" | tail -6; fi; }
fail() {
  trap - ERR
  echo "FAILED: $*"; _last | sed 's/^/   /' || true
  shot "$out/failed.png" 2>/dev/null || true; exit 1
}
# Repeats a command until it succeeds, for this many seconds; in the guest forty times as many.
until_() {
  local s=$1 end; shift; [ "$crossing" != guest ] || s=$((s * 40))
  end=$((SECONDS + s)); while [ $SECONDS -le $end ]; do "$@" && return; sleep 0.05; done; return 1
}

crossing_ready() {
  if [ "$crossing" = guest ]; then
    . "$repo/tests/guest/start.sh"; ready_guest; rt=/run/user/501; return
  fi
  rm -rf "$out" "$_dir"; mkdir -p "$out" "$_dir/run" "$_built"; chmod 700 "$_dir/run"
  PATH=$_tools/bin:$PATH; _release=${CARGO_TARGET_DIR:-$repo/watari/target}/release
  (cd "$repo/watari" && cargo build -q --release --bins --example pane --example film --example point)
  "$here/build-xmonad" "$_built"; _minato=$("$here/build-minato")
  h=$out/home rt=$out/run log=$out/watari.log; : >"$log"
  mkdir -p "$h/.config/watari" "$h/.local/bin" "$h/.local/state/xw" "$h/.local/share" "$rt"; chmod 700 "$rt"
  local p; for p in river niri quickshell fontconfig xmonad ghostty; do ln -s "$repo/$p/.config/$p" "$h/.config/$p"; done
  ln -s "$repo/wallpapers/wallpapers" "$h/wallpapers"; ln -s "$repo/scripts/scripts" "$h/scripts"; ln -s "$_tools/share/fonts" "$h/.local/share/fonts"
  # xmonad replaces itself with the build in its cache, and the island only starts after that.
  cp "$_built/xmonad" "$h/.local/bin/xmonad"; mkdir -p "$h/.cache/xmonad"; cp "$_built/xmonad" "$h/.cache/xmonad/xmonad-$(uname -m)-linux"
  echo "${THEME:-ukiyo}" >"$h/.local/state/xw/theme"
  # Not the first login: that begins with a card (Welcome.qml).
  echo '{}' >"$h/.local/state/island.json"
  printf 'WL-1 = %s\nwinit = %s\n' "${SCALE:-1}" "${SCALE:-1}" >"$h/.config/watari/screens"
}

crossing_begin() {
  trap crossing_end EXIT
  now=${1:-xmonad}
  if [ "$crossing" = guest ]; then
    start_guest; in_guest "${LAYOUT:+LAYOUT=$LAYOUT; }. /work/session $now" >/dev/null
  else
    # The outer desktop shows nothing but the window of the desktop under test, over the whole screen.
    printf 'import XMonad\nmain = xmonad def {borderWidth = 0, layoutHook = Full}\n' >"$_dir/around.hs"
    cmp -s "$_dir/around.hs" "$_built/around.hs" || cp "$_dir/around.hs" "$_built/"
    ghc --make "$_built/around.hs" -outputdir "$_built/around.o" -o "$_built/around" -O0 >"$out/around-ghc.log" 2>&1 || { tail -20 "$out/around-ghc.log"; exit 1; }
    printf '#!/bin/sh\necho "$WAYLAND_DISPLAY" >"%s"\nHOME=%s exec "%s"\n' "$_dir/display" "$_dir" "$_built/around" >"$_dir/init"; chmod +x "$_dir/init"
    _gl=(__EGL_VENDOR_LIBRARY_DIRS="$_tools/share/glvnd/egl_vendor.d" LD_LIBRARY_PATH="$_tools/lib" LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe)
    env "${_gl[@]}" XDG_RUNTIME_DIR="$_dir/run" MINATO_SIZE="${SIZE:-1280x800}" setsid "$_minato" --headless -c "exec '$_dir/init'" >"$out/around.log" 2>&1 & around=$!
    until_ 10 test -s "$_dir/display" || { tail -5 "$out/around.log"; echo "FAILED: the outer desktop did not start"; exit 1; }
    sleep 0.3; local host; host=$(cat "$_dir/display")
    # Under another name than the outer display's, or the inner compositor could take that name and remove it.
    ln -s "$_dir/run/$host" "$rt/host"
    export HOME=$h XDG_CONFIG_HOME=$h/.config XDG_STATE_HOME=$h/.local/state XDG_DATA_HOME=$h/.local/share XDG_RUNTIME_DIR=$rt WAYLAND_DISPLAY=host
    export PATH=$h/.local/bin:$_tools/bin:$_release:$_release/examples:$PATH WATARI_XMONAD=${WATARI_XMONAD:-$_minato --window} "${_gl[@]}"
    # Always a separate session bus: Ghostty hands its windows to the Ghostty already on the bus, and on the
    # machine's own bus that could belong to another check. It outlives each desktop, as the real one does.
    export DBUS_SESSION_BUS_ADDRESS=unix:path=$rt/bus
    [ -S "$rt/bus" ] || dbus-daemon --session --nofork --address="$DBUS_SESSION_BUS_ADDRESS" >"$out/bus.log" 2>&1 &
    until_ 5 test -S "$rt/bus" || { cat "$out/bus.log"; echo "FAILED: no session bus"; exit 1; }
    watari run "$now" >"$log" 2>&1 & session=$!
  fi
  until_ 20 _said_more "^watari: $now is ready, " 0 || fail "$now was not ready in time"
  lifted
}
crossing_end() {
  if [ "$crossing" = guest ]; then stop_guest; return; fi
  [ -z "$session" ] || kill "$session" 2>/dev/null || true
  local i left; for i in $(seq 40); do kill -0 "$session" 2>/dev/null || break; sleep 0.05; done
  [ -z "$around" ] || kill -- "-$around" 2>/dev/null || true
  # Whatever still runs in either folder is ended too.
  for i in $(seq 40); do
    left=$(grep -lzsxF -e "XDG_RUNTIME_DIR=$rt" -e "XDG_RUNTIME_DIR=$_dir/run" /proc/[0-9]*/environ | cut -d/ -f3 | grep -vx -e $$ -e $BASHPID) || true
    [ -n "$left" ] || break
    if [ "$i" -lt 20 ]; then kill $left 2>/dev/null || true; else kill -9 $left 2>/dev/null || true; fi
    sleep 0.05
  done
  rm -rf "$rt" "$_dir"
}

# The newest Wayland socket is the current desktop's.
_door() { ls -t "$rt" | grep -E '^wayland-[0-9]+$' | head -1; }
inside() {
  if [ "$crossing" = guest ]; then in_guest "me $(printf '%q' "$(printf '%q ' "$@")")"; else WAYLAND_DISPLAY=$(_door) "$@"; fi
}
_desk() {
  if [ "$crossing" = guest ]; then in_guest "if [ $now = xmonad ]; then cat $rt/xmonad/_DESK; else cat \$(ls -t $rt/watari/desk-* | head -1); fi"
  elif [ "$now" = xmonad ]; then cat "$rt/xmonad/_DESK"; else cat "$rt/watari/desk-$(_door)"; fi
}
desk_says() { _desk | python3 -c 'import json, sys
desk = json.load(sys.stdin); wins = [dict(w, ws=i) for i, s in enumerate(desk["ws"]) for w in s["wins"]]
try: said = eval(sys.argv[1])
except SyntaxError: said = eval("[" + sys.argv[1] + "]")
print(*said, sep="\n") if isinstance(said, list) else print(said)' "$1"; }
windows() { desk_says '"{} {} {}".format(w["ws"], w["app"], w["title"]) for w in wins' | sed '/^$/d'; }
_titled() { [ "$(desk_says "sum(w['title'] == '$1' for w in wins)" 2>/dev/null)" -ge 1 ] 2>/dev/null; }
_more() { [ "$(desk_says 'len(wins)' 2>/dev/null || echo 0)" -gt "$1" ]; }
# In its own session, so that the program keeps running when this shell ends.
_open() {
  local n; n=$(desk_says 'len(wins)' 2>/dev/null || echo 0)
  if [ "$crossing" = guest ]; then in_guest "me $(printf '%q' "setsid $(printf '%q ' "$@") >/dev/null 2>&1 &")"
  else WAYLAND_DISPLAY=$(_door) setsid "$@" >/dev/null 2>&1 & fi
  until_ 20 _more "$n" || fail "no window from: $*"
}
terminal() { _open ghostty --title="$1" -e sh -c "${2:-cd /usr; exec sleep 600}"; }
pane() { _open pane "$1" "${2:-89b4fa}" "${@:3}"; }

said() { if [ "$crossing" = guest ]; then in_guest "grep -ac -- '$1' /tmp/watari.log" | head -1; else grep -ac -- "$1" "$log" || true; fi; }
_said_more() { [ "$(said "$1")" -gt "$2" ]; }
timeline() { if [ "$crossing" = guest ]; then in_guest 'tail -1 /home/me/.local/state/watari/timeline'; else tail -1 "$h/.local/state/watari/timeline"; fi; }
go_only() {
  local n a; n=$(said "^watari: $1 is ready, "); a=$(date +%s%3N)
  if [ "$crossing" = guest ]; then in_guest "me watari to $* 2>&1"; else timeout 60 watari to "$@" || fail "\"watari to $*\" says no"; fi
  until_ "${GO_WAIT:-40}" _said_more "^watari: $1 is ready, " "$n" || fail "$1 was not ready in time"
  took=$(($(date +%s%3N) - a)) now=$1
}
go() {
  local want; want=$(desk_says 'len(wins)')
  go_only "$@"
  # Counted on the desktop itself, not taken from Watari's log.
  _count() { [ "$(desk_says 'len(wins)' 2>/dev/null)" = "$1" ]; }
  until_ 3 _count "$want" || fail "$want windows were open, and on $1 there are: $(windows | tr '\n' ',')"
  lifted
}
_covered() { local k; k=$(inside timeout "$([ "$crossing" = guest ] && echo 60 || echo 5)" qs ipc -c island call island covered 2>&1 | tail -1); [ "$k" = 0 ]; }
_colours() { shot "$out/on-$now.png" && colours=$(magick "$out/on-$now.png" -format %k info:) && [ "$colours" -gt 16 ]; }
# A screenshot cannot tell a stuck picture of the last desktop from the desktop itself, so the island is asked.
# After that the screen must not be one flat colour.
lifted() {
  until_ 15 _covered || fail "the picture still lies over $now"
  [ "$crossing" != guest ] || return 0
  # After a login the wallpaper comes a moment later than the island.
  until_ 15 _colours || fail "$now shows one flat colour (${colours:-no picture of it})"
}
shot() { if [ "$crossing" = guest ]; then in_guest "me grim /tmp/shot.png; cp /tmp/shot.png /work/"; cp "$w/shot.png" "$1"; else WAYLAND_DISPLAY=$(_door) "$_tools/bin/grim" "$1"; fi; }
