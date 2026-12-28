import QtQuick
import qs
import qs.parts
import qs.seseragi

// A row of the clipboard list: what was copied, in one or two lines.
Item {
	id: root
	property var row: null
	property bool on: false
	// Ctrl D was pressed once; a second press forgets this row.
	property bool leaving: false
	readonly property real textX: 12 + 36 + 13
	height: 56

	Token {
		visible: !root.leaving
		x: 12; anchors.verticalCenter: parent.verticalCenter; width: 36; height: 36; row: root.row
		scale: lift.value
		readonly property real drawnAt: lift.to
		Spring { id: lift; to: root.on ? 1 : 0.92; feel: Water.drop; epsilon: 0.004 }
	}
	Symbol { visible: root.leaving; x: 12; width: 36; height: parent.height; text: "warning"; size: 20; color: Theme.base }
	Item {
		id: words
		x: root.textX; width: parent.width - x - 12; height: parent.height
		readonly property bool prose: root.row?.kind === "text" && !root.leaving
		Label {
			y: words.prose ? 0 : 9; height: words.prose ? parent.height : 20; width: parent.width
			text: root.row?.name ?? ""; color: root.leaving ? Theme.base : Theme.text
			wrapMode: words.prose ? Text.Wrap : Text.NoWrap; maximumLineCount: words.prose ? 2 : 1
			font { family: root.row?.kind === "code" || root.row?.kind === "colour" ? Theme.mono : Theme.font; pixelSize: Theme.type.body }
		}
		Label {
			visible: !words.prose
			y: 29; height: 17; width: parent.width
			text: root.leaving ? "Ctrl D again to forget this"
				: (root.row?.what ?? "") + (root.row?.about ? "   ·   " + root.row.about : "")
			color: root.leaving ? Theme.base : Theme.soft
			font { pixelSize: Theme.type.small; weight: root.leaving ? Font.Medium : Font.Normal }
		}
	}
}
