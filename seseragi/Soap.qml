import QtQuick
import "water.mjs" as Motion

// Draws one bubble of a Foam with a picture in it, and its half of the necks to its two
// neighbours. It positions itself: put it into the item whose coordinates the Foam uses, and
// set no x or y.
//
//     Soap { foam: strand; index: 3; picture: photo; fit: cover(photo.implicitWidth, photo.implicitHeight) }
//
// Do not name the Foam's id `foam`: `foam: foam` would mean the property itself.
ShaderEffect {
	id: root
	property Foam foam
	property int index: 0
	// The picture in it, and in the ones before and after: an Image, or another Item with a texture.
	property var picture: null
	property var pictureBefore: null
	property var pictureAfter: null
	// How much of each picture is shown: see cover().
	property size fit: Qt.size(1, 1)
	property size fitBefore: fit
	property size fitAfter: fit
	// The focal point of each picture, 0 to 1 each way. The view never leaves the picture.
	property point heart: Qt.point(0.5, 0.5)
	property point heartBefore: Qt.point(0.5, 0.5)
	property point heartAfter: Qt.point(0.5, 0.5)
	// The light. wall: a small copy of the wallpaper, whose colours tint the reflections. sun: the
	// position of the moon or sun on it, 0 to 1 each way; outside of that none is reflected. glow:
	// the colour of that moon or sun.
	property var wall: plain
	property point sun: Qt.point(0.34, -0.5)
	property color glow: "white"
	// How far the bubble is faded to `ink`, to dim those farther out.
	property real dim: 0
	// The strength of the soap film's colours, reflections, refraction and shadow. 0 is only a
	// round cut-out of the picture, for a picture that has all of that in it.
	property real skin: 1
	property color ink: "black"
	// Its colour while it leaves `home`.
	property color drop: ink
	property bool night: true
	// 1 is clear, without its picture. After the Foam's burst() it is clear whatever the value.
	property real empty: 0
	// The `fit` with which a picture of this size fills a bubble. `close` 2 shows half as much of it.
	function cover(wide: real, high: real, close: real): size {
		const k = close > 1 ? 1 / close : 1;
		return !(wide > 0 && high > 0) ? Qt.size(k, k) : wide > high ? Qt.size(k * high / wide, k) : Qt.size(k, k * wide / high);
	}

	// Private.
	property real room: 1
	property real radius: 1
	property real skinBefore: 1
	property real skinAfter: 1
	property real dimBefore: 0
	property real dimAfter: 0
	readonly property real dark: night ? 1 : 0
	property real clear: 0
	property real clearBefore: 0
	property real clearAfter: 0
	property real raw: 0
	property real way: 0
	property real wayBefore: 0
	property real wayAfter: 0
	property vector3d beam: Qt.vector3d(0, -1, 0)
	property vector3d beamBefore: beam
	property vector3d beamAfter: beam
	property vector4d place
	readonly property vector4d view: cut(heart, fit)
	readonly property vector4d viewBefore: cut(heartBefore, fitBefore)
	readonly property vector4d viewAfter: cut(heartAfter, fitAfter)
	function cut(at: point, much: size): vector4d {
		const w = Math.min(0.5, much.width / 2), h = Math.min(0.5, much.height / 2);
		return Qt.vector4d(Math.max(w, Math.min(1 - w, at.x)), Math.max(h, Math.min(1 - h, at.y)), w, h);
	}
	function light(b: var): vector3d {
		const l = Motion.foamLight(foam.state, b, sun.x, sun.y, side);
		return Qt.vector3d(l[0], l[1], l[2]);
	}
	property real hole: 0
	property point holeAt
	property point only
	property vector4d shape
	property vector4d dent
	property vector4d back
	property vector4d backTo
	property vector4d fore
	property vector4d foreTo
	property real tear: -1
	readonly property var side: [0, 0, 0, 0, 0, 0, 0, 0]
	function look() {
		const b = foam?.at(index);
		if (!b || !(b.r > 0 && b.there > 0.004) || index < foam.from || index > foam.till) { visible = false; return; }
		// The last visible one on either side draws the whole neck, and what it leads to.
		only = Qt.point(index === foam.from ? 1 : 0, index === foam.till ? 1 : 0);
		const s = side, state = foam.state, to = b.there, part = Math.max(0, Math.min(1, (to - 0.2) / 0.5));
		b.dim = dim; b.skin = skin; b.clear = Math.min(1, Math.max(0, empty, b.empty));
		let far = b.r * 1.32 + 3;
		Motion.foamSide(state, b, -1, s);
		far = Math.max(far, Motion.foamReach(s, only.x) + 4);
		back = Qt.vector4d(s[0], s[1], s[2], s[3]); backTo = Qt.vector4d(s[4], s[5], s[6], s[7]);
		Motion.foamSide(state, b, 1, s);
		far = Math.max(far, Motion.foamReach(s, only.y) + 4);
		fore = Qt.vector4d(s[0], s[1], s[2], s[3]); foreTo = Qt.vector4d(s[4], s[5], s[6], s[7]);
		const p = Motion.foamAt(state, index - 1), n = Motion.foamAt(state, index + 1);
		// A neighbour that is not drawn has no skin, dim or clear: take this one's.
		skinBefore = p && !only.x ? p.skin : skin;
		skinAfter = n && !only.y ? n.skin : skin;
		dimBefore = p && !only.x ? p.dim : dim;
		dimAfter = n && !only.y ? n.dim : dim;
		clearBefore = p && !only.x ? p.clear : b.clear;
		clearAfter = n && !only.y ? n.clear : b.clear;
		shape = Qt.vector4d(b.lx * b.free, b.ly * b.free, b.px * b.free, b.py * b.free); dent = Qt.vector4d(b.dx, b.dy, b.dent, 0);
		place = Qt.vector4d(b.x / foam.state.W, b.y / foam.state.H, 1 / foam.state.W, 1 / foam.state.H);
		beam = light(b); beamBefore = p ? light(p) : beam; beamAfter = n ? light(n) : beam;
		radius = b.r;
		clear = b.clear;
		way = Motion.foamSwirl(b);
		wayBefore = p ? Motion.foamSwirl(p) : way;
		wayAfter = n ? Motion.foamSwirl(n) : way;
		raw = 1 - part * part * (3 - 2 * part);
		tear = b.tear;
		hole = tear >= 0 && tear < Motion.FOAM.tear ? 0.001 + 2.1 * tear / Motion.FOAM.tear : 0;
		holeAt = Qt.point(b.tearX, b.tearY);
		room = far; width = height = 2 * far; x = b.x - far; y = b.y - far;
		visible = true;
	}
	visible: false
	onEmptyChanged: look()
	onDimChanged: look()
	onSkinChanged: look()
	onIndexChanged: look()
	onSunChanged: look()
	onFoamChanged: look()
	Component.onCompleted: look()
	readonly property Connections heard: Connections { target: root.foam; function onStepsChanged() { root.look(); } }
	readonly property var source: picture ?? nothing
	readonly property var sourceBefore: pictureBefore ?? source
	readonly property var sourceAfter: pictureAfter ?? source
	readonly property ShaderEffectSource plain: ShaderEffectSource {
		width: 2; height: 2
		textureSize: Qt.size(2, 2)
		sourceItem: Rectangle { width: 2; height: 2; color: "white" }
	}
	readonly property ShaderEffectSource nothing: ShaderEffectSource { width: 1; height: 1; sourceItem: Item { width: 1; height: 1 } }
	vertexShader: Qt.resolvedUrl("shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/soap.frag.qsb")

	// The droplets, only while there are any. Four that fly side by side share one item, so that
	// no pixel looks for one that cannot be there.
	Repeater {
		model: root.tear >= 0 ? Motion.FOAM.drops / 4 : 0
		ShaderEffect {
			required property int index
			readonly property real first: 4 * index
			readonly property var all: [0, 1, 2, 3].map(
				k => Motion.foamDrop(first + k, root.tear, root.holeAt.x, root.holeAt.y, [0, 0, 0, 0, 0])
			)
			readonly property var span: Motion.foamSpray(all)
			readonly property vector4d box: Qt.vector4d(span[0], span[1], span[2], span[3])
			readonly property matrix4x4 four: {
				const [a, b, c, d] = all;
				return Qt.matrix4x4(a[0], b[0], c[0], d[0], a[1], b[1], c[1], d[1], a[2], b[2], c[2], d[2], a[3], b[3], c[3], d[3]);
			}
			readonly property vector4d size: Qt.vector4d(all[0][4], all[1][4], all[2][4], all[3][4])
			readonly property real pixel: 1 / Math.max(1, root.radius0)
			readonly property real has: root.picture ? 1 : 0
			readonly property vector4d view: root.view
			readonly property var source: root.source
			visible: span[2] > span[0]
			x: root.width / 2 + span[0] * root.radius0; y: root.height / 2 + span[1] * root.radius0
			width: (span[2] - span[0]) * root.radius0; height: (span[3] - span[1]) * root.radius0
			vertexShader: Qt.resolvedUrl("shaders/plain.vert.qsb")
			fragmentShader: Qt.resolvedUrl("shaders/spray.frag.qsb")
		}
	}
	// The bubble's radius when it tore. The new one that closes in its place is smaller.
	property real radius0: 1
	onTearChanged: if (tear >= 0 && tear < Motion.FOAM.tear) radius0 = radius
}
