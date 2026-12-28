#!/usr/bin/env bash
# Keeps the island (~/.config/quickshell/island) running: the bar, launcher,
# notifications, wallpaper, OSD and clipboard.
#
# If the island ends it is started again, with a longer pause after each quick
# end, so a broken edit cannot keep the CPU busy. If it keeps ending right after
# the start, a plain bar (quickshell/fallback) says so and names the log. That
# is ~/.local/state/island.log, or in $XDG_RUNTIME_DIR/island if the disk is full.
#
# watari starts this beside xmonad, and xmonad starts it again when it starts and
# when the screens change. A second copy sees the first one and exits.

run="$XDG_RUNTIME_DIR/island"
props="$XDG_RUNTIME_DIR/xmonad"
log="${XDG_STATE_HOME:-$HOME/.local/state}/island.log"
mkdir -p "$run" "$props" "${log%/*}"

# Another copy is running, and the island follows the screens by itself.
exec 9>"$run/lock"
flock -n 9 || exit 0
echo $$ >"$run/keeper"

# FileView needs existing paths. Create the first theme without replacing
# a choice made by watari. The empty focus file means the built-in settings.
state="${log%/*}/xw"
mkdir -p "$state"
: >>"$state/focus"
: >>"$props/_CARRY"
[[ -e $state/theme ]] || (set -C; echo dark >"$state/theme")

# An island left over from a killed copy of this. Its number may belong to another program by now.
old=$(cat "$run/pid" 2>/dev/null)
[[ $old ]] && grep -qE '^[.]?(qs|quickshell)' "/proc/$old/comm" 2>/dev/null && kill "$old" 2>/dev/null

fallback="${XDG_CONFIG_HOME:-$HOME/.config}/quickshell/fallback/shell.qml"
plain=
stop() { kill "$shell" "$plain" "$healthy" 2>/dev/null; rm -f "$run/keeper" "$run/pid" "$run/retry"; exit; }
trap stop TERM INT HUP

# Whether the desktop itself has ended. Without it the island could only crash.
gone() { command -v wlr-randr >/dev/null && ! wlr-randr >/dev/null 2>&1; }

# The plain bar, once: it stays until the island has kept running for a while.
plainly() {
	[[ -n $plain ]] && kill -0 "$plain" 2>/dev/null && return
	[[ -e $fallback ]] || return
	qs -p "$fallback" --no-color >"$run/fallback.log" 2>&1 9>&- &
	plain=$!
}
# Seconds since the machine started. Bash's own SECONDS follows the wall clock, and if that is
# set back by hours after the start, a short pause takes hours.
now() { read -r now _ </proc/uptime; now=${now%.*}; }

# A pause that "Try again" on the plain bar cuts short.
pause() {
	local until
	now; until=$((now + $1))
	rm -f "$run/retry"
	while now; ((now < until)); do [[ -s $run/retry ]] && break; sleep 0.2; done
	rm -f "$run/retry"
}

# Lists your own widgets and panels for Own.qml, one folder name on each line. Done before
# every start, so that a new one only needs a restart of the island.
own="${XDG_CONFIG_HOME:-$HOME/.config}/island/own"
owned() {
	local all=() one
	for one in "$own"/stream.json "$own"/*/; do
		# A name with a line break in it would be two names.
		[[ -e $one && $one != *$'\n'* ]] && one=${one%/} && all+=("${one##*/}")
	done
	printf -v ISLAND_OWN '%s\n' "${all[@]}"
	export ISLAND_OWN
}

# After an update xmonad rebuilds itself before it starts, for half a minute or more. Until it runs, the
# compositor closes every surface that wants a place on the screen, and the island would stay unseen.
# watari starts both, so xmonad has the same parent: "xmonad" while it builds, "xmonad-…" once it runs.
still=0 looks=0
while beside=$(pgrep -P "$PPID" -x xmonad) && ((still < 15)); do
	# With a child process it is building. After three seconds with neither, stop waiting. Usually xmonad
	# runs at once, so the first looks are quick: every moment here delays the island.
	if pgrep -P "${beside%%$'\n'*}" >/dev/null; then still=0; else ((++still)); fi
	if ((++looks < 8)); then still=0; sleep 0.02; else sleep 0.2; fi
done

# Quickshell takes its memory through jemalloc, which gives freed memory back only while the same threads take
# some again. An island at rest takes none, and what it had let go when memory was short stayed with it, some
# 100 MB. With this a thread of jemalloc's own gives it back after three seconds (also in watari/src/parts.rs).
# Programs opened from the island do not get it (Desk.qml, start).
gives=background_thread:true,dirty_decay_ms:3000,muzzy_decay_ms:0

quick=0 healthy=
while :; do
	now; started=$now
	# Keep the last run's log beside this one, so a crash loop still shows why
	# it began.
	[[ -s $log ]] && mv -f "$log" "$log.1"
	# On a full disk the log goes into memory instead.
	to=$log; (: >"$log") 2>/dev/null || { to="$run/island.log"; : >"$to"; }
	# Appended to: watari makes a log shorter that has grown too long (parts.rs).
	owned
	MALLOC_CONF=$gives qs -c island --no-color >>"$to" 2>&1 9>&- &
	shell=$!
	echo "$shell" >"$run/pid"
	# Up for 10 seconds: the island is back, and the plain bar goes.
	if [[ -n $plain ]]; then (sleep 10; kill "$plain" 2>/dev/null) 9>&- & healthy=$!; fi
	wait "$shell"
	kill "$healthy" 2>/dev/null; healthy=
	gone && stop
	now
	if ((now - started < 10)); then ((quick < 5)) && ((++quick)); else quick=0; fi
	# After three quick ends in a row the plain bar appears.
	((quick >= ${FALLBACK_AFTER:-3})) && plainly
	# 0, 1, 2, 4, 8, 16 seconds.
	((quick > 0)) && pause "$((1 << (quick - 1)))"
done
