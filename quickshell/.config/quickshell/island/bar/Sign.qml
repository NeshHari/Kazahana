import QtQuick
import qs
import qs.parts
import qs.seseragi

// One status in the bar: a symbol, and a few letters where they help. Status.qml sets its length,
// so that one that comes or goes pushes the others along. It keeps its last symbol and words until
// it is gone.
//   Sign { on: Audio.muted; length: 27; symbol: "mic_off"; honey: light; onPressed: …; onQuick: … }
Item {
	id: root
	property bool on: true
	property bool upright: false
	// The status applies, even if there is no room to show it.
	property bool holds: on
	property string symbol: ""
	property string text: ""
	property color ink: Theme.soft
	property real size: 17
	// The pointer's highlight, which it shares with its neighbours (parts/Honey.qml).
	property Honey honey: null
	// Room is short: no words, and less between them.
	property bool brief: false
	readonly property bool worded: letters !== "" && !(brief && (drawn || sign !== ""))
	readonly property real loose: upright ? glyph + (letters ? 14 : 0) + 9 : glyph + (letters ? words.implicitWidth + gap : 0) + 10
	// Something drawn in place of the symbol.
	default property alias drawing: own.data
	property alias area: area
	// What a screen reader says: what it stands for. Its letters follow.
	property string aloud: ""
	Accessible.role: Accessible.Button
	Accessible.name: aloud + (aloud && text ? ", " : "") + text
	Accessible.onPressAction: pressed()
	signal pressed()
	signal quick()
	signal wheeled(int by)

	// It is carried by the pointer to another place: `begun` where that took it, `carried` as it goes, `landed` when it is
	// let go. Until then a press that moves a little is still a click.
	property bool held: false
	// The bar stands 8 from the edge of the screen, and a pointer pushed against that edge has it too.
	property real reach: 8
	signal begun(point at)
	signal carried(point at)
	signal landed()
	// Lit without the pointer: chosen by the keys, or what is carried would go in here.
	property bool lit: false

	readonly property bool drawn: own.children.length > 0
	readonly property real glyph: drawn ? (upright ? own.childrenRect.height : own.childrenRect.width) : sign ? size : 0
	// Before the words, lying. A symbol brings some room of its own, a drawing none.
	readonly property real gap: drawn ? 4 : sign ? 2 : 0
	// The length it wants, and the length it has.
	readonly property real tight: Math.round(
		loose - (letters && (drawn || sign !== "") ? (upright ? 14 : words.implicitWidth + gap) : 0) - 3
	)
	readonly property real wants: brief ? tight : Math.round(loose)
	property real length: on ? wants : 0
	readonly property bool faded: !on && !there.moving
	readonly property bool gone: faded && length < 0.5
	// A sign that was only just made comes in like the others.
	function come() { there.from(0); }
	Spring { id: there; to: root.on ? 1 : 0; feel: root.on ? Water.drop : [0.3, 0]; epsilon: 0.002 }
	Spring { id: told; to: root.worded ? 1 : 0; feel: Water.snap; epsilon: 0.01 }
	// What it shows. Words are taken off only once it is plain that the sign stays: `holds` may change
	// a moment after them.
	property string sign: ""
	property string letters: ""
	property string before: ""
	function keep() {
		if (!holds) return;
		if (symbol !== sign) {
			if (sign && symbol && there.value > 0.5) { before = sign; turn.from(0); }
			if (symbol) sign = symbol; else Qt.callLater(settle);
		}
		if (text) letters = text; else if (letters) Qt.callLater(settle);
	}
	function settle() { if (holds) { sign = symbol; letters = text; } }
	onHoldsChanged: keep()
	onSymbolChanged: keep()
	onTextChanged: keep()
	Component.onCompleted: { sign = symbol; letters = text; }
	// From one symbol to the next: the old one is gone before the new one is there.
	Spring { id: turn; to: 1; feel: Water.snap; epsilon: 0.01 }
	Spring { id: push; to: area.pressed && area.containsMouse ? 1 : 0; feel: Water.snap; epsilon: 0.01 }
	width: upright ? 34 : length
	height: upright ? length : 34
	visible: there.value > 0.004 && length > 0.5
	Item {
		id: plate
		readonly property real radius: 13
		readonly property bool pointed: (area.containsMouse || root.lit) && root.on && root.honey !== null
		readonly property color lit: Theme.alpha(Theme.hover, area.pressed ? 1 : 0.8)
		function tell() { if (pointed) root.honey.over(plate, lit); else root.honey?.off(plate); }
		onPointedChanged: tell()
		onLitChanged: if (pointed) tell()
		Component.onDestruction: root.honey?.off(plate)
		anchors.centerIn: parent
		width: root.upright ? 26 : Math.max(0, root.length - 1); height: root.upright ? Math.max(0, root.length - 1) : 26
	}
	Item {
		anchors.centerIn: parent
		// As long as its place, so that nothing on it shifts at once when its words change.
		readonly property real long: there.moving || !root.on ? root.wants : root.length
		width: root.upright ? 34 : long - (root.brief ? 7 : 10); height: root.upright ? long - (root.brief ? 6 : 9) : 34
		opacity: Math.max(0, Math.min(1, there.value * 1.6 - 0.6))
		scale: Math.max(0.3, there.value) * (1 - 0.1 * push.value)
		Symbol {
			visible: !root.drawn && root.sign !== ""
			x: root.upright ? (parent.width - width) / 2 : 0
			// The sun behind a cloud is drawn high in its box.
			y: !root.upright && text.startsWith("partly_cloudy") ? 1.5 : 0
			width: root.size; height: root.upright ? root.size : parent.height
			size: root.size; text: turn.value < 0.5 ? root.before : root.sign; color: root.ink
			opacity: Math.min(1, Math.abs(turn.value * 2 - 1)); scale: 0.7 + 0.3 * opacity
		}
		Item {
			id: own
			x: root.upright ? (parent.width - childrenRect.width) / 2 : 0
			y: root.upright ? 0 : (parent.height - childrenRect.height) / 2
		}
		Label {
			id: words
			opacity: told.value; visible: opacity > 0.01
			// In a column the figures stand in the middle, and a degree sign hangs beside them.
			x: root.upright ? (parent.width - width) / 2 + (text.endsWith("°") ? 2 : 0) : root.glyph + root.gap
			y: root.upright ? root.glyph + (root.glyph ? 1 : 0) : 0
			height: root.upright ? 14 : parent.height
			text: root.letters; color: root.ink
			font { pixelSize: root.upright ? Theme.type.note : Theme.type.small; weight: Font.Medium; features: ({ tnum: 1 }) }
		}
	}
	MouseArea {
		id: area
		anchors { fill: parent; topMargin: root.upright ? 0 : -root.reach; leftMargin: root.upright ? -root.reach : 0 }
		hoverEnabled: true; cursorShape: Qt.PointingHandCursor
		acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
		preventStealing: true
		property point from
		property bool moved: false
		onPressed: e => { from = Qt.point(e.x, e.y); moved = false; }
		onPositionChanged: e => {
			if (!(pressedButtons & Qt.LeftButton)) return;
			if (!moved && Math.hypot(e.x - from.x, e.y - from.y) > 7) { moved = true; root.begun(Qt.point(x + from.x, y + from.y)); }
			if (root.held) root.carried(Qt.point(x + e.x, y + e.y));
		}
		onReleased: if (root.held) root.landed()
		onCanceled: if (root.held) root.landed()
		onClicked: e => { if (moved) return; if (e.button === Qt.LeftButton) root.pressed(); else root.quick(); }
		onWheel: e => { const by = notches.up(e); if (by) root.wheeled(by); }
		Notches { id: notches; every: 10 }
	}
}
