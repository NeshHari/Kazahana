#!/usr/bin/env bash

if [[ $1 == "--kitty" ]]; then
	cd
	kitty
fi

if [[ $1 == "--spotify" ]]; then
	~/.config/polybar/scripts/poly_spoti.sh
fi

if [[ $1 == "--git" ]]; then
	xdg-open "https://github.com/NeshHari/XMonad/tree/x11"
fi

if [[ $1 == "--files" ]]; then
	thunar
fi

if [[ $1 == "--discord" ]]; then
	discord
fi

if [[ $1 == "--browser" ]]; then
	firefox
fi
