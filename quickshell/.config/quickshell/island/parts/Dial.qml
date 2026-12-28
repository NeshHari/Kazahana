import Quickshell
import QtQuick
import QtQuick.Shapes
import qs
import qs.seseragi

// The face of the clock: hours, minutes and, where wanted, seconds. A timer is an arc on its rim,
// from the minute hand to where that will be when the time is up, in the timer's colour, so that it
// can be read without a number. A small bell marks the next alarm.
Item {
	id: root
	property var date: new Date()
	property bool seconds: true
	// { left, hue }; the first three are drawn, one inside the other.
	property var timers: []
	// When the next alarm rings, or 0.
	property double alarm: 0
	readonly property real r: width / 2
	readonly property real minute: date.getMinutes() + date.getSeconds() / 60
	readonly property real hour: date.getHours() % 12 + date.getMinutes() / 60
	height: width

	Rectangle {
		anchors.fill: parent; radius: root.r
		gradient: Gradient {
			GradientStop { position: 0; color: Theme.mix(Theme.surface, Theme.accent, Theme.lightTheme ? 0.1 : 0.13) }
			GradientStop { position: 1; color: Theme.surface }
		}
		border { width: 1; color: Theme.alpha(Theme.text, 0.08) }
	}
	// The time each timer has left. An arc that ends runs back to the minute hand, and those inside it
	// move out.
	Stays { id: arcs; items: root.timers.slice(0, 3); key: t => t.id ?? t.hue }
	Repeater {
		model: ScriptModel { values: arcs.all }
		Shape {
			id: arc
			required property var modelData
			readonly property var it: modelData?.item ?? { left: 0, hue: "blue" }
			readonly property int number: modelData?.at ?? -1
			property int lane: 0
			onNumberChanged: if (number >= 0) lane = number
			Component.onCompleted: { lane = Math.max(0, number); ring.from(lane); }
			Spring { id: ring; to: arc.lane; feel: Water.flow; epsilon: 0.01 }
			// Only a jump is animated, as when minutes are added; the passing of time is not.
			Extent { id: sweep; to: Math.max(0.5, Math.min(359, arc.it.left / 10)); leap: 3; epsilon: 0.3 }
			opacity: Math.min(1, (modelData?.part ?? 0) * 4)
			readonly property real at: root.r - 6 - ring.value * 8
			anchors.fill: parent
			preferredRendererType: Shape.CurveRenderer
			ShapePath {
				fillColor: "transparent"; strokeWidth: 5; capStyle: ShapePath.RoundCap
				strokeColor: Theme.hue(arc.it.hue)
				PathAngleArc {
					centerX: root.r
					centerY: root.r
					radiusX: arc.at
					radiusY: arc.at
					startAngle: root.minute * 6 - 90
					sweepAngle: Math.max(0.5, Math.min(359, sweep.value * Math.min(1, arc.modelData?.part ?? 0)))
				}
			}
		}
	}
	// Strokes for the minutes and the hours, except 12, 3, 6 and 9, which are numbers.
	Repeater {
		model: 60
		Item {
			required property int index
			readonly property bool big: index % 5 === 0
			visible: index % 15 !== 0
			x: root.r; y: root.r; rotation: index * 6
			Rectangle {
				x: -width / 2; y: -root.r + 32; width: parent.big ? 2.5 : 1.2; height: parent.big ? 9 : 5; radius: width / 2
				antialiasing: true
				color: Theme.alpha(Theme.text, parent.big ? 0.62 : 0.24)
			}
		}
	}
	Repeater {
		model: [12, 3, 6, 9]
		Title {
			required property int modelData
			readonly property real a: modelData * Math.PI / 6
			// Clear of the strokes: 3 and 9 reach towards theirs with their width, so they stand further in.
			readonly property real far: root.r - (modelData % 6 ? 48 : 44)
			width: 34; height: 24; horizontalAlignment: Text.AlignHCenter
			x: root.r + Math.sin(a) * far - width / 2
			y: root.r - Math.cos(a) * far - height / 2
			text: modelData; size: Theme.type.title
		}
	}
	Symbol {
		visible: root.alarm > 0 && root.alarm - root.date.getTime() < 12 * 36e5
		readonly property real a: { const d = new Date(root.alarm); return (d.getHours() % 12 + d.getMinutes() / 60) * Math.PI / 6; }
		width: 18; height: 18; size: 15; text: "notifications"
		x: root.r + Math.sin(a) * (root.r - 67) - 9; y: root.r - Math.cos(a) * (root.r - 67) - 9
		color: Theme.mark
	}
	component Hand: Rectangle {
		property real turn: 0
		property real far: 60
		property real behind: 0
		x: root.r - width / 2; y: root.r - far
		height: far + behind; radius: width / 2
		transformOrigin: Item.Center
		antialiasing: true
		transform: Rotation { origin.x: width / 2; origin.y: far; angle: turn }
	}
	Hand { turn: root.hour * 30; far: root.r * 0.36; width: 7; color: Theme.text }
	Hand { turn: root.minute * 6; far: root.r * 0.55; width: 5; color: Theme.text }
	Hand { visible: root.seconds; turn: root.date.getSeconds() * 6; far: root.r - 34; behind: 18; width: 2; color: Theme.accent }
	Rectangle {
		anchors.centerIn: parent; width: 13; height: 13; radius: 6.5
		color: Theme.accent
		border { width: 2.5; color: Theme.surface }
	}
}
