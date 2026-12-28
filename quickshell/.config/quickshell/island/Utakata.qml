pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// The notes of Utakata, the scratchpad, for the widgets that show them. The program keeps the
// notes; this only lists them, and only while a widget shows them.
//   Component.onCompleted: Utakata.look(true); Component.onDestruction: Utakata.look(false)
Singleton {
	id: root
	// The newest first: { id, title, more, changed, slot, locked }, times in
	// milliseconds, `more` the first lines after the title.
	property var notes: []
	// Whether Utakata is installed, so that a widget can say so, and not left out (Without.qml).
	property bool installed: true
	readonly property bool there: installed && !Without.out("utakata")
	property int eyes: 0
	function look(on: bool) { eyes = Math.max(0, eyes + (on ? 1 : -1)); }
	// Once, for a widget that may soon be seen.
	property bool glimpse: false
	function foresee() { if (eyes === 0) glimpse = true; }

	function add(text: string) { if (text.trim()) Quickshell.execDetached(["utakata", "new", "--quiet", "--", text]); }
	function open(id: string) { Desk.start(id ? ["utakata", "show", "--", id] : ["utakata", "show"]); }

	// Prints the list again whenever it changes. No polling.
	Process {
		id: follow
		running: (root.eyes > 0 || root.glimpse) && root.there
		command: ["utakata", "list", "--json", "--follow", "--most", "12"]
		stdout: SplitParser { onRead: line => { try { root.notes = JSON.parse(line); } catch (e) { } root.glimpse = false; } }
		onExited: root.glimpse = false
	}
	Process {
		running: true
		command: ["sh", "-c", "command -v utakata"]
		onExited: code => root.installed = code === 0
	}

	// For the launcher: the notes that match these words, best first. It searches 60 ms
	// after the last key, and drops an answer to older words.
	property string words: ""
	property var found: []
	function find(said: string) {
		words = said.trim();
		if (words.length < 2 || !there) { found = []; soon.stop(); return; }
		soon.restart();
	}
	Timer { id: soon; interval: 60; onTriggered: if (search.running) restart(); else { search.asked = root.words; search.running = true; } }
	Process {
		id: search
		property string asked
		command: ["utakata", "search", "--json", "--most", "5", "--", asked]
		stdout: StdioCollector { id: said; waitForEnd: true }
		onExited: code => {
			if (asked === root.words) try { root.found = code ? [] : JSON.parse(said.text); } catch (e) { root.found = []; }
		}
	}

	// shell.qml reads this, so that ::todo in a note works before any widget was opened.
	readonly property bool ready: true
	IpcHandler {
		target: "utakata"
		function todo(text: string): void { Day.add(text); }
		function notes(): string { return JSON.stringify(root.notes); }
		function look(on: bool): void { root.look(on); }
	}
}
