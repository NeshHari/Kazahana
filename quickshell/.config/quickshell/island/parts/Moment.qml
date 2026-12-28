import QtQuick
import qs
import qs.seseragi

// The time, and the date beside it: two whole things that never mix. The time is in the clock's digits, the
// date in the plain font, all of it on one plate, as a page of a calendar. At midnight the page turns.
//
//     Moment { shape: "lying"; time: Activities.time }                       the top bar, 34 high
//     Moment { shape: "standing"; time: Activities.time }                    the left bar, 34 wide
//     Moment { shape: "large"; size: Theme.type.hero; width: 420; time: … }  the date below; smaller where it has no room
Item {
	id: root
	property string shape: "lying"
	property date time: new Date()
	// Of the time's digits.
	property int size: standing ? Theme.type.title : 24
	property color ink: Theme.text
	property color soft: Theme.soft
	// Whether changes are shown as they happen: not while nobody sees them.
	property bool live: true
	// How much of the date is seen, and where it is: something else can stand in its place.
	property real dated: 1
	readonly property rect page: Qt.rect(leaf.x, leaf.y, leaf.width, leaf.height)
	readonly property real clockWidth: clock.width
	readonly property real round: large ? Math.round(leaf.height * 0.32) : 8
	// The middle of the time from the top.
	readonly property real middle: standing ? 23 : large ? em * cap / 2 : height / 2
	readonly property bool standing: shape === "standing"
	readonly property bool large: shape === "large"
	readonly property bool moving: turn.moving || hours.moving || minutes.moving

	// What stands on the page, and what stood there until midnight. Set by hand, not bound: yesterday's has to be known when the day has changed already.
	function told(t: date): var {
		const say = how => Qt.formatDateTime(t, how).replace(/\.$/, "");
		return { day: say("d"), week: [say("dddd"), say("ddd")], month: [say("MMMM"), say("MMM")] };
	}
	readonly property string date: Qt.formatDateTime(time, "yyyy-MM-dd")
	property var now: null
	property var was: null
	Component.onCompleted: was = now = told(time)
	onDateChanged: {
		if (!now) return;
		was = now; now = told(time);
		if (live) turn.from(0);
	}
	Spring { id: turn; to: 1; feel: Water.calm; epsilon: 0.004 }
	readonly property real part: Math.max(0, Math.min(1, turn.value))

	// The digits' and the names' own measures, to know the size that fits before anything is drawn.
	readonly property int gauge: 100
	Figure { id: like; visible: false; still: true; size: root.fitted }
	TextMetrics {
		id: zero
		font: Qt.font({
			family: Theme.clock, pixelSize: root.gauge, weight: Theme.clockWeight, features: ({ tnum: 1, lnum: 1 }),
			variableAxes: Theme.clockAxes
		})
		text: "0"
	}
	TextMetrics { id: dots; font: zero.font; text: ":" }
	readonly property real cap: zero.tightBoundingRect.height / gauge
	// The room of one digit: that of the widest (Roll).
	FontMetrics { id: cut; font: zero.font }
	readonly property real slot: {
		let w = zero.advanceWidth;
		for (let n = 1; n < 10; n++) w = Math.max(w, cut.advanceWidth(String(n)));
		return w / gauge;
	}
	readonly property real share: 4 * slot + dots.advanceWidth / gauge
	readonly property int fitted: large && width > 0 ? Math.min(size, Math.floor(width / share / Theme.figureGrow))
		: standing ? Math.min(size, Math.floor(29 / 2 / slot / Theme.figureGrow)) : size
	readonly property real em: like.font.pixelSize
	readonly property real gap: large ? Math.round(em * 0.3) : 10

	// `large` says how long it would like to be, not how long it became, or it would follow its own width.
	implicitWidth: standing ? 34 : large ? Math.ceil(size * Theme.figureGrow * share) + 2 : clock.width + gap + leaf.width
	implicitHeight: standing ? leaf.y + leaf.height : large ? leaf.y + leaf.height : 34
	Accessible.role: Accessible.StaticText
	Accessible.name: Qt.formatDateTime(time, "HH:mm, dddd d MMMM")

	// Digits stand by their own middle, not by that of their line.
	component Digits: Roll {
		property real at
		y: at - baselineOffset - (zero.tightBoundingRect.y + zero.tightBoundingRect.height / 2) * root.em / root.gauge
		height: implicitHeight
		font: like.font; color: root.ink; enabled: root.live
	}
	// On whole pixels, or the digits are blurred.
	Item {
		id: clock
		width: hours.width + (root.standing ? 0 : colon.width + minutes.width)
		x: root.standing || root.large ? Math.round((root.width - width) / 2) : 0
		Digits { id: hours; at: root.standing ? 10 : root.middle; text: Qt.formatDateTime(root.time, "HH") }
		Text {
			id: colon
			visible: !root.standing
			// In the middle of the digits' height.
			readonly property rect ink: dots.tightBoundingRect
			x: hours.width; y: root.middle - baselineOffset - (ink.y + ink.height / 2) * root.em / root.gauge
			text: ":"; font: like.font; color: root.soft
		}
		// The colon of a time that stands upright.
		Row {
			visible: root.standing
			anchors.horizontalCenter: parent.horizontalCenter
			y: root.middle - 1.75; spacing: 4
			Repeater { model: 2; Rectangle { width: 3.5; height: 3.5; radius: 1.75; color: root.ink } }
		}
		Digits {
			id: minutes; x: root.standing ? 0 : colon.x + colon.width
			at: root.standing ? 36 : root.middle
			text: Qt.formatDateTime(root.time, "mm")
		}
	}

	// The names whole where there is room for all of them, otherwise short.
	TextMetrics {
		id: names
		font: Qt.font({ family: Theme.font, pixelSize: root.gauge, weight: Font.Bold, variableAxes: Theme.fontAxes })
		text: root.now ? root.now.week[0] + " " + root.now.day + " " + root.now.month[0] : ""
	}
	readonly property int type: large ? Math.max(Theme.type.small, Math.round(em * 0.25)) : standing ? Theme.type.note : Theme.type.body
	readonly property int brief: large && (width <= 0 || names.advanceWidth * type / gauge + 1.8 * type <= width) ? 0 : 1

	component Word: Label {
		width: implicitWidth; elide: Text.ElideNone
		font.pixelSize: root.type; font.weight: Font.Bold
	}
	component Page: Rectangle {
		id: page
		property var told: null
		// Lighter as it lifts, so that its edge is seen over the next one.
		property real lifted: 0
		readonly property real pad: root.large ? Math.round(root.type * 0.75) : 8
		readonly property real space: Math.round(root.type * 0.32)
		width: root.standing ? 30 : month.x + month.width + pad
		height: root.standing ? 47 : root.large ? Math.round(root.type * 1.9) : 24
		radius: root.round
		color: Theme.mix(Theme.raised, Theme.accent, Theme.dim * (0.7 + lifted))
		Word {
			id: week
			text: page.told?.week[root.brief] ?? ""
			x: root.standing ? (page.width - width) / 2 : page.pad
			y: (root.standing ? 10 : page.height / 2) - height / 2
		}
		Word {
			id: day
			text: page.told?.day ?? ""; color: Theme.mark
			font.pixelSize: root.standing ? Theme.type.lead : root.type; font.features: ({ tnum: 1 })
			x: root.standing ? (page.width - width) / 2 : week.x + week.width + page.space
			y: (root.standing ? 23.5 : page.height / 2) - height / 2
		}
		Word {
			id: month
			text: page.told?.month[root.brief] ?? ""
			x: root.standing ? (page.width - width) / 2 : day.x + day.width + page.space
			y: (root.standing ? 37 : page.height / 2) - height / 2
		}
	}
	Item {
		id: leaf
		opacity: root.dated; visible: opacity > 0.01
		x: root.standing ? 2 : root.large ? Math.round((root.width - width) / 2) : clock.width + root.gap
		y: root.standing ? 57 : root.large ? Math.round(root.em * root.cap + root.gap) : (34 - height) / 2
		width: today.width; height: today.height
		Page { id: today; told: root.now }
		// Yesterday's, held at its upper edge, until it is out of the way.
		Page {
			visible: root.part < 1
			lifted: Math.min(1, root.part * 3)
			told: root.was
			opacity: Math.min(1, (1 - root.part) * 3)
			transform: Rotation { axis { x: 1; y: 0; z: 0 } angle: root.part * 100 }
		}
	}
}
