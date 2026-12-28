pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick
import "sounds.mjs" as Turns

// Little sounds, very soft: for moving through a list, a button, a switch, a panel, a workspace, a
// bubble that bursts, a splash of colour, a notice. All are notes of one scale, so that quick steps
// make a small tune: down a list a little lower, up a little higher. This says when something is heard.
// The engine is Suikin (suikin/README.md): "watari sounds" computes each one as it is heard, and leaves
// some out if many come at once. Up to 60 % they are for a quiet room, at 100 % they are heard beside music. Typing, hovering and the lock are silent.
//
//   Sounds.play("press", it)  one of KINDS in sounds.mjs. From the side where the item is, if one is
//                             given, or where x in it is
//   Sounds.choose("dew")      "dew", "drop", "cream" or "off", and plays one. "" is the next
//   Sounds.loud(0.5)          how loud, 0 to 1
//
// Kept in island.json as `sounds` and `soundsVolume`. `soundsScale`, such as "D E G A", gives them other notes than C D E G A, to go with a
// piece of music.
Singleton {
	id: root

	readonly property var sets: ["dew", "drop", "cream", "off"]
	readonly property string set: sets.includes(Memory.data.sounds) ? Memory.data.sounds : "dew"
	readonly property real volume: {
		const v = Number(Memory.data.soundsVolume ?? 0.6);
		return isNaN(v) ? 0.6 : Math.max(0, Math.min(1, v));
	}
	// Why nothing is heard just now, in words, or "".
	readonly property string barred: Idle.away ? "wait behind the lock" : !Audio.sink ? "wait for a speaker"
		: Audio.muted ? "wait, the sound is muted"
		: Recorder.step !== "" && Recorder.step !== "choose" && Recorder.sound !== "none" ? "wait for the end of the recording" : ""
	readonly property string waits: set === "off" ? "" : barred || (Notices.quiet ? "wait, do not disturb is on" : "")

	function choose(word: string) {
		const to = Turns.chosen(word, set, sets);
		if (to.set) Memory.put("sounds", to.set);
		if (to.volume !== undefined) Memory.put("soundsVolume", to.volume);
		if (!to.set && to.volume === undefined) return;
		Desk.shout("Sounds " + (set === "off" ? "off" : waits || (to.set ?? Math.round(volume * 100) + "%")));
		// Asked for, so it plays through "do not disturb" as well.
		now.asked = true; play("on");
	}
	function loud(v: real) { choose(String(Math.round(v * 100))); }

	// What happens in the same moment makes one sound, at the end of it.
	function play(kind: string, from = null, x = undefined) {
		if (kind === "press") now.hand = Date.now();
		if (!now.kind) { Qt.callLater(root.sound); now.side = 0; }
		now.kind = Turns.stronger(now.kind, kind);
		if (from)
			now.side = typeof from === "number" ? from : Turns.side(from.mapToItem(null, x ?? from.width / 2, 0).x, from.Window.width);
		if (kind === "press") now.spot = now.side;
	}
	function sound() {
		const kind = now.kind, asked = now.asked;
		now.kind = ""; now.asked = false;
		if (set === "off" || volume === 0 || barred || waits && !asked || !kind) return;
		// It was the same accent again, so there is no splash.
		if (kind === "splash" && !Theme.held) return;
		const word = kind === "move" ? (now.by < 0 ? "down" : "up") : kind === "space" ? (now.on ? "next" : "previous") : kind;
		player.write(set + "/" + word + " " + volume.toFixed(3) + " " + now.side.toFixed(2) + "\n");
	}
	// The engine says what was heard: "KIND SOUND SHARE SIDE".
	function heard(line: string) {
		const [kind, tone, loud, side] = line.split(" ");
		now.past = [...now.past.slice(-19), { kind: kind, tone: tone, at: Date.now(), loud: Number(loud), side: Number(side) }];
		now.count++;
	}
	readonly property string scale: Memory.data.soundsScale ?? "C D E G A"
	onScaleChanged: tune()
	function tune() { if (player.running) player.write("scale " + scale + "\n"); }
	// The pointer is near a button: open the stream, so that the first press is heard at once.
	function ready() {
		if (waits || set === "off" || Date.now() - now.near < 1000) return;
		now.near = Date.now(); player.write("ready\n");
	}

	// --- Called where it happens.
	// A switch changed. Only if it was just done by hand: Wi-Fi may also turn on by itself. After a
	// click it sounds from where that was.
	function turned(on: bool) {
		if (Date.now() - Math.max(now.hand, now.key) < 500) play(on ? "on" : "off", now.hand > now.key ? now.spot : 0);
	}
	// Something on a list was ticked off or opened again by hand; `left` are still open.
	function ticked(on: bool, left: int) { play(!on ? "off" : left ? "on" : "done"); }
	// A slider was moved to one of its ends.
	function held() { now.hand = Date.now(); }
	function reached(value: real, most: real) {
		if ((value <= 0.0005 || value >= most - 0.0005) && Date.now() - Math.max(now.hand, now.way) < 300) play("release");
	}
	// The highlight moved: heard only if a key moved it.
	function moved(to: Item) { if (Date.now() - now.way < 150) play("move", to); }
	// `to` has the focus now. Each key passes through `ear` first and goes on unchanged.
	// Not for the window's contentItem, which has the focus when nothing else does: it outlives a
	// reload of the island and would forward the next key to a deleted item, which is a crash.
	function listen(to: Item) {
		now.writes = to?.cursorPosition !== undefined;
		if (to && to !== to.Window.contentItem && !to.Keys.forwardTo.length) to.Keys.forwardTo = [ear];
	}
	Item {
		id: ear
		Keys.onPressed: e => {
			e.accepted = false;
			now.key = Date.now();
			if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) now.enter = now.key;
			const up = [Qt.Key_Up, Qt.Key_Right, Qt.Key_PageUp, Qt.Key_Home].includes(e.key)
				|| !now.writes && [Qt.Key_K, Qt.Key_L].includes(e.key);
			const down = [Qt.Key_Down, Qt.Key_Left, Qt.Key_PageDown, Qt.Key_End].includes(e.key)
				|| !now.writes && [Qt.Key_J, Qt.Key_H].includes(e.key);
			// Tab goes to the next widget, which is heard as the panel changing.
			if (e.key === Qt.Key_Tab || e.key === Qt.Key_Backtab) now.by = e.key === Qt.Key_Tab ? 1 : -1;
			if (up || down) { now.way = now.key; now.by = up ? 1 : -1; }
		}
	}
	// A panel. If Enter was just pressed, what it closed for was chosen. The wallpapers close silently
	// when a click chose one, because its bubble is about to burst (`torn`, Strand.qml).
	property string panel: ""
	readonly property string opened: Desk.changing ? "" : Desk.panel
	onOpenedChanged: {
		const is = Turns.panel(panel, opened, Date.now() - now.enter < 300);
		panel = opened;
		if (is && !(is === "close" && Desk.over?.torn >= 0)) play(is);
	}
	// Something was moved on by hand, above 0 is up or on: a bubble in the strand of wallpapers.
	function stepped(by: int) { now.by = by; play("move"); }
	// A new accent.
	Connections { target: Theme; function onSplash() { root.play("splash"); } }
	// Another workspace on the same screen. Not while an island begins or a curtain is down. They go by
	// what they are, not by their number, which changes on niri when one before them closes.
	readonly property string place: {
		const w = Desk.ready && Desk.here ? Desk.ws[Desk.here.ws] : null;
		return w ? Desk.focus + " " + (w.id ?? w.name) : "";
	}
	onPlaceChanged: Qt.callLater(went)
	function went() {
		if (!place) return;
		const was = now.place, spaces = Desk.ws, i = Desk.here.ws;
		now.place = { place: place, screen: Desk.focus, id: spaces[i].id ?? spaces[i].name, at: i };
		if (!was || was.place === place || was.screen !== Desk.focus || Desk.covered > 0 || Desk.curtain) return;
		const left = spaces.findIndex(w => (w.id ?? w.name) === was.id);
		now.on = i > (left < 0 ? was.at - 0.5 : left); play("space", now.on ? 0.2 : -0.2);
	}
	property var waiting: []
	Connections {
		target: Notices
		function onQueueChanged() {
			const ids = Notices.queue.map(n => n?.id);
			if (ids.some(i => !root.waiting.includes(i))) root.play("notice");
			root.waiting = ids;
		}
	}

	// Changed in place: nothing binds to it.
	readonly property var now: ({
		kind: "", asked: false, side: 0, spot: 0, hand: 0, key: 0, way: 0, enter: 0, near: 0, writes: false, by: 0, on: true, place: null,
		count: 0, past: []
	})
	Process {
		id: player
		running: root.set !== "off"
		command: ["watari", "sounds"]
		stdinEnabled: true
		stdout: SplitParser { onRead: line => root.heard(line) }
		onStarted: if (Memory.data.soundsScale) root.tune()
		onExited: if (root.set !== "off") again.restart()
	}
	Timer { id: again; interval: 5000; onTriggered: player.running = Qt.binding(() => root.set !== "off") }

	// For the check, and to try one: qs ipc -c island call sounds play notice
	IpcHandler {
		target: "sounds"
		function state(): string {
			return JSON.stringify({
				set: root.set, volume: root.volume, waits: root.waits, count: root.now.count, past: root.now.past, running: player.running,
				pid: player.processId ?? 0
			});
		}
		function play(kind: string): void { root.play(kind); }
	}
}
