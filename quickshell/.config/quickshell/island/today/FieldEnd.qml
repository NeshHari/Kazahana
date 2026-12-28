import QtQuick
import qs
import qs.parts

// The two buttons at the end of a text field: done and cancel, the same as Enter and
// Escape.
//   Field { id: field; FieldEnd { visible: writing; yes: "Add"; onDone: add(); onLeave: leave() } }
Row {
	id: root
	property string yes: "Add"
	signal done()
	signal leave()
	x: parent.width - width - 6
	anchors.verticalCenter: parent.verticalCenter
	spacing: 4; z: 1
	Honey { id: light; parent: root.parent; anchors.fill: root; visible: root.visible }
	Button { honey: light; implicitHeight: 28; text: root.yes; onPressed: root.done() }
	Button { honey: light; implicitHeight: 28; symbol: "close"; aloud: "Leave it"; onPressed: root.leave() }
}
