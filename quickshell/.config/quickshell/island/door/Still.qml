import Quickshell
import Quickshell.Wayland
import QtQuick
import qs.seseragi

// One picture of the bird alone, awake and seen from the front, with nothing behind it:
// for still.sh, which sets SIZE, THEME and OUT. Drawing needs a window, so there is one
// of a single transparent pixel, below everything, until the picture is saved.
PanelWindow {
	id: win
	implicitWidth: 1; implicitHeight: 1
	color: "transparent"
	exclusionMode: ExclusionMode.Ignore
	mask: Region {}
	WlrLayershell.layer: WlrLayer.Background
	WlrLayershell.namespace: "door-still"
	readonly property int pixels: Number(Quickshell.env("SIZE"))
	readonly property string theme: Quickshell.env("THEME")
	Component.onCompleted: { Water.reduced = true; bird.still(); }
	Item {
		id: sheet
		x: 10
		width: win.pixels; height: width
		Bird {
			id: bird
			// The square is the logo's.
			size: sheet.width / 256; x: 128 * size; y: 202 * size
			mood: "awake"
			straight: true
			ground: false
			light: win.theme.endsWith("light")
			glow: ({ dark: "#fab387", light: "#fe640b", ukiyo: "#eea25e", "ukiyo-light": "#ee8a4a",
				"rose-pine": "#f6c177", "rose-pine-light": "#d7827e", gruvbox: "#e78a4e", "gruvbox-light": "#c35e0a" })[win.theme]
			// The light comes from above, a little from the right.
			lit: 1; sun: Qt.point(0.226, -0.974)
		}
	}
	// A moment, so that the screen's scale is known.
	Timer {
		running: true; interval: 400
		onTriggered: {
			// Without shaders there would be an empty picture.
			if (GraphicsInfo.api === GraphicsInfo.Software) { console.warn("STILL no shaders here"); Qt.quit(); return; }
			// On a scaled screen the picture would be larger: still.sh runs this again with the scale cancelled.
			if (Math.abs(win.devicePixelRatio - 1) > 0.001) { console.log("STILL scale", win.devicePixelRatio); Qt.quit(); return; }
			if (!sheet.grabToImage(g => {
				console.log("STILL saved", g.saveToFile(Quickshell.env("OUT")));
				Qt.callLater(Qt.quit);
			})) Qt.quit();
		}
	}
}
