import QtQuick
import qs
import qs.parts
import qs.seseragi
import "choose.mjs" as Sums

// Chooses a part of the screen, for a screenshot or a recording. It begins with the window in
// use; Tab goes to the next one, the arrow keys move and size the part, the pointer draws one.
// The outline flows from one window to the next. While it is dragged it stays under the pointer,
// and snaps to the edges of windows and to edges in the picture.
Item {
	id: root
	// It has the keys and the pointer.
	property bool on: false
	// Screen pixels per unit here; the part always lies on whole pixels.
	property real dense: 1
	property var part: ({ x: 0, y: 0, width: width, height: height })
	// The windows, the one in use first; the whole screen comes last.
	property var offers: []
	// The part of last time, for R, or null.
	property var last: null
	// Straight edges in the picture, from Watari: { x: [[place, from, to]], y: … }, in units.
	property var found: ({ x: [], y: [] })
	// The picture underneath, for the loupe. Without one there is no loupe.
	property Item picture: null
	// Drawing a part or clicking a window takes it at once; otherwise it waits for Enter.
	property bool quick: true
	property color color: Theme.accent
	property real dim: 0.5
	property real within: 0
	property real lift: 0
	property real ring: 1
	signal taken()

	readonly property bool pressed: hand.pressed
	// Where the outline is now, for the plate and the count.
	readonly property alias light: pour
	readonly property real foot: pour.headY + pour.headH
	readonly property real brow: pour.headY - pour.headH
	readonly property bool moving: pour.moving || lx.moving || ly.moving || lw.moving || lh.moving

	// --- Moving the part.
	// `part` changes at once and the outline follows: run() flows there, give() springs, hold() is instant.
	function run(p: var) {
		// Flow from where the outline is seen now, not from where it was going.
		const x = pour.x, y = pour.y, w = pour.width, h = pour.height;
		settle(); pour.put(x, y, w, h, 3);
		part = p; pour.go(p.x, p.y, p.width, p.height, 3);
	}
	function give(p: var, feel: var) {
		const w = part;
		feels = feel ?? Water.snap; part = p;
		lx.shift(w.x - p.x); ly.shift(w.y - p.y); lw.shift(w.width - p.width); lh.shift(w.height - p.height);
		lay();
	}
	function hold(p: var) { part = p; lay(); }
	// How far the outline still is behind the part.
	property var feels: Water.snap
	component Behind: Spring { feel: root.feels; onValueChanged: root.lay() }
	Behind { id: lx; to: root.away ? -root.far : 0 }
	Behind { id: ly; to: root.away ? -root.far : 0 }
	Behind { id: lw; to: root.away ? 2 * root.far : 0 }
	Behind { id: lh; to: root.away ? 2 * root.far : 0 }
	function lay() { if (begun) pour.put(part.x + lx.value, part.y + ly.value, part.width + lw.value, part.height + lh.value, 3); }
	function settle() { for (const s of [lx, ly, lw, lh]) if (s.value !== 0 || s.moving) { s.hold(); s.put(0, 0); s.release(); } }
	Pour { id: pour }

	// The outline comes in from a little outside the part, and leaves the same way.
	readonly property real far: 26
	property bool begun: false
	property bool away: false
	function begin(p: var) {
		part = p; begun = true; feels = Water.calm;
		pour.goal = 1; pour.put(p.x, p.y, p.width, p.height, 3); pour.jump();
		lx.from(-far); ly.from(-far); lw.from(2 * far); lh.from(2 * far);
		lay();
	}
	onAwayChanged: feels = Water.calm

	// --- Choosing.
	property int offer: 0
	// The part has not been changed by hand yet, so hovering a window still chooses it.
	property bool loose: true
	function fits(r: var): var { return Sums.within(r, width, height, dense); }
	function suggest(i: int) {
		const n = offers.length;
		if (!n) return;
		offer = (i % n + n) % n; loose = true;
		run(offers[offer]);
	}
	readonly property var lines: {
		const x = [[0, 0, height], [width, 0, height]], y = [[0, 0, width], [height, 0, width]];
		for (const o of offers) {
			x.push([o.x, o.y, o.y + o.height], [o.x + o.width, o.y, o.y + o.height]);
			y.push([o.y, o.x, o.x + o.width], [o.y + o.height, o.x, o.x + o.width]);
		}
		return { x: x.concat(found.x), y: y.concat(found.y) };
	}
	// False for a key that does nothing here.
	function key(e: var): bool {
		const shift = !!(e.modifiers & Qt.ShiftModifier), ctrl = !!(e.modifiers & Qt.ControlModifier),
			alt = !!(e.modifiers & Qt.AltModifier);
		const way = ({
			[Qt.Key_Left]: [-1, 0], [Qt.Key_H]: [-1, 0], [Qt.Key_Right]: [1, 0], [Qt.Key_L]: [1, 0], [Qt.Key_Up]: [0, -1],
			[Qt.Key_K]: [0, -1], [Qt.Key_Down]: [0, 1], [Qt.Key_J]: [0, 1]
		})[e.key];
		if (e.key === Qt.Key_Space) { if (hand.pressed && !e.isAutoRepeat) hand.carry(true); return true; }
		if (hand.pressed) return true;
		if (way) {
			const p = Sums.keyed(part, way, shift, ctrl ? 1 / dense : 10, alt, lines, width, height, dense);
			loose = false; give(p);
			if (ctrl) { eye.look(shift ? p.x + p.width : p.x, shift ? p.y + p.height : p.y, shift ? 1 : -1); shut.restart(); }
		}
		else if (e.key === Qt.Key_Tab || e.key === Qt.Key_Backtab) {
			Sounds.play("move");
			suggest(offer + (e.key === Qt.Key_Tab ? 1 : -1));
		}
		else if (e.key === Qt.Key_R) { if (last) { Sounds.play("move"); loose = false; run(fits(last)); } else Sounds.play("no"); }
		else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) taken();
		else return false;
		return true;
	}
	function released(e: var) { if (e.key === Qt.Key_Space && !e.isAutoRepeat && hand.pressed) hand.carry(false); }

	// --- What is seen.
	Lit {
		anchors.fill: parent
		pour: pour; color: root.color
		dim: root.dim; within: root.within; lift: root.lift; ring: root.ring; glow: 0.34 * root.ring * (1 - 0.6 * root.lift)
	}
	// The edge the part has snapped to, drawn a little beyond it.
	component Guide: Rectangle {
		id: guide
		property real at: NaN
		property real place: 0
		onAtChanged: if (!isNaN(at)) place = at
		color: root.color; opacity: seen.value * 0.8; visible: opacity > 0.01
		Spring { id: seen; to: root.on && hand.pressed && !isNaN(guide.at) ? 1 : 0; feel: Water.snap; epsilon: 0.01 }
	}
	Guide { at: hand.edgeX; x: place - 0.5; y: root.part.y - 28; width: 1; height: root.part.height + 56 }
	Guide { at: hand.edgeY; y: place - 0.5; x: root.part.x - 28; height: 1; width: root.part.width + 56 }

	// The handles. One grows under the pointer and shrinks a little when pressed.
	Spring {
		id: grips
		to: root.on && root.begun && !root.away && !(hand.pressed && hand.how === "new") ? 1 : 0
		feel: Water.drop
		epsilon: 0.005
	}
	Repeater {
		model: Sums.GRIPS
		Rectangle {
			id: knob
			required property var modelData
			readonly property bool corner: modelData[0] !== 0 && modelData[1] !== 0
			readonly property bool mine: hand.over !== null && hand.over[0] === modelData[0] && hand.over[1] === modelData[1]
			// A short side only has room for its corners.
			readonly property real room: Math.min(1, Math.max(0, ((modelData[0] ? pour.headH : pour.headW) * 2 - 56) / 40))
			width: modelData[0] === 0 ? 26 : corner ? 11 : 6; height: modelData[1] === 0 ? 26 : corner ? 11 : 6
			// On the outline, but never off the screen.
			x: Math.max(3, Math.min(root.width - width - 3, pour.headX + modelData[0] * (pour.headW + 1) - width / 2))
			y: Math.max(3, Math.min(root.height - height - 3, pour.headY + modelData[1] * (pour.headH + 1) - height / 2))
			radius: Math.min(width, height) / 2
			color: Theme.base; border { width: 2; color: root.color }
			scale: Math.max(0, grips.value * (corner ? 1 : room) * grown.value); visible: scale > 0.01 && root.ring > 0.01
			opacity: Math.min(1, root.ring)
			Spring { id: grown; to: !knob.mine ? 1 : hand.pressed ? 1.25 : 1.6; feel: Water.drop; epsilon: 0.005 }
		}
	}

	// The size in pixels: above the part where that is clear of the bar, otherwise just inside it.
	Rectangle {
		Spring { id: told; to: root.on && root.begun && !root.away ? 1 : 0; feel: Water.snap; epsilon: 0.01 }
		Spring { id: inside; to: root.part.y > 84 ? 0 : 1; feel: Water.flow; epsilon: 0.005 }
		// Inside a part that reaches under the bar it stays below the bar, if the part is high enough.
		readonly property real seat: Math.max(root.brow + 10, root.part.height > 110 ? 56 : 8)
		x: Math.max(8, Math.min(root.width - width - 8, pour.headX - pour.headW + 12 * inside.value))
		y: Math.max(8, root.brow - 36 + (seat - root.brow + 36) * inside.value)
		width: large.implicitWidth + 18; height: 26; radius: Theme.round.inner
		color: Theme.base; opacity: told.value; visible: opacity > 0
		border { width: 1; color: Theme.alpha(Theme.text, 0.12) }
		Label {
			id: large; anchors.centerIn: parent
			text: Math.round(root.part.width * root.dense) + " × " + Math.round(root.part.height * root.dense)
			font.features: ({ tnum: 1 })
		}
	}

	// --- The pointer.
	MouseArea {
		id: hand
		anchors.fill: parent
		visible: root.on
		hoverEnabled: true
		// The side under the pointer, and what a drag does: "new", "move", or that side. While Space
		// is held it is always "move".
		property var over: null
		property var how: "new"
		property var begunAs: "new"
		property point from
		property var was: null
		property bool drawn: false
		property real edgeX: NaN
		property real edgeY: NaN
		// Where the pointer was at first. It chooses nothing until it has moved from there.
		property var first: null
		cursorShape: pressed && how === "move" ? Qt.ClosedHandCursor : !over ? Qt.CrossCursor : !over[1] ? Qt.SizeHorCursor
			: !over[0] ? Qt.SizeVerCursor : over[0] === over[1] ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor
		onVisibleChanged: { over = null; first = null; if (!visible) eye.shown = false; }
		onExited: if (!pressed) over = null
		onPressed: e => {
			over = Sums.grip(root.part, e.x, e.y); how = begunAs = over ?? "new"; was = root.part; drawn = false; edgeX = edgeY = NaN;
			// A new part snaps to an edge near its first corner, too.
			const x = Sums.near(e.x, root.lines.x, e.y, e.y, 5), y = Sums.near(e.y, root.lines.y, e.x, e.x, 5),
				free = e.modifiers & Qt.ControlModifier;
			from = over || free ? Qt.point(e.x, e.y) : Qt.point(isNaN(x) ? e.x : x, isNaN(y) ? e.y : y);
			if (over) { eye.look(e.x, e.y, 1); Sounds.play("press"); }
		}
		// While Space is held, the part being drawn moves instead of growing.
		function carry(on: bool) {
			if (!drawn || on === (how === "move")) return;
			const p = root.part;
			// A new part goes on growing from the corner nearest the pointer.
			how = on ? "move" : begunAs !== "new" ? begunAs : [mouseX < p.x + p.width / 2 ? -1 : 1, mouseY < p.y + p.height / 2 ? -1 : 1];
			was = p; from = Qt.point(mouseX, mouseY);
		}
		onPositionChanged: e => {
			if (!pressed) { hover(e.x, e.y); return; }
			if (!drawn && Math.hypot(e.x - from.x, e.y - from.y) < (how === "new" ? 6 : 1)) return;
			const r = Sums.pulled(
				how, was, from.x, from.y, e.x, e.y, root.lines, e.modifiers & Qt.ControlModifier ? 0 : 7, root.width, root.height,
				root.dense
			);
			// The part follows the pointer exactly. Only snapping to an edge, or off one, is animated.
			const leaps = !same(r.x, edgeX) || !same(r.y, edgeY);
			edgeX = r.x; edgeY = r.y; root.loose = false;
			if (!drawn && how === "new") root.run(r.part);
			else if (leaps) root.give(r.part); else root.hold(r.part);
			drawn = true;
			eye.look(isNaN(r.x) ? e.x : r.x, isNaN(r.y) ? e.y : r.y, 1);
		}
		function same(a: real, b: real): bool { return a === b || isNaN(a) && isNaN(b); }
		function hover(x: real, y: real) {
			if (!first) { first = Qt.point(x, y); return; }
			if (Math.hypot(x - first.x, y - first.y) < 4 && over === null) return;
			const g = Sums.grip(root.part, x, y);
			if (!g !== !over || g && (g[0] !== over[0] || g[1] !== over[1])) over = g;
			// Between two windows, the last one stays chosen.
			if (over || !root.loose) return;
			const i = Sums.under(root.offers, x, y);
			if (i >= 0 && i !== root.offer && i < root.offers.length - 1) root.suggest(i);
		}
		onReleased: e => {
			eye.shown = false; edgeX = edgeY = NaN;
			const moved = drawn;
			drawn = false;
			// After a drag by a handle it waits for Enter: there may be more to adjust.
			if (begunAs !== "new") return;
			// A click without a drag takes the window under it.
			if (!moved) { const i = Sums.under(root.offers, e.x, e.y); if (i >= 0) root.suggest(i); }
			if (root.quick) root.taken();
		}
		onCanceled: { eye.shown = false; edgeX = edgeY = NaN; drawn = false; }
	}

	// The loupe: the pixels under the pointer, enlarged while a part is drawn, sized, or moved pixel by pixel.
	Timer { id: shut; interval: 900; onTriggered: if (!hand.pressed) eye.shown = false }
	Item {
		id: eye
		property bool shown: false
		property point at
		// Which side of the pointer it is on. It changes sides where there is no room.
		property int side: 1
		function look(x: real, y: real, to: int) { at = Qt.point(x, y); side = to; shown = root.picture !== null; }
		readonly property int many: 17
		readonly property real wide: many * 8
		readonly property bool east: side > 0 ? at.x + wide + 40 < root.width : at.x - wide - 40 < 0
		readonly property bool south: side > 0 ? at.y + wide + 40 < root.height : at.y - wide - 40 < 0
		Spring { id: seenEye; to: eye.shown ? 1 : 0; feel: Water.drop; epsilon: 0.004 }
		Spring { id: across; to: eye.east ? 28 : -28 - eye.wide; feel: Water.flow }
		Spring { id: down; to: eye.south ? 28 : -28 - eye.wide; feel: Water.flow }
		x: at.x + across.value; y: at.y + down.value; width: wide; height: wide
		scale: 0.6 + 0.4 * seenEye.value; opacity: Math.min(1, seenEye.value); visible: opacity > 0.01
		transformOrigin: east ? south ? Item.TopLeft : Item.BottomLeft : south ? Item.TopRight : Item.BottomRight
		Loader {
			anchors.fill: parent
			active: eye.visible && root.picture !== null
			sourceComponent: Clip {
				radius: width / 2; color: Theme.base
				ShaderEffectSource {
					anchors.fill: parent
					sourceItem: root.picture; smooth: false
					readonly property real units: eye.many / root.dense
					// Aligned to whole pixels, so that none is cut.
					sourceRect: Qt.rect(
						Math.round((eye.at.x - units / 2) * root.dense) / root.dense,
						Math.round((eye.at.y - units / 2) * root.dense) / root.dense, units, units
					)
				}
				Rectangle { x: Math.floor(eye.many / 2) * 8 - 0.5; width: 1; height: parent.height; color: root.color; opacity: 0.8 }
				Rectangle { y: Math.floor(eye.many / 2) * 8 - 0.5; height: 1; width: parent.width; color: root.color; opacity: 0.8 }
			}
		}
		Rectangle { anchors.fill: parent; radius: width / 2; color: "transparent"; border { width: 2; color: root.color } }
	}
	readonly property var says: ({
		grip: hand.over, loupe: eye.shown, edges: [hand.edgeX, hand.edgeY].map(v => isNaN(v) ? null : v),
		found: found.x.length + found.y.length,
		light: [pour.headX - pour.headW, pour.headY - pour.headH, pour.headW * 2, pour.headH * 2] })
}
