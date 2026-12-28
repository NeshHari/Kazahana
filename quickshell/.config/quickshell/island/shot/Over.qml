import QtQuick
import qs
import qs.parts
import qs.seseragi

// What is shown over the picture while drawing, but never saved: the frame and grips of the
// chosen mark, the lines it has snapped to, and whatever a tool without marks shows.
Item {
	id: root
	required property Draw draw
	// A picture on a ground stays visible until it is written.
	visible: draw.drawing && (!draw.leaving || draw.laid !== null && !draw.written)
	readonly property Mark it: draw.item

	Repeater {
		model: root.draw.guides.length
		Rectangle {
			required property int index
			readonly property var line: root.draw.guides[index] ?? ({})
			readonly property bool down: line.x !== undefined
			readonly property real thin: Math.max(1, Math.round(root.draw.dense)) / root.draw.dense
			x: down ? line.x - thin / 2 : root.draw.part.x; y: down ? root.draw.part.y : line.y - thin / 2
			width: down ? thin : root.draw.part.width; height: down ? root.draw.part.height : thin
			color: Theme.alpha(Theme.accent, 0.8)
		}
	}
	// The frame, turned as the mark is.
	Item {
		visible: root.it !== null && root.draw.current !== null
		x: root.it?.x ?? 0; y: root.it?.y ?? 0; width: root.it?.width ?? 0; height: root.it?.height ?? 0; rotation: root.it?.rotation ?? 0
		Rectangle {
			visible: root.draw.current !== null && !["arrow", "ruler", "number"].includes(root.draw.current.kind)
			anchors { fill: parent; margins: -7 }
			color: "transparent"; radius: 7; antialiasing: true
			border { width: 1.5; color: Theme.alpha(Theme.accent, root.draw.busy ? 0.35 : 0.9) }
		}
		Rectangle {
			visible: root.draw.knob !== null && !root.draw.busy
			x: parent.width / 2 - 0.75; y: -30; width: 1.5; height: 23; color: Theme.accent; antialiasing: true
		}
		Repeater {
			model: root.draw.grips.length
			Rectangle {
				id: grip
				required property int index
				readonly property var at: root.draw.grips[index] ?? { name: "", x: 0, y: 0 }
				readonly property bool held: root.draw.grip !== "" && root.draw.grip === at.name
				visible: !root.draw.busy
				x: at.x - width / 2; y: at.y - height / 2; width: 11; height: 11; radius: 5.5; antialiasing: true
				color: held ? Theme.accent : Theme.base
				border { width: 2; color: held ? Theme.base : Theme.accent }
				scale: swell.value
				Spring { id: swell; to: grip.held ? 1.45 : 1; feel: Water.drop; epsilon: 0.01; Component.onCompleted: from(0.3) }
			}
		}
	}
	Loader {
		anchors.fill: parent
		// The loupe has to let go of the picture before the window closes, or Qt crashes.
		readonly property string wanted: root.draw.drawing && Kit.of(root.draw.tool).by === "hand"
			&& (!root.draw.leaving || root.draw.tool === "ground")
			? root.draw.tool
			: ""
		onWantedChanged: get()
		Component.onCompleted: get()
		function get() { if (wanted) setSource(Kit.url(wanted), { draw: root.draw }); else source = ""; }
		onItemChanged: root.draw.over = item
	}
}
