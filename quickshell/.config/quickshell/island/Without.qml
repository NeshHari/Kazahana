pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// What this user does without: names of parts.toml in ~/.config/watari/without, one on each line. `watari without`
// and the settings write it, or an editor. It is read before anything is loaded, and again at every change, so a part
// that is left out is never made, and goes at once if it was. Everybody asks for a part by its name: out("utakata"),
// out("widget-weather"). Widgets go through Stream.list and panels through Panels.list, which leave them out already.
Singleton {
	id: root
	readonly property string folder: (Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config") + "/watari"
	property var names: []
	// All three desktops cannot be out; Watari says so (watari/src/without.rs).
	readonly property bool every: ["xmonad", "niri", "hyprland"].every(d => names.includes(d))
	// What parts.toml says must stay.
	readonly property var musts: ["widget-shelf", "widget-control", "island", "watari"]
	function out(name: string): bool {
		return names.includes(name) && !musts.includes(name) && !(every && (name === "xmonad" || name === "niri" || name === "hyprland"));
	}
	function read(text: string) {
		const now = [...new Set(text.split("\n").map(l => l.split("#")[0].trim()).filter(l => l))];
		if (now.join("\n") !== names.join("\n")) names = now;
	}
	// Whether a key of keys/keys.toml still does something here.
	function works(key: var): bool {
		if (key.part && out(key.part)) return false;
		if (Desk.alone && (key.island === "desktops" || key.part === Desk.kind)) return false;
		const word = (key.island ?? "").split(" ")[0];
		return !word || Desk.said.includes(word) || Stream.has(Stream.named(word)) || Panels.has(word);
	}
	Watched {
		id: file
		path: root.folder + "/without"
		blockLoading: true
		Component.onCompleted: root.read(text())
		onLoaded: root.read(text())
		// Without a folder there is nothing to watch: make it, and look again.
		onLoadFailed: { root.read(""); if (!folder.done) { folder.done = true; folder.running = true; } }
	}
	Process {
		id: folder
		property bool done: false
		command: ["mkdir", "-p", root.folder]
		onExited: { file.watchChanges = false; file.watchChanges = true; file.look(); }
	}

	// For the settings: every part as Watari has it, { name, title, about, kind, out, stays, keeps, still }.
	property var parts: []
	property string wrong: ""
	function look() { if (asks.running) asks.again = true; else asks.running = true; }
	onNamesChanged: if (parts.length) look()
	Process {
		id: asks
		property bool again: false
		command: ["watari", "without", "--json"]
		stdout: StdioCollector { id: heard; waitForEnd: true }
		onExited: code => {
			if (!code) try { root.parts = JSON.parse(heard.text).parts; } catch (e) { }
			if (again) { again = false; Qt.callLater(root.look); }
		}
	}
	// What was asked for and is not done yet: { name: out }.
	property var wants: ({})
	function set(name: string, out: bool) { wants = Object.assign({}, wants, { [name]: out }); next(); }
	function next() {
		const name = Object.keys(wants)[0];
		if (!name || tells.running) return;
		tells.of = name;
		tells.to = wants[name];
		tells.command = ["watari", tells.to ? "without" : "with", name];
		tells.running = true;
	}
	Process {
		id: tells
		property string of: ""
		property bool to: false
		stderr: StdioCollector { id: told; waitForEnd: true }
		onExited: code => {
			root.wrong = code ? told.text.trim().replace(/^watari: ./, m => m.slice(-1).toUpperCase()) : "";
			// Turned again meanwhile: that is still to do.
			if (code || root.wants[of] === to) { const left = Object.assign({}, root.wants); delete left[of]; root.wants = left; }
			// The file's own word comes a moment later than the program ends.
			if (!code) root.read((to ? [...root.names, of] : root.names.filter(n => n !== of)).join("\n"));
			root.look();
			Qt.callLater(root.next);
		}
	}

	// For the check: qs ipc -c island call without state
	IpcHandler {
		target: "without"
		function state(): string {
			return JSON.stringify({
				out: root.names.filter(root.out), widgets: Stream.names, panels: Panels.names, desks: Desk.shown.map(d => d.name),
				switches: Panels.rows.some(p => p.name === "Desktops"),
				read: Object.keys(Stream.ready),
				made: Stream.view ? Array.from(Stream.view.cells).filter(c => c.item).map(c => c.name) : [],
				living: Living.enabled, utakata: Utakata.there, wrong: root.wrong });
		}
	}
}
