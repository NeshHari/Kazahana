import QtQuick
import qs

// Puts a highlight (Honey.qml) under a row of a list while `on`. For rows that are not a Press or a
// Button.
//
//     Honey { id: lit }
//     Repeater { Item { Lies { of: lit; on: root.at === index } Label { … } } }
//
// In a ListView the highlight needs `z: -1`, as the first child there is not the lowest. Each row
// has its own `on`, instead of the list naming one, as a list makes new items when its data changes.
Item {
	id: root
	property Honey of: null
	property bool on: false
	property color colour: Theme.picked
	property real radius: Theme.round.inner
	// A name for the checks.
	property string name: ""
	anchors.fill: parent
	function tell() { if (on) of?.over(root, colour); else of?.off(root); }
	onOnChanged: tell()
	onColourChanged: if (on) tell()
	Component.onCompleted: if (on) tell()
	Component.onDestruction: of?.off(root)
}
