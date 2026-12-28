import QtQuick
import Quickshell
import Quickshell.Wayland
import "effects"

// What each effect costs this graphics card, in milliseconds a frame at 1920x1080, each at
// the size it has in the island:
//
//     ONE=/a.png TWO=/b.png qs -p seseragi/effects-bench.qml
//
// One effect alone is too quick to measure. So copies of it are drawn into a layer of that
// size, more and more until they take 40 ms, and the time of an empty layer is taken off.
// The time runs until the card is done, so the processor's work is in it as well. It takes
// about half a minute. ONLY="ooze,ripple" measures only those.
ShellRoot {
	PanelWindow {
		id: win
		anchors { top: true; bottom: true; left: true; right: true }
		exclusionMode: ExclusionMode.Ignore
		WlrLayershell.layer: WlrLayer.Overlay
		color: "black"
		Image { id: a; source: "file://" + Quickshell.env("ONE"); visible: false; sourceSize: Qt.size(1920, 1080) }
		Image { id: b; source: "file://" + Quickshell.env("TWO"); visible: false; sourceSize: Qt.size(1920, 1080) }
		Image { id: small; source: a.source; visible: false; width: 240; height: 135; sourceSize: Qt.size(240, 135) }
		// Goes to and fro, so that every copy is new in every frame.
		property real t: 0
		property int step: 0
		readonly property var only: (Quickshell.env("ONLY") || "").split(",").filter(x => x)
		readonly property var jobs: [
			["nothing", none], ["glass", glass], ["depth", depth], ["sheen", sheen], ["behind", behind], ["touch", touch], ["glow", glow],
			["trail", trail], ["arrival", arrival], ["ooze", ooze], ["pool", pool], ["pool of eleven", eleven], ["pond", pond],
			["honey", honeyed], ["uneri", uneri], ["brim", brim], ["ripple", ripple], ["wash", wash], ["plunge", plunge],
			["even veil", veil]
		].filter(j => !only.length || j[0] === "nothing" || only.includes(j[0]))
		property int job: 0
		property int copies: 1
		property var times: []
		property real empty: 0
		Component { id: none; Item { } }
		Component { id: veil; Rectangle { width: 1920; height: 1080; color: "black"; opacity: 0.2 + 0.1 * win.t } }
		Component {
			id: glass
			Glass {
				width: 700; height: 480
				box: Qt.rect(30, 30, 640, 420)
				other: Qt.rect(280, 24, 120, 34)
				otherRadius: 16
				picture: small
				seen: Qt.rect(-600, -8, 1920, 1080)
				velocity: Qt.point(0, 3000 * win.t)
			}
		}
		Component {
			id: depth
			Item { Item { id: it; x: 60; y: 60; width: 640; height: 420 } Depth { of: it; velocity: Qt.point(0, 3000 * win.t) } }
		}
		Component {
			id: sheen
			ShaderEffect {
				width: 640; height: 420
				property real part: win.t
				property real radius: 16
				property real wide: 128
				property real strength: 0.1
				property size area: Qt.size(width, height)
				property color color: "white"
				vertexShader: Qt.resolvedUrl("shaders/plain.vert.qsb")
				fragmentShader: Qt.resolvedUrl("effects/shaders/sheen.frag.qsb")
			}
		}
		Component { id: behind; Behind { width: 1920; height: 1080; part: win.t } }
		Component {
			id: touch
			ShaderEffect {
				width: 472; height: 84
				property real radius: 12
				property real held: win.t
				property real speed: 660
				property real life: 0.62
				property real night: 1
				property size area: Qt.size(width, height)
				property point spot: Qt.point(60, 20)
				property vector4d one: Qt.vector4d(60, 20, 0.6 * win.t, 1)
				property vector4d two: Qt.vector4d(300, 40, 0.3, 1)
				property vector4d three: Qt.vector4d(0, 0, -1, 0)
				property color color: "white"
				vertexShader: Qt.resolvedUrl("shaders/plain.vert.qsb")
				fragmentShader: Qt.resolvedUrl("effects/shaders/touch.frag.qsb")
			}
		}
		Component {
			id: glow
			Item { Item { id: chosen; x: 40; y: 40; width: 148; height: 44 } Glow { of: chosen; strength: 0.3 + 0.1 * win.t } }
		}
		Component {
			id: trail
			Item { Item { id: bead; x: 200; y: 40; width: 60; height: 12 } Trail { of: bead; velocity: Qt.point(1500 + 1000 * win.t, 0) } }
		}
		Component {
			id: arrival
			Arrival {
				id: heap; width: 220
				Component.onCompleted: { land(110, 620, 0.9); }
				Connections { target: win; function onStepChanged() { heap.active = true; heap.clock = 0.5 * win.t; } }
			}
		}
		Component {
			id: ooze
			Ooze {
				id: honey
				diameter: 296
				x: 352; y: 352
				lean: Qt.point(900, 200)
				picture: a
				pictureRect: Qt.rect(100 - x, 100 - y, 800, 800)
				basin: pictureRect
				ink: "#80cba6f7"
				Component.onCompleted: start(0.7)
				Connections { target: win; function onStepChanged() { honey.active = true; honey.clock = 0.13 + 0.35 * win.t; } }
			}
		}
		Component { id: pool; Liquid { } }
		Component { id: eleven; Liquid { more: [0, 1, 2, 3, 4].map(i => Qt.rect(300, 135 + 66 * i, 300, 60)); moreRadius: 16 } }
		// Held by its middle, so that its size changes in every frame.
		Component {
			id: pond
			Item {
				Pond {
					x: 40; y: 40; radius: 14
					color: "#1e1e2e"
					edge: "#40cdd6f4"
					shade: "#90000000"
					flows: false
					wide: 270 + 10 * Math.round(2 * win.t)
					high: 190
					Item { }
				}
			}
		}
		Component {
			id: honeyed
			Item {
				Pour { id: pour; Component.onCompleted: { go(20, 20, 41, 32, 9); jump(); } }
				Poured { pour: pour; color: "#cba6f7"; glow: 0.4 }
				Connections { target: win; function onStepChanged() { pour.hold(20, 120 + 20 * win.t, 20, 32, 9, 41, true, 0.7); } }
			}
		}
		Component { id: uneri; Uneri { width: 1920; height: 1080; sounds: 1; bass: 0.6; level: 0.6; flow: 3 * win.t } }
		Component {
			id: brim
			Brim {
				width: 260; height: 32
				value: 0.6
				Connections {
					target: win
					function onStepChanged() { hear(JSON.stringify([0.6, 0.6, 0, ...Array(32).fill(0.3 + 0.3 * win.t)])); }
				}
			}
		}
		Component {
			id: ripple
			Ripple { width: 1920; height: 1080; before: a; after: b; soft: small; bend: 0.014; part: 0.2 + 0.6 * win.t }
		}
		Component {
			id: wash
			Wash {
				id: w; width: 1920; height: 1080
				before: a
				// The ring as it runs out, from a little after the drop let go to a little before the corners.
				function run() { now = Object.assign({}, now, { ring: Object.assign({}, now.ring, { t: 0.08 + 0.2 * win.t }) }); }
				Component.onCompleted: { flow(Qt.point(960, 20), "#cba6f7", false); stop(); run(); }
				Connections { target: win; function onStepChanged() { w.run(); } }
			}
		}
		Component {
			id: plunge
			Plunge {
				id: p; width: 1920; height: 1080
				Component.onCompleted: { press("#cba6f7"); }
				Connections {
					target: win
					function onStepChanged() {
						p.active = true;
						p.now = {
							drop: null, pressed: 1,
							landings: [{ t: 0.08 + 0.4 * win.t, colour: [0.8, 0.65, 0.97, 1], size: 0.075, turn: 4, by: true }]
						};
					}
				}
			}
		}

		// The island with an open panel, a drop below its pill and one at either end.
		component Liquid: Pool {
			width: 900; height: 510; reach: 26; color: "#f01e1e2e"; edge: "#29cdd6f4"; shade: "#8c000000"; shadeSize: 34; shadeDrop: 10
			a: Qt.rect(360, 30, 180, 34); radiusA: 16; b: Qt.rect(300, 66 + 6 * win.t, 300, 60); radiusB: 16
			d: Qt.rect(550, 30, 34, 34); radiusD: 17; e: Qt.rect(316, 30, 34, 34); radiusE: 17
		}

		Item {
			id: board
			width: 1920; height: 1080; layer.enabled: true
			// Changes in every frame, so that the board is drawn again even with nothing on it.
			Rectangle { width: 2; height: 2; color: "white"; x: win.t }
			Repeater { model: win.copies; Loader { sourceComponent: win.jobs[win.job][1] } }
		}
		// One round: new values, the board drawn, and a few pixels of it read back.
		// Reading back waits for the card; a frame by itself does not.
		property double began: 0
		function round() {
			step++; t = 0.5 + 0.5 * Math.sin(step * 0.37);
			began = Date.now();
			board.grabToImage(() => { times.push(Date.now() - began); next.start(); }, Qt.size(16, 9));
		}
		Timer { id: next; interval: 0; onTriggered: win.judge() }
		Timer {
			interval: 500
			running: a.status === Image.Ready && b.status === Image.Ready && small.status === Image.Ready
			onTriggered: win.round()
		}
		function judge() {
			if (times.length < 14) { round(); return; }
			const all = times.slice(4).sort((x, y) => x - y), mid = (all[4] + all[5]) / 2;
			times = [];
			if (job > 0 && mid - empty < 40 && copies < 512) { copies *= mid - empty < 8 ? 4 : 2; round(); return; }
			if (job === 0) empty = mid;
			const seen = mid > empty * 1.4;
			console.log(
				"COST", jobs[job][0],
				!job ? mid.toFixed(1) : seen ? ((mid - empty) / copies).toFixed(3) : "under " + (mid / copies).toFixed(3), "ms,", copies,
				"copies, a round", mid.toFixed(1), "ms"
			);
			copies = 8;
			if (job + 1 < jobs.length) { job++; round(); } else Qt.quit();
		}
	}
}
