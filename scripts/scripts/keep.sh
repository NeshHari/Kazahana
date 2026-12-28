#!/bin/sh
# Runs a program in a new terminal under "watari keep", so that it goes on running when you move to
# another desktop. If watari is missing, too old or broken, or nothing can be written, the program
# runs without it: a terminal must always open, as you need one to fix that. So this first asks whether
# "watari keep" works.
#
#   keep.sh PROGRAM [WORDS...]
#
# watari has a copy of this built in, for "watari shell" (watari/src/wallpaper.rs).

# Ghostty puts its options for bash and nu before the program, as if this were the shell. The program
# is the last word: move it to the front.
case ${1-} in --*)
	for program; do :; done
	left=$#
	set -- "$program" "$@"
	for word; do
		shift
		# Leaves out the program itself, which is last.
		[ "$left" -le 0 ] || set -- "$@" "$word"
		left=$((left - 1))
	done ;;
esac
# No program: the login shell. A chosen shell that is not installed: sh.
if [ $# = 0 ]; then set -- "${SHELL:-/bin/sh}"; fi
case $1 in fish | nu | zsh | bash) command -v "$1" >/dev/null || { echo "$1 is not installed, so this is sh. \"watari shell NAME\" chooses one." >&2; set -- /bin/sh; } ;; esac

# This terminal is already kept.
[ -z "${WATARI_KEEP-}" ] || exec "$@"
if why=$(timeout --foreground -k 1 2 watari keep --able 2>&1 >/dev/null); then exec watari keep "$@"; fi
case $why in *'there is no "keep"'*) why="watari is older than these files" ;; esac
command -v watari >/dev/null || why="watari is not installed"
echo "What runs here ends when you move to another desktop: ${why:-watari does not start}. To fix that, run ./setup.sh watari in your Kazahana folder." >&2
exec "$@"
