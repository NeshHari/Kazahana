# ./setup.sh without a step: the questions, and what it says before it begins. All of them come before anything happens.

# answered QUESTION ANSWER: whether that was the answer, in the file "answers".
answered() { grep -qxF "$1=$2" "$work/answers" 2>/dev/null; }

declare -A title=(
	[packages]="Arch's packages" [quickshell]="Quickshell" [ghostty]="Ghostty" [minato]="Minato" [watari]="Watari"
	[utakata]="Utakata" [rokoku]="Rokoku" [dotfiles]="Settings" [fonts]="Fonts" [xmonad]="xmonad" [vmware]="VMware's graphics"
	[keys]="Two-in-one keys" [login]="Login screen" [demo]="Terminal programs" [tidy]="Tidying up"
)
# What a step costs the first time: MB to download, MB on the disk, minutes of work for one processor of an ordinary PC,
# and the MB of memory that its build takes at most. Measured in December 2026. Ghostty's room is only taken while the setup
# runs on ARM: its folder and its compiler lie on the disk beside the folders of the other builds.
declare -A cost=(
	[packages]="800 4700 6 0" [xmonad]="330 4200 31 2100" [minato]="30 650 10 1300" [watari]="20 350 9 2100"
	[utakata]="20 500 7 2000" [rokoku]="25 420 4 1200" [quickshell]="20 0 12 2500" [ghostty]="200 4100 30 6000" [fonts]="40 60 1 100"
)
cost_of() { local all; read -ra all <<<"${cost[$1]:-0 0 0 0}"; echo "${all[$2]}"; }

# never_asked PART: whether this part changes the whole machine, is not on it, and nobody was ever asked about it, as after
# steps that were run one by one.
never_asked() { [[ $1 == @(hyper-keys|login-screen) && ! -e $without_file && ! -s $work/answers ]] && ! has_part "$1"; }
# every_step: sets "steps" to everything that you want. The long ones come first, so that they also begin first.
every_step() {
	local step name
	steps=()
	for step in packages dotfiles xmonad minato watari utakata rokoku fonts vmware keys login; do
		if [[ $step == vmware && ! -d /sys/module/vmwgfx ]]; then continue; fi
		for name in "${parts[@]}"; do
			if [[ " ${part_steps[$name]-} " == *" $step "* ]] && { left_out "$name" || never_asked "$name"; }; then continue 2; fi
		done
		steps+=("$step")
	done
}

# choose MODE: shows what one can do without. A number takes a part out or puts it back. With "kit" the answers are
# given: xmonad is the only desktop, and of the rest there is what an Enter would have taken.
choose() {
	local name n answer wrong="" rows=() left
	local -A out=()
	for name in "${parts[@]}"; do
		if [[ -n ${part_why[$name]-} || ( ${part_kind[$name]} != desktop && -z ${part_packages[$name]-}${part_steps[$name]-} ) ]]; then continue; fi
		rows+=("$name")
		if left_out "$name"; then out[$name]=1; fi
	done
	# These change the keyboard everywhere, so they are only on if you say so.
	if never_asked hyper-keys; then out[hyper-keys]=1; fi
	if [[ $1 == kit ]]; then
		for name in "${rows[@]}"; do if [[ ${part_kind[$name]} == desktop ]]; then out[$name]=1; fi; done
		unset "out[xmonad]"
	fi
	while [[ $1 != kit ]]; do
		printf '\nWhat do you want on this machine? If you are not sure, press Enter.\n'
		echo "You can change it later with: $me choose"
		n=0
		for name in "${rows[@]}"; do
			if ((n == 0)); then printf '\n  Desktops. You can go from one to another at any time\n'; fi
			if [[ ${part_kind[$name]} != desktop && ${part_kind[${rows[n - 1]}]} == desktop ]]; then printf '\n  And with them\n'; fi
			printf '  %2d [%s] %-18s %s\n' $((++n)) "$([[ -n ${out[$name]-} ]] && echo " " || echo x)" "${part_title[$name]}" "${part_about[$name]}"
		done
		printf '\n%s' "$wrong"
		wrong=
		read -rp "A number takes one out or puts it back. Enter goes on: " answer || { echo; return 1; }
		if [[ -z $answer ]]; then break; fi
		for n in ${answer//,/ }; do
			if ! [[ $n =~ ^[0-9]{1,3}$ ]] || ((10#$n < 1 || 10#$n > ${#rows[@]})); then wrong+="There is no number $n."$'\n'; continue; fi
			name="${rows[10#$n - 1]}"
			if [[ -n ${out[$name]-} ]]; then unset "out[$name]"; continue; fi
			out[$name]=1 left=0
			for name in "${rows[@]}"; do if [[ ${part_kind[$name]} == desktop && -z ${out[$name]-} ]]; then left=1; fi; done
			if ((!left)); then unset "out[${rows[10#$n - 1]}]"; wrong+="One desktop has to stay."$'\n'; fi
		done
	done
	for name in "${rows[@]}"; do if [[ -n ${out[$name]-} ]]; then chosen_out+=("$name"); else chosen_in+=("$name"); fi; done
}

# ask_own: what to do with files of yours that are where Kazahana's settings go.
ask_own() {
	local files file answer
	own_files=() own=
	mapfile -t files < <(in_way "$@")
	((${#files[@]})) || return 0
	for file in "${files[@]}"; do
		case ${file#"$HOME"/} in .config | .local | .local/share | .local/bin | .local/share/applications | .local/share/icons*)
			echo
			tell "$file is a link to another folder. Kazahana links its settings into it one by one, and that does not work through a link. Make it a normal folder first, then run this again. Nothing was changed."
			return 1 ;;
		esac
	done
	printf '\nThese are yours, and Kazahana has its own settings for the same programs:\n'
	printf '  %s\n' "${files[@]:0:15}"
	if ((${#files[@]} > 15)); then echo "  and $((${#files[@]} - 15)) more"; fi
	echo "What should happen to yours?"
	echo "  a  put them aside, into $put_by"
	echo "     \"$me remove\" puts them back as they were"
	echo "  k  keep them where they are. Those programs then run with your settings,"
	echo "     and not with Kazahana's"
	while :; do
		read -rp "a or k? " answer || { echo; return 1; }
		case $answer in [aA]*) own=aside; own_files=("${files[@]}"); return ;; [kK]*)
			# The others run with your settings, but xmonad is its settings: they are built into it.
			if ! printf '%s\n' "${files[@]}" | grep -qE '/\.(config/)?xmonad(/|$)'; then own=stay; return; fi
			tell "xmonad cannot be built beside a configuration of your own. Put it aside with a, or stop here with Ctrl+C$([[ -n $kit ]] || echo ", begin again and take xmonad out of the list")." ;;
			*) echo "Answer a or k, or stop here with Ctrl+C." ;;
		esac
	done
}

# ask_sound: only one program can play the sound, and the island speaks to PipeWire.
ask_sound() {
	local modules
	sound=
	[[ $(pacman -Qq pulseaudio 2>/dev/null) == pulseaudio ]] || return 0
	echo
	tell "This machine plays its sound through PulseAudio. Kazahana needs PipeWire in its place, which does the same for all programs."
	# These need PulseAudio by its name, so pacman would not replace it.
	mapfile -t modules < <(pacman -Qq pulseaudio-{bluetooth,equalizer,equalizer-ladspa,jack,lirc,rtp,zeroconf} 2>/dev/null || true)
	if ((${#modules[@]})); then
		tell "That is not possible while parts of PulseAudio are installed that need it. Remove them, then run this again. PipeWire does Bluetooth itself."
		echo "  sudo pacman -R ${modules[*]}"
		return 1
	fi
	agree "Replace PulseAudio?" || { echo "Then Kazahana cannot be installed here."; return 1; }
	sound=replace
}

# own_ghostty: on ARM, Ghostty has to be built here, with the step "packages".
own_ghostty() { if [[ -z $into_folder && " ${steps[*]} " == *" packages "* && $(uname -m) == aarch64 ]] && ! command -v ghostty >/dev/null; then echo ghostty; fi; }

# plan: says what will happen, what it takes and what is missing. "minutes" is only a rough guide.
plan() {
	local step load=0 room=0 work_=0 longest=0 part one all missing=0 cores free builds=() left=()
	cores="$(nproc)"
	for step in "${steps[@]}" $(own_ghostty); do
		# What is there already takes little time and no room.
		part=100
		case $step in
			packages)
				all="$(only_wanted; pacman -T "${packages[@]}" 2>/dev/null | wc -l)"; missing=$all
				part=$((all * 100 / ${#packages[@]})) ;;
			ghostty) builds+=(Ghostty) ;;
			minato) builds+=(Minato); [[ ! -d $here/minato/pkg/src/target ]] || part=10 ;;
			watari | utakata | rokoku) builds+=("${title[$step]}"); [[ ! -d $here/$step/target/release ]] || part=10 ;;
			xmonad) builds+=(xmonad); [[ ! -d $here/xmonad/.config/xmonad/.stack-work/install ]] || part=10 ;;
			fonts) [[ ! -d $fonts/maplemono ]] || part=0 ;;
		esac
		load=$((load + $(cost_of "$step" 0) * part / 100)) room=$((room + $(cost_of "$step" 1) * part / 100))
		one=$(($(cost_of "$step" 2) * part / 100)) work_=$((work_ + one))
		if ((one > longest)); then longest=$one; fi
	done
	# Shared by the processors, but xmonad, with its compiler, hardly uses more than two of them.
	minutes=$((work_ / cores)); if ((longest / 2 > minutes)); then minutes=$((longest / 2)); fi
	minutes=$(((minutes + 9) / 5 * 5))
	for one in "${parts[@]}"; do if left_out_now "$one"; then left+=("${part_title[$one]}"); fi; done
	printf '\nThis is what it will do:\n'
	if [[ " ${steps[*]} " == *" packages "* ]]; then
		if ((missing)); then echo "  From Arch      $missing package$( ((missing == 1)) || echo s) and what $( ((missing == 1)) && echo it needs || echo they need). The whole system is updated too"
		else echo "  From Arch      nothing, it is all there"; fi
	fi
	if [[ " ${steps[*]} " == *" xmonad "* && -z $(good_stack || true) ]]; then
		load=$((load + 95)) room=$((room + 95))
		one="$(stack --numeric-version 2>/dev/null || true)"
		if [[ -n $one ]]; then echo "  Stack          yours, $one, is too old for this compiler: $stack_version goes beside it"
		else echo "  Stack          $stack_version from its makers, which builds xmonad"; fi
	fi
	if ((${#builds[@]})); then echo "  Built here     $(sed 's/ /, /g' <<<"${builds[*]}")"; fi
	if [[ " ${steps[*]} " == *" dotfiles "* ]]; then echo "  In your home   links to the settings in $here"; echo "                 GTK programs take its fonts; \"$me remove\" gives yours back"; fi
	if [[ " ${steps[*]} " == *" login "* ]]; then echo "  At the start   a login screen in place of the text login"; fi
	if [[ " ${steps[*]} " == *" keys "* ]]; then echo "  Keyboard       ${part_about[hyper-keys]}"; echo "                 On text consoles too"; fi
	if compgen -G '/sys/class/bluetooth/hci*' >/dev/null; then echo "  Bluetooth      is turned on"; fi
	if ((${#left[@]})); then echo "  Left out       $(printf '%s, ' "${left[@]}" | sed 's/, $//')"; fi
	if [[ -n $kit ]]; then
		echo "  Later          \"$me with niri\" or \"with hyprland\" adds a desktop"
		for one in "${parts[@]}"; do
			if [[ $one != xmonad && ${part_kind[$one]} == desktop ]] && has_part "$one"; then echo "                 ${part_title[$one]} is installed and stays; \"$me without $one\" removes it"; fi
		done
	fi
	echo
	echo "  Download       about $(megabytes "$load")"
	echo "  Room           about $(megabytes "$room"), and $(megabytes "$(free_room "$here")") are free"
	echo "  Time           about $minutes minutes, longer if the machine or the network is slow"
	echo "  Details        in $work/log"
	free="$(free_room "$here")"
	rm -f "${work:?}/tight"
	if ((room > free)); then
		: >"$work/tight"
		echo
		tell "That is more than is free, so it would stop in the middle. Make room and run this again. \"sudo pacman -Sc\" deletes old downloads of pacman."
	fi
}
this_version() { git -C "$here" rev-parse HEAD 2>/dev/null || echo none; }
free_room() { df -Pm "$1" | awk 'NR == 2 { print $4 }'; }
left_out_now() { if [[ -n ${chosen-} ]]; then [[ " ${chosen_out[*]} " == *" $1 "* ]]; else left_out "$1"; fi; }

# only_xmonad: whether xmonad is the one desktop that is not left out.
only_xmonad() {
	local name
	for name in "${parts[@]}"; do
		[[ ${part_kind[$name]} == desktop ]] || continue
		if [[ $name == xmonad ]]; then ! left_out "$name" || return 1; else left_out "$name" || return 1; fi
	done
}
# whole_setup MODE: "" goes on where the last one stopped, or asks; "kit" does the same with xmonad as the only desktop, and
# asks only whether to begin; "choose" asks anew; "again" asks nothing.
whole_setup() {
	local mode="$1" commit answer name
	full=1 asking=1
	if [[ $mode == kit ]]; then kit=1; fi
	if [[ $mode == again ]]; then every_step
	else
		# A setup of all desktops that stopped is no kit that stopped.
		if [[ -s $work/left && ( -z $mode || $mode == kit ) ]] && { [[ -z $kit ]] || only_xmonad; }; then
			say "The last setup did not finish. It goes on where it stopped, with the answers you gave."
			{ read -r commit; read -ra steps; } <"$work/left"
			# With a newer version everything is looked at again. What is ready takes no time.
			if [[ $commit != "$(this_version)" ]]; then every_step; fi
			plan
			echo
			if [[ -e $work/tight ]]; then
				rm -f "${work:?}/tight"
				read -rp "c lets you choose anew, n stops. Go on all the same? [y/N] " answer || return 1
				answer="${answer:-n}"
			else read -rp "Enter goes on, c lets you choose anew, n stops: " answer || return 1; fi
			case $answer in "" | [yY]*) mode=on ;; [cC]*) mode=choose kit= ;; *) return 1 ;; esac
		else
			if [[ -n $kit ]]; then say "The XMonad Starter Kit: Kazahana with xmonad as its only desktop, from $here"
			else say "Kazahana, from $here"; fi
			echo "Nothing is changed before you say so."
		fi
		if [[ $mode != on ]]; then
			chosen=1
			choose "$mode" || return 1
			local all=() package desktop
			for package in $(<"$here/stow-packages"); do
				desktop="$(desktop_of "$package")"
				if [[ -z $desktop ]] || ! left_out_now "$desktop"; then all+=("$package"); fi
			done
			ask_sound || return 1
			ask_own "${all[@]}" || return 1
			# The list of what you do without is needed to know the steps, so it is only tried here.
			(
				without_file="$work/try"
				mkdir -p "$work"; : >"$without_file"
				for name in "${chosen_out[@]}"; do leave_out "$name"; done
				every_step
				printf '%s\n' "${steps[@]}" >"$work/steps"
				plan
			)
			mapfile -t steps <"$work/steps"
			echo
			# With too little room Enter does not begin.
			if [[ -e $work/tight ]]; then read -rp "Begin all the same? [y/N] " answer || return 1; answer="${answer:-n}"
			else read -rp "Begin? [Y/n] " answer || return 1; fi
			rm -f "${work:?}"/{try,steps,tight}
			[[ $answer == "" || $answer == [yY]* ]] || return 1
		fi
	fi
	asking=
	may_sudo || exit 1
	if [[ -n $chosen ]]; then
		mkdir -p "$work"
		note_folders
		for name in "${chosen_out[@]}"; do leave_out "$name"; done
		for name in "${chosen_in[@]}"; do bring_in "$name"; done
		printf 'sound=%s\nown=%s\n' "$sound" "$own" >"$work/answers"
		printf '%s\n' "${own_files[@]}" >"$work/aside"
	fi
}
chosen= kit= chosen_out=() chosen_in=() own= own_files=() sound= full= minutes=0
