import QtQuick
import "water.mjs" as Motion
import "effects"

// A transition from one picture to another, as if a drop fell on the old one: the new one
// appears behind the waves, which refract both. Short ripples run ahead, long ones follow, the
// middle is calm, and the sides reflect them (water.mjs, RIPPLE). Animate `part` from 0 to 1.
// `soft` is a blurred copy of the new picture, and `depth` how much of it is shown.
//
//     Spring { id: wave; to: 1; feel: [1.66, 0]; epsilon: 0.002 }
//     Ripple {
//         anchors.fill: parent; visible: wave.moving; part: wave.value
//         before: old; after: fresh; soft: blurred
//         beforeFit: fit(old.implicitWidth, old.implicitHeight); afterFit: fit(fresh.implicitWidth, fresh.implicitHeight)
//     }
//     wave.from(0)   let the drop fall
//
// With `bubble` the new picture starts small in a circle and spreads from there over the old
// one, growing to its full size, with the same waves ahead of it. With `homeward` as well, the
// old picture is in the circle, and `part` going from 1 to 0 draws it back in.
ShaderEffect {
	id: root
	property var before
	property var after
	property var soft
	// A blurred copy of the old picture. Set softHad to 1 with it: without it the old
	// picture is sharp, however far out of focus the new one is.
	property var softBefore: soft
	property real softHad: 0
	property real depth: 0
	// How much darker the blurred copies are.
	property real dim: 0.1
	property real part: 1
	// Where the drop falls, 0 to 1 over the item.
	property point at: Qt.point(0.5, 0)
	// 0 when there is no old picture: the new one spreads over `ground` then.
	property real had: 1
	property color ground: "black"
	// How far the waves refract the pictures.
	property real bend: 0.035
	// How much of a wave the sides reflect, and how far the colours separate at a crest. 0 is none.
	property real echo: 0.6
	property real split: 0.6
	property bool bubble: false
	property bool homeward: false
	readonly property real burst: bubble ? 1 : 0
	readonly property real turned: homeward ? 1 : 0
	// The circle, in this item's coordinates, and device pixels to one logical pixel.
	property point middle: Qt.point(width / 2, height / 2)
	property real radius: height / 4
	property real dots: 1
	// The focal point of the picture in the circle, 0 to 1 each way, and its zoom: at 1 the
	// picture's shorter side fits the circle. The same as in Soap.
	property point heart: Qt.point(0.5, 0.5)
	property real close: 1
	// Four angles that shape the edge. Give each run different ones, and no two look alike.
	property vector4d seed: Qt.vector4d(0, 0, 0, 0)
	readonly property vector4d seedA: Qt.vector4d(Math.cos(seed.x), Math.sin(seed.x), Math.cos(seed.y), Math.sin(seed.y))
	readonly property point seedB: Qt.point(Math.cos(seed.z), Math.sin(seed.z))
	readonly property vector3d dropA: flung(0)
	readonly property vector3d dropB: flung(1)
	readonly property vector3d dropC: flung(2)
	readonly property vector3d dropD: flung(3)
	readonly property vector3d dropE: flung(4)
	readonly property vector3d dropF: flung(5)
	// A droplet as [x, y, radius]: thrown out fast, then slower, until the edge has reached it.
	function flung(n: int): vector3d {
		if (!bubble) return Qt.vector3d(0, 0, 0);
		const roll = Math.abs(Math.sin(n * 12.9 + seed.w) * 4375.5) % 1, on = part / (0.34 + 0.3 * roll);
		if (on <= 0 || on >= 1) return Qt.vector3d(0, 0, 0);
		const a = (n + 0.7 * roll) * Math.PI / 3 + seed.w, r = spot.w + (0.05 + 0.13 * roll) * 4 * on * (1 - on);
		return Qt.vector3d(r * Math.cos(a), r * Math.sin(a), (0.013 + 0.034 * (roll * 7.3 % 1)) * 2 * Math.sqrt(on * (1 - on)));
	}
	// Where the edge is now, in pixels.
	readonly property real edge: radius + (far * height - radius) * Math.min(1, part)

	// The waves, computed once a frame in one row (effects/Rings.qml). The front is where
	// they are strongest, and reaches the farthest corner at the end.
	Rings {
		id: row
		exact: false
		reach: 10
		time: root.part < 1 ? Math.max(1e-3, root.part) * Motion.RIPPLE.seconds : Motion.RIPPLE.seconds
	}
	readonly property Item rings: row
	readonly property point source: bubble ? Qt.point(middle.x / Math.max(1, width), middle.y / Math.max(1, height)) : at
	readonly property real far: Math.hypot(Math.max(source.x, 1 - source.x) * ratio, Math.max(source.y, 1 - source.y))
		+ (bubble ? 0.4 : 0.25)
	readonly property real pace: Motion.groupVelocity(Motion.STRONGEST) * Motion.RIPPLE.seconds / (
		bubble ? far - radius / Math.max(1, height) : far
	) / row.reach

	// The `part` at which nothing is left of the outer picture. The front aims past the last
	// corner, or it would creep into it, so the movement may end here.
	readonly property real whole: bubble ? Math.max(0, far - 0.32 - radius / Math.max(1, height)) / (far - radius / Math.max(1, height)) : 1

	// How far the picture in the circle has grown to full size: with the edge, so that it always
	// fills the opening, and done as soon as the nearest side is reached.
	readonly property real grown: {
		if (!bubble) return 1;
		const near = Math.min(middle.x, middle.y, width - middle.x, height - middle.y);
		const t = Math.max(0, Math.min(1, (edge - radius) / Math.max(1, radius * 0.8, near - radius)));
		return t * t * (3 - 2 * t);
	}
	readonly property real sink: grown
	readonly property real speck: 1 / Math.max(1, height * dots)
	readonly property vector4d spot: Qt.vector4d(
		source.x, source.y, radius / Math.max(1, height),
		bubble ? radius / Math.max(1, height) + (far - radius / Math.max(1, height)) * part : 0
	)
	readonly property vector4d seat: {
		// The circle holds the square round the heart, moved so that it stays inside the picture.
		// From there the picture flows to where it fills the screen.
		const cut = homeward ? beforeFit : afterFit, w = Math.max(1, width / cut.width), h = Math.max(1, height / cut.height);
		const side = Math.min(w, h) / Math.max(1, close), scale = 2 * radius / side,
			inside = (at, all) => Math.max(side / 2, Math.min(all - side / 2, at * all));
		const x = (middle.x + ((w - width) / 2 - inside(heart.x, w)) * scale) / Math.max(1, width),
			y = (middle.y + ((h - height) / 2 - inside(heart.y, h)) * scale) / Math.max(1, height);
		const k = scale + (1 - scale) * grown;
		return Qt.vector4d(x * (1 - grown), y * (1 - grown), k, k);
	}

	// How much of each picture is shown when it fills the item. fit() computes it from the
	// picture's size.
	property size beforeFit: Qt.size(1, 1)
	property size afterFit: Qt.size(1, 1)
	readonly property real ratio: width / Math.max(1, height)
	function fit(w: real, h: real): size {
		const own = w / Math.max(1, h);
		return own > ratio ? Qt.size(ratio / own, 1) : Qt.size(1, own / ratio);
	}
	vertexShader: Qt.resolvedUrl("shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/ripple.frag.qsb")
}
