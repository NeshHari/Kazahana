import QtQuick
import qs

// A card: what belongs together. Its name is optional, `tone` tints it from above
// (Theme.hue("sky")), and `wave` is when it comes in as the widget flows in: 0 with it, 1 and 2 a
// little after.
//   Card { title: "This week"; symbol: "date_range"; wave: 1; width: 300; … }
// It is as high as its content, unless it is given a height.
Rectangle {
	id: root
	property string title: ""
	property string symbol: ""
	property string about: ""
	property color tone: "transparent"
	property real pad: Theme.room.card
	property int wave: 0
	default property alias content: body.data
	readonly property alias body: body
	readonly property real headed: title !== "" ? 38 : pad

	implicitHeight: headed + body.childrenRect.height + pad
	height: implicitHeight
	radius: Theme.round.card
	readonly property color lit: tone.a > 0 ? Theme.mix(Theme.raised, tone, Theme.lightTheme ? 0.2 : 0.15) : Theme.raised
	gradient: Gradient {
		GradientStop { position: 0; color: root.lit }
		GradientStop { position: 1; color: Theme.raised }
	}
	// Solid: a clear border lies on what is behind the card, not on the card, and there it comes out
	// as the card's own colour.
	readonly property color edge: Theme.mix(Theme.mix(Theme.raised, lit, 0.5), Theme.text, Theme.lightTheme ? 0.06 : 0.045)
	border { width: 1; color: edge }

	property Item host: null
	Component.onCompleted: { let p = parent; while (p && !p.isWidget) p = p.parent; host = p; }
	transform: Translate { x: root.host ? root.host.drift * root.wave * 26 : 0 }

	// Where the title line ends: at a button in the corner, which is a child of the card itself
	// (`parent: card`), else at the edge.
	readonly property real ends: {
		let x = width - pad;
		for (const c of children) if (c !== line && c !== body && c.visible && c.y < 32 && c.x > width / 2) x = Math.min(x, c.x - 8);
		return x;
	}
	Row {
		id: line
		x: root.pad; y: 10; height: 22; spacing: 7
		visible: root.title !== ""
		Symbol {
			visible: root.symbol !== ""; height: parent.height
			text: root.symbol
			size: 17
			color: root.tone.a > 0 ? Theme.readable(root.tone, 4.5) : Theme.soft
		}
		Title { height: parent.height; text: root.title; width: Math.max(0, Math.min(implicitWidth, root.ends - root.pad - x)) }
		Label {
			visible: root.about !== ""; height: parent.height
			text: root.about
			width: Math.max(0, Math.min(implicitWidth, root.ends - root.pad - x))
			color: Theme.soft
			font { pixelSize: Theme.type.small; features: Object.assign({}, Theme.features, { tnum: 1 }) }
		}
	}
	Item { id: body; x: root.pad; y: root.headed; width: parent.width - 2 * root.pad; height: parent.height - root.headed - root.pad }
}
