import QtQuick
import qs
import qs.parts
import qs.seseragi

// The ways to leave, side by side. The first press arms one that ends the session: it says
// what a second press does, and takes the room for that from the others. Each keeps the
// width of its own words, so nothing is cut.
//   Leave { width: 740; height: 60; armed: root.armed }
Item {
	id: root
	property string armed: ""
	readonly property var ways: Leaving.ways
	readonly property int at: ways.findIndex(w => w.name === armed)
	readonly property real gap: 4
	readonly property real room: width - gap * (ways.length - 1)
	// The width each needs, and what is left over for each.
	function needs(i: int): real {
		const spot = each.count > i ? each.itemAt(i) : null;
		return !spot ? 0 : i === at ? spot.asking : spot.named;
	}
	readonly property real spare: {
		let r = room;
		for (let i = 0; i < ways.length; i++) r -= needs(i);
		return r / (at < 0 ? ways.length : ways.length - 1);
	}
	function wide(i: int): real { return at < 0 ? room / ways.length : i === at ? needs(i) : needs(i) + spare; }
	// The cross in the armed one was pressed.
	signal no()
	readonly property alias lit: leaveLit
	Honey { id: near; anchors.fill: parent }
	Honey { id: leaveLit; anchors.fill: parent }
	Row {
		height: parent.height; spacing: root.gap
		Repeater {
			id: each
			model: root.ways
			Spot {
				id: spot
				required property var modelData
				required property int index
				readonly property bool asks: root.at === index
				name: modelData.name; honey: near; light: leaveLit
				aloud: asks ? question : modelData.called
				width: wide.value; height: root.height
				Spring { id: wide; to: root.wide(spot.index) }
				readonly property string question: modelData.twice ? modelData.twice + ". " + Leaving.cost : ""
				// The words with the symbol, the cross and some room.
				readonly property real asking: Math.ceil(measure.advanceWidth) + 82
				readonly property real named: Math.ceil(name_.advanceWidth) + 38
				TextMetrics { id: measure; font: said.font; text: spot.question }
				TextMetrics { id: name_; font: said.font; text: spot.modelData.called }
				Danger {
					anchors.fill: parent; radius: spot.radius; opacity: red.value
					visible: opacity > 0
					Spring { id: red; to: spot.asks ? 1 : 0; feel: Water.still; epsilon: 0.004 }
				}
				Row {
					anchors { centerIn: parent; horizontalCenterOffset: spot.asks ? -16 : 0 }
					height: 24; spacing: 8
					Symbol {
						height: parent.height
						text: spot.asks ? "warning" : spot.modelData.symbol
						size: 19
						color: spot.asks ? Theme.base : spot.on ? Theme.mark : Theme.soft
					}
					Label {
						id: said; height: parent.height
						width: Math.min(implicitWidth, spot.width - (spot.asks ? 72 : 32))
						text: spot.asks ? spot.question : spot.modelData.called
						font.weight: Font.Medium
						color: spot.asks ? Theme.base : Theme.text
					}
				}
				Press {
					objectName: "no"
					aloud: "No"
					visible: spot.asks; anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
					width: 30; height: 30; lit: Theme.alpha(Theme.base, 0.2)
					onPressed: root.no()
					Symbol { anchors.centerIn: parent; text: "close"; size: 18; color: Theme.base }
				}
			}
		}
	}
}
