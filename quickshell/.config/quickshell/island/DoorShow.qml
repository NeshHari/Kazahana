import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import qs.parts
import qs.seseragi

// The lock as a demo: from the desktop to the lock and back, over the desktop as it is.
// Nothing is locked, there is no password, and no key that is pressed is kept or passed on:
// a letter runs one of the steps below. Escape always ends it.
//
//   DOOR_DEMO="lock wake type wrong type right" qs -p …/island/door-demo.qml     plays that, and ends
//   DOOR_DEMO=wait qs -p …/island/door-demo.qml                                  waits for a key or a step
//   qs ipc -p …/island/door-demo.qml call door play "wake type wrong"
//
// The steps: lock wake type caps wrong wait right sleep dark, pause (a second), again (from the start).
Scope {
	id: root
	// "off" is the desktop, then "in", "lock" and "out".
	property string phase: "off"
	property bool hints: true
	property var left: []
	property string all: ""
	readonly property bool playing: all !== "" && all !== "wait"

	function play(words: string) {
		left = left.concat(words.trim().split(/[\s,]+/).filter(w => w));
		if (!step.running && !typing.running) next();
	}
	function next() {
		if (!left.length) { if (playing && phase === "off") Qt.quit(); return; }
		const what = left[0]; left = left.slice(1);
		step.interval = Math.max(1, act(what) / Water.speed); step.restart();
	}
	Timer { id: step; onTriggered: root.next() }

	// Does one step, and returns how long to show it, in milliseconds.
	function act(what: string): real {
		if (what === "pause") return 1000;
		if (what === "again") { play(all); return 1; }
		if (phase === "out") { left = [what, ...left]; return 100; }
		if (what === "lock" || phase === "off") {
			word.typed = "";
			word.say = "";
			word.symbol = "";
			word.wrong = 0;
			word.bad = false;
			word.busy = false;
			word.barred = false;
			word.open = false;
			DoorKeys.capitals = false;
			word.leave(); phase = "in"; arrive.restart();
			if (what !== "lock") left = [what, ...left];
			return 2200;
		}
		switch (what) {
		case "wake": word.touch(); return 2300;
		case "type": typing.n = 7 + Math.floor(Math.random() * 3); typing.start(); return 2100;
		case "caps": DoorKeys.capitals = !DoorKeys.capitals; word.touch(); return 1200;
		case "wrong": case "wait": check(what); return 3000;
		case "right": check(what); return 2600;
		case "sleep": case "dark": word.leave(); word.there = true; word.tired = true; going.at = 0; going.restart(); return 9000;
		}
		console.warn("door-demo: there is no \"" + what + "\"");
		return 1;
	}
	function check(how: string) {
		word.touch();
		if (!word.typed) word.typed = "•••••••";
		word.busy = true;
		word.typed = "";
		answer.how = how;
		answer.restart();
	}
	Timer { id: arrive; interval: 330 / Water.speed; onTriggered: root.phase = "lock" }
	Timer {
		id: typing
		property int n: 0
		interval: 130 / Water.speed
		repeat: true
		onTriggered: { word.typed += "•"; if (--n <= 0) stop(); }
	}
	Timer {
		id: answer
		property string how: ""
		interval: 480 / Water.speed
		onTriggered: {
			if (how === "right") { word.open = true; word.busy = false; return; }
			if (how === "wait")
				word.refuse(
					"Too many tries. It lets you in again at " + Qt.formatTime(new Date(Date.now() + 540000), "HH:mm") + ", in 9 minutes",
					"hourglass_top"
				);
			else word.refuse(word.miss() + (word.wrong === 1 ? ". One more, and it makes you wait 10 minutes" : ""), "close");
			word.barred = how === "wait"; word.busy = false;
		}
	}
	Timer {
		id: going
		property int at: 0
		interval: 1900 / Water.speed; repeat: true
		onTriggered: {
			at++;
			if (at === 1) { word.tired = false; word.there = false; } else word.light = at === 2 ? 0.5 : at === 3 ? 0.22 : 0;
			if (at === 4) stop();
		}
	}
	DoorPaper { id: papers }
	// All 0: its own timed steps back to sleep would get in the way.
	DoorTalk { id: word; usual: ({ wipe: 0, tired: 0, sleep: 0, dim: 0, dark: 0 }); onTouched: going.stop() }

	IpcHandler {
		target: "door"
		function play(words: string): void { root.play(words); }
		function phase(): string { return root.phase; }
		function speed(share: real): void { Water.speed = share; }
		function quit(): void { Qt.quit(); }
	}
	Component.onCompleted: {
		Water.speed = Number(Quickshell.env("ISLAND_MOTION_SPEED") || 1);
		all = Quickshell.env("DOOR_DEMO") || "wait";
		if (playing) { hints = false; play(all); } else act("lock");
	}

	// Each screen finishes on its own; the demo goes on after the last one.
	property int gone: 0
	function each(then: string) { if (++gone >= Quickshell.screens.length) { gone = 0; phase = then; } }
	Variants {
		model: Quickshell.screens
		PanelWindow {
			id: pane
			required property ShellScreen modelData
			screen: modelData
			readonly property var paper: papers.of(modelData.name)
			anchors { top: true; bottom: true; left: true; right: true }
			exclusionMode: ExclusionMode.Ignore
			WlrLayershell.layer: WlrLayer.Overlay
			WlrLayershell.namespace: "island-opening"
			// It looks locked, so what you type must not reach the windows behind it.
			WlrLayershell.keyboardFocus: root.phase === "in" || root.phase === "lock" ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
			color: "transparent"
			visible: root.phase !== "off" || dusk.there
			mask: Region { item: root.phase === "in" || root.phase === "lock" ? all : null }

			Item {
				id: all
				anchors.fill: parent
				focus: true
				Keys.onPressed: event => {
					event.accepted = true;
					const words = {
						[Qt.Key_L]: "lock", [Qt.Key_W]: "wake", [Qt.Key_T]: "type", [Qt.Key_C]: "caps", [Qt.Key_X]: "wrong",
						[Qt.Key_M]: "wait", [Qt.Key_R]: "right", [Qt.Key_S]: "sleep"
					};
					if (event.key === Qt.Key_Escape) Qt.quit();
					else if (event.key === Qt.Key_H) root.hints = !root.hints;
					else if (words[event.key] && !event.isAutoRepeat) root.play(words[event.key]);
				}
				DoorWay {
					id: way; anchors.fill: parent
					paper: pane.paper
					home: Desk.rail ? Qt.point(24, height / 2) : Qt.point(width / 2, 24)
					onOver: root.each("off")
				}
				DoorDusk { id: dusk; anchors.fill: parent; on: root.phase === "in"; paper: pane.paper }
				Loader {
					id: door
					anchors.fill: parent
					active: root.phase === "lock" || held
					// Keeps the lock's last frame until DoorWay has drawn its own.
					property bool held: false
					sourceComponent: Door {
						enabled: false; talk: word; paper: pane.paper; comes: way.home
						onGone: { door.held = true; way.begin(state()); root.each("out"); }
					}
					onLoaded: dusk.drop()
				}
				FrameAnimation {
					property int n: 0
					running: door.held && root.phase === "out"
					onRunningChanged: n = 0
					onTriggered: if (++n > 2) { door.held = false; way.go(); }
				}
				Label {
					anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 18 }
					visible: root.hints && root.phase === "lock"
					text: "A demo, not a lock.  L lock  W wake  T type  X wrong  M wait  C capitals  R right  S sleep  H hide this  Esc end"
					color: Theme.text; font.pixelSize: Theme.type.body
				}
			}
		}
	}
}
