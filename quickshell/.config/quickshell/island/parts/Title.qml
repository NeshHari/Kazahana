import QtQuick
import qs

// The name of something, in the theme's display face. 16 is a card's, 22 a
// widget's; smaller than that is a Label.
//   Title { size: Theme.type.title; text: "Kyoto" }
Text {
	property int size: Theme.type.head
	// See Label.
	text: " "
	color: Theme.text
	font {
		family: Theme.display
		pixelSize: Math.round(size * Theme.grow)
		weight: Theme.displayWeight
		variableAxes: Theme.axes
		letterSpacing: size * Theme.grow * Theme.displaySpacing
	}
	elide: Text.ElideRight
	textFormat: Text.PlainText
	verticalAlignment: Text.AlignVCenter
}
