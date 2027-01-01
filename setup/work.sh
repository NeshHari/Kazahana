# Runs the phases of all steps, as many at once as may be: what waits for what, the table that you see meanwhile, what
# to say when something failed, the last line, and how all of it is stopped. The steps themselves are in the other files.

declare -A state began phases child
# Which steps a phase waits for. Of the first kind it needs a good end, of the second only an end.
needed_by() {
	case $1 in
		*_packages | build_fonts) ;;
		*_xmonad) echo packages dotfiles ;;
		*_login) echo packages watari quickshell ;;
		*) echo packages ;;
	esac
}
before_it() { case $1 in *_login) echo fonts vmware ;; esac; }
# begins PHASE STEP: starts it as a process of its own, which ends with this one. Its output goes into two files.
begins() {
	KAZAHANA_PHASE="$1" KAZAHANA_STEPS="${steps[*]}" setpriv --pdeathsig TERM "$BASH" "$0" phase >>"$work/log/$2.said" 2>>"$work/log/$2.log" </dev/null {lock}<&- &
	child[$2]=$!
	state[$2]=runs
}
# room_for STEP: whether the memory allows one more build. The first one may always run.
room_for() {
	local step sum=0
	for step in "${steps[@]}"; do
		if [[ ${state[$step]} == runs && ${now_in[$step]} == build_* ]]; then sum=$((sum + $(cost_of "$step" 3))); fi
	done
	if ((sum == 0)); then memory="$(awk '/^MemAvailable/ { print int($2 / 1024) }' /proc/meminfo)"; return 0; fi
	((sum + $(cost_of "$1" 3) <= memory))
}
declare -A now_in
memory=0

# may_begin STEP: 0 if its next phase can start now, 1 if it has to wait, 2 if it never can.
may_begin() {
	local phase="${phases[$1]%% *}" other
	for other in $(needed_by "$phase"); do
		case ${state[$other]-ready} in ready | later) ;; failed | never) return 2 ;; *) return 1 ;; esac
	done
	for other in $(before_it "$phase"); do case ${state[$other]-ready} in waits | runs) return 1 ;; esac; done
	if [[ $phase == build_* ]]; then room_for "$1"; return; fi
	for other in "${steps[@]}"; do if [[ ${state[$other]} == runs && ${now_in[$other]} != build_* ]]; then return 1; fi; done
}

# doing STEP: a few words from the end of its log.
doing() {
	tail -c 3000 "$work/log/$1.log" 2>/dev/null | tr '\r' '\n' | sed 's/\x1b\[[0-9;?]*[A-Za-z]//g' | awk '
		/^:: / { said = tolower(substr($0, 4, 1)) substr($0, 5) }
		/^ *(Compiling|Building) [a-z]/ { said = "compiling " $2 }
		/^ *Downloaded [a-z]/ { said = "downloading " $2 }
		/^\[[0-9]+\/[0-9]+\]/ { split(substr($1, 2), n, /[\/\]]/); said = "compiling, " n[1] " of " n[2] }
		/^[a-zA-Z0-9-]+ +> (configure|build|copy)/ { said = "compiling " $1 }
		/^Preparing to (install|download) GHC|^ghc-.*download/ { said = "downloading the compiler of Haskell" }
		/^ *[a-z0-9@._+-]+ downloading\.\.\./ { said = "downloading " $1 }
		/^ *(re)?(installing|upgrading) [a-z0-9@._+-]+\.\.\./ { sub(/\.\.\.$/, "", $2); said = $1 " " $2 }
		END { print said }'
}
for_a_while() { local s=$((SECONDS - $1)); if ((s < 60)); then echo "$s s"; else echo "$((s / 60)) min"; fi; }

# The table: a line for each step, drawn over the last one. Without a terminal there is a line when a step begins and
# one when it ends.
drawn=0
table=
draw() {
	local step text wide line
	[[ -n $table ]] || return 0
	wide="$(columns)"
	if ((drawn)); then printf '\033[%dA' "$drawn"; fi
	drawn=0
	for step in "${steps[@]}"; do
		case ${state[$step]} in
			waits) text="waits" ;;
			runs) text="$(doing "$step")"; text="${text:-working} ($(for_a_while "${began[$step]}"))" ;;
			ready) text="ready" ;;
			failed) text="did not work" ;;
			never) text="not begun" ;;
			later) text="is still to be rebuilt" ;;
		esac
		line="$(printf '  %-18s %s' "${title[$step]}" "$text")"
		printf '%s\033[K\n' "${line:0:wide-1}"
		drawn=$((drawn + 1))
	done
}
undraw() { if ((drawn)); then printf '\033[%dA\033[J' "$drawn"; fi; drawn=0; }

# ends STEP STATE
ends() {
	state[$1]="$2"
	if [[ -z $table ]]; then
		case $2 in
			ready) echo "  ${title[$1]}: ready after $(for_a_while "${began[$1]}")" ;;
			failed) echo "  ${title[$1]}: did not work" ;;
		esac
	fi
	if [[ $2 == ready || $2 == later ]]; then not_left "$1"; fi
}
not_left() {
	local commit all=() step rest=()
	[[ -s $work/left ]] || return 0
	{ read -r commit; read -ra all; } <"$work/left"
	for step in "${all[@]}"; do if [[ $step != "$1" ]]; then rest+=("$step"); fi; done
	if ((${#rest[@]})); then printf '%s\n%s\n' "$commit" "${rest[*]}" >"$work/left.new"; mv "$work/left.new" "$work/left"
	else rm "${work:?}/left"; fi
}

# work_through: runs the phases of all "steps", as many at once as may be.
work_through() {
	local step phase left code may tick at=0 hold look=1 again=
	mkdir -p "$work/log"
	if [[ -t 1 && ${TERM:-dumb} != dumb ]]; then table=1; fi
	exec {hold}<> <(:)
	share_processors
	for step in "${steps[@]}"; do
		state[$step]=waits phases[$step]=
		for phase in before build after; do
			if [[ $(type -t "${phase}_$step") == function ]]; then phases[$step]+="${phase}_$step "; fi
		done
		rm -f "${work:?}/log/$step".{log,said}
	done
	while :; do
		left=0
		for step in "${steps[@]}"; do
			if [[ ${state[$step]} == runs ]] && ! kill -0 "${child[$step]}" 2>/dev/null; then
				code=0 again=1 look=1
				wait "${child[$step]}" || code=$?
				if ((code)); then broke "$step"
				elif [[ -z ${phases[$step]} ]]; then ends "$step" ready
				else state[$step]=waits; fi
			fi
			if [[ ${state[$step]} == waits && -n $look ]]; then
				may=0
				may_begin "$step" || may=$?
				if ((may == 2)); then ends "$step" never; again=1
				elif ((may == 0)); then
					phase="${phases[$step]%% *}" phases[$step]="${phases[$step]#* }"
					if [[ $phase != build_* ]]; then still_may_sudo; fi
					if [[ -z ${began[$step]-} ]]; then
						began[$step]=$SECONDS
						[[ -n $table ]] || echo "  ${title[$step]}: begins"
					fi
					now_in[$step]=$phase
					begins "$phase" "$step"
				fi
			fi
			case ${state[$step]} in waits | runs) left=1 ;; esac
		done
		# What ended or was given up in this round may let one begin that was looked at before.
		look=$again again=
		if ((at++ % 10 == 0 || !left)); then draw; fi
		((left)) || break
		read -rt 0.1 -u "$hold" tick || true
	done
	exec {hold}<&-
	drawn=0
}
# broke STEP: a phase of it failed.
broke() {
	# Quickshell was not asked for by its name, and Arch's own may do for now.
	if [[ $1 == quickshell && -z $asked_for_quickshell ]]; then
		if quickshell_starts; then
			echo "Quickshell could not be rebuilt for the installed Qt. The one from Arch starts, so the setup goes on with it." >>"$work/log/$1.said"
			ends "$1" later
			return
		fi
		echo "And the installed one does not start with the Qt that is installed, so there would be no island." >>"$work/log/$1.said"
	fi
	ends "$1" failed
}
# After the machine slept for a while, sudo has forgotten the password.
still_may_sudo() {
	[[ -n $reminder ]] || return 0
	if sudo -n true 2>/dev/null; then return; fi
	undraw
	kill "$reminder" 2>/dev/null || true
	reminder=
	tell "sudo has forgotten the password, for example because the machine slept. It is needed once more to go on:"
	may_sudo || exit 1
}
# All builds share one set of permits, one for each processor or GB of free memory, whichever is less: cargo, ninja and
# make take one from the pipe for each program they start, and put it back.
share_processors() {
	KAZAHANA_WORKERS="$(awk -v all="$(nproc)" '/^MemAvailable/ { n = int($2 / 1000000); if (n < 1) n = 1; if (n > all) n = all; print n }' /proc/meminfo)"
	permits="$(mktemp -d)"
	mkfifo "$permits/pipe"
	exec {held}<>"$permits/pipe"
	# Each build may always run one program without a permit.
	if ((KAZAHANA_WORKERS > 1)); then printf '%*s' $((KAZAHANA_WORKERS - 1)) "" >&"$held"; fi
	export KAZAHANA_WORKERS CARGO_NET_RETRY=5
	export MAKEFLAGS="-j$KAZAHANA_WORKERS --jobserver-auth=fifo:$permits/pipe" CARGO_MAKEFLAGS="-j$KAZAHANA_WORKERS --jobserver-auth=fifo:$permits/pipe"
}
permits=

# why STEP: what went wrong and the one thing to do about it, if the log shows something that is known.
why() {
	local log="$work/log/$1.log" said
	said="$(tail -n 300 "$log" 2>/dev/null || true)"
	if grep -qiE 'no space left on device|disk quota exceeded|not enough free disk space|disk full' <<<"$said"; then
		echo "The disk is full: $(megabytes "$(free_room "$here")") are free in $here and $(megabytes "$(free_room /)") in the system."
		echo "Make room first. \"sudo pacman -Sc\" deletes old downloads of pacman."
	elif grep -q 'unable to lock database' <<<"$said"; then
		echo "Another program is using pacman. Wait until it is done. If none is, one was cut off, and this helps:"
		echo "  sudo rm /var/lib/pacman/db.lck"
	elif grep -qiE 'signature from .* is (unknown|marginal|invalid)|invalid or corrupted package|key .* could not be (looked up|imported)' <<<"$said"; then
		echo "pacman does not trust a package, usually because its keys are old. To get the new ones:"
		echo "  sudo pacman -Sy archlinux-keyring"
	elif grep -q 'exists in filesystem' <<<"$said"; then
		echo "pacman found files that belong to no package where a new one goes. Move them away:"
		grep 'exists in filesystem' <<<"$said" | sed 's/^error: *//; s/ exists in filesystem.*//; s/^[^:]*: /  /' | head -n 5
	elif grep -qE 'are in conflict' <<<"$said"; then
		grep 'are in conflict' <<<"$said" | tail -n 1 | sed 's/^:: *//; s/ Remove .*//'
		echo "The setup removes no package of yours. Remove the one that you do not need with \"sudo pacman -R NAME\"."
	elif grep -qiE 'signal: 9|sigkill|out of memory|cannot allocate memory|heap exhausted|fatal error: killed' <<<"$said"; then
		echo "The memory ran out while building. Close other programs, above all browsers."
	elif grep -qE 'failed retrieving file .*error: 404' <<<"$said"; then
		echo "The package list of this machine is old: the servers no longer have a package in the version it names. To update the list, and the system with it:"
		echo "  sudo pacman -Syu"
	elif grep -qiE 'could not resolve|temporary failure in name|network is unreachable|no route to host|connection (timed out|refused|reset)|operation too slow|failed to download|failed retrieving|spurious network error|connectionfailure|could not download|unable to access' <<<"$said"; then
		echo "Something could not be downloaded. Look whether this machine is online. If it is, the server may be down: try again later."
	else return 1; fi
}

# report: what the steps said, what went wrong, and how to go on. Returns 1 if something is left to do.
report() {
	local step said wrong=() never=() text=""
	for step in "${steps[@]}"; do
		case ${state[$step]} in failed) wrong+=("$step") ;; never) never+=("$step") ;; *)
			said="$(cat "$work/log/$step.said" 2>/dev/null || true)"
			if [[ -n $said ]]; then printf '\n%s\n' "$said" | lay; fi ;;
		esac
	done
	((${#wrong[@]})) || return 0
	for step in "${wrong[@]}"; do
		say "${title[$step]} did not work."
		said="$(cat "$work/log/$step.said" 2>/dev/null || true)"
		if [[ -n $said ]]; then tell "$said"; fi
		if why "$step" | lay || [[ -n $said ]]; then :
		elif [[ ! -s $work/log/$step.log ]]; then echo "It did not say why."
		else
			echo "The last lines of its log:"
			tail -n 6 "$work/log/$step.log" 2>/dev/null | cut -c 1-200 | sed 's/^/  /' || true
		fi
		echo "Everything it said: $work/log/$step.log"
	done
	for step in "${never[@]}"; do text+="${text:+, }${title[$step]}"; done
	if [[ -n $text ]]; then printf '\nNot begun because of that: %s\n' "$text" | lay; fi
	say "Not everything is done yet. What is ready stays."
	echo "Once that is fixed, go on with: $(go_on)"
	return 1
}
# go_on: the command that does what is left.
go_on() {
	local step rest=()
	if [[ -n $into_folder ]]; then echo "watari update"; return; fi
	if [[ -n $full ]]; then echo "$me"; return; fi
	for step in "${steps[@]}"; do case ${state[$step]-waits} in ready | later) ;; *) rest+=("$step") ;; esac; done
	echo "$me ${rest[*]}"
}

# The last line: what to do now, judged by what is installed, not by which steps ran.
ending() {
	local lacks=() greetd="$greetd_config"
	if [[ -d /usr/lib/modules && ! -d /usr/lib/modules/$(uname -r) ]]; then
		say "Done. The kernel was updated: start the machine again before anything else."
		return
	fi
	# The desktop starts without the other steps.
	command -v qs >/dev/null || lacks+=(packages)
	command -v watari >/dev/null || lacks+=(watari)
	if ! left_out xmonad; then
		[[ $(pacman -Qq minato 2>/dev/null) == minato ]] || lacks+=(minato)
		[[ -e $HOME/.config/xmonad/xmonad.hs ]] || lacks+=(dotfiles)
		[[ -x $HOME/.local/bin/xmonad ]] || lacks+=(xmonad)
	elif [[ ! -e $HOME/.config/quickshell/island ]]; then lacks+=(dotfiles); fi
	if ((${#lacks[@]})); then
		say "Done. For the desktop these steps are still to do: ${lacks[*]}"
		echo "To do them:"
		echo "  $me ${lacks[*]}"
	elif pgrep -u "$UID" -x watari >/dev/null; then
		say "Done. Log out and in again: the running desktop is still the old one."
	elif systemctl is-enabled --quiet greetd 2>/dev/null && grep -q "share/watari/island" "$greetd" 2>/dev/null; then
		say "Done. Start the machine again: the login screen will be there."
	else
		say "Done. To start the desktop, log in on a text console and run: watari run"
	fi
}

# Whatever ends the setup: nothing it started goes on, and sudo forgets the password.
# under PID: adds it and every process below it to "all".
under() {
	local one kids=()
	all+=("$1")
	read -ra kids 2>/dev/null <"/proc/$1/task/$1/children" || true
	for one in "${kids[@]}"; do under "$one"; done
}
stop_all() {
	local step all=()
	for step in "${!child[@]}"; do if [[ ${state[$step]} == runs ]]; then under "${child[$step]}"; fi; done
	((${#all[@]})) || return 0
	# pacman runs as root and is not reached by this. It hears Ctrl+C itself, and ends when no package is left half done.
	kill -TERM "${all[@]}" 2>/dev/null || true
	for step in "${!child[@]}"; do wait "${child[$step]}" 2>/dev/null || true; done
}
# "working" while something is changed, "asking" while the questions of the whole setup are open.
working= asking=
unfinished() {
	trap '' INT TERM HUP
	set +e
	stop_building
	if [[ -n $working ]]; then stop_all; fi
	sudo_done
	if [[ -n $permits ]]; then rm -rf "${permits:?}"; fi
	if [[ -n $asking ]]; then say "Nothing was done."; fi
	[[ -n $working ]] || return 0
	say "Stopped before the end. What is done stays done."
	echo "You can go on with: $(go_on)"
}
