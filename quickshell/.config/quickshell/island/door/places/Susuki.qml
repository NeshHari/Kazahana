import QtQuick
import qs.seseragi
import qs.door
import "ukiyo.mjs" as Ukiyo

// The meadow with the large moon or sun. The bird sits on a low bough that comes out of the grass.
// With each letter fireflies light up, or by day petals appear, and stay. If the password was wrong the
// wind goes through the grass once, from left to right, and takes them along.
Place {
	id: root
	readonly property var plan: Ukiyo.susuki(Math.max(1, width), Math.max(1, height), wall?.drawn ?? true)
	// A colour of the scene, by night and by day, in its first set and in its second (LivingScene.dress).
	function two(night: color, day: color, night2: color, day2: color): color { return dress ? (root.day ? day2 : night2) : root.day ? day : night; }
	readonly property var lights: Ukiyo.lights(plan, Math.max(1, width), Math.max(1, height), day)
	big: plan.size / size
	function roost(t: real): var { return branch.roost(t); }

	function box(r: var): rect { return Qt.rect(r.x, r.y, r.width, r.height); }
	timeRoom: box(plan.timeRoom)
	fieldRoom: box(plan.fieldRoom)
	edgeRoom: box(plan.edgeRoom)
	ink: day ? "#2f2a33" : "#f0e5c8"

	light: {
		const o = roost(0), dx = disc.x - o.x, dy = disc.y - o.y + 70 * size * big, l = Math.hypot(dx, dy) || 1;
		return {
			from: Qt.point(dx / l, dy / l), strength: 1, key: two("#fffaea", "#ffeedd", "#fff3d6", "#fff2d8"), fill: two("#7b95b3", "#b2949e", "#9a9079", "#a89c78"),
			rim: two("#fff6d6", "#ff8d55", "#ffd98f", "#f58a3c"), shadow: two("#99050814", "#991a121f", "#990b0d0a", "#99211609")
		};
	}

	// --- The wind of the scene itself.
	readonly property Item scenery: wall?.live ?? null
	readonly property bool still: Water.reduced || !scenery || scenery.frozen
	// The blades part around x, a share of the screen's width.
	function blow(x: real, push: real, anew: bool) {
		if (still) return;
		const part = scenery.springs.part;
		// Not while they still move: they would jump to the new place.
		if (anew || !part.moving) scenery.origin = Qt.point(x, 0.75);
		part.push(push);
	}
	// How many gusts there were, and how far the current one is: 0 at the left, 1 when it is over.
	property int winds: 0
	readonly property real way: Math.max(0, Math.min(1, gust.value - winds + 1))
	function past(g: real): real { return -0.15 + 1.3 * g; }
	Spring {
		id: gust
		to: root.winds
		feel: [1.25, 0]
		epsilon: 0.002
		onValueChanged: if (moving && !root.still) root.scenery.origin = Qt.point(root.past(root.way), 0.75)
	}
	// How much was lit when the wind came. The wind blows it out as it passes.
	property real had: 0

	function answer(way: int) { branch.answer(way); }
	function refuse(hard: real) {
		branch.refuse(hard * 0.6);
		if (way < 1) return; // it still blows
		had = felt.grown.value;
		winds++;
		blow(past(0), 3.1 * hard, true);
	}
	function land(push: real) { branch.land(push); blow(plan.x / width, push * 0.007, false); }
	// The grass opens under the bird and the disc brightens. The desktop's wallpaper takes over from there.
	function leave() { branch.leave(); blow(plan.x / width, 1.3, false); if (!still) scenery.springs.wake.push(5); }
	function come() { branch.come(); }
	readonly property Felt felt: Felt { place: root; many: root.lights.length }
	// A gust copies the lights into `had`, and they are blown out from there.
	springs: Object.assign({ lights: felt.grown, gust: gust }, branch.springs)
	function state(): var {
		return { felt: felt.state(), had: had, winds: winds, from: scenery ? [scenery.origin.x, scenery.origin.y] : null };
	}
	function take(s: var) {
		if (s.felt) felt.take(s.felt);
		had = s.had ?? 0;
		winds = s.winds ?? 0;
		if (s.from && scenery) scenery.origin = Qt.point(s.from[0], s.from[1]);
	}

	back: Branch {
		id: branch
		anchors.fill: parent
		place: root; plan: root.plan
		ink: root.two("#040b14", "#2b262f", "#101210", "#33231a")
		wash: root.two("#0c2439", "#665e66", "#2c3324", "#76693a")
		glow: root.two("#f0e5c8", "#ec6b54", "#f1d497", "#e0762c")
	}
	front: Item {
		anchors.fill: parent
		Repeater {
			model: root.lights
			Mote {
				required property int index
				required property var modelData
				// How far the wind has passed it.
				readonly property real blown: {
					const p = Math.max(0, Math.min(1, (root.past(root.way) - modelData.x / Math.max(1, root.width) + 0.04) / 0.2));
					return p * p * (3 - 2 * p);
				}
				readonly property real now: root.felt.part(index, root.felt.grown.value)
				readonly property real old: blown < 1 ? root.felt.part(index, root.had) * (1 - blown) : 0
				lit: old + now * blown
				// How much of its light is already moving with the wind.
				readonly property real off: lit > 0.001 ? blown * old / lit : 0
				light: root.day ? 1 : 0; dress: root.dress; unit: root.plan.unit; big: modelData.big; turn: modelData.turn + 2.4 * off
				// It rises out of the grass, or sinks from the air by day, and leaves with the wind.
				px: modelData.x + root.plan.unit * (0.13 * off + (root.day ? -0.030 * (1 - lit) : 0))
				py: modelData.y + root.plan.unit * ((root.day ? -0.035 : 0.022) * (1 - lit) - 0.045 * off)
			}
		}
		Meadow {
			visible: root.wall !== null
			wall: root.wall; about: root.plan.x; more: branch.springs.drawn.value
			// Up to the bird's feet, never in front of its face.
			readonly property real starts: root.plan.y - 34 * root.plan.size
			part: Qt.rect(0, starts, Math.min(root.width, root.plan.x + 0.36 * root.plan.unit), root.height - starts)
		}
	}
}
