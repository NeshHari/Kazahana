# The step "packages": what comes from Arch, and what Arch has but does not fit and is therefore built here: Quickshell
# after an update of Qt, Stack, and Zig and Ghostty on ARM. Our own programs are in programs.sh.

packages=(
	# the session
	xorg-xwayland libnotify swayidle kanshi keyd
	wlopm wlr-randr
	# the other desktops, the login, and what builds watari and minato
	niri hyprland xwayland-satellite greetd cage rust
	xdg-desktop-portal-gtk xdg-desktop-portal-gnome xdg-desktop-portal-hyprland xdg-desktop-portal-wlr
	# the island: the shell, its fonts and icons, sound, battery, brightness
	quickshell qt6ct ttf-material-symbols-variable papirus-icon-theme
	pipewire-pulse pipewire-jack wireplumber upower brightnessctl gammastep
	# clipboard and screenshots
	cliphist wl-clipboard wtype grim ffmpeg curl wf-recorder poppler
	# utakata, the scratchpad, and screenshots: the words in a picture, and a part of the screen
	tesseract tesseract-data-eng slurp
	# the palette: every emoji by name
	unicode-emoji
	# what the island and scripts call
	jq xdg-utils playerctl libpulse networkmanager bluez bluez-utils psmisc procps-ng
	# ssh-keygen: `watari update` asks it who made a version
	openssh
	gtk3 dconf adw-gtk-theme python-dbus python-gobject
	# building: what makepkg wants, and xmonad
	base-devel git gcc gmp make pkgconf pango libxkbcommon libxext libxinerama libxrandr libxss
	# the terminal, its shell and prompt, finding files, and linking the configs
	ghostty fish starship fd stow
	# fonts. noto-fonts has the scripts that no other has: Arabic, Hebrew, Hindi and its relatives, Thai
	inter-font noto-fonts noto-fonts-emoji otf-font-awesome ttf-fira-code ttf-jetbrains-mono-nerd
)
# For the step "demo" alone.
demo=(
	atuin bat btop dust eza fastfetch fzf git-delta lazygit
	luciole mediainfo neovim nodejs npm nushell nwg-look ripgrep tealdeer television
	# nvim builds its parsers with it
	tree-sitter-cli
	yazi zoxide
)

# Arch Linux ARM lacks this one.
if [[ $(uname -m) == aarch64 ]]; then
	mapfile -t packages < <(printf '%s\n' "${packages[@]}" | grep -vx ghostty)
fi

# bring PACKAGE...: installs those that are missing. A package that provides another, as rustup does rust and
# hyprland-git hyprland, counts as installed: otherwise pacman would want to replace it. Always with -yu: Arch does
# not support partial updates, and an old package list names files that the servers no longer have.
bring() {
	local missing keys package said none=0 yes=()
	said="$(pacman -T "$@")" || none=$?
	# 127 means that some are missing. Anything else is an error, which pacman has printed.
	if ((none != 0 && none != 127)); then echo "pacman could not say what is installed."; return 1; fi
	mapfile -t missing < <(printf %s "$said")
	if ((${#missing[@]} == 0)); then now "all packages are there"; return; fi
	if [[ -n $into_folder ]]; then
		echo "The new version also needs these packages: ${missing[*]}"
		echo "Install them:"
		echo "  sudo pacman -Syu --needed ${missing[*]}"
		return 1
	fi
	# What was here before us is never taken away with a part.
	if [[ ! -e $records/before ]]; then
		sudo mkdir -p "$records"
		pacman -Qq | sudo tee "$records/before.new" >/dev/null
		sudo mv "$records/before.new" "$records/before"
	fi
	# The new signing keys first, as Arch advises for a machine that was not updated for a while. Otherwise pacman
	# asks about each unknown key, or stops.
	mapfile -t keys < <(pacman -Qq archlinux-keyring archlinuxarm-keyring 2>/dev/null || true)
	if ((${#keys[@]})); then quiet sudo pacman -Sy --needed --noconfirm "${keys[@]}"; fi
	# 4 is pacman's question whether a package may go that is in the way of a new one, to which --noconfirm says no.
	# It is only passed if you agreed to that at the start.
	if answered sound replace; then yes=(--ask 4); fi
	now "updating the system and installing ${#missing[@]} packages"
	quiet sudo pacman -Syu --needed --noconfirm "${yes[@]}" "${missing[@]}"
	for package in "${missing[@]}"; do note packages "$package"; done
}

# nvidia SYS: says what to do if there is an NVIDIA card without NVIDIA's own driver. SYS is /sys. The list of drivers
# is from wiki.archlinux.org/title/NVIDIA, 24 December 2026. "watari doctor" checks the same way (nvidia in doctor.rs).
nvidia() {
	local card
	for card in "$1"/bus/pci/devices/*; do
		[[ -e $card/class && $(<"$card/class") == 0x03* && $(<"$card/vendor") == 0x10de ]] || continue
		# The card has a "drm" folder only with the driver and its mode setting on.
		[[ -d $1/module/nvidia_drm && -d $card/drm ]] && continue
		cat <<-'TEXT'

			This machine has an NVIDIA graphics card, but NVIDIA's own driver is not
			running, or runs without mode setting, which every Wayland desktop needs. The
			package for your card:
			  GTX 1630 to 1660, RTX, and newer   nvidia-open  (nvidia-open-lts for the
			                                     kernel linux-lts, nvidia-open-dkms for
			                                     any other)
			  GTX 745, 750, 900 and 1000, and    nvidia-580xx-dkms, from the AUR, with the
			  most of the 800M and 900M          headers of your kernel, such as
			                                     linux-headers
			  older ones                         https://wiki.archlinux.org/title/NVIDIA
			Install it and start the machine again. The kernel's own driver, nouveau,
			should work too, but slower, and nobody has tried it with Minato on a real
			card yet.
			The setup goes on.

		TEXT
		return
	done
}

before_packages() {
	only_wanted
	if [[ -n $into_folder ]]; then
		bring "${packages[@]}"
		# What an update brought before has to be in the next one too, or it goes with the version it belongs to.
		if [[ " ${KAZAHANA_STEPS:-} " == *" xmonad "* || $(readlink /usr/local/bin/stack || true) == "$versions"/* ]]; then our_stack; fi
		return
	fi
	nvidia /sys
	bring "${packages[@]}"
	# The island finds no Bluetooth unless the service runs.
	if compgen -G '/sys/class/bluetooth/hci*' >/dev/null; then
		# It fails if somebody masked the service. That must not stop the whole setup.
		{ turn_on bluetooth && quiet sudo systemctl start bluetooth; } || echo "Bluetooth stays off. Everything else works without it."
	fi
	if ! systemctl is-active --quiet NetworkManager; then
		echo "The island shows and joins Wi-Fi through NetworkManager. It is installed but was not started, because two programs managing one network get in each other's way. To use it, turn off the one that manages yours now (often systemd-networkd or iwd), then:"
		echo "  sudo systemctl enable --now NetworkManager"
	fi
	if ! left_out xmonad; then our_stack; fi
}

# Quickshell uses private parts of Qt that change with every version, so the island may crash after an update of Qt.
# Prints "BUILT-FOR INSTALLED" if the two differ, by what Quickshell itself says.
other_qt() {
	{ aside qs --version --verbose 2>/dev/null || true; } | awk '/^ *Qt: / { sub(/\)$/, ""); if (/built against/ && $2 != $NF) print $NF " " $2 }'
}
# needs FOLDER OPTION...: installs what is missing to build the PKGBUILD in FOLDER, and lists it in "brought".
brought=()
needs() {
	local wants missing said none=0 before
	brought=()
	wants="$(cd "$1" && aside makepkg --printsrcinfo "${@:2}")"
	mapfile -t wants < <(awk -v arch="$(uname -m)" '/^pkgname/ { exit } $1 ~ "^(make)?depends(_" arch ")?$" { print $3 }' <<<"$wants")
	((${#wants[@]})) || return 0
	said="$(pacman -T "${wants[@]}")" || none=$?
	if ((none != 0 && none != 127)); then echo "pacman could not say what is installed."; return 1; fi
	[[ -n $said ]] || return 0
	mapfile -t missing <<<"$said"
	if [[ -n $into_folder ]]; then
		echo "Building it needs some packages. Install them:"
		echo "  sudo pacman -Syu --needed ${missing[*]}"
		return 1
	fi
	before="$(pacman -Qq)"
	now "installing what the build needs"
	quiet sudo pacman -S --needed --asdeps --noconfirm "${missing[@]}"
	mapfile -t brought < <(pacman -Qq | grep -vxF -f <(printf '%s\n' "$before") || true)
}
# only_for_build: the same packages go again at the end of the setup, some hundred MB that "remove" would not know of.
only_for_build() { if ((${#brought[@]})); then printf '%s\n' "${brought[@]}" >>"$work/brought"; fi; }
before_tidy() {
	local all
	# pacman removes none of them if one is gone already.
	mapfile -t all < <(pacman -Qq | grep -xF -f "$work/brought" || true)
	if ((${#all[@]} == 0)); then rm "${work:?}/brought"; return; fi
	now "removing what only the builds needed"
	# -u keeps those that something else needs by now.
	if quiet sudo pacman -Rnu --noconfirm "${all[@]}"; then rm "${work:?}/brought"
	else echo "These were only for the build and could not be removed. The next setup tries again: ${all[*]}"; fi
}

# put_in FOLDER OPTION...: installs the package that makepkg made there. pacman does not ask: you said yes to the setup.
put_in() {
	local made one there=()
	made="$(cd "$1" && aside makepkg --packagelist "${@:2}")"
	while IFS= read -r one; do if [[ -f $one ]]; then there+=("$one"); fi; done <<<"$made"
	if ((${#there[@]} == 0)); then echo "makepkg says it is done, but there is no package."; return 1; fi
	if [[ -n $into_folder ]]; then
		for one in "${there[@]}"; do bsdtar -xf "$one" -C "$into_folder" usr; done
		return
	fi
	now "installing it"
	if quiet sudo pacman -U --noconfirm "${there[@]}"; then return; fi
	echo "It was built but not installed. To install it:"
	printf '  sudo pacman -U'; printf ' "%s"' "${there[@]}"; echo
	return 1
}

# Quickshell and Ghostty are built in a folder made for that. Its name is kept here from one phase to the next.
# new_folder NAME: not in /tmp, which is in memory.
new_folder() {
	drop_folder "$1"
	into="$(mktemp -d -p /var/tmp)"
	echo "$into" >"$work/$1.folder"
}
same_folder() {
	into="$(cat "$work/$1.folder" 2>/dev/null || true)"
	[[ $into == /var/tmp/?* && -d $into ]]
}
# was_built NAME: whether an earlier setup built it but could not install it.
was_built() { same_folder "$1" && [[ -e $into/.built ]]; }
drop_folder() {
	local into name="${1:?}"
	if same_folder "$name"; then rm -rf "${into:?}"; fi
	rm -f "${work:?}/${name:?}.folder"
}
# clean_after NAME: if this phase fails, nothing of the folder stays.
clean_after() { trap 'ended=$?; if ((ended)); then drop_folder '"$1"'; fi; exit "$ended"' EXIT; }

# quickshell_source FOLDER: makes the source archive from the author's git. The author's server packs its archives
# differently since Arch recorded the checksum, so a download from there does not match. This one does, and makepkg
# checks it.
quickshell_source() {
	local v
	v="$(cd "$1" && aside makepkg --printsrcinfo | sed -n 's/^[[:space:]]*pkgver = //p')"
	now "getting the source of $v from the author's git instead. It is checked against Arch's checksum too"
	source_at https://git.outfoxxed.me/quickshell/quickshell.git "v$v" "$1/git"
	git -C "$1/git" archive --format=tar.gz --prefix=quickshell/ -o "$1/quickshell-$v.tar.gz" HEAD
}

before_quickshell() {
	local other version into
	wants qs git
	other="$(other_qt)"
	if [[ -z $other ]]; then drop_folder quickshell; now "it fits the installed Qt"; return; fi
	now "it was built for Qt ${other% *}, but ${other#* } is installed"
	if [[ $(pacman -Qq quickshell 2>/dev/null) != quickshell ]]; then
		echo "The installed Quickshell was built for another Qt than the installed one. It is not Arch's own package, so it was not replaced. Rebuild it the way you installed it."
		return 1
	fi
	if was_built quickshell; then return; fi
	clean_after quickshell
	new_folder quickshell
	# The PKGBUILD of the installed version: Arch's git tags look like this. On ARM the release may have an extra number.
	version="$(pacman -Q quickshell | sed -E 's/^[^ ]+ //; s/:/-/; s/(-[0-9]+)\..*/\1/')"
	source_at https://gitlab.archlinux.org/archlinux/packaging/packages/quickshell.git "$version" "$into"
	# Otherwise a debug package of the same size is installed with it.
	echo 'options+=(!debug)' >>"$into/PKGBUILD"
	needs "$into"
	only_for_build
}
build_quickshell() {
	local into
	same_folder quickshell || return 0
	if was_built quickshell; then return; fi
	clean_after quickshell
	apart "$into" makepkg --verifysource || quickshell_source "$into"
	apart "$into" makepkg
	: >"$into/.built"
}
after_quickshell() {
	local other into
	same_folder quickshell || return 0
	put_in "$into"
	drop_folder quickshell
	other="$(other_qt)"
	if [[ -n $other ]]; then echo "Quickshell still says it was made for Qt ${other% *}, but ${other#* } is installed."; return 1; fi
	echo "Quickshell was rebuilt for the installed Qt. The island uses it from the next login on."
}
# Whether the installed one starts at all, tried without a screen.
quickshell_starts() {
	local it said
	it="$(mktemp -d)" || return 1
	printf '%s\n' 'import QtQuick' 'import Quickshell' 'import Quickshell.Io' \
		'ShellRoot { Component.onCompleted: { console.log("it starts"); Qt.exit(0); } }' >"$it/shell.qml"
	said="$(QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software aside timeout 20 qs -p "$it/shell.qml" --no-color 2>&1 || true)"
	rm -rf "$it"
	[[ $said == *"it starts"* ]]
}

# good_stack: the folder of a Stack that is new enough for our stack.yaml, ours or yours.
good_stack() {
	local one said ours=/usr/local/bin/stack
	for one in "$into_folder$ours" "$ours" "$(command -v stack || true)"; do
		[[ -x $one ]] && said="$("$one" --numeric-version 2>/dev/null)" && [[ -n $said ]] || continue
		if [[ $(printf '%s\n' "$stack_version" "$said" | sort -V | head -n 1) == "$stack_version" ]]; then echo "${one%/*}"; return; fi
	done
	return 1
}
# The Stack project's own build, in /usr/local/bin and so beside Arch's. One that is new enough is left alone.
our_stack() {
	local into sum to=/usr/local/bin/stack
	sum="stack_sum_$(uname -m)"
	if [[ -n $into_folder && $(readlink "$to" || true) == "$versions"/* && $(good_stack || true) == "${to%/*}" ]]; then place 755 "$to" "$to"; return; fi
	if good_stack >/dev/null; then return; fi
	if [[ -e $to && ! -L $to ]] && ! placed "$to"; then
		echo "Your own Stack in ${to%/*} is $("$to" --numeric-version 2>/dev/null || echo another), and xmonad is built with $stack_version or later. Renew it, then run this again:"
		echo "  sudo $to upgrade --binary-only --local-bin-path ${to%/*}"
		return 1
	fi
	now "downloading Stack"
	into="$(mktemp -d)"
	download "https://github.com/commercialhaskell/stack/releases/download/v$stack_version/stack-$stack_version-linux-$(uname -m)-bin" "${!sum}" "$into/stack" || { rm -r "$into"; return 1; }
	place 755 "$into/stack" "$to"
	rm -r "$into"
}

# The Zig project's own build, kept in ~/.cache: the packaged one is too old for Ghostty.
arm_zig() {
	local into="${XDG_CACHE_HOME:-$HOME/.cache}/xmonad-wayland/zig-$zig_version" part
	if [[ ! -x $into/zig ]]; then
		now "downloading Zig"
		# Unpacked beside its place and then renamed, or the next run would take half of one for the whole.
		rm -rf "$into" "$into.new"
		mkdir -p "$into.new"
		part="$into.new.tar.xz"
		download "https://ziglang.org/download/$zig_version/zig-aarch64-linux-$zig_version.tar.xz" "$zig_sum" "$part" || { rm -r "$into.new"; return 1; }
		tar xf "$part" -C "$into.new" --strip-components=1 || { rm -r "$into.new" "$part"; echo "Zig could not be unpacked."; return 1; }
		rm "$part"
		mv "$into.new" "$into"
	fi
	PATH="$into:$PATH"
}

# For ARM alone, where it goes with the step "packages". Arch's own package builds there with two changes: no manual
# pages, as there is no pandoc, and no menu entry for GNOME's file manager.
before_ghostty() {
	local into wanted
	if was_built ghostty; then return; fi
	clean_after ghostty
	new_folder ghostty
	source_at https://gitlab.archlinux.org/archlinux/packaging/packages/ghostty.git "$ghostty_commit" "$into"
	echo 'options+=(!debug)' >>"$into/PKGBUILD"
	# Ghostty needs a Zig of the same 0.X, at least as new as it says. Checked here, in case only one of the two versions
	# in setup.sh was changed, because building its dependencies first takes long.
	apart "$into" makepkg --ignorearch --nobuild --noprepare --nodeps --skippgpcheck
	wanted="$(cat "$into"/src/*/build.zig.zon 2>/dev/null | sed -n 's/^ *\.minimum_zig_version *= *"\([0-9.]*\)".*/\1/p' | head -n 1 || true)"
	if [[ -n $wanted ]] && ! [[ ${wanted%.*} == "${zig_version%.*}" && ${wanted##*.} -le ${zig_version##*.} ]]; then
		echo "This Ghostty is built with Zig $wanted, but this setup brings $zig_version: ghostty_commit and zig_version in setup.sh do not match. Until that is fixed the desktop has no terminal."
		return 1
	fi
	sed -i -e '/^ *pandoc-cli$/d' -e 's/-Demit-docs/-Demit-docs=false/' -e 's/ ghostty-nautilus)$/)/' "$into/PKGBUILD"
	needs "$into" --ignorearch
	only_for_build
}
build_ghostty() {
	local into cores
	if was_built ghostty; then return; fi
	clean_after ghostty
	arm_zig
	# Zig compiles one file on each core. One of them takes 5 GB and the others up to 1.5 each, so this uses
	# only as many cores as the memory allows.
	cores="$(awk -v all="$(nproc)" '/^MemAvailable/ { n = int(1 + ($2 / 1000000 - 7) / 1.5); if (n < 1) n = 1; if (n > all) n = all; print n }' /proc/meminfo)"
	sed -i "s/zig build /taskset -c 0-$((cores - 1)) zig build /" "$into/PKGBUILD"
	now "building Ghostty"
	apart "$into" makepkg --ignorearch --skippgpcheck
	: >"$into/.built"
}
after_ghostty() {
	local into
	same_folder ghostty
	put_in "$into" --ignorearch --skippgpcheck
	drop_folder ghostty
	note packages ghostty
}
