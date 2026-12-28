# Runs parts of a check side by side, each on a desktop of its own:
#
#   . "$here/lanes.sh"
#   lanes "walk try" "hand lists"      this same check once for each argument, with those words; it ends here if one fails
#
# A lane's desktop is DESK_DIR-1, -2 …, and its pictures are in CHECK_OUT/NAME/1, 2 …. What a lane says is shown when
# all before it are done. At most one lane for every four processors runs at a time; LANES=1 runs one after the other.
# In a lane IN_LANE is set, so that it does the parts itself.
lanes() {
  local at out dir me most n=0 bad= words pids=()
  at=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd) me=$(basename "$0")
  out=${CHECK_OUT:-$(mktemp -d)}/$me dir=${DESK_DIR:-/tmp/xmonad-wayland-desk}
  most=${LANES:-$(($(nproc) / 4))}; [ "$most" -ge 1 ] || most=1
  rm -rf "$out"; mkdir -p "$out" "$dir-built"
  # xmonad is compiled once, and each lane gets a copy: two compilers in one folder would spoil each other's files.
  PATH="$at/.tools/bin:$PATH" "$at/build-xmonad" "$dir-built" || exit 1
  # Each lane stops its own desktop when it is ended.
  trap 'kill "${pids[@]}" 2>/dev/null || true; wait' EXIT
  for words; do
    while [ "$(jobs -rp | wc -l)" -ge "$most" ]; do sleep 0.2; done
    n=$((n + 1)); rm -rf "$dir-$n-built"; cp -a --reflink=auto "$dir-built" "$dir-$n-built"
    # shellcheck disable=SC2086
    IN_LANE=$n DESK_DIR=$dir-$n CHECK_OUT=$out/$n "$0" $words >"$out/$n.log" 2>&1 & pids+=($!)
  done
  for n in $(seq $#); do
    wait "${pids[n - 1]}" || { bad=1; echo "FAILED: $me ${!n}, in $out/$n" >>"$out/$n.log"; }
    cat "$out/$n.log"; rm -rf "$dir-$n-built"
  done
  trap - EXIT; [ -z "$bad" ] || exit 1
}
