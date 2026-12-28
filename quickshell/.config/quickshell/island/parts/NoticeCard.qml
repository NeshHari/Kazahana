import QtQuick
import qs
import qs.seseragi
import qs.notices
import "../notices/said.mjs" as Said

// One notification: the program, the text, the picture, the progress and the buttons. Used
// where it hangs from the island ("flat") and in the list, which also sets whether it is
// chosen, read in full or being answered.
//   NoticeCard { width: 440; notice: Notices.current; flat: true; onDone: Notices.next() }
Press {
	id: root
	property var notice
	aloud: said.summary || said.body || ""
	property bool flat: false
	// In a list (notices/Slip.qml), which handles the presses. Without one, a press opens it and it goes.
	property bool led: false
	// The first of its program shows the program's icon and name; those below it do not.
	property bool headed: true
	property bool chosen: false
	property bool whole: false
	property bool answering: false
	// It came since the list was last looked at.
	property bool fresh: false
	// For "2 minutes ago"; with 0 no time is shown.
	property double now: 0
	property double when: 0
	// Width to keep free at the end of the first line.
	property real spare: 0
	// A dismissed notification is gone before its card is, so the card keeps the last
	// text in `said`.
	readonly property var fromIt: notice ? {
		app: Notices.appOf(notice), entry: notice.desktopEntry || "", icon: notice.appIcon || "", summary: notice.summary,
		body: notice.body,
		image: Said.uri(notice.image), badge: Said.uri(notice.appIcon), own: !!Said.own(notice.appName), urgent: Notices.urgent(notice),
		reply: notice.hasInlineReply, hint: notice.inlineReplyPlaceholder || "", share: Notices.share(notice),
		actions: notice.actions.filter(
			a => a.identifier !== "default" && a.identifier !== "inline-reply" && a.text
		).map(a => ({ text: a.text, action: a }))
	} : null
	property var said: ({
		app: "", entry: "", icon: "", summary: "", body: "", image: "", badge: "", own: false, urgent: false, reply: false, hint: "",
		share: -1, actions: []
	})
	// On the island the next notice takes over the same card: the first one's text fades out,
	// then the second's fades in. New text of the same notice does not fade.
	property var saidBy: null
	onFromItChanged: {
		if (!fromIt) return;
		if (flat && saidBy !== null && saidBy !== notice && ink > 0) { turn.to = 0; return; }
		take();
	}
	// The next one's text waits until the drop has almost reached its size.
	readonly property real ink: Math.max(0, (turn.value - 0.4) / 0.6)
	function take() { said = fromIt ?? said; saidBy = notice; }
	Spring {
		id: turn
		to: 1
		feel: to ? [0.28, 0] : [0.12, 0]
		epsilon: 0.01
		onValueChanged: if (to === 0 && value <= 0.4) { root.take(); velocity = 0; to = 1; }
	}
	readonly property bool urgent: said.urgent
	// A timer that is over, or an alarm: what it is for is read from across the room. `broad` is the width that takes.
	readonly property bool rings: flat && urgent && said.app === "Clock"
	readonly property real broad: rings ? Math.min(680, Math.ceil(name.advanceWidth) + edge + 14 + 28 + 8) : 0
	TextMetrics { id: name; font: summary.font; text: root.rings ? root.said.summary : "" }
	readonly property var actions: said.actions
	readonly property bool hasMore: summary.more || body.more
	// Not shown if it is only the program's icon again.
	readonly property string picture: said.image ? (said.image === face.found ? "" : said.image)
		: said.own || said.badge !== face.found ? said.badge : ""
	readonly property bool pictured: picture !== "" && small.status !== Image.Error
	readonly property Item field: reply.item?.input ?? null
	signal done()
	signal opened()
	signal away()
	signal answered(string text)
	signal answer()
	signal leave()
	signal acted(string word)

	// Once the program has been told, `current` may already be the next one, or none.
	function through(act: var) {
		const n = notice;
		act(n);
		if (flat && Notices.current === n) done();
	}
	function press(i: int) { const a = actions[i]; if (a && notice) through(() => { a.action.invoke(); root.acted(a.text); }); }

	readonly property int edge: 66
	// The buttons' colours: visible on a plain card, a chosen one and an urgent one.
	readonly property color under: urgent && flat ? Theme.mix(Theme.raised, Theme.red, 0.14) : Theme.raised
	readonly property color plate: Theme.mix(under, Theme.text, Theme.lightTheme ? 0.1 : 0.14)
	readonly property color glow: Theme.mix(under, Theme.text, Theme.lightTheme ? 0.19 : 0.25)
	implicitHeight: Math.max(headed ? 68 : 0, frame.visible ? frame.y + frame.height + 13 : 0, words.y + words.implicitHeight + 13)
	// On the island it fills the drop, whose corners are rounder than a card's (Bar.qml).
	radius: flat ? 14 : Theme.round.card
	// Also under the line that says how many wait behind it (panels/Notice.qml).
	readonly property real tail: flat && Notices.queue.length > 1 ? 20 : 0
	area.anchors.bottomMargin: -tail
	// The drop itself, also while that is still on its way to its size: what is coloured fills it, or its edge would
	// show beside the card as a second one.
	property rect drop: Qt.rect(0, 0, width, height + tail)
	readonly property rect ground: flat ? drop : Qt.rect(0, 0, width, height)
	// The drop cuts off whatever grows beyond it: there it only gives.
	scale: gives.value
	Spring {
		id: gives
		to: root.held ? root.flat ? 0.985 : 0.955 : root.area.containsMouse && !root.flat ? 1.015 : 1
		epsilon: 0.001
		feel: root.held ? Water.snap : Water.honey
	}
	rest: flat || led ? "transparent" : Theme.raised
	lit: flat ? "transparent" : !led ? Theme.surface : Theme.alpha(Theme.text, 0.035)
	onOther: if (led) away(); else notice?.dismiss()
	onPressed: {
		if (led) { opened(); return; }
		through(n => { if (!Notices.open(n)) Desk.close(); });
	}

	// An urgent one is red.
	Rectangle {
		x: root.ground.x; y: root.ground.y; width: root.ground.width; height: root.ground.height; radius: root.radius
		visible: root.urgent && root.flat; opacity: root.ink
		gradient: Gradient {
			GradientStop { position: 0; color: Theme.alpha(Theme.red, Theme.lightTheme ? 0.2 : 0.24) }
			GradientStop { position: 1; color: Theme.alpha(Theme.red, 0.05) }
		}
		border { width: 1.5; color: Theme.alpha(Theme.red, 0.6) }
	}
	// Under the pointer the whole drop lights up a little, urgent or not.
	Rectangle {
		x: root.ground.x; y: root.ground.y; width: root.ground.width; height: root.ground.height; radius: root.radius
		color: Theme.alpha(Theme.text, 0.05); opacity: near.value; visible: opacity > 0
		Spring { id: near; to: root.flat && root.area.containsMouse ? 1 : 0; feel: [0.24, 0]; epsilon: 0.01 }
	}
	// The highlight under the pointer, shared by the buttons.
	Honey { id: light; anchors.fill: parent; opacity: root.ink }
	Face {
		id: face; opacity: root.ink; x: 14; y: 14; visible: root.headed; width: 40
		app: root.said.app
		entry: root.said.entry
		icon: root.said.icon
		urgent: root.urgent
	}

	// The picture, small, on the right.
	Clip {
		id: frame
		opacity: root.ink
		x: parent.width - width - 14 - (root.led ? 0 : 28); y: root.spare ? 36 : 14
		width: 52; height: 52; radius: Theme.round.inner
		visible: root.pictured && !(root.whole && large.status === Image.Ready)
		color: Theme.surface
		Photo { id: small; anchors.fill: parent; shown: Qt.size(52, 52); source: root.picture }
	}

	Column {
		id: words
		opacity: root.ink; enabled: turn.to === 1
		readonly property real across: root.width - root.edge - 14
		readonly property real beside: across - (root.led ? 0 : 28) - (frame.visible ? frame.width + 12 : 0)
		x: root.edge; y: 11; width: across
		spacing: 2
		Row {
			height: 17; spacing: 6
			// The width left for the name, beside what follows it, the buttons and the picture.
			readonly property real room: words.across - root.spare - (root.led ? 66 : 28) - (
				frame.visible && !root.spare && !root.led ? 64 : 0
			)
				- (since.visible ? since.width + 6 : 0) - (hot.visible ? hot.width + 6 : 0) - (root.fresh ? 13 : 0)
			Label {
				visible: root.headed; height: parent.height
				text: Said.called(root.said.app)
				width: Math.min(implicitWidth, Math.max(60, parent.room))
				color: Theme.soft
				font { pixelSize: Theme.type.small; weight: Font.Medium }
			}
			Label {
				id: since; visible: root.now > 0; height: parent.height
				text: Said.ago(root.when, root.now)
				color: root.urgent ? Theme.soft : Theme.faint
				font.pixelSize: Theme.type.small
			}
			Row {
				id: hot
				visible: root.urgent; height: parent.height; spacing: 3
				Symbol { height: parent.height; text: "error"; size: 14; color: Theme.overUrgent }
				Label {
					height: parent.height
					text: "Urgent"
					color: Theme.overUrgent
					font { pixelSize: Theme.type.small; weight: Font.Medium }
				}
			}
			Rectangle {
				visible: root.fresh; anchors.verticalCenter: parent.verticalCenter; width: 7
				height: 7; radius: 3.5
				color: Theme.accent
			}
		}
		Words {
			id: summary
			visible: full !== ""; name: true
			size: root.rings ? Theme.type.figure : Theme.type.head
			width: words.beside
			full: root.said.summary
			lines: root.flat ? 2 : root.whole ? 4 : 1
			color: Theme.text
		}
		Words {
			id: body
			visible: full !== ""; marked: true
			width: words.beside; full: Said.tidy(root.said.body); lines: root.whole ? 16 : root.flat ? 4 : 2; color: Theme.soft
		}
		// The progress.
		Item {
			visible: root.said.share >= 0
			width: words.across - (root.led ? 0 : 28); height: 20
			Meter {
				stuff: "stream"
				anchors.verticalCenter: parent.verticalCenter; width: parent.width - 44
				value: root.said.share
				colour: root.urgent ? Theme.red : Theme.accent
			}
			Label {
				anchors.right: parent.right; height: parent.height
				text: Math.round(Math.max(0, root.said.share) * 100) + "%"
				color: Theme.soft
				font { pixelSize: Theme.type.small; features: ({ tnum: 1 }) }
			}
		}
		// The picture in full, while it is read.
		Item {
			visible: root.whole && large.status === Image.Ready
			width: words.across; height: visible ? big.height + 6 : 0
			Clip {
				id: big
				readonly property real ratio: large.implicitHeight > 0 ? large.implicitWidth / large.implicitHeight : 1
				y: 6; height: Math.min(170, words.across / ratio, large.implicitHeight); width: height * ratio
				radius: Theme.round.inner; color: Theme.surface
				Photo {
					id: large; anchors.fill: parent
					shown: Qt.size(words.across, 170)
					fillMode: Image.PreserveAspectFit
					source: root.whole && root.pictured ? root.picture : ""
				}
			}
		}
		Flow {
			visible: root.actions.length > 0 || root.said.reply && !root.answering
			width: words.across; topPadding: 7; bottomPadding: 1; spacing: 7
			Button {
				id: back
				visible: root.said.reply && !root.answering
				implicitHeight: 30
				text: "Reply"
				symbol: "reply"
				key: root.chosen ? "R" : ""
				primary: root.chosen || root.flat
				hero: false
				rest: root.plate; lit: primary ? pick : root.glow
				// In the accent colour it lies above the highlight, which fades out under it: its
				// dark text could not be read on the highlight.
				honey: primary ? null : light
				readonly property bool covers: primary && visible && area.containsMouse
				onCoversChanged: if (covers) light.over(back, Theme.alpha(root.glow, 0)); else light.off(back)
				onPressed: root.led ? root.answer() : Notices.answer(root.notice)
			}
			Repeater {
				model: root.actions
				Button {
					required property var modelData
					required property int index
					implicitHeight: 30; width: Math.min(implicitWidth, words.across)
					honey: light; rest: root.plate; lit: root.glow
					text: Said.short(modelData.text); key: root.chosen && index < 9 ? index + 1 : ""
					onPressed: root.press(index)
				}
			}
		}
		// The field for a reply.
		Loader {
			id: reply
			active: root.answering; visible: active
			width: words.across; height: active ? 47 : 0
			sourceComponent: Item {
				readonly property Item input: line.input
				Field {
					id: line
					y: 7; width: parent.width
					hint: root.said.hint || "Reply to " + (root.said.summary || Said.called(root.said.app)); symbol: "reply"
					onDone: if (text.trim()) root.answered(text.trim()); else root.leave()
					onLeave: root.leave()
					Component.onCompleted: input.forceActiveFocus()
				}
			}
		}
	}
	Press {
		visible: !root.led
		aloud: "Put it away"
		anchors { right: parent.right; rightMargin: 9; top: parent.top; topMargin: 7 }
		width: 26; height: 26
		area.anchors.margins: -3
		// On an urgent one's red the plain grey would be a patch.
		lit: root.urgent && root.flat ? Theme.alpha(Theme.text, 0.14) : Theme.hover
		onPressed: root.notice?.dismiss()
		Symbol { anchors.centerIn: parent; text: "close"; size: 16; color: Theme.soft }
	}
}
