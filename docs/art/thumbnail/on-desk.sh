#!/usr/bin/env bash
# The pictures as the wallpaper of the real desktop, as large as the film has it: its bar, and "Live demo", the film's own window
# (tests/dev/film/live/label.qml). That is the thumbnail, and the film's first picture.
#   on-desk.sh FOLDER NAME:THEME…    FOLDER/NAME.png, as make.sh made it, and FOLDER/label.qml (Kazahana:dark is the thumbnail); pictures come into $CHECK_OUT/on-desk
# POUR=1: the bubbles too; OPEN=1: the painted bubble as it becomes the real one, in single pictures; DOCK=1: the label on its way to the corner, and there.
here=$(cd "$(dirname "$(readlink -f "$0")")/../../../tests/check" && pwd); . "$here/common.sh"; . "$here/pointer.sh"; out=${out%.sh}
from=$1; shift
begin "${SIZE:-2560x1440@1.6667}"; made
own=$dir/home/Pictures/Wallpapers; mkdir -p "$own"; tools=$(readlink -f "$here/.tools")
label() {
  echo free >"$dir/run/film-label"
  "$desk" run env __EGL_VENDOR_LIBRARY_DIRS="$tools/share/glvnd/egl_vendor.d" LD_LIBRARY_PATH="$tools/lib" LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe setsid qs -p "$from/label.qml" --no-color >"$out/label.log" 2>&1 &
}
# The painted bubble becomes the real one: the first 0.6 s, fifty times slower, as many pictures as there is time for.
opening() {
  "$desk" run qs -p "$from/label.qml" kill >/dev/null 2>&1 || true
  "$desk" shot "$out/$n-open-00.png"
  "$desk" run qs ipc -c island call wallpaper slowly 0.02; local t0 i=0; key -M logo -M shift -k w -m shift -m logo; t0=${EPOCHREALTIME/[.,]/}
  while [ $((${EPOCHREALTIME/[.,]/} - t0)) -lt 31000000 ]; do i=$((i + 1)); echo "$i $(((${EPOCHREALTIME/[.,]/} - t0) / 50000))" >>"$out/$n-open.txt"; "$desk" shot "$out/$n-open-$(printf %02d $i).png"; done
  "$desk" run qs ipc -c island call wallpaper slowly 1; sleep 2.5; "$desk" shot "$out/$n-open-rest.png"; key -k Escape; opened ""; sleep 1; label; sleep 1.5
}
label; sleep 2
for p in "$@"; do
  n=${p%:*}; at=$own/$n.png
  # One of the desktop's own, for a look at how that opens: garyu.
  if [ -e "$from/$n.png" ]; then cp "$from/$n.png" "$at"; echo "0.5 0.74744 0.25321" >"$at.bubble"; else at=$dir/home/wallpapers/${p#*:}/$n.png; fi
  theme "${p#*:}"; "$desk" run watari wallpaper "$at" >/dev/null 2>&1
  up() { [ "$(ask wallpaper)" = "$at" ]; }; wait_ up || fail "$n is not on the wall, but $(ask wallpaper)"; sleep 2.5
  # It pulses: the brightest of fourteen is taken.
  best=0; for i in $(seq 14); do
    "$desk" shot "$out/one.png"; now=$(magick "$out/one.png" -crop 40x20+1420+1230 -format '%[fx:int(10000*mean.r)]' info:)
    [ "$now" -le "$best" ] || { best=$now; cp "$out/one.png" "$out/$n-desk.png"; }; sleep 0.09
  done; rm "$out/one.png"
  [ -z "${OPEN:-}" ] || opening
  [ -z "${POUR:-}" ] || { key -M logo -M shift -k w -m shift -m logo; sleep 2.5; "$desk" shot "$out/$n-pour-1.png"; key -k Right; sleep 1.2; key -k space; sleep 0.5; "$desk" shot "$out/$n-pour-2.png"; key -k Escape; sleep 1; key -k Escape; opened ""; sleep 2; }
done
# The label is carried to the corner, as in the film, and put down.
[ -z "${DOCK:-}" ] || { screen="1536 864"; hold=3000 took=2.2 drag 768 691 1444 825; "$desk" shot "$out/carried.png"; sleep 3; "$desk" shot "$out/put-down.png"; }
"$desk" run qs -p "$from/label.qml" kill >/dev/null 2>&1 || true
