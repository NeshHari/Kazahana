import QtQuick
import qs.seseragi
import "shore.mjs" as Plan

// The dragon. The bird sits on its back, between two spines of the second arch. A letter wakes embers
// between the scales near its feet. If the password was wrong the dragon breathes in once and they go
// out; if it was right they run down the whole body as the bird flies.
Place {
	id: root
	readonly property bool still: wall !== null && !wall.drawn
	readonly property bool cut: still && Plan.shows(width, height)
	readonly property var plan: Plan.garyu(Math.max(1, width), Math.max(1, height), !cut)
	big: plan.size / size
	shades: true
	// How far it has breathed in: from here, or from the whole scene waking up (garyu.frag).
	readonly property real breath: stirs.value + Math.max(0, Math.min(1.2, wall?.live?.wakeAmt ?? 0))
	function seatAt(t: real): var {
		const [a, b] = plan.seats, gap = a.gap + (b.gap - a.gap) * t;
		return Object.assign(Plan.onArch(plan.arch, gap, a.v + (b.v - a.v) * t, breath), { gap: gap });
	}
	function roost(t: real): var { const s = seatAt(t), p = plan.at.to(s.x, s.y); return { x: p.x, y: p.y, turn: s.gap * 14 }; }
	aim: Qt.point(plan.aim.x, plan.aim.y)

	timeRoom: Qt.rect(plan.timeRoom.x, plan.timeRoom.y, plan.timeRoom.width, plan.timeRoom.height)
	fieldRoom: Qt.rect(plan.fieldRoom.x, plan.fieldRoom.y, plan.fieldRoom.width, plan.fieldRoom.height)
	edgeRoom: Qt.rect(plan.edgeRoom.x, plan.edgeRoom.y, plan.edgeRoom.width, plan.edgeRoom.height)
	// Deeper and lighter in the second set: there the clock crosses a darker hill.
	ink: day ? (dress ? "#352c55" : "#4d3f70") : dress ? "#fff0df" : "#fae3cb"
	// The second of each pair is for the scene's second set of colours: gold and rose light, and the sky's iris all round.
	function pick(of: var): string { return of[dress] ?? of[0]; }
	light: day ? ({ from: Qt.point(-0.45, -0.89), key: pick(["#fff3e4", "#fff6ea"]), fill: pick(["#b3a9dc", "#c9adc4"]), rim: pick(["#ffa75e", "#eda352"]), strength: 1 })
		: ({ from: Qt.point(-0.85, 0.53), key: pick(["#ffe3c8", "#fbe3cd"]), fill: pick(["#b3a3c0", "#aaa1c4"]), rim: pick(["#ffab6e", "#f6bc80"]), strength: 1 })
	shade: day ? pick(["#38302a48", "#38443a5c"]) : pick(["#99050814", "#990f0d17"])

	// --- What happens.
	// How many embers glow, 0 to 1, and a seed for which.
	property real glow: 0
	property real seed: Math.random() * 40
	property int had: 0
	onLettersChanged: {
		const way = letters > had ? 1 : -1;
		for (let n = Math.min(12, Math.abs(letters - had)); n > 0; n--) glow = Plan.stir(glow, way, Math.random());
		had = letters;
		if (letters === 0) glow = 0;
		embers.push(way * 3.3);
	}
	function refuse(hard: real) { glow = 0; stirs.push(15 * hard); }
	// They flare up where the bird lands.
	function land(push: real) { embers.push(push / 30); }

	springs: ({ embers: embers, stirs: stirs, glide: glide, quiet: quiet })
	function state(): var { return { glow, seed }; }
	function take(s: var) { glow = s.glow; seed = s.seed; had = letters; }
	readonly property bool going: mood === "open"
	Spring { id: embers; to: root.mood === "asleep" || root.going ? 0 : root.glow; feel: root.going ? [0.5, 0] : [0.9, 0]; epsilon: 0.003 }
	Spring { id: stirs; to: 0; feel: [1.5, 0]; epsilon: 0.003 }
	Spring { id: glide; to: root.going ? 1 : 0; feel: [1.15, 0]; epsilon: 0.003 }
	// The clouds behind the text lose their lines while it is there.
	Spring { id: quiet; to: root.going ? 0 : 1; feel: root.going ? [0.5, 0] : [0.9, 0]; epsilon: 0.004; Component.onCompleted: from(0) }

	readonly property var numbers: {
		const s = seatAt(seat),
			share = r => Qt.vector4d(
				(r.x + r.width / 2 - told.x0) / told.cut.width, (r.y + r.height / 2 - told.y0) / told.cut.height,
				r.width / 2 / told.cut.width, r.height / 2 / told.cut.height
			);
		return {
			perch: Qt.vector4d(s.x, s.y, plan.size / plan.at.k, 1 - lifted), nest: Qt.vector2d(s.u, seed),
			warm: Math.max(0, embers.value), glide: glide.value, stirs: Math.max(0, stirs.value),
			hushed: quiet.value, hush: share(timeRoom), hush2: share(fieldRoom)
		};
	}
	Told {
		id: told; anchors.fill: parent
		place: root
		here: quiet.value
		numbers: root.numbers
		readonly property real x0: (width - cut.width) / 2
		readonly property real y0: (height - cut.height) / 2
	}

	// The same scene drawn once more around the bird: a spine on each side in front of it, and the
	// dragon's back, which hides its tail.
	component Near: Item {
		id: near
		property real part: 1
		readonly property point at: { const p = root.roost(root.seat); return Qt.point(p.x, p.y); }
		readonly property real one: root.plan.size
		x: Math.floor(at.x - 130 * one); y: Math.floor(at.y - 110 * one)
		width: Math.ceil(260 * one); height: Math.ceil(150 * one)
		clip: true
		opacity: Math.max(0, 1 - 2.5 * root.lifted)
		visible: opacity > 0 && root.wall !== null
		LivingScene {
			x: told.x0 - near.x; y: told.y0 - near.y
			width: told.cut.width; height: told.cut.height
			sceneName: "garyu"; isLight: root.day; dress: root.dress; fine: 0; frozen: true
			dpr: root.wall?.dots ?? 1; windSpeed: root.still ? 0 : root.wall?.wind ?? 0
			// In step with the wall's scene, also while that moves: the embers depend on it.
			readonly property real by: root.wall?.live?.mistFlow ?? 0
			onByChanged: stand(by)
			Component.onCompleted: stand(by)
			before: near.part
			spines: { const s = root.plan.spines[root.seat < 0.5 ? 0 : 1]; return Qt.vector2d(s[0], s[1]); }
			perch: root.numbers.perch; nest: root.numbers.nest; warm: root.numbers.warm; glide: root.numbers.glide; stirs: root.breath
		}
	}
	hides: Near { part: 2 }
	// Hidden in fog: that lies in front of every other spine, but behind these.
	front: Near { opacity: Math.max(0, 1 - 2.5 * root.lifted) * Math.max(0, 1 - 2 * root.fog) }
}
