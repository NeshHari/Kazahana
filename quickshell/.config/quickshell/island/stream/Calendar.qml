import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi
import "../words.mjs" as Words

// The month, and the events of the chosen day. The highlight on that day and the months
// that scroll past are both on springs, so either can be turned round halfway. Events
// are written in plain words (words.mjs), and what was understood is shown as they are typed.
Widget {
	id: root
	insideWidth: 752; insideHeight: 400
	wants: mode === "write" ? field.input : root
	keys: mode === "write" ? [["Enter", editing ? "Change" : "Add"], ["Esc", "Back"]]
		: mode === "which" ? [["1", "Only this one"], ["2", "All of them"], ["Esc", "Back"]]
		: mode === "list"
			? [
				["↑ ↓", "Choose"], ...(event?.mine ? [["E", "Change"], ["Del", "Delete"]] : []),
				...(event?.link ? [["O", "Open link"]] : []), ...(Agenda.gone.length ? [["U", "Undo"]] : []), ["Esc", "Back"]
			]
		: [
			["← ↑ ↓ →", "Day"], ["Shift ↑ ↓", "Month"], ["T", "Today"], ["N", "New"], ...(events.length ? [["Enter", "Events"]] : []),
			...(Agenda.gone.length ? [["U", "Undo"]] : [])
		]

	says: ({
		day, today, mode, at, events: events.length, light: dayLit.under?.name ?? "", row: eventLit.under?.name ?? "",
		event: event?.title ?? "", text: field.text, base, armed, gone: Agenda.gone.length, still: !dayLit.moving && !eventLit.moving
	})

	SystemClock { id: clock; precision: SystemClock.Minutes; enabled: root.live }
	readonly property double now: Math.max(clock.date.getTime(), Agenda.now)
	readonly property int today: Agenda.day
	// If today is chosen at midnight, the new day is chosen.
	property int wasToday: 0
	Component.onCompleted: wasToday = today
	onTodayChanged: { const was = wasToday; wasToday = today; if (was && day === was && mode === "") choose(today); }
	property int day: Agenda.day
	readonly property var date: Words.civil(day)
	readonly property int month: date.y * 12 + date.m - 1
	readonly property var events: Agenda.on(day)
	readonly property var event: mode === "list" || mode === "which" || editing ? editing ?? events[at] ?? null : null
	property int at: 0
	// Until an event is picked, the list of today begins with the one that is on or comes next, and so do the keys.
	property bool unpicked: true
	readonly property int soonest: day === today ? Math.max(0, events.findIndex(e => !e.allDay && e.end > now)) : 0
	function pick() { if (unpicked) at = soonest; mode = "list"; unpicked = false; }
	// Where the keys go: "" the month, "list" the day's events, "write" the field, "which" the question which of a series.
	property string mode: ""
	// Opened again after a minute, it is back on today.
	// It also fires while the widget is destroyed, when not even `root` is defined.
	onLiveChanged: {
		if (typeof root === "undefined" || !root) return;
		if (!root.live) { root.armed = false; root.keepText(); }
		else if (Day.wantedDay) {
			const d = Day.wantedDay;
			Day.wantedDay = 0;
			if (root.mode !== "write") { root.mode = ""; root.choose(d); }
		}
		if (root.live && root.mode === "" && Date.now() - root.seen > 60000) { root.choose(Agenda.day); root.unpicked = true; }
		else root.seen = Date.now();
	}
	// A new event that is not finished is kept as a draft.
	function keepText() { if (mode === "write" && !editing) Day.draft("event", field.text); }
	Component.onDestruction: keepText()
	property double seen: Date.now()
	// The id of the chosen event, as the calendars may change between two presses. If it goes, its
	// neighbour is chosen, and `armed` ends: the question was not about that one. In the month
	// view no event has been picked, so it is simply the first one.
	property string held: ""
	function hold() { held = mode === "" && at === 0 ? "" : events[at]?.id ?? ""; }
	onAtChanged: hold()
	onEventsChanged: {
		const still = held ? events.findIndex(e => e.id === held) : -1;
		if (still < 0) { armed = false; if (mode === "which") back(); }
		at = Math.max(0, Math.min(still < 0 ? at : still, events.length - 1));
		hold();
		if (!events.length && mode === "list") mode = "";
	}
	onModeChanged: {
		armed = false;
		hold();
		if (activeFocus || field.input.activeFocus) (mode === "write" ? field.input : root).forceActiveFocus();
	}

	function choose(d: int) {
		if (d === day) return;
		const was = month;
		day = d; at = 0; armed = false; unpicked = true;
		if (mode === "list") mode = "";
		// A new event is for the chosen day, unless its text names another.
		if (mode === "write" && !editing) base = d;
		Agenda.look(d);
		// A month far away comes in from next door, not past all those between.
		if (Math.abs(month - was) > 1) page.from(month - Math.sign(month - was));
	}
	function turn(by: int) {
		const m = month + by, y = Math.floor(m / 12), mm = m - y * 12 + 1;
		choose(Words.day(y, mm, Math.min(date.d, Words.monthLength(y, mm))));
	}
	// The first day of the week in this country; 0 is Monday.
	readonly property int first: (Qt.locale().firstDayOfWeek + 6) % 7
	function start(m: int): int {
		const d = Words.day(Math.floor(m / 12), m - Math.floor(m / 12) * 12 + 1, 1);
		return d - (Words.weekday(d) - first + 7) % 7;
	}

	// At its month from the start: or every day would be worked out twice.
	Spring { id: page; to: root.month; value: root.month; feel: Water.flow; epsilon: 0.001 }

	// --- Writing.
	property var editing: null
	property bool series: false
	property bool armed: false
	property string wrong: ""
	property int base: 0
	readonly property var understood: mode === "write" ? Words.event(field.text, base, new Date(now)) : null
	readonly property var clashes: {
		const u = understood;
		if (!u || u.allDay) return [];
		const a = new Date(u.start).getTime(), b = new Date(u.end).getTime();
		return Agenda.on(u.day).filter(e => !e.allDay && e.start < b && e.end > a && e.uid !== editing?.uid);
	}
	Timer { id: disarm; interval: 3000; onTriggered: root.armed = false }
	function write(e) {
		editing = e; wrong = ""; base = day;
		field.text = e ? said(e) : Day.drafts.event ?? "";
		mode = "write";
	}
	function wall(e, ms: double): string {
		const d = new Date(ms), n = Words.dayOf(d);
		return e.allDay ? Words.iso(n) : Words.iso(n, d.getHours() * 60 + d.getMinutes());
	}
	function said(e): string {
		const at = ms => wall(e, ms);
		return Words.say({ title: e.title, start: at(e.start), end: at(e.end), place: e.place, rule: series ? e.rule : "" }, new Date(now));
	}
	function save() {
		const u = understood;
		if (!u) { wrong = field.text.trim() ? "It needs a name" : ""; return; }
		if (Agenda.busy && saving) return;
		saving = true;
		// A repeat that words.mjs has no words for is kept as it was.
		const rule = u.rule || (editing && series && !Words.rule(editing.rule, today) ? editing.rule : "");
		const e = { title: u.title, start: u.start, end: u.end, place: u.place, rule };
		const done = failed => {
			saving = false;
			if (failed) { wrong = failed; return; }
			if (!editing) Day.draft("event", "");
			choose(u.day);
			editing = null;
			mode = "";
			at = Math.max(0, Agenda.on(u.day).findIndex(x => x.mine && x.title === e.title));
			unpicked = false;
		};
		if (editing) Agenda.change(editing, series || !editing.series, e, done); else Agenda.add(e, done);
	}
	property bool saving: false
	property string then: ""
	function change() {
		const e = events[at];
		if (mode !== "list") { if (events.length) pick(); return; }
		if (!e.mine) return;
		series = false;
		if (e.series) { then = "change"; mode = "which"; } else write(e);
	}
	function remove() {
		const e = events[at];
		if (mode !== "list") { if (events.length) pick(); return; }
		if (!e.mine) return;
		if (e.series) { then = "remove"; mode = "which"; }
		else if (armed) { armed = false; Agenda.remove(e, true, (failed, was) => { if (!failed) keep(e, was); }); }
		else { armed = true; disarm.restart(); }
	}
	function which(all: bool) {
		const e = events[at];
		series = all;
		if (then === "change") write(e);
		else { mode = "list"; Agenda.remove(e, all, (failed, was) => { if (!failed) keep(e, was); }); }
	}
	// Any of them comes back as it was, with its note, its place in a series, or the whole series.
	function keep(e, was: string) {
		if (was) Agenda.gone = [{ uid: e.uid, was, day: Words.dayOf(new Date(e.start)) }, ...Agenda.gone].slice(0, 10);
	}
	function undo() {
		const e = Agenda.gone[0];
		if (!e || mode === "write") return;
		Agenda.gone = Agenda.gone.slice(1);
		Agenda.restore(e.was, failed => { if (failed) Agenda.gone = [e, ...Agenda.gone]; });
		mode = ""; choose(e.day);
	}
	function openLink() { if (event?.link) { Desk.close(); Desk.start(["xdg-open", event.link]); } }
	function back() {
		if (mode === "write" && !editing) Day.draft("event", "");
		editing = null;
		mode = events.length && mode !== "list" && then ? "list" : "";
		then = "";
	}

	Keys.onPressed: e => {
		const shift = e.modifiers & Qt.ShiftModifier;
		if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return;
		if (mode === "write") { e.accepted = e.key === Qt.Key_Escape; if (e.accepted) back(); return; }
		e.accepted = true;
		if (mode === "which") {
			if (e.key === Qt.Key_1) which(false);
			else if (e.key === Qt.Key_2) which(true);
			else if ([Qt.Key_Escape, Qt.Key_Left, Qt.Key_Backspace, Qt.Key_H].includes(e.key)) back();
			else e.accepted = false;
			return;
		}
		if (mode === "list") {
			if (along(e.key)) { at = Math.max(0, Math.min(events.length - 1, at + along(e.key))); armed = false; return; }
			switch (e.key) {
			case Qt.Key_Left: case Qt.Key_H: case Qt.Key_Escape: case Qt.Key_Backspace: if (armed) armed = false; else mode = ""; return;
			case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_E: if (!e.isAutoRepeat) change(); return;
			case Qt.Key_O: openLink(); return;
			case Qt.Key_U: undo(); return;
			}
		}
		switch (e.key) {
		case Qt.Key_Left: case Qt.Key_H: if (shift) turn(-1); else choose(day - 1); break;
		case Qt.Key_Right: case Qt.Key_L: if (shift) turn(1); else choose(day + 1); break;
		case Qt.Key_Up: case Qt.Key_K: if (shift) turn(-1); else choose(day - 7); break;
		case Qt.Key_Down: case Qt.Key_J: if (shift) turn(1); else choose(day + 7); break;
		case Qt.Key_PageUp: turn(-1); break;
		case Qt.Key_PageDown: turn(1); break;
		case Qt.Key_T: case Qt.Key_Home: choose(today); break;
		case Qt.Key_N: case Qt.Key_A: then = ""; series = false; write(null); break;
		case Qt.Key_E: change(); break;
		case Qt.Key_U: undo(); break;
		case Qt.Key_Delete: if (!e.isAutoRepeat) remove(); break;
		case Qt.Key_Return: case Qt.Key_Enter: if (events.length && !e.isAutoRepeat) pick(); break;
		default: e.accepted = false;
		}
	}

	// --- The month.
	Card {
		id: card
		width: 406; height: root.insideHeight
		readonly property real cell: 50
		readonly property real tall: 49.5
		readonly property real head: 74
		readonly property real whole: head + 6 * tall
		Item {
			x: -4; y: -2; width: 386; height: card.whole + 4; clip: true
			// Three months below each other: the one in view, and one on either side. The
			// highlights lie under all three, and move with the month they are in.
			Honey { id: dayNear; anchors.fill: parent }
			Honey { id: dayLit; hero: true; anchors.fill: parent; opacity: root.mode === "list" ? 0.55 : 1 }
			Turns { id: later }
			Repeater {
				model: 3
				Item {
					id: sheet
					required property int index
					// A sheet keeps its month until it is the farthest of the three.
					readonly property int k: Math.round(page.value)
					readonly property int month: k + ((index - k % 3) % 3 + 4) % 3 - 1
					readonly property real off: month - page.value
					readonly property int from: root.start(month)
					readonly property int year: Math.floor(month / 12)
					readonly property bool shown: Math.abs(off) < 0.999
					// The months on either side get their days once the calendar has set out, or as somebody goes there.
					readonly property bool near: shown || month === root.month
					property bool made: false
					onNearChanged: if (near) made = true
					Component.onCompleted: if (near) made = true; else later.wait(() => sheet.made = true, 1, index)
					width: parent.width; height: card.whole
					y: off * card.whole
					// The month to come is there from the first frame, so that the highlight can set out for it.
					visible: near
					opacity: Math.max(0, 1 - Math.abs(off) * 1.25)
					Row {
						x: 6; height: 42; spacing: 10
						Title {
							height: parent.height
							text: Qt.locale("en").standaloneMonthName(sheet.month - sheet.year * 12)
							size: Theme.type.figure
						}
						Title { height: parent.height + 3; text: sheet.year; size: Theme.type.title; color: Theme.soft }
					}
					Repeater {
						model: 7
						Label {
							required property int index
							x: 32 + index * card.cell; y: 48; width: card.cell; height: 22
							horizontalAlignment: Text.AlignHCenter
							text: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][(index + root.first) % 7]
							font.pixelSize: Theme.type.small; color: Theme.soft
						}
					}
					Repeater {
						model: 6
						Label {
							required property int index
							x: 2; y: card.head + index * card.tall; width: 26; height: 46
							horizontalAlignment: Text.AlignHCenter
							text: Words.week(sheet.from + index * 7 + 3)
							font.pixelSize: Theme.type.note; font.features: ({ tnum: 1 }); color: Theme.faint
						}
					}
					Repeater {
						model: sheet.made ? 42 : 0
						Item {
							id: cell
							required property int index
							readonly property int day: sheet.from + index
							readonly property var date: Words.civil(day)
							readonly property bool within: date.m - 1 === sheet.month - sheet.year * 12
							readonly property bool today: day === root.today
							readonly property bool on: within && day === root.day
							x: 32 + index % 7 * card.cell; y: card.head + Math.floor(index / 7) * card.tall
							width: card.cell; height: card.tall
							Rectangle {
								visible: cell.today && cell.within
								x: 3; y: 2; width: parent.width - 6; height: 42; radius: Theme.round.inner + 2
								color: "transparent"; border { width: 1.5; color: Theme.mark }
							}
							component Spot: Lies {
								anchors { leftMargin: 3; rightMargin: 3; topMargin: 2; bottomMargin: card.tall - 44 }
								radius: Theme.round.inner + 2
							}
							Spot { of: dayNear; on: over.containsMouse && !cell.on; colour: Theme.alpha(Theme.text, 0.07) }
							Spot { id: spot; of: dayLit; on: cell.on; colour: Theme.accent; name: String(cell.day) }
							Inked {
								id: number
								// In the middle of its plate, with the dots of the day below it.
								y: 13; width: parent.width; height: 20
								of: spot; light: dayLit
								beside: !cell.within ? Theme.alpha(Theme.faint, Theme.lightTheme ? 1 : 0.85) : cell.today ? Theme.mark
									: Words.weekday(cell.day) > 4 ? Theme.soft : Theme.text
								Label {
									anchors.fill: parent
									horizontalAlignment: Text.AlignHCenter
									text: cell.date.d
									font {
										pixelSize: Theme.type.lead
										weight: cell.today || cell.on ? Font.DemiBold : Font.Normal
										features: ({ tnum: 1 })
									}
									color: number.ink
								}
							}
							Row {
								anchors.horizontalCenter: parent.horizontalCenter
								y: 35; spacing: 3
								opacity: cell.within ? 1 : 0.35
								Repeater {
									// One dot for each calendar.
									model: sheet.shown ? [...new Set(Agenda.on(cell.day).map(e => e.colour))].slice(0, 4) : []
									Rectangle {
										required property string modelData
										width: 5; height: 5; radius: 2.5
										color: number.lies ? Theme.overAccent : Theme.lightTheme ? Theme.write(modelData)
											: Theme.hue(modelData)
									}
								}
							}
							MouseArea {
								id: over
								anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
								onClicked: {
									if (root.mode === "write") { if (!root.editing) root.choose(cell.day); return; }
									root.mode = "";
									root.choose(cell.day);
								}
								// A double click on the chosen day writes an event for it.
								onDoubleClicked: if (root.mode !== "write" && cell.day === root.day) {
									root.then = "";
									root.series = false;
									root.write(null);
								}
							}
						}
					}
				}
			}
		}
		// On the whole card, so that it works over the arrows too.
		WheelHandler {
			// A mouse is often reported as a touchpad here, so both are taken.
			orientation: Qt.Vertical; acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
			property real sum: 0
			property double then: 0
			onWheel: e => {
				const now = Date.now();
				if (now - then > 250) sum = 0;
				then = now;
				// One step of the wheel is a month, and so are fifty pixels with two fingers.
				sum += e.phase === Qt.NoScrollPhase ? e.angleDelta.y : e.pixelDelta.y * 2;
				if (Math.abs(sum) >= 100) { root.turn(sum < 0 ? 1 : -1); sum = 0; }
			}
		}
		Honey { id: turns; anchors.fill: parent }
		Row {
			x: parent.width - width; y: 2; spacing: 4
			Button { honey: turns; text: "Today"; implicitHeight: 32; visible: root.day !== root.today; onPressed: root.choose(root.today) }
			Button { honey: turns; symbol: "keyboard_arrow_up"; aloud: "The month before"; implicitHeight: 32; onPressed: root.turn(-1) }
			Button { honey: turns; symbol: "keyboard_arrow_down"; aloud: "The next month"; implicitHeight: 32; onPressed: root.turn(1) }
		}
	}

	// --- The day.
	Card {
		x: 418; width: 334; height: root.insideHeight; wave: 1; pad: 16
		Item {
			id: list
			readonly property real shown: seen.value
			Spring { id: seen; to: root.mode === "" || root.mode === "list" ? 1 : 0; feel: Water.flow; epsilon: 0.004 }
			anchors.fill: parent
			visible: seen.value > 0.01
			opacity: Math.max(0, seen.value * 2 - 1)
			enabled: seen.to === 1
			transform: Translate { y: (seen.value - 1) * 18 }

			// A click beside the events goes back to the month.
			MouseArea { anchors { fill: parent; margins: -12 } onClicked: if (root.mode === "list") root.mode = "" }
			Title { y: -4; height: 28; width: 200; text: Qt.formatDate(Words.dateOf(root.day), "dddd"); size: Theme.type.title }
			Label {
				y: 25; height: 18; width: 240
				readonly property int by: root.day - root.today
				text: Qt.formatDate(Words.dateOf(root.day), "d MMMM") + (
					by === 0 ? ", today" : by === 1 ? ", tomorrow" : by === -1 ? ", yesterday"
					: by > 0 ? ", in " + (by < 21 ? by + " days" : Math.round(by / 7) + " weeks")
						: ", " + (by > -21 ? -by + " days" : Math.round(-by / 7) + " weeks") + " ago")
				color: Theme.soft
			}
			Row {
				x: parent.width - width; y: -3; spacing: 4
				Button { visible: Agenda.gone.length > 0; symbol: "undo"; aloud: "Undo"; key: "U"; onPressed: root.undo() }
				Button { symbol: "add"; aloud: "New appointment"; key: "N"; onPressed: { root.then = ""; root.series = false; root.write(null); } }
			}

			// The day as a line from midnight to midnight, with a mark for now.
			Item {
				id: line
				y: 54; width: parent.width; height: 38
				function along(ms: double): real {
					const d = Words.dateOf(root.day).getTime(), e = Words.dateOf(root.day + 1).getTime();
					return Math.max(0, Math.min(1, (ms - d) / (e - d))) * width;
				}
				Rectangle { width: parent.width; height: 18; radius: 6; color: Theme.alpha(Theme.text, 0.07) }
				Repeater {
					model: [6, 12, 18]
					Item {
						required property int modelData
						// By the clock on the wall, also on a day of 23 or 25 hours.
						x: line.along(Words.dateOf(root.day).setHours(modelData))
						Rectangle { x: -0.5; width: 1; height: 18; color: Theme.alpha(Theme.text, 0.12) }
						Label {
							x: -20; y: 21; width: 40; height: 14
							horizontalAlignment: Text.AlignHCenter
							text: Words.clock(modelData * 60)
							font.pixelSize: Theme.type.note
							color: Theme.faint
						}
					}
				}
				Repeater {
					model: ScriptModel { values: stays.all.filter(s => !s.item?.allDay) }
					Rectangle {
						id: piece
						required property var modelData
						readonly property var e: modelData?.item ?? { start: 0, end: 0, colour: "sky" }
						readonly property real from: line.along(e.start)
						readonly property real wide: Math.max(4, line.along(e.end) - from - 1)
						// It opens and closes from its middle.
						readonly property real part: Math.min(1, modelData?.part ?? 0)
						x: from + 0.5 + (wide - width) / 2; y: 3; height: 12; radius: 3.5
						width: wide * part
						color: Theme.hue(e.colour)
						opacity: (e.end <= root.now ? 0.45 : 0.95) * Math.min(1, part * 3)
						MouseArea {
							anchors { fill: parent; margins: -3 }
							cursorShape: Qt.PointingHandCursor
							onClicked: {
								const n = piece.modelData.at;
								if (n >= 0) { root.pick(); root.at = n; root.armed = false; }
							}
						}
					}
				}
				Rectangle {
					visible: root.day === root.today
					x: line.along(root.now) - 1.5; y: -4; width: 3; height: 26; radius: 1.5
					color: Theme.mark
				}
			}
			ListView {
				id: rows
				y: 100; width: parent.width + 8; x: -4; height: parent.height - y + 6
				clip: true; bottomMargin: -4
				// An event that comes or goes on this day opens or closes its row. Another day is there at once.
				Stays { id: stays; items: root.events; key: e => e.id + " " + e.start; of: root.day; live: root.live }
				model: ScriptModel { values: stays.all }
				currentIndex: -1
				boundsBehavior: Flickable.StopAtBounds
				// With nothing to scroll, clicks beside the events reach the MouseArea below.
				interactive: contentHeight - 4 > height
				readonly property int now: stays.place(root.unpicked ? root.soonest : root.at)
				function see() { if (now >= 0) positionViewAtIndex(now, root.unpicked ? ListView.Beginning : ListView.Contain); }
				onNowChanged: Qt.callLater(see)
				onContentHeightChanged: if (stays.moving) Qt.callLater(see)
				Honey { id: near; z: -1; anchors.fill: parent }
				Honey { id: eventLit; z: -1; anchors.fill: parent }
				Honey { id: does; z: -1; anchors.fill: parent }
				delegate: Stay { id: stay; tall: item?.allDay ? 36 : 54; gap: 4; Press {
					id: row
					aloud: modelData.title + ", " + (modelData.allDay ? "all day" : Qt.formatTime(new Date(modelData.start), "HH:mm"))
					readonly property var modelData: stay.item
					readonly property int index: stay.at
					readonly property bool chosen: root.mode === "list" && root.at === index
					readonly property bool over: modelData.end <= root.now
						&& (modelData.end > modelData.start || modelData.start < root.now)
					readonly property bool on: !modelData.allDay && modelData.start <= root.now && !over
					readonly property string where: modelData.place.includes("://") ? "Video call" : modelData.place
					readonly property color own: Theme.hue(modelData.colour)
					width: rows.width; height: stay.room; radius: Theme.round.inner
					honey: near
					rest: modelData.allDay ? Theme.alpha(own, Theme.lightTheme ? 0.18 : 0.15) : on ? Theme.alpha(own, 0.1) : "transparent"
					lit: chosen ? "transparent" : Theme.alpha(Theme.text, 0.06)
					Lies { of: eventLit; on: row.chosen; name: row.modelData.title }
					scale: 1
					// A second click edits an event of ours, or goes back to the month from any other.
					onPressed: {
						if (!chosen) { root.pick(); root.at = index; root.armed = false; } else if (modelData.mine) root.change();
						else root.mode = "";
					}
					area.onDoubleClicked: if (modelData.mine && chosen) root.change()
					area.anchors.topMargin: -2; area.anchors.bottomMargin: -2
					Rectangle { x: 8; y: 9; width: 4; height: parent.height - 18; radius: 2; color: row.own; opacity: row.over ? 0.5 : 1 }
					Column {
						visible: !row.modelData.allDay
						x: 20; anchors.verticalCenter: parent.verticalCenter; width: 40
						Label {
							height: 19
							text: Qt.formatTime(new Date(row.modelData.start), "HH:mm")
							font.features: ({ tnum: 1 })
							font.weight: Font.Medium
							color: row.over ? Theme.soft : Theme.text
						}
						Label {
							height: 17; visible: row.modelData.end > row.modelData.start
							text: Qt.formatTime(new Date(row.modelData.end), "HH:mm")
							font { pixelSize: Theme.type.small; features: ({ tnum: 1 }) }
							color: Theme.soft
						}
					}
					Column {
						id: names
						x: row.modelData.allDay ? 20 : 68
						anchors.verticalCenter: parent.verticalCenter
						width: parent.width - x - (pair.visible ? pair.width : said.width) - 16
						Label {
							height: 19; width: parent.width
							text: row.modelData.title
							font.weight: Font.Medium
							color: row.over ? Theme.soft : Theme.text
						}
						Label {
							// What is on the right stands beside the title only.
							height: 17; width: parent.width + (pair.visible ? 0 : said.width); visible: !row.modelData.allDay
							text: [
								row.where,
								row.modelData.mine ? Words.rule(row.modelData.rule, root.today).replace(/ until.*/, "")
									: row.modelData.calendar
							].filter(Boolean).join(" · ")
								|| Words.length(row.modelData.end - row.modelData.start)
							font.pixelSize: Theme.type.small; color: Theme.soft
						}
					}
					Label {
						id: said
						x: parent.width - width - 10; y: row.modelData.allDay ? 0 : names.y
						height: row.modelData.allDay ? parent.height : 19
						width: Math.min(implicitWidth, 130)
						visible: !pair.visible
						text: row.modelData.allDay ? (row.modelData.mine ? "All day" : row.modelData.calendar) : row.over ? ""
							: root.day < root.today + 2 ? Agenda.when(row.modelData, root.now) : ""
						readonly property bool first: row.on || root.day === root.today && Agenda.next?.id === row.modelData.id
						font { pixelSize: Theme.type.small; weight: first ? Font.Medium : Font.Normal }
						color: first ? Theme.text : Theme.soft
					}
					Row {
						id: pair
						visible: row.chosen && (row.modelData.mine || !!row.modelData.link)
						x: parent.width - width - 6; anchors.verticalCenter: parent.verticalCenter; spacing: 4
						Button {
							honey: does
							symbol: "open_in_new"
							aloud: "Open its link"
							implicitHeight: 28
							visible: !!row.modelData.link && !root.armed
							onPressed: root.openLink()
						}
						Button {
							honey: does
							symbol: "edit"
							aloud: "Change it"
							implicitHeight: 28
							visible: row.modelData.mine && !root.armed
							onPressed: root.change()
						}
						Button {
							honey: does
							symbol: "delete"
							aloud: text || "Delete it"
							visible: row.modelData.mine
							area.onDoubleClicked: { }
							implicitHeight: 28
							armed: root.armed
							text: root.armed ? "Again to delete" : ""
							onPressed: root.remove()
						}
					}
				} }
			}
			MouseArea {
				anchors.fill: free; visible: free.there; cursorShape: Qt.PointingHandCursor
				onClicked: if (free.upcoming) root.choose(Words.dayOf(new Date(free.upcoming.start)))
				else { root.then = ""; root.series = false; root.write(null); }
			}
			Nothing {
				id: free
				enaga: Agenda.problem ? null : root; greets: "look"
				there: !root.events.length && (Agenda.ready || Agenda.problem !== "")
				x: (parent.width - width) / 2; y: 118
				room: 270; symbol: root.day < root.today ? "history" : "event_available"
				title: !Agenda.ready && Agenda.problem ? "The calendars cannot be read" : root.day === root.today ? "Nothing on today"
					: root.day < root.today ? "Nothing was on" : "Nothing on yet"
				text: Agenda.problem
					|| (
						upcoming ? "Next is " + upcoming.title + ", " + Words.when(upcoming, root.now) + "."
						: "Click here or press N, and write it as you would say it."
					)
				readonly property var upcoming: {
					if (root.day !== root.today || !Agenda.ready) return null;
					for (let d = root.today + 1; d < root.today + 60; d++) { const e = Agenda.on(d)[0]; if (e) return e; }
					return null;
				}
			}
		}

		// Writing an event, and the question which of a series is meant.
		Item {
			id: sheet
			anchors.fill: parent
			visible: seen.value < 0.99
			opacity: Math.max(0, 1 - seen.value * 2)
			enabled: seen.to === 0
			transform: Translate { y: seen.value * 18 }
			property bool asks: false
			Connections {
				target: root
				function onModeChanged() {
					if (root.mode === "which") sheet.asks = true;
					else if (root.mode === "write") sheet.asks = false;
				}
			}

			Title {
				y: -4; height: 28; width: parent.width
				size: Theme.type.title
				text: sheet.asks ? (root.then === "remove" ? "Delete which?" : "Change which?") : root.editing ? "Change event"
					: "New event"
			}

			Honey { id: answers; anchors.fill: parent }
			Column {
				visible: sheet.asks
				y: 40; width: parent.width; spacing: 10
				Label {
					width: parent.width
					wrapMode: Text.Wrap
					color: Theme.soft
					text: (root.events[root.at]?.title ?? "") + " is on "
						+ (Words.rule(root.events[root.at]?.rule ?? "", root.today) || "more than once") + "."
				}
				Item { width: 1; height: 2 }
				Button {
					honey: answers
					width: parent.width
					implicitHeight: 44
					text: root.then === "remove" ? "Delete only this one" : "Only this one"
					key: "1"
					onPressed: root.which(false)
				}
				Button {
					honey: answers
					width: parent.width
					implicitHeight: 44
					text: root.then === "remove" ? "Delete all of them" : "All of them"
					key: "2"
					armed: root.then === "remove"
					onPressed: root.which(true)
				}
				Button { honey: answers; text: "Back"; key: "Esc"; onPressed: root.back() }
			}

			Field {
				id: field
				visible: !sheet.asks
				y: 36; width: parent.width
				symbol: "edit_calendar"; hint: "Dinner tomorrow 19:30"; wrong: root.wrong !== ""
				input.onTextChanged: root.wrong = ""
				onDone: root.save()
				// Escape goes to the widget first.
				Component.onCompleted: input.Keys.forwardTo = [root]
			}
			Column {
				id: got
				visible: !sheet.asks && root.understood !== null
				y: 92; width: parent.width; spacing: 6
				readonly property var u: root.understood
				readonly property var a: u ? Words.civil(u.day) : null
				component Fact: Row {
					property string symbol: ""
					property alias text: words.text
					property color ink: Theme.text
					visible: words.text !== ""
					spacing: 10
					Symbol { height: 24; width: 20; text: symbol; color: ink === Theme.text ? Theme.soft : ink }
					Label { id: words; height: 24; width: got.width - 30; color: ink }
				}
				Title { width: parent.width; height: 28; text: got.u?.title ?? ""; size: Theme.type.title }
				Fact { symbol: "calendar_today"; text: !got.u ? "" : Qt.formatDate(Words.dateOf(got.u.day), "dddd, d MMMM yyyy") }
				Fact {
					symbol: got.u?.allDay ? "wb_sunny" : "schedule"
					text: {
						const u = got.u;
						if (!u) return "";
						const end = u.end.slice(0, 10), last = Words.day(...end.split("-").map(Number));
						if (u.allDay)
							return last - u.day > 1 ? "All day, until " + Qt.formatDate(Words.dateOf(last - 1), "dddd, d MMMM") : "All day";
						return u.start.slice(11) + " to " + u.end.slice(11)
							+ (last > u.day ? " on " + Qt.formatDate(Words.dateOf(last), "dddd") : "") + ", "
							+ Words.length(new Date(u.end) - new Date(u.start));
					}
				}
				Fact { symbol: "location_on"; text: got.u?.place ?? "" }
				Fact {
					symbol: "repeat"
					text: {
						const r = got.u?.rule ? Words.rule(got.u.rule, root.today) : "";
						return r.charAt(0).toUpperCase() + r.slice(1);
					}
				}
				Fact {
					symbol: "warning"
					ink: Theme.yellow
					text: root.clashes.length
						? "At the same time as " + root.clashes[0].title
							+ (root.clashes.length > 1 ? " and " + (root.clashes.length - 1) + " more" : "")
						: ""
				}
			}
			Column {
				visible: !sheet.asks && root.understood === null
				y: 96; width: parent.width; spacing: 9
				Label { text: root.wrong || "Write it as you would say it:"; color: root.wrong ? Theme.red : Theme.soft }
				Repeater {
					model: [
						"Dinner tomorrow 19:30 for 2h at Luigi’s", "Dentist 3 March 8:15 for 45 min", "Trip to Kanazawa 24-27 April",
						"Yoga every Tuesday 18:00 until 19:00", "Rent every month on the 1st"
					]
					Rectangle {
						required property string modelData
						width: sheet.width; height: 32; radius: Theme.round.inner
						color: Theme.alpha(Theme.text, like.containsMouse ? 0.08 : 0.045)
						MouseArea {
							id: like
							anchors { fill: parent; topMargin: -4; bottomMargin: -5 }
							hoverEnabled: true
							cursorShape: Qt.PointingHandCursor
							onClicked: { field.text = parent.modelData; field.input.forceActiveFocus(); }
						}
						Label { x: 12; width: parent.width - 24; height: parent.height; text: parent.modelData; color: Theme.soft }
					}
				}
			}
			Label {
				visible: !sheet.asks && root.wrong !== "" && root.understood !== null
				y: parent.height - 66; width: parent.width
				text: root.wrong
				color: Theme.red
			}
			Row {
				visible: !sheet.asks
				x: parent.width - width; y: parent.height - 34; spacing: 8
				Button { honey: answers; text: "Back"; key: "Esc"; onPressed: root.back() }
				Button {
					honey: answers
					text: root.editing ? "Change" : "Add"
					key: "Enter"
					primary: true
					enabled: root.understood !== null
					onPressed: root.save()
				}
			}
		}
	}
}
