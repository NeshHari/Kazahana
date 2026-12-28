import QtQuick
import qs
import qs.parts
import qs.seseragi
import "layout.mjs" as Layout

// The habits: each a circle in its colour, filled once it is done today.
Place {
	id: root
	property var chosen: null
	readonly property alias lit: lit
	readonly property int did: Habits.all.filter(h => h.days.includes(Day.today)).length
	readonly property var one: Habits.all.find(h => h.id === chosen) ?? null
	name: !tall && one ? one.name : "Habits"; sign: "potted_plant"
	note: did === Habits.all.length ? "All done" : did + " of " + Habits.all.length
	Honey { id: lit; anchors.fill: parent }
	Repeater {
		model: Habits.all.length
		Item {
			id: habit
			required property int index
			readonly property var h: Habits.all[index] ?? { id: 0, name: "", hue: "green", days: [] }
			readonly property bool done: h.days.includes(Day.today)
			readonly property var at: Layout.habit(root.at, index, Habits.all.length)
			readonly property real size: root.tall ? 20 : 30
			x: at.x; y: at.y; width: at.w; height: at.h
			Lies { of: lit; on: root.chosen === habit.h.id; name: "habits " + habit.h.id }
			Spring { id: fill; to: habit.done ? 1 : 0; feel: Water.drop; epsilon: 0.004 }
			Rectangle {
				x: root.tall ? 4 : 0; anchors.verticalCenter: parent.verticalCenter
				width: habit.size; height: width; radius: width / 2
				color: Theme.alpha(Theme.hue(habit.h.hue), 0.14)
				border { width: 1.7; color: Theme.hue(habit.h.hue) }
			}
			Rectangle {
				x: root.tall ? 4 : 0; anchors.verticalCenter: parent.verticalCenter
				width: habit.size; height: width; radius: width / 2
				color: Theme.hue(habit.h.hue)
				scale: Math.max(0, fill.value)
				visible: scale > 0.01
			}
			Label {
				visible: !root.tall && !habit.done; anchors.fill: parent
				horizontalAlignment: Text.AlignHCenter
				text: habit.h.name.slice(0, 1).toUpperCase()
				font.weight: Font.Medium
				color: Theme.write(habit.h.hue)
			}
			Symbol {
				visible: habit.done; x: root.tall ? 4 : 0; width: habit.size; height: parent.height
				text: "check"
				size: root.tall ? 15 : 19
				color: Theme.base
			}
			Label {
				visible: root.tall; x: 34; height: parent.height; width: parent.width - 40
				text: habit.h.name
				color: habit.done ? Theme.soft : Theme.text
			}
			Rectangle {
				visible: over.containsMouse && !habit.done; x: root.tall ? 4 : 0
				anchors.verticalCenter: parent.verticalCenter; width: habit.size; height: width
				radius: width / 2
				color: Theme.alpha(Theme.hue(habit.h.hue), 0.22)
			}
			// No gaps between them. The second click of a double click does nothing.
			MouseArea {
				id: over
				Accessible.role: Accessible.CheckBox; Accessible.name: habit.h.name; Accessible.checkable: true; Accessible.checked: habit.done
				Accessible.onPressAction: Habits.tick(habit.h.id, Day.today)
				anchors { fill: parent; margins: root.tall ? -1 : -2 }
				hoverEnabled: true
				cursorShape: Qt.PointingHandCursor
				onClicked: Habits.tick(habit.h.id, Day.today)
				onDoubleClicked: { }
			}
		}
	}
}
