import QtQuick
import qs
import qs.seseragi

// A place for Enaga where there is nothing to do. (0, 0) is where its feet are. It comes when its
// widget is in the middle of the stream, moves once, and then keeps still. It is loaded only
// while it is shown.
//   Perch { id: enaga; x: 36; y: 60; widget: root; free: !list.count; twig: [-30, 2, -10, -1, 10, -1, 30, 3] }
//   Symbol { visible: !enaga.used; … }        what stands there without it
Item {
	id: root
	// The widget it is in. Without one it never comes.
	property Item widget: null
	property bool free: true
	readonly property bool used: Enaga.on && widget !== null && free
	property bool asleep: false
	// What it does as it comes: "" it lands, "nod", "look" about.
	property string greets: ""
	// Pixels for a unit of the logo, in which it is some 120 wide and 130 high.
	property real size: 0.32
	// The twig it sits on, as four points about its feet; empty where it sits on something else.
	property var twig: []
	property real thick: 3.5
	// Without a twig: an item behind what it sits on, at the same place, for its tail.
	property Item behind: null
	// The direction of the light, its colour, and how much of it falls on the bird.
	property point sun: Qt.point(0.35, -0.94)
	property color glow: Theme.accent
	property real strength: 0

	// It comes once its widget is live, and stays while that is seen in the middle, also as the panel closes.
	readonly property bool middle: widget !== null && Math.abs(widget.drift) < 0.5
	readonly property bool seen: widget !== null && widget.visible
	readonly property bool live: widget !== null && widget.live
	property bool there: false
	function look() { there = middle && seen && (live || there); }
	onMiddleChanged: look()
	onSeenChanged: look()
	onLiveChanged: look()
	Component.onCompleted: { look(); ask(); }

	readonly property bool wanted: used && there
	readonly property string screen: Screen.name
	// Set by Enaga.qml.
	property bool sits: false
	function ask() {
		if (wanted) { if (!sits) Enaga.sit(screen, root); }
		else if (sits && (come.value < 0.01 || !seen)) Enaga.leave(root);
	}
	onWantedChanged: ask()
	onScreenChanged: { if (sits) Enaga.leave(root); ask(); }
	Connections { target: Enaga; enabled: root.wanted; function onFreed() { root.ask(); } }
	Component.onDestruction: if (sits) Enaga?.leave(root)
	readonly property real shown: Math.max(0, Math.min(1, come.value))
	Spring {
		id: come
		to: root.wanted && bird.status === Loader.Ready ? 1 : 0
		feel: to ? Water.calm : Water.snap
		epsilon: 0.004
		onValueChanged: if (!root.wanted) root.ask()
	}

	Loader {
		id: bird
		active: root.sits; asynchronous: true
		// By its name, as with DoorWorld: an error in there does not break the widget.
		source: "Roost.qml"
		opacity: root.shown; visible: opacity > 0
		onLoaded: { item.of = root; item.begin(); }
	}
}
