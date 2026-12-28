#!/usr/bin/env bash
# Locks before the machine sleeps, and on "loginctl lock-session": both come
# from logind, which the island does not listen to. The island itself darkens
# the screens and locks when nobody is there (Idle.qml).
#
# -w makes the sleep wait for lock.sh, which returns once the screen really is
# locked (or after 5 s, logind's longest wait). While the lock is known to fail,
# the island holds a block on sleep, so logind refuses it (Guard.qml).
#
# swayidle runs these through a shell. The single quotes leave $HOME to that
# shell, so a space in the home folder's name does no harm.

exec swayidle -w \
	before-sleep '"$HOME/scripts/lock.sh"' \
	lock '"$HOME/scripts/lock.sh"'
