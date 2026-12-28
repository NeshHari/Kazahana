import QtQuick
import qs

// The logo, still and at any size, from the same parts as the bird on the lock.
//     Mark { width: 64 }                the whole logo
//     Mark { width: 24; sun: false }    only the bird on its branch
// `light` follows the theme. A check compares it with docs/art/logo-dark.svg and logo-light.svg.
Item {
	id: root
	property bool sun: true
	property bool light: Theme.lightTheme
	implicitWidth: 64; implicitHeight: width
	readonly property real u: width / 256
	Sun {
		visible: root.sun; x: 32 * root.u; y: 20 * root.u; width: 192 * root.u
		one: root.light ? "#8839ef" : "#cba6f7"
		two: root.light ? "#d9472b" : "#ec6b54"
		three: root.light ? "#fe640b" : "#fab387"
	}
	Item { id: rear; x: bird.x; y: bird.y }
	// The logo's branch is a quadratic curve; this is the same one as a cubic.
	Limb {
		thick: 11 * root.u
		bark: root.light ? "#6c6f85" : "#585b70"
		curve: [30, 207, 95.333, 197.667, 160, 197, 224, 205].map(v => v * root.u)
	}
	Sprig { size: root.u; px: 46 * root.u; py: 174 * root.u; leaf: 1; light: root.light }
	Bird { id: bird; x: 128 * root.u; y: 202 * root.u; size: root.u; light: root.light; rear: rear }
}
