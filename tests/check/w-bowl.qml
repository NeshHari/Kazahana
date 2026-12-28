//@ pragma UseQApplication
import Quickshell
import QtQuick
import qs
import qs.bar
import qs.parts
import qs.seseragi

// Time as water in round glasses, for tests/check/w-bowl, which puts this beside the island's
// files. The clock is stepped by hand. It gives one picture of all sizes at rest, and of each
// movement one for every STEP sixtieths of a second. OUT is the folder, LARGE how large they are drawn.
FloatingWindow {
	id: win
	implicitWidth: 900; implicitHeight: 530
	color: Theme.raised
	readonly property string out: Quickshell.env("OUT")
	readonly property real large: Number(Quickshell.env("LARGE") || 1)
	readonly property var films: (Quickshell.env("FILMS") || "").split(" ").filter(f => f)
	readonly property int every: Number(Quickshell.env("STEP") || 6)
	component Drop: Rectangle {
		id: drop
		property real value: 0
		property string symbol: "timer"
		property string text: ""
		property color ink: Theme.mark
		property alias ring: ringlet
		width: 92; height: 34; radius: 17; color: Theme.alpha(Theme.base, 0.95); border { width: 1; color: Theme.alpha(Theme.text, 0.16) }
		Item { width: 34; height: 34
			Ringlet { id: ringlet; anchors.centerIn: parent; colour: drop.ink; value: drop.value }
			Symbol { anchors.centerIn: parent; size: 14; color: drop.ink; text: drop.symbol }
		}
		Figure { x: 36; height: 34; size: Theme.type.lead; text: drop.text; color: Theme.text }
	}
	component Big: FocusRing {
		id: big
		property string word: "Focus"
		property string time: "18:04"
		width: 212; live: true
		Column { anchors.centerIn: parent; width: 150
			Label {
				width: parent.width; height: 20
				horizontalAlignment: Text.AlignHCenter
				color: Theme.readable(big.colour, 4.5)
				font.weight: Font.Medium
				text: big.word
			}
			Figure {
				width: parent.width; height: 52
				horizontalAlignment: Text.AlignHCenter
				size: Theme.type.large
				text: big.time
				color: big.on ? Theme.text : Theme.soft
			}
			Label {
				width: parent.width; height: 22
				horizontalAlignment: Text.AlignHCenter
				color: Theme.soft
				font.pixelSize: Theme.type.small
				text: "until 14:20"
			}
		}
	}
	Item {
		id: all
		width: 900; height: 530
		Rectangle { anchors.fill: parent; color: win.color }
		Rectangle { width: parent.width; height: 100; color: Theme.mix(Theme.base, Theme.accent, 0.3) }
		Row {
			x: 14; y: 10; spacing: 10
			Repeater {
				model: [0, 0.05, 0.2, 0.42, 0.5, 0.75, 0.96, 1]
				Drop { required property real modelData; value: modelData; text: "12:04" }
			}
		}
		Row {
			x: 14; y: 54; spacing: 10
			Repeater {
				model: [0.05, 0.2, 0.42, 0.5, 0.75, 0.96, 1]
				Drop {
					required property real modelData
					ring.tide: true
					symbol: modelData > 0.45 && modelData < 0.9 ? "coffee" : "self_improvement"
					ink: symbol === "coffee" ? Theme.write("sky") : Theme.green
					value: modelData
					text: "18 min"
				}
			}
		}
		Row { x: 14; y: 112; spacing: 14
			Repeater {
				model: ["peach", "sky", "green", "mauve", "pink", "teal", "yellow", "blue"]
				Ring {
					required property string modelData
					required property int index
					implicitWidth: 46
					implicitHeight: 46
					water: "clock"
					value: 0.08 + index * 0.12
					colour: Theme.hue(modelData)
					symbol: index % 3 === 2 ? "pause" : "hourglass_top"
				}
			}
			Ring {
				implicitWidth: 68
				implicitHeight: 68
				hero: true
				water: "clock"
				value: 0.62
				Symbol { anchors.centerIn: parent; text: "pause"; size: 24; color: Theme.mark }
			}
			Ring {
				implicitWidth: 96
				implicitHeight: 96
				water: "pool"
				value: 0.4
				colour: Theme.hue("green")
				Figure { anchors.centerIn: parent; text: "3"; size: Theme.type.large }
			}
			FocusRing {
				width: 134
				thick: 9
				on: true
				hero: true
				kind: "clock"
				value: 0.7
				Figure { anchors.centerIn: parent; text: "08:12"; size: Theme.type.figure }
			}
		}
		Row { x: 8; y: 300; spacing: 8
			Big { on: true; hero: true; kind: "tide"; value: 0.28 }
			Big { on: true; hero: true; kind: "tide"; value: 0.53 }
			Big { on: true; kind: "tide"; ebbs: true; colour: Theme.hue("sky"); value: 0.8; word: "Break"; time: "04:01" }
			Big { on: false; kind: "tide"; value: 0.4; word: "Paused" }
		}
	}
	// One of each, for the movements.
	Item {
		id: one
		width: 420; height: 240
		property string film: ""
		property real value: 0
		property bool on: true
		property bool last: false
		Rectangle { anchors.fill: parent; color: Theme.raised }
		Big { visible: one.film.startsWith("tide"); x: 104; y: 6; on: one.on; hero: true; kind: "tide"; value: one.value }
		FocusRing {
			visible: one.film.startsWith("clock"); x: 10; y: 6; width: 134
			thick: 9
			on: one.on
			hero: true
			live: true
			last: one.last
			value: one.value
			Figure { anchors.centerIn: parent; text: "08:12"; size: Theme.type.figure }
		}
		Ring {
			visible: one.film.startsWith("clock"); x: 170; y: 20
			implicitWidth: 68
			implicitHeight: 68
			hero: true
			water: "clock"
			on: one.on
			last: one.last
			value: one.value
			Symbol { anchors.centerIn: parent; text: "pause"; size: 24; color: Theme.mark }
		}
		Ring {
			visible: one.film.startsWith("clock"); x: 260; y: 20
			implicitWidth: 46
			implicitHeight: 46
			colour: Theme.hue("peach")
			water: "clock"
			on: one.on
			last: one.last
			value: one.value
			symbol: "hourglass_top"
		}
		Drop {
			visible: one.film.startsWith("clock"); x: 170; y: 110
			value: one.value
			ring.on: one.on
			ring.last: one.last
			text: "00:07"
		}
		Ring {
			visible: one.film.startsWith("pool"); x: 150; y: 40
			implicitWidth: 96
			implicitHeight: 96
			water: "pool"
			value: one.value
			colour: Theme.hue("green")
			Figure { anchors.centerIn: parent; text: "3"; size: Theme.type.large }
		}
	}
	// For each: how it begins, how many pictures, and what happens at which.
	readonly property var plays: ({
		"clock-runs": [() => { one.value = 0.6; one.on = true; }, 20, {}],
		"clock-pour": [() => { one.value = 0.4; one.on = true; }, 24, { 2: () => one.value = 0.75 }],
		"clock-last": [() => {
			one.value = 0.06;
			one.on = one.last = true;
		}, 30, { 24: () => { one.value = 0; one.last = one.on = false; } }],
		"clock-over": [() => { one.value = 0.012; one.on = one.last = true; }, 20, { 2: () => { one.value = 1; one.last = false; } }],
		"clock-pause": [() => { one.value = 0.6; one.on = true; one.last = true; }, 20, { 2: () => { one.on = false; } }],
		"tide-in": [() => { one.value = 0; one.on = false; }, 24, { 1: () => { one.on = true; one.value = 0.3; } }],
		"tide-runs": [() => { one.value = 0.56; one.on = true; }, 24, {}],
		"pool-drop": [() => { one.value = 0.4; }, 24, { 1: () => { one.value = 0.6; } }],
	})
	function tick(n) { Water.speed = 1; for (let i = 0; i < n; i++) Water.tick(1 / 60); Water.speed = 0; }
	function film(names) {
		if (!names.length) { console.log("bowl END"); Qt.quit(); return; }
		const name = names[0], [first, many, does] = plays[name];
		one.on = false; one.last = false; one.film = name; Water.reduced = true; Water.reduced = false; first();
		for (const b of bowls()) {
			b.it = Object.assign(b.it, { at: b.value, aim: b.value, runs: false, drop: null, next: null, lean: 0, push: 0, pushed: 0 });
		}
		tick(1); for (const b of bowls()) if (b.runs) b.pass(3); tick(60);
		frame(name, 0, many, does, () => film(names.slice(1)));
	}
	function bowls(): var {
		const found = [], all = [one];
		while (all.length) { const x = all.pop(); if (x.said && x.visible) found.push(x); for (const y of x.children) all.push(y); }
		return found;
	}
	function frame(name, i, many, does, done) {
		if (i >= many) { done(); return; }
		if (does[i]) does[i]();
		tick(every); for (const b of bowls()) if (b.runs && !b.active) b.pass(every / 60);
		one.grabToImage(r => {
			r.saveToFile(`${out}/${name}-${String(i).padStart(3, "0")}.png`);
			frame(name, i + 1, many, does, done);
		}, Qt.size(one.width * large, one.height * large));
	}
	Timer {
		interval: 900
		running: true
		onTriggered: all.grabToImage(r => {
			r.saveToFile(win.out + "/all.png");
			Water.speed = 0;
			win.film(win.films);
		}, Qt.size(all.width * win.large, all.height * win.large))
	}
}
