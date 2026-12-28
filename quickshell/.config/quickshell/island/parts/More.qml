import QtQuick
import qs

// Where a list goes on, above and below: it fades into its ground there. It lies over the list, beside it in the
// same parent, and keeps off the chosen row, which may stand right at the edge.
//   Flickable { id: view } More { of: view }
Item {
	id: root
	required property Flickable of
	property Item chosen: of.currentItem ?? null
	x: of.x; y: of.y; width: of.width; height: of.height
	visible: of.visible && of.contentHeight > of.height + 1
	component Edge: Rectangle {
		property bool above: false
		property real more: 0
		width: root.width; height: 28; y: above ? 0 : root.height - height
		visible: opacity > 0; opacity: Math.max(0, Math.min(1, more / height))
		gradient: Gradient {
			GradientStop { position: 0; color: Theme.alpha(Theme.base, above ? 1 : 0) }
			GradientStop { position: 1; color: Theme.alpha(Theme.base, above ? 0 : 1) }
		}
	}
	readonly property real before: of.contentY - of.originY
	readonly property real starts: chosen ? chosen.y - of.contentY : height
	Edge { above: true; more: Math.min(root.before, Math.abs(root.starts)) }
	Edge {
		more: Math.min(
			root.of.contentHeight - root.height - root.before, root.chosen ? Math.abs(root.height - root.starts - root.chosen.height) : height
		)
	}
}
