import QtQuick
import qs

// A Material symbol, by its name on fonts.google.com/icons.
//   Symbol { text: "music_note"; size: 18; filled: false }
Item {
	id: root
	property alias text: glyph.text
	property alias color: glyph.color
	property alias renderType: glyph.renderType
	property real size: 18
	property bool filled: true
	implicitWidth: glyph.implicitWidth / part
	implicitHeight: glyph.implicitHeight / part
	// Native text does not scale well, so it is drawn for the size the panel is shown at: made smaller
	// afterwards, a plus can lose one of its strokes.
	readonly property real part: Dots.part(root)
	Text {
		id: glyph
		// See Label.
		text: " "
		width: root.width * root.part; height: root.height * root.part
		scale: 1 / root.part; transformOrigin: Item.TopLeft
		color: Theme.text
		font.family: Theme.icons
		font.pixelSize: Math.round(root.size * root.part)
		font.variableAxes: ({
			FILL: root.filled ? 1 : 0, wght: root.size < 20 ? 520 : 440, opsz: root.size < 24 ? 20 : 32, GRAD: (visible ? Theme : Theme.unseen).lightTheme ? 0 : -25
		})
		renderType: Text.NativeRendering
		verticalAlignment: Text.AlignVCenter
		horizontalAlignment: Text.AlignHCenter
	}
}
