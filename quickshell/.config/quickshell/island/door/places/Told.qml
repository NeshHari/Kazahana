import QtQuick
import qs.seseragi

// Sets properties of the wallpaper's living scene (`numbers`, by the names in LivingScene.qml): the
// bird's shadow, what the bird wakes, where the text is. If the wallpaper is a still picture there is no
// scene, so one is drawn here over it: cropped like the picture, or laid out for the screen if the crop
// would leave too little of it (`place.cut`).
Item {
	id: root
	required property Item place
	property var numbers: ({})
	// 0 when the still picture has to show again, pixel for pixel.
	property real here: 1
	readonly property Item wall: place.wall
	readonly property bool still: wall !== null && !wall.drawn
	readonly property Item scene: still ? own.item : wall?.live ?? null
	// Where the picture lies on the screen.
	readonly property size cut: {
		const a = wall?.aspect ?? 1.6, s = Math.max(width / a, height);
		return place.cut ? Qt.size(a * s, s) : Qt.size(width, height);
	}

	property Item told: null
	function tell() {
		if (told !== scene) forget();
		told = scene;
		if (scene) for (const n in numbers) scene[n] = numbers[n];
	}
	// Back to 0: the wallpaper goes on without the bird.
	function forget() { if (told) for (const n in numbers) told[n] = typeof numbers[n] === "number" ? 0 : numbers[n].times(0); }
	onNumbersChanged: tell()
	onSceneChanged: tell()
	Component.onDestruction: forget()

	Loader {
		id: own
		active: root.still
		opacity: Math.min(1, root.here * 4)
		width: root.cut.width; height: root.cut.height
		anchors.centerIn: parent
		sourceComponent: LivingScene {
			sceneName: root.wall.scene?.name ?? ""
			isLight: root.wall.light
			dress: root.wall.scene?.dress ?? 0
			fine: root.wall.fine
			dpr: root.wall.dots
			frozen: true
		}
	}
}
