pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick
import qs.seseragi

// Less motion, for the windows: "watari calm" saves it for every desktop and applies it to the
// running one. One call runs at a time, and quick changes end with the last one.
Singleton {
	id: root

	readonly property string on: Water.reduced ? "on" : "off"
	onOnChanged: teller.follow()
	// Also once at the start: the choice may have changed while no desktop was running.
	Timer { interval: 400; running: true; onTriggered: { teller.ready = true; teller.follow(); } }
	Process {
		id: teller
		property bool ready: false
		property string told: ""
		function follow() {
			if (!ready || running || root.on === told) return;
			told = root.on;
			command = ["watari", "calm", told];
			running = true;
		}
		onExited: teller.follow()
	}
}
