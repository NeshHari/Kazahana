pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick
import "machine.mjs" as Words

// How large everything is on the screen one is on. Watari knows the sizes that a screen has room for, and
// sets them (watari/src/screens.rs). A new one is only tried at first: panels/Keep.qml asks whether to keep
// it, and without a yes Watari goes back by itself, also if the island is gone by then.
//
//   Sizes.look()           asks Watari again
//   Sizes.choose(1.5)      tries that size, and opens the question
//   Sizes.answer(true)     keeps it; false goes back
Singleton {
	id: root
	// For each screen { name, now, fit, steps }: `fit` is the size that Watari recommends.
	property var screens: []
	readonly property string here: Quickshell.screens.find(s => Desk.isHere(s))?.name ?? ""
	readonly property var it: screens.find(s => s.name === here) ?? null
	readonly property var steps: Words.fewer(it?.steps ?? [], [now, fit], 6)
	readonly property real now: it?.now ?? 0
	readonly property real fit: it?.fit ?? 0
	property string wrong: ""
	function called(size: real): string { return Math.round(size * 100) + "%"; }
	function look() { if (!asks.running) asks.running = true; }

	// The size it goes back to, and since when another is tried. Watari waits for 12 seconds.
	property real from: 0
	property bool asking: false
	property double since: 0
	readonly property int patience: 12
	function choose(size: real) {
		if (!it || tries.running || size === now) return;
		wrong = ""; from = now;
		tries.command = ["watari", "screens", "try", it.name, size === fit ? "auto" : String(size)];
		tries.running = true;
	}
	function answer(yes: bool) {
		if (!asking) return;
		asking = false;
		tries.write(yes ? "keep\n" : "back\n");
	}
	// Leaving the question in any other way means no.
	Connections { target: Desk; function onPanelChanged() { if (Desk.panel !== "keep") root.answer(false); } }

	Process {
		id: tries
		stdinEnabled: true
		stdout: SplitParser {
			onRead: line => {
				if (line !== "on") return;
				root.since = Date.now();
				root.asking = true;
				Desk.panel = "keep";
			}
		}
		stderr: StdioCollector { id: told; waitForEnd: true }
		onExited: code => {
			root.asking = false;
			root.wrong = code ? told.text.trim().split("\n")[0].replace(/^watari: /, "") : "";
			root.look();
			// Back to the line it was chosen in.
			if (Desk.panel === "keep") Desk.panel = "size";
		}
	}
	Process {
		id: asks
		command: ["watari", "screens", "json"]
		stdout: StdioCollector { id: heard; waitForEnd: true }
		stderr: StdioCollector { id: why; waitForEnd: true }
		onExited: code => {
			if (code) { root.wrong = why.text.trim().split("\n")[0].replace(/^watari: /, ""); return; }
			root.screens = JSON.parse(heard.text);
		}
	}
}
