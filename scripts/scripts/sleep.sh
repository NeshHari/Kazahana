#!/usr/bin/env bash
# Suspends, but only once the screen is locked, so that the computer never wakes
# up unlocked. If lock.sh fails, the computer stays awake and says why.
#
# The island runs this for Sleep. A suspend by logind, from the lid or a timer,
# waits for the lock in idle.sh instead, and is refused while the lock is known
# to fail (Guard.qml).

if "$HOME/scripts/lock.sh"; then
	exec systemctl suspend
fi
command -v notify-send >/dev/null && notify-send -u critical -a lock -- \
	"Staying awake" "The screen could not lock, so the computer did not sleep. See $XDG_RUNTIME_DIR/island/lock.log"
echo "Not sleeping: the screen could not lock" >&2
exit 1
