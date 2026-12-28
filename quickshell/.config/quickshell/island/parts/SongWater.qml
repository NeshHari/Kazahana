import QtQuick
import qs
import qs.seseragi
import qs.seseragi.effects

// The song as a thick liquid: as far as it lies the song has come, and its surface is the sound
// that is heard. One is in the bar (bar/Side.qml). It listens only while `live`.
//
//     SongWater { anchors.fill: parent; radius: 17; value: Activities.part; pace: Activities.pace; live: true }
Brim {
	id: root
	// It is on the screen, and nothing lies over it.
	property bool live: false
	// Its colour, before it is made to stand out from `ground`.
	property color tone: Theme.accent
	property color ground: Theme.base
	readonly property color own: Theme.readable(tone, 3, [ground])
	color: own
	deep: Theme.mix(own, Theme.lightTheme ? Theme.text : Theme.base, Theme.lightTheme ? 0.16 : 0.28)
	shine: Theme.mix(own, Theme.lightTheme ? Theme.base : Theme.text, Theme.lightTheme ? 0.34 : 0.5)
	film: Theme.alpha(Theme.text, 0.15)
	dots: Dots.of(root)
	// A machine that cannot keep up, or has hardly any battery left, gets one that lies still.
	still: Yutori.level > 0 || Living.lowPower
	// On battery 20 pictures a second do.
	every: Yutori.machine?.power === "battery" ? 3 : 2
	endless: Music.length <= 0

	// Nor behind the lock, in the dark, or while the processors have too much to do.
	readonly property bool listens: live && !still && !Water.reduced && !Idle.away && !Idle.dark && Yutori.machine?.work !== "none"
		&& Music.playing !== null
	property bool told: false
	function mind() { if (listens === told) return; told = listens; Hearing.listen(listens); if (!listens) hush(); }
	onListensChanged: mind()
	Component.onCompleted: { Hearing.brims = [...Hearing.brims, root]; mind(); }
	Component.onDestruction: { Hearing.brims = Hearing.brims.filter(b => b !== root); if (told) Hearing.listen(false); }
	Connections {
		target: Hearing
		enabled: root.told
		function onHeard(line: string) { root.hear(line); }
		function onHushed() { root.hush(); }
	}
	Connections { target: Music; function onSongChanged() { if (Music.song) root.pour(); } }
}
