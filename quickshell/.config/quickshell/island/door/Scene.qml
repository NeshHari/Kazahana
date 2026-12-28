import QtQuick
import qs
import qs.seseragi
import qs.door.places
import "place.mjs" as Plan
import "../sky.mjs" as Sky
import "../seseragi/water.mjs" as Colour

// The world of the lock and the login: the bird, in the wallpaper itself. Each wallpaper has its
// place (places/), which says where the bird sits, where text can go and what answers to a letter.
// The scene shows a mood and answers to keys. It never gets the password, only how many letters
// there are. parts/Door.qml around it puts the time, the field and the messages into the rooms
// that the place leaves for them.
//
// Nothing moves in here by itself, only when somebody does something. See README.md for how it
// is made and how to add to it.
Item {
	id: root
	// The wallpaper below all this (Wall.qml). It is not drawn in here, so that the lock can show it
	// before anything else.
	property Item wall: null
	// "asleep" (nobody there), "awake" (somebody is), "tired" (somebody was, a while ago), "looking"
	// (the password is being checked), "no" (it was wrong), "open" (it was right: poised, then gone()).
	property string mood: "asleep"
	// Wrong tries in a row: the bird reacts differently to each.
	property int wrongs: 0
	// How many letters are typed, never which ones.
	property int letters: 0
	property bool capitals: false
	// The weather outside, as a code for sky.mjs; -1 while it is not known.
	property int weather: -1
	property bool night: true
	property bool music: false
	// The battery is low: the bird bristles, as if it were cold.
	property bool low: false
	// Where the pointer is, for the eyes; outside of the item while there is none.
	property point eye: Qt.point(-1, -1)
	property real hour: 12
	// Only a demo or a check sets these.
	property string theme: Theme.walls
	property color accent: Theme.accent

	// Null until it is loaded. If it fails, Door goes on without a world.
	readonly property Item place: ground.item
	readonly property bool failed: ground.status === Loader.Error || wall === null

	// Where Door may put text: the time, and the field with its message below.
	readonly property rect timeRoom: place?.timeRoom ?? Qt.rect(0, 0, 0, 0)
	readonly property rect fieldRoom: place?.fieldRoom ?? Qt.rect(0, 0, 0, 0)
	// One small line at the edge of the screen.
	readonly property rect edgeRoom: place?.edgeRoom ?? Qt.rect(0, 0, 0, 0)
	// The colour of the text in timeRoom, and of that in fieldRoom and edgeRoom.
	readonly property color ink: place ? worn(place.ink) : Theme.text
	readonly property color groundInk: place ? worn(place.groundInk) : Theme.text
	// The place's inks are made for its scene's first set of colours. With the second, and in a theme that shares
	// the wallpaper of another (Theme.walls), they have the hue of the theme's own text, exactly as light.
	function worn(c: color): color {
		if (Theme.walls === Theme.name && !place?.dress) return c;
		const own = Qt.color(Theme.roles.text ?? c), [, a, b] = Colour.toLab(own.r, own.g, own.b), [r, g, bl] = Colour.fromLab(Colour.toLab(c.r, c.g, c.b)[0], a, b);
		return Qt.rgba(r, g, bl, 1);
	}
	// In front of the wallpaper and behind the branch, the snow and the bird. The time goes
	// in here, so that a twig can cross a digit.
	readonly property Item behind: between
	readonly property bool ready: width > 1 && height > 1 && place !== null
	// The password was right and the bird is about to take off. The lock stops here, and the
	// island goes on from the same picture (state, take, release).
	readonly property bool poised: going && (Water.reduced || lift.value > 0.5)
	// The way out has been shown, and the desktop may appear.
	signal gone()
	// Where the bird flies after it has crossed the light. `air` is an item of the same size as this
	// one, above everything, that the bird moves into. Without a home it stays in the sky.
	property point home: Qt.point(-1, -1)
	property Item air: null
	readonly property bool homing: home.x >= 0
	// How far it is on its way to the light.
	readonly property real flown: fly.value
	// It has not reached home yet.
	readonly property bool flying: going && homing && !(back.value === 1)

	// The sun or moon, where the round opening onto the desktop starts.
	readonly property var disc: place?.disc ?? wall?.disc ?? ({ x: width / 2, y: height / 3, r: 100 })
	readonly property point sunAt: Qt.point(disc.x, disc.y)
	readonly property real sunRadius: disc.r
	readonly property bool moving: Object.values(springs).some(s => s.moving)

	readonly property var measure: Plan.measure(Math.max(1, width), Math.max(1, height))
	readonly property var falls: place?.air ?? Plan.AIR.dark
	readonly property color shade: place?.shade ?? "#99050814"
	// The light of the place, for the bird and the digits of the time. See places/Place.qml.
	readonly property var light: place?.light ?? ({
		from: Qt.point(-0.6, -0.8), key: "#ffffff", fill: "#404860", rim: "#fab387", strength: 1
	})
	readonly property bool day: place?.day ?? false
	readonly property real size: measure.size
	readonly property bool asleep: mood === "asleep"
	readonly property bool going: mood === "open"
	// Snow, rain and fog come only from the real weather.
	readonly property var sky: weather < 0 ? { snow: 0, rain: 0, fog: 0 } : Sky.look(weather, night)

	// Where everything is, for the check that nothing jumps: positions in pixels, the rest
	// times a hundred, so that one limit fits all.
	function where(): var {
		const w = bird.where();
		for (const n in place?.springs ?? {}) if (!place.anew.includes(n)) {
			const s = place.springs[n];
			w["place " + n] = s.value * 0.2 / s.epsilon;
		}
		return Object.assign(w, { x: bird.x, y: bird.y, big: bird.scale * 100, fall: fall.value * 100, back: back.value * 100 });
	}

	// --- Handing the picture over to another program.
	readonly property var springs: {
		const all = Object.assign(
			{ seat: seat, hop: hop, fall: fall, snowing: snowing, raining: raining, fogging: fogging, fly: fly, lift: lift, back: back },
			bird.springs
		);
		for (const n in place?.springs ?? {}) all["place " + n] = place.springs[n];
		for (const n in wall?.springs ?? {}) all["wall " + n] = wall.springs[n];
		return all;
	}
	function renew() { wall?.renew(); place?.renew?.(); }
	// Stops every spring where it is.
	function hold() { for (const n in springs) springs[n].hold(); }
	function release() { for (const n in springs) springs[n].release(); }
	// The whole state, as something JSON can hold. Nothing of what was typed is in it.
	function state(): var {
		const v = {}; for (const n in springs) v[n] = [springs[n].value, springs[n].velocity];
		return { springs: v, place: place?.state() ?? {}, shaken: bird.shaken, up: hop.up, hour, weather, night, low, wrongs };
	}
	// Takes over such a state, and stays stopped.
	function take(s: var) {
		hold();
		hour = s.hour; weather = s.weather; night = s.night; low = s.low; wrongs = s.wrongs;
		place?.take(s.place);
		bird.shaken = s.shaken;
		// Twice: setting one spring may push another as it passes a threshold. The second time none does.
		for (const again of [0, 1]) for (const n in s.springs) springs[n]?.put(s.springs[n][0], s.springs[n][1]);
		hop.up = s.up;
	}

	// --- What happens.
	property int had: 0
	onLettersChanged: {
		const way = letters > had ? 1 : -1;
		had = letters;
		if (going || asleep) return;
		bird.nod(way);
		if (letters % 6 === 3) bird.wink();
		place?.answer(way);
		fall.to += 0.35;
	}
	onMoodChanged: {
		if (going) leave();
		else if (mood === "no") {
			const hard = wrongs > 2 ? 0.25 : wrongs === 2 ? 0.45 : 0.8;
			place?.refuse(hard); fall.to += 1.1 * hard;
		}
		else if (mood === "awake") fall.to += 0.8;
		else if (asleep) { hop.push(0); fall.to += 0.5; }
	}
	// A song has started: the bird hops.
	onMusicChanged: if (music && mood === "awake") jump(120)
	function jump(v: real) { bird.crouch(1.4); hop.push(v * size); }
	function leave() {
		if (Water.reduced) return; // fly jumps to its end, and that calls out()
		coming = false;
		place?.leave();
		fall.to += 1.4;
	}
	property bool said: false
	function out() { if (going && !said) { said = true; gone(); } }
	onGoingChanged: if (!going) said = false

	// The bird flies in from the island, the way it will leave: small at first, past the light and
	// down to its perch. It is awake until it lands.
	property bool coming: false
	function arrive(from: point) {
		if (Water.reduced || !place || going) return;
		home = from; coming = true;
		bird.springs.wake.from(1); bird.springs.wide.from(1); bird.springs.feet.from(0);
		back.from(1); fly.from(1);
		place.come();
	}

	// Where it is on its perch: 0 where it sleeps, 1 nearer to the field.
	Spring {
		id: seat
		to: root.asleep || root.coming || !bird.shaken ? 0 : 1
		feel: [0.55, 0.02]
		epsilon: 0.003
		onToChanged: if (!Water.reduced && !root.coming) root.jump(250)
	}
	// Its height above the perch, in pixels. The place gives way when it comes down.
	Spring {
		id: hop
		property bool up: false
		to: 0; feel: [0.5, 0.04]; epsilon: 0.2
		onValueChanged: {
			if (value > 3 * root.size) up = true;
			else if (up && value <= 0.5) { up = false; bird.land(0.55); root.place?.land(130); }
		}
	}
	Spring { id: fall; to: 0; feel: [2.6, 0]; epsilon: 0.002 }
	Spring { id: snowing; to: root.sky.snow ?? 0; feel: [2, 0]; epsilon: 0.003 }
	Spring { id: raining; to: root.sky.rain ?? 0; feel: [2, 0]; epsilon: 0.003 }
	Spring { id: fogging; to: root.sky.fog ?? 0; feel: [2, 0]; epsilon: 0.003 }
	// The way out: crouch (lift), fly to the light (fly), fly home (back). Each starts by how far the
	// one before has come.
	Spring { id: lift; to: root.going ? 1 : 0; feel: [0.26, 0]; epsilon: 0.004 }
	readonly property bool off: going && lift.value > 0.5
	// Clear of its perch, so it can move into `air`, above everything.
	readonly property bool aloft: off && fly.value > 0.06
	Spring { id: back; to: root.off && root.homing && fly.value > 0.62 ? 1 : 0; feel: [0.66, 0]; epsilon: 0.003 }
	Spring {
		id: fly
		to: root.off || root.coming && back.value > 0.35 ? 1 : 0
		feel: root.going ? [0.62, 0] : root.coming ? [0.8, 0] : [0.5, 0]
		epsilon: 0.003
		onValueChanged: {
			if (value > 0.86) root.out();
			if (root.coming && to === 0 && value < 0.03) { root.coming = false; bird.land(0.8); root.place?.land(190); }
		}
	}

	// --- With less motion.
	// Everything jumps to its place at once, and a snapshot of the last picture fades out over it.
	// The snapshot is taken whenever a change is over.
	readonly property string change: Water.reduced
		? [mood, capitals, theme, accent, weather, night, letters > 0, Math.round(hour * 6), width, height].join()
		: ""
	onChangeChanged: if (Water.reduced && before.taken && !melt.running) { before.opacity = 1; melt.start(); }
	NumberAnimation {
		id: melt
		target: before
		property: "opacity"
		to: 0
		duration: 420
		easing.type: Easing.InOutQuad
		onFinished: before.take()
	}

	// --- The layers.
	Item {
		id: stage
		anchors.fill: parent
		Loader {
			id: ground
			anchors.fill: parent
			// Any picture that is not one of ours gets Own.qml.
			readonly property string name: { const s = root.wall?.scene?.name ?? "own"; return s[0].toUpperCase() + s.slice(1); }
			source: root.wall ? Qt.resolvedUrl("places/" + name + ".qml") : ""
			onStatusChanged: if (status === Loader.Error) console.warn("the place " + name + " could not be loaded")
			onLoaded: {
				const tell = {
					wall: () => root.wall, hour: () => root.hour, night: () => root.night, theme: () => root.theme,
					accent: () => root.accent,
					letters: () => root.letters, mood: () => root.mood, wrongs: () => root.wrongs,
					seat: () => seat.value, fog: () => fogging.value,
					lifted: () => Math.max(0, Math.min(1, Math.max(hop.value / (60 * root.size), fly.value * 6))) };
				for (const n in tell) item[n] = Qt.binding(tell[n]);
			}
		}
		Item { id: between; anchors.fill: parent }
		Item { anchors.fill: parent; data: root.place?.back ? [root.place.back] : [] }
		Item {
			id: rear
			parent: root.air && root.aloft ? root.air : stage
			x: bird.x; y: bird.y
			scale: bird.scale
			rotation: bird.rotation
			transformOrigin: Item.TopLeft
			opacity: bird.opacity
		}
		Item { anchors.fill: parent; data: root.place?.hides ? [root.place.hides] : [] }
		Air {
			anchors.fill: parent
			measure: root.measure.unit
			snow: snowing.value; rain: raining.value; fog: fogging.value; fall: fall.value; wind: fall.value * 0.22
			// The date is in the lowest 30% of timeRoom.
			figures: root.timeRoom
			writing: [
				Qt.rect(root.timeRoom.x, root.timeRoom.y + root.timeRoom.height * 0.7, root.timeRoom.width, root.timeRoom.height * 0.3),
				root.fieldRoom, root.edgeRoom
			]
			flake: root.falls.flake; drop: root.falls.drop; mist: root.falls.mist
		}
		Bird {
			id: bird
			readonly property var at: root.place?.roost(seat.value) ?? { x: root.width / 2, y: root.height * 0.7, turn: 0 }
			readonly property real f: fly.value
			parent: root.air && root.aloft ? root.air : stage
			// In front of the grass once it is in the air.
			z: root.going || root.coming ? 2 : 0
			off: root.off || root.coming; wrongs: root.wrongs; capped: root.sky.snow > 0.2
			// The way home, eased. It grows small and fades out at the end.
			readonly property real b: Math.min(1, back.value) * Math.min(1, back.value) * (3 - 2 * Math.min(1, back.value))
			opacity: 1 - Math.max(0, (back.value - 0.72) / 0.28)
			readonly property real skyX: at.x + (toX - at.x) * up
			readonly property real skyY: at.y - Math.max(0, hop.value)
				+ (toY - at.y) * up - Math.sin(Math.PI * Math.min(1, up)) * root.measure.unit * 0.03
			// The way up to the light, eased.
			readonly property real up: f * f * (3 - 2 * Math.min(1, f))
			flight: f
			readonly property point aim: root.place?.aim ?? Qt.point(root.width / 2, root.height / 3)
			readonly property real toX: aim.x
			readonly property real toY: aim.y + 70 * size * 1.55 - root.measure.unit * 0.075
			x: skyX + (root.home.x - skyX) * b
			y: skyY + (root.home.y - skyY) * b
			size: root.size
			scale: (root.place?.big ?? 1) * (1 + 0.55 * up) * (1 - 0.88 * b)
			rotation: (at.turn ?? 0) * (1 - Math.min(1, up))
			transformOrigin: Item.TopLeft
			mood: root.coming ? "awake" : root.mood; capitals: root.capitals; cold: root.low; light: root.day
			lit: 1
			sun: Qt.point(root.light.from.x, root.light.from.y)
			glow: root.place?.spark ?? "#fab387"
			ground: !(root.place?.shades ?? false)
			above: root.place?.above ?? 0
			strength: root.light.strength
			keyLight: root.light.key
			fillLight: root.light.fill
			rimLight: root.light.rim
			shadow: root.light.shadow ?? (root.day ? "#991a121f" : "#99050814")
			rear: rear
			eyes: {
				if (root.coming) return Qt.point(0, 0.4);
				if (root.eye.x >= 0 && root.eye.y >= 0) {
					const dx = root.eye.x - bird.at.x, dy = root.eye.y - (bird.at.y - 70 * root.size), l = Math.hypot(dx, dy),
						k = Math.min(1, l / (root.measure.unit * 0.45)) / (l || 1);
					return Qt.point(dx * k, dy * k);
				}
				// Without a pointer it looks towards the field.
				const dx = root.fieldRoom.x + root.fieldRoom.width / 2 - bird.at.x;
				return (root.letters > 0 || root.mood === "no") && !root.going ? Qt.point(dx < 0 ? -0.62 : 0.62, 0.6) : Qt.point(0, 0);
			}
			onShook: hard => root.place?.land(150 * hard)
		}
		Item { z: 1; anchors.fill: parent; data: root.place?.front ? [root.place.front] : [] }
	}
	ShaderEffectSource {
		id: before
		property bool taken: false
		// Qt renders the snapshot only while this item is visible. Asked for while hidden, it would be
		// taken later, of a newer picture. So it is shown at an invisible 0.2% until it is done.
		function take() { if (Water.reduced && root.ready) { taken = false; opacity = 0.002; scheduleUpdate(); } }
		anchors.fill: parent
		sourceItem: Water.reduced ? stage : null
		live: false; opacity: 0; visible: Water.reduced
		onScheduledUpdateCompleted: { taken = true; if (!melt.running) opacity = 0; }
		onSourceItemChanged: { taken = false; if (sourceItem) take(); }
	}
}
