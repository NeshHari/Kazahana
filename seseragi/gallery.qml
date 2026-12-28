import QtQuick
import Quickshell

// Most parts live, with sliders for their numbers: `qs -p seseragi/gallery.qml`. Space starts
// everything; pressed again on the way, it reverses it. The first slider at the bottom is
// slow motion. LIGHT=1 gives a light background. GALLERY=play starts and reverses everything
// by itself, and logs whether it came to rest.
ShellRoot {
	FloatingWindow {
		id: win
		title: "Seseragi"
		implicitWidth: 1160; implicitHeight: 780
		readonly property bool light: Quickshell.env("LIGHT") === "1"
		readonly property color ground: light ? "#dce0e8" : "#181825"
		readonly property color card: light ? "#eff1f5" : "#1e1e2e"
		readonly property color line: light ? "#bcc0cc" : "#313244"
		readonly property color ink: light ? "#4c4f69" : "#cdd6f4"
		readonly property color soft: light ? "#6c6f85" : "#a6adc8"
		readonly property color accent: light ? "#1e66f5" : "#89b4fa"
		readonly property color warm: light ? "#d20f39" : "#f38ba8"
		readonly property color fresh: light ? "#40a02b" : "#a6e3a1"
		color: ground

		// Space toggles `open` and counts `step` up.
		property bool open: false
		property int step: 0
		readonly property var feel: [settle.value, swing.value]
		function go() { open = !open; step++; }

		component Say: Text { color: win.soft; font.pixelSize: 12; textFormat: Text.PlainText }
		component Card: Rectangle {
			id: one
			property string name: ""
			property string about: ""
			default property alias content: inside.data
			signal tapped(real x, real y)
			width: 366; height: 206; radius: 14; color: win.card
			border { width: 1; color: win.line }
			Text { x: 16; y: 12; text: one.name; color: win.ink; font { pixelSize: 15; weight: Font.Medium } }
			Say { x: 16; y: 32; width: parent.width - 32; elide: Text.ElideRight; text: one.about }
			TapHandler { onTapped: e => one.tapped(e.position.x - 16, e.position.y - 58) }
			Item { id: inside; x: 16; y: 58; width: parent.width - 32; height: parent.height - 72 }
		}
		// A slider. Its knob grows on a Spring.
		component Dial: Item {
			id: dial
			property string name: ""
			property real low: 0
			property real high: 1
			property real value: 0
			property int digits: 2
			width: 200; height: 34
			Say { text: dial.name }
			Say { anchors.right: parent.right; color: win.ink; text: dial.value.toFixed(dial.digits) }
			Rectangle { y: 24; width: parent.width; height: 4; radius: 2; color: win.line }
			Rectangle { y: 24; width: knob.x + 7; height: 4; radius: 2; color: win.accent }
			Rectangle {
				id: knob
				readonly property real at: (dial.value - dial.low) / (dial.high - dial.low)
				x: at * (dial.width - 14); y: 19; width: 14; height: 14; radius: 7; color: win.accent; scale: press.value
				Spring { id: press; to: area.pressed ? 1.3 : 1; feel: Water.drop; epsilon: 0.002 }
			}
			MouseArea {
				id: area
				anchors.fill: parent
				function set(x: real) { dial.value = dial.low + Math.max(0, Math.min(1, (x - 7) / (width - 14))) * (dial.high - dial.low); }
				onPressed: e => set(e.x)
				onPositionChanged: e => set(e.x)
			}
		}

		Item {
			anchors.fill: parent
			focus: true
			Keys.onSpacePressed: win.go()
			Keys.onEscapePressed: Qt.quit()

			Flow {
				x: 16; y: 16; width: 1130; spacing: 14

				Card {
					name: "Pool"; about: "Six boxes of one liquid. Click to separate and merge them"
					width: 746
					onTapped: win.go()
					Pool {
						id: pool
						anchors { fill: parent; margins: -14 }
						// Out one after another, as a wave.
						Wave { id: parts; count: 5; on: win.open; from: 0; gap: 0.05; feel: win.feel }
						function out(i: int): real { return parts.values[i] ?? 0; }
						readonly property real mid: width / 2
						reach: reach.value; volume: volume.value
						a: Qt.rect(mid - 130, 16, 260, 36); radiusA: 18
						b: Qt.rect(mid - 60 - 50 * out(0), 22 + 44 * out(0), 120 + 100 * out(0), 24 + 32 * out(0)); radiusB: 14
						c: Qt.rect(mid + 94 + 48 * out(1), 16, 36, 36); radiusC: 18; toneC: win.warm
						d: Qt.rect(mid - 130 - 48 * out(1), 16, 36, 36); radiusD: 18; toneD: win.fresh
						e: Qt.rect(mid + 94 + 98 * out(2), 16, 36, 36); radiusE: 18
						f: Qt.rect(mid - 130 - 98 * out(2), 16, 36, 36); radiusF: 18
						color: win.light ? "#ccd0da" : "#313244"; edge: win.light ? "#409ca0b0" : "#50cdd6f4"
						shade: win.light ? "#404c4f69" : "#90000000"
					}
				}
				Card {
					name: "Spring"; about: "Click anywhere, also while it is moving"
					onTapped: (x, y) => { ballX.to = x; ballY.to = Math.max(0, y); }
					Spring { id: ballX; to: 20; feel: win.feel }
					Spring { id: ballY; to: 60; feel: win.feel }
					Connections {
						target: win
						function onOpenChanged() { ballX.to = win.open ? 300 : 20; ballY.to = win.open ? 20 : 100; }
					}
					Rectangle {
						x: ballX.to - 14; y: ballY.to - 14; width: 28; height: 28; radius: 14
						color: "transparent"
						border { width: 1; color: win.line }
					}
					Rectangle { x: ballX.value - 12; y: ballY.value - 12; width: 24; height: 24; radius: 12; color: win.accent }
				}
				Card {
					id: drops
					name: "Drop and Bead"; about: "Click a place: the front hurries, the back follows"
					onTapped: x => win.step = Math.max(0, Math.min(8, Math.floor(x / 36)))
					readonly property int at: win.step % 9
					Repeater {
						model: 9
						Rectangle {
							required property int index
							x: index * 36 + 9; y: 21; width: 11; height: 11; radius: 5.5
							color: win.line
						}
					}
					Drop { id: bead; x: drops.at * 36; width: 30; height: 11; feel: win.feel; stretch: 0.55 }
					Bead { drop: bead; ink: win.accent; y: 20 }
					Drop { id: box; x: drops.at * 36; y: 60; width: 46; height: 34; feel: win.feel }
					Rectangle { x: box.left; y: box.top; width: box.wide; height: box.high; radius: 9; color: win.accent }
				}
				Card {
					id: places
					name: "Body"; about: "Click one: it grows, and pulls the others along"
					property int at: 3
					onTapped: x => at = Math.max(0, Math.min(8, Math.floor(x / 34)))
					Connections { target: win; function onOpenChanged() { places.at = win.open ? 7 : 1; } }
					Body { id: row; feel: win.feel; to: [0, 1, 2, 3, 4, 5, 6, 7, 8].map(i => i * 32 + (i > places.at ? 36 : 0)) }
					Repeater {
						model: 9
						Rectangle {
							required property int index
							x: row.values[index] ?? 0; y: 30; width: index === places.at ? 60 : 24
							height: 60; radius: 8
							color: index === places.at ? win.accent : win.line
						}
					}
				}
				Card {
					name: "Wave"; about: "Click one: they appear from there, and go back"
					onTapped: x => { wave.from = Math.max(0, Math.min(8, Math.floor(x / 37))); wave.on = !wave.on; }
					Wave { id: wave; count: 9; on: true; from: 4; gap: gap.value; feel: win.feel }
					Connections { target: win; function onOpenChanged() { wave.on = !win.open; } }
					Repeater {
						model: 9
						Rectangle {
							required property int index
							readonly property real part: wave.values[index] ?? 0
							x: index * 37; y: 28 + 26 * (1 - part); width: 30; height: 64; radius: 8
							opacity: Math.max(0, Math.min(1, part)); scale: 0.8 + 0.2 * part
							color: Water.mix(win.accent, win.warm, index / 8)
						}
					}
				}
				Card {
					name: "Hand"; about: "Drag it, throw it, pull it past the end"
					Spring { id: page; to: 1; epsilon: 0.001; feel: win.feel }
					Hand { id: hand; spring: page; gain: 1 / 110; low: 0; high: 2; give: 0.35 }
					Repeater {
						model: 3
						Rectangle {
							required property int index
							x: index * 110 + 6; y: 26; width: 100; height: 70; radius: 12
							color: "transparent"
							border { width: 1; color: win.line }
						}
					}
					Rectangle {
						x: page.value * 110 + 6; y: 26; width: 100; height: 70; radius: 12; color: win.accent
						Text {
							anchors.centerIn: parent
							text: Math.round(hand.speed) + "/s"
							color: win.card
							font { pixelSize: 13; features: ({ tnum: 1 }) }
						}
					}
					DragHandler {
						target: null
						onActiveChanged: active ? hand.take(activeTranslation.x)
							: hand.letGo(end => page.to = Math.max(0, Math.min(2, Math.round(end))))
						onActiveTranslationChanged: if (active) hand.moveTo(activeTranslation.x)
					}
					Connections { target: win; function onOpenChanged() { page.to = win.open ? 2 : 0; } }
				}
				Card {
					id: numbers
					name: "Roll and Tint"; about: "Click for another number and colour"
					property int n: 0
					onTapped: n++
					Connections { target: win; function onOpenChanged() { numbers.n++; } }
					Roll {
						y: 22
						text: ["9:59", "10:00", "10:01", "23:45"][numbers.n % 4]
						color: ink.value
						feel: win.feel
						font { pixelSize: 44; weight: Font.Medium; features: ({ tnum: 1 }) }
					}
					Roll {
						x: 170; y: 22
						text: [40, 45, 100, 7][numbers.n % 4] + "%"
						color: ink.value
						feel: win.feel
						font { pixelSize: 44; weight: Font.Medium; features: ({ tnum: 1 }) }
					}
					Tint { id: ink; to: [win.accent, win.warm, win.fresh, win.ink][numbers.n % 4] }
				}
				Card {
					id: held
					name: "Pond"; about: "Click to change its content: it takes that size"
					property int n: 1
					onTapped: n = (n + 1) % 4
					Connections { target: win; function onOpenChanged() { held.n = (held.n + 1) % 4; } }
					Rectangle { x: 0; y: 0; width: 70; height: 24; radius: 9; color: win.line }
					Pond {
						x: 0; y: 34; pad: 10; radius: 12; feel: win.feel
						open: held.n > 0; seed: Qt.rect(0, -34, 70, 24); seedRadius: 9
						color: win.light ? "#ccd0da" : "#313244"; edge: win.light ? "#409ca0b0" : "#50cdd6f4"
						holds: held.n === 2 ? squares : held.n === 3 ? words3 : words1
						Say { id: words1; text: "One line." }
						Grid {
							id: squares
							columns: 7
							spacing: 6
							Repeater {
								model: 14
								Rectangle {
									required property int index
									width: 24; height: 24; radius: 6
									color: Water.mix(win.accent, win.warm, index / 13)
								}
							}
						}
						Say { id: words3; text: "Something longer,\nover two lines of text." }
					}
				}
			}

			Row {
				x: 24; y: 688; spacing: 26
				Dial {
					id: speed
					name: "Speed"
					low: 0.05
					high: 1
					value: Number(Quickshell.env("SPEED") || 1)
					onValueChanged: Water.speed = value
				}
				Dial { id: settle; name: "Settle time, seconds"; low: 0.1; high: 1.5; value: 0.5 }
				Dial { id: swing; name: "Overshoot, share"; low: 0; high: 0.4; value: 0.06; digits: 3 }
				Dial { id: reach; name: "Pool: reach, pixels"; low: 0; high: 60; value: 30; digits: 0 }
				Dial { id: gap; name: "Wave: gap, seconds"; low: 0; high: 0.15; value: 0.04; digits: 3 }
			}
			Row {
				x: 24; y: 736; spacing: 26
				Dial { id: volume; name: "Pool: volume"; low: 0; high: 1; value: 1 }
				Rectangle {
					width: 200; height: 30; radius: 15; color: Water.reduced ? win.accent : win.line
					Text {
						anchors.centerIn: parent
						text: Water.reduced ? "Motion off" : "Motion on"
						color: Water.reduced ? win.card : win.ink
						font.pixelSize: 13
					}
					TapHandler { onTapped: Water.reduced = !Water.reduced }
				}
				Say { id: told; y: 8; color: win.ink; text: "At rest" }
				// Four times a second at most, and once more when it stops: a text that changed on
				// every step would add to what it measures.
				Connections {
					target: Water
					property real then: 0
					function onTicked() {
						const now = Date.now();
						if (now - then > 250 && Water.moving) {
							then = now;
							told.text = Water.moving + " moving · " + (1 / Water.pacer.beat).toFixed(0) + " steps a second";
						}
					}
					function onMovingChanged() { if (!Water.moving) told.text = "At rest"; }
				}
			}
		}

		// By itself, for tests/check.
		property int turns: 0
		Timer {
			running: Quickshell.env("GALLERY") === "play"
			repeat: true
			interval: (win.turns < 5 ? [900, 1500, 150, 1500, 1500][win.turns] : 2500) / Water.speed
			onTriggered: {
				if (win.turns++ < 5) win.go();
				else {
					console.log(Water.moving === 0 && !Water.clock.running ? "GALLERY at rest" : "GALLERY still moves: " + Water.moving);
					Qt.quit();
				}
			}
		}
	}
}
