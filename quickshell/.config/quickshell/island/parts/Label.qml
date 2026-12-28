import QtQuick
import qs

// Everything that is read and is neither a name (Title) nor a number that is the
// point (Figure). Theme.type.body unless told otherwise.
Text {
	// Qt has a text that was never given a word follow every step of whatever it lies in, and with it all that lies there
	// too. So each has one until it gets its own.
	text: " "
	color: Theme.text
	font.family: visible ? Theme.font : Theme.unseen.font
	font.pixelSize: Theme.type.body
	font.weight: Theme.fontWeight
	font.variableAxes: Theme.fontAxes
	font.letterSpacing: Theme.fontSpacing
	// Such as Inter's l with a tail and I with bars, which keep l, I and 1 apart.
	font.features: Theme.features
	elide: Text.ElideRight
	textFormat: Text.PlainText
	verticalAlignment: Text.AlignVCenter
}
