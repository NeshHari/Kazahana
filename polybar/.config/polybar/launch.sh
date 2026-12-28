#!/usr/bin/env bash
export DEFAULT_NETWORK_INTERFACE=$(ip route | grep '^default' | awk '{print $5}')
notify-send -u low " Rescreening in progress "
killall -q polybar
while pgrep -x polybar >/dev/null; do sleep 1; done

THEDARKARTS="$HOME/.config/polybar/TheDarkArts/config.ini"
THESTAINSOFPURPLE="$HOME/.config/polybar/TheStainsOfPurple/config.ini"
EWWIFICATION="$HOME/.config/polybar/Ewwification/config.ini"

PATH_TO_CONFIG=$EWWIFICATION

# The primary screen gets the main bars, and the first other one gets the bar "left".
screens=$(xrandr --query | awk '$2 == "connected"')
export MONITOR_MAIN=$(awk '$3 == "primary" { print $1; exit }' <<<"$screens")
[ -n "$MONITOR_MAIN" ] || MONITOR_MAIN=$(awk 'NR == 1 { print $1 }' <<<"$screens")
export MONITOR_LEFT=$(awk -v main="$MONITOR_MAIN" '$1 != main { print $1; exit }' <<<"$screens")

if [ "$PATH_TO_CONFIG" = "$THESTAINSOFPURPLE" ]; then
	if [ -z "$MONITOR_LEFT" ]; then
		polybar -c $PATH_TO_CONFIG -r main &
	else
		polybar -c $PATH_TO_CONFIG -r main &
		polybar -c $PATH_TO_CONFIG -r left &
	fi
elif [ "$PATH_TO_CONFIG" = "$THEDARKARTS" ]; then
	if [ -z "$MONITOR_LEFT" ]; then
		polybar -c $PATH_TO_CONFIG -r main-left &
		polybar -c $PATH_TO_CONFIG -r main-left-extended &
		polybar -c $PATH_TO_CONFIG -r main-left-links &
		# polybar -c $PATH_TO_CONFIG main-middle &
		polybar -c $PATH_TO_CONFIG -r main-right &
		polybar -c $PATH_TO_CONFIG -r main-right-extended &
		polybar -c $PATH_TO_CONFIG -r main-tray &
		polybar -c $PATH_TO_CONFIG -r main-profile &
	else
		polybar -c $PATH_TO_CONFIG -r main-left &
		polybar -c $PATH_TO_CONFIG -r main-left-extended &
		polybar -c $PATH_TO_CONFIG -r main-left-links &
		# polybar -c $PATH_TO_CONFIG main-middle &
		polybar -c $PATH_TO_CONFIG -r main-right &
		polybar -c $PATH_TO_CONFIG -r main-right-extended &
		polybar -c $PATH_TO_CONFIG -r main-tray &
		polybar -c $PATH_TO_CONFIG -r left &
		polybar -c $PATH_TO_CONFIG -r main-profile &
	fi
elif [ "$PATH_TO_CONFIG" = "$EWWIFICATION" ]; then
	if [ -z "$MONITOR_LEFT" ]; then
		polybar -c $PATH_TO_CONFIG -r workspaces &
		polybar -c $PATH_TO_CONFIG -r tray &
	else
		polybar -c $PATH_TO_CONFIG -r workspaces &
		polybar -c $PATH_TO_CONFIG -r tray &
		polybar -c $PATH_TO_CONFIG -r left &
	fi
else
	notify-send -u low "Failed to launch polybar."
fi

# adjust sleep duration as required to ensure polybar is hidden (i.e., lowered) after restart in monocle layout
sleep 3
xdo lower -N "Polybar"
