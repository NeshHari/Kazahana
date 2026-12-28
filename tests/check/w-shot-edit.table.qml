// Measures how long the screenshot editor takes for a step, with fifty marks on a picture of
// 3840x2160. w-shot-edit runs this as shell.qml in a copy of the island. The lines with FIFTY
// give the island's own work for one movement of the pointer, in milliseconds, the median and
// the worst of a hundred, then the frames per second meanwhile, and the frames in a second of rest.
import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.shot

ShellRoot {
	PanelWindow {
		id: window
		anchors { top: true; bottom: true; left: true; right: true }
		exclusionMode: ExclusionMode.Ignore
		WlrLayershell.layer: WlrLayer.Overlay
		color: "transparent"
		Draw {
			id: draw; anchors.fill: parent
			file: Quickshell.env("TABLE_FILE")
			dense: 2
			part: Qt.rect(0, 0, width, height)
			drawing: true
		}
		Over { draw: draw; anchors.fill: parent }
		Item { id: probe; anchors.fill: parent }
		readonly property var shown: probe.Window.window
		Connections { target: window.shown; function onFrameSwapped() { play.frames++; } }
		Timer {
			id: play
			property int frames: 0
			property int step: -1
			property int stage: 0
			property var took: []
			property real began: 0
			readonly property var stages: ["a box pulled", "a marker pulled", "a hidden part pulled", "a line of the pen", "an arrow moved"]
			interval: 1; repeat: true; running: draw.ready && draw.width > 100
			function fill() {
				const kinds = ["arrow", "box", "pen", "marker", "text", "number", "hide", "light", "lens", "ruler"];
				for (let i = 0; i < 50; i++) {
					let kind = kinds[i % kinds.length];
					if (kind === "light" && i > 30) kind = "arrow";
					const x = 60 + (i % 10) * 180, y = 60 + Math.floor(i / 10) * 180;
					draw.add(kind, { x: x, y: y, text: kind === "text" ? "Words " + i : "" });
					if (kind === "pen") {
						for (let k = 0; k < 40; k++) draw.change(draw.item.along(Qt.point(x + k * 3, y + 30 * Math.sin(k / 5))));
						draw.change(draw.item.ended());
					}
					else if (kind !== "text" && kind !== "number")
						draw.change(draw.item.drawn(Qt.point(x, y), Qt.point(x + 110, y + 70), false));
					draw.settle();
				}
			}
			onTriggered: {
				if (step < 0) { fill(); console.log("there are", draw.marks.length); step = 0; interval = 600; return; }
				interval = 16;
				if (stage >= stages.length) {
					step++;
					// First the last movement gets time to be shown.
					if (step === 1) { interval = 600; return; }
					if (step === 2) { console.log("NOW at rest"); frames = 0; interval = 1000; return; }
					console.log("FIFTY at rest: " + frames + " frames in a second"); Qt.quit(); return;
				}
				if (step === 0) {
					console.log("NOW " + stages[stage]); took = []; frames = 0; began = Date.now();
					if (stage < 4) draw.add(["box", "marker", "hide", "pen"][stage], { x: 300, y: 300 });
					else draw.choose(1);
				}
				const at = performance_();
				const p = Qt.point(300 + step * 6, 300 + (stage === 1 ? 0 : 120 * Math.sin(step / 12) + step * 2));
				if (stage < 3) draw.change(draw.whole(draw.item.drawn(Qt.point(300, 300), draw.snapped(p, false), false)));
				else if (stage === 3) for (let k = 0; k < 4; k++) draw.change(draw.item.along(Qt.point(p.x + k * 1.5, p.y + k)));
				else {
					const by = draw.slid(draw.item.box, Qt.point(2, 1), false);
					draw.change({ x: draw.current.x + by.x, y: draw.current.y + by.y }, "drag");
				}
				took.push(performance_() - at);
				if (++step < 100) return;
				if (stage === 3) draw.change(draw.item.ended());
				draw.settle();
				const all = took.slice().sort((a, b) => a - b);
				console.log(
					"FIFTY " + stages[stage] + ": " + all[50].toFixed(1) + " ms, worst " + all[99].toFixed(1) + "; "
					+ Math.round(frames * 1000 / (Date.now() - began)) + " frames/s without a graphics card"
				);
				stage++; step = 0;
			}
			function performance_(): real { return Date.now(); }
		}
	}
}
