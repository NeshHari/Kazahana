//@ pragma Env QT_QUICK_CONTROLS_STYLE=Basic
// "Live demo": a window of the desktop that is filmed, and not something laid over the film. That is seen, for it can be taken with
// the pointer: it begins on the title picture, is carried to a corner and stays there. As large as the keycaster's capsules, in one
// red whatever the theme is, with a dot that pulses softly. keys.py starts and ends it; the file film-label says where it is, because it is
// started anew on each of the three desktops: "free", "right" once it has been put down, "up" while the dock of deep focus is below it, or "away": then it goes softly, before the file itself does.
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick

ShellRoot {
	id: root
	property bool docked: true
	property bool gone: false
	// How far above its corner it is.
	property real lift: 0
	Behavior on lift { NumberAnimation { duration: 320; easing.type: Easing.OutCubic } }
	FileView {
		id: where
		path: Quickshell.env("XDG_RUNTIME_DIR") + "/film-label"
		blockLoading: true
		watchChanges: true
		onFileChanged: reload()
		onLoaded: {
			const now = text().trim();
			if (now === "away") root.gone = true;
			else { root.docked = now !== "free"; root.lift = now === "up" ? 62 : 0; }
		}
	}
	// On the title it is this much larger, so that it is read on a phone; put down, it is as large as the keys.
	// The title picture keeps 136 of its 1440 dots free for it: 1.85 at a scale of 1.6667, 1.55 at 2.
	readonly property real large: Math.max(1, free.height * 136 / 1440 / 44)
	component Plate: Rectangle {
		property bool held: false
		// How large it is now, and how wide once it is as large as the keys.
		property real big: 1
		readonly property real small: words.implicitWidth / big + 60
		width: small * big; height: 44 * big; radius: 22 * big
		color: "#f38ba8"; border { width: 1; color: "#e64553" }
		scale: held ? 1.08 : 1
		Behavior on scale { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
		// Only the dot pulses. The plate stays opaque, or what lies behind it shines through with each beat.
		property real beat: 1
		SequentialAnimation on beat {
			loops: Animation.Infinite
			NumberAnimation { to: 0; duration: 700; easing.type: Easing.InOutSine }
			NumberAnimation { to: 1; duration: 700; easing.type: Easing.InOutSine }
		}
		// Away: it goes softly, wherever it is.
		opacity: root.gone ? 0 : 1
		Behavior on opacity { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
		Rectangle {
			x: 18 * parent.big; anchors.verticalCenter: parent.verticalCenter
			width: 13 * parent.big; height: width; radius: width / 2
			color: "#11111b"
			opacity: 0.25 + 0.75 * parent.beat
		}
		Text {
			id: words; x: 41 * parent.big; anchors.verticalCenter: parent.verticalCenter
			text: "LIVE DEMO"
			color: "#11111b"
			font { family: "Nunito"; letterSpacing: 0.04 * font.pixelSize; pixelSize: Math.round(23 * words.parent.big); weight: Font.Bold }
		}
	}
	// While it is free it may be anywhere, so its window is the whole screen; only the plate takes the pointer.
	PanelWindow {
		id: free
		visible: !root.docked || over.running
		anchors { left: true; right: true; top: true; bottom: true }
		color: "transparent"; exclusionMode: ExclusionMode.Ignore
		mask: Region { item: loose }
		WlrLayershell.layer: WlrLayer.Overlay; WlrLayershell.namespace: "film-label"
		Plate {
			id: loose
			big: root.large
			x: (free.width - width) / 2; y: free.height * 0.826 - height / 2
			held: hand.active
			HoverHandler { cursorShape: hand.active ? Qt.ClosedHandCursor : Qt.OpenHandCursor }
			DragHandler {
				id: hand
				// Near the corner it goes there by itself.
				onActiveChanged: if (!active && loose.x + loose.width > free.width * 0.8 && loose.y > free.height * 0.75) loose.settle()
			}
			// Its right and its lower edge are led to the corner, for it grows small meanwhile: so no part of it leaves the screen.
			property real edge: 0
			property real low: 0
			function settle() {
				edge = x + width; low = y + height;
				x = Qt.binding(() => loose.edge - loose.width); y = Qt.binding(() => loose.low - loose.height);
				home.start();
			}
			ParallelAnimation {
				id: home
				NumberAnimation { target: loose; property: "edge"; to: free.width - 20; duration: 260; easing.type: Easing.OutBack }
				NumberAnimation { target: loose; property: "low"; to: free.height - 20; duration: 260; easing.type: Easing.OutBack }
				NumberAnimation { target: loose; property: "big"; to: 1; duration: 260; easing.type: Easing.OutCubic }
				onFinished: { where.setText("right"); over.start(); root.docked = true; }
			}
		}
	}
	// The large window stays until the small one stands there, or the label is gone for two pictures.
	Timer { id: over; interval: 150 }
	// In its corner it has a window no larger than itself, so that nothing else has to be drawn for it.
	PanelWindow {
		visible: root.docked
		anchors { right: true; bottom: true }
		margins { right: 20; bottom: 20 + root.lift }
		implicitWidth: put.width; implicitHeight: put.height
		color: "transparent"; exclusionMode: ExclusionMode.Ignore
		mask: Region {}
		WlrLayershell.layer: WlrLayer.Overlay; WlrLayershell.namespace: "film-label"
		Plate { id: put }
	}
}
