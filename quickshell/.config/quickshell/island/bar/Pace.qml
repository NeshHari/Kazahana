import Quickshell
import Quickshell.Io
import QtQuick
import qs
import qs.seseragi

// ISLAND_PACE=1: measures what is seen while you page through the island: every frame the
// window showed, with where things were in it, and every panel asked for, in wall clock time.
// tests/check/pace.py does the paging and reads the result.
//   qs ipc -c island call pace begin; … end
// Also for the checks' `rest`: when the springs stand still, the last frame may not be drawn yet.
// `pace settle` requests it, and `pace settled` tells whether it was drawn. Nothing here runs
// until it is called.
Scope {
	id: root
	required property var window
	// The window under the bar, with the wallpapers' bubbles; not always there.
	property var under: null
	// Returns [the stream's place, how far the panel is out, the plate's two sides].
	required property var of
	// Returns [x, y] of the middle of each symbol in the row, in the window.
	required property var marks
	property bool on: false
	property var frames: []
	property var asked: []
	property var stands: []
	readonly property Connections drawn: Connections {
		target: root.on ? root.window : null
		// Where things are is noted when the frame is made, and the time when it is shown.
		function onAfterAnimating() { root.stands = root.of(); root.steps.push([Date.now(), root.spent(), Desk.panel]); }
		function onFrameSwapped() {
			root.frames.push([Date.now(), ...root.stands.map(x => Math.round(x * 1000) / 1000)]);
			root.moves.push(Water.moving - Water.behind);
		}
	}
	readonly property Connections wishes: Connections {
		target: root.on ? Desk : null
		function onPanelChanged() { root.asked.push([Date.now(), Desk.panel]); }
	}
	// The main thread's own processor time so far, in ms, at each step. The time on the wall would count
	// what other programs do as well.
	property var steps: []
	FileView { id: clock; path: "/proc/self/schedstat"; preload: false; blockAllReads: true; printErrors: false }
	function spent(): real { clock.reload(); return Math.round(Number(clock.text().split(" ")[0]) / 1e4) / 100; }
	// How many springs moved at each frame, and how long the key alone took, in ms.
	property var moves: []
	property int held: 0
	component Last: Connections {
		property var whose: null
		property int due: 0
		target: due > 0 ? whose : null
		// The first frame reported may have been on its way already.
		function onFrameSwapped() { if (due > 0 && --due) whose.update(); }
		function wish() { if (!whose?.visible) return; due = 2; whose.update(); }
	}
	readonly property Last bar: Last { whose: root.window }
	readonly property Last below: Last { whose: root.under }

	// Only functions in here: Quickshell warns of every property it cannot pass on.
	IpcHandler {
		target: "pace"
		function begin(): void { frames = []; asked = []; moves = []; root.steps = [[Date.now(), root.spent(), Desk.panel]]; on = true; }
		// As a key does it, timed from before anything is made for it.
		function press(name: string): void { begin(); const t = Date.now(); Desk.open(name); held = Date.now() - t; asked = [[t, name]]; }
		// The time held at the key, the first frame after it and the longest wait for a frame in the first
		// 1200 ms while something moved, all in ms; the frames in the first second; how long it moved, in ms.
		function told(): string {
			const t = asked[0][0], all = frames.map((f, i) => [f[0] - t, moves[i]]).filter(f => f[0] >= 0);
			on = false;
			let most = 0, end = 0, had = 0;
			for (const [at, n] of all) { if (at <= 1200) most = Math.max(most, at - had); had = at; if (!n) { end = at; break; } }
			return [held, all[0]?.[0] ?? -1, most, all.filter(f => f[0] <= 1000).length, end || had].join(" ");
		}
		// Behind the lock and on a dark screen nothing is drawn, so there is no frame to wait for.
		function settle(): string {
			if (Water.moving) return "moving";
			if (!Idle.away && !Idle.dark) { bar.wish(); below.wish(); }
			return "asked";
		}
		function settled(): string { return Water.moving ? "moving" : bar.due || below.due ? "no" : "yes"; }
		function end(): string {
			on = false;
			return JSON.stringify({ frames: frames, asked: asked, worked: root.steps, steps: Water.steps, moving: Water.moving });
		}
		function places(): string { return JSON.stringify(marks()); }
		function steps(): int { return Water.steps; }
		// How long it takes to make a widget, in ms, and how many things it is made of.
		function build(name: string): string {
			const c = Qt.createComponent(Stream.url(name)), rows = [];
			for (let i = 0; i < 3; i++) {
				const t = Date.now(), it = c.createObject(root.window.contentItem, { visible: false }), u = Date.now();
				let n = 0; const all = [it];
				while (all.length) { const x = all.pop(); n++; for (const y of x.children ?? []) all.push(y); }
				rows.push([u - t, n]); it.destroy();
			}
			return JSON.stringify(rows);
		}
	}
}
