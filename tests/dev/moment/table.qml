import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi

// The three shapes of parts/Moment.qml on a wallpaper, for shot, which puts this beside the island's files.
FloatingWindow {
	id: win
	implicitWidth: 800; implicitHeight: 480
	color: Theme.base
	readonly property string out: Quickshell.env("OUT")
	readonly property date plain: new Date(2026, 11, 26, 20, 48)
	component Lying: Rectangle {
		property alias time: m.time
		width: m.width + 28; height: 34; radius: 17; color: Theme.base
		Moment { id: m; x: 14 }
	}
	component Standing: Rectangle {
		property alias time: m.time
		width: 34; height: m.height + 24; radius: 17; color: Theme.base
		Moment { id: m; y: 12; shape: "standing" }
	}
	component Card: Rectangle {
		property alias time: m.time
		property alias size: m.size
		width: 440; height: 136; radius: 16; color: Theme.base
		Moment { id: m; anchors.centerIn: parent; width: parent.width - 36; shape: "large"; size: Theme.type.hero }
	}
	Item {
		id: table
		width: 800; height: 300
		Image { anchors.fill: parent; source: "file://" + Quickshell.env("PAPER"); fillMode: Image.PreserveAspectCrop; asynchronous: false }
		Standing { x: 16; y: 16; time: win.plain }
		Standing { x: 60; y: 16; time: new Date(2026, 8, 30, 0, 0) }
		Lying { id: main; x: 130; y: 16; time: win.plain }
		Card { x: 130; y: 56; time: win.plain }
		Card { x: 590; y: 56; width: 194; time: new Date(2026, 8, 30, 11, 11); height: 100 }
		Lying { x: 590; y: 160; time: new Date(2026, 4, 3, 9, 5) }
		Row {
			x: 130; y: 200; spacing: 12
			Repeater {
				model: [new Date(2026, 8, 30, 0, 0), new Date(2026, 8, 30, 11, 11), new Date(2026, 8, 30, 20, 48)]
				Lying { required property var modelData; time: modelData }
			}
		}
		Row {
			x: 130; y: 246; spacing: 12
			Lying { id: turner; time: new Date(2026, 11, 31, 23, 59) }
		}
	}
	property int step: 0
	function snap(name, then) { table.grabToImage(r => { r.saveToFile(out + "/" + name + ".png"); then(); }, Qt.size(1600, 600)); }
	function next() {
		if (step === 7) { console.log("moment END", main.width); Qt.quit(); return; }
		if (step === 1) turner.time = new Date(2027, 0, 1, 0, 0);
		if (step > 0) { Water.speed = 1; for (let i = 0; i < 3; i++) Water.tick(1 / 60); Water.speed = 0; }
		snap("t" + step, () => { step++; next(); });
	}
	Timer { interval: 1500; running: true; onTriggered: { Water.speed = 0; win.next(); } }
}
