# Other test desktops may run on the same machine, so a process found by name may belong to one of them. Each desktop
# has its own XDG_RUNTIME_DIR, which all its processes inherit: that tells them apart.
#
#   . "$here/own-pids.sh"
#   own_pids "$dir/run" "watari pointer"     the process ids, one a line; the second argument is a pattern for "pgrep -f"
own_pids() { local p; for p in $(pgrep -f -- "$2"); do ! grep -qzxF "XDG_RUNTIME_DIR=$1" "/proc/$p/environ" 2>/dev/null || echo "$p"; done; }
