import QtQuick
import qs.seseragi

// ISLAND_TRACE=1: writes where everything is to the island's log, one line for each
// animation step. tests/check/smooth looks for jolts in it.
QtObject {
	id: root
	// Returns an object of numbers, with null for what is not there.
	required property var of
	property real last: 0
	readonly property Connections steps: Connections {
		target: Water
		function onTicked(dt) {
			const now = Date.now(), all = root.of(), said = {};
			for (const k in all) said[k] = all[k] === null ? null : Math.round(all[k] * 1000) / 1000;
			console.log("trace " + now + " " + dt.toFixed(5) + " " + JSON.stringify(said));
		}
	}
}
