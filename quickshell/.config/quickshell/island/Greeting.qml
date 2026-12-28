import Quickshell
import Quickshell.Io
import QtQuick

// What the login screen may know of the desktop: the wallpaper, the theme, its accent and the pointer.
// The login screen cannot read anybody's home, so they are written into a folder that "setup.sh login"
// makes. It belongs to whoever ran that, and only the login screen's user can read it. Without the
// folder, or if you cannot write to it, nothing is written.
Scope {
	id: root
	readonly property string folder: Quickshell.env("ISLAND_LOGIN") || "/var/cache/island-login"
	readonly property string own: Living.sceneFor(Wallpaper.current) ? "" : Wallpaper.current
	// The login screen has our own wallpapers, so their name is enough. Any other picture is copied.
	readonly property string says: Wallpaper.current
		? JSON.stringify({
			accent: Theme.choice === "wallpaper" ? "theme" : Theme.choice, calm: Memory.data.calm ?? false, bright: Theme.light,
			without: Desk.desks.map(d => d.name).filter(Without.out),
			wallpaper: own ? folder + "/picture" : Wallpaper.current.replace(/^.*(?=\/wallpapers\/)/, "")
		})
		: ""
	readonly property string all: [Theme.name, own, Pointers.on, Pointers.pictures, says].join("\n")
	onAllChanged: if (says && !Desk.live) soon.restart()
	// A run of changes is written once, at the end.
	Timer { id: soon; interval: 2500; onTriggered: if (!write.running) write.running = true; else restart() }
	// The pointer: an installed theme may have only the older X11 names of the shapes, hence `has`.
	Process {
		id: write
		command: ["sh", "-c", '[ -d "$1" ] && [ -w "$1" ] || exit 0; umask 027; cd "$1" && mkdir -p xw || exit 1
			if [ -n "$2" ]; then cp -- "$2" .picture && chmod 640 .picture && mv .picture picture || exit 1; else rm -f picture; fi
			has() { to=$1; shift; for from; do [ ! -s "$from" ] || { cp -L -- "$from" ".icons/default/cursors/$to"; return; }; done; }
			at=$5xw-pointer/cursors
			if [ -s "$at/default" ] || [ -s "$at/left_ptr" ]; then
				rm -rf .icons && mkdir -p .icons/default/cursors && printf "[Icon Theme]\\nName=default\\n" >.icons/default/index.theme || exit 1
				has default "$at/default" "$at/left_ptr" && has left_ptr "$at/left_ptr" "$at/default" && has pointer "$at/pointer" "$at/hand2" "$at/hand1" && has text "$at/text" "$at/xterm" || exit 1
				chmod -R u=rwX,g=rX,o= .icons && rm -rf icons && mv .icons icons || exit 1
			fi
			printf "%s\\n" "$3" >.theme && mv .theme xw/theme && printf "%s\\n" "$4" >.island && mv .island island.json', "sh", root.folder, root.own, Theme.name, root.says, Pointers.icons]
		stderr: StdioCollector {
			onStreamFinished: if (text.trim()) console.warn("the login screen's wallpaper and theme could not be saved:", text.trim())
		}
	}
}
