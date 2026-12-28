pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick
import qs.seseragi
import "shelf.mjs" as Said

// Which wallpaper is set, how it opens, and which accent it gives. The lock and Watari read the
// same file.
Singleton {
	id: root

	readonly property string fallback: Desk.home + "/wallpapers/" + Theme.walls + "/" + (Theme.about(Theme.name).wallpaper ?? "nagisa.png")
	property string current: ""
	property var choices: []
	// How many screens are still loading their picture.
	property int pending: 0
	readonly property var folders: [Desk.home + "/wallpapers", Desk.home + "/Pictures/Wallpapers"]

	function set(path: string) {
		if (path === current) return;
		way = null;
		put(path);
	}
	function put(path: string) {
		current = path;
		file.setText(path + "\n");
	}
	// The same, but the wallpaper opens out of a bubble: { screen, x, y, r }, the screen or its name,
	// and the circle in that screen's pixels. Other screens change as usual. `heart` and `close` are
	// how the bubble's Soap frames the picture; `live` is the scene in the bubble, if it is a living one.
	function open(path: string, from: var) { go(path, from, false); }
	// The way back: `path` is set again, and the current wallpaper shrinks into the bubble. Called
	// again meanwhile, it follows the bubble to its new place.
	function back(path: string, into: var) { go(path, into, true); }
	function go(path: string, bubble: var, home: bool) {
		if (path === current && !(home && way?.home && way.path === path)) return;
		const r = Number(bubble?.r), x = Number(bubble?.x), y = Number(bubble?.y);
		const screen = bubble?.screen?.name ?? bubble?.screen ?? "";
		if (!(r > 0) || !Number.isFinite(x + y) || !Quickshell.screens.some(s => s.name === screen)) { set(path); return; }
		const moved = path === current;
		way = {
			path: path, home: home, screen: screen, x: x, y: y, r: r, heart: bubble.heart, close: bubble.close, live: bubble.live ?? null
		};
		if (!moved) { if (!home) opening = 0; put(path); }
	}
	// The bubble it opens from or closes into, for this one path; null for the usual change.
	property var way: null
	onWayChanged: if (!way && !pouring) opening = 1
	property bool pouring: false
	// How far the wallpaper has opened out of its bubble: 0 is exactly the bubble's circle, 1 the
	// whole screen. It stays 0 while the picture loads, and is 0 again once it is back in the bubble.
	property real opening: 1
	// The radius it has reached, in pixels from the middle of the bubble.
	property real edge: 0
	function look() { looking = true; finder.running = true; }
	// The folders are being searched.
	property bool looking: false
	// The path in the file, which is all the lock can read.
	function written(): string { return file.text().trim(); }
	// A theme's own wallpaper translated to the current theme: the same picture in its light or dark
	// version, or else the theme's default. Only Watari changes the wallpaper with the theme; if this
	// did so too, it could overwrite one chosen at that moment.
	function paired(path: string): string { return under(path, Theme.name); }
	function under(path: string, theme: string): string {
		const own = /^(.*\/wallpapers\/)([^/]+)(\/[^/]+)$/.exec(path), walls = Theme.wallsOf(theme);
		if (!own || own[2] === walls || !Theme.known(own[2])) return path;
		const same = own[1] + walls + own[3];
		return choices.includes(same) ? same : own[1] + walls + "/" + (Theme.about(theme).wallpaper ?? "nagisa.png");
	}
	// ~/wallpapers may be a symlink, and the file may have the resolved path. The list has the
	// unresolved one, so this translates between them.
	property var real: []
	function listed(path: string): string {
		const i = folders.some(f => path.startsWith(f + "/")) ? -1 : real.findIndex(r => r && path.startsWith(r + "/"));
		return i < 0 ? path : folders[i] + path.slice(real[i].length);
	}
	onRealChanged: current = listed(current)
	Process {
		running: true
		command: ["readlink", "-m", "--", ...root.folders]
		stdout: StdioCollector { onStreamFinished: root.real = text.trim().split("\n") }
	}
	Component.onCompleted: look()
	// By the time the theme changes, Watari has written its wallpaper.
	Connections { target: Theme; function onNameChanged() { file.look(); } }

	Watched {
		id: file
		path: Memory.cache + "/wallpaper/current"
		blockLoading: true
		// `watari wallpaper next` writes this file too. A change during our own save would be
		// missed, so read it again after each save.
		property bool fresh: false
		onSaved: { if (fresh) { fresh = false; watchChanges = false; watchChanges = true; } Qt.callLater(look); }
		onLoaded: {
			const path = root.listed(text().trim()) || root.fallback;
			if (path !== root.current) { root.way = null; root.current = path; }
		}
		onLoadFailed: {
			root.current = root.fallback;
			if (first.done) { Qt.callLater(first.write); return; }
			Quickshell.execDetached(["mkdir", "-p", Memory.cache + "/wallpaper"]);
			first.start();
		}
	}
	// A file that did not exist is not watched, so look again after making the folder; Watari may
	// have written it by then. If not, write it.
	Timer {
		id: first
		property bool done: false
		interval: 200
		onTriggered: { done = true; file.look(); }
		function write() { file.fresh = true; file.setText(root.current + "\n"); }
	}

	IpcHandler {
		target: "wallpaper"
		function open(path: string, screen: string, x: real, y: real, r: real): void {
			root.open(path, { screen: screen, x: x, y: y, r: r });
		}
		function openAt(path: string, screen: string, x: real, y: real, r: real, across: real, down: real, close: real): void {
			root.open(path, { screen: screen, x: x, y: y, r: r, heart: Qt.point(across, down), close: close });
		}
		function back(path: string, screen: string, x: real, y: real, r: real): void {
			root.back(path, { screen: screen, x: x, y: y, r: r });
		}
		function state(): string {
			return JSON.stringify({
				current: root.current, opening: root.opening, edge: root.edge, pouring: root.pouring, kept: root.kept
			});
		}
		// For checks of single frames: 0.05 is slow motion.
		function slowly(speed: real): void { Water.speed = speed; }
	}
	// How many pictures all screens hold together: one each at rest.
	property int kept: 0

	// Somebody's own pictures by name, then those of the themes in the themes' order, so that night and day are side by side.
	function ordered(paths: var): var {
		const place = {}; Theme.all.forEach((t, i) => place[t.name] = i + 1);
		const at = p => p.startsWith(folders[0] + "/") ? place[p.split("/").slice(-2)[0]] ?? 0 : 0;
		return paths.map(p => [at(p), p]).sort((a, b) => a[0] - b[0] || (a[1] < b[1] ? -1 : 1)).map(x => x[1]);
	}
	Process {
		id: finder
		command: [
			"find", "-L", ...root.folders, "-maxdepth", "3", "-type", "f", "-not", "-name", ".*", "-not", "-path", "*\n*", "(", "-iname",
			"*.png", "-o", "-iname", "*.jpg", "-o", "-iname", "*.jpeg", "-o", "-iname", "*.webp", ")"
		]
		stdout: StdioCollector {
			onStreamFinished: {
				const found = root.ordered(text.trim().split("\n").filter(p => p));
				if (JSON.stringify(found) !== JSON.stringify(root.choices)) root.choices = found;
				root.looking = false;
			}
		}
	}

	// Our own wallpapers are known to be light or dark. Their colours are only needed when the accent
	// comes from the wallpaper; otherwise the picture is not read at all.
	readonly property var own: Theme.choice === "wallpaper" ? null : Living.sceneFor(current)
	onOwnChanged: if (own) { Theme.last = []; Theme.light = own.light; tell.restart(); }
	ColorQuantizer {
		source: root.current && !root.own ? Said.uri(root.current) : ""
		depth: 4
		rescaleSize: 64
		onColorsChanged: if (colors.length) { Theme.pick(colors); tell.restart(); }
	}
	// After any change of accent, the window border and every themed program get the new colour. Only
	// one update runs at a time, so going quickly through the accents ends on the last one.
	Timer { id: tell; interval: 50; onTriggered: root.say() }
	function say() { tell.stop(); Desk.send("_ISLAND_ACCENT " + Theme.goal + " " + Theme.beside); programs.follow(); }
	Process {
		id: programs
		property string told: ""
		function follow() {
			const goal = Theme.goal.toString();
			// Right after a change of theme it can still be a colour of the one before: the right one follows.
			// Under a curtain Watari has told them already, and to start a program would hold the curtain up.
			// And where another accent is on its way already, the programs wait for that one.
			if (running || Theme.covered || goal === told || !Qt.colorEqual(Theme.goal, Theme.aim) || !Theme.accents.includes(goal)) return;
			told = goal;
			command = ["watari", "theme", "accent", goal, Theme.data.name ?? Theme.name];
			running = true;
		}
		onExited: programs.follow()
	}
	// At once, so that windows and programs turn with the island and not after it.
	Connections {
		target: Theme
		function onGoalChanged() { Qt.callLater(root.say); }
		// Back to the accent of before while another was on its way: the goal stays, and the programs may lack it.
		function onAimChanged() { Qt.callLater(programs.follow); }
		function onCoveredChanged() { if (!Theme.covered) tell.restart(); }
	}
	Connections { target: Desk; function onReturned() { root.say(); } }
}
