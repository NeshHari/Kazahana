import Quickshell
import QtQuick
import qs
import qs.seseragi

// The bird's world in a window, with a key for every mood. The keys are listed in the picture; H hides them.
FloatingWindow {
	id: win
	title: "The bird's world"
	implicitWidth: 1280; implicitHeight: 800
	readonly property var keys: ({ y: "yoake", u: "susuki", g: "garyu", r: "nagisa", p: "own" })
	readonly property var codes: [-1, 0, 71, 75, 61, 65, 45]
	readonly property var words: ["not known", "clear", "light snow", "heavy snow", "rain", "heavy rain", "fog"]
	property int at: 0
	property bool help: true
	// PICTURE=/path/to/one.jpg is the picture shown on P.
	readonly property string mine: Quickshell.env("PICTURE") || ""
	property string place: Quickshell.env("PLACE") || "yoake"
	property bool light: !!Quickshell.env("LIGHT")
	// DRESS=1 is the scene's second set of colours: Rosé Pine or Gruvbox.
	property bool second: Quickshell.env("DRESS") === "1"
	readonly property string set: {
		const u = place === "yoake" || place === "susuki";
		if (!u && !second) return light ? "light" : "dark";
		return (!u ? "rose-pine" : second ? "gruvbox" : "ukiyo") + (light ? "-light" : "");
	}
	Wall {
		id: wall
		anchors.fill: parent
		theme: win.set
		path: win.place === "own" ? win.mine
			: (Quickshell.env("WALLPAPERS") || Quickshell.env("HOME") + "/wallpapers") + "/" + win.set + "/" + win.place + ".png"
	}
	Scene {
		id: scene
		anchors.fill: parent
		wall: wall
		theme: win.set
		weather: win.codes[win.at]
		onGone: console.log("gone")
		HoverHandler {
			onPointChanged: scene.eye = hovered ? point.position : Qt.point(-1, -1)
			onHoveredChanged: if (!hovered) scene.eye = Qt.point(-1, -1)
		}
	}
	FocusScope {
		anchors.fill: parent
		focus: true
		Keys.onPressed: event => {
			const k = event.key,
				moods = {
					[Qt.Key_1]: "asleep", [Qt.Key_2]: "awake", [Qt.Key_3]: "looking", [Qt.Key_4]: "no", [Qt.Key_5]: "open",
					[Qt.Key_6]: "tired"
				};
			if (moods[k]) {
				scene.mood = "awake" === moods[k] || scene.mood !== moods[k] ? moods[k] : "awake";
				if (k === Qt.Key_4) { scene.letters = 0; scene.wrongs = scene.wrongs % 3 + 1; }
			}
			else if (k === Qt.Key_Backspace) scene.letters = event.modifiers & Qt.ControlModifier ? 0 : Math.max(0, scene.letters - 1);
			else if (k === Qt.Key_Space) scene.letters++;
			else if (k === Qt.Key_C) scene.capitals = !scene.capitals;
			else if (win.keys[event.text.toLowerCase()]) win.place = win.keys[event.text.toLowerCase()];
			else if (k === Qt.Key_D) win.light = !win.light;
			else if (k === Qt.Key_T) win.second = !win.second;
			else if (k === Qt.Key_I) scene.arrive(Qt.point(win.width / 2, 24));
			else if (k === Qt.Key_A) {
				const l = Theme.accents;
				scene.accent = l[(l.findIndex(c => Qt.colorEqual(c, scene.accent)) + 1) % l.length];
			}
			else if (k === Qt.Key_W) win.at = (win.at + 1) % win.codes.length;
			else if (k === Qt.Key_N) scene.night = !scene.night;
			else if (k === Qt.Key_M) scene.music = !scene.music;
			else if (k === Qt.Key_B) scene.low = !scene.low;
			else if (k === Qt.Key_Left || k === Qt.Key_Right) scene.hour = (scene.hour + (k === Qt.Key_Left ? 23 : 1)) % 24;
			else if (k === Qt.Key_S) Water.speed = Water.speed < 1 ? 1 : 0.15;
			else if (k === Qt.Key_L) Water.reduced = !Water.reduced;
			else if (k === Qt.Key_H) win.help = !win.help;
			else if (k === Qt.Key_Escape) Qt.quit();
		}
	}
	Text {
		visible: win.help
		x: scene.fieldRoom.x; y: scene.fieldRoom.y; width: scene.fieldRoom.width; wrapMode: Text.Wrap
		color: scene.ink; font { family: Theme.font; pixelSize: 14 }
		text: "1 asleep  2 awake  3 looking  4 no  5 open  6 tired   Space a letter  Backspace one less  C capitals\nY yoake  U susuki  G garyu  R nagisa  P a picture of your own (PICTURE=)  D "
			+ (win.light ? "day" : "night") + " picture  T " + (win.second ? "second" : "first") + " colours  I it comes in  A accent  W " + win.words[win.at] + "  N "
			+ (scene.night ? "night" : "day")
			+ "  ←→ " + Math.floor(scene.hour) + " h  M music  B battery  S " + (Water.speed < 1 ? "slow" : "full speed") + "  L "
				+ (Water.reduced ? "less motion" : "motion") + "  H hide this"
	}
}
