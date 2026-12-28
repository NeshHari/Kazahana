pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick
import qs.seseragi

// What the island remembers from one start to the next, in island.json: settings, timers,
// to-dos, which apps are used often.
Singleton {
	id: root

	property var data: ({})
	readonly property string cache: (Quickshell.env("XDG_CACHE_HOME") || Desk.home + "/.cache")
	readonly property string state: (Quickshell.env("XDG_STATE_HOME") || Desk.home + "/.local/state")

	// There was no file as the island started: nobody has used it yet (Welcome.qml).
	property bool fresh: false

	// The keys that were changed here and not written yet. All others are taken from the file, which
	// can be edited by hand while the desktop runs without losing anything.
	property var changed: ({})
	// The text of the file when it was last read.
	property string said: ""
	// The text on its way to the file, and the keys changed in it. Quickshell reports "saved"
	// even when the last step went wrong, so it only counts as kept once the file has been read
	// again. If the file still has the old text, ours was lost and is written once more. If it
	// has some other text, that was written after ours and stays.
	property string ours: ""
	property var sent: ({})
	property int lost: 0
	function put(key: string, value) {
		data = Object.assign({}, data, { [key]: value });
		changed[key] = true;
		save.restart();
	}
	// Takes over the text of the file. False if it is no valid JSON, as in the middle of an edit.
	function take(text: string): bool {
		if (text === said && text) return true;
		if (text === ours && text) { said = text; ours = ""; sent = {}; told = false; return true; }
		let now;
		try { now = JSON.parse(text); } catch (e) { why = String(e.message ?? e); return false; }
		if (!now || typeof now !== "object" || Array.isArray(now)) { why = "it has to begin with { and end with }"; return false; }
		said = text; ours = ""; sent = {}; told = false;
		for (const key in changed) now[key] = data[key];
		// Unchanged values stay the same objects, so that nothing bound to them is worked out again.
		for (const key in now) if (JSON.stringify(now[key]) === JSON.stringify(data[key])) now[key] = data[key];
		data = now;
		return true;
	}
	property string why: ""
	property bool told: false
	property int empty: 0
	function write() {
		// Read again right before writing: it may just have been edited.
		file.waitForJob(); file.reload(); file.waitForJob();
		const there = file.text();
		if (there.trim() ? !take(there) : said && ++empty < 3) {
			// A file with a mistake in it, or one still being edited, is not written over. This waits until it can be read.
			if (there.trim() && !told) {
				told = true;
				tell.createObject(
					root,
					{ app: "Settings", title: "island.json has a mistake in it", body: "Nothing new is saved until it is fixed: " + why }
				);
			}
			save.restart();
			return;
		}
		empty = 0;
		if (!ours) lost = 0;
		else {
			// If it cannot be written at all, the next change tries again.
			if (++lost > 3 && !Object.keys(changed).length) return;
			changed = Object.assign({}, sent, changed);
		}
		const text = JSON.stringify(data), nothing = !Object.keys(changed).length || text === there;
		sent = nothing ? {} : changed; ours = nothing ? "" : text;
		changed = {};
		if (!nothing) file.setText(text);
	}
	// Runs write() again, which sees whether the text has arrived.
	function look() { if (!save.running) save.start(); }
	Component { id: tell; Tell { } }
	// How much an app is used. A use counts half after a week.
	function used(id: string): real {
		const u = data.used?.[id];
		return u ? u.n * Math.pow(0.5, (Date.now() - u.at) / 6e8) : 0;
	}
	function use(id: string) {
		put("used", Object.assign({}, data.used, { [id]: { n: used(id) + 1, at: Date.now() } }));
	}

	Binding { target: Water; property: "reduced"; value: root.data.calm ?? false }
	Timer { id: save; interval: root.told ? 3000 : 300; onTriggered: root.write() }
	Watched {
		id: file
		path: root.state + "/island.json"
		blockLoading: true
		atomicWrites: true
		Component.onCompleted: root.take(text())
		onLoaded: root.take(text())
		onLoadFailed: error => { if (error === FileViewError.FileNotFound && !root.said) root.fresh = true; }
		// The file is personal, so only its owner may read it. A newly written one takes over the
		// permissions of the old one.
		onSaved: { if (!closed.done) closed.running = true; root.look(); }
		onSaveFailed: root.look()
	}
	Process {
		id: closed
		property bool done: false
		running: true
		command: [
			"sh", "-c", '[ ! -d "$2" ] || chmod 700 -- "$2"; [ -e "$1" ] && chmod 600 -- "$1"', "sh", root.state + "/island.json",
			root.cache + "/xw/covers"
		]
		onExited: code => done = code === 0
	}
}
