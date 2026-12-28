import QtQuick
import Quickshell

// The very first login says one thing, once: how to open anything, and where all the keys are
// (panels/Welcome.qml). First means that the island remembers nothing yet: whoever has used Kazahana before has
// an island.json, also after an update. It waits until the desktop is in sight and nobody is busy with it.
Scope {
	id: root
	readonly property bool due: Memory.fresh && !Memory.data.welcomed && !Arrival.coming && !Desk.live
	readonly property bool free: Desk.ready && Desk.covered === 0 && Desk.panel === "" && !Idle.away && !Idle.dark
		&& !Recorder.on && Recorder.step === ""
	Timer {
		running: root.due && root.free
		interval: 2200
		onTriggered: { Memory.put("welcomed", true); Desk.panel = "welcome"; }
	}
}
