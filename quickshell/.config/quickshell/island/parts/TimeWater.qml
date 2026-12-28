import QtQuick
import qs
import qs.seseragi
import qs.seseragi.effects

// Time, or what is done of a day, as water in a round glass (seseragi/effects/Bowl.qml), in the
// island's colours and as calm as the machine needs it. Ringlet, Ring and FocusRing are made of it.
//
//     TimeWater { anchors.fill: parent; kind: "clock"; value: left / total; on: runs; live: root.live }
Bowl {
	id: root
	// It may move all the time it runs, for as long as somebody looks.
	property bool live: false
	// Its colour, before it is made to stand out from `ground`, and the one it has far below.
	property color tone: Theme.accent
	property color under: tone
	property color ground: Theme.surface
	readonly property color own: Theme.readable(tone, 3.1, [ground])
	color: own
	deep: Theme.readable(under === tone ? Theme.mix(own, Theme.lightTheme ? Theme.text : Theme.base, 0.12) : under, 3.1, [ground])
	shine: Theme.mix(own, Theme.lightTheme ? Theme.base : Theme.text, Theme.lightTheme ? 0.2 : 0.55)
	film: Theme.alpha(Theme.text, Theme.lightTheme ? 0.1 : 0.09)
	dots: Dots.of(root)
	// A machine that cannot keep up, or has hardly any battery left, gets one that lies still, and
	// so does a screen nobody sees.
	still: Yutori.level > 0 || Living.lowPower || Idle.away || Idle.dark
	seen: live && Yutori.machine?.work !== "none"
	rate: Yutori.machine?.power === "battery" ? 12 : 20
}
