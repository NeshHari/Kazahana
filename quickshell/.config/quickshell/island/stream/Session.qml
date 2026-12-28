import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi
import "../tasks.mjs" as Todo
import "../words.mjs" as Words

// The focus session as a large ring, the to-do it is for, the week in bars, and the
// habits with a dot for each day. The session itself runs in the singleton Session
// (../Session.qml), also while this is closed; the habits are in Habits.qml.
Widget {
	id: root
	insideWidth: 752; insideHeight: 396
	wants: writing ? field.input : root
	readonly property int today: Day.today
	readonly property int monday: today - Words.weekday(today)
	readonly property var lengths: [15, 25, 50, 90]
	readonly property color light: Session.pause ? Theme.hue("sky") : Theme.accent
	property string armed: ""
	// "", "new" or "edit".
	property string writing: ""
	// The chosen habit, and the day of this week that its number key ticks.
	property int row: 0
	property int dayAt: Words.weekday(today)
	onTodayChanged: dayAt = Words.weekday(today)
	onLiveChanged: if (!live) { armed = ""; dayAt = Words.weekday(today); ticked = 0; }
	// The to-do ticked off here last, while that can still be undone.
	property double ticked: 0
	readonly property var finished: { const t = Day.todo(ticked); return t?.done && !Session.task ? t : null; }
	// Whether U takes back that tick, or else the last change to a habit.
	property bool latest: false
	readonly property int steps: Habits.before.length
	onStepsChanged: latest = false
	// For tests: where the two highlights of the length buttons are, and what is under them.
	says: ({
		work: Session.work, moving: near.moving || picked.moving, near: near.under?.text ?? "", picked: picked.under?.text ?? "",
		x: picked.pour.headX, wide: picked.pour.headW * 2
	})
	readonly property var habits: Habits.all
	readonly property var habit: habits[row] ?? null
	onHabitsChanged: row = Math.max(0, Math.min(row, habits.length - 1))
	keys: writing ? [["Enter", writing === "new" ? "Add" : "Change"], ["Esc", "Back"]]
		: [
			...(
				Session.on ? [
					["Space", Session.held ? "Go on" : "Pause"], ...(Session.pause ? [["W", "5 more min of work"]] : [["S", "Break"]]), ["+", "5 more min"]
				]
				: [["← → + −", "Length"]]
			),
			...(habits.length ? [[habits.length > 1 ? "1 – " + habits.length : "1", "Habit"]] : []),
			...(habits.length && Words.weekday(today) ? [["Shift ← →", "Day"]] : []), ...(habits.length > 1 ? [["↑ ↓", "Choose"]] : []),
			...(steps || finished ? [["U", "Undo"]] : []), ...(armed ? [["Esc", "Back"]] : [])]

	Timer { id: disarm; interval: 3000; onTriggered: root.armed = "" }
	// Start and Stop swap under the pointer, so clicks are ignored until a double click
	// would be over.
	property double turned: 0
	Connections {
		target: Session
		function onOnChanged() { root.turned = Date.now(); }
		function onPauseChanged() { root.turned = Date.now(); }
	}
	function calm(act) { if (Date.now() - turned >= Click.sure) act(); }
	function tick() { if (Session.task) { const id = Session.task.id; turned = Date.now(); Day.tick(id); ticked = id; latest = true; } }
	function untick() { if (finished) { turned = Date.now(); Day.tick(ticked); ticked = 0; } }
	function takeBack() { if (finished && (latest || !steps)) untick(); else Habits.takeBack(); }
	// A double click counts as one press, so that it cannot confirm what it just asked.
	function press(what: string, act) { if (!Click.again(what, Click.sure)) act(); }
	function twice(what: string, act) { if (armed === what) { armed = ""; act(); } else { armed = what; disarm.restart(); } }
	function stop() {
		if (Session.on) {
			if (Session.pause || Session.total - Session.left < 30) Session.stop();
			else twice("stop", () => Session.stop());
		}
	}
	function choose(by: int) {
		const at = lengths.findIndex(l => l >= Session.work),
			n = lengths[at] === Session.work ? at + by : by > 0 ? (at < 0 ? lengths.length - 1 : at) : (at < 0 ? lengths.length : at) - 1;
		pickLength(lengths[Math.max(0, Math.min(lengths.length - 1, n))]);
	}
	function pickLength(minutes: int) { Session.want({ work: minutes, rest: Math.round(minutes / 5) }); }
	function nextBreak() { const all = [3, 5, 10, 15, 20]; Session.want({ rest: all.find(r => r > Session.rest) ?? all[0] }); }
	// The next to-do of today; after the last one, none.
	function another() {
		const all = Day.due, n = all.findIndex(t => t.id === Session.task?.id) + 1;
		Session.want({ task: all[n]?.id ?? 0 });
	}
	function write(what: string) {
		if (what === "new" && habits.length >= Habits.most || what === "edit" && !habit) return;
		armed = ""; writing = what;
		field.text = what === "edit" ? habit.name : "";
		field.input.forceActiveFocus();
	}
	function leave() { writing = ""; field.text = ""; root.forceActiveFocus(); }
	function done() {
		if (field.text.trim()) {
			if (writing === "new") { Habits.add(field.text); row = habits.length - 1; } else Habits.rename(habit.id, field.text);
		}
		leave();
	}
	function toss() { if (habit) { const h = habit; twice("habit" + h.id, () => Habits.toss(h.id)); } }

	Keys.onEscapePressed: e => { if (writing) leave(); else if (armed) armed = ""; else e.accepted = false; }
	Keys.onPressed: e => {
		if (writing) {
			e.accepted = false;
			return;
		}
		if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return;
		e.accepted = true;
		const side = e.key === Qt.Key_Left || e.key === Qt.Key_H ? -1 : e.key === Qt.Key_Right || e.key === Qt.Key_L ? 1 : 0,
			n = e.key - Qt.Key_1;
		if (side && e.modifiers & Qt.ShiftModifier) { dayAt = Math.max(0, Math.min(Words.weekday(today), dayAt + side)); return; }
		if (side) { if (!Session.on) choose(side); return; }
		if (along(e.key)) { row = Math.max(0, Math.min(habits.length - 1, row + along(e.key))); armed = ""; return; }
		if (e.isAutoRepeat) return;
		if (n >= 0 && n < 9) { if (habits[n]) { row = n; Habits.tick(habits[n].id, monday + dayAt); } return; }
		switch (e.key) {
		case Qt.Key_Space: Session.toggle(); break;
		case Qt.Key_Return: case Qt.Key_Enter: if (habit) Habits.tick(habit.id, monday + dayAt); break;
		case Qt.Key_S: Session.skip(); break;
		case Qt.Key_X: stop(); break;
		case Qt.Key_W: Session.again(); break;
		case Qt.Key_Plus: case Qt.Key_Equal: if (Session.on) Session.more();
		else Session.want({ work: Math.min(180, Session.work + 5) });
		break;
		case Qt.Key_Minus: if (!Session.on) Session.want({ work: Math.max(5, Session.work - 5) }); break;
		case Qt.Key_B: if (!Session.on) nextBreak(); break;
		case Qt.Key_T: another(); break;
		case Qt.Key_C: tick(); break;
		case Qt.Key_D: Session.want({ deep: !Session.deep }); break;
		case Qt.Key_N: case Qt.Key_A: write("new"); break;
		case Qt.Key_E: write("edit"); break;
		case Qt.Key_Delete: case Qt.Key_Backspace: toss(); break;
		case Qt.Key_U: takeBack(); break;
		default: e.accepted = false;
		}
	}

	// A small button: a word or a symbol, and its key.
	component Small: Press {
		id: small
		property string says: ""
		aloud: says
		property string symbol: ""
		property string cap: ""
		// Closer together, where there is little room.
		property bool tight: false
		width: both.implicitWidth + (tight ? 7 : 14); height: 22
		// Easier to hit: 3 px more above and below.
		area.anchors { topMargin: -3; bottomMargin: -3 }
		Row { id: both; anchors.centerIn: parent; spacing: small.tight ? 3 : 5
			Symbol { visible: small.symbol !== ""; height: 22; text: small.symbol; size: 15; color: Theme.soft }
			Label { visible: small.says !== ""; height: 22; text: small.says; color: Theme.soft; font.pixelSize: Theme.type.small }
			KeyCap { visible: text !== ""; anchors.verticalCenter: parent.verticalCenter; text: small.cap; ink: Theme.soft } }
	}

	// --- The session.
	// The controls from before the start fade out before those of a running session fade in.
	Spring { id: runs; to: Session.on ? 1 : 0; feel: Water.still; epsilon: 0.004 }
	readonly property real early: Math.max(0, 1 - runs.value * 2)
	readonly property real late: Math.max(0, runs.value * 2 - 1)
	Card {
		width: 300; height: root.insideHeight; pad: 16
		FocusRing {
			x: (parent.width - width) / 2; y: -2; width: 212
			// Work is gathered, the break runs out: before the start there is nothing in it yet.
			kind: "tide"; ebbs: Session.pause; live: root.live
			on: Session.on && !Session.held; hero: !Session.pause; colour: root.light
			value: { const left = Session.left / Math.max(1, Session.total); return !Session.on ? 0 : Session.pause ? left : 1 - left; }
			Column {
				anchors.centerIn: parent; width: 150
				Label {
					width: parent.width; height: 20
					horizontalAlignment: Text.AlignHCenter
					color: Theme.readable(root.light, 4.5)
					font.weight: Font.Medium
					text: Session.held ? "Paused" : Session.pause ? "Break" : Session.on ? "Focus" : "Ready"
				}
				Figure {
					width: parent.width; height: 52
					horizontalAlignment: Text.AlignHCenter
					size: Theme.type.large
					text: Day.format(Session.on ? Session.left : Session.work * 60)
					color: Session.held ? Theme.soft : Theme.text
				}
				Small {
					visible: !Session.on; anchors.horizontalCenter: parent.horizontalCenter
					says: "then a break of " + Session.rest + " min"
					cap: "B"
					onPressed: root.nextBreak()
				}
				Label {
					visible: Session.on; width: parent.width; height: 22
					horizontalAlignment: Text.AlignHCenter
					color: Theme.soft
					font.pixelSize: Theme.type.small
					text: Session.held ? "Space to go on" : "until " + Qt.formatTime(new Date(Session.run?.end ?? 0), "HH:mm")
				}
			}
		}
		// Five minutes less or more. A running session has a +5 button below instead.
		component Five: Press {
			id: five
			property int by: 5
			visible: opacity > 0; opacity: root.early; y: 204; width: 34; height: 34
			objectName: by < 0 ? "less" : "longer"
			aloud: by < 0 ? "Five minutes less" : "Five minutes more"
			onPressed: Session.want({ work: Math.max(5, Math.min(180, Session.work + by)) })
			Symbol { anchors.centerIn: parent; text: five.by < 0 ? "remove" : "add"; size: 19; color: Theme.soft }
		}
		Five { by: -5 }
		Five { x: parent.width - width }
		// The sessions up to the long break.
		Row {
			anchors.horizontalCenter: parent.horizontalCenter; y: 218; spacing: 7
			Repeater {
				model: Session.rounds
				Rectangle {
					id: round
					required property int index
					readonly property int full: Session.doneToday && Session.doneToday % Session.rounds === 0 && Session.pause
						? Session.rounds
						: Session.doneToday % Session.rounds
					readonly property bool now: index === full && Session.on && !Session.pause
					Spring { id: wide; to: round.now ? 20 : 7; feel: Water.drop }
					width: wide.value; height: 7; radius: 3.5
					color: index < full ? Theme.accent : now ? Theme.alpha(Theme.accent, 0.5) : Theme.alpha(Theme.text, 0.13)
				}
			}
		}
		Item {
			y: 236; width: parent.width; height: 44
			Label {
				width: parent.width; height: 24
				horizontalAlignment: Text.AlignHCenter
				text: Session.task?.name ?? root.finished?.name ?? (Day.due.length ? "For nothing in particular" : "Nothing is due today")
				font { pixelSize: Theme.type.lead; weight: Font.Medium }
				color: Session.task ? Theme.text : Theme.soft
			}
			Honey { id: aims; anchors.fill: parent }
			Row {
				anchors.horizontalCenter: parent.horizontalCenter; y: 23
				Small {
					honey: aims
					visible: Day.due.length > 0
					says: Session.task || root.finished ? "Another" : "Choose a to-do"
					cap: "T"
					onPressed: root.calm(root.another)
				}
				Small { honey: aims; visible: Session.task !== null; says: "It is done"; cap: "C"; onPressed: root.calm(root.tick) }
				Small {
					honey: aims
					visible: root.finished !== null
					symbol: "undo"
					says: "Not done yet"
					cap: root.latest || !root.steps ? "U" : ""
					onPressed: root.calm(root.untick)
				}
			}
		}
		// The lengths, or, while it runs, how many notices are waiting.
		Honey { id: near; anchors.fill: lengthRow; visible: lengthRow.visible; opacity: root.early }
		Honey { id: picked; anchors.fill: lengthRow; visible: lengthRow.visible; opacity: root.early }
		Row {
			id: lengthRow
			visible: opacity > 0; opacity: root.early
			y: 285; spacing: 5
			Repeater {
				model: root.lengths
				Button {
					required property int modelData
					width: 38
					implicitHeight: 32
					text: modelData
					honey: near
					choice: picked
					chosen: Session.work === modelData
					onPressed: root.pickLength(modelData)
				}
			}
			Button {
				width: 96
				implicitHeight: 32
				symbol: "center_focus_strong"
				text: "Deep"
				key: "D"
				honey: near
				chosen: Session.deep
				onPressed: Session.want({ deep: !Session.deep })
			}
		}
		Small {
			visible: Session.pause; anchors.horizontalCenter: parent.horizontalCenter; y: 292
			says: "5 more min of work"
			cap: "W"
			onPressed: if (!Click.again("more work")) Session.again()
			area.onDoubleClicked: { }
		}
		Row {
			visible: Session.on && !Session.pause; opacity: root.late
			anchors.horizontalCenter: parent.horizontalCenter; y: 292; height: 24; spacing: 6
			Symbol { height: 24; size: 16; text: Session.hushes ? "notifications_paused" : "notifications"; color: Theme.soft }
			Label {
				height: 24
				color: Theme.soft
				font.pixelSize: Theme.type.small
				text: !Session.hushes ? "Notices come through"
					: Session.came ? Session.came + (Session.came === 1 ? " notice waits" : " notices wait") : "Quiet until the break"
			}
		}
		Button {
			visible: opacity > 0; opacity: root.early; y: 326; width: parent.width
			implicitHeight: 40
			primary: true
			symbol: "play_arrow"
			text: "Start"
			key: "Space"
			onPressed: root.calm(Session.toggle)
		}
		Honey { id: during; anchors.fill: parent; visible: root.late > 0; opacity: root.late }
		Row {
			visible: opacity > 0; opacity: root.late
			y: 326; spacing: 5
			readonly property bool sure: root.armed === "stop"
			Button {
				objectName: "stop"
				honey: during
				width: parent.sure ? 222 : 80
				implicitHeight: 40
				armed: parent.sure
				text: parent.sure ? "Again to stop, it counts" : "Stop"
				key: parent.sure ? "" : "X"
				onPressed: root.calm(() => root.press("stop", root.stop))
				area.onDoubleClicked: { }
			}
			Button {
				objectName: "go on"
				aloud: "No, go on"
				honey: during
				visible: parent.sure; width: 40
				implicitHeight: 40
				symbol: "close"
				onPressed: root.armed = ""
			}
			Button {
				honey: during
				visible: !parent.sure; width: 85
				implicitHeight: 40
				primary: true
				hero: Session.held
				symbol: Session.held ? "play_arrow" : "pause"
				text: Session.held ? "Go on" : "Pause"
				onPressed: root.calm(() => { if (!Click.again("hold")) Session.toggle(); })
				area.onDoubleClicked: { }
			}
			Button {
				honey: during
				visible: !parent.sure; width: 48
				implicitHeight: 40
				symbol: Session.pause ? "self_improvement" : "coffee"
				aloud: Session.pause ? "Back to work" : "Break"
				key: "S"
				onPressed: root.calm(Session.skip)
			}
			Button { honey: during; visible: !parent.sure; width: 40; implicitHeight: 40; text: "+5"; onPressed: root.calm(Session.more) }
		}
	}

	// --- The week.
	Card {
		x: 312; width: 440; height: 158; wave: 1; pad: 14; title: "This week"; symbol: "bar_chart"
		readonly property var each: {
			const all = {};
			for (let i = 0; i < 7; i++) all[root.monday + i] = Session.log[root.monday + i]?.[0] ?? 0;
			all[root.today] = Session.secondsToday;
			return Todo.columns(all, root.today);
		}
		readonly property real most: Math.max(3600, ...each)
		readonly property real sum: each.reduce((a, b) => a + b, 0)
		id: week
		Column {
			width: 188; y: -2
			Figure { height: 38; text: Todo.lasted(Session.secondsToday - Session.secondsToday % 60); size: Theme.type.figure }
			Label {
				height: 19; width: parent.width
				color: Theme.soft
				text: "today" + (Session.doneToday ? ", " + Session.doneToday + (Session.doneToday === 1 ? " session" : " sessions") : "")
			}
			Label { height: 19; width: parent.width; color: Theme.soft; text: Todo.lasted(week.sum - week.sum % 60) + " this week" }
			Label {
				topPadding: 8
				width: parent.width
				color: Theme.soft
				font { pixelSize: Theme.type.small; weight: Font.Medium }
				text: Todo.kindly(d => d === root.today ? Session.secondsToday >= 60 : (Session.log[d]?.[0] ?? 0) >= 60, root.today)
			}
		}
		Row {
			x: parent.width - width; y: -22; height: 128; spacing: 8
			Repeater {
				model: 7
				Item {
					id: bar
					required property int index
					readonly property bool now: index === Words.weekday(root.today)
					readonly property real part: week.each[index] / week.most
					width: 22; height: 128
					Spring { id: high; to: bar.part * 104; feel: Water.flow }
					Rectangle {
						y: 106 - height; width: 22; height: Math.max(4, high.value)
						radius: Math.min(6, height / 2)
						color: bar.now ? Theme.mark : bar.part ? Theme.alpha(Theme.text, 0.28) : Theme.alpha(Theme.text, 0.09)
					}
					Label {
						y: 110; width: 22; height: 18
						horizontalAlignment: Text.AlignHCenter
						text: "MTWTFSS"[bar.index]
						font { pixelSize: Theme.type.note; weight: bar.now ? Font.DemiBold : Font.Normal }
						color: bar.now ? Theme.text : Theme.soft
					}
				}
			}
		}
	}

	// --- Habits.
	Card {
		id: card
		x: 312; y: 168; width: 440; height: 228; wave: 2; pad: 12; title: "Habits"; symbol: "potted_plant"
		readonly property real dots: 221
		readonly property real step: 24
		readonly property int tall: 29
		Honey { id: tools; anchors.fill: parent; visible: !root.writing }
		Row {
			visible: !root.writing
			// Between the title and the days, or at the edge while there are none.
			x: (root.habits.length ? card.dots - 2 : parent.width) - width; y: -29
			Small {
				tight: true
				objectName: "new habit"
				honey: tools
				visible: root.habits.length < Habits.most
				symbol: "add"
				cap: "N"
				onPressed: root.write("new")
			}
			Small { tight: true; honey: tools; visible: root.habits.length > 0; symbol: "edit"; cap: "E"; onPressed: root.write("edit") }
			Small {
				tight: true
				honey: tools
				visible: root.habits.length > 0
				symbol: "delete"
				cap: "Del"
				onPressed: root.press("habit", root.toss)
				area.onDoubleClicked: { }
			}
		}
		// Undoes the last change to the habits.
		Press {
			objectName: "undo"
			aloud: "Undo"
			visible: !root.writing && Habits.before.length > 0
			anchors { right: parent.right; rightMargin: -4 }
			y: -30; width: 26; height: 26
			onPressed: Habits.takeBack()
			Symbol { anchors.centerIn: parent; text: "undo"; size: 17; color: Theme.soft }
		}
		// The day that a number key ticks: a soft column that moves from day to day.
		Repeater {
			id: days
			model: 7
			Item { required property int index; x: card.dots + index * card.step; y: -26; width: card.step; height: 26 + table.height }
		}
		Honey {
			visible: root.habits.length > 0
			under: days.count > root.dayAt ? days.itemAt(root.dayAt) : null
			colour: Theme.alpha(Theme.accent, 0.1)
		}
		Row {
			visible: root.habits.length > 0
			x: card.dots; y: -24; opacity: 1 - sheet.value
			Repeater {
				model: 7
				Label {
					required property int index
					width: card.step; height: 20
					horizontalAlignment: Text.AlignHCenter
					text: "MTWTFSS"[index]
					font { pixelSize: Theme.type.note; weight: index === root.dayAt ? Font.DemiBold : Font.Normal }
					color: index === root.dayAt ? Theme.text : Theme.soft
				}
			}
		}
		Honey { id: rowLit; anchors.fill: parent; visible: root.habits.length > 0 }
		// A new habit pushes the others down; a deleted one lets them close up.
		Stays { id: stays; items: root.habits; live: root.live }
		Column { id: table; width: parent.width; Repeater {
			model: ScriptModel { values: stays.all }
			Stay { id: stay; tall: line.longer && root.habits.length < 6 ? 36 : card.tall; Item {
				id: line
				readonly property int index: stay.at
				// Kept while a deleted row fades out.
				property int number: 0
				onIndexChanged: if (index >= 0) number = index
				Component.onCompleted: number = Math.max(0, index)
				readonly property var h: stay.item ?? { id: 0, name: "", hue: "green", days: [] }
				Lies { of: rowLit; on: line.index === root.row; colour: Theme.alpha(Theme.text, 0.05) }
				readonly property int run: Todo.streak(d => h.days.includes(d), root.today)
				readonly property bool sure: root.armed === "habit" + h.id
				width: parent.width; height: stay.room
				// A click chooses it, a double click renames it, and its number ticks the day, as the key does.
				MouseArea {
					anchors.fill: parent
					cursorShape: Qt.PointingHandCursor
					onClicked: root.row = line.index
					onDoubleClicked: { root.row = line.index; root.write("edit"); }
				}
				MouseArea {
					z: 1; width: 30; height: parent.height
					Accessible.role: Accessible.CheckBox; Accessible.name: line.h.name; Accessible.checkable: true
					Accessible.checked: line.h.days.includes(root.monday + root.dayAt)
					Accessible.onPressAction: Habits.tick(line.h.id, root.monday + root.dayAt)
					cursorShape: Qt.PointingHandCursor
					onClicked: {
						root.row = line.index;
						if (!Click.again("habit " + line.h.id)) Habits.tick(line.h.id, root.monday + root.dayAt);
					}
					onDoubleClicked: { }
				}
				Rectangle {
					x: 6; anchors.verticalCenter: parent.verticalCenter; width: 19; height: 19
					radius: 6
					color: Theme.alpha(Theme.hue(line.h.hue), 0.18)
					Label {
						anchors.centerIn: parent
						text: line.number + 1
						font { pixelSize: Theme.type.note; weight: Font.Medium }
						color: Theme.write(line.h.hue)
					}
				}
				// The question takes the place of the name and the days.
				Label {
					id: called; visible: !line.sure && !line.longer; x: 34; width: card.dots - x - 8
					height: parent.height
					text: line.h.name
				}
				// A name that is too long for one line gets two small ones.
				readonly property bool longer: called.implicitWidth > called.width
				Label {
					visible: !line.sure && line.longer; x: 34; width: called.width
					height: parent.height
					text: line.h.name
					wrapMode: Text.Wrap
					maximumLineCount: 2
					lineHeight: 0.86
					font.pixelSize: Theme.type.small
				}
				Repeater {
					model: 7
					Item {
						id: dot
						required property int index
						readonly property int day: root.monday + index
						readonly property bool on: line.h.days.includes(day)
						visible: !line.sure; x: card.dots + index * card.step; width: card.step; height: line.height
						Spring { id: full; to: dot.on ? 1 : 0; feel: Water.drop; epsilon: 0.004 }
						Rectangle {
							anchors.centerIn: parent; width: 15; height: 15; radius: 7.5
							color: "transparent"
							border { width: 1.4; color: Theme.alpha(Theme.text, dot.day > root.today ? 0.1 : 0.26) }
						}
						Rectangle {
							anchors.centerIn: parent; width: 17; height: 17; radius: 8.5
							scale: Math.max(0, full.value)
							visible: scale > 0.01
							color: Theme.hue(line.h.hue)
						}
						MouseArea {
							anchors.fill: parent
							enabled: dot.day <= root.today
							cursorShape: Qt.PointingHandCursor
							onClicked: {
								root.row = line.index;
								if (!Click.again("dot " + line.h.id + " " + dot.day)) Habits.tick(line.h.id, dot.day);
							}
							onDoubleClicked: { }
						}
					}
				}
				Label {
					x: parent.width - width - 6; width: 24; height: parent.height
					visible: line.run > 1
					horizontalAlignment: Text.AlignRight
					text: line.run
					color: Theme.write(line.h.hue)
					font { pixelSize: Theme.type.small; weight: Font.DemiBold; features: ({ tnum: 1 }) }
				}
				Button {
					id: tosses; visible: line.sure
					armed: true
					x: 34; anchors.verticalCenter: parent.verticalCenter
					implicitHeight: 26
					text: "Again to delete it and its days"
					onPressed: root.press("habit", root.toss)
					area.onDoubleClicked: { }
				}
				Press {
					objectName: "keep it"
					aloud: "Keep it"
					visible: line.sure; x: tosses.x + tosses.width + 6
					anchors.verticalCenter: parent.verticalCenter; width: 26; height: 26
					rest: Theme.raised
					onPressed: root.armed = ""
					Symbol { anchors.centerIn: parent; text: "close"; size: 16; color: Theme.soft }
				}
			} }
		} }
		Nothing {
			there: !root.habits.length
			anchors.horizontalCenter: parent.horizontalCenter; y: 4
			symbol: "potted_plant"; title: "Something small, every day"
			text: "Press N and give it a name: “Read a page”, “Go outside”.\nThe number beside it ticks the day off."
		}
		// Lies over the header of the card.
		Field {
			id: field
			y: -34; width: parent.width - yes.width - no.width - 12; implicitHeight: 34
			Spring { id: sheet; to: root.writing ? 1 : 0; feel: Water.flow; epsilon: 0.004 }
			opacity: sheet.value; visible: opacity > 0; enabled: root.writing !== ""
			symbol: root.writing === "edit" ? "edit" : "potted_plant"; hint: "Read a page"
			input.maximumLength: 40
			onDone: root.done()
			Component.onCompleted: input.Keys.forwardTo = [root]
		}
		Button {
			id: yes; visible: field.visible; opacity: sheet.value * (enabled ? 1 : 0.45)
			enabled: root.writing !== "" && field.text.trim() !== ""
			anchors { right: no.left; rightMargin: 6 }
			y: -34
			implicitHeight: 34
			text: root.writing === "edit" ? "Change" : "Add"
			primary: enabled
			onPressed: root.done()
		}
		Button {
			id: no
			objectName: "leave it"
			aloud: "Leave it"
			visible: field.visible; opacity: sheet.value; anchors.right: parent.right; y: -34
			implicitHeight: 34
			symbol: "close"
			onPressed: root.leave()
		}
	}
}
