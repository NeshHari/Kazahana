# A crashed island gives an empty answer, and so does the new one that replaces it: the same answer
# as "nothing is open". These helpers tell them apart. They need $desk and $dir:
#
#   . "$here/alive.sh"
#   closed                          nothing is open, and the island is still the one the desktop started with
#   answers "" notices              it gives exactly this answer, and is still the same island
#   survived || …                   the island is still the same process
#   risen                           the check itself restarted the island: from here on the current one counts
survived() { local first; first=$(cat "$dir/island-pid" 2>/dev/null) && [ -n "$first" ] && [ "$(cat "$dir/run/island/pid" 2>/dev/null)" = "$first" ] && kill -0 "$first" 2>/dev/null; }
risen() { cp "$dir/run/island/pid" "$dir/island-pid"; }
answers() { local said want=$1; shift; said=$(timeout 10 "$desk" run qs ipc -c island call island "$@" 2>/dev/null) && [ "$said" = "$want" ] && survived; }
closed() { answers "" panel; }
