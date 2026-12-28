import QtQuick

// A living wallpaper: a shader moved by springs. It reacts to workspace changes, windows that
// open and close, login and unlock, and it follows the hour and the wind. At rest it draws
// no frames.
//
//     LivingScene { id: scene; anchors.fill: parent; sceneName: "nagisa"; dpr: Screen.devicePixelRatio }
//     scene.react("workspace", 1, 0.5, 0.5)
ShaderEffect {
	id: root

	// A shader in shaders/: garyu, nagisa, susuki or yoake.
	property string sceneName: ""
	property bool isLight: false
	// Each scene has two sets of colours, for the two families of themes that have it: 0 is the first, 1 the second.
	property real dress: 0
	// 1, or 0 on battery: the same picture without its grain, and gentler motion.
	property real fine: 1.0
	// Stops all movement at once and shows the scene at rest.
	property bool frozen: false
	// Device pixels to one logical pixel.
	property real dpr: 1.0
	// The hour, 0 at noon, and the wind.
	property real hourArc: 0.0
	property real windSpeed: 0.0

	// What the scene's shader reads.
	readonly property real quality: grain.value
	readonly property real light: isLight ? 1.0 : 0.0
	readonly property size area: Qt.size(Math.max(1, width * dpr), Math.max(1, height * dpr))
	property point origin: Qt.point(0.5, 0.5)
	readonly property real mistFlow: flow.value
	readonly property real parallax: shift.value
	readonly property real partAmt: part.value
	readonly property real wakeAmt: wake.value
	readonly property real sunShift: sun.value
	readonly property real windBias: wind.value

	// Its springs by name, so that another scene can go on from the same picture.
	readonly property var springs: ({ flow: flow, shift: shift, part: part, wake: wake, sun: sun, wind: wind, grain: grain })
	// Set only by the lock and the login screen, where a bird lives in the scene (door/places). On
	// the desktop all are 0 and change nothing. The scene's shader explains each.
	property vector4d perch
	property real hushed: 0
	property vector4d hush
	// Garyu.
	property vector4d hush2
	property vector2d nest
	property real warm: 0
	property real glide: 0
	property real stirs: 0
	property real before: 0
	property vector2d spines
	// Nagisa.
	property real tide: 0
	property real raked: 0
	property real ripple: 0
	property real swept: 0
	property real away: 0

	// How many of its springs are moving.
	readonly property int moving: [flow, shift, part, wake, sun, wind, grain].reduce((n, s) => n + (s.moving ? 1 : 0), 0)
	// How far the air has drifted. Every copy of the same wallpaper needs the same value.
	readonly property real gone: flow.to
	function stand(at: real) { flow.jump(at); }
	// Take over where another LivingScene of the same scene is, speeds included.
	function follow(other: LivingScene) {
		origin = other.origin; flow.to = other.gone;
		for (const n in springs) {
			springs[n].hold();
			springs[n].put(other.springs[n].value, other.springs[n].velocity);
			springs[n].release();
		}
	}

	Spring { id: flow; to: 0; feel: [2.8, 0.0]; epsilon: 0.002; enabled: !root.frozen }
	Spring { id: shift; to: 0; feel: [2.0, 0.04]; epsilon: 0.002; enabled: !root.frozen }
	Spring { id: part; to: 0; feel: [2.5, 0.02]; epsilon: 0.002; enabled: !root.frozen }
	Spring { id: wake; to: 0; feel: [2.6, 0.0]; epsilon: 0.002; enabled: !root.frozen }
	Spring { id: sun; to: root.hourArc; feel: [2.4, 0.0]; epsilon: 0.002; enabled: !root.frozen }
	Spring { id: wind; to: Math.min(1.0, Math.max(0.0, root.windSpeed / 40.0)); feel: [2.6, 0.0]; epsilon: 0.002; enabled: !root.frozen }

	Spring { id: grain; to: root.fine; feel: [1.2, 0.0]; epsilon: 0.01; enabled: !root.frozen }

	// No jump() for sun and wind: it would end the bindings on their `to`.
	onFrozenChanged: {
		if (!frozen) return;
		flow.jump(flow.to);
		shift.jump(0);
		part.jump(0);
		wake.jump(0);
		sun.velocity = 0; sun.value = sun.to;
		wind.velocity = 0; wind.value = wind.to;
	}

	// Be at once where the hour, the wind and the power have it.
	function stay() { for (const s of [sun, wind, grain]) s.from(s.to); }

	// Start as the still picture shows it, at noon and without wind, and flow from there.
	function fromStill() { sun.from(0); wind.from(0); }

	// kind is "workspace", with dir -1 or 1; "open" or "close", with the window's middle as
	// ox and oy, 0 to 1 over the screen; "arrive" or "unlock".
	function react(kind: string, dir: real, ox: real, oy: real) {
		if (frozen || Water.reduced || !sceneName) return;
		const scale = fine > 0.5 ? 1.0 : 0.55;
		const windFactor = 1.0 + Math.min(1.5, Math.max(0.0, windSpeed / 25.0));
		const d = dir === 0 ? 1 : Math.sign(dir);
		if (kind === "workspace") {
			shift.push(d * 1.15 * scale);
			flow.to = flow.to + d * 0.52 * scale * windFactor;
		} else if (kind === "close") {
			origin = Qt.point(Math.max(0.05, Math.min(0.95, ox)), Math.max(0.05, Math.min(0.95, oy)));
			part.push(2.45 * scale);
			flow.to = flow.to + 0.42 * scale * windFactor;
		} else if (kind === "open") {
			origin = Qt.point(Math.max(0.05, Math.min(0.95, ox)), Math.max(0.05, Math.min(0.95, oy)));
			part.push(1.10 * scale);
			flow.to = flow.to + 0.22 * scale * windFactor;
		} else if (kind === "arrive" || kind === "unlock") {
			origin = Qt.point(0.5, 0.5);
			// A push: it swells to 1 in 0.4 s and goes down again. Setting the value would be a leap.
			wake.push(7.3 * scale);
			flow.to = flow.to + 0.48 * scale * windFactor;
		}
	}

	// The meadow's vertex shader finds out tile by tile which blades are near.
	readonly property bool tiled: sceneName === "susuki"
	mesh: tiled ? tiles : Qt.size(1, 1)
	GridMesh { id: tiles; resolution: Qt.size(64, 40) }
	vertexShader: tiled ? Qt.resolvedUrl("shaders/susuki.vert.qsb") : Qt.resolvedUrl("shaders/plain.vert.qsb")
	fragmentShader: sceneName ? Qt.resolvedUrl("shaders/" + sceneName + ".frag.qsb") : ""
}
