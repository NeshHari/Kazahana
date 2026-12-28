import QtQuick
import ".."
import "uneri.mjs" as Sums

// A ring of something thick that swells with the music and lets go of drops on a beat. It is
// fed with the lines of `watari hear`: [level, bass, beat, and 32 bands from low to high],
// each 0 to 999. Once the music is over it comes to rest.
//
//     Uneri { id: uneri; anchors.fill: parent; radius: height * 0.24; color: "#cba6f7"; ground: "#11111b" }
//     Process { command: ["watari", "hear"]; running: true; stdout: SplitParser { onRead: line => uneri.hear(line) } }
ShaderEffect {
	id: root
	property real radius: Math.min(width, height) * 0.24
	property point middle: Qt.point(width / 2, height / 2)
	property color color: "#cba6f7"
	// The neighbours of `color`, for where it runs thin and thick.
	property color warm: color
	property color cool: color
	// What comes through where it is loudest, and in the drops it throws off. Transparent, nothing does.
	property color crest: "transparent"
	property color spray: "transparent"
	property color ground: "#11111b"
	property color ink: "#cdd6f4"
	property bool light: false
	// Device pixels to one logical pixel.
	property real dots: 1
	readonly property bool moving: active
	// How much larger to draw what lies in its middle, as a share: a beat pushes it out.
	property real give: 0

	function hear(line: string) { if (Sums.hear(it, line)) wake(); }
	// Come to rest at once, for when it is out of sight.
	function quiet() { it = Sums.ring(); show(); }

	// Private.
	property bool active: false
	property var it: Sums.ring()
	function wake() { if (active) return; active = true; Water.add(root); }
	function advance(dt: real): bool {
		const more = Sums.step(it, dt, Water.reduced);
		show();
		if (!more) active = false;
		return more;
	}
	function mat(of, from) {
		return Qt.matrix4x4(
			of[from], of[from + 4], of[from + 8], of[from + 12], of[from + 1], of[from + 5], of[from + 9], of[from + 13], of[from + 2],
			of[from + 6], of[from + 10], of[from + 14], of[from + 3], of[from + 7], of[from + 11], of[from + 15]
		);
	}
	property var places: new Array(32).fill(0)
	function show() {
		nowA = mat(it.now, 0); nowB = mat(it.now, 16); lateA = mat(it.late, 0); lateB = mat(it.late, 16);
		let any = false;
		it.drops.forEach((d, i) => {
			const far = d.on ? Sums.reach(it, d.angle) + d.out : 0;
			any = any || d.on;
			places[4 * i] = Math.sin(d.angle) * far; places[4 * i + 1] = Math.cos(d.angle) * far;
			// It comes out of the ring small, and goes into it as it came.
			places[4 * i + 2] = d.on ? d.size * Math.max(0.05, Math.min(1, (d.out + 0.1) / 0.22)) : 0;
		});
		if (any || dropping) { dropsA = mat(places, 0); dropsB = mat(places, 16); }
		dropping = any;
		sounds = it.sounds; bass = it.now.slice(0, 6).reduce((a, b) => a + b, 0) / 6; level = it.level * it.sounds;
		flow = it.flow % 62831.853; drift = it.drift; give = it.give;
	}
	// True at first, so that the first show() writes zeros: a new matrix is the identity.
	property bool dropping: true
	readonly property real unit: Math.max(1, radius * dots)
	readonly property real night: light ? 0 : 1
	property real sounds: 0
	property real bass: 0
	property real level: 0
	property real flow: 0
	property real drift: 0
	readonly property real dust: Water.reduced ? 0 : sounds
	readonly property point centre: Qt.point(middle.x / Math.max(1, width), middle.y / Math.max(1, height))
	readonly property size area: Qt.size(width * dots, height * dots)
	property matrix4x4 nowA
	property matrix4x4 nowB
	property matrix4x4 lateA
	property matrix4x4 lateB
	property matrix4x4 dropsA
	property matrix4x4 dropsB
	readonly property color colour: color
	Component.onCompleted: show()
	Component.onDestruction: Water.forget(root)
	vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/uneri.frag.qsb")
}
