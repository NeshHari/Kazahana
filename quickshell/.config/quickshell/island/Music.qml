pragma Singleton

import Quickshell
import Quickshell.Io
import Quickshell.Services.Mpris
import QtQuick
import qs.seseragi
import "songs.mjs" as Songs
import "hues.mjs" as Hues
import "shelf.mjs" as Said
import "door/place.mjs" as Place

// The player to show: the one picked, else the one that plays, else the last that did.
// Its cover, the colours of the cover, and the position in the song.
Singleton {
	id: root

	// playerctld only mirrors another player.
	readonly property var players: Mpris.players.values.filter(p => !p.dbusName.endsWith(".playerctld"))
	property MprisPlayer last: null
	property MprisPlayer picked: null
	readonly property MprisPlayer playing: {
		if (picked && players.includes(picked)) return plays(picked) ? picked : null;
		return players.find(p => plays(p) && p === last) ?? players.find(p => plays(p)) ?? null;
	}
	readonly property MprisPlayer player: picked && players.includes(picked) ? picked
		: playing ?? (players.includes(last) ? last : players[0] ?? null)
	// Title, artist and album, tidied by songs.mjs: a browser gives the title of the page.
	readonly property string link: player?.metadata["xesam:url"]?.toString() ?? ""
	readonly property var told: Songs.told({
		bus: player?.dbusName, url: link, title: player?.trackTitle, artist: player?.trackArtist, album: player?.trackAlbum
	})
	readonly property string title: told.title
	readonly property string artist: told.artist
	readonly property string album: told.album
	// Only a local file or one that fetch() has kept: an Image would fetch any other address itself.
	readonly property string own: afar.test(address) ? kept[Qt.md5(address)] ?? "" : address.startsWith("file:") ? address : ""
	// A song without a cover gets the wallpaper and its colours, but not while its own cover is still on the way.
	readonly property string art: own || (player && title && !(afar.test(address) && kept[Qt.md5(address)] === undefined) ? wall : "")
	// Its small copy: reading the large one takes a second, and after a change of theme the old one stood there as long.
	// Living.small does the same, but would wake Yutori and all it watches in Uneri too, which is a program of its own.
	readonly property string scaled: Place.small(paper.shown)
	readonly property string wall: scaled ? Qt.resolvedUrl(scaled) : paper.shown ? Said.uri(paper.shown) : ""
	Watched { id: paper; property string shown: ""; path: Memory.cache + "/wallpaper/current"; onLoaded: shown = text().trim() }
	readonly property string name: player ? nameOf(player) : ""
	// Changes with the song, but not when more is known about the same one.
	readonly property string song: player ? [player.dbusName, title, artist, album].join("\n") : ""

	Instantiator {
		model: Mpris.players
		Connections {
			required property var modelData
			target: modelData
			Component.onCompleted: if (modelData.isPlaying && !root.last?.isPlaying) root.last = modelData
			function onIsPlayingChanged() {
				if (!modelData.isPlaying) return;
				root.last = modelData;
				// Another player started, so it takes over from the picked one.
				if (root.picked && root.picked !== modelData) root.picked = null;
			}
		}
	}
	function nameOf(p: MprisPlayer): string { return p.identity || Programs.of(p.desktopEntry)?.name || p.desktopEntry; }
	// Holds until another one starts, or until release().
	function pick(p: MprisPlayer) {
		if (!p || p === player) return;
		way = Math.sign(players.indexOf(p) - players.indexOf(player)); wayAt = Date.now();
		last = p; picked = p;
	}
	function release() { picked = null; }

	// The side the next song comes from: 1 is the right, -1 the left, after previous().
	property int way: 1
	property double wayAt: 0
	function from(): int { const w = Date.now() - wayAt < 3000 ? way : 1; wayAt = 0; return w; }
	function next() { const p = player; if (p?.canGoNext) { way = 1; wayAt = Date.now(); jump(p, () => p.next()); } }
	function previous() { const p = player; if (p?.canGoPrevious) { way = -1; wayAt = Date.now(); jump(p, () => p.previous()); } }
	function toggle() {
		const p = player;
		if (!p?.canTogglePlaying) return;
		const on = !plays(p);
		last = p; turned = { player: p, on: on }; believed.restart();
		// Pressed again on the way down: it plays still, and only comes up again.
		quieten(p, on ? 0 : 180, on ? 30 : 250, 250, () => {
			if (!(turned?.player === p && turned.on !== on) && p.isPlaying !== on) p.togglePlaying();
		});
	}

	// What a press does is seen at once but heard softly: the player goes quiet, is told, and comes up again.
	// "watari fade" does that to its stream without touching a volume (watari/src/fade.rs), and brings it back by
	// itself should the island go. If it cannot, or does not answer in time, the player is told all the same.
	property var turned: null
	function plays(p: MprisPlayer): bool { return turned?.player === p ? turned.on : p.isPlaying; }
	Timer { id: believed; interval: 1200; onTriggered: root.turned = null }
	// An arrow is held down: it stays quiet until that is let go.
	property bool held: false
	onHeldChanged: if (!held && low) { settle.interval = 80; settle.restart(); }
	readonly property var orders: []
	property bool low: false
	property double jumped: 0
	function jump(p: MprisPlayer, what) {
		if (!p.isPlaying && !low) { what(); return; }
		// The wheel gives one jump after another, and is not held.
		const again = Date.now() - jumped < 400;
		jumped = Date.now();
		quieten(p, 90, again ? 180 : 80, 200, what);
	}
	function quieten(p: MprisPlayer, down: int, rest: int, up: int, what) {
		orders.push(what); settle.rest = rest; settle.up = up;
		if (low) { fader.write("stay\n"); tell(); return; }
		if (!fader.running) fader.running = true;
		fader.write("down " + down + " " + [p.dbusName, p.identity, p.desktopEntry].join("\t").replace(/\n/g, " ") + "\n");
		// Not begun anew by each repeat of a key: without an answer it would never be told.
		if (!late.running) { late.interval = down + 250; late.start(); }
	}
	function tell() {
		late.stop(); low = true;
		// A release that was never heard of must not keep it quiet, nor a player that has gone and fails below.
		settle.interval = held ? 700 : settle.rest; settle.restart();
		for (const what of orders.splice(0)) what();
	}
	Timer { id: late; onTriggered: root.tell() }
	Timer {
		id: settle
		property int rest: 80
		property int up: 200
		onTriggered: { root.low = false; if (fader.running) fader.write("up " + up + "\n"); }
	}
	Process {
		id: fader
		command: ["watari", "fade"]
		stdinEnabled: true
		stdout: SplitParser { onRead: line => { if (line === "low" && root.orders.length) root.tell(); } }
		onExited: code => { if (root.orders.length) root.tell(); if (code !== 0) mend.running = true; }
	}
	// Once there is a player: the island before this one may have been killed together with its fade.
	readonly property bool some: players.length > 0
	onSomeChanged: if (some && !mend.done) mend.running = true
	Process { id: mend; property bool done: false; command: ["watari", "fade", "mend"]; onStarted: done = true }
	function shuffle() { if (player?.canControl && player.shuffleSupported) player.shuffle = !player.shuffle; }
	// Off, the whole list, this song.
	function repeat() {
		if (!player?.canControl || !player.loopSupported) return;
		const s = player.loopState;
		player.loopState = s === MprisLoopState.None ? MprisLoopState.Playlist : s === MprisLoopState.Playlist ? MprisLoopState.Track
			: MprisLoopState.None;
	}
	readonly property bool shuffled: (player?.shuffleSupported && player.shuffle) ?? false
	readonly property bool repeats: (player?.loopSupported && player.loopState !== MprisLoopState.None) ?? false
	readonly property bool repeatsOne: (player?.loopSupported && player.loopState === MprisLoopState.Track) ?? false

	// The player's own volume, or the computer's if it has none.
	readonly property bool ownVolume: (player?.volumeSupported && player.canControl) ?? false
	readonly property real volume: ownVolume ? player.volume : Audio.volume
	function setVolume(v: real) {
		if (!ownVolume) { Audio.set(v); return; }
		if (!hand.running && volume > 0.005) heard[player.dbusName] = volume;
		hand.restart();
		player.volume = Math.max(0, Math.min(1, v));
	}
	// Mutes, and brings back the volume from before. MPRIS has no "muted", only 0.
	readonly property bool silent: ownVolume ? volume <= 0.005 : Audio.muted
	function flip() {
		if (!ownVolume) { Audio.toggle(); return; }
		if (volume > 0.005) { heard[player.dbusName] = volume; player.volume = 0; }
		else player.volume = heard[player.dbusName] ?? 0.5;
	}
	readonly property var heard: ({})
	Timer { id: hand; interval: 600 }

	// The position. Asked once a second, on the second, and only while a widget shows it:
	// watch(true) when it comes into sight, watch(false) when it goes.
	readonly property real length: player?.lengthSupported ? player.length : 0
	readonly property bool seekable: (player?.canSeek && player.positionSupported && length > 0) ?? false
	// Some players can seek but do not give the position or the length.
	readonly property bool winds: player?.canSeek ?? false
	readonly property bool placed: player?.positionSupported ?? false
	property real position: 0
	readonly property real progress: length > 0 ? Math.max(0, Math.min(1, position / length)) : 0
	property int watchers: 0
	function watch(on: bool) { watchers += on ? 1 : -1; look(); }
	function look() {
		let at = player?.positionSupported ? player.position : 0;
		// After a seek, a slow player still gives the old position for a moment.
		const gone = (Date.now() - soughtAt) / 1000, goal = sought + (playing ? gone : 0);
		if (gone < 1.5 && Math.abs(at - goal) > 2) at = goal;
		position = Math.max(0, length > 0 ? Math.min(length, at) : at);
		tick.interval = 1010 - (position % 1) * 1000;
	}
	function seek(to: real) {
		if (!seekable) return;
		const at = Math.max(0, Math.min(length - 0.5, to));
		sought = at; soughtAt = Date.now(); answered.restart();
		const p = player, was = song;
		jump(p, () => { if (song === was) p.position = at; });
		position = at;
	}
	// By so many seconds from the position now, not the one last asked for. Pressed again
	// before the player has answered, it goes on from the position it was sent to.
	function wind(by: real) {
		if (!winds) return;
		look();
		if (seekable) { seek(position + by); return; }
		if (placed) { sought = position = Math.max(0, position + by); soughtAt = Date.now(); answered.restart(); }
		const p = player;
		jump(p, () => p.seek(by));
	}
	property real sought: 0
	property double soughtAt: 0
	Timer { id: answered; interval: 1550; onTriggered: root.look() }
	onSongChanged: { soughtAt = 0; Qt.callLater(look); }
	Connections {
		target: root.player
		function onPositionChanged() { root.look(); }
		function onIsPlayingChanged() {
			// Its answer to an earlier press may come after the last one, which then found the old state.
			if (root.turned?.player === root.player) {
				if (root.turned.on === root.player.isPlaying) root.turned = null;
				else if (!root.orders.length) root.player.togglePlaying();
			}
			root.look();
		}
	}
	Timer { id: tick; running: root.watchers > 0 && root.playing !== null; repeat: true; interval: 1000; onTriggered: root.look() }
	// 3:07, or 1:02:45
	function clock(seconds: real): string {
		const s = Math.max(0, Math.floor(seconds + 0.001)), h = Math.floor(s / 3600), two = n => String(n).padStart(2, "0");
		return h ? h + ":" + two(Math.floor(s / 60) % 60) + ":" + two(s % 60) : Math.floor(s / 60) + ":" + two(s % 60);
	}

	// A cover from the web, or sent along as a data: address, is kept in a file: it is fetched
	// once, its colours can be read, and it is there at once the next time. The last forty stay,
	// in a folder only the user can read. Addresses on the local network are never fetched
	// (watari/src/cover.rs). The island and Uneri may fetch the same cover at the same moment, so
	// each writes its own temporary file first.
	readonly property var afar: /^(https?|data):/i
	readonly property string address: Songs.cover(player?.trackArtUrl, link)
	property var kept: ({})
	onAddressChanged: fetch()
	function fetch() {
		if (!afar.test(address) || kept[Qt.md5(address)] || getting.running) return;
		const sent = /^data:/i.test(address);
		// The same limit as for one from the web.
		if (address.length > 16500000) return;
		getting.of = address;
		getting.file = Memory.cache + "/xw/covers/" + Qt.md5(address);
		getting.command = [
			"sh", "-c",
			'umask 077; mkdir -p "$1" && chmod 700 "$1" && { [ -s "$2" ] || { p=$2.$$.part; if [ "$3" ]; then watari cover "$3" "$p"; else base64 -d >"$p"; fi && [ -s "$p" ] && mv "$p" "$2" || { rm -f -- "$p"; false; }; }; } && touch "$2" && cd "$1" && ls -t | tail -n +41 | while read -r f; do rm -f -- "$f"; done',
			"sh", Memory.cache + "/xw/covers", getting.file, sent ? "" : address
		];
		getting.stdinEnabled = sent;
		getting.running = true;
		if (sent) { getting.write(address.slice(address.indexOf(",") + 1)); getting.stdinEnabled = false; }
	}
	Process {
		id: getting
		property string of: ""
		property string file: ""
		onExited: code => {
			root.kept = Songs.known(root.kept, Qt.md5(of), code === 0 ? Said.uri(file) : "");
			if (root.address !== of) root.fetch();
		}
	}

	// The song's colours, from its cover (hues.mjs): `tint` leads, `companion` goes with it in one
	// shape, `tint2` is the cover's other light, and `mark` is for words and signs. Theme.base is
	// read on all of them. While a cover is on its way, the last song's stay.
	property var seen: []
	readonly property bool hued: seen.length > 0
	// The cover has a colour of its own.
	readonly property bool vivid: lights?.grey === false
	readonly property var lights: Hues.hues(
		seen,
		{
			day: Theme.lightTheme, ground: Theme.papers[0], text: Qt.color(Theme.roles.text ?? Theme.text),
			soft: Qt.color(Theme.roles.soft ?? Theme.soft)
		}
	)
	function lit(c: var, plain: color): color { return c ? Qt.rgba(c.r, c.g, c.b, 1) : plain; }
	readonly property color tint: first.value
	readonly property color tint2: second.value
	readonly property color companion: third.value
	readonly property color mark: Theme.readable(tint, 5.2)
	// They flow from song to song without passing through grey. Under the curtain of a new theme
	// they are there at once, as the theme's own are.
	Tint { id: first; enabled: !Theme.covered; to: root.lit(root.lights?.lead, Theme.goal); feel: Water.calm }
	Tint { id: second; enabled: !Theme.covered; to: root.lit(root.lights?.other, Theme.goal); feel: Water.calm }
	Tint { id: third; enabled: !Theme.covered; to: root.lit(root.lights?.companion, Theme.beside); feel: Water.calm }
	// No song any more, or a picture without colours to read.
	Timer { interval: 3000; running: root.hued && !eye.colors.length; onTriggered: root.seen = [] }
	ColorQuantizer {
		id: eye
		source: /^(file:|\/|qrc:)/.test(root.art) ? root.art : ""
		depth: 3
		rescaleSize: 64
		onColorsChanged: if (colors.length) root.seen = Array.from(colors)
	}
}
