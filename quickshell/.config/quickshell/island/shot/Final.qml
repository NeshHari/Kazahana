import QtQuick
import QtQuick.Effects
import qs
import qs.parts
import "marks.mjs" as Marks
import "../shelf.mjs" as Said

// The picture as it is saved: the part with its marks, pixel for pixel, either alone or on a
// ground, with round corners and a shadow. The preview in kit/Ground.qml is this same item.
Item {
	id: root
	required property Draw draw
	property bool small: false
	readonly property var ground: draw.ground
	readonly property bool laid: ground.style !== "none"
	readonly property real room: laid ? draw.dot(ground.room) : 0
	readonly property size part: Qt.size(draw.part.width, draw.part.height)
	// In screen pixels. Where that is no whole number of units, it is drawn a little larger and
	// Watari trims it.
	readonly property size dots: Qt.size(
		Math.round((part.width + 2 * room) * draw.dense), Math.round((part.height + 2 * room) * draw.dense)
	)
	width: Marks.whole(part.width + 2 * room, draw.dense); height: Marks.whole(part.height + 2 * room, draw.dense)
	readonly property bool ready: sheet.ready && (ground.style !== "wall" || (under.item?.ready ?? false))

	Loader {
		id: under
		active: root.laid; anchors.fill: parent
		sourceComponent: Item {
			readonly property bool ready: wall.status === Image.Ready || wall.status === Image.Error
			Image {
				id: wall
				visible: root.ground.style === "wall"
				anchors.fill: parent; fillMode: Image.PreserveAspectCrop
				source: visible && Wallpaper.current ? Said.uri(Wallpaper.current) : ""
				sourceSize: Qt.size(Math.ceil(root.width * root.draw.dense), Math.ceil(root.height * root.draw.dense))
			}
			ShaderEffect {
				visible: root.ground.style !== "wall"
				anchors.fill: parent
				readonly property bool mine: root.ground.style === "accent"
				readonly property color pale: Theme.lightTheme ? Theme.base : Theme.text
				readonly property color a: mine ? Theme.mix(Theme.accent, pale, 0.28) : Theme.mix(Theme.base, Theme.accent, 0.42)
				readonly property color b: mine ? Theme.accent : Theme.mix(Theme.base, Theme.hue("blue"), 0.4)
				readonly property color c: mine ? Theme.mix(Theme.accent, Theme.hue("peach"), 0.45)
					: Theme.mix(Theme.base, Theme.hue("blue"), 0.2)
				readonly property color d: mine ? Theme.mix(Theme.accent, Theme.base, 0.3) : Theme.mix(Theme.base, Theme.accent, 0.18)
				readonly property size box: Qt.size(root.dots.width, root.dots.height)
				vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
				fragmentShader: Qt.resolvedUrl("shaders/ground.frag.qsb")
			}
			RectangularShadow {
				x: root.room; y: root.room; width: root.part.width; height: root.part.height; radius: 12
				color: Qt.rgba(0, 0, 0, Theme.lightTheme ? 0.3 : 0.5); blur: root.room * 0.6 + 8; offset.y: root.room * 0.14
			}
		}
	}
	// The corners are only round on a ground.
	Loader {
		id: cut
		active: root.laid
		x: root.room; y: root.room; width: root.part.width; height: root.part.height
		sourceComponent: Clip { radius: 12 }
	}
	Item {
		parent: cut.item ?? root
		anchors.fill: parent
		Sheet {
			id: sheet
			x: -root.draw.part.x; y: -root.draw.part.y; width: root.draw.width; height: root.draw.height
			file: root.draw.file; dense: root.draw.dense; part: root.draw.part; marks: root.draw.marks; small: root.small
			inks: root.draw.inks; numbers: root.draw.numbers; lines: root.draw.lines
		}
	}
}
