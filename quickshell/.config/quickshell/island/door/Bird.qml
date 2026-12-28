import QtQuick
import qs.seseragi

// The snow-fairy bird. (x, y) is where it stands: the middle of its feet; `size` is
// how many pixels a unit of the logo is (the logo is 256 to a side). It takes a mood
// and a few pushes, and everything between is springs, so any of it can turn round
// halfway. Its tail is an item of its own, `rear`, for behind the branch.
Item {
	id: root
	property real size: 1.4
	// As in Scene.qml.
	property string mood: "awake"
	property bool capitals: false
	property bool cold: false
	// Where it looks, from -1 to 1 both ways.
	property point eyes: Qt.point(0, 0)
	// From where the light comes, as a direction, and how much of it. 0 is the plain logo.
	property point sun: Qt.point(-0.6, -0.8)
	property real lit: 0
	// It stands on something that can take its shadow.
	property bool ground: true
	// The logo's own colours: two sets, for a dark ground and for a light one.
	property bool light: false
	property color glow: "#fab387"
	// The light of the place it is in, and how much of that is on it: 0 is the logo's own, white
	// and even. It has what comes from where the light is, what comes from all round, and what
	// shines through the down at its edge. Another light comes over it slowly.
	property real strength: 0
	property color keyLight: "#ffffff"
	property color fillLight: "#ffffff"
	property color rimLight: glow
	// Its shadow (`ground`): the colour, and where it can lie, in the logo's units about its feet:
	// half as wide, half as high, from this height, down to this one. As it is, a thin branch takes it.
	// `slope` is how far what it stands on goes down for each unit to the right.
	property color shadow: Qt.rgba(0.12, 0.11, 0.27, 0.76)
	property vector4d bed: Qt.vector4d(36, 8, -3, 5)
	property real slope: 0
	// One looks down on it, as on the shore: so much is added to how far its face is lowered.
	property real above: 0
	property Item rear: null
	// Seen exactly from the front and smooth, as the logo has it; else it sits a little turned,
	// so that one sees that it is round, and the down stands off its edge.
	property bool straight: lit <= 0
	// It shook the snow off, or landed: what it stands on should know.
	signal shook(real hard)

	readonly property bool asleep: mood === "asleep"
	readonly property bool going: mood === "open"
	// Nobody has come for a while: its lids are heavy.
	readonly property bool tired: mood === "tired"
	// How often it was wrong in a row. The first time it shakes its head, the second it puts it
	// to one side and looks again, and from then on it shuts its eyes for a moment and waits.
	property int wrongs: 0
	readonly property bool puzzled: mood === "no" && wrongs === 2
	readonly property bool patient: mood === "no" && wrongs > 2
	// It has left the branch.
	property bool off: going
	// How far it has flown, 0 to 1. The wings beat by the way, not by a clock: up, a hard
	// stroke down, and up again; called back, they beat back.
	property real flight: 0
	readonly property real stroke: clip(flight * 5, 0, 1) * Math.sin(6.9 * flight)
	// How awake it is, 0 to 1: one eye, then the other, then it shakes itself.
	readonly property real waking: sWake.value
	readonly property real snow: sCap.value
	readonly property bool moving: sWake.moving || sWide.moving || sCap.moving || sYaw.moving || sPitch.moving || sRoll.moving
		|| sPress.moving || sLean.moving
		|| sTuft.moving || sFlap.moving || sBlink.moving || sJoy.moving || sSong.moving || sBristle.moving || sTail.moving
			|| sLookX.moving || sLookY.moving || sFeet.moving || sTired.moving || sBlush.moving
		|| sKey.moving || sFill.moving || sRim.moving || sShadow.moving || sStrength.moving || sSunX.moving || sSunY.moving

	function clip(v: real, a: real, b: real): real { return Math.max(a, Math.min(b, v)); }
	function part(v: real, a: real, b: real): real { const t = clip((v - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); }

	// A letter came, or went: it notices.
	function nod(way: real) { sPitch.push(2.4 * way); sPress.push(-1.1 * way); sTuft.push(2.2 * way); }
	function wink() { if (!asleep && !going) sBlink.push(15); }
	function shake(hard: real) {
		sYaw.push(34 * hard);
		sBristle.push(9 * Math.abs(hard));
		sLean.push(1.0 * hard);
		sPress.push(-0.9 * Math.abs(hard));
	}
	// It pushes off, and it lands.
	function crouch(v: real) { sPress.push(-v); }
	function land(v: real) { sPress.push(-3.4 * v); sTail.push(2.6 * v); sTuft.push(-5 * v); sFlap.push(-2 * v); }

	property bool shaken: true
	// It snows where it sleeps: then there is some on its head.
	property bool capped: true
	// Asleep from the first picture on: then the snow lies there already.
	Component.onCompleted: if (asleep) { shaken = false; if (capped) sCap.from(1); }
	onWakingChanged: {
		if (asleep) { if (waking < 0.3) shaken = false; }
		else if (!shaken && waking > 0.74) { shaken = true; shake(1); shook(1); }
	}
	onMoodChanged: {
		if (mood === "no") {
			shaken = true;
			if (puzzled) { sTuft.push(5); sPress.push(1.2); }
			else if (patient) { sBristle.push(7); sPress.push(-1.6); }
			else { sYaw.push(34); sLean.push(1.4); sTuft.push(-5); sBristle.push(3); shook(0.6); }
		}
		if (going) { sPress.push(-2.2); sTuft.push(4); }
		if (mood === "awake" && waking > 0.9) wink();
	}

	Spring {
		id: sWake
		to: root.asleep ? 0 : 1
		feel: root.asleep ? [1.9, 0] : root.mood === "awake" ? [1.25, 0] : [0.45, 0]
		epsilon: 0.002
	}
	Spring { id: sCap; to: root.shaken || !root.capped ? 0 : 1; feel: root.shaken ? [0.3, 0] : [3.2, 0]; epsilon: 0.004 }
	Spring {
		id: sYaw
		to: root.straight ? root.eyes.x * 0.75 * sWake.value : root.going ? -0.34 : -0.42 + root.eyes.x * 0.62 * sWake.value
		feel: root.mood === "no" ? [1.0, 0.62] : [0.72, 0.34]
		epsilon: 0.003
	}
	Spring {
		id: sPitch
		to: root.above
			+ (
				root.asleep ? 0.75 : root.tired ? 0.42 : root.going ? -0.5 : root.patient ? 0.3 : root.mood === "looking" ? -0.12
				: root.eyes.y * 0.8 + (root.straight ? 0 : 0.10)
			)
		feel: [0.6, 0.12]
		epsilon: 0.003
	}
	Spring {
		id: sRoll
		to: root.mood === "looking" ? 0.30 : root.puzzled ? -0.34 : root.asleep ? 0.05 : root.tired ? 0.07 : root.mood === "no" ? -0.05 : 0
		feel: [0.62, 0.14]
		epsilon: 0.002
	}
	Spring {
		id: sPress
		to: root.asleep ? -0.13 : root.tired || root.patient ? -0.055 : root.off ? 0.03 : root.going ? -0.06
			: root.mood === "looking" ? 0.035 : 0
		feel: [0.62, 0.36]
		epsilon: 0.0015
	}
	Spring { id: sLean; to: root.mood === "looking" ? 0.05 : 0; feel: [0.7, 0.4]; epsilon: 0.0015 }
	Spring {
		id: sTuft
		to: root.asleep ? -0.6 : root.tired ? -0.35 : root.going ? 0.4 : root.puzzled ? 0.5 : root.capitals ? 1
			: root.mood === "looking" ? 0.35 : root.mood === "no" ? -0.35 : 0
		feel: [0.55, 0.3]
		epsilon: 0.004
	}
	Spring {
		id: sBristle
		to: root.asleep ? 0.75 : root.tired || root.patient ? 0.55 : root.cold ? 0.5 : root.capitals ? 0.45 : root.straight ? 0 : 0.34
		feel: [0.8, 0]
		epsilon: 0.004
	}
	Spring {
		id: sTail
		to: root.asleep ? 0.34 : root.tired ? 0.14 : root.going ? -0.25 : root.capitals ? -0.16 : 0
		feel: [0.7, 0.3]
		epsilon: 0.002
	}
	Spring { id: sWide; to: root.off ? 1 : root.going ? 0.22 : 0; feel: [0.3, 0.04]; epsilon: 0.003 }
	Spring { id: sFlap; to: 0; feel: [0.62, 0.6]; epsilon: 0.004 }
	Spring { id: sFeet; to: root.off ? 0 : 1; feel: [0.3, 0]; epsilon: 0.004 }
	Spring { id: sBlink; to: 0; feel: [0.26, 0]; epsilon: 0.01 }
	Spring {
		id: sTired
		to: root.tired ? 0.62 : root.patient ? 1 : 0
		feel: root.tired ? [2.4, 0] : root.patient ? [0.4, 0] : [0.35, 0]
		epsilon: 0.004
	}
	Spring { id: sJoy; to: root.going ? 1 : 0; feel: [0.25, 0]; epsilon: 0.004 }
	Spring { id: sSong; to: root.going ? 0.8 : 0; feel: [0.3, 0.1]; epsilon: 0.004 }
	Spring { id: sLookX; to: root.eyes.x; feel: [0.36, 0]; epsilon: 0.004 }
	Spring { id: sLookY; to: root.eyes.y; feel: [0.36, 0]; epsilon: 0.004 }
	Spring { id: sBlush; to: root.going || root.capitals ? 1.25 : 1; feel: [0.3, 0]; epsilon: 0.004 }
	function beat(v: real) { sFlap.push(v); }

	// A colour on its way. It is not one number, so it goes from what it was to what it shall be,
	// and told another on the way it sets out from what it is by then.
	component Lamp: Spring {
		required property color goal
		property color was: goal
		property color next_: goal
		readonly property color now: Water.mix(was, next_, value)
		onGoalChanged: { const here = ready ? now : goal; was = here; next_ = goal; if (ready) from(0); }
		to: 1; feel: Water.calm; epsilon: 0.004
	}
	Lamp { id: sKey; goal: root.keyLight }
	Lamp { id: sFill; goal: root.fillLight }
	Lamp { id: sRim; goal: root.rimLight }
	Lamp { id: sShadow; goal: root.shadow }
	Spring { id: sStrength; to: root.strength; feel: Water.calm; epsilon: 0.004 }
	Spring { id: sSunX; to: root.sun.x; feel: Water.calm; epsilon: 0.004 }
	Spring { id: sSunY; to: root.sun.y; feel: Water.calm; epsilon: 0.004 }

	// Placed by hand, for tests and for the mark.
	function still() {
		for (const s of [
			sWake, sCap, sYaw, sPitch, sRoll, sPress, sLean, sTuft, sBristle, sTail, sWide, sFeet, sTired, sJoy, sSong, sBlush,
			sLookX, sLookY, sKey, sFill, sRim, sShadow, sStrength, sSunX, sSunY
		]) {
			s.velocity = 0;
			s.value = s.to;
		}
	}

	// All that moves it, by name: Scene stops it with these and tells how it stands.
	readonly property var springs: ({
		wake: sWake, cap: sCap, yaw: sYaw, pitch: sPitch, roll: sRoll, press: sPress, lean: sLean, tuft: sTuft, bristle: sBristle,
		tail: sTail, wide: sWide,
		flap: sFlap, feet: sFeet, tired: sTired, blink: sBlink, joy: sJoy, song: sSong, blush: sBlush, lookX: sLookX, lookY: sLookY,
		keyLight: sKey, fillLight: sFill, rimLight: sRim, shadow: sShadow, strength: sStrength, lightX: sSunX, lightY: sSunY })
	readonly property real joy: sJoy.value
	function where(): var {
		const r = {};
		for (
			const [n, s] of [
				["wake", sWake], ["snow", sCap], ["yaw", sYaw], ["pitch", sPitch], ["roll", sRoll], ["press", sPress], ["lean", sLean],
				["tuft", sTuft], ["bristle", sBristle], ["tail", sTail], ["wide", sWide], ["flap", sFlap], ["feet", sFeet], ["joy", sJoy],
				["tired", sTired]
			]
		) r[n] = s.value * 100;
		return r;
	}

	// The stroke down lifts it: it grows long on it, and short on the way up.
	readonly property real press: sPress.value - 0.05 * stroke

	component Plane: ShaderEffect {
		readonly property real unit: root.size * (Screen.devicePixelRatio || 1)
		property real behind: 0
		readonly property real lean: sLean.value
		readonly property real roll: sRoll.value
		readonly property real ball: 1 - root.part(sWake.value, 0.25, 1)
		readonly property real fluff: Math.max(0, sBristle.value)
		readonly property real tuft: root.clip(sTuft.value, -0.8, 1.6)
		readonly property real spread: root.clip(sWide.value, 0, 1.2)
		readonly property real flap: root.clip(sFlap.value - 0.95 * root.stroke, -1.1, 1.1)
		readonly property real tail: sTail.value
		readonly property real snow: root.clip(sCap.value, 0, 1)
		readonly property real joy: root.clip(sJoy.value, 0, 1)
		readonly property real song: root.clip(sSong.value, 0, 1)
		readonly property real blush: sBlush.value
		readonly property real feet: sFeet.value
		readonly property real lit: root.lit
		readonly property real ground: root.ground ? 1 : 0
		readonly property real dusk: root.light ? 0 : 1
		readonly property vector2d squash: Qt.vector2d(1 - root.press * 0.55, 1 + root.press)
		readonly property vector2d face: Qt.vector2d(root.clip(sYaw.value, -2.2, 2.2), root.clip(sPitch.value, -1.5, 1.5))
		readonly property vector2d look: Qt.vector2d(sLookX.value + (root.straight ? 0 : 0.30), sLookY.value)
		readonly property real shut: root.clip(sBlink.value, 0, 1)
		readonly property vector2d lids: Qt.vector2d(
			root.part(sWake.value, 0.12, 0.42) * (1 - shut) * (1 - tired), root.part(sWake.value, 0.5, 0.72) * (1 - shut) * (1 - tired)
		)
		readonly property real tired: root.clip(sTired.value, 0, 1)
		readonly property vector2d sun: Qt.vector2d(sSunX.value, sSunY.value)
		readonly property color ink: root.light ? "#4c4f69" : "#313244"
		readonly property color white: root.light ? "#faf6ee" : "#f3ecdf"
		readonly property color shade: root.light ? "#e2d9c8" : "#dce0e8"
		readonly property color sheen: root.light ? "#209fb5" : "#74c7ec"
		readonly property color black: "#11111b"
		readonly property color cheek: root.light ? "#ea76cb" : "#f5c2e7"
		readonly property color grey: root.light ? "#6c6f85" : "#585b70"
		readonly property color glow: root.glow
		readonly property color frost: "#fbfcff"
		readonly property real strength: root.clip(sStrength.value, 0, 1)
		readonly property real slope: root.slope
		readonly property color keyLight: sKey.now
		readonly property color fillLight: sFill.now
		readonly property color rimLight: sRim.now
		readonly property color shadow: sShadow.now
		readonly property vector4d bed: root.bed
		readonly property rect plane: behind > 0.5 ? Qt.rect(140, 140, 120, 130) : sWide.value > 0.002 ? Qt.rect(-60, -70, 376, 290)
			: Qt.rect(24, 28, 208, 190)
		readonly property vector4d span: Qt.vector4d(plane.x, plane.y, plane.width, plane.height)
		x: (plane.x - 128) * root.size; y: (plane.y - 202) * root.size
		width: plane.width * root.size; height: plane.height * root.size
		// Round, in the light; without a light it is the plain logo.
		vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
		fragmentShader: Qt.resolvedUrl(root.lit > 0 ? "shaders/bird.frag.qsb" : "shaders/flat.frag.qsb")
	}
	Plane { visible: true }
	Plane { behind: 1; parent: root.rear ?? root; z: root.rear ? 0 : -1 }
}
