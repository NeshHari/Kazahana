import QtQuick
import qs
import qs.parts

// The most pressing of what runs: a ringing alarm, a timer or a focus session. The number of
// others is shown below it.
Place {
	id: root
	// { kind: "timer", "session" or "alarm", id, name, left, total, hue, still, over }
	property var all: []
	readonly property var one: all[0] ?? last
	property var last: ({ kind: "timer", name: "", left: 0, total: 1, hue: "peach", still: false, over: false })
	onAllChanged: if (all[0]) last = all[0]
	signal act()
	readonly property bool over: one.over
	readonly property string said: over ? "Time’s up" : Day.format(one.left)
	readonly property string more: over ? "" : one.still ? "Paused" : all.length > 1 ? "and " + (all.length - 1) + " more"
		: one.kind === "session" ? "Session" : "Timer"
	readonly property string symbol_: over ? "notifications_active" : one.still ? "play_arrow" : "pause"
	// The one hero of Today (parts/Hero.qml), while it runs.
	readonly property bool hero: !over && !one.still
	// A timer runs out, a session comes in, and its break goes out again.
	readonly property bool tide: one.kind === "session"
	readonly property bool ebbs: tide && Session.pause
	readonly property bool ending: one.kind === "timer" && !over && one.left <= 10
	readonly property real part: { const left = one.left / Math.max(1, one.total); return over ? 1 : tide && !ebbs ? 1 - left : left; }

	// A name that is too long for one line gets two, and the rest moves closer.
	TextMetrics { id: measure; font: root.tall ? title.font : called.font; text: root.one.name }
	readonly property bool longer: measure.advanceWidth > (root.tall ? root.width - 28 : root.width - 108)

	FocusRing {
		visible: root.tall
		width: root.longer ? 112 : 134; x: (root.width - width) / 2; y: root.longer ? 10 : 12
		thick: 9; on: !root.one.still; hero: root.hero; colour: root.over ? Theme.red : Theme.accent; value: root.part
		kind: root.tide ? "tide" : "clock"; ebbs: root.ebbs; last: root.ending
		Figure {
			anchors.centerIn: parent
			text: root.over ? "0:00" : root.said
			size: root.said.length > 5 ? Theme.type.title : Theme.type.figure
		}
	}
	Ring {
		visible: !root.tall
		x: 14; y: 16; implicitWidth: 68; implicitHeight: 68; width: 68; height: 68
		hero: root.hero; colour: root.over ? Theme.red : Theme.mix(Theme.raised, Theme.mark, 0.55); value: root.part
		water: root.tide ? "tide" : "clock"; on: !root.over && !root.one.still; ebbs: root.ebbs; last: root.ending
		Symbol { anchors.centerIn: parent; text: root.symbol_; size: 24; color: root.over ? Theme.red : Theme.mark }
	}
	Figure { visible: !root.tall && !root.over; x: 96; y: root.longer ? 5 : 12; height: 36; text: root.said; size: Theme.type.figure }
	Title {
		visible: !root.tall && root.over; x: 96; y: root.longer ? 6 : 16
		height: root.longer ? 24 : 30; width: root.width - 108
		text: root.said
		size: Theme.type.title
	}
	Title {
		id: title; visible: root.tall; x: 14; y: root.longer ? 123 : 154; width: root.width - 28
		height: root.longer ? 54 : 22
		lineHeight: root.longer ? 0.92 : 1
		horizontalAlignment: Text.AlignHCenter
		wrapMode: root.longer ? Text.Wrap : Text.NoWrap
		maximumLineCount: 2
		text: root.one.name
	}
	Label {
		id: called; visible: !root.tall && !(root.over && root.longer); x: 96
		y: root.longer ? 36 : 48; width: root.width - 108; height: root.longer ? 42 : 18
		lineHeight: root.longer ? 0.92 : 1
		wrapMode: root.longer ? Text.Wrap : Text.NoWrap
		maximumLineCount: 2
		text: root.one.name
		font.weight: Font.Medium
	}
	// Above the button that stops it there is less room.
	Label {
		visible: !root.tall && root.over && root.longer; x: 96; y: 29; width: root.width - 108
		height: 40
		wrapMode: Text.Wrap
		maximumLineCount: 2
		lineHeight: 0.9
		text: root.one.name
		font { weight: Font.Medium; pixelSize: Theme.type.small }
	}
	Label {
		x: root.tall ? 14 : 96; y: root.tall ? 176 : root.longer ? 76 : 66
		width: root.width - x - 12; height: 18
		horizontalAlignment: root.tall ? Text.AlignHCenter : Text.AlignLeft
		text: root.more; color: Theme.soft; font.pixelSize: Theme.type.small
	}
	// The second click of a double click does nothing.
	MouseArea {
		x: root.tall ? (root.width - 146) / 2 : 6; y: 6; width: root.tall ? 146 : 84
		height: root.tall ? 146 : 88
		cursorShape: Qt.PointingHandCursor
		onClicked: root.act()
		onDoubleClicked: { }
	}
	Button {
		visible: root.over
		x: root.tall ? (root.width - width) / 2 : 94; y: root.tall ? 177 : 67; implicitHeight: 26
		text: "Stop"; key: "Space"; primary: true
		onPressed: root.act(); area.onDoubleClicked: { }
	}
}
