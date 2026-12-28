#!/usr/bin/env bash
# Links the configs into your home folder. On Arch it also installs the packages
# and compiles the xmonad config. On NixOS the packages come from flake.nix.
#
#   ./setup.sh             everything
#   ./setup.sh link        only the links
#   ./setup.sh link nvim   only the links of the folders you name

set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

# Downloaded alone, without the rest of the kit: get that first
if [ ! -d xmonad/.config/xmonad ]; then
	command -v git >/dev/null || sudo pacman -Syu --needed git
	git clone -b x11 https://github.com/NeshHari/Kazahana.git ~/xmonad-kit
	exec ~/xmonad-kit/setup.sh "$@"
fi

# The rest is only linked if you name it: lf, nvim, spicetify
folders=(alacritty bat btop cava dunst eww fish glava betterlockscreen jgmenu
	kitty lazygit picom polybar rofi scripts starship wallpapers x xmonad)

repo_packages=(
	# X and xmonad
	base-devel git stow xmonad xmonad-contrib xorg-server xorg-xinit
	xorg-xmessage xorg-xmodmap xorg-xprop xorg-xrandr xorg-xset xorg-xsetroot
	# the desktop
	autorandr dunst feh graphicsmagick jgmenu libnotify libpulse picom
	playerctl polkit-gnome polybar rofi unclutter wmctrl xcape xdo xdotool xdg-utils
	# what the eww widgets call
	bluez-utils networkmanager python-dbus python-gobject python-requests
	# programs
	alacritty bat btop cava easyeffects fd firefox fish flameshot fzf kitty
	lazygit lxappearance scrot starship thunar zoxide
	# fonts
	noto-fonts otf-font-awesome ttf-fira-code ttf-jetbrains-mono-nerd
)
aur_packages=(
	beautyline betterlockscreen catppuccin-cursors-mocha
	catppuccin-gtk-theme-mocha eww glava rofi-greenclip
)

link() {
	mkdir -p ~/.config
	# stow stops, and changes nothing, if a real file is in the way
	stow --no-folding --simulate --target="$HOME" "$@" || {
		echo "Files of your own are in the way, listed above. Move them, then run this again."
		exit 1
	}
	stow --no-folding --target="$HOME" "$@"

	# glava wants its own shaders next to rc.glsl
	if [[ " $* " == *" glava "* ]] && command -v glava >/dev/null; then
		shaders=$(dirname "$(readlink -f "$(command -v glava)")")/../etc/xdg/glava
		[ -d "$shaders" ] || shaders=/etc/xdg/glava
		for name in bars circle graph radial util wave; do
			ln -sfn "$(readlink -f "$shaders")/$name" ~/.config/glava/$name
		done
	fi
}

install_packages() {
	aur=$(command -v paru || command -v yay) || {
		echo "Install paru or yay first: https://github.com/Morganamilo/paru"
		exit 1
	}
	sudo pacman -Syu --needed "${repo_packages[@]}"
	"$aur" -S --needed "${aur_packages[@]}"
}

if [ "${1-}" = link ]; then
	shift
	[ $# -gt 0 ] && folders=("$@")
	link "${folders[@]}"
elif [ -e /etc/NIXOS ]; then
	link "${folders[@]}"
elif command -v pacman >/dev/null; then
	install_packages
	link "${folders[@]}"
	xmonad --recompile
	echo "Done. Log in on a console and run: startx"
else
	echo "This knows Arch and NixOS. Elsewhere, install the packages listed in this"
	echo "script by hand, then run: ./setup.sh link"
	exit 1
fi
