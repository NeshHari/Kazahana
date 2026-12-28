import QtQuick
import Quickshell
import Quickshell.Io
import ".."

// The effects one by one (all but Rim and Uneri), on the wallpapers and in the colours of the
// themes:
//
//     qs -p seseragi/effects.qml
//
// 1 to 9 play one, Space plays the first seven, T goes to the next theme, S is slow
// motion, M is "Less motion". THEME=ukiyo is the theme to start with. The check
// (tests/check/w-effects) plays them by name:
//
//     qs ipc -p seseragi/effects.qml call demo play glass
FloatingWindow {
	id: win
	implicitWidth: Number(Quickshell.env("WIDE") || 1280); implicitHeight: Number(Quickshell.env("HIGH") || 800)
	color: "black"

	readonly property var names: ["dark", "light", "ukiyo", "ukiyo-light", "rose-pine", "rose-pine-light", "gruvbox", "gruvbox-light"]
	property string name: Quickshell.env("THEME") || "dark"
	readonly property string repo: Quickshell.shellDir + "/.."
	FileView { id: file; path: win.repo + "/quickshell/.config/quickshell/island/themes/" + win.name + ".json"; blockLoading: true }
	readonly property var theme: JSON.parse(file.text() || "{}")
	readonly property var roles: theme.roles ?? {}
	readonly property bool night: !theme.light
	readonly property color ground: roles.ground ?? "#11111b"
	readonly property color raised: roles.raised ?? "#181825"
	readonly property color ink: roles.text ?? "#cdd6f4"
	readonly property color faint: roles.soft ?? "#a6adc8"
	readonly property color accent: theme.accent ?? "#cba6f7"
	// The theme's two pictures: its own one, and the other in the same folder.
	readonly property var others: ({ "nagisa.png": "garyu.png", "garyu.png": "nagisa.png", "yoake.png": "susuki.png", "susuki.png": "yoake.png" })
	function picture(file: string): string { return "file://" + repo + "/wallpapers/wallpapers/" + theme.walls + "/" + file; }
	function alpha(c: color, a: real): color { return Qt.rgba(c.r, c.g, c.b, a); }
	readonly property color glassColour: alpha(ground, 0.95)
	readonly property color edgeColour: alpha(ink, night ? 0.16 : 0.19)
	readonly property color rimColour: night ? "#70ffffff" : "#f0ffffff"

	property var frames: 0
	Connections { target: stage.Window.window; function onFrameSwapped() { win.frames++; } }
	readonly property var plays: ({
		glass: () => panel.open = !panel.open,
		light: () => { sheen.on = false; sheen.on = true; touch.press(60, 20); touch.release(); },
		glow: () => win.chosen = (win.chosen + 1) % 3,
		trail: () => runner.far = !runner.far,
		fall: () => faller.low = !faller.low,
		arrival: () => { notice.taken = !notice.taken; },
		ooze: () => { ooze.lean = Qt.point(1400, -300); ooze.touch(1400); },
		ripple: () => { wave.from(0); wave.to = 1; },
		plunge: () => plunge.press(win.accent),
		theme: () => win.go(win.names[(win.names.indexOf(win.name) + 1) % win.names.length])
	})
	property int chosen: 0
	readonly property point top: Qt.point(width / 2, 0.02 * height)
	function go(next: string) {
		if (Water.reduced) { name = next; return; }
		shot.scheduleUpdate(); wash.well(top, accent, !night); wash.hold();
		win.next = next; soon.restart();
	}
	property string next: ""
	Timer { id: soon; interval: 80; onTriggered: { win.name = win.next; wash.flow(win.top, win.accent, !win.night); } }

	IpcHandler {
		target: "demo"
		function play(what: string): void { win.plays[what](); }
		function speed(x: real): void { Water.speed = x; }
		function calm(on: bool): void { Water.reduced = on; }
		function moving(): int { return Water.moving; }
		function drawn(): int { return win.frames; }
		function to(name: string): void { win.name = name; }
		// What an effect has on the screen now. At rest that is nothing, or stands still.
		function shows(): string {
			return [
				["sheen", sheen.visible], ["touch", touch.moving], ["trail", trail.visible], ["trailDown", trailDown.visible],
				["arrival", arrival.active],
				["ooze", ooze.visible], ["wash", wash.moving], ["plunge", plunge.moving]].filter(x => x[1]).map(x => x[0]).join(" ");
		}
		// The Ooze: the share it has reached, how flat it lies, how many drops there are.
		function oozed(): string {
			return ooze.covered.toFixed(4) + " " + ooze.sunk.toFixed(4) + " " + (ooze.active ? 1 + ooze.older.length : 0);
		}
	}

	Item {
		id: stage
		anchors.fill: parent
		focus: true
		Keys.onPressed: e => {
			const all = Object.keys(win.plays), i = e.key - Qt.Key_1;
			if (i >= 0 && i < all.length) win.plays[all[i]]();
			else if (e.key === Qt.Key_Space) for (const n of all.slice(0, 7)) win.plays[n]();
			else if (e.key === Qt.Key_T) win.plays.theme();
			else if (e.key === Qt.Key_S) Water.speed = Water.speed < 1 ? 1 : 0.1;
			else if (e.key === Qt.Key_M) Water.reduced = !Water.reduced;
		}

		Image {
			id: wall; anchors.fill: parent
			source: win.picture(win.theme.wallpaper)
			fillMode: Image.PreserveAspectCrop
			asynchronous: false
			sourceSize.width: 1920
		}
		Image {
			id: other; visible: false; anchors.fill: parent
			source: win.picture(win.others[win.theme.wallpaper])
			fillMode: Image.PreserveAspectCrop
			asynchronous: false
			sourceSize.width: 1920
		}
		Image {
			id: small; visible: false; width: 240; height: 240 * stage.height / stage.width
			source: wall.source
			fillMode: Image.PreserveAspectCrop
			sourceSize.width: 240
			layer.enabled: true
			asynchronous: false
		}
		Blur { id: soft; sourceImage: small; radiusPixels: 7 }
		// From one wallpaper to another.
		Spring { id: wave; to: 1; feel: [1.66, 0]; epsilon: 0.002 }
		Ripple {
			anchors.fill: parent; visible: wave.moving
			before: other; after: wall; soft: soft; part: wave.value; at: Qt.point(0.5, 0.03); bend: 0.02
			beforeFit: fit(other.implicitWidth, other.implicitHeight); afterFit: fit(wall.implicitWidth, wall.implicitHeight)
		}
		Behind {
			anchors.fill: parent
			part: open.value
			color: win.night ? "black" : "white"
			middle: Qt.point(panel.x + panel.width / 2, panel.y + panel.height / 2)
		}

		// Glass, depth and light: a panel that opens.
		Spring { id: open; to: panel.open ? 1 : 0; feel: [0.42, 0.01]; epsilon: 0.001 }
		Item {
			id: panel
			property bool open: true
			x: 60; y: 90 - (1 - open.value) * (height + 120); width: 520; height: 300
			readonly property point speed: Qt.point(0, open.velocity * (height + 120))
		}
		Depth {
			of: panel
			radius: 16
			lift: open.value
			velocity: panel.speed
			strength: win.night ? 1 : 0.5
			color: win.night ? "black" : Qt.darker(win.ink, 1.4)
		}
		Pool {
			id: pool
			x: panel.x - 30; y: panel.y - 30; width: panel.width + 60; height: panel.height + 60
			a: Qt.rect(30, 30, panel.width, panel.height); radiusA: 16
			color: win.glassColour; edge: win.edgeColour
		}
		Glass {
			anchors.fill: pool; box: pool.a; radius: 16; picture: soft; clarity: 0.85 * open.value
			seen: Qt.rect(-x, -y, stage.width, stage.height)
			body: win.glassColour
			rim: win.rimColour
			night: win.night
			velocity: panel.speed
		}
		Sheen { id: sheen; anchors.fill: panel; radius: 16; on: panel.open; strength: win.night ? 0.1 : 0.5 }
		Text {
			x: panel.x + 24; y: panel.y + 20
			text: "Glass, depth, light"
			color: win.ink
			font { family: win.theme.fonts?.display ?? "Inter"; pixelSize: 22; weight: Font.Medium }
		}
		Text {
			x: panel.x + 24; y: panel.y + 56; width: panel.width - 48
			wrapMode: Text.WordWrap
			text: "The rim faces the light, the edge bends the wallpaper, and the middle stays as readable as before."
			color: win.faint
			font.pixelSize: 13
		}
		Repeater {
			id: choices
			model: ["Today", "Music", "Weather"]
			Item {
				id: choice
				required property string modelData
				required property int index
				readonly property bool on: win.chosen === index
				x: panel.x + 24 + index * 162; y: panel.y + 216; width: 148; height: 44
				Item { id: face; anchors.fill: parent }
				Glow { of: face; radius: 10; color: win.accent; on: choice.on; strength: win.night ? 0.5 : 0.38 }
				Rectangle { anchors.fill: parent; radius: 10; color: choice.on ? win.accent : win.raised }
				Text {
					anchors.centerIn: parent
					text: choice.modelData
					color: choice.on ? win.ground : win.ink
					font { pixelSize: 14; weight: Font.Medium }
				}
				MouseArea { anchors.fill: parent; onPressed: e => { win.chosen = choice.index; } }
			}
		}
		Rectangle {
			id: plate
			x: panel.x + 24; y: panel.y + 112; width: panel.width - 48; height: 84; radius: 12; color: win.raised
			Touch { id: touch; anchors.fill: parent; radius: 12; color: win.night ? "white" : win.accent; night: win.night }
			Text { anchors.centerIn: parent; text: "Press here"; color: win.ink; font.pixelSize: 14 }
			MouseArea {
				anchors.fill: parent
				onPressed: e => touch.press(e.x, e.y)
				onReleased: touch.release()
				onCanceled: touch.release()
			}
		}

		// Trail: along, and down.
		Rectangle { x: 640; y: 90; width: 420; height: 46; radius: 14; color: win.glassColour; border { width: 1; color: win.edgeColour }
			Drop { id: blob; x: runner.far ? 350 : 40; y: 17; width: 30; height: 12; feel: [0.42, 0.02]; stretch: 0.55 }
			Item { id: runner; property bool far: false; x: blob.left; y: blob.top; width: blob.wide; height: blob.high }
			Trail { id: trail; of: runner; radius: 6; color: win.accent; velocity: Qt.point((blob.l.velocity + blob.r.velocity) / 2, 0) }
			Bead { drop: blob; ink: win.accent; y: 16 }
		}
		Spring { id: down; to: faller.low ? 1 : 0; feel: [0.4, 0.03]; epsilon: 0.002 }
		Trail { id: trailDown; of: faller; radius: 14; color: win.glassColour; velocity: Qt.point(0, down.velocity * 300) }
		Rectangle {
			id: faller
			property bool low: false
			x: 1110; y: 90 + down.value * 300; width: 110; height: 44; radius: 14
			color: win.glassColour
			border { width: 1; color: win.edgeColour }
		}

		// Arrival: a drop goes back into the pill it hung from.
		Spring {
			id: hang
			to: notice.taken ? 0 : 1
			feel: notice.taken ? [0.3, 0] : Water.drop
			epsilon: 0.004
			onSettled: if (notice.taken) arrival.land(110, 620, 0.9)
		}
		Item { id: notice; property bool taken: false }
		Pool {
			id: hanger
			x: 700; y: 180; width: 260; height: 150
			a: Qt.rect(20, 10, 220, 38); radiusA: 16
			b: hang.value > 0.004 ? Qt.rect(70 + 30 * (1 - hang.value), 12 + 50 * hang.value, 120 - 60 * (1 - hang.value), 40)
				: Qt.rect(0, 0, 0, 0)
			radiusB: 14
			reach: 26 * Math.min(1, hang.value * 3); color: win.glassColour; edge: win.edgeColour
		}
		Arrival { id: arrival; x: hanger.x + 20; y: hanger.y + 48; width: 220; color: win.glassColour; edge: win.edgeColour }

		// Ooze: a tile that a drop of honey falls on and runs out across.
		Item {
			id: tile
			x: 60; y: 470; width: 520; height: 280
			Rectangle { anchors.fill: parent; radius: 10; color: win.ground; clip: true
				ShaderEffectSource { id: tileShot; anchors.fill: parent; sourceItem: tilePicture; hideSource: true; live: false }
				Item { id: tilePicture; width: 520; height: 280
					Image {
						anchors.fill: parent
						source: other.source
						fillMode: Image.PreserveAspectCrop
						sourceSize.width: 800
						asynchronous: false
					}
					Column {
						x: 24; y: 24; spacing: 9
						Repeater {
							model: 9
							Rectangle {
								required property int index
								width: 150 + (index * 97) % 290; height: 12; radius: 6
								color: win.alpha(index % 3 ? win.ground : win.accent, 0.8)
							}
						}
					}
				}
			}
			Ooze {
				id: ooze
				property real spotX: 260
				x: spotX - width / 2; y: 140 - height / 2; diameter: 150
				ink: win.alpha(win.accent, 0.5)
				shine: win.alpha("white", 0.7)
				shade: win.night ? "black" : win.alpha(win.accent, 0.4)
				bare: win.ground
				picture: tileShot; pictureRect: Qt.rect(-x, -y, tile.width, tile.height); basin: pictureRect
			}
			onVisibleChanged: tileShot.scheduleUpdate()
			Connections { target: win; function onNameChanged() { tileShot.scheduleUpdate(); } }
			MouseArea { anchors.fill: parent; onClicked: e => { ooze.spotX = e.x; win.plays.ooze(); } }
		}

		Rectangle {
			x: 640; y: 470; width: 580; height: 280; radius: 16; color: win.glassColour; border { width: 1; color: win.edgeColour }
			Column {
				x: 24; y: 22; spacing: 5
				Text {
					text: "Play them"
					color: win.ink
					font { family: win.theme.fonts?.display ?? "Inter"; pixelSize: 22; weight: Font.Medium }
				}
				Repeater {
					model: [
						"1  Panel", "2  Light and a press", "3  Glow", "4  Trail, sideways", "5  Trail, down", "6  Arrival", "7  Ooze",
						"8  Ripple", "9  Plunge", "T  Next theme     S  Slow motion     M  Less motion"
					]
					Text { required property string modelData; text: modelData; color: win.faint; font.pixelSize: 13 }
				}
			}
		}
	}

	// A new theme: the picture of the old one, and the drop that opens in it.
	ShaderEffectSource { id: shot; anchors.fill: parent; sourceItem: stage; live: false; visible: false; recursive: false }
	Wash { id: wash; anchors.fill: parent; before: shot; rim: win.rimColour }
	Plunge { id: plunge; anchors.fill: parent; day: !win.night }
}
