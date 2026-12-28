#!/usr/bin/env bash
# Shows a wallpaper, and a darker copy of it while windows are open.
#
#   wallpaper.sh ~/wallpapers/dusk.png [percent]
#
# Leave out the percentage, or give 0, to keep the wallpaper as it is.

image=$1
dim=${2:-0}
pidfile="${XDG_RUNTIME_DIR:-/tmp}/wallpaper-$UID.pid"

# xmonad starts this again after every restart: let the last one go
if old=$(cat "$pidfile" 2>/dev/null) && grep -qs wallpaper.sh "/proc/$old/cmdline"; then
	pkill -P "$old"
	kill "$old"
fi

feh --bg-fill "$image"
[ "$dim" -gt 0 ] || exit 0

echo $$ >"$pidfile"
mkdir -p ~/.cache/wallpaper
dimmed=~/.cache/wallpaper/dimmed.png
gm convert "$image" -fill black -colorize "$dim%" "$dimmed"

shown=$image
while read -r _; do
	desktop=$(xprop -root -notype _NET_CURRENT_DESKTOP | awk '{ print $3 }')
	if wmctrl -l | awk '{ print $2 }' | grep -qx "$desktop"; then
		wanted=$dimmed
	else
		wanted=$image
	fi
	if [ "$wanted" != "$shown" ]; then
		feh --no-fehbg --bg-fill "$wanted"
		shown=$wanted
	fi
done < <(xprop -root -spy _NET_CLIENT_LIST _NET_CURRENT_DESKTOP)
