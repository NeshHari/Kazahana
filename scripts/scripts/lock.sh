#!/usr/bin/env bash
# Locks the screen, and returns once it really is locked, so that it is safe to
# suspend. ~/.config/quickshell/island/lock.qml is the lock.
#
# If the lock crashes, the desktop stays locked (that is how Wayland locks work)
# and this starts it again, so that you can still get in. The island darkens the
# screens a minute after locking.
#
# Minato only accepts a new lock that it started itself. So there Minato runs this
# again with MINATO_LOCKED=1, and refuses the lock that this script restarts.

run="$XDG_RUNTIME_DIR/island"
lock="$HOME/.config/quickshell/island/lock.qml"
mkdir -p "$run"

# The desktop it locks, by its socket. Once that is gone this stops, or it would
# lock whatever desktop comes next.
socket=${WAYLAND_DISPLAY:+$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY}
[[ $WAYLAND_DISPLAY == /* ]] && socket=$WAYLAND_DISPLAY
same() { [[ -z $socket ]] || [[ -S $socket && $(stat -c %i "$socket" 2>/dev/null) == "$desk" ]]; }
desk=${socket:+$(stat -c %i "$socket" 2>/dev/null)}

# Seconds since the machine started: bash's own SECONDS jumps when the clock is set.
now() { local s; read -r s _ </proc/uptime; echo "${s%.*}"; }

# Hyprland refuses a new lock after a crash unless it is told to take it, and then it would draw the
# windows until that lock has its picture. With no delay it stays dark. This is for after a crash only:
# at a first lock Hyprland would show its page about a crashed one for a moment.
hypr_takes() {
	timeout 2 hyprctl eval "hl.config({ misc = { allow_session_lock_restore = $1, lockdead_screen_delay = $2 } })" >/dev/null 2>&1
}

# Keeps the lock running. After an unlock $run/locked is empty and the lock exits
# with 0. In any other case it is started again, even if it never locked, because
# a suspend may already be on its way. After LOCK_TRIES starts in a row that never
# lock it gives up, writes $run/lock-failed and sends a notification.
# If the desktop ends while locked, $run/left-locked tells whatever starts the next one.
keep() {
	local quick=0 never=0 started left= crashed=
	echo "$BASHPID $desk" >"$run/lock.keeper"
	if [[ $ISLAND_NO_MARKER ]]; then
		: >"$run/lock-failed"
	else
		rm -f "$run/lock-failed"
	fi
	# No core dumps: they could write a typed password to the disk.
	ulimit -c 0
	while :; do
		started=$(now)
		if [[ $HYPRLAND_INSTANCE_SIGNATURE && $(timeout 2 hyprctl locked 2>/dev/null) == true ]]; then
			crashed=1
			hypr_takes true 0
		fi
		if exec 7>"$run/lock.log"; then :; else exec 7>/dev/null; fi
		qs -p "$lock" --no-color >&7 2>&1 9>&- && [[ $ISLAND_NO_MARKER || ! -s $run/locked ]] && break
		same || { left=1; break; }
		if [[ ! $ISLAND_NO_MARKER && -s $run/locked ]]; then never=0
		elif ((++never >= ${LOCK_TRIES:-8})); then
			cp -f "$run/lock.log" "$run/lock-failed" 2>/dev/null || : >"$run/lock-failed"
			command -v notify-send >/dev/null && notify-send -u critical -a lock -- \
				"The screen could not lock" "See $run/lock-failed"
			break
		fi
		if (($(now) - started < 5)); then ((quick < 4)) && ((++quick)); else quick=0; fi
		((quick > 1)) && sleep "$((quick - 1))"
		same || { left=1; break; }
	done
	[[ ! $crashed ]] || hypr_takes false 1000
	[[ ! $left || $ISLAND_NO_MARKER || ! -s $run/locked ]] || echo locked >"$run/left-locked"
	[[ $ISLAND_NO_MARKER ]] || : >"$run/locked"
}

# Two locks: 8 (lock.start) while starting, 9 (lock.lock) as long as the lock runs.
# 8 is held until the old "locked" is cleared, so that a second caller cannot see it.
export ISLAND_NO_MARKER=1
fresh() {
	# Only the holder of 9 clears $run/locked. secure() trusts it only once lock.lock says "armed".
	: >"$run/lock.lock" || return 1
	rm -f "$run/left-locked"
	[[ ! -L $run/locked && ( ! -e $run/locked || ( -f $run/locked && -w $run/locked ) ) ]] || return 1
	: >"$run/locked" && [[ ! -s $run/locked ]] && echo armed >&9 || return 1
	ISLAND_NO_MARKER=
}
secure() {
	local word of
	# The keeper of the last desktop may live on for a moment after it was killed, and "locked" is then about its screens.
	read -r _ of 2>/dev/null <"$run/lock.keeper"
	[[ $of == "$desk" ]] && same && [[ -s $run/lock.lock && -f $run/locked && ! -L $run/locked ]] &&
		IFS= read -r word <"$run/locked" && [[ $word == locked ]]
}
unconfirmed() {
	exec 8>&-
	if [[ ${MINATO_LOCKED:-} ]]; then
		keep
	else
		keep &
	fi
	exit 1
}
exec 8>>"$run/lock.start" || unconfirmed
exec 9>>"$run/lock.lock" || unconfirmed
flock -w 5 8 || unconfirmed

# Started by Minato: the old lock is dead or hangs. Its keeper is killed, and the lock with it.
# This one runs in the foreground until the screen is unlocked, so that Minato sees that
# somebody takes care of it.
if [[ ${MINATO_LOCKED:-} ]]; then
	read -r keeper of 2>/dev/null <"$run/lock.keeper"
	if ! flock -n 9 && [[ $keeper && $of == "$desk" ]]; then
		its=$(pgrep -P "$keeper")
		kill -KILL "$keeper" $its 2>/dev/null
	fi
	flock -w 5 9 || { echo "Another lock is being started" >&2; exit 1; }
	fresh || unconfirmed
	exec 8>&-
	keep
	exit
fi

# The lock of a desktop that has just ended may still have its keeper for a moment. What it
# writes about the screens is not true of these.
read -r keeper of 2>/dev/null <"$run/lock.keeper"
if [[ $keeper && $of && $desk && $of != "$desk" && $(tr '\0' ' ' 2>/dev/null <"/proc/$keeper/cmdline") == *lock.sh* ]]; then
	its=$(pgrep -P "$keeper")
	kill -KILL "$keeper" $its 2>/dev/null
fi

# Only one lock at a time. A second caller waits until the first one has locked,
# because it may want to suspend.
mine=
for _ in {1..100}; do
	if flock -n -E 75 9; then
		mine=1
		break
	else
		[[ $? == 75 ]] || unconfirmed
	fi
	secure && exit 0
	flock -u 8 || unconfirmed
	sleep 0.05
	flock -w 5 8 || unconfirmed
done
[[ $mine ]] || { echo "The screen is not locked: see $run/lock.log" >&2; exit 1; }
fresh || unconfirmed
exec 8>&-
# Tells the island to fade the desktop out while the lock starts. Nothing waits for it.
[[ -e $run/locking ]] && date +%s%3N >"$run/locking"

keep &
# Only the keeper holds 9 from here on. A Minato that begins locked refuses this lock and starts lock.sh itself,
# and that one replaces the keeper while this one still waits.
exec 9>&-

for _ in {1..100}; do
	secure && exit 0
	sleep 0.05
done
echo "The screen is not locked: see $run/lock.log" >&2
exit 1
