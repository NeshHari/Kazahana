import Quickshell
import QtQuick
import qs
import qs.seseragi
import "place.mjs" as Place
import "../shelf.mjs" as Said

// The wallpaper exactly as the desktop shows it, pixel for pixel: its living scene, or the picture
// cropped to the screen. It is the first thing the lock draws. It is rendered into a layer, so what
// moves in front of it does not redraw it.
Item {
	id: root
	property string path: ""
	// Living wallpapers are wanted, and there is the power for them.
	property bool living: true
	property real fine: 1
	// The hour as the scene goes by it (Living.hourArc), and the wind.
	property real arc: 0
	property real wind: 0
	// How far its air had gone by on the desktop (LivingScene.gone).
	property real gone: 0
	onGoneChanged: live?.stand(gone)
	// How many milliseconds the desktop took to read the picture. A slow one is read in the background:
	// the theme's base colour is there at once, and the picture fades in over it. If the time is not
	// known, it counts as slow.
	property real took: 1000
	readonly property bool slow: took > 120
	// Off for the island's copy, which has to match the lock's picture at once.
	property bool fades: true
	// Stops the scene, while it is hidden or nothing may move.
	property bool frozen: false
	// Decides which scene replaces a picture that is missing or broken.
	property string theme: "dark"

	readonly property bool broken: photo.status === Image.Error
	readonly property bool failed: path === "" || broken
	onBrokenChanged: if (broken) console.warn("the lock cannot read the wallpaper " + path + ": it shows the theme's own")
	readonly property var known: Place.scene(path)
	readonly property var scene: failed ? Place.own(theme) : known
	readonly property bool drawn: scene !== null && (living || failed)
	// Whether the picture is a light one, by the island (Theme.light), or else by the theme.
	property bool bright: theme.endsWith("light")
	readonly property bool light: scene?.light ?? bright
	readonly property real aspect: photo.status === Image.Ready ? photo.implicitWidth / Math.max(1, photo.implicitHeight) : 1.6
	readonly property bool ready: drawn ? live !== null : photo.status === Image.Ready
	// From shares of the picture (0 to 1) to pixels of this item.
	function spot(u: real, v: real): point {
		const p = Place.spot(scene?.name ?? "", drawn, aspect, width, height, u, v);
		return Qt.point(p.x, p.y);
	}
	// The picture's height in pixels.
	readonly property real tallness: Place.spot(scene?.name ?? "", drawn, aspect, Math.max(1, width), Math.max(1, height), 0, 0).k
	readonly property var disc: Place.disc(scene, drawn, aspect, Math.max(1, width), Math.max(1, height), live?.sunShift ?? 0)

	// The scene's own events: "arrive", "unlock", "open", "close", "workspace" (LivingScene.react).
	function react(kind: string, dir: real, u: real, v: real) { live?.react(kind, dir, u, v); }
	readonly property var springs: live?.springs ?? ({})
	readonly property Item live: scenery.item
	// All of the above in one object, as the island and the lock send it to each other. stands() returns it.
	property var paper: null
	onPaperChanged: if (paper) {
		path = paper.path ?? "";
		living = paper.living ?? true;
		fine = paper.fine ?? 1;
		arc = paper.arc ?? Place.hourArc(Place.hour(null, new Date()));
		wind = paper.wind ?? 0;
		scaled = paper.dots ?? 0;
		took = paper.took ?? 1000;
		bright = paper.bright ?? theme.endsWith("light");
		gone = paper.gone ?? 0;
		// The scene is there before its paper: from noon its moon would only now set out for this hour.
		live?.stay();
	}
	function stands(): var { return { path, living, fine, arc, wind, dots, took, bright, gone: live?.gone ?? gone }; }

	// Pixels to one unit. At a scale like 1.5 the screen gives 2, and the lock's window gives nothing, so
	// the desktop sends it in `paper`. It is used as long as it still rounds up to the screen's value.
	property real scaled: 0
	readonly property real dots: scaled > 0 && Math.ceil(scaled) === Math.ceil(Screen.devicePixelRatio) ? scaled
		: QsWindow.window?.devicePixelRatio ?? (Screen.devicePixelRatio || 1)
	// Rounded, as the window's own size is: 1067 units at 1.5 are 1601 pixels.
	readonly property size grid: Qt.size(Math.round(width * dots), Math.round(height * dots))
	// Something else uses `picture`, so there has to be a layer even for a plain image.
	property bool whole: false
	// Only `picture` is used: do not show the item itself.
	property bool hidden: false
	readonly property Item picture: sheet
	function renew() { sheet.layer.textureSize = Qt.size(1, 1); sheet.layer.textureSize = Qt.binding(() => root.grid); }
	Item {
		id: sheet
		visible: !root.hidden
		anchors.fill: parent
		layer.enabled: (root.drawn || root.whole) && root.width > 0 && root.height > 0
		layer.textureSize: root.grid
		Loader {
			id: scenery
			anchors.fill: parent
			active: root.drawn
			sourceComponent: LivingScene {
				sceneName: root.scene?.name ?? ""; isLight: root.light; dress: root.scene?.dress ?? 0
				fine: root.fine; frozen: root.frozen; dpr: root.dots
				hourArc: root.arc; windSpeed: root.wind
				Component.onCompleted: stand(root.gone)
			}
		}
		Rectangle { anchors.fill: parent; color: Theme.base; visible: !root.drawn && seen.value < 1 }
		Item {
			anchors.fill: parent
			clip: true
			visible: !root.drawn
			opacity: seen.value
			Spring {
				id: seen
				to: photo.status === Image.Ready ? 1 : 0
				feel: Water.calm
				epsilon: 0.003
				enabled: root.slow && root.fades
			}
			Image {
				id: photo
				// Cropped exactly as the desktop does it (Ripple.fit).
				readonly property real own: implicitWidth / Math.max(1, implicitHeight)
				readonly property real ratio: root.width / Math.max(1, root.height)
				width: root.width * Math.max(1, own / ratio); height: root.height * Math.max(1, ratio / Math.max(0.001, own))
				x: (root.width - width) / 2; y: (root.height - height) / 2
				// A quick one is read before the first frame, or the lock would start with an empty one.
				asynchronous: root.slow; cache: false
				source: root.path && !(root.living && root.known) && root.width > 0 ? Said.uri(root.path) : ""
				sourceSize: root.grid; fillMode: Image.PreserveAspectCrop
			}
		}
	}
}
