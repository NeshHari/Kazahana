#!/usr/bin/env bash
# Installs Kazahana on Arch Linux or Arch Linux ARM, from this folder.
#
#   ./setup.sh               everything. Asks first what you want, says what it
#                            will do, and then works alone. If it was interrupted
#                            or something failed, run it again: it goes on where
#                            it stopped
#   ./setup.sh kit           the XMonad Starter Kit: all of it, with xmonad as the
#                            only desktop. "with niri" adds another one later
#   ./setup.sh again         everything once more, with the answers you gave, and
#                            without a question
#   ./setup.sh choose        everything once more, and asks anew what you want
#   ./setup.sh STEP...       only these steps, without a question
#   ./setup.sh without NAME  takes a part off this machine, with its packages and
#                            files. Asks once
#   ./setup.sh with NAME     brings a part back. "./setup.sh without" lists the
#                            names, and parts.toml says what each is
#   ./setup.sh remove        uninstalls everything but the packages and this
#                            folder. Says first what it will do, and asks. Files
#                            that you changed stay
#
# The steps:
# packages    installs what the desktop needs with pacman, and updates the whole
#             system, as Arch does not support partial updates. Then does the step
#             "quickshell": if that fails but Arch's own Quickshell starts, the
#             setup goes on and says so at the end
# quickshell  rebuilds Quickshell, which draws the island, if it was built for
#             another Qt than the installed one. That can happen after an update
# minato      builds Minato, the compositor that xmonad runs on
# watari      builds Watari, which starts the desktops and moves between them
# utakata     builds Utakata, the scratchpad
# rokoku      builds Rokoku, the clock that shows how long something has run
# dotfiles    links the configs into your home with stow; never overwrites a file
# fonts       downloads the themes' fonts and all the sets of "watari fonts"
#             (about 40 MB) into ~/.local/share/fonts/ukiyo, and checks their
#             checksums
# xmonad      fetches, patches and builds xmonad, contrib and extras for Minato
# vmware      only in a VMware virtual machine: without it Hyprland and the login
#             screen stay black
# keys        sets up the two-in-one keys, through keyd. With them, Caps Lock is
#             not the Hyper key any more
# login       sets up the login screen, through greetd
#
# These run only when you name them:
# demo        the terminal programs seen in the pictures and films, with their
#             settings: Neovim, btop, yazi, lazygit and others
# rex         the server of the terminal workspace Rex, with its makers' own
#             installer. Rex has no window for Linux yet
#
# All but dotfiles, fonts and xmonad install into the system and need your
# password. sudo asks for it, once and before anything else happens. fonts needs
# it too where the login screen is set up, as that has its own copy of some.

# How this file works: each step has up to three phases, functions called before_STEP, build_STEP and after_STEP.
# "before" and "after" install, and run one at a time. "build" builds or downloads, needs no password, and runs beside
# the others as far as the memory allows. Each phase is a process of its own: what it prints is for you and shown at
# the end, what it writes to stderr is for the log. A step that asks something is a function step_STEP instead.
#
# "help" shows the text above up to its first empty line. What is said in sentences goes through "tell" (setup/tools.sh),
# which breaks it for the terminal. A phase prints each paragraph as one line, and a command to copy on a line of its
# own, after two spaces.

set -euo pipefail
# This script as it can be pasted into a shell, even from a folder with a space in its name.
me="$(printf %q "$0")"
# What "place", "turn_on" and "bring" record here is what "remove" undoes.
records=/usr/local/share/watari
# "watari update" names a folder here. Then the steps only build: what would go into the system or the home goes into
# that folder, no password is needed, and nothing that is installed changes. Only new fonts are added to the home.
into_folder=${KAZAHANA_INTO:-}
# Where "watari update" keeps whole versions. What it installs are links into "now", one of them.
versions=/usr/local/lib/kazahana
# Files in the system must be readable by everybody, even if your own umask is stricter.
umask 022
# Nothing here needs a git login, but servers ask for one when a repository is gone. So git never asks, and fails.
# It also gives up on a server that sends less than 1 KB/s for a minute.
export GIT_TERMINAL_PROMPT=0 GIT_ASKPASS=false GIT_HTTP_LOW_SPEED_LIMIT=1000 GIT_HTTP_LOW_SPEED_TIME=60
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# What the setup keeps for its next run: "answers", "left" (the steps still to do), "brought" (packages that were only
# for a build) and the logs. Not in your home, which "remove" has to leave as it was.
work="${here:?}/.setup"

# The patches in patches/ fit exactly these versions. They are in this file because "watari update" reads them here, in
# older versions of it too.
xmonad_source=https://github.com/xmonad/xmonad.git
xmonad_commit=4bf95005370805544d565a1b81b82a70cb0f2b3d
contrib_source=https://github.com/xmonad/xmonad-contrib.git
contrib_commit=56a97e0d98a27835dd635357573136dd7bdc3f71
extras_source=https://github.com/xmonad/xmonad-extras.git
extras_commit=680adc28133bc82196f7f17ac873f6b6b684d8ea
# Stack's own builds, for both kinds of processor: Arch's Stack 3.1.1 cannot build with the compiler of our stack.yaml, and
# Arch Linux ARM has none. The sums are those of the release's .sha256 files.
stack_version=3.11.1
stack_sum_x86_64=67c66e918801c41ae4d286b1c91f9124f691c1c7d56071b53889cf4a5c667550
stack_sum_aarch64=5d6b37c99505e3003fe5462a0578a8f8a7d7154e713aa885e0e155d5d2089f42
# For ARM, where Arch has no Ghostty and too old a Zig. The Ghostty commit is Arch's recipe for 1.4.0-2, which
# needs this Zig: change both together. Ghostty's build.zig.zon names the Zig it needs.
ghostty_commit=4a7b4536d40e3fefe9f1c7bfd77909156be48228
zig_version=0.17.1
zig_sum=a1546d5646eb184437918d6635ca6b762a0e889eac09cef720ee7a1ed3fe7795

# Everything else is in the folder setup, each file with one thing. All are read here, before anything happens, so a setup
# that runs keeps what it began with. Only the phases, as processes of their own, read them again. If this file was
# fetched alone they are not there, and it says so further down.
if [[ -e $here/setup/work.sh ]]; then
	. "$here/setup/tools.sh"
	. "$here/setup/parts.sh"
	. "$here/setup/packages.sh"
	. "$here/setup/programs.sh"
	. "$here/setup/login.sh"
	. "$here/setup/home.sh"
	. "$here/setup/fonts.sh"
	. "$here/setup/keys.sh"
	. "$here/setup/remove.sh"
	. "$here/setup/questions.sh"
	. "$here/setup/work.sh"
	trap unfinished EXIT
fi

if (($#)); then
	# A phase of a step, started by "begins".
	if [[ $1 == phase ]]; then
		trap - EXIT
		read_parts
		"${KAZAHANA_PHASE:?}"
		exit
	fi
	if [[ $1 == @(help|-h|--help) ]]; then sed -n '2,/^$/{/^#/!q; s/^# \{0,1\}//; p;}' "$0"; exit; fi
fi

if [[ ! -e $here/parts.toml || ! -e $here/setup/work.sh ]]; then
	echo "This file alone is not enough: it installs from the folder it belongs to."
	echo "Clone the whole repository with git, and run ./setup.sh in there. The X11 starter kit is on its branch x11."
	exit 1
fi
if ((EUID == 0)); then echo "Run this as yourself, not as root: it asks for your password when it needs it."; exit 1; fi

names="packages quickshell minato watari utakata rokoku dotfiles fonts xmonad vmware keys login demo rex remove"
steps=()
case ${1-} in
	"" | kit | again | choose | without | with) ;;
	*)
		for step; do
			if [[ " $names " != *" $step "* ]]; then
				tell "There is no step \"$step\". There are: $names"
				tell "\"$me help\" says what each does. For everything the desktop needs: $me"
				exit 1
			fi
			if [[ " ${steps[*]} " != *" $step "* ]]; then steps+=("$step"); fi
		done ;;
esac
# These three only write into the home. All others need sudo, and so do the fonts for the login screen's copy of them.
sudo_for() { [[ $1 != @(dotfiles|fonts|xmonad) ]] || [[ $1 == fonts && -d /usr/share/watari/island ]]; }
if ! command -v sudo >/dev/null; then
	for step in "${steps[@]:-the setup}"; do
		sudo_for "$step" || continue
		tell "sudo is not installed, and \"$step\" needs it. As root: pacman -S sudo"
		tell "Then give yourself the right to use it, see https://wiki.archlinux.org/title/Sudo, and run this again."
		exit 1
	done
fi
# Only one at a time: a second one would write the same files and delete what the first has half done.
exec {lock}<"$here"
if ! flock --nonblock "$lock"; then echo "The setup runs already, in another terminal. Nothing was done here."; exit 1; fi
read_parts
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

case ${1-} in
	"" | kit | again | choose) whole_setup "${1-}" || { asking=; say "Nothing was done."; exit 0; } ;;
	without) step_without "${@:2}"; exit ;;
	with) with_parts "${@:2}" ;;
esac
# These ask something themselves, so they run alone and in the foreground.
rest=()
for step in "${steps[@]}"; do
	if [[ $(type -t "step_$step") == function ]]; then working=1; state[$step]=runs; "step_$step"; state[$step]=ready; working=; else rest+=("$step"); fi
done
if ((${#rest[@]} == 0)); then exit; fi
steps=("${rest[@]}")

# An update also brings the programs that are new.
if [[ -n $into_folder && -e /usr/local/bin/watari && " ${steps[*]} " == *" watari "* ]]; then read -ra steps <<<"${steps[*]} $(new_steps | tr '\n' ' ')"; fi
# What belongs to the packages but is built here.
asked_for_quickshell=
if [[ " ${steps[*]} " == *" quickshell "* ]]; then [[ -n $full ]] || asked_for_quickshell=1
elif [[ -z $into_folder && " ${steps[*]} " == *" packages "* ]]; then steps+=(quickshell); fi
read -ra steps <<<"${steps[*]} $(own_ghostty)"
for step in "${steps[@]}"; do if sudo_for "$step"; then may_sudo || exit 1; break; fi; done
if [[ " ${steps[*]} " == *@(dotfiles|fonts|demo)* ]]; then note_folders; fi
mkdir -p "$work"
if [[ -n $full ]]; then printf '%s\n%s\n' "$(this_version)" "${steps[*]}" >"$work/left"; fi
printf '\n'
working=1
work_through
# Only if these steps needed the password anyway. Otherwise it waits for ones that do.
if [[ -n $reminder && -s $work/brought ]]; then
	KAZAHANA_PHASE=before_tidy setpriv --pdeathsig TERM "$BASH" "$0" phase 2>>"$work/log/tidy.log" </dev/null {lock}<&- || true
fi
working=
sudo_done
report || exit 1
if [[ -n $into_folder ]]; then exit; fi
ending
if [[ ${state[quickshell]-} == later ]]; then echo "Still to do: rebuild Quickshell for the installed Qt, or the island may crash. Build it when you can: $me quickshell" | lay; fi
