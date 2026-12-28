import QtQuick
import Quickshell
import qs
import qs.parts

// The picture before a row: a program's icon, an emoji, a colour swatch, or a symbol on the
// tint of its kind. A window without an icon gets the letter of its program, not of its title.
// A row: { icon or app, glyph, colour, symbol, hue }.
//   Token { row: modelData; width: 34; height: 34 }
Item {
	id: root
	property var row: null
	readonly property real side: width
	implicitWidth: 34; implicitHeight: 34

	// Which of the four it is. One that was here once stays, out of sight: as one types, a place changes from the one to the
	// other all the time, and making it anew takes longer than showing it.
	readonly property string face: !row ? "" : row.glyph ? "glyph" : row.colour ? "swatch" : row.symbol ? "symbol" : "program"
	component Kind: Loader {
		property string name
		readonly property bool on: root.face === name
		property bool had: false
		onOnChanged: if (on) had = true
		Component.onCompleted: if (on) had = true
		anchors.fill: parent; active: had; visible: on
	}
	Kind { name: "glyph"; sourceComponent: glyph }
	Kind { name: "swatch"; sourceComponent: swatch }
	Kind { name: "symbol"; sourceComponent: symbol }
	Kind { name: "program"; sourceComponent: program }
	Component {
		id: program
		AppIcon {
			app: root.row?.app ?? ""
			name: (root.row?.win ? "" : root.row?.name) || app.split(".").pop()
			icon: root.row?.icon ?? Programs.iconOf(app)
		}
	}
	Component {
		id: glyph
		Label {
			text: root.row?.glyph ?? ""
			font.pixelSize: root.side > 44 ? Theme.type.large : root.side > 26 ? Theme.type.title : Theme.type.head
			horizontalAlignment: Text.AlignHCenter
			elide: Text.ElideNone
		}
	}
	Component {
		id: swatch
		Rectangle {
			readonly property var c: root.row?.colour ?? { r: 0, g: 0, b: 0, a: 1 }
			radius: Theme.round.inner
			color: Qt.rgba(c.r, c.g, c.b, c.a)
			border { width: 1; color: Theme.alpha(Theme.text, 0.18) }
		}
	}
	Component {
		id: symbol
		Rectangle {
			readonly property string hue: root.row?.hue ?? ""
			radius: root.side > 44 ? Theme.round.card : Theme.round.inner
			color: hue ? Theme.alpha(Theme.hue(hue), Theme.lightTheme ? 0.13 : 0.15) : Theme.alpha(Theme.text, 0.08)
			Symbol {
				anchors.centerIn: parent
				text: root.row?.symbol ?? ""
				size: Math.round(root.side * 0.56)
				color: parent.hue ? Theme.write(parent.hue) : Theme.soft
			}
		}
	}
}
