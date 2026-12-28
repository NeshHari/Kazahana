import QtQuick

// The name, and under it what it is. `base` is the line the name stands on, `cx` its middle.
// "Live demo" is not in here: that is a real window of the desktop, which stands on the picture
// between the name and the line, 50 % across and 82.6 % down (1122 to 1258 of 1440).
Item {
	id: root
	property real cx: 1280
	property real base: 1096
	property real big: 286
	property color ink: "#fff6e6"
	property color soft: ink
	property color ground: "#11111b"
	property string face: "Bagel Fat One"
	property string line: "xmonad, now on Wayland"
	property string more: "with niri, Hyprland and its own animation engine"
	property real small: 80
	// A soft edge of the ground's colour, so that it is read on anything; and the same round the lines under it.
	property real edge: 10
	property real fine: 6
	property color rim: ground
	x: cx - name.width / 2; y: base - name.baselineOffset
	component Line: Item {
		id: line
		property alias text: what.text
		property real size
		property real wide: root.fine
		width: what.width; height: what.height; x: (name.width - width) / 2
		Repeater {
			model: line.wide > 0 ? 16 : 0
			Text {
				renderType: Text.NativeRendering
				required property int index
				x: Math.round(Math.cos(index * Math.PI / 8) * line.wide)
				y: Math.round(Math.sin(index * Math.PI / 8) * line.wide + 1)
				text: what.text
				font: what.font
				color: root.rim
			}
		}
		Text { id: what; renderType: Text.NativeRendering; color: root.soft; font { family: "Nunito"; weight: 900; pixelSize: line.size } }
	}
	Repeater {
		model: root.edge > 0 ? 24 : 0
		Text {
			renderType: Text.CurveRendering
			required property int index
			x: Math.cos(index * Math.PI / 12) * root.edge
			y: Math.sin(index * Math.PI / 12) * root.edge + root.edge * 0.6
			text: name.text
			font: name.font
			color: root.ground
		}
	}
	Text {
		id: name
		renderType: Text.CurveRendering
		text: "Kazahana"
		color: root.ink
		font.family: root.face
		font.pixelSize: root.big
		font.letterSpacing: root.big * 0.012
	}
	Line { id: first; text: root.line; size: root.small; y: Math.round(1313 - root.y - height / 2) }
	Line { text: root.more; size: Math.round(root.small * 0.58); wide: root.fine * 0.8; y: Math.round(1389 - root.y - height / 2) }
}
