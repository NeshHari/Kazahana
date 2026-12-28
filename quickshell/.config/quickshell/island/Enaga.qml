pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick
import "sky.mjs" as Sky

// Enaga, the bird of the lock, on the desktop. It sits in widgets that have nothing to do or to
// show (parts/Perch.qml), on one perch of a screen at a time. The settings and the launcher can
// turn it off.
Singleton {
	id: root
	readonly property bool on: Memory.data.enaga ?? true
	function choose(yes: bool) { Memory.put("enaga", yes); }

	// It snows outside, by a forecast that is not old: then snow lies on its head.
	readonly property bool snows: !!WeatherState.now && !WeatherState.old && Sky.look(WeatherState.now.code).snow >= 0.5

	// The perch that has the bird, by the name of the screen. Any other waits for freed().
	readonly property var seats: ({})
	signal freed(string screen)
	function sit(screen: string, perch: Item) { if (screen && !seats[screen]) { seats[screen] = perch; perch.sits = true; } }
	function leave(perch: Item) {
		perch.sits = false;
		for (const s in seats) if (seats[s] === perch) { delete seats[s]; freed(s); }
	}

	// Every bird there is, for the checks: qs ipc -c island call enaga state.
	property var made: []
	IpcHandler {
		target: "enaga"
		function state(): string { return JSON.stringify({ on: root.on, snows: root.snows, birds: root.made.map(b => b.says()) }); }
	}
}
