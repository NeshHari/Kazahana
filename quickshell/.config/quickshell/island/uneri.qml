//@ pragma UseQApplication
//@ pragma AppId uneri
//@ pragma Env QT_QUICK_CONTROLS_STYLE=Basic
// Uneri, a visualiser: what you hear as a thick liquid ring in the theme's colours, with those of the song's cover where it is loud. It is a
// program with a window like any other, so it can be tiled, made fullscreen and taken to
// another desktop by Watari. Run by ~/scripts/uneri.sh.
//
// `watari hear` measures the loudness of each band; Seseragi's Uneri draws the ring.
// Nothing is drawn in silence.

import Quickshell
import Quickshell.Io
import Quickshell.Services.Mpris
import Quickshell.Services.Pipewire
import QtQuick
import qs
import qs.parts
import qs.seseragi
import qs.seseragi.effects
import "shelf.mjs" as Said

ShellRoot {
	id: root
	Connections {
		target: Quickshell
		function onReloadCompleted() { Quickshell.inhibitReloadPopup(); }
	}
	// For the checks: its state, and a line as if from Watari, with spaces for the commas.
	IpcHandler {
		target: "uneri"
		function state(): string {
			return JSON.stringify({
				ground: String(Theme.base), first: win.first, moving: uneri.moving, sounds: uneri.sounds, frames: win.frames, accent: String(Theme.accent), ring: String(uneri.color),
				crest: String(uneri.crest), title: name.text, artist: by.text, began: all.began, tells: tells.value, cover: Music.own,
				wall: wall.visible ? wall.source.toString() : "", lost: wall.lost, hears: Hearing.hears, hyper: Desk.hyper
			});
		}
		function hear(line: string): void { uneri.hear("[" + line.replace(/ /g, ",") + "]"); }
	}
	Component.onCompleted: Water.speed = Number(Quickshell.env("ISLAND_MOTION_SPEED") || 1)

	FloatingWindow {
		id: win
		title: Music.title ? Music.title + " – Uneri" : "Uneri"
		implicitWidth: 900; implicitHeight: 720
		minimumSize: Qt.size(260, 260)
		color: Theme.base
		onClosed: Qt.quit()
		property int frames: 0
		// The ground of its first frame, for the checks.
		property string first: ""
		Connections { target: all.Window.window; function onFrameSwapped() { if (!win.first) win.first = String(Theme.base); win.frames++; } }

		// UNERI_EAR=off: the checks send the loudness themselves.
		readonly property bool listens: visible && Quickshell.env("UNERI_EAR") !== "off"
			&& playing.some(l => l.state === PwLinkState.Active)
		// The programs that play, without the desktop's own drops. One that is paused is linked but not active.
		readonly property var playing: Pipewire.linkGroups.values.filter(
			l => l.source?.isStream && l.source.name !== "suikin" && l.target?.isSink
		)
		PwObjectTracker { objects: win.playing }
		onListensChanged: Hearing.listen(listens)
		Connections {
			target: Hearing
			function onHeard(line: string) { uneri.hear(line); }
			function onHushed() { uneri.hear("[0,0,0" + ",0".repeat(32) + "]"); }
		}

		Item {
			id: all
			anchors.fill: parent
			focus: true
			// Without a cover, or with a grey one, the ring is the accent's, and runs to the two theme colours nearest to the accent's hue, one on each side.
			readonly property var beside: {
				const hue = c => Qt.color(c).hslHue, own = hue(Theme.goal), way = c => {
					const d = hue(c) - own;
					return d > 0.5 ? d - 1 : d < -0.5 ? d + 1 : d;
				};
				const sides = Theme.accents.filter(
					c => Math.abs(way(c)) > 0.02 && Math.abs(way(c)) < 0.2
				).sort((a, b) => Math.abs(way(a)) - Math.abs(way(b)));
				const warm = sides.find(c => way(c) < 0) ?? Theme.goal;
				// Not green beside yellow: gold with green in it looks like brass. Yellow gets the warm one twice.
				return [warm, own > 0.09 && own < 0.2 ? warm : sides.find(c => way(c) > 0) ?? Theme.goal];
			}
			readonly property bool wide: width > 860 && height > 620
			// The title stands under the ring if the window is high enough.
			readonly property bool written: height > 420
			readonly property real room: written ? (wide ? 116 : 92) * tells.value : 0
			// It is there to be looked at: what the song is called stands under it for a moment, with a new one or when
			// somebody is at the keys or the pointer, and then all of the window is the ring's.
			property bool telling: true
			function tell() { telling = true; told_.restart(); }
			Timer { id: told_; interval: 4500; running: true; onTriggered: all.telling = false }
			Spring { id: tells; to: all.telling || all.still ? 1 : 0; value: 1; feel: Water.calm; epsilon: 0.002 }
			// A window that grows or moves under a pointer at rest has not been asked anything.
			property point hand: Qt.point(-1, -1)
			onWidthChanged: grown.restart()
			onHeightChanged: grown.restart()
			Timer { id: grown; interval: 900 }
			HoverHandler {
				onPointChanged: {
					const p = point.position, was = all.hand;
					if (!hovered || Math.abs(p.x - was.x) + Math.abs(p.y - was.y) < 2) return;
					all.hand = Qt.point(p.x, p.y);
					if (was.x >= 0 && !grown.running) all.tell();
				}
			}

			Uneri {
				id: uneri
				anchors.fill: parent
				radius: Math.min(all.width, all.height - all.room) * (0.305 - 0.03 * tells.value)
				middle: Qt.point(all.width / 2, (all.height - all.room) / 2)
				// With a cover its body is a calm tone between the song's and the theme's, and the full
				// colours come up in the loud notes and the drops.
				Tint {
					id: body
					enabled: !Theme.covered
					to: Music.vivid ? Theme.mix(Music.lit(Music.lights.crest, Theme.goal), Theme.soft, Theme.lightTheme ? 0.25 : 0.5)
						: Theme.goal
					feel: Water.calm
				}
				Tint {
					id: crest
					enabled: !Theme.covered
					to: Music.vivid ? Music.lit(Music.lights.crest, Theme.goal) : Theme.goal
					feel: Water.calm
				}
				Tint {
					id: spray
					enabled: !Theme.covered
					to: Music.vivid ? Music.lit(Music.lights.spray, Theme.goal) : all.beside[1]
					feel: Water.calm
				}
				color: body.value; crest: crest.value; spray: spray.value
				Tint {
					id: warm
					enabled: !Theme.covered
					to: Music.vivid ? Theme.mix(Music.lit(Music.lights.warm, Theme.goal), Theme.soft, Theme.lightTheme ? 0.2 : 0.4)
						: all.beside[0]
					feel: Water.calm
				}
				Tint { id: cool; enabled: !Theme.covered; to: Music.vivid ? body.to : all.beside[1]; feel: Water.calm }
				warm: warm.value; cool: cool.value
				ground: Theme.base; ink: Theme.text; light: Theme.lightTheme
				dots: Dots.of(all)
			}
			// The wallpaper, for a song without a cover and for no song. The cover fades in over it.
			Cover {
				id: wall
				anchors.fill: cover
				radius: cover.radius; scale: cover.scale; most: cover.most
				visible: !cover.covers
				// How often it was there and went, for the checks: never.
				property int lost: 0
				onCoversChanged: if (!covers && source.toString() !== "") lost++
				// The note stands only for a wallpaper that cannot be shown, not for one that is on its way.
				symbol: file.none || failed ? "music_note" : ""
				source: file.shown ? Said.uri(file.shown) : ""
				Watched {
					id: file
					property string shown: ""
					path: Memory.cache + "/wallpaper/current"
					property bool none: false
					onLoaded: { shown = text().trim(); none = shown === ""; }
					onLoadFailed: none = true
				}
			}
			Cover {
				id: cover
				color: "transparent"; symbol: ""
				readonly property real across: Math.round(uneri.radius * 1.5)
				x: Math.round(uneri.middle.x - across / 2); y: Math.round(uneri.middle.y - across / 2)
				width: across; height: across; radius: across / 2
				// The ring grows when the title goes. In steps, as the window may grow too.
				most: Math.max(256, Math.ceil(Math.min(all.width, all.height) * 0.305 * 1.5 / 256) * 256)
				source: Music.own
				scale: 1 + uneri.give + 0.028 * uneri.bass
			}

			Column {
				visible: all.written
				anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: all.wide ? 40 : 28 }
				width: Math.min(parent.width - 48, 720)
				spacing: 4
				opacity: turn.value * tells.value
				Title {
					id: name; width: parent.width
					horizontalAlignment: Text.AlignHCenter
					size: all.wide ? Theme.type.figure : Theme.type.title
				}
				Label {
					id: by; width: parent.width
					horizontalAlignment: Text.AlignHCenter
					font.pixelSize: all.wide ? Theme.type.lead : Theme.type.body
					color: Theme.soft
				}
			}
			// It counts as still once there has been no sound for a while: a song may pause, or fade before the next.
			readonly property bool sounds: uneri.sounds > 0.5
			property bool still: true
			onSoundsChanged: if (sounds) { hush.stop(); still = false; } else hush.restart()
			Timer { id: hush; interval: 7000; onTriggered: all.still = true }
			// Not every program says what it plays: then there are no words, only the ring.
			readonly property string words: !known ? ""
				: (
					Music.title ? [Music.title, Music.artist] : !still ? ["", ""] : ["Nothing is playing", "Play something, in any program"]
				).join("\n")
			// What is on show. New words come once the last ones have faded out.
			property string shown: ""
			// The first words it showed, for the checks.
			property string began: ""
			function say() { shown = words; tell(); if (!began) began = words; [name.text, by.text] = words.split("\n"); }
			// The players arrive one by one, a while after the window. Until all those on the bus are
			// there it shows no words, or it would claim that nothing is playing.
			property int players: -1
			property bool known: false
			readonly property bool told: players >= 0 && Mpris.players.values.length >= players
			onToldChanged: if (told) known = true
			onWordsChanged: if (!shown) say()
			Process {
				running: true
				command: ["busctl", "--user", "call", "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListNames"]
				stdout: StdioCollector { id: names }
				onExited: all.players = names.text.split('"org.mpris.MediaPlayer2.').length - 1
			}
			// A player that never answers is not waited for longer than this.
			Timer { interval: 4000; running: !all.known; onTriggered: all.known = true }
			Spring {
				id: turn
				to: all.shown && all.words === all.shown ? 1 : 0
				feel: Water.still
				epsilon: 0.004
				onSettled: if (all.words !== all.shown) all.say()
			}

			Keys.onPressed: event => {
				switch (event.key) {
				case Qt.Key_Space: if (!event.isAutoRepeat) Music.toggle(); break;
				case Qt.Key_N: case Qt.Key_Right: Music.next(); break;
				case Qt.Key_P: case Qt.Key_Left: Music.previous(); break;
				case Qt.Key_Q: case Qt.Key_Escape: Qt.quit(); break;
				default: return; // The desktop's own keys pass by here too, and are no question about the song.
				}
				tell();
				event.accepted = true;
			}
		}
	}
}
