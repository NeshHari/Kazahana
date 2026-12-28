import QtQuick
import qs
import qs.parts
import qs.seseragi

// "Keep this size?", after everything has become larger or smaller (Sizes.qml). Who cannot read it, or cannot
// reach it, has to do nothing: the water runs out, and the old size is back.
Item {
	id: root
	readonly property Item wants: root
	readonly property Item chosen: null
	// What it says stays while it closes.
	property string from: ""
	property int rest: Sizes.patience
	function count() { if (Sizes.asking) rest = Math.max(0, Math.ceil(Sizes.patience - (Date.now() - Sizes.since) / 1000)); }
	// Opened with nothing to ask, there is only the panel to close.
	function answer(yes: bool) { if (Sizes.asking) Sizes.answer(yes); else Desk.close(); }
	Component.onCompleted: { Click.panel = root; from = Sizes.called(Sizes.from); count(); }
	Component.onDestruction: if (Click.panel === root) Click.panel = null
	Timer { running: Sizes.asking; interval: 200; repeat: true; onTriggered: root.count() }
	Keys.onPressed: e => {
		e.accepted = true;
		if (e.key === Qt.Key_Escape) root.answer(false);
		else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { if (!e.isAutoRepeat) root.answer(true); }
		else e.accepted = false;
	}

	readonly property real side: Theme.room.edge + 6
	implicitWidth: 440
	implicitHeight: 152
	Ring {
		id: glass
		x: root.side; y: 20; width: 56; height: 56
		water: "clock"; value: root.rest / Sizes.patience; on: Sizes.asking; last: root.rest <= 4
		Label { anchors.centerIn: parent; text: root.rest; font { pixelSize: Theme.type.lead; weight: Font.Medium; features: ({ tnum: 1 }) } }
	}
	Column {
		anchors.verticalCenter: glass.verticalCenter
		x: root.side + 72; width: root.width - x - root.side; spacing: 2
		Title { width: parent.width; size: Theme.type.title; text: "Keep this size?" }
		Label { width: parent.width; text: "Without an answer it goes back to " + root.from; color: Theme.soft }
	}
	Row {
		anchors { right: parent.right; rightMargin: root.side; bottom: parent.bottom; bottomMargin: 20 }
		spacing: Theme.room.gap
		Button { objectName: "size back"; text: "Go back"; key: "Esc"; onPressed: root.answer(false) }
		Button { objectName: "size keep"; text: "Keep it"; key: "Enter"; primary: true; onPressed: root.answer(true) }
	}
}
