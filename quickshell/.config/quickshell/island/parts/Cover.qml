import QtQuick
import qs
import qs.seseragi
import "../door/place.mjs" as Place

// A picture with round corners, and a symbol until there is one. A new picture
// fades in over the old, which stays until the new one is there.
Clip {
	id: root
	property url source
	property string symbol: "music_note"
	// Given a picture's address, returns its crop { x, y, close }: the point to put in the middle and
	// how far to zoom in. If it returns nothing, the picture fills the space, from its own middle.
	// Our own wallpapers have theirs in Place.
	property var cut: address => Place.heart(address)
	// The picture covers all of it: nothing below it shows.
	readonly property bool covers: reveal.value >= 0.998
	color: Theme.surface
	// The greatest height it gets. Set it where the height moves, or the picture is loaded again at every step
	// and gone meanwhile.
	property real most: height

	// Two images lie on each other, and fading the upper one in or out turns one into the other. The
	// one behind is where the next is loaded.
	property bool upper: false
	property bool failed: false
	readonly property Image front: upper ? two : one
	readonly property Image behind: upper ? one : two
	function load() {
		if (root.source.toString() === "" || root.source === front.source) { failed = front.status === Image.Error; return; }
		// Not into one that is still fading out: onSettled comes back for it.
		if (turn.moving) return;
		if (front.source.toString() === "" || front.status === Image.Error) { front.source = root.source; look(front); }
		else { behind.source = root.source; look(behind); }
	}
	// The fade is over. Called later, as with less motion it is over at once, in the middle of the
	// change that began it.
	function next() {
		if (turn.moving) return;
		if (behind.source !== root.source) behind.source = "";
		load();
	}
	function look(face: Image) {
		if (face.source !== root.source) return;
		if (face.status === Image.Ready) { failed = false; if (face !== front) upper = !upper; }
		else if (face.status === Image.Error) failed = true;
	}
	onSourceChanged: load()
	Component.onCompleted: load()

	Spring { id: turn; to: root.upper ? 1 : 0; feel: Water.still; epsilon: 0.002; onSettled: Qt.callLater(root.next) }
	Spring {
		id: reveal
		to: root.source.toString() !== "" && !root.failed && root.front.status === Image.Ready ? 1 : 0
		feel: Water.still
		epsilon: 0.002
	}

	Symbol {
		anchors.centerIn: parent
		text: root.symbol
		size: Math.min(root.width, root.height) * 0.45
		color: Theme.faint
		visible: reveal.value < 0.998; opacity: 1 - reveal.value
	}
	component Face: Photo {
		readonly property var at: root.cut ? root.cut(source.toString()) : null
		readonly property real close: at?.close ?? 1
		readonly property real tall: root.height * close
		width: at && implicitHeight > 0 ? tall * implicitWidth / implicitHeight : root.width
		height: at ? tall : root.height
		x: at ? -Math.max(0, Math.min(width - root.width, at.x * width - root.width / 2)) : 0
		y: at ? -Math.max(0, Math.min(height - root.height, at.y * height - root.height / 2)) : 0
		shown: at ? Qt.size(0, root.most * close) : Qt.size(root.most * root.width / Math.max(1, root.height), root.most)
		visible: opacity > 0
		onStatusChanged: root.look(this)
	}
	Face { id: one; opacity: turn.value < 1 ? reveal.value : 0 }
	Face { id: two; opacity: reveal.value * turn.value }
}
