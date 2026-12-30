pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// Coming from another desktop: what watari wrote down of the one before
// (watari/src/still.rs), and which window here is which there. The curtain lets
// each picture of a window glide to where that window is now, and the wallpaper
// knows that windows are on their way.
Singleton {
	id: root
	// The picture of the desktop before. Empty where one has just logged in.
	readonly property string picture: Quickshell.env("WATARI_LAST") ?? ""
	readonly property bool coming: picture !== ""
	// The picture opens: from now on the new desktop is seen.
	signal seen()
	// Once: the same curtain opens again with every new theme.
	property bool said: false
	function open() { if (coming && !said) { said = true; seen(); } }
	// How many windows are still seen as their pictures, on all screens (Curtain.qml).
	property int flying: 0
	// The screens its picture lies over, by name: what the island draws there is not seen yet.
	property var laid: []
	function lays(screen: ShellScreen) { if (coming && screen && !laid.includes(screen.name)) laid = [...laid, screen.name]; }
	// Its screens and the windows one could see on them, the one in front last. `bare`: there is a second picture of
	// it, from before the card with the next one's name hung there. `over`: there is none, and where the card is.
	property var before: ({ screens: [], windows: [] })
	// Quick windows are back before the island is: then nothing on the desktop changes any more.
	onBeforeChanged: Qt.callLater(match)
	// For each of those windows the one it has become, or null while it is not back.
	property var now: before.windows.map(() => null)
	// All are back, or have had their time.
	property bool over: !coming || before.windows.length === 0
	readonly property bool waiting: !over && now.some(w => w === null)

	// A slow machine in checks waits longer, as watari does (watari/src/util.rs, patience).
	readonly property real slow: Math.max(1, Number(Quickshell.env("WATARI_SLOW")) || 1)

	// Windows still push each other about: watari says when all that one can see is in its
	// place (watari/src/back.rs). Until then each picture stays where its window was.
	readonly property bool placing: coming && arriving.text().trim() !== ""
	onPlacingChanged: Qt.callLater(match)
	Watched {
		id: arriving
		path: root.coming ? root.picture.replace(/[^/]*$/, "arriving") : ""
		blockLoading: true
	}

	// How many screens have their wallpaper: from then on there is something to see
	// under the curtain.
	property int painted: 0
	readonly property bool ready: Desk.ready && painted >= Quickshell.screens.length
	onReadyChanged: if (ready) step("wallpaper")
	// The picture opens on windows that are in their places. Opened earlier it falls apart into windows that glide, each
	// with its part of whatever lay over it. So where the island is quicker than the terminals it waits for them, as they
	// come one right after the other; no other program is waited for.
	readonly property bool whole: over || !waiting || waited || Desk.ready && others()
	property bool waited: false
	function others(): bool {
		const here = Desk.windows.map(w => w.app.toLowerCase());
		return before.windows.some(b => {
			const app = b.app.toLowerCase(), i = here.indexOf(app);
			if (i >= 0) here.splice(i, 1);
			return i < 0 && !/^(com\.mitchellh\.ghostty$|quick\.commands$|desk\.)/.test(app);
		});
	}
	readonly property int back: Desk.ready ? Desk.windows.length : 0
	onBackChanged: if (next.running) next.restart()
	Timer { id: next; interval: 400 * root.slow; running: root.coming && root.ready && !root.whole; onTriggered: root.waited = true }
	Timer { interval: 1000 * root.slow; running: root.coming && root.ready && !root.whole; onTriggered: root.waited = true }
	// How the start went, for watari's timeline: words and when that was (watari/src/still.rs, told_late).
	property string steps: ""
	function step(what: string) { if (coming) steps += " " + what + " " + Date.now(); }

	// The same program, and the same title if there is one; else those of one
	// program in the order they had. What was matched once stays that.
	function match() {
		if (over || placing || !Desk.ready) return;
		const seen = Desk.screens.map(s => s.ws), all = Desk.windows.filter(w => (w.w ?? 2) > 1 && seen.includes(w.ws));
		const next = now.map(old => old ? all.find(w => w.id === old.id) ?? old : null), taken = next.filter(w => w).map(w => w.id);
		const free = app => all.filter(w => !taken.includes(w.id) && w.app.toLowerCase() === app.toLowerCase());
		for (const same of [true, false]) before.windows.forEach((b, i) => {
			if (next[i]) return;
			const w = free(b.app).find(w => !same || w.title === b.title);
			if (w) { next[i] = w; taken.push(w.id); }
		});
		if (JSON.stringify(next) !== JSON.stringify(now)) now = next;
	}
	Connections {
		target: Desk
		enabled: !root.over
		function onWsChanged() { Qt.callLater(root.match); }
		function onReadyChanged() { Qt.callLater(root.match); }
	}
	// Long enough for a slow program, and then the picture of it goes.
	Timer { interval: 4500 * root.slow; running: root.coming && root.ready && !root.over; onTriggered: root.over = true }
	// All there: once they have settled, windows move on their own again.
	Timer { interval: 900; running: root.coming && !root.over && !root.waiting && root.ready; onTriggered: root.over = true }

	FileView {
		path: root.coming ? root.picture.replace(/[^/]*$/, "last.json") : ""
		blockLoading: true
		printErrors: false
		onLoaded: { try { root.before = JSON.parse(text()); } catch (e) { console.warn("arrival", e); } }
	}
	Component.onCompleted: match()
}
