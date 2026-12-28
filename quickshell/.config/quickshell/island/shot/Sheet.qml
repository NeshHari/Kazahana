import QtQuick
import "../shelf.mjs" as Said

// The screenshot with its marks, as large as its screen. Each mark is created once and updated
// only when its own value changes, so drawing stays as fast with fifty marks as with one.
Item {
	id: root
	property string file
	// Screen pixels per unit here.
	property real dense: 1
	// The part that is kept.
	property rect part
	property var marks: []
	property int chosen: 0
	// The chosen mark is text being typed.
	property bool writing: false
	// For the marks: the colours, the label of each number, the lines of text found in the picture.
	property var inks: []
	property var numbers: ({})
	property var lines: []
	// Shown smaller than it is. Only then is it smoothed.
	property bool small: false
	readonly property bool ready: photo.status === Image.Ready
	readonly property size dots: photo.sourceSize

	// The picture with its hidden parts covered. Anything that shows a part of the picture again
	// must take it from here, never from `photo`, or it would show what is hidden.
	readonly property alias base: base
	Item {
		id: base
		anchors.fill: parent
		Image {
			id: photo
			width: sourceSize.width / root.dense; height: sourceSize.height / root.dense
			// Read beside: a large screen's picture takes longer than a frame.
			asynchronous: true
			source: root.file ? Said.uri(root.file) : ""
			// Pixel for pixel, at any scale of the screen.
			smooth: root.small; mipmap: root.small
		}
	}
	readonly property bool marked: marks.some(m => m.kind === "marker")
	readonly property Item seen: seer.item
	Loader {
		id: seer
		active: root.marked
		sourceComponent: ShaderEffectSource {
			visible: false; width: root.width; height: root.height
			sourceItem: root.base
			smooth: false
			textureSize: root.dots
		}
	}

	// The photo with a hole for every hidden part, a little larger than the part. Hide.qml gets
	// this and nothing else.
	readonly property var hidden: marks.filter(m => m.kind === "hide")
	readonly property Item holed: hider.item?.seen ?? null
	Loader {
		id: hider
		active: root.hidden.some(m => m.style !== "solid")
		sourceComponent: Item {
			readonly property alias seen: seen
			Item {
				id: holes
				visible: false
				width: root.width; height: root.height
				Image { width: photo.width; height: photo.height; source: photo.source; smooth: false }
				Repeater {
					model: root.hidden.length
					ShaderEffect {
						required property int index
						readonly property var m: root.hidden[index] ?? { x: 0, y: 0, w: 0, h: 0 }
						x: Math.min(m.x, m.x + m.w) - 2; y: Math.min(m.y, m.y + m.h) - 2
						width: Math.abs(m.w) + 4; height: Math.abs(m.h) + 4
						blending: false
						vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
						fragmentShader: Qt.resolvedUrl("shaders/hole.frag.qsb")
					}
				}
			}
			ShaderEffectSource {
				id: seen; visible: false; width: root.width; height: root.height
				sourceItem: holes
				smooth: true
				textureSize: Qt.size(Math.ceil(root.dots.width / 2), Math.ceil(root.dots.height / 2))
			}
		}
	}

	// The shade round the spotlights.
	readonly property var lights: marks.filter(m => m.kind === "light").slice(0, 8)
	Loader {
		active: root.lights.length > 0
		z: 2000; anchors.fill: parent
		sourceComponent: ShaderEffect {
			function at(i: int): vector4d {
				const m = root.lights[i];
				return m ? Qt.vector4d(Math.min(m.x, m.x + m.w), Math.min(m.y, m.y + m.h), Math.abs(m.w), Math.abs(m.h))
					: Qt.vector4d(0, 0, 0, 0);
			}
			function oval(i: int): real { return root.lights[i]?.style === "oval" ? 1 : 0; }
			readonly property size sheet: Qt.size(root.width, root.height)
			readonly property vector4d l0: at(0)
			readonly property vector4d l1: at(1)
			readonly property vector4d l2: at(2)
			readonly property vector4d l3: at(3)
			readonly property vector4d l4: at(4)
			readonly property vector4d l5: at(5)
			readonly property vector4d l6: at(6)
			readonly property vector4d l7: at(7)
			readonly property vector4d oval0: Qt.vector4d(oval(0), oval(1), oval(2), oval(3))
			readonly property vector4d oval1: Qt.vector4d(oval(4), oval(5), oval(6), oval(7))
			readonly property color shade: Qt.rgba(0, 0, 0, 1)
			readonly property real dim: 0.6
			vertexShader: Qt.resolvedUrl("../seseragi/shaders/plain.vert.qsb")
			fragmentShader: Qt.resolvedUrl("shaders/spot.frag.qsb")
		}
	}

	// --- The marks.
	property var loaders: ({})
	function item(id: int): Mark { return loaders[id]?.item ?? null; }
	property bool made: false
	onMarksChanged: lay()
	Component.onCompleted: { made = true; lay(); }
	function lay() {
		if (!made) return;
		const want = new Set(marks.map(m => m.id));
		for (const list of [under, over]) for (let i = list.count - 1; i >= 0; i--) {
			const id = list.get(i).mark;
			if (!want.has(id)) { delete loaders[id]; list.remove(i); }
		}
		for (let i = 0; i < marks.length; i++) {
			const m = marks[i];
			if (!loaders[m.id]) (Kit.layer(m) ? over : under).append({ mark: m.id });
			const l = loaders[m.id];
			l.z = Kit.layer(m) * 1000 + i + 1;
			if (!l.item) l.setSource(Kit.url(m.kind), { sheet: root, mark: m });
			else if (l.item.mark !== m) l.item.mark = m;
		}
	}
	Component {
		id: one
		Loader {
			id: held
			required property int mark
			Component.onCompleted: root.loaders[mark] = held
			Binding { target: held.item; property: "active"; value: root.chosen === held.mark; when: held.item !== null }
		}
	}
	// Hidden parts belong to the picture; every other mark lies on it.
	ListModel { id: under }
	ListModel { id: over }
	Item { parent: root.base; Repeater { model: under; delegate: one } }
	Repeater { model: over; delegate: one }
}
