import QtQuick
import qs
import qs.seseragi.effects

// How much there is of something, as a liquid in its bar (seseragi/effects/Kasa.qml), in the
// desktop's colours. `stuff` says how it behaves; the bar itself, its ground, is the parent's. The
// hero of a view runs from `tone` to `far`, as in Hero.qml.
//
//     Fill { anchors.fill: parent; radius: height / 2; value: Audio.volume; stuff: "water"; tone: Theme.accent }
Kasa {
	id: root
	property color tone: Theme.accent
	property color ground: Theme.surface
	property color far: tone
	color: tone
	to: far
	// The line on its edge is what is told from the ground at 3:1, however calm the filling is.
	shine: Theme.readable(Theme.mix(far, Theme.text, 0.3), 3, [ground])
	// Light is light by day too, when the line has to be dark.
	gleam: Theme.alpha(Theme.lightTheme ? Theme.surface : Theme.text, Theme.lightTheme ? 0.85 : 0.42)
	dots: Dots.of(root)
	// As for the song (SongWater.qml): no waves on a machine that is behind or nearly empty, nor where nobody sees them.
	still: Yutori.level > 0 || Living.lowPower || Idle.away || Idle.dark
}
