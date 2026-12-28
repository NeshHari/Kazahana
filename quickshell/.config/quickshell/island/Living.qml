pragma Singleton

import Quickshell
import Quickshell.Services.UPower
import QtQuick
import "door/place.mjs" as Place
import "shelf.mjs" as Said

// The state of the living wallpapers: whether they are on, which wallpaper has a scene (only our
// own; your photos stay still), the hour and wind they show, how much they may cost, and a frame
// counter with which the checks see that nothing is drawn at rest.
Singleton {
	id: root

	readonly property bool enabled: (Memory.data.living ?? true) && !Without.out("living-wallpapers")
	function toggle() { if (Without.out("living-wallpapers")) Sounds.play("no"); else Memory.put("living", !enabled); }

	readonly property bool battery: Charge.unplugged
	readonly property bool lowPower: battery && (UPower.displayDevice?.percentage ?? 1) < 0.20 || Yutori.walls > 1
	// The cheaper shaders on battery, on a machine that cannot keep up, or with livingLight in island.json.
	readonly property real quality: (battery || Yutori.walls > 0 || (Memory.data.livingLight ?? false)) ? 0.0 : 1.0

	// Four scenes, each by day and by night.
	readonly property var supported: ["yoake", "susuki", "garyu", "nagisa"]
	function sceneFor(path: string): var { return Place.scene(path); }
	// Where to read a wallpaper that is only shown small or blurred.
	function small(path: string): string { const own = Place.small(path); return own ? Qt.resolvedUrl(own) : path ? Said.uri(path) : ""; }

	// The wallpaper of each screen (Backdrop.qml) and its state, so that the lock starts from the same
	// picture. `leaving` has the lock's own state by screen while it opens (parts/DoorWay.qml).
	property var walls: []
	function wall(screen: string): var {
		const one = walls.find(w => w.screen?.name === screen);
		return one ? one.stands()
			: {
				path: Wallpaper.current, living: enabled && !lowPower, fine: quality, gone: 0, arc: hourArc, wind: WeatherState.wind,
				bright: Theme.light
			};
	}
	property var leaving: ({})

	// The hour of the day as an arc from -1 to 1. Read only when something happens on the desktop,
	// never by a timer. ISLAND_LIVING_HOUR sets the hour for tests.
	property real hourArc: 0.0
	function sampleHour() {
		if (enabled) WeatherState.refresh();
		const next = Place.hourArc(Place.hour(Quickshell.env("ISLAND_LIVING_HOUR"), new Date()));
		if (Math.abs(next - hourArc) > 0.02) hourArc = next;
	}
	Component.onCompleted: sampleHour()

	// How many screens have warmed up every scene (Backdrop.qml). Until then a few frames are drawn at rest.
	property int warmed: 0

	// Counted by Backdrop for each frame. An object, not a number property, so that counting never
	// causes a redraw.
	property var _stats: ({ frames: 0 })
	function frameDrawn() {
		if (_stats.frames++ === 0 && Quickshell.env("ISLAND_FRAMES") === "1") console.log("island wallpaper: first drawn at", Date.now());
	}
	function frameCount(): int { return _stats.frames; }

	// Lets a test trigger the scenes over IPC.
	signal impulse(string kind, real dir, real ox, real oy)
	function trigger(kind: string, dir: real, ox: real, oy: real) {
		sampleHour();
		impulse(kind, dir, ox, oy);
	}
}
