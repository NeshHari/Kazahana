import QtQuick
import qs
import qs.shot

// The picture on its ground just as it will be saved, as large as fits.
Item {
	id: root
	required property Draw draw
	// What flies into the island in the end, and where it lies here.
	readonly property alias shows: laid
	readonly property rect place: Qt.rect(
		room.x + (room.width - laid.width * laid.scale) / 2, room.y + (room.height - laid.height * laid.scale) / 2, laid.width * laid.scale,
		laid.height * laid.scale
	)
	function hover(p: point) {}
	function press(p: point) {}
	function move(p: point) {}
	function release(p: point) {}
	function key(e: var): bool { return false; }
	Rectangle { anchors.fill: parent; color: Theme.alpha(Theme.base, 0.94) }
	Item {
		id: room
		anchors { fill: parent; margins: 40; bottomMargin: 180 }
		Final {
			id: laid
			draw: root.draw; small: true
			anchors.centerIn: parent
			scale: Math.min(1, parent.width / width, parent.height / height)
		}
	}
}
