import QtQuick
import QtQuick.Shapes
import qs
import qs.seseragi

// The password field: a thin twig on which berries land as you type, and which bends
// under them. Nobody can count the letters by them: some letters bring one, some two, some
// none, and after a while the twig is full.
Item {
	id: root
	property int letters: 0
	// They huddle together while it is being checked.
	property bool busy: false
	// When the password was wrong the twig gives way and throws them off.
	property bool bad: false
	property bool open: false
	// How much of the twig there is, 0 to 1.
	property real there: 1
	property color ink: Theme.text
	property real unit: 1
	readonly property int most: 15
	// A new count each time the screen is locked.
	readonly property var share: {
		const s = [0];
		for (let i = 1; i < 40; i++) s.push(s[i - 1] + (Math.random() < 0.3 ? 2 : Math.random() < 0.22 && i > 1 ? 0 : 1));
		return s;
	}
	readonly property int berries: Math.min(most, share[Math.min(39, letters)])
	property int held: 0
	onLettersChanged: { held = letters === 0 && busy ? last : 0; bend.push(letters > had ? 190 * unit : -90 * unit); had = letters; }
	property int had: 0
	onBerriesChanged: if (berries > 0) last = berries
	property int last: 0
	onBusyChanged: if (busy && letters === 0) held = last; else held = 0
	readonly property int shown: berries || held

	// The berries that fall are separate from those that land, so that the next letter finds an empty
	// twig, however soon it comes.
	property int fallen: 0
	onBadChanged: if (bad) { bend.push(420 * unit); if (held > 0 && !Water.reduced) { fallen = held; places = gap.value; fell.from(0); } }
	Spring { id: fell; to: 1; feel: [0.95, 0]; epsilon: 0.004; onSettled: root.fallen = 0 }
	// 1 once the falling berries are clear of the words below.
	readonly property real clear: fallen > 0 ? Math.max(0, Math.min(1, fell.value * 2.2 - 1.1)) : 1
	property real places: 0
	Spring { id: bend; to: (root.open ? -3 : root.shown * 0.62) * root.unit; feel: [0.6, 0.35]; epsilon: 0.05 }
	Spring { id: gap; to: (root.busy && root.letters === 0 ? 10 : 24) * root.unit; feel: Water.drop; epsilon: 0.05 }

	readonly property real middle: width / 2
	readonly property real long: width / 2 * there
	// How far down the twig is, at a distance from its middle.
	function low(x: real): real {
		const p = Math.min(1, Math.abs(x) / Math.max(1, width / 2));
		return height / 2 + bend.value * (1 - p * p) - 3 * unit * p * p;
	}

	Shape {
		anchors.fill: parent
		visible: root.there > 0.01
		preferredRendererType: Shape.CurveRenderer
		// Thick on the left, where it was broken off, and thin at its tip.
		ShapePath {
			strokeWidth: -1
			fillColor: root.ink
			startX: root.middle - root.long; startY: root.low(root.long) - 3.2 * root.unit
			PathQuad {
				x: root.middle + root.long; y: root.low(root.long) - 0.4 * root.unit
				controlX: root.middle
				controlY: root.low(0) * 2 - root.low(root.long) - 2.2 * root.unit
			}
			PathLine { x: root.middle + root.long; y: root.low(root.long) + 0.4 * root.unit }
			PathQuad {
				x: root.middle - root.long; y: root.low(root.long) + 3.2 * root.unit
				controlX: root.middle
				controlY: root.low(0) * 2 - root.low(root.long) + 2.2 * root.unit
			}
		}
		// Two shoots, so that it is a twig and not a line.
		ShapePath {
			strokeWidth: 2.4 * root.unit * root.there; strokeColor: root.ink; fillColor: "transparent"; capStyle: ShapePath.RoundCap
			startX: root.middle + root.long * 0.8; startY: root.low(root.long * 0.8)
			PathQuad {
				x: root.middle + root.long * 0.8 + 22 * root.unit * root.there
				y: root.low(root.long * 0.8) - 15 * root.unit * root.there
				controlX: root.middle + root.long * 0.8 + 12 * root.unit * root.there
				controlY: root.low(root.long * 0.8) - 3 * root.unit
			}
			PathMove { x: root.middle - root.long * 0.84; y: root.low(root.long * 0.84) }
			PathQuad {
				x: root.middle - root.long * 0.84 + 17 * root.unit * root.there
				y: root.low(root.long * 0.84) + 13 * root.unit * root.there
				controlX: root.middle - root.long * 0.84 + 8 * root.unit * root.there
				controlY: root.low(root.long * 0.84) + 2 * root.unit
			}
		}
	}

	Repeater {
		model: root.most
		Item {
			id: berry
			required property int index
			readonly property bool on: index < root.shown
			readonly property real size: (17 + (index * 7 % 5) * 1.3) * root.unit
			readonly property real part: Math.max(0, Math.min(1.2, come.value))
			visible: come.value > 0.01
			x: root.middle + place.value - size / 2
			y: root.low(place.value) - size * 0.88 - (1 - come.value) * 38 * root.unit
			width: size; height: size
			scale: part
			opacity: Math.max(0, Math.min(1, come.value * 1.6))
			// The berries that fall are drawn further down in this file, from where this one was.
			onOnChanged: if (!on && root.bad && root.fallen > 0) come.from(0)
			Spring { id: come; to: berry.on ? 1 : 0; feel: Water.drop; epsilon: 0.004 }
			Spring {
				id: place
				to: (berry.index - (Math.max(1, root.shown) - 1) / 2) * gap.value
				enabled: berry.visible
				feel: Water.flow
			}
			Skin { anchors.fill: parent; at: berry.index }
		}
	}
	// Those that were wrong: up off the twig, each a little after the one before it, and down.
	Repeater {
		model: root.fallen
		Item {
			id: loose
			required property int index
			readonly property real size: (17 + (index * 7 % 5) * 1.3) * root.unit
			readonly property real place: (index - (root.fallen - 1) / 2) * root.places
			readonly property real late: (index * 5 % 7) * 0.035
			readonly property real u: Math.max(0, Math.min(1, (fell.value - late) / (1 - late)))
			x: root.middle + place + (index * 3 % 5 - 2) * 9 * root.unit * u - size / 2
			y: root.low(place) - size * 0.88 - (86 * u * (1 - u) - 62 * u * u * u) * root.unit
			width: size; height: size
			// Gone before it falls on the words below.
			opacity: 1 - Math.max(0, Math.min(1, (u - 0.62) / 0.26))
			visible: opacity > 0
			Skin { anchors.fill: parent; at: loose.index }
		}
	}
	component Skin: Item {
		id: skinned
		property int at: 0
		readonly property color skin: at % 4 === 1 ? Theme.accent : root.ink
		Rectangle {
			anchors.fill: parent
			radius: width / 2
			antialiasing: true
			color: skinned.skin
			// A light on it, as on the bird.
			Rectangle {
				x: parent.width * 0.2; y: parent.height * 0.17; width: parent.width * 0.3
				height: width * 0.72; radius: height / 2
				rotation: -28
				color: Qt.rgba(1, 1, 1, Theme.luminance(parent.color) > 0.4 ? 0.85 : 0.34)
				antialiasing: true
			}
		}
	}
}
