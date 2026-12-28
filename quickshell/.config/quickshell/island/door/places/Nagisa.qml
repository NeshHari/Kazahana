import QtQuick
import qs.seseragi
import "shore.mjs" as Plan

// The shore, seen from above. The bird sits on the large stone in the raked sand. A letter sends a
// ring out through the sand, which keeps it. If the password was wrong a wave comes up a little way and
// smooths the sand; if it was right the bird flies out with the three white birds.
Place {
	id: root
	readonly property bool still: wall !== null && !wall.drawn
	readonly property bool cut: still && Plan.shows(width, height)
	readonly property var plan: Plan.nagisa(Math.max(1, width), Math.max(1, height), !cut)
	big: plan.size / size
	shades: true
	above: 0.35
	function seatAt(t: real): var { const [a, b] = plan.seats; return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t }; }
	function roost(t: real): var { const s = seatAt(t), p = plan.at.to(s.x, s.y); return { x: p.x, y: p.y, turn: 0 }; }
	aim: Qt.point(plan.aim.x, plan.aim.y)

	timeRoom: Qt.rect(plan.timeRoom.x, plan.timeRoom.y, plan.timeRoom.width, plan.timeRoom.height)
	fieldRoom: Qt.rect(plan.fieldRoom.x, plan.fieldRoom.y, plan.fieldRoom.width, plan.fieldRoom.height)
	edgeRoom: Qt.rect(plan.edgeRoom.x, plan.edgeRoom.y, plan.edgeRoom.width, plan.edgeRoom.height)
	ink: day ? "#17364a" : "#e3f0ff"
	groundInk: day ? "#5a3f52" : "#dcdcf2"
	// Catppuccin's blue sea sparks, or Rosé Pine's surf in rose and iris.
	light: dress ? (day ? { from: Qt.point(-0.756, -0.655), key: "#fbf6ff", fill: "#cbb6da", rim: "#ffb8a8", strength: 1 }
			: { from: Qt.point(-0.9, -0.44), key: "#f9f0f3", fill: "#a99cc8", rim: "#f5a3b4", strength: 1 })
		: day ? ({ from: Qt.point(-0.756, -0.655), key: "#f6fdff", fill: "#9dbadd", rim: "#7fe6f4", strength: 1 })
		: ({ from: Qt.point(-0.9, -0.44), key: "#eaf6ff", fill: "#9dadda", rim: "#8fe0ff", strength: 1 })
	spark: dress ? (day ? "#ea9d34" : "#f6c177") : day ? "#ee8a4a" : "#fab387"
	shade: dress ? (day ? "#38402a48" : "#990b0912") : day ? "#38302a48" : "#99050814"

	// --- What happens.
	// How far from the stone the sand is raked in rings, 0 to 1.
	property real kept: 0
	property int had: 0
	onLettersChanged: {
		const way = letters > had ? 1 : -1;
		for (let n = Math.min(12, Math.abs(letters - had)); n > 0; n--) kept = Plan.stir(kept, way, Math.random());
		had = letters;
		if (letters === 0) kept = 0;
		if (way > 0 && !going) rings.to += 1;
	}
	function refuse(hard: real) { kept = 0; tide.push(13 * hard); }
	function land(push: real) { rings.to += 1; }

	springs: ({ rake: rake, rings: rings, tide: tide, away: away, quiet: quiet })
	function state(): var { return { kept, rung: rings.to }; }
	function take(s: var) { kept = s.kept; rings.to = s.rung; had = letters; }
	readonly property bool going: mood === "open"
	// The wave has to be there before the sand is smooth.
	Spring {
		id: rake
		to: root.mood === "asleep" || root.going ? 0 : root.kept
		feel: root.going ? [0.7, 0] : root.kept > 0 ? [0.8, 0] : [1.5, 0]
		epsilon: 0.002
	}
	// Counts the rings: the fraction is how far the current one has run out, and fast typing makes them
	// faster. It starts at a random number, or the state sent to the island (Scene.state) would tell how
	// many letters there were.
	Spring { id: rings; feel: [1.6, 0]; epsilon: 0.003; Component.onCompleted: jump(Math.floor(Math.random() * 1000)) }
	readonly property real ring: Math.max(0, rings.value - Math.floor(rings.value))
	Spring { id: tide; to: 0; feel: [1.9, 0]; epsilon: 0.003 }
	Spring { id: away; to: root.going ? 1 : 0; feel: [1.5, 0]; epsilon: 0.002 }
	// The sea behind the text loses its lines while it is there.
	Spring { id: quiet; to: root.going ? 0 : 1; feel: root.going ? [0.5, 0] : [0.9, 0]; epsilon: 0.004; Component.onCompleted: from(0) }

	Told {
		anchors.fill: parent; place: root; here: quiet.value
		numbers: {
			const s = root.seatAt(root.seat), r = root.timeRoom, w = cut.width, h = cut.height;
			return {
				perch: Qt.vector4d(s.x, s.y, root.plan.size / root.plan.at.k, 1 - root.lifted),
				tide: Math.max(0, tide.value), raked: 0.26 * Math.max(0, rake.value), ripple: 0.38 * root.ring,
				swept: Math.min(1, root.ring * 12) * Math.pow(1 - root.ring, 1.5), away: away.value,
				hushed: quiet.value,
				hush: Qt.vector4d(
					(r.x + r.width / 2 - (width - w) / 2) / w, (r.y + r.height / 2 - (height - h) / 2) / h, r.width / 2 / w,
					r.height / 2 / h
				)
			};
		}
	}
}
