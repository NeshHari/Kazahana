import QtQuick
import qs
import qs.seseragi.effects

// The hero of a view, the one thing in it that shines: it runs from the accent to its companion,
// with a soft glow below. One to a view; whatever else is on is filled with Theme.quiet.
//
//     Hero { width: 200; height: 6; radius: 3 }
//
// `on: false` leaves it plain, in `rest`. The song's place has the song's colours for `from` and `to`.
Rectangle {
	id: root
	property bool on: true
	property color rest: Theme.quiet
	property color from: Theme.accent
	property color to: Theme.companion
	property real glow: Theme.glow
	property real reach: 9
	color: rest
	gradient: on ? run : null
	Gradient {
		id: run
		orientation: Gradient.Horizontal
		GradientStop { position: 0; color: root.from }
		GradientStop { position: 1; color: root.to }
	}
	Glow {
		z: -1
		of: root
		radius: root.radius
		color: Theme.mix(root.from, root.to, 0.5)
		on: root.on
		strength: root.glow
		size: root.reach
	}
}
