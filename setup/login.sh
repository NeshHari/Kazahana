# The steps "login" and "vmware": the login screen, which greetd starts before anybody's home can be read, and the
# library without which it and Hyprland stay black in VMware.

# The login screen's own copy of the island: its user cannot read your home.
# Without the lists that Watari writes into yours (watari/src/compiled.rs): they lead into your home.
login_copy() {
	$1 cp -rL "$here/quickshell/.config/quickshell/island" "$2" && $1 find "$2" -name qmldir -exec grep -q "^prefer /" {} \; -delete
}
login_island() {
	local island=/usr/share/watari/island version
	if [[ -n $into_folder ]]; then
		mkdir -p "$into_folder${island%/*}"
		login_copy "" "$into_folder$island"
		return
	fi
	sudo mkdir -p /usr/share/watari
	version="$(version_with "$island")"
	island="$version$island"
	# From a run that was cut off between the two renames below.
	if [[ ! -e $island && -d $island.old ]]; then sudo mv -T "$island.old" "$island"; fi
	sudo rm -rf "$island".{new,old}
	# Copied whole before the old one goes: with half a copy, after a full disk, nobody could log in.
	if ! login_copy sudo "$island.new"; then
		sudo rm -rf "$island.new"
		echo "Could not write the login screen's files. The old ones were not changed."
		return 1
	fi
	sudo chmod -R a+rX /usr/share/watari "$island.new"
	# On the disk before it is used, or after a power cut its files could be empty.
	sudo sync -f "$island.new"
	if [[ ! -e $island && ! -L $island ]]; then sudo mv -T "$island.new" "$island"
	# The two change places in one step, so that there is always one. Not every disk can do that.
	elif ! sudo mv --exchange -T "$island.new" "$island" 2>/dev/null; then
		sudo mv -T "$island" "$island.old"
		sudo mv -T "$island.new" "$island"
	fi
	sudo rm -rf "$island".{new,old}
	if [[ -n $version ]]; then lead "${island#"$version"}"; fi
	sudo rm -f /usr/share/watari/login.png # an older login's picture
	# Here the island writes which wallpaper and theme the login shows. Only you can write there, and only
	# the login screen can read it.
	sudo install -d -o "$(id -un)" -g greeter -m 2750 /var/cache/island-login
	login_fonts
}

# The themes' fonts for the login screen. The step "fonts" puts them into a home, which the login screen's
# user cannot read.
login_fonts() {
	local from="${XDG_DATA_HOME:-$HOME/.local/share}/fonts/ukiyo" into=/usr/local/share/fonts/watari family file
	for family in nunito bagelfatone mochiypopone mplusrounded1c; do
		# Until the step "fonts" has run, the login screen falls back to another font.
		[[ -d $from/$family ]] || return 0
	done
	for file in "$from"/{nunito,bagelfatone,mochiypopone,mplusrounded1c}/*.*; do
		# In an empty folder the pattern matches nothing, and bash leaves it as it is.
		if [[ -f $file ]]; then place 644 "$file" "$into/${file#"$from"/}"; fi
	done
	[[ -n $into_folder ]] || sudo fc-cache "$into"
}

vmware_library=/usr/local/lib/watari/vmware.so

before_vmware() {
	wants gcc
	local built
	built="$(mktemp)"
	quiet gcc -shared -fPIC -O2 -Wall -o "$built" "$here/vmware/vmware.c"
	place 755 "$built" "$vmware_library"
	rm "$built"
	# The step "login" puts the library into greetd's settings. If that already ran, it is done here.
	local file=/etc/greetd/config.toml with
	if [[ ! -e $file ]] || ! grep -q "share/watari/island" "$file" || grep -qF "$vmware_library" "$file"; then return 0; fi
	if [[ " ${KAZAHANA_STEPS:-} " == *" login "* ]] || other_login; then return 0; fi
	if ! our_greetd; then
		echo "$file has changes of your own, so it was left alone. The login screen stays black until you write this before \"cage\" in it:"
		echo "  env LD_PRELOAD=$vmware_library"
		return 1
	fi
	check_greeter || return 1
	with="$(mktemp)"
	sed "s| cage | env LD_PRELOAD=$vmware_library cage |" "$file" >"$with"
	place 644 "$with" "$file"
	rm "$with"
	echo "The login screen uses it from the next start on."
}

# Whether greetd's settings are ours, of this or an older version, and unchanged.
our_greetd() {
	local file=/etc/greetd/config.toml plain is=1
	if placed "$file"; then return; fi
	plain="$(mktemp)"
	sed "s|env LD_PRELOAD=$vmware_library ||" "$file" >"$plain"
	if ours "$plain" watari/greetd.toml; then is=0; fi
	rm "$plain"
	return $is
}

before_login() {
	command -v watari >/dev/null || { echo "Run the step \"watari\" first."; return 1; }
	aside watari help keyboard >/dev/null 2>&1 || { echo "The installed watari is too old. Run the step \"watari\" first."; return 1; }
	if other_login; then return 0; fi
	# Without any one of these the login screen would show nothing.
	wants greetd cage qs
	check_greeter || return 1
	login_island
	sudo install -d -o greeter -g greeter /var/cache/island-greeter
	local config now=/etc/greetd/config.toml keep other
	config="$(mktemp)"
	cp "$here/watari/greetd.toml" "$config"
	if [[ -e $vmware_library ]]; then sed -i "s| cage | env LD_PRELOAD=$vmware_library cage |" "$config"; fi
	# Automatic login stays as it is.
	if [[ -e $now ]] && grep -q '^\[initial_session\]' "$now"; then
		{ echo; awk '/^\[/ { on = /^\[initial_session\]/ } on' "$now"; } >>"$config"
		echo "You are still logged in without a password at the start, as before: [initial_session] in $now"
	fi
	if [[ -e $now ]] && ! cmp -s "$config" "$now" && ! our_greetd; then
		# The first copy is the original. Later ones are our file with changes in it.
		keep="$now.before" other="What was in $now is kept in $now.before. \"$me remove\" puts it back."
		if [[ -e $keep ]]; then
			keep="$now.yours-$(date +%Y%m%d-%H%M%S)"
			other="$now had changes of your own. They are kept in $keep"
		fi
		# Whole or not at all: "remove" puts it back.
		if ! { sudo cp "$now" "$keep.new" && sudo sync "$keep.new" && sudo mv -f "$keep.new" "$keep"; }; then
			sudo rm -f "$keep.new"
			echo "Could not keep a copy of $now, so it was not changed."
			return 1
		fi
		tell "$other"
	fi
	place 644 "$config" "$now"
	rm "$config"
	turn_on greetd || { echo "greetd could not be turned on."; return 1; }
	echo "If the login screen does not let you in after the next start, press Ctrl+Alt+F2, log in there and run:"
	echo "  sudo systemctl disable greetd"
}

check_greeter() {
	quickshell_starts || { echo "Quickshell does not start, so greetd's settings were left alone. Run \"watari doctor\"."; return 1; }
}

# The enabled login screen owns this link. ly has none: it is started for a console, as in ly@tty2.
other_login() {
	local other one
	other="$(readlink /etc/systemd/system/display-manager.service || true)"
	other="${other##*/}"
	if [[ -z $other ]]; then
		for one in /etc/systemd/system/*.wants/ly@*.service; do if [[ -L $one ]]; then other="${one##*/}"; fi; done
	fi
	if [[ -n $other && $other != greetd.service ]]; then
		echo "Another login screen is in use, ${other%.service}, and stays. Look for Kazahana among its desktops."
		if [[ $other == @(lightdm|ly)[.@]* ]]; then
			echo "It only looks in /usr/share, so first:"
			echo "  sudo ln -s /usr/local/share/wayland-sessions/watari.desktop /usr/share/wayland-sessions/"
		fi
		echo "To use this one instead:"
		echo "  sudo systemctl disable ${other%.service} && $me login"
		return 0
	fi
	return 1
}
