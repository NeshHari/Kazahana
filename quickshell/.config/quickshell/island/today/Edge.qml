import QtQuick
import qs
import qs.seseragi
import qs.seseragi.effects

// The bright outline of a chosen card. It fades out on one card and in on the next;
// it does not travel across the widget.
//   Edge { on: root.marked }
Item {
	id: root
	property bool on: false
	anchors.fill: parent
	Rim { anchors.fill: parent; radius: Theme.round.card; thick: 2; color: Theme.accent; end: Theme.companion }
	opacity: seen.value; visible: opacity > 0
	Spring { id: seen; to: root.on ? 1 : 0; feel: Water.still; epsilon: 0.004 }
}
