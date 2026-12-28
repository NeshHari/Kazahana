import QtQuick
import qs

// A number that is the point of the thing: the time, a temperature. All its
// digits are one width, so it does not shift about as it changes.
//   Figure { size: Theme.type.hero; text: "12:30" }
Text {
	property int size: Theme.type.figure
	// It does not change while it is looked at (the time, the degrees): set in the clock's font, whose
	// digits may differ in width.
	property bool still: false
	// See Label.
	text: " "
	color: Theme.text
	font {
		family: still ? Theme.clock : visible ? Theme.figures : Theme.unseen.figures
		pixelSize: Math.round(size * (visible ? Theme : Theme.unseen).figureGrow)
		weight: still ? Theme.clockWeight : Theme.figureWeight
		features: ({ tnum: 1, lnum: 1 })
		variableAxes: still ? Theme.clockAxes : Theme.figureAxes
	}
	textFormat: Text.PlainText
	verticalAlignment: Text.AlignVCenter
}
