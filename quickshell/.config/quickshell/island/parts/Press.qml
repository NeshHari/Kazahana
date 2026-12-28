import QtQuick
import qs
import qs.seseragi
import qs.seseragi.effects

// Something to press: lights up under the pointer, gives way under the finger.
//   Press { width: 120; height: 40; onPressed: go(); Label { … } }
// Let go beside it and nothing happens. The right and the middle button do nothing either,
// unless onOther says what.
Rectangle {
	id: root
	property alias area: area
	// What it does, for a screen reader: needed where it has a symbol and no words.
	property string aloud: ""
	Accessible.role: Accessible.Button
	Accessible.name: aloud
	Accessible.onPressAction: if (enabled) click({ button: Qt.LeftButton, modifiers: Qt.NoModifier, x: width / 2, y: height / 2 })
	property color rest: "transparent"
	property color lit: Theme.hover
	// The highlight it shares with its neighbours (Honey.qml). Without one it has its own, which
	// grows in it and shrinks again.
	property Honey honey: null
	// Lit without the pointer too: the primary button, and one that waits for its second press. That
	// highlight is its own and lies above the shared one, which passes below it in its quiet colour.
	property bool full: false
	// It waits for the second press: on the striped ground of Danger.qml.
	property bool warns: false
	signal pressed(var event)
	signal other(var event)
	// What a press means now. When the first click of a double click has changed that, the second is
	// ignored: it would undo the first, or confirm what was only asked. Where it means the same
	// again, as with "next" and "+", each click counts.
	property string sense: full ? "full" : ""
	property double clicked: 0
	property string meant: ""
	function click(e) {
		if (e.button !== Qt.LeftButton) { other(e); return; }
		const now = Date.now(), twice = now - clicked < Application.styleHints.mouseDoubleClickInterval;
		if (twice && meant !== sense) return;
		clicked = now; meant = sense;
		pressed(e);
	}
	// Pressed, and letting go now would count.
	readonly property bool held: area.pressed && area.containsMouse

	radius: height / 2
	color: honey ? "transparent" : rest
	// The pointer is on it and a click would count: one that is disabled under the pointer goes calm.
	readonly property bool answers: area.containsMouse && enabled
	readonly property bool pointed: honey !== null && answers
	readonly property color lent: full ? Theme.hover : lit
	onPointedChanged: if (pointed) honey.over(root, lent); else honey?.off(root)
	onLentChanged: if (pointed) honey.over(root, lent)
	onLitChanged: if (alight) Qt.callLater(wear)
	Component.onDestruction: honey?.off(root)
	Loader { active: root.honey !== null; sourceComponent: Rectangle {
		parent: root.honey?.plates ?? null
		readonly property point at: root.honey ? root.honey.place(root) : Qt.point(0, 0)
		x: at.x; y: at.y; width: root.width; height: root.height
		scale: root.scale
		opacity: root.honey?.seen(root) ?? 1; visible: root.visible
		radius: root.radius; color: root.rest
	} }
	// How much of its own highlight there is, 0 to 1. It is not made before it is first lit.
	readonly property bool alight: full || !honey && answers
	readonly property real shine: own.item?.part ?? 0
	// What it was lit with, kept while the highlight sinks in: `lit` may be another colour by then.
	property color worn: lit
	property bool strong: false
	property bool warned: false
	property bool made: false
	function wear() { if (alight) { worn = lit; strong = full; warned = warns; } }
	onAlightChanged: Qt.callLater(wear)
	onFullChanged: Qt.callLater(wear)
	Component.onCompleted: { wear(); made = true; }
	Loader {
		id: own
		property bool stays: false
		active: root.alight || stays
		sourceComponent: Rectangle {
			readonly property real part: up.value
			readonly property real less: (1 - part) * 0.2 * Math.min(root.width, root.height)
			x: less; y: less; width: root.width - 2 * less; height: root.height - 2 * less
			radius: Math.min(root.radius, height / 2); color: root.worn
			opacity: Math.min(1, part * 3)
			// The stripes come last and go first: on a half-faded background, text cannot be read on both of them.
			Loader {
				active: root.warned
				anchors.fill: parent; opacity: Math.max(0, Math.min(1, parent.part * 3 - 1))
				sourceComponent: Danger { radius: parent?.parent?.radius ?? 0 }
			}
			Spring {
				id: up
				to: root.alight ? 1 : 0; feel: root.alight ? [0.26, 0] : [0.24, 0]; epsilon: 0.01
				onSettled: if (value === 0) Qt.callLater(root.dark)
				// Whatever is lit from the start does not fade in.
				Component.onCompleted: { own.stays = true; if (root.made) from(0); }
			}
		}
	}
	function dark() { if (!alight) own.stays = false; }
	scale: give.value
	// A few pixels at most: a wide row would otherwise grow past the edge of its list.
	Spring {
		id: give
		to: root.held ? 1 - Math.min(0.045, 14 / Math.max(1, root.width))
			: root.answers ? 1 + Math.min(0.015, 4 / Math.max(1, root.width)) : 1
		epsilon: 0.001
		feel: root.held ? Water.snap : Water.honey
	}
	Behavior on color { ColorAnimation { duration: Water.reduced ? 0 : 110 } }

	// How it gives under the finger. Most are never pressed, so it is made with the first press.
	Loader {
		id: touch
		anchors.fill: parent; active: false
		function press(x: real, y: real) { active = true; item.press(x, y); }
		function release() { item?.release(); }
		sourceComponent: Touch {
			radius: root.radius
			color: Theme.lightTheme ? Theme.accent : "#ffffff"
			night: !Theme.lightTheme
			strength: 0.8
		}
	}
	MouseArea {
		id: area
		anchors.fill: parent
		hoverEnabled: true
		cursorShape: Qt.PointingHandCursor
		acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
		onClicked: e => root.click(e)
		onEntered: Sounds.ready()
		onPressed: e => { Sounds.play("press", root); touch.press(e.x, e.y); }
		onReleased: { if (containsMouse) Sounds.play("release", root); touch.release(); }
		onExited: touch.release()
		onCanceled: touch.release()
	}
}
