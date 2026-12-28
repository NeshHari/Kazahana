#!/usr/bin/env bash
# Opens Uneri, the visualiser, or closes it if it is open.
# The window is ~/.config/quickshell/island/uneri.qml.
uneri="$HOME/.config/quickshell/island/uneri.qml"
qs -p "$uneri" kill >/dev/null 2>&1 || exec qs -n -p "$uneri"
