# The parts that one can do without: what parts.toml says of them, ~/.config/watari/without, which lists what you do
# without, and the commands "without" and "with". How the files of a part go is in remove.sh.

declare -A part_title part_about part_kind part_why part_keeps part_needs part_packages part_steps
parts=()
read_parts() {
	local line name="" key value
	while IFS= read -r line; do
		[[ $line == [a-z]*" = "* ]] || continue
		key="${line%% = *}" value="${line#* = }"
		# A list becomes words, a text loses its quotes.
		if [[ $value == \[* ]]; then value="${value//[\[\],\"]/}"; else value="${value//\"/}"; fi
		case $key in
			name) name="$value"; parts+=("$name") ;;
			title | about | kind | why | keeps | needs | packages | steps) local -n into="part_$key"; into[$name]="$value" ;;
		esac
	done <"$here/parts.toml"
}
without_file="${XDG_CONFIG_HOME:-$HOME/.config}/watari/without"
# The first line of that file, the same as in watari/src/without.rs.
without_head='# What you do not want, one name on each line. "watari without" lists the names.'
left_out() { [[ -f $without_file ]] && sed 's/#.*//; s/[[:space:]]//g' "$without_file" | grep -qxF -- "$1"; }
leave_out() {
	if left_out "$1"; then return; fi
	mkdir -p "${without_file%/*}"
	if [[ ! -s $without_file ]]; then echo "$without_head" >"$without_file"
	elif [[ -n $(tail -c 1 "$without_file") ]]; then echo >>"$without_file"; fi
	echo "$1" >>"$without_file"
}
bring_in() {
	local new
	left_out "$1" || return 0
	new="$(awk -v name="$1" '{ it = $0; sub(/#.*/, "", it); gsub(/[ \t\r]/, "", it) } it != name' "$without_file")"
	printf '%s\n' "$new" >"$without_file.new"
	mv "$without_file.new" "$(readlink -f "$without_file")"
}
# Takes what only the parts that are left out need from "packages".
only_wanted() {
	local name out=()
	# ffmpeg needs a JACK. Unless one is named, pacman takes the first, jack2, which does not go through PipeWire. An
	# installed one stays: only one can be there at a time.
	if pacman -T jack >/dev/null 2>&1; then out+=(pipewire-jack); fi
	for name in "${parts[@]}"; do
		if left_out "$name"; then read -ra out <<<"${out[*]} ${part_packages[$name]-}"; fi
	done
	if ((${#out[@]})); then mapfile -t packages < <(printf '%s\n' "${packages[@]}" | grep -vxF -f <(printf '%s\n' "${out[@]}")); fi
}

# ---- taking a part off the machine, and bringing it back

# has_part NAME: whether it is on this machine.
has_part() {
	case $1 in
		xmonad) [[ $(pacman -Qq minato 2>/dev/null) == minato ]] ;;
		niri | hyprland) pacman -T "$1" >/dev/null 2>&1 ;;
		utakata | rokoku) [[ -e /usr/local/bin/$1 ]] ;;
		clipboard-history) pacman -T cliphist >/dev/null 2>&1 ;;
		login-screen) [[ -d /usr/share/watari/island ]] ;;
		hyper-keys) placed /etc/keyd/default.conf || turned_on keyd ;;
		*) return 1 ;; # a widget: nothing on the disk is its own
	esac
}
# new_steps: the steps of the programs that are newer than the installed Watari, but for those left out. An update asks only
# for what that Watari knows. It has its own parts.toml inside, which tells what it does not know.
new_steps() {
	local name step
	for name in "${parts[@]}"; do
		if [[ ${part_kind[$name]} != program ]] || left_out "$name" || grep -qaxF "name = \"$name\"" /usr/local/bin/watari; then continue; fi
		for step in ${part_steps[$name]-}; do
			if [[ $(type -t "build_$step") == function && " ${steps[*]} " != *" $step "* ]]; then echo "$step"; fi
		done
	done
}
# in_use NAME: whether somebody is on this desktop.
in_use() {
	local program
	case $1 in xmonad) program=minato ;; niri) program=niri ;; hyprland) program=Hyprland ;; esac
	pgrep -u "$UID" -x "$program" >/dev/null
}
# can_go: the names of all parts that one can do without.
can_go() { local name all=(); for name in "${parts[@]}"; do [[ -n ${part_why[$name]-} ]] || all+=("$name"); done; echo "${all[*]}"; }
known_part() {
	[[ -n ${part_title[$1]-} ]] && return
	tell "There is no part called \"$1\". There are: $(can_go)"
	return 1
}
# of_part NAME: the folders with what was built for it here.
of_part() {
	local x="$here/xmonad/.config/xmonad"
	case $1 in
		xmonad) printf '%s\n' "$here"/minato/pkg/{src,pkg} "$here"/minato/target "$x"/{.stack-work,xmonad/.stack-work,xmonad-contrib/.stack-work,xmonad-extras/.stack-work} ;;
		utakata | rokoku) echo "$here/$1/target" ;;
	esac | while IFS= read -r one; do if [[ -d $one ]]; then echo "$one"; fi; done
}

step_without() {
	local name other desktop stay=() own=() gone=() keep=() folders=() room=0 one size
	(($#)) || { tell "Which part? There are: $(can_go)"; return 1; }
	for name; do
		known_part "$name" || return 1
		if [[ -n ${part_why[$name]-} ]]; then echo "${part_title[$name]} cannot go: ${part_why[$name],}."; return 1; fi
		for other in "${parts[@]}"; do
			if [[ " ${part_needs[$other]-} " == *" $name "* && " $* " != *" $other "* ]] && ! left_out "$other"; then
				echo "${part_title[$other]} does not work without ${part_title[$name]}. To take both away:"
				echo "  $me without $* $other"
				return 1
			fi
		done
	done
	for desktop in "${parts[@]}"; do
		[[ ${part_kind[$desktop]} == desktop ]] || continue
		if [[ " $* " != *" $desktop "* ]]; then
			if ! left_out "$desktop" && has_part "$desktop"; then stay+=("$desktop"); fi
		elif in_use "$desktop"; then
			tell "You are on ${part_title[$desktop]} right now, so it stays. Go to another desktop first, or log out and run this on a text console (Ctrl+Alt+F2)."
			return 1
		fi
	done
	for name; do
		if [[ ${part_kind[$name]} == desktop && ${#stay[@]} -eq 0 ]]; then
			tell "One desktop has to stay, and there would be none. Bring another one back first, for example:"
			echo "  $me with $(for one in niri xmonad hyprland; do [[ " $* " == *" $one "* ]] || { echo "$one"; break; }; done)"
			return 1
		fi
	done

	# The packages that only these parts need and that came with the setup.
	for name; do
		for one in ${part_packages[$name]-} $([[ $name != xmonad ]] || echo minato); do
			[[ -n $(pacman -Qq "$one" 2>/dev/null) ]] || continue
			if [[ $one == minato ]] || grep -qxF "$one" "$records/packages" 2>/dev/null; then own+=("$one"); else keep+=("$one"); fi
		done
		mapfile -t -O "${#folders[@]}" folders < <(of_part "$name")
	done
	if ((${#own[@]})); then
		# -s adds what they alone needed, -u leaves out what something else needs. What was here before us stays. Without
		# that record, from an older setup, only the packages themselves go.
		while read -r one size; do
			# If all of them stay, pacman says instead that there is nothing to do.
			[[ $size =~ ^[0-9]+$ ]] || continue
			if grep -qxF "$one" "$records/before" 2>/dev/null; then continue; fi
			gone+=("$one"); room=$((room + size / 1000000))
		done < <(pacman "-R$([[ ! -e $records/before ]] || echo s)up" --print-format '%n %s' "${own[@]}")
		for one in "${own[@]}"; do if [[ " ${gone[*]} " != *" $one "* ]]; then keep+=("$one"); fi; done
	fi
	for one in "${folders[@]}"; do size="$(du -sm "$one" 2>/dev/null | cut -f 1 || true)"; room=$((room + ${size:-0})); done

	say "Taking away: $(for name; do printf '%s, ' "${part_title[$name]}"; done | sed 's/, $//')"
	if ((${#gone[@]})); then tell "These packages go: ${gone[*]}"; fi
	if ((${#keep[@]})); then tell "These stay, as something else needs them or they were here before: ${keep[*]}"; fi
	if ((${#folders[@]})); then tell "What was built for it in $here goes too."; fi
	echo "That gives $(megabytes "$room") of room."
	for name; do yours_of "$name"; done
	if [[ " $* " == *" login-screen "* ]] && has_part login-screen; then tell "From the next start on you log in on a text console, unless another login screen was there before."; fi
	echo "To bring it back: $me with $*"
	agree "Go on?" || { echo "Nothing was changed."; return 0; }
	may_sudo || return 1
	for name; do
		leave_out "$name"
		case $name in
			xmonad) undo_xmonad; unlink_desktop xmonad .config/xmonad .xmonad; undo_placed /usr/local/bin/stack ;;
			niri) unlink_desktop niri .config/niri ;;
			hyprland) unlink_desktop hypr .config/hypr ;;
			utakata) undo_placed "*/utakata" "*/utakata.*" "*/_utakata" ;;
			rokoku) undo_placed "*/rokoku" "*/rokoku.*" ;;
			login-screen) undo_login ;;
			hyper-keys) undo_keys ;;
		esac
	done
	if ((${#gone[@]})); then
		sudo pacman -Ru --noconfirm "${gone[@]}"
		# They are no longer ours to remove, should you install them yourself one day.
		{ grep -vxF -f <(printf '%s\n' "${gone[@]}") "$records/packages" || true; } | sudo install -m644 /dev/stdin "$records/packages.new"
		sudo mv -f "$records/packages.new" "$records/packages"
	fi
	for one in "${folders[@]}"; do rm -rf "${one:?}"; done
	say "Done. The next update does not bring it back."
}
# yours_of PART: says what of yours stays when it goes. A settings folder in your home is a link into this one, and
# that link goes, so this names the place where the file really is. What is not there is not named.
yours_of() {
	local word there=()
	for word in ${part_keeps[$1]-}; do
		[[ $word == "~/"* && -e $HOME/${word:2} ]] || continue
		there+=("$(realpath "$HOME/${word:2}")")
	done
	if ((${#there[@]})); then printf 'What is yours stays:\n'; printf '  %s\n' "${there[@]}"; fi
}
# unlink_desktop PACKAGE FOLDER...: takes our links out of your home and puts your own old settings back.
unlink_desktop() {
	local folder
	stow --dir "$here" --target "$HOME" --delete "$1" || echo "  Not all links of \"$1\" could be removed: see above."
	for folder in "${@:2}"; do bring_back "$folder"; done
}
# with_parts NAME...: takes them off the list of what you do without, and sets "steps" to what brings them back.
with_parts() {
	local name
	(($#)) || { tell "Which part? There are: $(can_go)"; return 1; }
	for name; do known_part "$name" || return 1; done
	steps=(packages)
	for name; do
		bring_in "$name"
		if [[ ${part_kind[$name]} == desktop && " ${steps[*]} " != *" dotfiles "* ]]; then steps+=(dotfiles); fi
		read -ra steps <<<"${steps[*]} ${part_steps[$name]-}"
	done
}
