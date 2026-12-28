import QtQuick
import qs
import qs.parts
import qs.seseragi

// One activity, as it stands in its drop beside the island: a round symbol, with its text beside
// it, or below it in the left bar.
Item {
	id: root
	property string kind: ""
	property bool upright: false
	// The longest it may get. The text is cut first, then an event's title goes, and in the end only
	// the symbol is left.
	property real room: 9999
	readonly property bool small: upright ? high > room : said !== "" && least > room
	readonly property real least: 50
		+ (kind === "music" ? Math.min(48, words.implicitWidth) : numbers ? digits.implicitWidth : words.implicitWidth)
	readonly property real spare: room - 50 - words.implicitWidth - 6
	readonly property bool named: !upright && !small && kind === "event" && spare > 44
	property bool hover: false
	// How much of a song's drop is awake: paused it is quieter.
	readonly property alias awake: plays.value
	// It is visible, so changes on it are animated. Before that they are not.
	property bool seen: true
	// Paused, and drawn more quietly.
	readonly property bool still: kind === "timer" && timer.still
	readonly property var battery: Activities.battery
	// Its data. When the activity is over, the last values stay until the drop has gone.
	readonly property var fresh: {
		const s = Activities.session, e = Activities.event;
		return { timer: Activities.timer, event: e ? { title: e.title, colour: e.colour, minutes: Activities.minutes } : null,
			session: s.on ? { left: s.left, total: s.total, pause: s.pause } : null,
			recorded: Activities.recording ? Activities.recorded : null };
	}
	property var kept: ({})
	// Later, once all of it is known: one part may end a moment before the others.
	onFreshChanged: if (seen) Qt.callLater(take); else take()
	function take() { const had = kept, next = {}; for (const k in fresh) next[k] = fresh[k] ?? had[k]; kept = next; }
	readonly property var timer: kept.timer ?? ({ left: 0, total: 1, over: false, still: false })
	readonly property var event: kept.event ?? ({ title: "", colour: "sky", minutes: 0 })
	readonly property var session: kept.session ?? ({ left: 0, total: 1, pause: false })
	readonly property string recorded: kept.recorded ?? "00:00"

	// The text, and `lines` for when it stands upright.
	readonly property string said: {
		const m = event.minutes;
		switch (kind) {
		case "music": return Music.title;
		case "timer": return timer.over ? "Time’s up" : Day.format(timer.left);
		case "session": return Math.ceil(root.session.left / 60) + " min";
		case "recording": return hover ? "Stop" : recorded;
		case "event": return m > 0 ? "in " + m + " min" : "now";
		case "low":
		case "charging": return Math.round(battery.part * 100) + "%";
		}
		return "";
	}
	readonly property var lines: twoLines(numbers)
	// From an hour on the hours and the minutes, or 1:02:03 would read as two minutes.
	function clock(time: string): var { const p = time.split(":"); return p.length > 2 ? [p[0] + "h", p[1]] : p; }
	function twoLines(numbers: bool): var {
		const m = event.minutes;
		switch (kind) {
		case "timer": return !numbers ? ["Up"] : clock(Day.format(timer.left));
		case "session": return [String(Math.ceil(root.session.left / 60)), "min"];
		case "recording": return !numbers ? ["Stop"] : clock(recorded);
		case "event": return m > 0 ? [String(m), "min"] : ["now"];
		case "low":
		case "charging": return [said];
		}
		return [];
	}
	// The colour its drop takes on.
	readonly property string tint: kind === "recording" || kind === "low" ? "red"
		: kind === "timer" && timer.over || kind === "mic" ? "peach" : kind === "charging" ? "green" : ""
	function tinted(c: color): color { return tint ? Theme.mix(c, Theme[tint], Theme.lightTheme ? 0.17 : 0.2) : c; }
	// The same colour for its words and signs, readable on that ground, also under the pointer.
	readonly property color loud: tint ? Theme.readable(Theme[tint], 4.5, [tinted(Theme.base), tinted(Theme.hover)]) : Theme.text
	readonly property bool numbers: ["timer", "recording"].includes(kind) && !(kind === "timer" && timer.over)
		&& !(kind === "recording" && hover)
	// A recording is as long with "Stop" as with its time: if it shrank, its end would slip from under the pointer,
	// and it would go back and forth.
	readonly property real high: 34 + (kind === "music" ? 34 : kind === "recording" ? 33 : lines.length ? lines.length * 14 + 5 : 0)
	readonly property real length: small ? 34 : upright ? high
		: said === "" ? 34
			: 36 + (named ? title.width + 6 : 0)
				+ (numbers ? digits.implicitWidth : kind === "recording" ? Math.max(digits.implicitWidth, words.width) : words.width) + 14

	// Between numbers and words, from one song to the next, and to the symbol alone: the old is gone
	// before the new can be read.
	Spring { id: worded; to: root.numbers ? 0 : 1; feel: Water.snap; epsilon: 0.01; enabled: root.seen }
	Spring { id: roomy; to: root.small ? 0 : 1; feel: Water.snap; epsilon: 0.01; enabled: root.seen }
	Spring { id: titled; to: root.named ? 1 : 0; feel: Water.snap; epsilon: 0.01; enabled: root.seen }
	Spring { id: plays; to: Activities.playing ? 1 : 0; feel: Water.snap; epsilon: 0.01; enabled: root.seen }
	property string count: ""
	property string word: ""
	Spring {
		id: read
		to: root.kind === "music" && root.seen && root.said !== "" && root.word !== root.said ? 0 : 1
		feel: [0.14, 0]
		epsilon: 0.01
		onSettled: if (!to) root.word = root.said
	}
	function write() {
		// The last song stays until its drop has gone.
		if (kind === "music" && said === "") return;
		if (numbers) count = said; else if (kind !== "music" || !seen || !word) word = said;
	}
	onSaidChanged: write()
	onKindChanged: write()
	onNumbersChanged: write()
	onSeenChanged: write()
	Component.onCompleted: { take(); write(); }

	Item {
		id: round
		width: 34; height: 34
		Item {
			visible: root.kind === "music"
			anchors.fill: parent
			Cover { anchors.centerIn: parent; width: 22; height: 22; radius: 11; source: Music.art; opacity: 0.35 + 0.65 * plays.value }
			Symbol {
				anchors.centerIn: parent; opacity: 1 - plays.value
				scale: 0.6 + 0.4 * opacity
				visible: opacity > 0.01
				text: "pause"
				size: 16
			}
		}
		Item {
			visible: root.kind === "timer" || root.kind === "session"
			anchors.fill: parent
			readonly property bool pause: root.kind === "session" && root.session.pause
			readonly property color ink: root.kind === "session" ? (pause ? Theme.write("sky") : Theme.green)
				: root.timer.over ? root.loud : root.timer.still ? Theme.soft : Theme.mark
			// In 80 steps, so that the ring is not drawn again for a change too small to see.
			Ringlet {
				anchors.centerIn: parent; colour: parent.ink
				tide: root.kind === "session"; ebbs: parent.pause
				on: root.kind === "timer" && !root.timer.still && !root.timer.over; last: on && root.timer.left <= 10
				value: {
					const s = root.session, left = s.left / Math.max(1, s.total),
						v = root.kind === "session" ? (s.pause ? left : 1 - left) : root.timer.over ? 1
							: root.timer.left / Math.max(1, root.timer.total);
					return Math.ceil(v * 80) / 80;
				}
			}
			Symbol {
				anchors.centerIn: parent
				size: 14
				color: parent.ink
				text: root.kind === "timer" ? (root.timer.over ? "notifications_active" : root.timer.still ? "pause" : "timer")
					: parent.pause ? "coffee" : "self_improvement"
			}
		}
		Item {
			visible: root.kind === "recording"
			anchors.fill: parent
			Rectangle { anchors.centerIn: parent; width: 22; height: 22; radius: 11; color: Theme.alpha(Theme.red, 0.22) }
			Rectangle {
				anchors.centerIn: parent; width: 10; height: 10; color: root.loud
				radius: soft.value
				Spring { id: soft; to: root.hover ? 2.5 : 5; feel: Water.snap; epsilon: 0.05 }
			}
		}
		Symbol {
			visible: root.kind === "event"; anchors.centerIn: parent
			size: 18
			text: "event"
			color: Theme.write(root.event.colour ?? "sky")
		}
		// A program has it open, but hears nothing while it is muted.
		Symbol {
			visible: root.kind === "mic"; anchors.centerIn: parent; size: 18
			text: Activities.silenced ? "mic_off" : "mic"; color: Activities.silenced ? Theme.soft : root.loud
		}
		Battery {
			visible: root.kind === "low" || root.kind === "charging"; anchors.centerIn: parent
			anchors.horizontalCenterOffset: root.upright ? 0 : 3
			upright: root.upright
			part: root.battery.part
			charging: root.battery.charging
		}
	}
	// Beside it.
	Label {
		id: title
		opacity: titled.value * roomy.value; visible: !root.upright && opacity > 0.01
		x: 34; height: 34; width: Math.min(implicitWidth, 140, Math.max(0, root.spare))
		text: root.event.title ?? ""; color: Theme.text
	}
	Label {
		id: words
		opacity: Math.max(0, worded.value * 2 - 1) * roomy.value * read.value; visible: !root.upright && opacity > 0.01 && text !== ""
		x: aside.value
		Spring {
			id: aside
			to: root.named ? title.x + title.width + 6 : root.kind === "low" || root.kind === "charging" ? 39
				: root.kind === "recording" ? 36 + Math.max(0, digits.implicitWidth - words.width) / 2 : 36
			feel: Water.flow
			enabled: root.seen && root.kind !== "recording"
		}
		height: 34; width: Math.min(implicitWidth, 160, Math.max(0, root.room - 50))
		text: root.word
		color: root.tint ? root.loud : root.kind === "event" ? Theme.soft : Theme.text
		font {
			pixelSize: Theme.type.body
			weight: root.kind === "music" || root.kind === "event" ? Font.Normal : Font.Medium
			features: ({ tnum: 1 })
		}
	}
	Figure {
		id: digits; opacity: Math.max(0, 1 - worded.value * 2) * roomy.value
		visible: !root.upright && opacity > 0.01; x: 36; height: 34
		size: Theme.type.lead
		text: root.count
		color: root.tint ? root.loud : root.still ? Theme.soft : Theme.text
	}
	// Below it.
	Column {
		opacity: roomy.value; visible: root.upright && opacity > 0.01
		// "Stop" stands in the middle of the two lines of the time.
		y: root.kind === "recording" && worded.value >= 0.5 ? 38 : 31; width: 34
		Repeater {
			model: root.upright ? 2 : 0
			Item {
				id: line
				required property int index
				readonly property string now: root.twoLines(worded.value < 0.5)[index] ?? ""
				// A line that goes keeps its text until it has faded.
				property string text: ""
				onNowChanged: if (now) text = now
				Component.onCompleted: text = now
				Spring { id: there; to: line.now ? 1 : 0; feel: Water.snap; epsilon: 0.01; enabled: root.seen }
				opacity: root.kind !== "recording" && root.kind !== "timer" ? there.value : now ? Math.abs(worded.value * 2 - 1) : 0
				visible: opacity > 0.01
				readonly property bool number: /^\d+$/.test(text)
				width: 34; height: 14
				Figure {
					visible: line.number; anchors.fill: parent
					horizontalAlignment: Text.AlignHCenter
					size: Theme.type.body
					text: line.text
					color: root.tint ? root.loud : line.index || root.still ? Theme.soft : Theme.text
				}
				Label {
					visible: !line.number; anchors.fill: parent
					horizontalAlignment: Text.AlignHCenter
					font.pixelSize: Theme.type.note
					font.weight: Font.Medium
					text: line.text
					color: root.tint ? root.loud : Theme.soft
				}
			}
		}
	}
}
