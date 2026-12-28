pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import "shelf.mjs" as Said

// Records the screen: all of it, a window, or a part. The shelf asks which (shelf/Question.qml),
// RecordFrame lets you choose a part and counts down, and `watari record` writes the film and makes
// sure that it can always be played.
Singleton {
	id: root
	property bool on: false
	// When it began, in milliseconds.
	property double since: 0
	// "" idle, "choose" choosing a part, "count" the countdown, "starting" and "saving" waiting for
	// Watari, "on" recording.
	property string step: ""
	// The shelf is asking what to record.
	property bool asking: false

	// The last choice is offered again.
	readonly property var kinds: ["screen", "window", "part"]
	readonly property var sounds: ["none", "computer", "microphone"]
	readonly property string kind: kinds.includes(Memory.data.recordKind) ? Memory.data.recordKind : "screen"
	readonly property string sound: sounds.includes(Memory.data.recordSound) ? Memory.data.recordSound : "none"
	function choose(what: string) { Memory.put("recordKind", what); }
	function hear(what: string) { Memory.put("recordSound", what); }

	// Which screen, and which part of it, in the desktop's own units: { x, y, w, h }.
	property var screen: null
	property var area: null
	readonly property bool whole: kind === "screen"
	readonly property var window: {
		const mine = Desk.here, w = Desk.ws[mine?.ws]?.wins.find(w => w.focus) ?? null;
		return Said.within(w, mine);
	}

	// The record key: the first press asks, the second begins. During the countdown it cancels,
	// and while recording it stops.
	function toggle() {
		if (on) stop();
		else if (step === "count" || step === "choose") cancel();
		else if (step === "starting") drop();
		else if (step !== "") return;
		else if (asking && Desk.panel === "shelf") begin();
		else start();
	}
	function start() { if (on || step) return; asking = true; if (Desk.panel !== "shelf") Desk.panel = "shelf"; }
	function begin() {
		if (on || step) return;
		if (kind === "window" && !window) return;
		screen = Quickshell.screens.find(s => Desk.isHere(s)) ?? Quickshell.screens[0];
		const all = { x: screen.x, y: screen.y, w: screen.width, h: screen.height };
		area = kind === "screen" ? all : kind === "window" ? window : remembered();
		step = kind === "part" ? "choose" : "count";
		asking = false;
		// Off and on: a new frame, even if one is still open.
		framed = false; framed = true;
		Desk.close();
	}
	// The part of last time if it fits this screen, otherwise one in the middle.
	function remembered(): var {
		const p = Memory.data.recordPart, s = screen;
		if (p && p.screen === s.name && p.x + p.w <= s.width && p.y + p.h <= s.height)
			return { x: s.x + p.x, y: s.y + p.y, w: p.w, h: p.h };
		const w = Math.round(s.width * 0.3) * 2, h = Math.round(s.height * 0.3) * 2;
		return { x: s.x + Math.round((s.width - w) / 2), y: s.y + Math.round((s.height - h) / 2), w: w, h: h };
	}
	// The part while it is being chosen, from the corner of its screen.
	function take(p: var) { area = { x: screen.x + p.x, y: screen.y + p.y, w: p.width, h: p.height }; }
	function count() {
		Memory.put("recordPart", { screen: screen.name, x: area.x - screen.x, y: area.y - screen.y, w: area.w, h: area.h });
		step = "count";
	}
	function cancel() { if (step === "choose" || step === "count") { step = ""; area = null; } }
	function go() {
		if (step !== "count") return;
		if (!screen) { cancel(); return; }
		step = "starting";
		film.problem = ""; film.saved = null; film.off = false;
		film.command = [
			"watari", "record", ...(whole ? ["screen", screen.name] : ["part", area.x + "," + area.y + " " + area.w + "x" + area.h]), sound
		];
		if (!whole) rim = area;
	}
	// The frame has faded out. Wait a moment longer, so that none of it is in the film.
	function away() {
		if (step === "choose" || step === "count") return;
		framed = false;
		if (step === "starting" && !film.running) clear.restart();
	}
	Timer { id: clear; interval: 60; onTriggered: film.running = true }
	// Cancelled after the countdown, before the first picture.
	function drop() {
		if (film.running) { step = "saving"; film.off = true; film.write("drop\n"); }
		else { clear.stop(); step = ""; area = null; }
	}
	function stop() { if (!on) return; on = false; step = "saving"; film.write("stop\n"); }

	Connections { target: Desk; function onPanelChanged() { if (Desk.panel !== "shelf") root.asking = false; } }

	Process {
		id: film
		property string problem: ""
		property var saved: null
		property bool off: false
		stdinEnabled: true
		stdout: SplitParser {
			onRead: line => {
				let d;
				try { d = JSON.parse(line); } catch (e) { console.warn("record", e); return; }
				if (d.on) { if (root.step !== "starting") return; root.since = d.since; root.on = true; root.step = "on"; }
				else if (d.saved) film.saved = d;
			}
		}
		stderr: SplitParser { onRead: line => film.problem = line.replace(/^watari: /, "") }
		onExited: {
			const part = root.area, on = root.screen;
			root.on = false; root.step = ""; root.area = null;
			if (off) return;
			const path = saved?.saved ?? "";
			const film = saved,
				word = () => tell.createObject(
					root,
					{
						app: "Recorder", title: "Recording saved", body: Said.length(film.seconds) + " long, " + Said.size(film.size),
						icon: film.picture || "video-x-generic", actions: [["show", "Show it"], ["play", "Play it"]]
					}
				)
				.chosen.connect(what => root.answered(what, path));
			if (saved) root.leave(on, part, word);
			else tell.createObject(
				root, { app: "Recorder", title: Said.unsaved(problem), body: problem || "It ended by itself.", icon: "dialog-error" }
			);
		}
	}
	// A picture of what was recorded flies into the island, as a screenshot does. The notice only
	// comes after that picture is taken, or it would be in it.
	function leave(on: var, part: var, word: var) {
		if (last.running || !on || !part) { word(); return; }
		last.on = on; last.part = part; last.word = word; last.to = Desk.runtime + "/shot-film-" + Date.now() + ".ppm";
		last.command = ["sh", "-c", 'umask 077; exec grim -t ppm -o "$1" "$2"', "film", on.name, last.to];
		last.running = true;
	}
	Process {
		id: last
		property var on
		property var part
		property string to
		property var word
		onExited: code => {
			word();
			const path = to, gone = () => Quickshell.execDetached(["rm", "-f", "--", path]);
			if (code) { gone(); return; }
			Sounds.play("take");
			Shots.fly(on, path, Qt.rect(part.x - on.x, part.y - on.y, part.w, part.h), Qt.rect(on.x, on.y, on.width, on.height), gone);
		}
	}
	function answered(what: string, path: string) {
		if (what === "play") Desk.start(["xdg-open", path]);
		else if (what === "show") Kept.show(path);
	}
	Component { id: tell; Tell { } }
	// Loads the shelf at the start along with the recorder, so that it is filled when it opens.
	readonly property var shelf: Kept
	// Finishes a film that was still being recorded when the machine went off.
	Component.onCompleted: Quickshell.execDetached(["watari", "record", "mend"])

	LazyLoader {
		active: root.framed
		RecordFrame { screen: root.screen }
	}
	// True until the frame has faded out.
	property bool framed: false
	// The part that has a red line round it while it is recorded, until the line has faded out.
	property var rim: null
	LazyLoader {
		active: root.rim !== null
		RecordEdge { screen: root.screen; area: root.rim; on: root.on || root.step === "starting"; onOver: root.rim = null }
	}

	// For the check: qs ipc -c island call recorder state
	IpcHandler {
		target: "recorder"
		function state(): string {
			return JSON.stringify({
				on: root.on, step: root.step, asking: root.asking, kind: root.kind, sound: root.sound, since: root.since,
				area: root.area ? [root.area.x, root.area.y, root.area.w, root.area.h] : [] });
		}
	}
}
