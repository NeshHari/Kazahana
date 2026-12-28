#!/usr/bin/env bash
# Opens a terminal: a new window of the running Ghostty, or else the first one.
# Plain "ghostty" loses windows when several are opened in quick succession.
#
#   terminal.sh [options of ghostty +new-window]

if ! command -v ghostty >/dev/null; then
	command -v notify-send >/dev/null && notify-send -u critical -- "No terminal" \
		"Ghostty is not installed. On another console (Ctrl+Alt+F3), in your Kazahana folder: ./setup.sh packages"
	echo "Ghostty is not installed" >&2
	exit 127
fi

# Never /tmp, where another user could put something else under the lock's name.
run="${XDG_RUNTIME_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}}"
mkdir -p "$run"

# keep.sh keeps a program after -e running when you move to another desktop. For the shell
# Ghostty's config does that. It is beside this file, which may itself be a link.
keep=$(readlink -f "$0") keep=${keep%/*}/keep.sh
words=() kept= alone=
for option in "$@"; do
	words+=("$option")
	[[ -z $kept && $option == --gtk-single-instance=false ]] && alone=1
	[[ $option != -e || $kept ]] || { kept=1; [ ! -x "$keep" ] || words+=("$keep"); }
done
set -- "${words[@]}"
# A separate Ghostty needs no queue.
[ -z "$alone" ] || exec ghostty "$@"

name=com.mitchellh.ghostty
own=
for option in "$@"; do
	[[ $option == -e ]] && break # from here on they are the program's
	[[ $option == --class=* ]] && own=1 name="${option#--class=}"
done
# A desktop shown live inside another shares its session bus, and with the same name the window
# would open in whichever of the two had a Ghostty first. So the live one gets its own name.
if [ -n "${WATARI_LIVE:-}" ] && [ -z "$own" ]; then name+=".$WATARI_LIVE"; set -- "--class=$name" "$@"; fi

# One at a time, so that only one of them starts Ghostty.
exec 9>"$run/terminal-$name.lock"
flock -w 5 9

there() { busctl --user --quiet status "$name" >/dev/null 2>&1; }
if there; then
	ghostty +new-window "$@" 9>&- >/dev/null 2>&1 && exit
fi
ghostty "$@" 9>&- >/dev/null 2>&1 &
for _ in {1..150}; do
	there && break
	sleep 0.02
done
