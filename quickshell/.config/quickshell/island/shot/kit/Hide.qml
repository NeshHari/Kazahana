import QtQuick
import qs
import qs.shot

// Hides a part of the picture for good. The cover is made only from the colours round the part,
// and in the picture they are read from, every hidden part is a hole (Sheet.holed). So nothing
// that was under it reaches the file, and nobody can work it out.
//   dots    large soft dots in the colours round it, lighter and darker in a fixed pattern
//   blur    the same colours, blended
//   solid   one colour
Mark {
	id: root
	readonly property bool solid: mark.style === "solid"
	readonly property real dot: 18
	readonly property int across: Math.max(2, Math.ceil(width / dot))
	readonly property int down: Math.max(2, Math.ceil(height / dot))
	Rectangle { visible: root.solid; anchors.fill: parent; color: root.colour }
	Loader {
		active: !root.solid && root.width > 0 && root.height > 0 && root.sheet?.holed !== null
		anchors.fill: parent
		sourceComponent: Item {
			ShaderEffect {
				id: rim
				visible: false
				width: root.across; height: root.down
				readonly property var source: root.sheet.holed
				readonly property size sheet: Qt.size(root.sheet.width, root.sheet.height)
				readonly property vector4d box: Qt.vector4d(root.x, root.y, root.width, root.height)
				readonly property color none: Theme.surface
				vertexShader: Qt.resolvedUrl("../../seseragi/shaders/plain.vert.qsb")
				fragmentShader: Qt.resolvedUrl("../shaders/rim.frag.qsb")
			}
			ShaderEffectSource { id: few; visible: false; sourceItem: rim; smooth: true; textureSize: Qt.size(root.across, root.down) }
			ShaderEffect {
				anchors.fill: parent
				readonly property var source: few
				readonly property size cells: Qt.size(root.across, root.down)
				readonly property real dots: root.mark.style === "dots" ? 1 : 0
				vertexShader: Qt.resolvedUrl("../../seseragi/shaders/plain.vert.qsb")
				fragmentShader: Qt.resolvedUrl("../shaders/hide.frag.qsb")
			}
		}
	}
	function hits(p: point): string { return p.x >= -3 && p.y >= -3 && p.x <= width + 3 && p.y <= height + 3 ? "inside" : ""; }
}
