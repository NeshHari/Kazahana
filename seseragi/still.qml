import Quickshell
import QtQuick

// Draws a living scene as a still picture, with the same shader: the picture that the
// wallpaper picker, the lock and the login screen show, and that the scene begins with.
//
//     SCENE=yoake LIGHT=1 DRESS=0 SIZE=3840x2400 OUT=yoake.png qs -p seseragi/still.qml
//
// STATE sets the shader's own numbers, to look at one moment of its motion:
//
//     STATE="wakeAmt=1 parallax=-0.4"
//
// parts=3 draws the meadow in tiles of a third the size (seseragi/shaders/tiles.glsl). The picture must be the same.
FloatingWindow {
	id: win
	readonly property var size: (Quickshell.env("SIZE") || "3840x2400").split("x").map(Number)
	readonly property var state: {
		const all = {};
		for (const s of (Quickshell.env("STATE") || "").split(" ")) {
			const [name, value] = s.split("=");
			if (value) all[name] = Number(value);
		}
		return all;
	}
	implicitWidth: 480; implicitHeight: 300
	ShaderEffect {
		id: scene
		width: win.size[0]; height: win.size[1]
		readonly property real light: Quickshell.env("LIGHT") === "1" ? 1 : 0
		readonly property real dress: Number(Quickshell.env("DRESS") || 0)
		readonly property real quality: win.state.quality ?? 1
		readonly property size area: Qt.size(width, height)
		readonly property point origin: Qt.point(win.state.x ?? 0.5, win.state.y ?? 0.5)
		readonly property real mistFlow: win.state.mistFlow ?? 0
		readonly property real parallax: win.state.parallax ?? 0
		readonly property real partAmt: win.state.partAmt ?? 0
		readonly property real wakeAmt: win.state.wakeAmt ?? 0
		readonly property real sunShift: win.state.sunShift ?? 0
		readonly property real windBias: win.state.windBias ?? 0
		// As in LivingScene.qml.
		readonly property bool tiled: Quickshell.env("SCENE") === "susuki"
		mesh: tiled ? tiles : Qt.size(1, 1)
		GridMesh { id: tiles; readonly property int parts: win.state.parts ?? 1; resolution: Qt.size(64 * parts, 40 * parts) }
		vertexShader: tiled ? Qt.resolvedUrl("shaders/susuki.vert.qsb") : Qt.resolvedUrl("shaders/plain.vert.qsb")
		fragmentShader: Qt.resolvedUrl("shaders/" + Quickshell.env("SCENE") + ".frag.qsb")
	}
	Timer {
		running: true; interval: 300
		onTriggered: scene.grabToImage(shot => {
			console.log(shot.saveToFile(Quickshell.env("OUT")) ? "SAVED" : "FAILED", Quickshell.env("OUT"));
			Qt.quit();
		}, Qt.size(win.size[0], win.size[1]))
	}
}
