import QtQuick
import qs

// Draws its content once, ahead of time, in one invisible pixel, and then drops it. The first use
// of a shader in a window makes the graphics system compile it, which would stall the animation it
// belongs to. Yutori picks a moment when nothing else is going on.
//
//   Ahead { Glass { width: 16; height: 16 } }
//
// `name` is the panel or widget it is for; as it is, it is for all of them.
Item {
	id: root
	property string name: "glass"
	default property Component what
	property int due: 0
	width: 1; height: 1; clip: true
	opacity: 0.004; visible: due > 0; enabled: false
	Component.onCompleted: Yutori.later(() => { if (root && Yutori.room()) root.due = 2; }, name)
	Loader { active: root.due > 0; sourceComponent: root.what }
	// The first frame reported may have been on its way already.
	Connections {
		target: root.due > 0 ? root.Window.window : null
		function onFrameSwapped() { if (root.due > 0 && --root.due) target.update(); }
	}
}
