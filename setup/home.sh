# The step "dotfiles": the links in your home, your own files that are in their way, and GTK's settings. Also the steps
# "demo", which links more of them, and "rex". The fonts are in fonts.sh.

# may_be_ours: lists every folder that stow, this setup or Watari may make in a home, the deepest first.
may_be_ours() {
	local config="${XDG_CONFIG_HOME:-$HOME/.config}" share="${XDG_DATA_HOME:-$HOME/.local/share}" package
	{
		printf '%s\n' "$HOME/.local"{,/bin,/share,/share/applications,/share/icons,/share/icons/hicolor,/share/icons/hicolor/scalable,/share/icons/hicolor/scalable/apps} \
			"$config"{,/gtk-4.0,/qt6ct,/qt6ct/colors,/watari,/minato,/xkb,/xkb/rules,/xkb/symbols,/xkb/types} "$share"{,/themes,/icons,/fonts}
		for package in $(<"$here/stow-packages") $(<"$here/demo-packages"); do
			(cd "$here/$package" && find . -mindepth 1 -type d -not -path '*/.stack-work*' -printf '%P\n') | awk '{ print ENVIRON["HOME"] "/" $0 }'
		done
	} | LC_ALL=C sort -ru
}
folders_before="${XDG_STATE_HOME:-$HOME/.local/state}/xw-folders-before"
# Records which of them existed before, even empty ones, so that "remove" deletes only ours.
note_folders() {
	local folder state="${XDG_STATE_HOME:-$HOME/.local/state}" there=()
	[[ ! -e $folders_before ]] || return 0
	# If the desktop was already installed, it is too late to know.
	[[ ! -d $state/xw || -e $state/xw/gtk-given-back ]] || return 0
	while IFS= read -r folder; do if [[ -d $folder && ! -L $folder ]]; then there+=("$folder"); fi; done < <(may_be_ours)
	mkdir -p "$state"
	printf '%s\n' "${there[@]}" >"$folders_before.new"
	mv "$folders_before.new" "$folders_before"
}
empty_folders() {
	local folder
	while IFS= read -r folder; do
		if [[ -L $folder || ! -d $folder ]] || grep -qxF -- "$folder" "$folders_before" 2>/dev/null; then continue; fi
		rmdir -- "$folder" 2>/dev/null || true # not empty
	done < <(may_be_ours)
}

# in_way PACKAGE...: prints your own files, folders and links that are where these packages' links would go.
here_really="$(readlink -f "$here")"
in_way() {
	local package path at one
	local -A seen=()
	for package; do
		while IFS= read -r path; do
			at="$HOME"
			while [[ -n $path ]]; do
				one="${path%%/*}"; at+="/$one"
				if [[ $path == */* ]]; then path="${path#*/}"; else path=; fi
				# Each folder is looked at only once.
				if [[ -n $path && ${seen[$at]-} == go ]]; then continue; fi
				if [[ -n ${seen[$at]-} ]]; then break; fi
				seen[$at]=stop
				if [[ -L $at ]]; then
					if [[ $(readlink -m "$at") != "$here_really"/* ]]; then echo "$at"; fi
				elif [[ -d $at && -n $path ]]; then seen[$at]=go; continue
				elif [[ -e $at ]]; then echo "$at"; fi
				break
			done
		done < <(files_of "$package")
		case $package in
			# With both files there Hyprland silently ignores hyprland.conf.
			hypr) if [[ -e $HOME/.config/hypr/hyprland.conf && ! -e $HOME/.config/hypr/hyprland.lua ]]; then echo "$HOME/.config/hypr/hyprland.conf"; fi ;;
			# xmonad would use this configuration instead of ours.
			xmonad) if [[ -e $HOME/.xmonad/xmonad.hs || -e $HOME/.xmonad/build ]]; then echo "$HOME/.xmonad"; fi ;;
		esac
	done
}
# files_of PACKAGE: what stow would link.
files_of() {
	local not='(^|/)\.stow-local-ignore$'
	if [[ -f $here/$1/.stow-local-ignore ]]; then not="(^|/)($(grep -vE '^(#|$)' "$here/$1/.stow-local-ignore" | paste -sd '|'))(/|\$)"; fi
	(cd "$here/$1" && find . \( -type f -o -type l \) -not -path '*/.stack-work/*' -printf '%P\n') | grep -vE "$not" || true
}

# Your own files that were in the way, at the same places as in your home. "remove" puts them back.
put_by="${XDG_STATE_HOME:-$HOME/.local/state}/kazahana-before"
# put_aside FILE...: a file is only moved, so it stays exactly as it was.
put_aside() {
	local file to
	for file; do
		to="$put_by/${file#"$HOME"/}"
		if [[ -e $to || -L $to ]]; then to+=".later-$(date +%Y%m%d-%H%M%S)"; fi
		mkdir -p "${to%/*}"
		mv -T -- "$file" "$to"
	done
}
# bring_back FOLDER: moves what was put aside from FOLDER of your home, "" for all of it, back to where it was.
bring_back() {
	local from="$put_by${1:+/$1}" to="$HOME${1:+/$1}" one
	if [[ -d $from && ! -L $from && -d $to && ! -L $to ]]; then
		while IFS= read -r -d '' one; do bring_back "${1:+$1/}${one##*/}"; done < <(find "$from" -mindepth 1 -maxdepth 1 -print0)
		rmdir -- "$from" 2>/dev/null || true
	elif [[ ! -e $from && ! -L $from ]]; then return 0
	elif [[ -e $to || -L $to ]]; then echo "  $to is newer, so your old one stays at $from"
	else
		mkdir -p "${to%/*}"
		mv -T -- "$from" "$to"
		echo "  $to is your old one again"
	fi
}

# desktop_of PACKAGE: the desktop whose settings these are.
desktop_of() { case $1 in niri | xmonad) echo "$1" ;; hypr) echo hyprland ;; esac; }
# to_link: the names in stow-packages, but not those of a desktop you do without.
to_link() {
	local package desktop
	for package in $(<"$here/stow-packages"); do
		desktop="$(desktop_of "$package")"
		if [[ -z $desktop ]] || ! left_out "$desktop"; then echo "$package"; fi
	done
}
# link PACKAGE...: links these folders into the home folder.
link() {
	local package files agreed left=() stays=() asked=
	wants stow
	# stow makes a missing folder a link to ours, and other programs would then save their files here. So the
	# shared folders are made first.
	mkdir -p "$HOME/.config" "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/scalable/apps"
	for package; do
		files="$(in_way "$package")"
		if [[ -n $files && -s $work/aside ]] && ! grep -qvxF -f "$work/aside" <<<"$files"; then
			mapfile -t agreed <<<"$files"
			put_aside "${agreed[@]}"
			files="$(in_way "$package")"
		fi
		if [[ -z $files ]] && quiet stow --dir "$here" --target "$HOME" "$package"; then continue; fi
		if answered own stay; then stays+=("$package"); else left+=("$package"); fi
		if [[ -n $files ]]; then printf '%s is yours\n' "$files" >&2; fi
	done
	# "choose" asks only about what every setup links, not about the programs of "demo".
	if grep -qxF -- "$1" "$here/stow-packages"; then asked=1; fi
	if ((${#stays[@]})); then
		echo "Your own files stay, as you wished, so these run with your settings and not with Kazahana's: ${stays[*]}"
		if [[ -n $asked ]]; then echo "To change that: $me choose"; fi
	fi
	if ((${#left[@]})); then
		echo "Files of your own are in the way of: ${left[*]}"
		in_way "${left[@]}" | sed 's/^/  /; 12q'
		if [[ -z $asked ]]; then echo "None of them was changed. Move them aside yourself, then run this again."; return 1; fi
		echo "None of them was changed. Move them aside yourself. Or let the setup do it, and \"remove\" puts them back:"
		echo "  $me choose"
		return 1
	fi
}

# Whether bat is there and has our settings.
our_bat() { command -v bat >/dev/null && [[ $(readlink -f "$HOME/.config/bat/config") == "$here_really"/* ]]; }
before_demo() {
	local all
	bring "${demo[@]}"
	mapfile -t all <"$here/demo-packages"
	link "${all[@]}"
	# bat finds new themes only once its cache is rebuilt.
	quiet bat cache --build
}

# Records GTK's settings before we change any, one on each line, so that "remove" can restore them, and then sets how
# letters are smoothed.
# If the desktop was already installed, it is too late to know.
gtk_before() {
	local state="${XDG_STATE_HOME:-$HOME/.local/state}/xw" key value
	[[ ! -d $state || -e $state/gtk-given-back ]] || return 0
	# Written elsewhere first: the folder $state means that this is done.
	mkdir -p "${state%/*}"
	for key in "${gtk_keys[@]}"; do
		if value="$(gsettings get org.gnome.desktop.interface "$key" 2>/dev/null)"; then echo "$key $value"; fi
	done >"$state-gtk-before"
	mkdir -p "$state"
	mv "$state-gtk-before" "$state/gtk-before"
	# Watari then looks up the pointer from before again too (watari/src/pointer/yours.rs).
	rm -f "$state/gtk-given-back" "$state/pointer-yours"
	# Only this first time: what you choose later stays.
	gsettings set org.gnome.desktop.interface font-antialiasing grayscale || true
	gsettings set org.gnome.desktop.interface font-hinting slight || true
}
# Only says that your mouse pointer stays: nothing here changes it, and Watari starts with it.
own_pointer() {
	local state="${XDG_STATE_HOME:-$HOME/.local/state}/xw" name="" usual one
	# Once the desktop ran, it keeps the choice.
	[[ ! -e $state/pointer ]] || return 0
	usual="$(GSETTINGS_BACKEND=memory gsettings get org.gnome.desktop.interface cursor-theme 2>/dev/null || true)"
	if command -v gsettings >/dev/null; then name="$(gsettings get org.gnome.desktop.interface cursor-theme 2>/dev/null || true)"; fi
	if [[ $name == "$usual" ]]; then name="${XCURSOR_THEME:-}"; fi
	for one in "$HOME/.icons/default" "${XDG_DATA_HOME:-$HOME/.local/share}/icons/default"; do
		if [[ -z $name && -f $one/index.theme ]]; then name="$(sed -n '/^Inherits *= */ { s///p; q; }' "$one/index.theme")"; fi
	done
	name="${name//\'/}"
	if [[ -z $name || $name == xw-pointer* ]]; then return 0; fi
	echo "Your mouse pointer, $name, stays as it is. The desktop has four of its own: \"watari pointer drop\" sets one, \"watari pointer yours\" goes back to yours."
}
# Every GTK setting that this setup or watari changes.
gtk_keys=(font-name document-font-name monospace-font-name font-antialiasing font-hinting gtk-theme color-scheme accent-color cursor-theme cursor-size)

before_dotfiles() {
	local all
	# Watari's lists hold the whole path of this folder, which may have been moved since (watari/src/compiled.rs).
	# With an old path no new part of the island would start, the lock least of all. A running Watari writes them again.
	find "$here/quickshell/.config/quickshell/island" -name qmldir -exec grep -q "^prefer /" {} \; -delete
	mapfile -t all < <(to_link)
	link "${all[@]}"
	# Your own keys, written again for the new configs.
	if [[ -e $HOME/.config/keys/own.toml ]]; then quiet python3 "$here/keys/build" --own; fi
	# The themes may have changed, and bat reads them from a cache.
	if our_bat; then quiet bat cache --build; fi
	# The same fonts as the island and Ghostty. Each screen's scale enlarges them, so one size is right everywhere.
	if command -v gsettings >/dev/null; then
		gtk_before
		# Once a theme or a font set was chosen, watari sets these three.
		if [[ ! -e ${XDG_STATE_HOME:-$HOME/.local/state}/xw/fonts.conf ]]; then
			gsettings set org.gnome.desktop.interface font-name "Nunito 10.5 @wght=500" || true
			gsettings set org.gnome.desktop.interface document-font-name "Nunito 11 @wght=500" || true
			gsettings set org.gnome.desktop.interface monospace-font-name "JetBrainsMono Nerd Font 11" || true
		fi
	fi
	own_pointer
}

step_rex() {
	working=
	say "Installing the server of Rex"
	wants curl || return 1
	local file rex url=https://pkgs.superlogical.com/rex/install.sh
	tell "This runs the installer of Rex's makers as it is today, and that can do whatever you can. Nobody here has checked it, and there is no checksum. It does not get your sudo password and cannot ask for it. But where sudo needs no password, it can use sudo."
	echo "To read it first: $url"
	agree "Go on?" || { echo "Nothing was changed."; return 0; }
	working=1
	file="$(mktemp)"
	curl --proto '=https' -fsSL --retry 3 --connect-timeout 20 --speed-limit 1000 --speed-time 60 "$url" -o "$file" && apart "$HOME" sh "$file" || { rm -f "$file"; tell "Rex could not be fetched, or its installer failed. Look whether this machine is online, and try again."; return 1; }
	rm "$file"
	rex="$(command -v rex || true)"
	if [[ -z $rex && -x $HOME/.local/bin/rex ]]; then rex="$HOME/.local/bin/rex"; fi
	if [[ -z $rex ]]; then
		tell "The installer succeeded, but no rex is found. If it said where rex is, run it from there: rex server install"
		return 1
	fi
	apart "$HOME" "$rex" server install
}
