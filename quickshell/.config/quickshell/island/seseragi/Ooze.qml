import QtQuick
import "water.mjs" as Motion

// A thick drop that lands, seen from above: it sinks, carries on a little in the direction it
// was thrown, spreads as one round front to the sides of its basin, fills the corners last
// and lies flat. It never draws back. Its motion is in water.mjs, OOZE. The item is as large
// as the drop: centre it on where the drop lands.
//
//     Ooze { id: ooze; x: at.x - width / 2; y: at.y - height / 2; diameter: 160; basin: Qt.rect(-x, -y, 400, 300) }
//     ooze.lean = Qt.point(vx, vy); ooze.touch(speed)
Item {
	id: root
	property real diameter: 200
	// Its body. The alpha is how strongly it colours what lies under it at its thickest.
	property color ink: "white"
	property color shine: "white"
	// Its shadow and its dark side. On a light background use a thin tint of a colour, not black.
	property color shade: "black"
	// How hard it landed, 0 to 1. start() sets it.
	property real strength: 1
	// The hardest it may land.
	property real most: 1
	// Its velocity as it touches, in pixels a second. Set it before touch().
	property point lean: Qt.point(0, 0)
	// How elongated it is as it touches: the direction, with a length of up to 0.6. (0.2, 0) is
	// a fifth wider than round, and lower to match. It becomes round while it spreads.
	property point drawn: Qt.point(0, 0)
	// The picture below, which is refracted through it: an Image or another Item with a
	// texture, and its position in this item's coordinates.
	property var picture: null
	property rect pictureRect: Qt.rect(0, 0, 0, 0)
	// The box it fills, in the same coordinates, and the radius of its corners. Without a width
	// there is no edge.
	property rect basin: Qt.rect(0, 0, 0, 0)
	property real corner: 10
	// How much of the picture is squeezed into the drop as it touches, as if seen in a glass
	// ball: 1 is all of it, 0 none.
	property real gather: 1
	// The colour of the part of the basin the fluid has not reached yet. Transparent shows
	// what is below.
	property color bare: "transparent"
	// Seconds since the last drop was started, and since it touched.
	property real clock: 0
	readonly property real time: Math.max(0, clock - Motion.OOZE.fall)
	readonly property bool moving: active
	property bool active: false
	// The share of the basin it has covered, and how flat it lies. Both are 1 at rest.
	readonly property real covered: active ? form[8] : 1
	readonly property real sunk: active ? 1 - form[6] : 1

	// Let a drop go, with a strength from 0 to 1. It touches 0.08 s later.
	function start(s: real) {
		if (active && now && !Water.reduced) older = [Object.assign({}, now, { clock: clock }), ...older].slice(0, 2);
		strength = Math.max(0, Math.min(root.most, s));
		clock = 0;
		if (Water.reduced) return;
		now = here();
		if (!active) { active = true; Water.add(root); }
	}
	// The same by its speed, in pixels a second. With touch() it touches now.
	function land(speed: real) { start(Motion.oozeStrength(speed)); }
	function touch(speed: real) { land(speed); if (active) clock = Motion.OOZE.fall; }
	// Remove it at once.
	function stop() { active = false; clock = 0; older = []; Water.forget(root); }

	// Private.
	width: diameter
	height: diameter
	visible: active
	// Earlier drops that are still spreading, with the values they last had.
	property var older: []
	property var now: null
	// Bound to the properties and not computed at each step: the item may be moving too, and
	// its basin would tremble if it were a frame late.
	readonly property var form: shape(here(), time)
	function here(): var {
		return {
			x: x, y: y, diameter: diameter, strength: strength, clock: clock, lean: lean, drawn: drawn, pictureRect: pictureRect,
			basin: basin
		};
	}
	function shape(it: var, time: real): var {
		const b = it.basin, m = it.diameter / 2;
		return Motion.oozeForm(time, it.strength, m, m, m, b.x, b.y, b.width, b.height, it.lean.x, it.lean.y, it.drawn.x, it.drawn.y, []);
	}
	function over(it: var): bool { return it.clock >= Motion.OOZE.fall + Motion.oozeLength(it.strength); }
	function advance(dt: real): bool {
		if (!active || Water.reduced) { active = false; older = []; return false; }
		clock += dt;
		now = here();
		if (older.length) older = older.map(o => Object.assign({}, o, { clock: o.clock + dt })).filter(o => !over(o));
		if (over(now)) { active = false; older = []; return false; }
		return true;
	}
	Component.onDestruction: Water.forget(root)

	Repeater {
		model: root.active ? root.older.length : 0
		Fluid {
			required property int index
			it: root.older[index] ?? root.here()
			form: root.shape(it, Math.max(0, it.clock - Motion.OOZE.fall))
			fallen: it.clock >= Motion.OOZE.fall
			offsetX: it.x - root.x; offsetY: it.y - root.y
		}
	}
	Loader { active: root.active; sourceComponent: Fluid { it: root.here(); form: root.form; fallen: root.clock >= Motion.OOZE.fall } }
	ShaderEffectSource {
		id: nothing
		width: 1; height: 1; visible: false
		sourceItem: Item { width: 1; height: 1 }
	}

	component Fluid: ShaderEffect {
		required property var it
		required property var form
		required property bool fallen
		property real offsetX: 0
		property real offsetY: 0
		readonly property bool open: !(it.basin.width > 0 && it.basin.height > 0)
		// Only as large as it can get: the basin, or the drop where it sticks out.
		readonly property real half: it.diameter / 2
		readonly property real reach: half * Motion.OOZE.open + half
		readonly property real spread: open ? 0 : form[3]
		readonly property real originX: open ? half - reach : Math.floor(it.basin.x - spread - 1)
		readonly property real originY: open ? half - reach : Math.floor(it.basin.y - spread - 1)
		x: originX + offsetX; y: originY + offsetY
		width: open ? 2 * reach : Math.ceil(it.basin.width + 2 * spread + 2)
		height: open ? 2 * reach : Math.ceil(it.basin.height + 2 * spread + 2)
		visible: fallen
		readonly property size area: Qt.size(width, height)
		readonly property vector4d disc: Qt.vector4d(form[0] - originX, form[1] - originY, form[2], form[5])
		readonly property vector3d along: Qt.vector3d(form[12], form[13], form[11])
		readonly property rect sides: open ? Qt.rect(-reach, -reach, 4 * reach, 4 * reach)
			: Qt.rect(
				it.basin.x - originX - spread, it.basin.y - originY - spread, it.basin.width + 2 * spread, it.basin.height + 2 * spread
			)
		readonly property real corner: root.corner + spread
		readonly property real meet: form[4]
		readonly property real high: form[6] * (0.6 + 0.4 * it.strength)
		readonly property point lean: Qt.point(form[9], form[10])
		readonly property rect seen: Qt.rect(
			it.pictureRect.x - originX, it.pictureRect.y - originY, it.pictureRect.width, it.pictureRect.height
		)
		readonly property real hasPicture: root.picture && seen.width > 0 && seen.height > 0 ? 1 : 0
		// How many times smaller the picture is while it is squeezed into the drop.
		readonly property real gather: 1 + (Math.max(1, Math.min(seen.width, seen.height) / it.diameter) - 1) * form[7] * root.gather
		readonly property var picture: root.picture ?? nothing
		readonly property color ink: root.ink
		readonly property color shine: root.shine
		readonly property color shade: root.shade
		readonly property color bare: root.bare
		vertexShader: Qt.resolvedUrl("shaders/plain.vert.qsb")
		fragmentShader: Qt.resolvedUrl("shaders/ooze.frag.qsb")
	}
}
