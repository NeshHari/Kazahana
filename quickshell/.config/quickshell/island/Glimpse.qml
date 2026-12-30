import QtQuick
import Quickshell.Io
import qs
import qs.parts

// A live miniature of a window, with its program's icon in the corner. The compositor gives the
// picture by the window's identifier (`shot`), even for a window on a hidden workspace. It is
// kept in memory only, as long as the preview is open. A niri older than 26.12 takes no pictures
// of windows; there, and until the first picture comes, the icon stands in the middle.
Item {
	id: root
	property var win: null
	// Pictures are only taken while this is true.
	property bool shown: false
	readonly property string shot: win?.shot ?? ""
	readonly property bool seen: picture.there
	property string image: ""
	// How many dots of it are one of the window's.
	property real fine: 1

	function take() {
		if (!shown || !shot || camera.running || !width) return;
		// As fine as it is drawn, on this screen.
		const dots = Dots.of(root), part = Math.min(dots, dots * width / Math.max(1, win.w ?? 700));
		camera.of = shot; camera.fine = part;
		camera.command = ["bash", "-o", "pipefail", "-c", 'grim -T "$1" -s "$2" -l 1 - | base64 -w0', "glimpse", shot, part.toFixed(3)];
		camera.running = true;
	}
	// The last picture of this window, if it is still kept.
	function recall() { const last = shown ? Glimpses.of(shot) : null; fine = last?.fine ?? 1; image = last?.image ?? ""; }
	onShownChanged: if (shown) take(); else image = ""
	onShotChanged: { recall(); take(); }
	onWidthChanged: if (!image) take()
	Component.onCompleted: { recall(); take(); }
	Timer { interval: 1000; repeat: true; running: root.shown && root.shot !== ""; onTriggered: root.take() }

	Process {
		id: camera
		property string of: ""
		property real fine: 1
		stdout: StdioCollector { id: pixels; waitForEnd: true }
		onExited: code => {
			if (!root.shown || of !== root.shot) { root.take(); return; }
			if (code || !pixels.text) return;
			root.fine = fine;
			root.image = "data:image/png;base64," + pixels.text;
			Glimpses.keep(of, root.image, fine);
		}
	}
	Clip {
		anchors { fill: parent; margins: 1 }
		radius: 3
		color: "transparent"
		visible: root.seen
		Likeness {
			id: picture
			anchors.fill: parent
			source: root.image; fine: root.fine; part: root.width / Math.max(1, root.win?.w ?? 700)
		}
	}
	AppIcon {
		readonly property real most: Math.min(28, root.height * 0.5)
		app: root.win?.app ?? ""
		width: root.seen ? Math.min(16, most) : most; height: width
		x: root.seen ? root.width - width - 4 : (root.width - width) / 2
		y: root.seen ? root.height - height - 4 : (root.height - height) / 2
	}
}
