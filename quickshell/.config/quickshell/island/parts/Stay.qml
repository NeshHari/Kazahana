import QtQuick
import qs.seseragi

// The place of one row in a list of Stays: it opens and closes, and cuts its content to its height
// on the way. `gap` is the room below it, so the list needs no spacing (and a bottomMargin that
// much smaller, as the last row has a gap too).
//
//     ListView {
//         model: ScriptModel { values: come.all }
//         delegate: Stay { id: slot; tall: 54; gap: 6; Press { width: slot.width; height: slot.room; … slot.item … } }
//     }
//
// In a Column whose rows change their order, give the content `y: slot.slip`, and it runs to its
// new place instead of being there at once.
Item {
	id: root
	required property var modelData
	property real tall: 40
	property real gap: 0
	readonly property var item: modelData?.item
	readonly property int at: modelData?.at ?? -1
	readonly property real part: modelData?.part ?? 0
	// The height its content has now.
	readonly property real room: Math.max(0, Math.min(tall, height - gap))
	readonly property real slip: way.value - y
	Extent { id: way; to: root.y; enabled: root.modelData?.runs ?? false }
	width: ListView.view?.width ?? parent?.width ?? 0
	height: (tall + gap) * part
	opacity: modelData?.seen ?? 0
	visible: part > 0
	enabled: at >= 0
	clip: room < tall
}
