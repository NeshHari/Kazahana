pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Which programs the clipboard history leaves out, and deleting what it has kept. Watari does
// both; this runs its commands, one at a time. And what a panel copies as it closes: give().
Singleton {
	id: root
	// The program the panel opens at, and the panel it goes back to.
	property string wanted: ""
	property string back: ""
	function open(app: string) { wanted = app; back = Desk.panel; Desk.panel = "private"; }
	function called(app: string): string { return Programs.of(app)?.name || app.split(".").pop(); }

	// Copies what wl-copy is told by `words`, and says so once it has: a short word below the island, as after a
	// screenshot, that goes by itself and is not kept, and none while nothing is to disturb. If it could not, that one
	// stays longer and says why.
	function give(words: var, what: string) {
		const said = what.replace(/&/g, "&amp;").replace(/</g, "&lt;");
		Quickshell.execDetached(["sh", "-c", `
			said=$1; shift
			if ! command -v wl-copy >/dev/null; then why="wl-copy is not installed."
			elif wl-copy "$@"; then [ -z "$said" ] || exec notify-send -a Island -e -t 1600 -- Copied "$said"; exit
			else why="The clipboard did not take it."; fi
			exec notify-send -a Island -- "Not copied" "$why"`, "sh", Notices.quiet ? "" : said, ...words]);
	}
	// Whoever opens something else has seen it: it does not come out once more after that.
	Connections {
		target: Desk
		function onPanelChanged() {
			if (Desk.panel) Notices.queue.find(n => n.transient && n.appName === "Island" && n.summary === "Copied")?.expire();
		}
	}

	// Watari's answer. apps: { NAME: { never, manager, own, kept: [numbers] } } for the programs asked
	// about; own: the lines of the settings file; all: how many copies there are altogether.
	property var said: ({ apps: {}, own: [], managers: [], all: 0 })
	property string wrong: ""
	// True if `wrong` is only that Watari did not answer: its next answer then clears both.
	property bool unheard: false
	signal done()

	// The programs to ask about while the panel is open, otherwise null.
	property var apps: null
	function look(names: var) { apps = names; read(); }
	function leave() { apps = null; wrong = ""; }
	function read() {
		if (apps === null) return;
		if (asking.running) { asking.again = true; return; }
		asking.again = false;
		asking.command = ["watari", "clipboard", "about", ...apps];
		asking.running = true;
	}
	Process {
		id: asking
		property bool again: false
		stdout: StdioCollector { id: heard; waitForEnd: true }
		stderr: StdioCollector { id: asked; waitForEnd: true }
		onExited: code => {
			if (again) { Qt.callLater(root.read); return; }
			if (root.apps === null) return;
			if (code) { root.wrong = asked.text.trim() || "The list could not be read. Run watari clipboard in a terminal to see why."; root.unheard = true; return; }
			if (root.unheard) { root.unheard = false; root.wrong = ""; }
			root.said = JSON.parse(heard.text);
			// Watari has made the file by now, if there was none.
			if (!list.there) list.look();
		}
	}

	// Runs "watari clipboard WORDS", each after the one before.
	property var waiting: []
	function run(...words) { waiting = [...waiting, words]; next(); }
	function next() {
		if (telling.running || !waiting.length) return;
		telling.command = ["watari", "clipboard", ...waiting[0]];
		waiting = waiting.slice(1);
		telling.running = true;
	}
	Process {
		id: telling
		// The last failure of a run of commands, still reported when a later one succeeds.
		property string failed: ""
		stderr: StdioCollector { id: told; waitForEnd: true }
		onExited: code => {
			if (code) failed = told.text.trim() || "That was not changed. Run watari doctor in a terminal to see why.";
			if (root.waiting.length) { Qt.callLater(root.next); return; }
			root.wrong = failed; root.unheard = false; failed = "";
			root.read();
			root.done();
		}
	}

	// Edited by hand or by Watari in a terminal: the panel follows at once.
	Watched {
		id: list
		property bool there: false
		path: Desk.home + "/.config/watari/never-kept"
		onLoaded: { there = true; root.read(); }
		onLoadFailed: there = false
	}
}
