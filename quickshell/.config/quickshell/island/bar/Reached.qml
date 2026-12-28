import QtQuick
import qs
import qs.parts
import qs.panels

// Watari (渡り, the crossing) is over: the desktop one has come to, large, with its face and what it is
// like. It hangs below the island for a moment; its name stays in the bar. With `to` it is the other end
// of the way: the desktop that is starting, in the picture that stands until it is there.
Item {
	id: root
	property bool upright: false
	property string to: ""
	readonly property var its: to ? Desk.desks.find(d => d.name === to) ?? null : Desk.its
	readonly property string called: its?.title ?? (to || Desk.kind)
	implicitWidth: 115 + Math.max(name.implicitWidth, about.implicitWidth) + 24
	implicitHeight: 82
	DesktopFace {
		x: 11; y: 11; width: 92; height: 60
		name: root.to || Desk.kind
		tone: Theme.accent
		on: moved
		property bool moved: false
		Component.onCompleted: Qt.callLater(() => moved = true)
	}
	Title { id: name; x: 119; y: 12; height: 34; size: 26; text: root.to ? "Starting " + root.called + "…" : root.called }
	Label { id: about; x: 119; y: 47; height: 20; text: root.its?.about ?? ""; color: Theme.soft; visible: root.to === "" }
	Meter {
		id: way
		visible: root.to !== ""
		x: 119; y: 54; width: name.implicitWidth; implicitHeight: 6
		stuff: "stream"; colour: Theme.accent
		Component.onCompleted: Qt.callLater(() => way.value = 0.4)
	}
}
