import Quickshell
import Quickshell.Io
import QtQuick

// The lock's socket to the island (Opening.qml is the other end). It receives what the lock's
// edge shows, passes on media keys, and hands over the picture when the lock opens. Nothing
// that comes in here can open the lock.
QtObject {
	id: root
	property var known: ({})
	readonly property bool there: line.connected
	// The island has drawn its copy of the picture on every screen.
	signal shown()

	function say(what: var) { if (!line.connected) return; line.write(JSON.stringify(what) + "\n"); line.flush(); }
	// Connects again if the island has restarted. Called once a minute.
	function look() { if (!line.connected) line.connected = true; }

	readonly property Socket line: Socket {
		path: Quickshell.env("XDG_RUNTIME_DIR") + "/island/door-" + (Quickshell.env("WAYLAND_DISPLAY") ?? "").replace(/\//g, "_") + ".sock"
		connected: true
		onConnectedChanged: if (!connected) root.known = {}
		// No island: the lock's edge stays empty.
		onError: {}
		parser: SplitParser {
			onRead: text => {
				let said;
				try { said = JSON.parse(text); } catch (e) { return; }
				if (said.known) root.known = said.known;
				if (said.shown) root.shown();
			}
		}
	}
}
