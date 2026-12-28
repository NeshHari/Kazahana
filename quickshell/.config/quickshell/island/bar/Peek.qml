import QtQuick
import qs
import qs.parts
import qs.seseragi
import qs.seseragi.effects

// A workspace seen before going there: the windows of the one under the pointer, live and in place.
Item {
	id: root
	property bool upright: false
	property bool on: true
	property var shape: ({ x: 0, y: 0, w: 1920, h: 1080 })
	property real wide: 0
	property real high: 0
	property int aim: -1
	property int which: -1
	property real over: 0
	// The last workspace stays in it while it fades, so it does not go empty first.
	property int kept: -1
	onWhichChanged: if (which >= 0) kept = which
	readonly property var ws: Desk.ws[kept] ?? null
	readonly property real part: 224 / shape.w
	visible: seen.value > 0.01
	// Never further out than the bar's own ends, 14 from the edge.
	x: root.upright ? 48 + 6 * (1 - seen.value) : Math.max(14, Math.min(root.wide - width - 14, px.value - width / 2))
	y: root.upright ? Math.max(14, Math.min(root.high - height - 14, px.value - height / 2)) : 48 + 6 * (1 - seen.value)
	width: 240; height: 224 * shape.h / shape.w + 40
	opacity: seen.value
	scale: 0.96 + 0.04 * seen.value
	transformOrigin: upright ? Item.Left : Item.Top
	Spring { id: seen; to: root.which >= 0 && root.on ? 1 : 0; feel: Water.snap; epsilon: 0.004 }
	Spring { id: px; to: root.over; feel: Water.flow }
	// It floats like a panel, but nearer to what is under it.
	Depth {
		of: card
		visible: opacity > 0 && Yutori.level < 2; radius: card.radius
		lift: 0.6 * Math.min(1, seen.value)
		strength: Theme.lightTheme ? 0.5 : 1
		color: Theme.lightTheme ? Theme.mix(Theme.text, "#000000", 0.3) : "#000000"
	}
	Rectangle {
		id: card
		// The picture's corners and the margin round it, so that both curves have one middle.
		anchors.fill: parent; radius: scene.radius + scene.x
		color: Theme.alpha(Theme.base, 0.94)
		border { width: 1; color: Theme.alpha(Theme.text, Theme.lightTheme ? 0.19 : 0.16) }
	}
	Cover {
		id: scene
		x: 8; y: 8; width: 224; height: 224 * root.shape.h / root.shape.w
		radius: 8; symbol: ""
		source: Living.small(Wallpaper.current)
		// Dimmed only under windows: an empty workspace shows its wallpaper as it is.
		// By day less, or the light picture turns grey.
		Rectangle {
			anchors.fill: parent; radius: 8
			color: "#000"
			opacity: (root.ws?.wins.length ?? 0) ? (Theme.lightTheme ? 0.14 : 0.35) : 0
		}
		Repeater {
			model: root.ws?.wins ?? []
			Rectangle {
				required property var modelData
				required property int index
				readonly property var win: modelData
				readonly property real at: root.part
				z: win.front ? 1 : 0
				x: tileX.value; y: tileY.value
				Spring { id: tileX; to: win.w ? (win.x - root.shape.x) * at : 6 + index * 18; feel: Water.flow }
				Spring { id: tileY; to: win.w ? (win.y - root.shape.y) * at : 6 + index * 14; feel: Water.flow }
				width: Math.max(16, (win.w ?? 700) * at - 1); height: Math.max(14, (win.h ?? 480) * at - 1)
				radius: 4
				color: Theme.alpha(Theme.raised, 0.95)
				border { width: 1; color: win.focus ? Theme.mark : Theme.alpha(Theme.text, 0.16) }
				Glimpse { anchors.fill: parent; win: parent.win; shown: root.visible }
			}
		}
	}
	Label {
		x: 12; y: count.y; width: Math.min(implicitWidth, count.x - x - 12); height: 20
		text: Desk.titled(root.ws?.name ?? "")
		color: Theme.text; font.pixelSize: Theme.type.small
	}
	Label {
		id: count
		readonly property int many: root.ws?.wins.length ?? 0
		x: parent.width - width - 12; y: scene.y + scene.height + 6; height: 20
		text: many ? many + (many === 1 ? " window" : " windows") : "Empty"
		color: many ? Theme.soft : Theme.faint; font.pixelSize: Theme.type.small
	}
}
