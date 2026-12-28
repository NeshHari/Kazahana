//@ pragma UseQApplication
import QtQuick
import Quickshell
import qs
import qs.parts
import qs.seseragi

// What one step of the light under buttons costs the processor: the springs and everything bound
// to them, while it runs back and forth in a row of buttons. It uses only properties that Honey and
// Button have always had, so that an older island can be measured, too.
FloatingWindow {
	id: win
	implicitWidth: 640; implicitHeight: 200; color: Theme.base
	property int at: 0
	property int point: -1
	Item {
		anchors.fill: parent
		Honey { id: near; anchors.fill: parent }
		Honey { id: picked; anchors.fill: parent }
		Row {
			x: 30; y: 30; spacing: 6
			Repeater {
				id: row
				model: ["15", "25", "50", "90", "Deep"]
				Button {
					required property string modelData
					required property int index
					text: modelData
					honey: near
					choice: picked
					chosen: win.at === index
					width: 60
				}
			}
		}
	}
	// The median of 25 rounds, so that a busy moment does not count.
	function round(way: var): string {
		const took = []; let moved = 0;
		for (let k = 0; k < 25; k++) {
			const began = Date.now();
			for (let r = 0; r < 30; r++) { way(r); for (let i = 0; i < 18; i++) { Water.tick(1 / 60); if (Water.moving) moved++; } }
			took.push((Date.now() - began) / 540);
		}
		return took.sort((a, b) => a - b)[12].toFixed(4) + ` (moving ${Math.round(moved / 135)}%)`;
	}
	Timer {
		interval: 900; running: true
		onTriggered: {
			Water.speed = 1;
			const nothing = () => {}, chosen = r => win.at = r % 2 ? 1 : 2, far = r => win.at = r % 2 ? 0 : 4;
			const pointed = r => near.over(row.itemAt(r % 2 ? 3 : 4), Theme.hover);
			for (let i = 0; i < 2; i++) { win.round(chosen); win.round(pointed); }
			for (let i = 0; i < 3; i++)
				console.log(
					"cost ms a step: at rest", win.round(nothing), " chosen, beside", win.round(chosen), " chosen, far", win.round(far),
					" pointed at", win.round(pointed)
				);
			Qt.exit(0);
		}
	}
}
