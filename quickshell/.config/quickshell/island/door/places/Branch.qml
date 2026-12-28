import QtQuick
import qs.seseragi
import qs.door
import "ukiyo.mjs" as Ukiyo

// A bare branch in a few brush strokes, and the buds on it. It gives way under the bird and
// swings. `plan` comes from ukiyo.mjs: `limbs`, of which the first is the main one, and where on
// that the bird sleeps (`perch`) and is awake (`near`).
Item {
	id: root
	required property Item place
	required property var plan
	// Each { on, at, off, size, turn }: on which limb (by its seed), where along it, how far beside it.
	property var buds: []
	property color ink
	property color wash
	property color glow
	property color petal
	// The petal's colour at its base, and the middle of the blossom.
	property color deep
	property color heart
	readonly property real size: plan.size
	readonly property vector2d sun: { const l = place.light.from; return Qt.vector2d(l.x, l.y); }

	// How far the main limb hangs down at t.
	function given(t: real): real { return sag.value * t * t / (plan.perch * plan.perch); }
	// Where the bird stands on it, from asleep (0) to awake (1).
	function roost(part: real): var {
		const t = plan.perch + (plan.near - plan.perch) * part, o = Ukiyo.beside(plan.limbs[0], t, 0);
		// Turned with the slope of the branch between its feet, also while that swings.
		const a = Ukiyo.beside(plan.limbs[0], t - 0.03, 0), b = Ukiyo.beside(plan.limbs[0], t + 0.03, 0), way = b.x < a.x ? -1 : 1;
		return {
			x: o.x, y: o.y + 2 * size + given(t),
			turn: 0.9 * Math.atan2(way * (b.y + given(t + 0.03) - a.y - given(t - 0.03)), Math.abs(b.x - a.x)) * 180 / Math.PI
		};
	}

	function answer(way: int) { sag.push(way * 16 * size); sway.push((place.letters ? way * 34 : -60) * size); }
	function refuse(hard: real) { sag.push(190 * hard * size); sway.push(-260 * hard * size); }
	function land(push: real) { sag.push(push * size); sway.push(push * 0.7 * size); }
	function leave() { sag.push(70 * size); }
	// The brush draws the branch again.
	function come() { if (!Water.reduced) drawn.from(0); }
	readonly property var springs: ({ grown: felt.grown, sag: sag, sway: sway, drawn: drawn })
	readonly property Felt felt: Felt { place: root.place; many: root.buds.length }
	Spring {
		id: sag
		to: root.place.mood === "open" ? -6 * root.size : root.place.mood === "asleep" ? 7 * root.size
			: root.place.mood === "tired" ? 3 * root.size : 0
		feel: [1.0, 0.42]
		epsilon: 0.12
	}
	Spring {
		id: sway
		to: root.place.mood === "open" ? -5 * root.size : root.place.mood === "asleep" ? 5 * root.size : 0
		feel: [1.35, 0.5]
		epsilon: 0.12
	}
	Spring { id: drawn; to: 1; feel: [0.95, 0]; epsilon: 0.002 }
	// How much of a twig is drawn: it starts once the brush has passed the place where it grows.
	function twig(at: real): real { return Math.max(0, Math.min(1, (drawn.value - at) / Math.max(0.05, (1 - at) * 0.9))); }

	component One: Stroke {
		unit: root.size
		ink: root.ink
		wash: root.wash
		glow: root.glow
		sun: root.sun
		lit: 0.75 * root.place.light.strength
	}
	Repeater {
		model: root.plan.limbs.length - 1
		One {
			required property int index
			readonly property var it: root.plan.limbs[index + 1]
			curve: it.curve; thick: Qt.vector2d(it.thick[0], it.thick[1]); seed: it.seed; rough: it.rough
			base: Qt.vector2d(0, root.given(it.at)); bend: Qt.vector2d(sway.value * 0.12, sway.value * 0.5)
			drawn: root.twig(it.at)
		}
	}
	One {
		readonly property var it: root.plan.limbs[0]
		curve: it.curve; thick: Qt.vector2d(it.thick[0], it.thick[1]); seed: it.seed; rough: it.rough
		bend: Qt.vector2d(0, sag.value / (root.plan.perch * root.plan.perch))
		drawn: drawn.value
	}
	Repeater {
		model: root.buds
		Bloom {
			required property int index
			required property var modelData
			readonly property var limb: root.plan.limbs.find(l => l.seed === modelData.on) ?? null
			readonly property var spot: limb ? Ukiyo.beside(limb, modelData.at, modelData.off * root.size) : ({ x: 0, y: 0 })
			readonly property real main: limb === root.plan.limbs[0] ? modelData.at : limb?.at ?? 0
			readonly property real tip: limb === root.plan.limbs[0] ? 0 : modelData.at * modelData.at
			// It appears once the brush has passed.
			readonly property real there: Math.max(
				0, Math.min(1, ((limb === root.plan.limbs[0] ? drawn.value : root.twig(main)) - modelData.at * 0.86) * 7.2)
			)
			visible: limb !== null && there > 0
			px: spot.x + tip * sway.value * 0.12
			py: spot.y + root.given(main) + tip * sway.value * 0.5
			size: root.size * modelData.size * there; seed: index
			open: root.felt.part(index, felt.grown.value); turn: modelData.turn + sway.value * 0.001 / root.size
			petal: root.petal; deep: root.deep; heart: root.heart; bark: root.wash
		}
	}
}
