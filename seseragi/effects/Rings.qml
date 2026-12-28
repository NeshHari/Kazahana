import QtQuick
import "../water.mjs" as Motion

// The waves of Ripple, not an effect by itself. How steep the water is at
// each distance from a drop, `time` seconds after it touched, as one row of numbers in a
// texture: from left to right 0 to `reach`, in the unit of water.mjs. So it is worked out
// for one row and not for every pixel, and again only when `time` changes. The shader reads
// it as `sampler2D rings`.
ShaderEffect {
	id: root
	property real time: 0
	property real reach: 3.4
	// Adds up all the rings, which is right near the drop too. Off, it takes only the waves that
	// have just arrived at each distance, which is enough for a whole screen of water.
	property bool exact: true
	width: exact ? 1024 : 2048; height: 1
	visible: false
	layer { enabled: true; smooth: true; format: ShaderEffectSource.RGBA16F; textureSize: Qt.size(width, 1) }
	readonly property real gravity: Motion.SPLASH.gravity
	readonly property real tension: Motion.SPLASH.tension
	readonly property real viscosity: Motion.SPLASH.viscosity
	readonly property real sharpness: Motion.SPLASH.sharpness
	readonly property real kmin: Motion.SPLASH.kmin
	readonly property real kmax: Motion.SPLASH.kmax
	readonly property real calm: Motion.CALM
	readonly property real caustic: Motion.RIPPLE.caustic
	vertexShader: Qt.resolvedUrl("../shaders/plain.vert.qsb")
	fragmentShader: Qt.resolvedUrl("shaders/rings.frag.qsb")
}
