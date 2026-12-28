#!/usr/bin/env bash
# Author: github.com/NeshHari

aur=$(command -v paru || command -v yay) || exit 0
packages=$($aur -Qu | cut -d' ' -f1)

if [ -z "$packages" ]; then
	selected_packages=$(echo -e "Exit" | rofi -dmenu -i -markup-rows -matching fuzzy -p "No packages to update:")
else
	update_all_option="Update all"
	selected_packages=$(echo -e "$update_all_option\n${packages}" | rofi -dmenu -i -multi-select -markup-rows -matching fuzzy -p "Select packages to update:")
fi

if [ -z "${selected_packages}" ]; then
	exit 0
fi

if [[ "$selected_packages" == "close" ]]; then
	exit 0
elif [[ "$selected_packages" == *"$update_all_option"* ]]; then
	update_cmd="$aur -S $(echo ${packages})"
else
	update_cmd="$aur -S $(echo ${selected_packages})"
fi

echo "Updating packages: ${selected_packages}"
alacritty -e fish -c "${update_cmd}"
