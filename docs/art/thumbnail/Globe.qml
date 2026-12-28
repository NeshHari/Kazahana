import QtQuick
import qs.seseragi

// One bubble of the wallpaper switcher (seseragi/Soap.qml) anywhere: (cx, cy) is its middle, r its
// radius, in it one of the living wallpapers, or `content`, an item that is a texture.
Item {
	id: root
	property real cx: 0
	property real cy: 0
	property real r: 100
	property string scene: "nagisa"
	property bool light: false
	// Where to look in the picture and how close, as door/place.mjs has it for the switcher.
	readonly property var known: ({
		garyu: [0.29, 0.5, 1.2], nagisa: [0.4, 0.44, 1.3], susuki: [0.31, 0.54, 1.15], yoake: [0.67, 0.44, 1.25]
	})[scene]
	property point heart: Qt.point(known[0], known[1])
	property real close: known[2]
	property Item content: null
	// Which way its film swirls.
	property int film: 0
	property real dim: 0
	property real skin: 1
	property real empty: 0
	property color ink: "#11111b"
	property color glow: "white"
	property bool night: true
	// Where the light is, in the stage's pixels.
	property point sun: Qt.point(cx - r, cy - 3 * r)
	property var wall: null
	x: cx - 2 * r; y: cy - 2 * r; width: 4 * r; height: 4 * r
	Foam {
		id: one
		count: root.film + 1
		place: root.film
		area: Qt.size(4 * root.r, 4 * root.r)
		large: root.r
		small: 0.28 * root.r
		middle: 0.5
		out: true
		Component.onCompleted: jump()
	}
	LivingScene {
		id: world
		visible: false
		width: Math.ceil(3.2 * root.r * root.close); height: Math.ceil(2 * root.r * root.close)
		sceneName: root.content ? "" : root.scene; isLight: root.light; frozen: true
		layer {
			enabled: true
			smooth: true
			mipmap: true
			textureSize: Qt.size(Math.ceil(world.width * 1.25), Math.ceil(world.height * 1.25))
		}
	}
	Soap {
		id: soap
		foam: one; index: root.film
		picture: root.content ?? world; heart: root.heart; fit: cover(picture.width, picture.height, root.close)
		dim: root.dim; skin: root.skin; empty: root.empty; ink: root.ink; night: root.night; glow: root.glow
		sun: Qt.point((root.sun.x - root.x) / root.width, (root.sun.y - root.y) / root.height)
		Component.onCompleted: if (root.wall) wall = root.wall
	}
}
