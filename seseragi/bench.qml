import QtQuick
import Quickshell
import Quickshell.Wayland

// How long frames take while idle and while a wallpaper ripples, four seconds each, in a
// window over the whole screen:
//
//     QSG_RENDER_LOOP=basic ONE=file:///a.png TWO=file:///b.png qs -p seseragi/bench.qml
//
// The basic render loop draws on the same thread as the clock, so a frame that
// takes long to draw makes the next one late, and shows in the numbers.
ShellRoot {
	PanelWindow {
		id: win
		anchors { top: true; bottom: true; left: true; right: true }
		exclusionMode: ExclusionMode.Ignore
		WlrLayershell.layer: WlrLayer.Overlay
		color: "transparent"
		property string phase: "idle"
		property var times: ({ idle: [], ripple: [] })
		Image { id: a; source: Quickshell.env("ONE"); visible: false }
		Image { id: b; source: Quickshell.env("TWO"); visible: false }
		Ripple {
			id: ripple; anchors.fill: parent; visible: win.phase === "ripple"
			before: a; after: b; soft: b; had: 1; at: Qt.point(0.5, 0.02)
			NumberAnimation on part { running: win.phase === "ripple"; from: 0; to: 0.98; duration: 1660; loops: Animation.Infinite }
		}
		Rectangle {
			width: 4; height: 4
			color: "#01000000"
			x: Math.random()
			NumberAnimation on x { from: 0; to: 1; duration: 1000; loops: Animation.Infinite }
		}
		FrameAnimation {
			running: true
			onTriggered: { if (frameTime > 0) win.times[win.phase].push(frameTime * 1000); }
		}
		function report(name) {
			const t = times[name].slice(5).sort((x, y) => x - y);
			const mean = t.reduce((s, x) => s + x, 0) / Math.max(1, t.length);
			console.log(
				"BENCH", name, "frames", t.length, "mean", mean.toFixed(1), "ms  p95", (t[Math.floor(t.length * 0.95)] ?? 0).toFixed(1),
				"ms"
			);
		}
		Timer { interval: 4000; running: true; onTriggered: { win.report("idle"); win.phase = "ripple"; last.start(); } }
		Timer { id: last; interval: 4000; onTriggered: { win.report("ripple"); Qt.quit(); } }
	}
}
