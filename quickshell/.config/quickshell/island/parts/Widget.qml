import QtQuick
import qs

// What every widget of the stream is made of. A widget sets its inner size and its keys; the
// way in and out, the keys' row along the bottom and the edges are the same for all. See
// docs/WIDGETS.md.
//
//   Widget {
//       insideWidth: 640; insideHeight: 380
//       keys: [["Space", "Play"], ["← →", "Seek"]]
//       Keys.onSpacePressed: …
//       Card { … }
//   }
Item {
	id: root
	readonly property bool isWidget: true
	// Set by the stream. "live": it is, or is about to be, in sight; what costs
	// something (a process, a timer) runs only then. "drift": how far it is from
	// the middle, -1 to 1, for what should lag behind a little (Card.wave).
	property bool live: false
	property real drift: 0
	// Emitted when the widget first comes into sight, which can be hours after it was made. Set the
	// first selection here.
	signal begins()
	// Emitted while it is still out of sight and somebody may soon come to it: ask once for what it
	// shows, so that it is there on arrival. Yutori says how far ahead and how often.
	signal freshens()

	property real insideWidth: 640
	property real insideHeight: 380
	// The hints along the bottom. While Escape only goes a step back, put ["Esc", "Back"] here,
	// and "Close" is left out; the same for Tab.
	property var keys: []
	// What a check may ask of it, as plain values: where it is, what is chosen.
	// `qs ipc -c island call island stream` gives it as "says".
	property var says: null
	// The item that gets the keys. Those it does not handle go on to the widget and the stream.
	property Item wants: root
	// How far a key goes in a list: the same in each of them. 0: it is not for that.
	function along(key: int): int {
		switch (key) {
		case Qt.Key_Up: case Qt.Key_K: return -1;
		case Qt.Key_Down: case Qt.Key_J: return 1;
		case Qt.Key_PageUp: return -5;
		case Qt.Key_PageDown: return 5;
		case Qt.Key_Home: return -9999;
		case Qt.Key_End: return 9999;
		}
		return 0;
	}
	default property alias content: inside.data
	readonly property alias inside: inside

	implicitWidth: insideWidth + 2 * Theme.room.edge
	implicitHeight: insideHeight + foot.height + 12 + Theme.room.edge
	focus: true
	Item { id: inside; x: Theme.room.edge; width: root.insideWidth; height: root.insideHeight }
	Hints {
		id: foot
		anchors.horizontalCenter: parent.horizontalCenter
		y: root.insideHeight + 12
		room: root.insideWidth
		keys: [...root.keys, ...[["Tab", "Next"], ["Esc", "Close"]].filter(own => !root.keys.some(k => k[0] === own[0]))]
	}
}
