import QtQuick
import qs
import qs.parts
import "../shelf.mjs" as Said

// One file on the shelf, in its own shape: its picture, or a sheet in the colour of its
// type with a symbol. "up" is how far it is lifted out, 0 to 1.
Item {
	id: root
	property var item: null
	property real up: 0
	property real radius: Theme.round.inner
	// For the large view: the full picture and its size. The small one stays until it has loaded.
	property url whole
	property size wide
	readonly property bool sharp: fine.status === Image.Ready
	// Grabbed as the image under the pointer while it is dragged.
	readonly property alias face: face
	readonly property bool pictured: small.status === Image.Ready
	readonly property color tone: Theme.hue(Said.hue(item))
	readonly property color sheet: Theme.mix(Theme.surface, tone, Theme.lightTheme ? 0.34 : 0.3)

	Rectangle {
		visible: opacity > 0
		opacity: Math.max(0, root.up * 1.2 - 0.2)
		anchors { fill: parent; margins: -4 }
		radius: root.radius + 4; color: "transparent"
		border { width: 2; color: Theme.accent }
	}
	Clip {
		id: face
		anchors.fill: parent
		radius: root.radius
		color: Theme.surface
		// The sheet: while the picture loads, or when there is none.
		Rectangle {
			anchors.fill: parent
			visible: !root.pictured
			gradient: Gradient {
				GradientStop { position: 0; color: root.sheet }
				GradientStop { position: 1; color: Theme.mix(Theme.surface, root.tone, Theme.lightTheme ? 0.14 : 0.1) }
			}
			Symbol {
				anchors {
					horizontalCenter: parent.horizontalCenter
					verticalCenter: parent.verticalCenter
					verticalCenterOffset: -parent.height * 0.06
				}
				text: Said.symbol(root.item)
				size: Math.round(parent.height * 0.3 / 2) * 2
				color: Theme.readable(root.tone, 4.5, [root.sheet])
			}
			Label {
				anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 8 }
				width: Math.min(implicitWidth, parent.width - 12)
				text: root.item?.coming ? "On its way" : root.item?.type === "folder" ? "Folder"
					: (root.item?.ext ?? "").toUpperCase() || "File"
				color: Theme.soft; font { pixelSize: Theme.type.note; weight: Font.Medium }
			}
		}
		Photo {
			id: small
			anchors.fill: parent
			// Loaded at the size of the chosen one, so that it can grow without being loaded again.
			shown: Qt.size(Said.LARGE * Said.ratio(root.item), Said.LARGE)
			source: root.item?.picture ? Said.uri(root.item.picture) : ""
			// The top of a page or a long picture says more than the middle.
			verticalAlignment: Image.AlignTop
			mipmap: true
		}
		Photo {
			id: fine
			anchors.fill: parent
			shown: root.wide
			source: root.whole
			visible: root.sharp
			fillMode: Image.PreserveAspectFit
			autoTransform: true; cache: false; mipmap: true
		}
		// The length of a video.
		Rectangle {
			visible: root.item?.type === "video"
			anchors { left: parent.left; bottom: parent.bottom; margins: 7 }
			width: row.width + 14; height: 22; radius: 11
			color: Theme.alpha(Theme.base, 0.86)
			Row {
				id: row
				x: 6; height: parent.height; spacing: 3
				Symbol { height: parent.height; text: "play_arrow"; size: 16 }
				Label {
					height: parent.height
					text: Said.length(root.item?.seconds ?? 0)
					font { pixelSize: Theme.type.note; weight: Font.Medium; features: ({ tnum: 1 }) }
				}
			}
		}
	}
	Rectangle {
		anchors.fill: parent; radius: root.radius
		color: "transparent"
		border { width: 1; color: Theme.alpha(Theme.text, Theme.lightTheme ? 0.14 : 0.12) }
	}
}
