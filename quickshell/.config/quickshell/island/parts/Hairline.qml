import QtQuick
import qs

// A thin line, rounded to whole pixels of the screen, so that all lines are equally thick and
// none falls between two pixels. Give it a length and a place.
//   Hairline { y: 46; width: parent.width; color: Theme.alpha(Theme.text, 0.08) }
Rectangle {
	id: root
	property real thick: 1
	readonly property real dots: Dots.of(root)
	implicitWidth: Math.max(1, Math.round(thick * dots)) / dots
	implicitHeight: implicitWidth
}
