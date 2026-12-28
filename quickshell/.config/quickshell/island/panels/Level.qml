import QtQuick
import qs
import qs.parts
import qs.seseragi
import qs.seseragi.effects

// The volume or the brightness that was just changed, below the island or upright beside it. A
// click on the speaker mutes, and dragging or the wheel moves the bar. `held` while the pointer is
// on it.
Item {
	id: root
	property string of: "volume"
	property bool upright: false
	readonly property bool held: hand.containsMouse || hand.pressed
	readonly property bool dull: of === "volume" && Audio.muted
	readonly property real value: of === "light" ? Light.level : Audio.volume
	readonly property real shown: hand.slides || late.running ? mine : value
	readonly property real reach: upright ? 124 : 170
	implicitWidth: bare ? none.implicitWidth + 32 : upright ? 48 : 274
	implicitHeight: bare ? 46 : upright ? 204 : 46
	// There is nothing to turn up: "0" would look as if there were. PipeWire's stand-in for a speaker is none either.
	readonly property bool bare: of === "volume" && Audio.there && (!Audio.sink || Audio.sink.name === "auto_null")
	Row {
		id: none
		visible: root.bare; x: 14; height: parent.height; spacing: 10
		Symbol { width: 22; height: parent.height; size: 20; text: "volume_off"; color: Theme.soft }
		Label { height: parent.height; text: "No speaker in this computer" }
	}

	// The value under the pointer. For a moment it wins over what is reported back.
	property real mine: 0
	Timer { id: late; interval: 400 }
	function put(v: real) {
		mine = v; late.restart();
		if (of === "light") Light.set(v); else Audio.set(v);
	}

	// The speaker answers the pointer like any button; the light's symbol is only a sign.
	Rectangle {
		anchors.centerIn: sign
		width: root.upright ? 28 : 30; height: width; radius: width / 2; color: Theme.hover
		opacity: near.value; scale: (0.8 + 0.2 * near.value) * (hand.pressed && hand.begun ? 0.94 : 1); visible: opacity > 0
		Spring { id: near; to: root.of === "volume" && hand.signed && !hand.slides ? 1 : 0; feel: [0.24, 0]; epsilon: 0.01 }
	}
	Symbol {
		id: sign
		visible: !root.bare
		x: root.upright ? 0 : 14; y: root.upright ? parent.height - 37 : 0
		width: root.upright ? parent.width : 22; height: root.upright ? 28 : parent.height
		size: 20; text: root.of === "light" ? "light_mode" : Audio.symbol; color: root.dull ? Theme.faint : Theme.soft
	}
	Rectangle {
		id: bar
		visible: !root.bare
		// Under the pointer it swells a little.
		readonly property real thick: swell.value
		Spring { id: swell; to: hand.slides || hand.barred ? 12 : 10; feel: Water.honey; epsilon: 0.02 }
		x: root.upright ? 24 - thick / 2 : 46; y: root.upright ? 38 : 23 - thick / 2
		width: root.upright ? thick : root.reach; height: root.upright ? root.reach : thick; radius: thick / 2
		color: Theme.alpha(Theme.text, 0.12)
		Item {
			readonly property real long: filling.reach
			width: root.upright ? parent.width : long; height: root.upright ? long : parent.height
			y: parent.height - height
			Glow { of: parent; radius: bar.radius; color: Theme.shine; on: !root.dull && root.shown > 0; strength: Theme.glow }
		}
		// Sound is water and swings, light has no weight and lights up. It is the only thing here, and so the hero.
		Fill {
			id: filling
			anchors.fill: parent; radius: bar.radius; least: bar.thick; upright: root.upright
			value: Math.min(1, root.shown); held: hand.slides; stuff: root.of === "light" ? "light" : "water"
			tone: root.dull ? Theme.faint : Theme.accent; far: root.dull ? tone : Theme.companion
			ground: Theme.mix(Theme.base, Theme.text, 0.12)
		}
	}
	Figure { id: like; visible: false; size: Theme.type.head }
	Roll {
		visible: !root.bare
		x: root.upright ? (parent.width - width) / 2 : 260 - width; y: root.upright ? 11 : 0
		height: root.upright ? 22 : parent.height
		font: like.font; text: Math.round(root.shown * 100); color: root.dull ? Theme.faint : Theme.text
	}
	MouseArea {
		id: hand
		anchors.fill: parent; enabled: !root.bare
		hoverEnabled: true; preventStealing: true
		// How far along the bar: below 0 is the symbol, beyond 1 the number.
		function along(x: real, y: real): real { return root.upright ? 1 - (y - 38) / root.reach : (x - 46) / root.reach; }
		readonly property real spare: (root.upright ? 3 : 6) / root.reach
		readonly property bool signed: containsMouse && along(mouseX, mouseY) < -spare
		readonly property bool barred: containsMouse && !signed && along(mouseX, mouseY) <= 1 + spare
		property bool slides: false
		property bool begun: false
		property real rolled: 0
		cursorShape: root.of === "light" && along(mouseX, mouseY) < -spare || along(mouseX, mouseY) > 1 + spare ? Qt.ArrowCursor
			: Qt.PointingHandCursor
		onPressed: e => {
			const at = along(e.x, e.y);
			begun = at < -spare && root.of === "volume";
			slides = at >= -spare && at <= 1 + spare;
			if (slides) root.put(Math.max(0, Math.min(1, at)));
		}
		onPositionChanged: e => { if (slides) root.put(Math.max(0, Math.min(1, along(e.x, e.y)))); }
		onReleased: slides = false
		onCanceled: slides = false
		onClicked: e => { if (begun && along(e.x, e.y) < -spare && !Click.again("volume display")) Audio.toggle(); }
		onDoubleClicked: { }
		onWheel: e => {
			if (!e.angleDelta.y) { e.accepted = false; return; }
			rolled += e.angleDelta.y;
			const n = Math.trunc(rolled / 24);
			if (!n) return;
			rolled -= n * 24;
			root.put(Math.max(0, Math.min(Math.max(1, root.value), Math.round((root.shown + n * 0.01) * 100) / 100)));
		}
	}
}
