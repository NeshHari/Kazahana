#!/usr/bin/env bash
# Like dmenu: takes the choices as lines on stdin and prints the chosen one.
#   printf '%s\n' one two three | menu.sh "Pick a number"
# The island shows the menu. If it is just restarting, this waits for it. Exits
# with 1 if nothing was chosen, and with 2 if the island is not there or ends.

prompt="${1:-Choose one}"
# qs would take a prompt that begins with a dash for an option.
[[ $prompt == -* ]] && prompt=" $prompt"
run="$XDG_RUNTIME_DIR/island"
mkdir -p "$run"
dir="$(mktemp -d "$run/menu.XXXXXX")" || exit 2
trap 'rm -rf "$dir"' EXIT
cat >"$dir/lines"
mkfifo "$dir/reply"

asked=
for _ in {1..40}; do
	island=$(cat "$run/pid" 2>/dev/null)
	qs ipc -c island call island dmenu "$dir/lines" "$prompt" "$dir/reply" >/dev/null 2>&1 && { asked=1; break; }
	sleep 0.25
done
[ -n "$asked" ] || { echo "The island is not running: see ~/.local/state/island.log" >&2; exit 2; }
# The island writes one line, an empty one if nothing was chosen. If it ends before that,
# nobody will answer: the next island knows nothing of this menu.
exec 3<>"$dir/reply"
until IFS= read -r -t 1 chosen <&3; do
	[[ $(cat "$run/pid" 2>/dev/null) == "$island" ]] || { echo "The island ended before anything was chosen" >&2; exit 2; }
done
[ -n "$chosen" ] || exit 1
printf '%s\n' "$chosen"
