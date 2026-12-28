import Quickshell
import Quickshell.Widgets
import QtQuick
import QtQuick.Shapes as Draw
import qs
import qs.parts
import qs.seseragi
import qs.notices

// The player: the cover in the light of its own colours, the position in the song,
// and the controls.
//
// Songs lie side by side like the widgets of the stream, and "flow" is the place
// among them. The next song slides in over this one from the right; the previous
// one comes up again from under it. Turning round halfway only sets a new goal.
Widget {
	id: root
	insideWidth: 700; insideHeight: 382
	readonly property bool some: Music.player !== null
	readonly property bool several: Music.players.length > 1

	// S, R and the numbers of the players are written on their buttons.
	says: ({ volume: loud.of, aloud: loud.aloud, loud: Music.volume, everything: Audio.volume })
	keys: some ? [
		["Space", Music.playing ? "Pause" : "Play"], ...(Music.winds ? [["← →", "Seek"]] : []), ["N P", "Next, previous"],
		["↑ ↓", "Volume"], ...(Music.player?.canRaise ? [["Enter", "Open"]] : [])
	]
		: starters.length ? [["1" + (starters.length > 1 ? " – " + starters.length : ""), "Open a player"]] : []
	Keys.onPressed: e => {
		if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return;
		e.accepted = true;
		const n = e.key - Qt.Key_1;
		if (n >= 0 && n < 9) {
			if (some) Music.pick(Music.players[n]); else begin(starters[n]);
			return;
		}
		switch (some ? e.key : 0) {
		case Qt.Key_Space: if (!e.isAutoRepeat) ask(Music.player.canTogglePlaying, "cannot be paused from here", Music.toggle); break;
		case Qt.Key_Left: case Qt.Key_H: Music.held = true; wind(-5); break;
		case Qt.Key_Right: case Qt.Key_L: Music.held = true; wind(5); break;
		case Qt.Key_Up: case Qt.Key_K: Music.setVolume(Music.volume + 0.05); break;
		case Qt.Key_Down: case Qt.Key_J: Music.setVolume(Music.volume - 0.05); break;
		case Qt.Key_N: ask(Music.player.canGoNext, "has nothing after this", Music.next); break;
		case Qt.Key_P: ask(Music.player.canGoPrevious, "has nothing before this", Music.previous); break;
		case Qt.Key_S: if (!e.isAutoRepeat) ask(Music.player.shuffleSupported && Music.player.canControl, "cannot shuffle", Music.shuffle);
		break;
		case Qt.Key_R: if (!e.isAutoRepeat) ask(Music.player.loopSupported && Music.player.canControl, "cannot repeat", Music.repeat);
		break;
		case Qt.Key_Return: case Qt.Key_Enter: lift(); break;
		default: e.accepted = false;
		}
	}
	Keys.onReleased: e => { if (!e.isAutoRepeat && [Qt.Key_Left, Qt.Key_H, Qt.Key_Right, Qt.Key_L].includes(e.key)) Music.held = false; }
	// For a key: does it, or says why not, as the button would.
	function ask(can: bool, why: string, act) { if (can) act(); else { Sounds.play("no"); say(Music.name + " " + why); } }
	function wind(by: int) {
		ask(Music.winds, "cannot seek in this", () => Music.wind(by));
		// No position is shown, so say that it moved.
		if (Music.winds && !Music.placed) say(by > 0 ? "5 seconds forward" : "5 seconds back");
	}
	function lift() { if (Music.player?.canRaise) { Music.player.raise(); Desk.close(); } }

	property bool watching: false
	function mind() { if (live !== watching) { watching = live; Music.watch(live); } if (!live) { Music.release(); Music.held = false; } }
	onLiveChanged: { mind(); Audio.look(live); }
	onFreshens: { Audio.foresee(); Music.look(); }
	Component.onCompleted: { mind(); place(); }
	Component.onDestruction: if (watching) Music.watch(false)

	// The songs in sight. Three items are enough, and they take turns.
	readonly property var now: ({ song: Music.song, title: Music.title, artist: Music.artist, album: Music.album, art: Music.art })
	onNowChanged: Qt.callLater(place)
	property int k: 0
	Spring { id: flow; to: root.k; feel: [0.5, 0.02]; epsilon: 0.001 }
	readonly property var songs: [one, two, three]
	function place() {
		if (!now.song) return;
		const here = songs.find(s => s.at === k && s.of);
		// More details of the same song, or the first song.
		if (!here || here.of.song === now.song || (!here.of.title && !here.of.artist)) {
			(here ?? one).at = k;
			(here ?? one).of = now;
			return;
		}
		const by = Music.from(), back = songs.find(s => s.of?.song === now.song && Math.abs(s.off) < 0.98);
		if (back) { back.of = now; k = back.at; return; }
		let to = k + by;
		while (songs.some(s => s.of && s.at === to && Math.abs(s.off) < 0.98)) to += by;
		// Pressed fast, it skips the songs that were never seen.
		if (Math.abs(to - flow.value) > 1.6) { to = Math.round(flow.value) + by; }
		const free = songs.filter(s => s !== here).sort((a, b) => (a.of ? 1 : 0) - (b.of ? 1 : 0) || Math.abs(b.off) - Math.abs(a.off))[0];
		for (const s of songs) if (s !== free && s.at === to) s.of = null;
		free.at = to; free.of = now;
		k = to;
	}

	// The light behind the cover, and a second one in the other corner. It rises as
	// the widget comes to rest, so that its edge is never seen moving.
	Draw.Shape {
		x: 1 - Theme.room.edge; y: -55
		width: root.insideWidth + 2 * Theme.room.edge - 2; height: root.implicitHeight + 54
		opacity: Math.max(0, 1 - Math.abs(root.drift) * 1.7) * (0.55 + 0.45 * breath.value)
		preferredRendererType: Draw.Shape.CurveRenderer
		component Light: Draw.ShapePath {
			id: light
			property color of
			property real strength
			property alias centerX: glow.centerX
			property alias centerY: glow.centerY
			property alias reach: glow.centerRadius
			strokeColor: "transparent"
			fillGradient: Draw.RadialGradient {
				id: glow
				focalX: centerX; focalY: centerY
				GradientStop { position: 0; color: Theme.alpha(light.of, light.strength) }
				GradientStop { position: 0.35; color: Theme.alpha(light.of, light.strength * 0.6) }
				GradientStop { position: 0.7; color: Theme.alpha(light.of, light.strength * 0.17) }
				GradientStop { position: 1; color: Theme.alpha(light.of, 0) }
			}
			PathRectangle {
				width: root.insideWidth + 2 * Theme.room.edge - 2; height: root.implicitHeight + 54
				radius: Theme.round.panel - 1
			}
		}
		Light { of: Music.tint; strength: Theme.lightTheme ? 0.34 : 0.36; centerX: 150; centerY: 190; reach: 470 }
		Light { of: Music.tint2; strength: Theme.lightTheme ? 0.2 : 0.18; centerX: 720; centerY: 60; reach: 330 }
	}
	Spring { id: breath; to: Music.playing ? 1 : 0; feel: Water.calm; epsilon: 0.002 }

	readonly property real big: 256
	component Song: Item {
		id: song
		property int at: 0
		property var of: null
		readonly property real off: at - flow.value
		readonly property real seen: Math.max(0, 1 - Math.abs(off))
		visible: of !== null && Math.abs(off) < 0.98 && root.some
		z: at
		Cover {
			// The one that sinks moves only a little, so it stays clear of the edge.
			x: song.off * (song.off > 0 ? 210 : 24); width: root.big; height: root.big; radius: Theme.round.panel
			opacity: Math.min(1, song.seen * 1.25)
			scale: (1 - 0.16 * Math.abs(song.off)) * (0.95 + 0.05 * breath.value)
			source: song.of?.art ?? ""
			Rectangle {
				anchors.fill: parent; radius: Theme.round.panel
				color: "transparent"
				border { width: 1; color: Theme.alpha(Theme.text, 0.1) }
			}
			MouseArea {
				id: front
				readonly property bool can: Music.player?.canRaise ?? false
				readonly property bool refuses: containsMouse && !can
				readonly property string why: "cannot show its window"
				onRefusesChanged: if (refuses) root.refuser = front
				anchors.fill: parent; hoverEnabled: true; cursorShape: can ? Qt.PointingHandCursor : Qt.ArrowCursor
				onClicked: { if (can) root.lift(); else Sounds.play("no"); }
			}
		}
		Column {
			x: root.big + 28 + song.off * 46; width: root.insideWidth - root.big - 28
			y: 48 + (136 - height) / 2; spacing: 4
			opacity: Math.max(0, song.seen * 1.7 - 0.7)
			Words {
				name: true
				width: parent.width
				full: song.of?.title || "Untitled"
				size: full.length > 36 ? Theme.type.title : Theme.type.figure
				lines: full.length > 36 ? 3 : 2
				lineHeight: 0.98
			}
			Item { width: 1; height: 2 }
			Label {
				width: parent.width; visible: text !== ""
				text: song.of?.artist ?? ""
				font { pixelSize: Theme.type.lead; weight: Font.Medium }
				color: Music.mark
			}
			Label { width: parent.width; visible: text !== ""; text: song.of?.album ?? ""; color: Theme.soft }
		}
	}
	Item {
		width: root.insideWidth; height: root.big
		Song { id: one }
		Song { id: two }
		Song { id: three }
	}

	// The players. With several, each has a number to pick it by.
	Honey { id: near; anchors.fill: players; visible: players.visible }
	Honey { id: whoLit; anchors.fill: players; visible: players.visible }
	Row {
		id: players
		x: root.big + 28; spacing: Theme.room.tight
		visible: root.some
		Repeater {
			model: Music.players
			Press {
				id: chip
				aloud: Music.nameOf(modelData)
				required property var modelData
				required property int index
				readonly property bool on: modelData === Music.player
				visible: index < 9
				width: inner.implicitWidth + 20; height: 32; radius: Theme.round.inner
				honey: near; rest: Theme.alpha(Theme.surface, root.several ? 0.6 : 0); lit: on && root.several ? "transparent" : Theme.hover
				Lies {
					of: whoLit
					on: chip.on && root.several
					colour: Theme.alpha(Theme.mix(Theme.surface, Music.tint, 0.3), 0.9)
					name: Music.nameOf(chip.modelData)
				}
				onPressed: Music.pick(modelData)
				Row {
					id: inner
					x: root.several ? 10 : 0; height: parent.height; spacing: 7
					AppIcon {
						width: 18; height: 18; anchors.verticalCenter: parent.verticalCenter
						app: chip.modelData.desktopEntry || chip.modelData.identity
						name: Music.nameOf(chip.modelData)
					}
					Label {
						height: parent.height; visible: chip.on || Music.players.length < 4
						text: Music.nameOf(chip.modelData)
						width: Math.min(implicitWidth, 130)
						color: chip.on ? Theme.text : Theme.soft
						font.weight: chip.on ? Font.Medium : Font.Normal
					}
					Symbol {
						height: parent.height; visible: root.several && chip.modelData.isPlaying
						text: "volume_up"
						size: 14
						color: Theme.soft
					}
					Label {
						height: parent.height; visible: root.several
						text: chip.index + 1
						font.pixelSize: Theme.type.note
						color: Theme.soft
					}
				}
			}
		}
	}

	// What is heard, as the surface of the liquid of the bar: it comes in in the middle and runs
	// outwards. The place in the song has a line of its own below.
	SongWater {
		objectName: "player"
		x: root.big + 28; y: 200; width: root.insideWidth - x; height: 44; radius: 16
		visible: root.some && Audio.ready
		endless: true; tone: Music.tint; film: "transparent"
		depth: 9; lift: 24; clear: 99; spot: width / 60; reach: width / 2
		// From the start: the ears are a process of their own (Hearing.qml), and mostly the bar's, which are still there.
		live: root.live && visible
	}

	// The position in the song. While dragged it follows the finger; the song follows
	// on release.
	Item {
		id: line
		y: 276; width: root.insideWidth; height: 24
		visible: root.some
		readonly property real shown: hand.held ? hand.share : Music.progress
		readonly property real seconds: shown * Music.length
		// Wider for times with hours.
		readonly property real side: Music.length >= 3600 || Music.position >= 3600 ? 72 : 52
		Label {
			visible: Music.placed; width: line.side; height: parent.height
			text: Music.clock(Music.length > 0 ? line.seconds : Music.position)
			color: Theme.soft
			font { pixelSize: Theme.type.small; features: ({ tnum: 1 }) }
		}
		Label {
			visible: Music.length > 0; x: parent.width - width; width: line.side
			height: parent.height
			horizontalAlignment: Text.AlignRight
			text: Music.placed ? "-" + Music.clock(Music.length - line.seconds) : Music.clock(Music.length)
			color: Theme.soft
			font { pixelSize: Theme.type.small; features: ({ tnum: 1 }) }
		}
		Label {
			visible: Music.length <= 0; x: parent.width - width; height: parent.height
			text: "Live"
			color: Theme.soft
			font.pixelSize: Theme.type.small
		}
		Item {
			id: rail; objectName: "seek"
			x: line.side + 4; width: parent.width - 2 * x; height: parent.height
			Rectangle {
				anchors.verticalCenter: parent.verticalCenter; width: parent.width
				height: thick.value; radius: height / 2
				color: Theme.alpha(Theme.text, 0.13)
			}
			Hero {
				anchors.verticalCenter: parent.verticalCenter; width: Math.max(height, knob.value)
				height: thick.value; radius: height / 2
				from: Music.tint
				to: Music.companion
				visible: Music.length > 0 && Music.placed
			}
			Rectangle {
				anchors.verticalCenter: parent.verticalCenter
				x: Math.max(0, Math.min(rail.width - width, knob.value - width / 2))
				width: thick.value * 2.2; height: width; radius: width / 2
				color: Music.companion
				visible: Music.seekable
			}
			Spring { id: thick; to: hand.held || hand.containsMouse && hand.can ? 8 : 6; feel: Water.drop; epsilon: 0.02 }
			// The tick of each second jumps; anything further flows, and once it flows it
			// flows to the end. So `enabled` has to be set before `to`.
			readonly property real aim: width * line.shown
			onAimChanged: {
				knob.enabled = !hand.held && (knob.moving || Math.abs(aim - knob.value) > width * 2.5 / Math.max(1, Music.length));
				knob.to = aim;
			}
			Spring { id: knob; feel: Water.flow; epsilon: 0.3 }
			MouseArea {
				id: hand
				anchors { fill: parent; margins: -4 }
				readonly property bool can: Music.seekable
				readonly property bool refuses: containsMouse && !can
				// Without a position or a length, the arrows and the wheel may still work.
				readonly property string why: !Music.winds ? "cannot seek in this" : !Music.placed ? "does not say where it is"
					: "does not say how long this is"
				onRefusesChanged: if (refuses) root.refuser = hand
				onCanChanged: if (!can) held = false
				hoverEnabled: true; preventStealing: can; cursorShape: can ? Qt.PointingHandCursor : Qt.ArrowCursor
				property bool held: false
				property real share: 0
				function at(x: real): real { return Math.max(0, Math.min(1, (x - 4) / rail.width)); }
				onPressed: e => { if (!can) { Sounds.play("no"); return; } share = at(e.x); held = true; }
				onPositionChanged: e => { if (held) share = at(e.x); }
				onReleased: { if (held) Music.seek(share * Music.length); held = false; }
				onCanceled: held = false
				// Five seconds a notch, as with the arrows.
				Notches { id: notches }
				onWheel: e => {
					if (held || !Music.winds) { e.accepted = held; return; }
					const by = notches.up(e);
					if (by) root.wind(by * 5);
				}
				// The song ended while dragging: the position belonged to that one.
				Connections { target: Music; function onSongChanged() { hand.held = false; } }
			}
		}
	}

	// Why the player cannot do what is under the pointer. `refuser` is that item, so that
	// the text is right at once when another player takes over.
	property var refuser: null
	readonly property string cannot: refuser?.refuses ? Music.name + " " + refuser.why : ""
	// The answer to a key, for a moment.
	property string answer: ""
	function say(what: string) { answer = what; hush.restart(); }
	Timer { id: hush; interval: 2200; onTriggered: root.answer = "" }
	Label {
		visible: root.some; y: 299; width: root.insideWidth; height: 16
		horizontalAlignment: Text.AlignHCenter
		text: root.answer || root.cannot
		color: Theme.soft
		font.pixelSize: Theme.type.small
	}

	// The controls.
	component Do: Press {
		id: it
		property string symbol: ""
		property string name: ""
		property bool can: true
		property bool on: false
		property bool main: false
		property string letter: ""
		aloud: name
		// Why it cannot, said after the player's name.
		property string why: ""
		readonly property bool refuses: !can && area.containsMouse
		onRefusesChanged: if (refuses) root.refuser = it
		signal done()
		onPressed: e => { if (e.button === Qt.LeftButton) { if (can) done(); else Sounds.play("no"); } }
		area.cursorShape: can ? Qt.PointingHandCursor : Qt.ArrowCursor
		width: main ? 58 : 42; height: width
		anchors.verticalCenter: parent.verticalCenter
		honey: told
		opacity: can ? 1 : 0.35
		rest: main ? Music.tint : "transparent"
		lit: !can ? "transparent" : main ? Qt.lighter(Music.tint, 1.06) : Theme.alpha(Theme.text, 0.09)
		Symbol {
			anchors.centerIn: parent
			text: it.symbol
			size: it.main ? 34 : 24
			color: it.main ? Theme.base : it.on ? Music.mark : Theme.text
			opacity: it.main || it.on || it.symbol.startsWith("skip") ? 1 : 0.72
		}
		Label { x: parent.width - 9; y: 2; text: it.letter; font.pixelSize: Theme.type.note; color: Theme.soft }
		Rectangle {
			visible: it.on; anchors.horizontalCenter: parent.horizontalCenter; y: parent.height - 7
			width: 4; height: 4; radius: 2
			color: Music.mark
		}
	}
	Item {
		y: 314; width: root.insideWidth; height: 64
		visible: root.some
		Honey { id: told; anchors.fill: parent }
		Row {
			anchors.centerIn: parent; height: parent.height; spacing: 10
			Do {
				symbol: "shuffle"
				letter: "S"
				why: "cannot shuffle"
				name: "Shuffle" + (on ? ", on" : "")
				can: (Music.player?.shuffleSupported && Music.player.canControl) ?? false
				on: Music.shuffled
				onDone: if (!Click.again("shuffle")) Music.shuffle()
				area.onDoubleClicked: { }
			}
			Do {
				symbol: "skip_previous"
				why: "has nothing before this"
				name: "The one before"
				can: Music.player?.canGoPrevious ?? false
				onDone: Music.previous()
			}
			Do {
				symbol: Music.playing ? "pause" : "play_arrow"
				main: true
				why: "cannot be paused from here"
				name: Music.playing ? "Pause" : "Play"
				can: Music.player?.canTogglePlaying ?? false
				onDone: if (!Click.again("play")) Music.toggle()
				area.onDoubleClicked: { }
			}
			Do {
				symbol: "skip_next"
				name: "The next one"
				why: "has nothing after this"
				can: Music.player?.canGoNext ?? false
				onDone: Music.next()
			}
			Do {
				symbol: Music.repeatsOne ? "repeat_one" : "repeat"
				letter: "R"
				why: "cannot repeat"
				name: Music.repeatsOne ? "Repeat this one" : "Repeat" + (on ? ", on" : "")
				can: (Music.player?.loopSupported && Music.player.canControl) ?? false
				on: Music.repeats
				onDone: Music.repeat()
			}
		}
		// The speaker in use. A press goes on to the mixer.
		Press {
			visible: Audio.ready && Stream.has("sound")
			anchors.verticalCenter: parent.verticalCenter
			width: Math.min(190, out.implicitWidth + 20); height: 34; radius: Theme.round.inner
			rest: Theme.alpha(Theme.surface, 0.7)
			aloud: "Where it plays: " + Audio.outputName
			onPressed: Desk.panel = "sound"
			Row {
				id: out
				x: 10; height: parent.height; spacing: 7
				Symbol { height: parent.height; text: Audio.outputSymbol; color: Theme.soft }
				Label { height: parent.height; width: Math.min(implicitWidth, 144); text: Audio.outputName; color: Theme.soft }
			}
		}
		Slide {
			id: loud
			anchors { right: parent.right; verticalCenter: parent.verticalCenter }
			visible: Music.ownVolume || Audio.ready
			width: 176; height: 34
			objectName: "volume"
			// Most players have their own volume. The computer's is behind the button on the left.
			of: Music.ownVolume ? "Only this player" : "Everything"
			aloud: Music.ownVolume ? "Volume of this player only" : "Volume of everything"
			symbol: Audio.symbolFor(Music.volume, Music.silent); value: Music.volume; stuff: "water"; dull: Music.silent
			onMoved: v => Music.setVolume(v)
			onTapped: if (!Click.again("player's volume")) Music.flip()
		}
	}

	// Nothing plays: the music players installed here, the most used first.
	readonly property var starters: DesktopEntries.applications.values.filter(
		d => !d.noDisplay && ["Music", "Player"].some(c => d.categories.includes(c))
		&& ["Audio", "AudioVideo"].some(c => d.categories.includes(c))
	)
		.sort((a, b) => Memory.used(b.id) - Memory.used(a.id) || a.name.localeCompare(b.name)).slice(0, 4)
	function begin(app: var) { if (app) { Memory.use(app.id); Desk.start(app.command, app.workingDirectory); } }
	Item {
		y: (root.insideHeight - root.big) / 2; width: root.insideWidth; height: root.big
		visible: !root.some
		Honey { id: first; anchors.fill: parent }
		Rectangle {
			width: root.big; height: root.big; radius: Theme.round.panel
			gradient: Gradient {
				GradientStop { position: 0; color: Theme.mix(Theme.raised, Theme.accent, 0.3) }
				GradientStop { position: 1; color: Theme.mix(Theme.raised, Theme.accent, 0.08) }
			}
			border { width: 1; color: Theme.alpha(Theme.text, 0.08) }
			// A record.
			Repeater {
				model: [184, 156, 128, 100]
				Rectangle {
					required property int modelData
					anchors.centerIn: parent; width: modelData; height: width; radius: width / 2
					color: Theme.alpha(Theme.base, 0.14)
					border { width: 1; color: Theme.alpha(Theme.text, 0.07) }
				}
			}
			Rectangle { anchors.centerIn: parent; width: 68; height: 68; radius: 34; color: Theme.accent }
			Symbol { anchors.centerIn: parent; text: "music_note"; size: 34; color: Theme.overAccent }
		}
		Column {
			x: root.big + 28; width: parent.width - x; anchors.verticalCenter: parent.verticalCenter; spacing: 8
			Title { width: parent.width; text: "Nothing is playing"; size: Theme.type.figure }
			Label {
				width: parent.width
				wrapMode: Text.Wrap
				lineHeight: 1.15
				text: "Start a song in any player, or a video in the browser. Its cover and controls show up here."
				color: Theme.soft
				font.pixelSize: Theme.type.lead
			}
			Item { width: 1; height: 6; visible: root.starters.length > 0 }
			Grid {
				columns: 2; spacing: Theme.room.gap
				Repeater {
					model: root.starters
					Press {
						id: app
						aloud: modelData.name
						required property var modelData
						required property int index
						width: 190; height: 48; radius: Theme.round.card; honey: first; rest: Theme.alpha(Theme.surface, 0.85)
						border { width: 1; color: Theme.alpha(Theme.text, 0.06) }
						onPressed: root.begin(modelData)
						AppIcon {
							x: 12; width: 26; height: 26
							anchors.verticalCenter: parent.verticalCenter
							app: app.modelData.id
							icon: app.modelData.icon
							name: app.modelData.name
						}
						Label { x: 48; width: 116; height: parent.height; text: app.modelData.name; font.weight: Font.Medium }
						Label {
							x: parent.width - 20; height: parent.height
							text: app.index + 1
							color: Theme.soft
							font.pixelSize: Theme.type.note
						}
					}
				}
			}
		}
	}
}
