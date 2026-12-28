import QtQuick
import qs
import qs.parts

// A battery, filled as far as it is charged, lying or standing. What is in it is heavy and lies still;
// while it charges, a drop goes in with each new percent.
Item {
	id: root
	property real part: 0
	property bool charging: false
	property bool upright: false
	readonly property color ink: charging ? Theme.green : part <= 0.15 ? Theme.red : part <= 0.3 ? Theme.yellow : Theme.soft
	// The case is fainter than what is in it, and still 3:1 on the ground in every look.
	readonly property color shell: Theme.alpha(ink, Theme.lightTheme ? 0.8 : 0.7)
	implicitWidth: upright ? 11 : 23
	implicitHeight: upright ? 23 : 11
	readonly property int percent: Math.round(part * 100)
	property int had: percent
	onPercentChanged: { if (charging && percent > had) inside.drop(); had = percent; }
	Item {
		width: 23; height: 11
		anchors.centerIn: parent
		rotation: root.upright ? -90 : 0
		Rectangle {
			width: 20; height: 11; radius: 3.5
			color: "transparent"; border { width: 1.4; color: root.shell }
			Fill {
				id: inside; x: 2.6; y: 2.6; width: 14.8; height: 5.8; radius: 1.6
				least: 2.4
				value: root.part
				stuff: "heavy"
				tone: root.ink
				ground: Theme.base
			}
		}
		Rectangle { x: 21; y: 3.5; width: 2; height: 4; radius: 1; color: root.shell }
	}
}
