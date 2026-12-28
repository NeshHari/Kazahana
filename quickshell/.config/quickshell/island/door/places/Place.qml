import QtQuick
import qs.seseragi
import "../place.mjs" as Plan

// The base of every place, a wallpaper the bird lives in. From back to front Scene.qml shows the
// wallpaper, the time, `back`, the bird and `front`. A place says where things are, in pixels of this
// screen, and answers to what happens. It is as large as the screen, and nothing in it moves by itself.
//
// A new place starts with `Place { … }` and sets what differs. Scene finds it by the name of the
// scene: garyu is Garyu.qml.
Item {
	id: root

	// --- Set by Scene.qml.
	// The wallpaper behind it (Wall.qml): spot(), disc, light, react() for the scene's own events.
	property Item wall: null
	property real hour: 12
	property bool night: true
	property string theme: "dark"
	property color accent: "#cba6f7"
	// unit: the screen's height in pixels (less on an upright screen). size: how many pixels one unit
	// of the logo is.
	readonly property var measure: Plan.measure(Math.max(1, width), Math.max(1, height))
	readonly property real unit: measure.unit
	readonly property real size: measure.size
	readonly property bool tall: measure.tall
	// How many letters are typed. The picture must never let anybody count them.
	property int letters: 0
	property string mood: "asleep"
	// Wrong tries in a row.
	property int wrongs: 0
	// Where the bird is on its perch (0 to 1, see roost()), and how far above it: 0 it stands, 1 it is
	// well clear.
	property real seat: 0
	property real lifted: 0
	property real fog: 0
	readonly property string path: wall?.path ?? ""
	// Whether the picture is a light one, whatever the clock or the theme say.
	readonly property bool day: wall?.light ?? false
	// Which of the scene's two sets of colours the wallpaper has (LivingScene.dress).
	readonly property int dress: wall?.scene?.dress ?? 0

	// From a point of the 16:10 picture in wallpapers/, as shares, to pixels. Always use this: a scene
	// looks different on each shape of screen.
	function spot(u: real, v: real): point { return wall ? wall.spot(u, v) : Qt.point(u * width, v * height); }

	// --- What a place can set.
	// { x, y, r }: the moon, the sun, or where the light comes from. The windows leave and return here.
	property var disc: wall?.disc ?? ({ x: width * 0.66, y: height * 0.32, r: unit * 0.1 })
	// Where the bird stands: the middle between its feet, and its turn in degrees. t is 0 where it
	// sleeps and 1 where it is nearer to the field. Include how far the perch gives way.
	function roost(t: real): var { return { x: width * (0.66 - 0.04 * t), y: height * 0.7, turn: 0 }; }
	// Its size, where 1 is a quarter of the screen's height.
	property real big: 1
	// The place draws the bird's shadow itself.
	property bool shades: false
	// How much it is seen from above.
	property real above: 0
	// Where it flies to before it goes home.
	property point aim: Qt.point(disc.x, disc.y)

	// Where the time goes, the field with its message, and one small line at the edge.
	readonly property real edge: Math.max(width * 0.062, unit * 0.055)
	property rect timeRoom: tall ? Qt.rect(width * 0.08, height * 0.065, width * 0.84, height * 0.2)
		: Qt.rect(edge, height * 0.1, Math.min(width * 0.4, unit * 0.72), height * 0.3)
	property rect fieldRoom: tall ? Qt.rect(width * 0.08, height * 0.79, width * 0.84, height * 0.13)
		: Qt.rect(edge, height * 0.795, Math.min(width * 0.46, unit * 0.86), height * 0.135)
	property rect edgeRoom: Qt.rect(edge, height - Math.max(34, unit * 0.062), width - 2 * edge, Math.max(22, unit * 0.036))
	// The colour of the text: ink in timeRoom, groundInk in the other two. At least 4.5 to 1 against
	// the picture itself.
	property color ink: day ? "#2b2830" : "#f2e8cf"
	property color groundInk: ink

	// The light on the bird, its shadow and the digits of the time. from: its direction, seen from the
	// bird; key: its colour; fill: the light from all around; rim: the line of light on the edge.
	property var light: {
		const o = roost(0), dx = disc.x - o.x, dy = disc.y - o.y + 70 * size, l = Math.hypot(dx, dy) || 1;
		return {
			from: Qt.point(dx / l, dy / l), key: day ? "#fff3e0" : "#dfe4f5", fill: day ? "#cfc6d8" : "#38446e",
			rim: day ? "#ee8a4a" : "#f2e8cf", strength: 1
		};
	}
	// The colours of snow, rain and fog: { flake, drop, mist }.
	property var air: Plan.AIR[wall?.scene?.theme ?? (day ? "light" : "dark")]
	// The glint in the bird's eyes.
	property color spark: day ? "#ee8a4a" : "#fab387"
	// The shadow under the digits of the time.
	property color shade: day ? "#38302a48" : "#99050814"

	// Drawn behind the bird, and in front of it.
	property Item back: null
	property Item front: null
	// Drawn in front of its tail only, behind the bird and the snow.
	property Item hides: null

	// --- What happens.
	// A letter more (1) or less (-1). `letters` is already the new number.
	function answer(way: int) {}
	// The password was wrong. `hard` is 0.8 the first time, then 0.45, then 0.25.
	function refuse(hard: real) {}
	// The bird has landed, at `push` units of the logo a second.
	function land(push: real) {}
	// The password was right, and the bird is about to fly. The wallpaper reacts as it does whenever
	// the desktop is unlocked.
	function leave() { wall?.react("unlock", 1, 0.5, 0.5); }
	// The lock has started and the bird is on its way in. It lands in about two seconds.
	function come() {}

	// --- For the handover to the island (Scene.state, take).
	// Every spring in the place, by name. One that is missing here jumps at the handover.
	property var springs: ({})
	// The names of springs that restart from 0 while nothing of them shows. w-door-scene does not count
	// that as a jump.
	property var anew: []
	// Any other state, such as the order of the buds or a seed, but nothing of what is typed.
	function state(): var { return {}; }
	function take(s: var) {}
}
