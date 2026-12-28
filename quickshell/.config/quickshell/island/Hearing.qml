pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick

// What is playing, as numbers to draw: the lines of `watari hear`, sixty a second, for as long as
// somebody listens. The process is one for all: it is started here when nobody has yet, the
// island and Uneri read the same one, and it ends by itself once the last of them has gone.
//
//   Hearing.listen(true)       and listen(false) after
//   onHeard: line => …         one line, see watari/src/hear.rs
//   onHushed                   nothing more will come
//
// Uneri is a program of its own and has this too: it must need no other part of the island.
Singleton {
	id: root
	signal heard(string line)
	signal hushed()
	property int listeners: 0
	function listen(on: bool) { listeners = Math.max(0, listeners + (on ? 1 : -1)); }
	readonly property bool wanted: listeners > 0
	readonly property bool hears: line.connected

	onWantedChanged: { tries = 0; if (wanted) again.go(); else { again.stop(); if (line.connected) line.connected = false; } }
	property int tries: 0
	Socket {
		id: line
		path: Quickshell.env("XDG_RUNTIME_DIR") + "/watari/hear.sock"
		onConnectedChanged: { if (connected) root.tries = 0; else { root.hushed(); if (root.wanted) again.restart(); } }
		// Nobody listens yet, so begin. Two that begin at the same moment do no harm: one of them ends.
		onError: if (root.wanted) { if (root.tries++ % 10 === 0) Quickshell.execDetached(["watari", "hear", "share"]); again.restart(); }
		parser: SplitParser { onRead: said => root.heard(said) }
	}
	Timer {
		id: again
		// Without a sound server it would be asked for in vain each time.
		interval: root.tries > 9 ? 3000 : 60
		onTriggered: go()
		function go() { if (root.wanted && !line.connected) line.connected = true; }
	}

	// For the checks: qs ipc -c island call hearing state
	IpcHandler {
		target: "hearing"
		function state(): string {
			return JSON.stringify({
				listeners: root.listeners, hears: root.hears, brims: root.brims.map(b => Object.assign(b.said(), { of: b.objectName }))
			});
		}
	}
	// The surfaces that show it (parts/SongWater.qml).
	property var brims: []
}
