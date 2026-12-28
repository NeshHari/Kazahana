import QtQuick
import qs
import qs.parts
import qs.seseragi

// The ways to leave, side by side, with one highlight under the selected one. Whatever ends something
// is armed by the first press: it turns red and says what a second one does. The card widens just
// enough to show that on one line, and the others shrink evenly. The words and the ground are the
// control centre's. The red is the card's own and not the highlight's, so it never runs to another.
Item {
	id: root
	property int at: 0
	property int sure: -1
	readonly property Item wants: keys
	// The selected card.
	readonly property Item chosen: each.count > at ? each.itemAt(at) : null
	readonly property var ways: Leaving.ways
	function go(i: int) {
		at = i;
		if (ways[i].twice && sure !== i) { sure = i; return; }
		if (ways[i].twice && !told) return;
		Desk.close();
		Leaving.go(ways[i]);
	}
	onAtChanged: sure = -1
	onSureChanged: { told = false; if (sure >= 0) { disarm.restart(); red.restart(); } else { disarm.stop(); red.stop(); } }
	// A second press counts only once the red has been seen, so a double click does not confirm.
	property bool told: false
	Timer { id: red; interval: 260; onTriggered: root.told = true }
	Timer { id: disarm; interval: 3000; onTriggered: root.sure = -1 }
	// Closing means no, even if it is opened again while still closing.
	Connections {
		target: Desk
		function onPanelChanged() { if (Desk.panel !== "power") root.sure = -1; if (Desk.panel === "quit") root.ask(); }
	}
	// Opened by Super+Shift+Q: on Log out, and already asking.
	property bool asking: false
	function ask() { if (asking) { at = 2; sure = 2; } }
	Component.onCompleted: ask()

	readonly property real gap: Theme.room.tight
	readonly property real whole: 5 * 138 + 4 * gap
	readonly property real high: 124
	// How wide each card is and where it begins, at rest.
	readonly property real big: sure >= 0 && each.count > sure ? Math.max(138, each.itemAt(sure).needs) : 138
	function wide(i: int): real { return i === sure ? big : (whole - 4 * gap - (sure < 0 ? 0 : big)) / (sure < 0 ? 5 : 4); }
	function start(i: int): real { let x = Theme.room.edge; for (let j = 0; j < i; j++) x += wide(j) + gap; return x; }
	implicitWidth: whole + 2 * Theme.room.edge
	implicitHeight: Theme.room.edge + high + 12 + 20 + Theme.room.edge

	Item {
		id: keys
		focus: true
		Keys.onPressed: e => {
			e.accepted = true;
			if (e.key === Qt.Key_Left || e.key === Qt.Key_Backtab || e.key === Qt.Key_H) root.at = (root.at + 4) % 5;
			else if (e.key === Qt.Key_Right || e.key === Qt.Key_Tab || e.key === Qt.Key_L) root.at = (root.at + 1) % 5;
			// Holding it down is one press.
			else if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(e.key)) { if (!e.isAutoRepeat) root.go(root.at); }
			else if (e.key === Qt.Key_Escape) Desk.close();
			else e.accepted = false;
		}
	}
	Resting { id: pointer }
	Honey { under: each.count > root.at ? each.itemAt(root.at) : null; colour: Theme.picked }
	Repeater {
		id: each
		model: root.ways
		Press {
			id: way
			aloud: root.sure === index ? modelData.twice + ". " + Leaving.cost : modelData.called
			required property var modelData
			required property int index
			readonly property bool on: root.at === index
			readonly property bool asks: root.sure === index
			readonly property real needs: Math.ceil(Math.max(asked.implicitWidth, cost.implicitWidth)) + 2 * Theme.room.card
			x: from.value; y: Theme.room.edge; width: broad.value; height: root.high; radius: Theme.round.card
			Spring { id: from; to: root.start(way.index); feel: Water.drop }
			Spring { id: broad; to: root.wide(way.index); feel: Water.drop }
			lit: asks ? Theme.red : "transparent"; full: asks; warns: asks
			area.onPositionChanged: e => { if (pointer.moved(way.area, e)) root.at = index; }
			onPressed: e => { if (e.button === Qt.LeftButton) root.go(index); }
			Spring { id: ask; to: way.asks ? 1 : 0; feel: Water.still; epsilon: 0.004 }
			Symbol {
				anchors.horizontalCenter: parent.horizontalCenter; y: 24; height: 36
				size: 34
				text: way.modelData.symbol
				color: Theme.mix(way.on ? Theme.mark : Theme.soft, Theme.base, ask.value)
			}
			Title {
				anchors.horizontalCenter: parent.horizontalCenter; y: 76; height: 24
				width: Math.min(implicitWidth, root.wide(way.index) - 8)
				text: way.modelData.called; opacity: Math.max(0, 1 - 2.5 * ask.value); visible: opacity > 0
			}
			// The question does not move: the widening card uncovers it.
			Item {
				anchors.fill: parent
				clip: way.width < way.needs
				opacity: Math.max(0, Math.min(1, 1.67 * ask.value - 0.67)); visible: opacity > 0
				Title {
					id: asked; anchors.horizontalCenter: parent.horizontalCenter; y: 67; height: 24
					text: way.modelData.twice ?? ""
					color: Theme.base
				}
				Label {
					id: cost; anchors.horizontalCenter: parent.horizontalCenter; y: 92; height: 18
					text: Leaving.cost
					color: Theme.base
				}
			}
		}
	}
	Hints {
		anchors.horizontalCenter: parent.horizontalCenter
		y: Theme.room.edge + root.high + 12
		keys: [
			["← →", "Choose"], ["Enter", root.sure >= 0 ? "Yes, " + root.ways[root.sure].called.toLowerCase() : root.ways[root.at].called],
			["Esc", root.sure >= 0 ? "No, close" : "Close", () => Desk.close()]
		]
	}
}
