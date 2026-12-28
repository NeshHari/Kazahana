import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi

// The lock's picture with a time of its own, for lock-shot, which puts this beside the island's files:
// the usual day, the longest one, a small screen and an upright one.
FloatingWindow {
	id: win
	implicitWidth: 800; implicitHeight: 500
	readonly property string out: Quickshell.env("OUT")
	Item {
		id: stage
		width: 1600; height: 900
		Door {
			id: door
			anchors.fill: parent
			talk: DoorTalk { }
			paper: ({ path: Quickshell.env("PAPER"), living: true, arc: null })
			plain: !!Quickshell.env("PLAIN")
			copy: true
			now: new Date(2026, 11, 26, 20, 48)
		}
	}
	readonly property var shots: [
		["day", () => {}],
		["long", () => door.now = new Date(2026, 8, 30, 11, 11)],
		["small", () => { stage.width = 1024; stage.height = 600; }],
		["tall", () => { stage.width = 800; stage.height = 1280; }]]
	property int n: 0
	function save(name, then) { stage.grabToImage(r => { r.saveToFile(out + "-" + name + ".png"); then(); }); }
	Timer {
		id: pause
		interval: 2500; running: true
		onTriggered: win.save(win.shots[win.n][0], () => {
			if (++win.n < win.shots.length) { win.shots[win.n][1](); pause.interval = 1200; pause.start(); return; }
			console.log("lock END"); Qt.quit();
		})
	}
}
