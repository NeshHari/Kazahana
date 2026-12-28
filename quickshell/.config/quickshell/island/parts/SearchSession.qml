import QtQuick
import Quickshell.Io
import qs

// The search of the visible panel: `watari search`, with one request at a time. A change
// during a search replaces the waiting query, and an answer to an older one is dropped.
Item {
	id: root
	property bool awake: false
	// The rows stay until others are found, also while it sleeps.
	property bool retainRows: false
	property bool windows: false
	property string query: ""
	property int space: -1
	property bool ready: false
	property bool busy: false
	readonly property bool pending: delay.running || busy || !ready
	property bool refresh: false
	property bool limited: false
	property int serial: 0
	property var results: []
	property string rows: "[]"
	// An answer has come, also one that found the same again: `results` is still the same list then.
	signal answered()
	property string error: ""
	function schedule() {
		serial++;
		if (!windows && !retainRows) none();
		error = "";
		if (!awake) { if (!retainRows) none(); return; }
		begin();
		delay.restart();
	}
	// A line break in the name of a file would be drawn over the rows beside it. `path` stays as it is.
	function flat(f: var): var { return Object.assign(f, { name: f.name.replace(/\s+/g, " "), folder: f.folder.replace(/\s+/g, " ") }); }
	// Not where there is none: whoever goes by it would work everything out again for each letter, and twice.
	function none() { if (results.length) { rows = "[]"; results = []; } }
	function send() {
		if (!ready || !awake || busy) return;
		busy = true;
		worker.write(JSON.stringify({seq: serial, kind: windows ? "windows" : "files",
			query: query, refresh: refresh, recent: windows ? Desk.recent : [],
			space: space, windows: windows ? Desk.windows : []}) + "\n");
		refresh = false;
	}
	// Not a binding: that only starts it as `awake` changes. A list that is kept stays awake out of sight until it has
	// its answer (Browse.qml), and from a search that has died none comes.
	function begin() { if (awake && !worker.running) worker.running = true; }
	onAwakeChanged: { worker.running = awake; schedule(); }
	onQueryChanged: schedule()
	onSpaceChanged: schedule()
	Connections { target: Desk; function onWindowsChanged() { if (root.windows && root.awake) root.schedule(); } }
	Timer { id: delay; interval: root.windows ? 24 : root.retainRows ? 44 : 95; onTriggered: root.send() }
	Process {
		id: worker
		command: ["watari", "search"]
		stdinEnabled: true
		// Whether it has answered since it was started. One that ends without that is not started again before the next letter.
		property bool served: false
		onStarted: { served = false; root.ready = true; delay.restart(); }
		onExited: code => {
			root.ready = false; root.busy = false;
			if (!root.awake) return;
			if (served) Qt.callLater(root.begin);
			else if (code !== 0) root.error = "Search stopped";
		}
		stdout: SplitParser {
			onRead: data => {
				const reply = JSON.parse(data);
				worker.served = true;
				root.busy = false;
				if (root.awake && reply.seq === root.serial) {
					root.limited = reply.limited;
					const rows = JSON.stringify(reply.rows);
					if (rows !== root.rows) { root.rows = rows; root.results = root.windows ? reply.rows : reply.rows.map(root.flat); }
					root.error = reply.error ?? "";
					root.answered();
				} else if (root.awake) delay.restart();
			}
		}
	}
}
