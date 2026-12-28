//@ pragma UseQApplication
import Quickshell
import QtQuick
import qs
import qs.door
import qs.seseragi

// The lock's scene in an ordinary window, for tests/check/w-door-scene, which puts this beside
// the island's files. DO says what it does:
//   moods     every mood in and out, then turned round halfway, with the position of everything at each step (as ISLAND_TRACE)
//   rest      counts the frames drawn in every mood once it is at rest
//   pictures  saves what SHOTS lists (NAME|WxH|WALLPAPER|MOOD|LETTERS|WEATHER|HOUR|caps, separated by semicolons; a
//             WALLPAPER is like ukiyo/yoake, or the path of a picture), the mark beside the logo, and the round bird beside the flat one
//   film      nine stills of each movement in FILM (coming, waking, wrong, again, still, flying, typing, checking, tiring)
//             in PLACE, timed by the movement's own clock
FloatingWindow {
	id: win
	implicitWidth: 640; implicitHeight: 400
	readonly property string job: Quickshell.env("DO")
	readonly property string out: Quickshell.env("OUT")
	property int drawn: 0
	property string on: Quickshell.env("PLACE") || "ukiyo/yoake"
	Component.onCompleted: { if (job === "pictures") Water.reduced = true; else if (job === "moods") Water.speed = 0.25; }

	Item {
		id: stage
		width: 640; height: 400
		Wall {
			id: wall; anchors.fill: parent
			path: win.on.startsWith("/") ? win.on : Quickshell.env("WALLPAPERS") + "/" + win.on + ".png"
			theme: scene.theme
		}
		Scene {
			id: scene; anchors.fill: parent
			wall: wall
			theme: win.on.startsWith("/") ? "dark" : win.on.split("/")[0]
			accent: Theme.about(theme).accent ?? "#ec6b54"
			property int times: 0
			onGone: times++
		}
	}
	Item {
		id: marks
		x: -4000; width: 1024; height: 1024
		Mark { id: mark; width: 512; light: false }
		Mark { x: 512; width: 512; light: true }
		Image {
			y: 512; width: 512; height: 512
			sourceSize: Qt.size(512, 512)
			source: "file://" + Quickshell.env("ART") + "/logo-dark.svg"
		}
		Image {
			x: 512; y: 512; width: 512; height: 512
			sourceSize: Qt.size(512, 512)
			source: "file://" + Quickshell.env("ART") + "/logo-light.svg"
		}
	}

	// The bird alone, three pixels to a unit: round, flat, the logo's own, two poses that must count as
	// different, and the round one in Garyu's ember light. Loaded only for "pictures".
	Loader {
		id: birds
		x: -9000; active: win.job === "pictures"
		sourceComponent: Row {
			Repeater {
				model: [
					{ lit: 1 }, { lit: 0 }, { picture: true }, { lit: 1, eyes: Qt.point(0.9, 0) }, { lit: 1, mood: "asleep" },
					{ lit: 1, strength: 1 }
				]
				Item {
					id: cell
					required property var modelData
					width: 768; height: 768
					Image {
						visible: !!cell.modelData.picture; anchors.fill: parent
						sourceSize: Qt.size(768, 768)
						source: visible ? "file://" + win.out + "/logo-bird.svg" : ""
					}
					Bird {
						visible: !cell.modelData.picture
						size: 3; x: 128 * size; y: 202 * size; ground: false
						lit: cell.modelData.lit ?? 0
						straight: true
						mood: cell.modelData.mood ?? "awake"
						eyes: cell.modelData.eyes ?? Qt.point(0, 0)
						strength: cell.modelData.strength ?? 0; keyLight: "#ffe3c8"; fillLight: "#b3a3c0"; rimLight: "#ffab6e"
						sun: strength > 0 ? Qt.point(-0.85, 0.53) : Qt.point(-0.6, -0.8)
						Component.onCompleted: still()
					}
				}
			}
		}
	}

	// --- moods ---
	// The lock's wallpaper gets its paper after it is made, and begins at the hour the desktop has.
	Wall {
		id: begins; visible: false; width: 64; height: 40
		Component.onCompleted: if (win.job === "moods") {
			paper = { path: Quickshell.env("WALLPAPERS") + "/ukiyo/yoake.png", living: true, arc: 0.7, wind: 12 };
			console.log("BEGINS", live.sunShift === 0.7 && live.springs.wind.value === 0.3);
		}
	}
	property var trace: null
	Connections {
		target: Water
		enabled: win.job === "moods"
		function onTicked(dt) {
			const t = Math.round(dt * 1e5) / 100;
			console.log("trace", Date.now(), t, JSON.stringify(scene.where()));
		}
	}
	readonly property var way: ["awake", "looking", "no", "awake", "looking", "open", "asleep", "awake", "tired", "asleep"]
	property int at: -1
	function set(m) { console.log("scene", m, Date.now()); if (m === "no") scene.letters = 0; scene.mood = m; }
	Timer {
		id: step
		property int n: 0
		running: win.job === "moods"; interval: 700; repeat: true
		onTriggered: {
			n++;
			// First each mood in full, then each turned round halfway.
			if (n <= win.way.length) {
				interval = win.way[n - 1] === "awake" ? 4200 : 3200;
				if (n === 2) scene.letters = 5;
				win.set(win.way[n - 1]);
			}
			else if (n <= win.way.length + 12) {
				interval = 520;
				win.set(
					[
						"awake", "asleep", "awake", "looking", "awake", "no", "awake", "open", "awake", "tired", "no", "asleep"
					][n - win.way.length - 1]
				);
			}
			else { stop(); console.log("scene", "end", Date.now()); console.log("GONE", scene.times); Qt.quit(); }
		}
	}

	// --- rest ---
	Connections {
		target: win.job === "rest" ? stage.Window.window : null
		ignoreUnknownSignals: true
		function onFrameSwapped() { win.drawn++; }
	}
	// It starts asleep, so "asleep" comes last: as the first it would not move.
	readonly property var states: ["awake", "looking", "no", "tired", "open", "asleep"]
	Timer {
		id: rest
		property int n: -1
		property int before: 0
		property int from: 0
		property int waited: 0
		running: win.job === "rest"; interval: 250; repeat: true
		onTriggered: {
			if (n < 0) { n = 0; scene.mood = win.states[0]; return; }
			if (Water.moving > 0 || scene.moving) {
				waited++;
				before = -1;
				if (waited > 120) { console.log("RESTLESS", win.states[n]); Qt.quit(); }
				return;
			}
			// The last frame of a movement may still be coming, so it counts from a second later.
			if (interval === 250) { interval = 1000; return; }
			if (interval === 1000) { before = win.drawn; interval = 1500; return; }
			console.log("MOVED", win.states[n], "frames", before - from); console.log("REST", win.states[n], "frames", win.drawn - before);
			interval = 250; waited = 0; n++; from = win.drawn;
			if (n >= win.states.length) Qt.quit(); else scene.mood = win.states[n];
		}
	}

	// --- pictures ---
	readonly property var list: (Quickshell.env("SHOTS") || "").split(";").map(s => s.trim().split("|")).filter(s => s.length > 3)
	Timer {
		id: shots
		property int n: -1
		property bool set: false
		// After a change it waits until the previous wallpaper has faded out.
		running: win.job === "pictures"; interval: set ? 900 : 200; repeat: true
		function next() { set = false; n++; if (n >= win.list.length) Qt.callLater(Qt.quit); else start(); }
		onTriggered: {
			if (n < 0) { stop(); marks.grabToImage(g => {
				console.log("SAVED", g.saveToFile(win.out + "/marks.png"));
				birds.grabToImage(b => { console.log("SAVED", b.saveToFile(win.out + "/birds.png")); next(); });
			}); return; }
			const it = win.list[n];
			if (!set) {
				const s = it[1].split("x"); stage.width = Number(s[0]); stage.height = Number(s[1]);
				win.on = it[2];
				scene.letters = 0;
				scene.mood = "awake";
				scene.letters = Number(it[4] || 0);
				scene.weather = Number(it[5] || -1);
				scene.hour = Number(it[6] || 12);
				scene.capitals = it[7] === "caps";
				scene.mood = it[3];
				set = true; return;
			}
			const box = r => [r.x, r.y, r.width, r.height].map(Math.round);
			console.log(
				"ROOMS",
				JSON.stringify({
					name: it[0], ink: scene.ink.toString(), ground: scene.groundInk.toString(), timeRoom: box(scene.timeRoom),
					fieldRoom: box(scene.fieldRoom), edgeRoom: box(scene.edgeRoom)
				})
			);
			stop(); stage.grabToImage(g => { console.log("SAVED", it[0], g.saveToFile(win.out + "/" + it[0] + ".png")); next(); });
		}
	}

	// --- film ---
	readonly property var reel: (Quickshell.env("FILM") || "waking wrong flying").split(" ")
	readonly property var cuts: ({
		coming: { from: "asleep", to: "asleep", comes: true, at: [0, 150, 320, 500, 700, 900, 1150, 1500, 2600] },
		waking: { from: "asleep", to: "awake", at: [0, 120, 260, 420, 600, 800, 1050, 1400, 2200] },
		wrong: { from: "looking", to: "no", letters: 9, at: [0, 80, 170, 270, 380, 520, 700, 1000, 1600] },
		again: { from: "looking", to: "no", wrongs: 2, letters: 9, at: [0, 80, 170, 270, 380, 520, 700, 1000, 1600] },
		still: { from: "looking", to: "no", wrongs: 3, letters: 9, at: [0, 80, 170, 270, 380, 520, 700, 1000, 1600] },
		tiring: { from: "awake", to: "tired", at: [0, 120, 260, 420, 600, 800, 1050, 1400, 2200] },
		flying: { from: "looking", to: "open", letters: 9, at: [0, 70, 150, 240, 330, 430, 540, 660, 800] },
		typing: { from: "awake", to: "awake", letters: 9, at: [0, 60, 130, 220, 330, 460, 620, 850, 1300] },
		checking: { from: "awake", to: "looking", letters: 9, at: [0, 60, 130, 210, 300, 420, 560, 750, 1100] } })
	property int film: -1
	property int still: 0
	property real gone: 0
	Connections {
		target: Water
		enabled: win.job === "film" && win.film >= 0
		function onTicked(dt) { win.gone += dt * 1000; win.look(); }
	}
	function look() {
		const c = cuts[reel[film]];
		if (!c || !roll.going || still >= c.at.length || gone < c.at[still]) return;
		const name = out + "/" + reel[film] + "-" + (still + 1) + ".png", last = ++still === c.at.length;
		console.log("STILL", name, Math.round(gone));
		stage.grabToImage(g => { g.saveToFile(name); if (last) roll.next(); });
	}
	Timer {
		id: roll
		property bool going: false
		property int quiet: 0
		running: win.job === "film"; interval: 300; repeat: true
		function next() {
			going = false;
			quiet = 0;
			win.film++;
			const c = win.cuts[win.reel[win.film]];
			if (!c) { Qt.quit(); return; }
			Water.speed = 6;
			scene.hour = 17;
			scene.mood = "awake";
			scene.letters = 0;
			scene.wrongs = c.wrongs ?? 1;
			if (c.letters && c.to !== "awake") scene.letters = c.letters;
			scene.mood = c.from;
		}
		onTriggered: {
			if (win.film < 0) { stage.width = 1280; stage.height = 800; next(); return; }
			if (going) { if (Water.moving === 0) { win.gone = 1e6; win.look(); } return; } // it came to rest before the last still
			if (Water.moving > 0 || ++quiet < 3) return;
			const c = win.cuts[win.reel[win.film]];
			Water.speed = 0.12; win.still = 0; win.gone = 0; going = true; win.look();
			if (c.comes) scene.arrive(Qt.point(stage.width / 2, 24));
			else if (c.to === c.from) scene.letters = c.letters;
			else { if (c.to === "no") scene.letters = 0; scene.mood = c.to; }
		}
	}
}
