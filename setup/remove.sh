# The step "remove", and how each part goes. Only what is recorded, or says inside that it is ours, is deleted, and
# what stays is named.

# take FILE...: deletes these and names them.
take() { local file; for file in "$@"; do echo "  $file"; done; rm -rf -- "$@"; }

# The xmonad that was built here.
undo_xmonad() {
	local file="$HOME/.local/bin/xmonad" one
	# From a setup that was cut off before it put xmonad in its place.
	if [[ -d $HOME/.local/bin/.kazahana ]]; then take "$HOME/.local/bin/.kazahana"; fi
	if [[ -f $file ]]; then
		one="$(find "$here/xmonad/.config/xmonad/.stack-work/install" -path "*/bin/xmonad" -type f -exec cmp -s {} "$file" \; -print 2>/dev/null || true)"
		if [[ -n $one ]] || our_xmonad "$file"; then take "$file"; else echo "  $file is not the one that was built here, and stays."; fi
	fi
	if [[ ! -e $file && ( -e $file.before || -L $file.before ) ]]; then mv "$file.before" "$file"; echo "  $file is your old one again"; fi
}

# Removes what the setup and watari made in the home folder. Each file is checked first: ours say so inside, or are
# identical to what was downloaded or built.
remove_home() {
	local config="${XDG_CONFIG_HOME:-$HOME/.config}" share="${XDG_DATA_HOME:-$HOME/.local/share}" state="${XDG_STATE_HOME:-$HOME/.local/state}/xw"
	local file one sum fonts="${XDG_DATA_HOME:-$HOME/.local/share}/fonts/ukiyo" package lists=() key value
	echo "In your home, removed unless it says otherwise:"
	mapfile -t lists < <(cat "$here/stow-packages" "$here/demo-packages")
	if our_bat; then bat cache --clear >/dev/null || true; rmdir "${XDG_CACHE_HOME:-$HOME/.cache}/bat" 2>/dev/null || true; fi
	for package in "${lists[@]}"; do
		stow --dir "$here" --target "$HOME" --delete "$package" || echo "  Not all links of \"$package\" could be removed: see above."
	done
	bring_back ""
	# Only if every line in it is a name that the setup or Watari wrote there. With a remark it is yours.
	if [[ -f $without_file && ! -L $without_file && $(head -n 1 "$without_file") == "$without_head" ]] && ! tail -n +2 "$without_file" | grep -qvxE '[a-z-]+'; then take "$without_file"; fi
	for file in "$config/gtk-4.0/gtk.css" "$share"/themes/xw-{1,2}{,-dark}/gtk-3.0/gtk.css; do
		if [[ ! -f $file ]] || ! head -n 1 "$file" | grep -q "Written by themes/build"; then continue; fi
		if [[ $file == */themes/xw-* ]]; then take "${file%/gtk-3.0/gtk.css}"; else take "$file"; fi
	done
	for file in "$share"/icons/xw-pointer-*/index.theme; do
		if [[ -f $file ]] && grep -q "^Comment=.* by Watari" "$file"; then take "${file%/index.theme}"; fi
	done
	# The link to the pointer in use, now broken.
	file="$share/icons/xw-pointer"
	if [[ -L $file && $(readlink "$file") == xw-pointer-* && ! -e $file ]]; then take "$file"; fi
	# Or the link to your own pointer, which itself stays.
	if [[ -L $file && $(readlink "$file") == /* && -s $state/pointer-yours ]]; then take "$file"; fi
	file="$share/icons/default"
	if [[ -L $file && $(readlink "$file") == xw-pointer && ! -e $file ]]; then take "$file"; fi
	file="$config/qt6ct/qt6ct.conf"
	if [[ -f $file && $(wc -l <"$file") -eq 6 && $(sed -n 2p "$file") == "color_scheme_path=$config/qt6ct/colors/xw.conf" ]]; then take "$file"; fi
	file="$config/qt6ct/colors/xw.conf"
	if [[ -f $file && $(head -n 1 "$file") == "; Written by Watari." ]]; then take "$file"; fi
	# What makes Caps Lock the Hyper key (watari/src/hyper.rs).
	for file in "$config"/xkb/{rules,symbols,types}/kazahana "$config/minato/hyper"; do
		if [[ -f $file && $(head -n 1 "$file") == *" Written by Watari "* ]]; then take "$file"; fi
	done

	# The fonts: first what was unpacked from Maple Mono's archive, by its list.
	if [[ -f $fonts/maplemono/MapleMono-Variable.zip ]]; then
		while IFS= read -r one; do
			if [[ $one != */ && $one != /* && $one != *..* ]]; then rm -f "$fonts/maplemono/$one"; fi
		done < <(bsdtar -tf "$fonts/maplemono/MapleMono-Variable.zip")
	fi
	for one in "${display_fonts[@]}"; do
		read -r file sum _ <<<"$one"
		if [[ -f $fonts/$file && $(sum_of "$fonts/$file") == "$sum" ]]; then rm "$fonts/$file"; fi
	done
	if [[ -d $fonts ]]; then
		rm -f "$fonts"/*/.part.*
		find "$fonts" -depth -type d -empty -delete
		fc-cache >/dev/null || true
		if [[ -d $fonts ]]; then echo "  $fonts has files that are not ours, and stays."; else echo "  $fonts"; fi
	fi

	undo_xmonad

	# Only once: what you chose after that is yours.
	if command -v gsettings >/dev/null && [[ ! -e $state/gtk-given-back ]]; then
		for key in "${gtk_keys[@]}"; do
			value=
			if [[ -f $state/gtk-before ]]; then value="$(sed -n "s/^$key //p" "$state/gtk-before")"; fi
			if [[ -z $value && -s $state/pointer-yours ]]; then case $key in
				cursor-theme) value="$(sed -n 1p "$state/pointer-yours")" ;;
				cursor-size) value="$(sed -n 2p "$state/pointer-yours")" ;;
			esac; fi
			if [[ -n $value ]]; then gsettings set org.gnome.desktop.interface "$key" "$value" || true
			else gsettings reset org.gnome.desktop.interface "$key" 2>/dev/null || true; fi
		done
		if [[ -f $state/gtk-before ]]; then echo "  GTK has its old fonts, theme and pointer again."; else echo "  GTK has its default fonts, theme and pointer: there is no record of the old ones."; fi
		mkdir -p "$state"
		: >"$state/gtk-given-back"
		rm -f "$state/gtk-before"
	fi
	empty_folders
}

# undo_versions FILE...: the same for what "watari update" put there. It goes from each version, or going back to an older
# one would bring it back.
undo_versions() {
	local file one
	while IFS= read -r -d '' file; do
		for one in "${@:-$file}"; do
			# shellcheck disable=SC2053 # it may be a pattern
			if [[ $file == $one ]]; then sudo rm -rf "${file:?}" "$versions"/*"${file:?}"; echo "  $file"; break; fi
		done
	done < <(find /usr/local /usr/share/watari -type l -lname "$versions/now/*" -print0 2>/dev/null)
}
# undo_placed FILE...: removes these files, or everything if none is named, that the setup put into the system. A file
# is deleted only if its checksum is still the recorded one.
undo_placed() {
	local sum file one rest=()
	undo_versions "$@"
	[[ -f $records/placed ]] || return 0
	while read -r sum file; do
		[[ -n $file ]] || continue
		for one in "${@:-$file}"; do
			# shellcheck disable=SC2053 # it may be a pattern
			if [[ $file == $one ]]; then break; fi
			one=
		done
		if [[ -z $one || $file == "$greetd_config" ]]; then rest+=("$sum  $file"); continue; fi
		[[ -e $file ]] || continue
		if placed "$file"; then sudo rm "$file"; echo "  $file"; else echo "  $file was changed since, and stays."; changed+="$file "; rest+=("$sum  $file"); fi
	done <"$records/placed"
	printf '%s\n' "${rest[@]}" | sudo install -m644 /dev/stdin "$records/placed.new"
	sudo mv -f "$records/placed.new" "$records/placed"
}
changed=" "
greetd_config=/etc/greetd/config.toml

# The login screen: greetd gets its old settings back, or is turned off if it had none.
undo_login() {
	local greetd="$greetd_config" keep folder ours=
	if turned_on greetd && systemctl is-enabled --quiet greetd; then sudo systemctl disable greetd; echo "  The login screen is off."; fi
	# In this order, so that greetd never starts with settings that are gone, wherever this is cut off.
	if [[ ! -e $greetd ]]; then
		# An earlier "remove" was cut off here.
		if [[ -e $greetd.before || -d /usr/share/watari/island ]]; then ours=1; fi
	elif our_greetd; then ours=1
	elif grep -q share/watari/island "$greetd"; then
		# It starts our login screen, which is being removed. If greetd kept this file, nobody could log in.
		keep="$greetd.yours-$(date +%Y%m%d-%H%M%S)"
		sudo cp -p "$greetd" "$keep"
		echo "  $greetd was changed since, and is kept in $keep"
		ours=1
	fi
	if [[ -n $ours && -e $greetd.before ]]; then sudo mv -f "$greetd.before" "$greetd"; echo "  $greetd is your old one again"
	elif [[ -n $ours ]]; then
		if systemctl is-enabled --quiet greetd; then
			sudo systemctl disable greetd
			echo "  greetd has no settings any more and was turned off: log in on a text console."
		fi
		if [[ -e $greetd ]]; then sudo rm "$greetd"; echo "  $greetd"; fi
	fi
	undo_placed "/usr/local/share/fonts/watari/*"
	undo_versions /usr/share/watari/island
	if [[ -d /usr/share/watari ]]; then sudo rm -rf /usr/share/watari/island.{new,old}; fi
	if [[ -f /usr/share/watari/island/greeter.qml ]]; then sudo rm -rf /usr/share/watari/island; echo "  /usr/share/watari/island"; fi
	if [[ -d /var/cache/island-greeter ]]; then sudo rm -f /var/cache/island-greeter/last.json; fi
	if [[ -d /var/cache/island-login ]]; then sudo rm -f /var/cache/island-login/{picture,island.json,xw/theme}; sudo rm -rf /var/cache/island-login/icons/default; fi
	for folder in /usr/share/watari /var/cache/island-greeter /var/cache/island-login/{xw,icons} /var/cache/island-login /usr/local/share/fonts/watari/{nunito,bagelfatone,mochiypopone,mplusrounded1c,}; do
		if [[ -d $folder ]]; then sudo rmdir "$folder" 2>/dev/null || echo "  $folder has files that are not ours, and stays."; fi
	done
	sudo fc-cache
}
# The two-in-one keys. If keyd was on before our setup, it goes on without our settings.
undo_keys() {
	if turned_on keyd && systemctl is-enabled --quiet keyd; then sudo systemctl disable --now keyd; echo "  The two-in-one keys are off."; fi
	undo_placed /etc/keyd/default.conf
	if merged; then echo "  /etc/keyd/default.conf is yours, with our keys in it, and stays."; fi
	if systemctl is-active --quiet keyd; then sudo systemctl restart keyd; fi
}
# Removes what was installed into the system.
remove_system() {
	local file
	echo "In the system, removed unless it says otherwise:"
	undo_login
	undo_keys
	undo_placed
	if [[ -d $versions ]]; then sudo rm -rf "${versions:?}"; echo "  $versions"; fi
	if [[ -d /usr/local/lib/watari ]]; then sudo rmdir /usr/local/lib/watari 2>/dev/null || echo "  /usr/local/lib/watari has files that are not ours, and stays."; fi
	# Older setups kept no record.
	for file in /usr/local/bin/{watari,utakata} /usr/local/share/wayland-sessions/watari.desktop /usr/local/share/applications/utakata.desktop; do
		if [[ -e $file && $changed != *" $file "* ]]; then echo "  $file is not in the setup's records, and stays."; fi
	done
	if [[ $(pacman -Qq minato 2>/dev/null) == minato ]]; then sudo pacman -R --noconfirm minato; fi
}

# left WHAT FILE...: prints the command that deletes those that exist.
left() {
	local file there=()
	for file in "${@:2}"; do if [[ -e $file ]]; then there+=("$file"); fi; done
	if ((${#there[@]})); then tell "$1"; printf '  rm -r'; printf ' "%s"' "${there[@]}"; echo; fi
}

step_remove() {
	local packages=() own=() on=()
	local cache="${XDG_CACHE_HOME:-$HOME/.cache}" config="${XDG_CONFIG_HOME:-$HOME/.config}" data="${XDG_DATA_HOME:-$HOME/.local/share}" state="${XDG_STATE_HOME:-$HOME/.local/state}" history errors
	# Until the yes there is nothing to go on with.
	working=
	say "Uninstalling Kazahana"
	if pgrep -u "$UID" -x watari >/dev/null; then
		tell "You are using it right now. Log out, log in on a text console (Ctrl+Alt+F2), and run this again there."
		return 1
	fi
	command -v stow >/dev/null || { tell "stow, which removes the links in your home, is not installed: sudo pacman -S stow"; return 1; }
	cat <<-TEXT
		This will
		  - turn off the login screen and the two-in-one keys, if this setup turned
		    them on, and restore greetd's old settings
		  - remove the links in your home that lead into $here
		  - remove the fonts, themes, pointers and the xmonad that it put into your
		    home, and restore GTK's old fonts and theme
		  - put back your own files that it had moved aside
		  - remove what it put into /usr/local, /etc/keyd, /usr/share/watari and /var/cache
		  - remove the package minato
		Files that were changed stay, and are named. Your clipboard history, notes and
		own settings, all other packages and this folder stay too. The commands to
		remove those come at the end.

	TEXT
	agree "Go on?" || { echo "Nothing was changed."; return 0; }
	may_sudo || return 1
	working=1
	if [[ -f $records/packages ]]; then mapfile -t packages <"$records/packages"; fi
	if turned_on bluetooth; then on+=(bluetooth); fi
	remove_home
	remove_system

	# "--modified", because a change to a linked config in the home is a change in here.
	mapfile -t own < <(git -C "$here" ls-files --modified 2>/dev/null
		git -C "$here" ls-files --others --exclude-standard 2>/dev/null
		git -C "$here" ls-files --others --ignored --exclude-standard -- '*/own.*' '*/own' '*/fish_variables' 2>/dev/null)
	say "Kazahana is uninstalled. What stays"
	if ((${#own[@]})); then
		tell "These files in this folder are your own, or were changed. Copy out what you want to keep before you delete it:"
		printf '  %s\n' "${own[@]:0:15}"
		if ((${#own[@]} > 15)); then echo "  and $((${#own[@]} - 15)) more. To see them all: git -C \"$here\" status"; fi
	fi
	echo "This folder, and what was built in it:"
	echo "  rm -rf \"$here\""
	# cliphist's settings may name another place.
	history="$({ cliphist version 2>&1 || true; } | sed -n 's/^db-path[[:space:]]*//p')"
	left "Your clipboard history, which may contain passwords you copied:" "${history:-$cache/cliphist/db}" "$state/watari/copied-from"
	# What the last build of xmonad said. The folder is named only if there is nothing else in it.
	errors="$data/xmonad"
	if [[ $(ls -A "$errors" 2>/dev/null) != xmonad.errors ]]; then errors+=/xmonad.errors; fi
	left "What the desktop remembered, its logs and its cache:" "$state"/{xw,watari,utakata,rokoku,island.json,island.log,weather.json,xmonad.log} \
		"$state"/{bridge,in-front,copied-text,copied-pictures,screens,scratchpad,idle}.log "$cache"/{watari,wallpaper,xw,xmonad} "$data/xw" "$errors"
	left "Your notes and your own settings. Keep them if you like:" "$data/utakata" "$config"/{utakata,watari}
	left "Compilers and libraries from the builds. Haskell's take a few GB. Other things you build may use them too:" "$cache"/{xmonad-wayland,zig} "$HOME/.stack" "${CARGO_HOME:-$HOME/.cargo}/registry"
	if command -v rex >/dev/null || [[ -x $HOME/.local/bin/rex ]]; then tell "Rex came with its makers' own installer, and is not removed here."; fi
	# Without these two you may not be able to log in, or have no network.
	if [[ " ${packages[*]} " == *" fish "* ]] && grep -q '/fish$' /etc/passwd; then
		tell "The package fish stays: it is the login shell of a user here, who could not log in without it."
		mapfile -t packages < <(printf '%s\n' "${packages[@]}" | grep -vx fish)
	fi
	if [[ " ${packages[*]} " == *" networkmanager "* ]] && systemctl is-active --quiet NetworkManager; then
		echo "The package networkmanager stays: your network runs on it."
		mapfile -t packages < <(printf '%s\n' "${packages[@]}" | grep -vx networkmanager)
	fi
	if ((${#packages[@]})); then
		echo "These packages were installed with it. Leave out the ones you use:"
		echo "  sudo pacman -Rsu ${packages[*]}"
	else
		tell "There is no record of the packages it installed. /var/log/pacman.log lists them by date."
	fi
	if ((${#on[@]})); then echo "Bluetooth stays on. To turn it off: sudo systemctl disable bluetooth"; fi
	# Last, so that after an interrupted run the next one still has the records.
	rm -f "$folders_before"
	sudo rm -f "$records"/{placed,turned-on,packages,before}
	rm -rf "${work:?}"
	if [[ -d $records ]]; then sudo rmdir "$records" 2>/dev/null || echo "$records has files that are not ours, and stays."; fi
	tell "Start the machine again now. You then log in on a text console, unless another login screen is on."
}
