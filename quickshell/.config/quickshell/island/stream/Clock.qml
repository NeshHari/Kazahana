import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi
import "../today"
import "../words.mjs" as Words

// The time, large, and beside it timers, alarms, the stopwatch and the world clock.
// Day.qml keeps and rings them, also while this is closed. words.mjs reads what is
// written in the field: "12m tea", "7:30 weekdays gym".
Widget {
	id: root
	insideWidth: 744; insideHeight: 396
	wants: writing ? field.input : root
	readonly property bool rings: Day.ringing.length > 0
	readonly property var part: parts[at]
	readonly property var parts: [
		{ name: "Timers", symbol: "hourglass_top", hint: "12m tea" }, { name: "Alarms", symbol: "alarm", hint: "7:30 weekdays gym" },
		{ name: "Stopwatch", symbol: "timer", hint: "" }, { name: "World", symbol: "public", hint: "Add a city" }]
	property int at: Memory.data.clock ?? 0
	property bool writing: false
	property int row: 0
	property string armed: ""
	property var editing: null
	// How that alarm was written before it was changed.
	property string said: ""
	property bool wrong: false
	readonly property Honey lit: at === 0 ? timerLit : at === 1 ? alarmLit : at === 3 ? writing ? foundLit : cityLit : partLit
	says: ({
		part: at, row, rows, light: at === 2 ? "" : lit.under?.name ?? "", tab: partLit.under?.text ?? "",
		still: !lit.moving && !partLit.moving, writing, text: field.text, armed, ahead, editing: editing?.name ?? ""
	})
	readonly property var backs: armed ? [["Esc", "Back"]] : []
	readonly property var undoes: Day.gone.length ? [["U", "Undo"]] : []
	keys: writing
		? [
			...(at === 3 ? [["↑ ↓", "Choose"]] : []), ["Enter", at === 0 ? "Start" : at === 3 ? "Add" : editing ? "Change" : "Set"],
			["Esc", "Back"]
		]
		: rings ? [["Enter", "Stop"], ["S", ringing.kind === "alarm" ? "Snooze" : "One more minute"]]
		: at === 0 ? [
			["1 – 4", "Part"], ["N", "New"], ...(timers.length ? [] : [["← →", "How long"]]), ["Enter", "Start"],
			...(
				timers.length
					? [
						["Space", !timers[row] || timers[row].end ? "Pause" : timers[row].left < timers[row].total ? "Go on" : "Start it"],
						["− +", "Minute"], ["Del", "Remove"]
					]
				: []
			),
			...undoes, ...backs
		]
		: at === 1 ? [
			["1 – 4", "Part"], ["N", "New"],
			...(Day.alarms.length ? [["↑ ↓", "Choose"], ["Space", "On or off"], ["E", "Change"], ["Del", "Delete"]] : []), ...undoes,
			...backs
		]
		: at === 2 ? [
			["1 – 4", "Part"], ["Space", Day.watch.start ? "Stop" : Day.watch.elapsed ? "Go on" : "Start"],
			...(Day.watch.start ? [["L", "Lap"]] : []), ...(Day.watch.start || Day.watch.elapsed ? [["R", "Reset"]] : []), ...undoes,
			...backs
		]
		: [
			["1 – 4", "Part"], ["N", "New"],
			...(Day.cities.length ? [["↑ ↓", "Choose"], ["← →", "Another hour"], ...(ahead ? [["0", "Now"]] : []), ["Del", "Remove"]] : []),
			...undoes, ...backs
		]

	SystemClock { id: clock; precision: SystemClock.Seconds; enabled: root.live }
	readonly property var date: root.live ? clock.date : new Date()
	readonly property double minute: Math.floor(date.getTime() / 60000) * 60000
	readonly property var timers: Day.timers
	readonly property var ringing: Day.ringing[Day.ringing.length - 1] ?? shownRing
	property var shownRing: ({ kind: "timer", id: 0, name: "", at: 0 })
	onRingsChanged: if (rings) { shownRing = Day.ringing[Day.ringing.length - 1]; if (writing) { away(); root.forceActiveFocus(); } }
	onLiveChanged: if (live) { Day.freshen(); ahead = 0; } else { armed = ""; away(); }
	onFreshens: Day.freshen()
	Component.onCompleted: Day.freshen()
	Component.onDestruction: away()

	readonly property int rows: at === 0 ? timers.length : at === 1 ? Day.alarms.length : at === 3 ? Day.cities.length : 0
	onRowsChanged: row = Math.max(0, Math.min(row, rows - 1))
	function go(n: int) {
		if (n === at) return;
		if (writing) { away(); root.forceActiveFocus(); }
		at = n; row = 0; armed = ""; ahead = 0;
		Memory.put("clock", n);
	}

	// --- Presses that need a second one.
	Timer { id: disarm; interval: 3000; onTriggered: root.armed = "" }
	function twice(what: string, sure: bool, act) {
		if (sure || armed === what) { armed = ""; act(); }
		else { armed = what; disarm.restart(); }
	}

	// --- Writing.
	readonly property var presets: [1, 5, 10, 15, 25, 60]
	property int preset: 3
	readonly property var timer: writing && at === 0 ? Words.timer(field.text) : null
	readonly property var alarm: writing && at === 1 ? Words.alarm(field.text) : null
	property int pick: 0
	readonly property var matches: {
		const t = field.text.trim().toLowerCase();
		if (!writing || at !== 3 || !t) return [];
		const plain = s => s.toLowerCase();
		const score = c => {
			const n = plain(c.name), l = plain(c.country);
			return n === t ? 5 : n.startsWith(t) ? 4 : l.startsWith(t) ? 3 : n.includes(" " + t) ? 2 : n.includes(t) ? 1 : 0;
		};
		const all = Day.places.map((c, i) => ({ c, i, s: score(c), more: 0 })).filter(x => x.s);
		// For a country, first a city for each clock it has, then the others.
		// Zones come in order of how many people live there.
		const had = {};
		for (const x of all) if (x.s === 3) { const k = x.c.country + JSON.stringify(x.c.clock); x.more = had[k] ? 1 : 0; had[k] = true; }
		return all.sort(
			(a, b) => b.s - a.s || a.more - b.more || (a.s === 3 ? a.i - b.i : a.c.name.length - b.c.name.length)
		).slice(0, 5).map(x => x.c);
	}
	onMatchesChanged: pick = 0
	// What is written is no place. The list of them is read when the first city is looked for.
	readonly property bool nowhere: writing && at === 3 && field.text.trim() !== "" && Day.places.length > 0 && !matches.length
	// What was understood. The name stands in the field already.
	readonly property string read: {
		if (at === 0)
			return timer ? Day.lasts(timer.seconds) + ", until "
				+ Qt.formatTime(new Date(minute + timer.seconds * 1000 + (Date.now() - minute)), "HH:mm")
				: "";
		if (at === 1)
			return alarm ? Words.clock(alarm.minutes) + ", " + Words.onDays(alarm.days).toLowerCase() + ", in "
				+ Words.length(Words.rings(alarm.minutes, alarm.days, date) - date.getTime())
				: "";
		return at === 3 && Day.cities.length && nowhere ? "No city by that name" : "";
	}
	function write(text: string) {
		if (at === 2) return;
		if (at === 3) Day.findPlaces();
		armed = ""; wrong = false;
		if (!text) editing = null;
		said = text;
		field.text = text || (Day.drafts[draft] ?? ""); writing = true;
		field.input.forceActiveFocus();
	}
	readonly property string draft: ["timer", "alarm", "", "city"][at]
	function leave() {
		if (!editing) Day.draft(draft, "");
		writing = false;
		editing = null;
		wrong = false;
		field.text = "";
		root.forceActiveFocus();
	}
	// Going elsewhere loses nothing: a change is saved, and something new is kept as a draft (Day.drafts).
	function away() {
		if (!writing) return;
		if (!editing) Day.draft(draft, field.text);
		else if (alarm && field.text !== said) Day.setAlarm(alarm.minutes, alarm.days, alarm.name, editing.id);
		writing = false; editing = null; wrong = false; field.text = "";
	}
	function choose(i: int) { if (editing) { away(); root.forceActiveFocus(); } row = i; armed = ""; }
	// Brings back what was removed last, and shows it.
	function undo() {
		const last = Day.gone[0];
		if (!last) return;
		if (writing) away();
		armed = "";
		const n = ["timer", "alarm", "watch", "city"].indexOf(Day.bringBack());
		go(n); row = Math.max(0, Math.min(rows - 1, last.at));
		root.forceActiveFocus();
	}
	function done() {
		if (at === 0) { if (!timer) { wrong = true; return; } Day.set(timer.seconds, true, timer.name); row = timers.length - 1; }
		if (at === 1) {
			if (!alarm) { wrong = true; return; }
			const id = Day.setAlarm(alarm.minutes, alarm.days, alarm.name, editing?.id);
			row = Day.alarms.findIndex(a => a.id === id);
		}
		if (at === 3) { if (!matches[pick]) { wrong = true; return; } Day.addCity(matches[pick]); row = Day.cities.length - 1; }
		leave();
	}
	function edit() {
		const a = Day.alarms[row];
		if (at !== 1 || !a) return;
		editing = a;
		write(Words.clock(a.minutes) + (a.days.length ? " " + Words.onDays(a.days).toLowerCase() : "") + (a.name ? " " + a.name : ""));
	}
	function remove() {
		if (!rows) return;
		if (at === 0) twice("drop" + timers[row].id, !timers[row].end || Day.leftOf(timers[row]) === 0, () => Day.drop(timers[row].id));
		if (at === 1) twice("alarm" + Day.alarms[row].id, false, () => Day.dropAlarm(Day.alarms[row].id));
		if (at === 3) twice("city" + row, false, () => Day.dropCity(row));
	}
	function reset() {
		if (at === 0 && timers[row]) { const t = timers[row]; twice("reset" + t.id, !t.end, () => Day.restart(t.id)); }
		if (at === 2 && Day.elapsed > 0) twice("watch", false, () => Day.stopwatch(true));
	}
	// The world clock at another hour: how many hours from now.
	property int ahead: 0

	Keys.onPressed: e => {
		if (writing) {
			e.accepted = true;
			if (e.key === Qt.Key_Escape) leave();
			else if (at === 3 && e.key === Qt.Key_Down) pick = Math.min(matches.length - 1, pick + 1);
			else if (at === 3 && e.key === Qt.Key_Up) pick = Math.max(0, pick - 1);
			else e.accepted = false;
			return;
		}
		if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return;
		e.accepted = true;
		const n = e.key - Qt.Key_1,
			side = e.key === Qt.Key_Left || e.key === Qt.Key_H ? -1 : e.key === Qt.Key_Right || e.key === Qt.Key_L ? 1 : 0;
		if (rings && !e.isAutoRepeat) {
			if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(e.key)) { Day.stop(ringing.kind, ringing.id); return; }
			if (e.key === Qt.Key_S) { Day.later(ringing.kind, ringing.id); return; }
		}
		if (n >= 0 && n < 4) { go(n); return; }
		if (at === 0 && side) { preset = Math.max(0, Math.min(presets.length - 1, preset + side)); return; }
		if (at === 3 && side && rows) { ahead = Math.max(-24, Math.min(24, ahead + side)); return; }
		if (along(e.key)) { row = Math.max(0, Math.min(rows - 1, row + along(e.key))); armed = ""; return; }
		const again = e.isAutoRepeat;
		switch (e.key) {
		case Qt.Key_N: case Qt.Key_A: if (!again) write(""); break;
		case Qt.Key_E: if (!again) edit(); break;
		case Qt.Key_Delete: case Qt.Key_Backspace: if (!again) remove(); break;
		case Qt.Key_R: if (!again) reset(); break;
		case Qt.Key_U: if (!again) undo(); break;
		case Qt.Key_Escape: if (armed) armed = ""; else e.accepted = false; break;
		case Qt.Key_L: if (at === 2 && !again) Day.lap(); break;
		case Qt.Key_0: ahead = 0; break;
		case Qt.Key_Plus: case Qt.Key_Equal: if (at === 0 && timers[row]) Day.extend(timers[row].id, 60); break;
		case Qt.Key_Minus: if (at === 0 && timers[row]) Day.extend(timers[row].id, -60); break;
		case Qt.Key_Return: case Qt.Key_Enter:
			if (again) break;
			if (at === 0) { Day.set(presets[preset] * 60, true); row = timers.length - 1; }
			else if (at === 1) edit();
			else if (at === 2) Day.stopwatch(false);
			break;
		case Qt.Key_Space:
			if (again) break;
			if (at === 0 && timers[row]) Day.toggle(timers[row].id);
			else if (at === 1 && Day.alarms[row]) Day.toggleAlarm(Day.alarms[row].id);
			else if (at === 2) Day.stopwatch(false);
			break;
		default: e.accepted = false;
		}
	}

	// --- The face.
	Card {
		width: 262; height: root.insideHeight; tone: root.rings ? Theme.hue("peach") : "transparent"; pad: 16
		Dial {
			x: (parent.width - width) / 2; width: 230
			date: root.date
			timers: Day.running
			alarm: Day.nextAlarm ? Day.dueOf(Day.nextAlarm) : 0
		}
		Item {
			y: 238; width: parent.width; height: 126
			Spring { id: bell; to: root.rings ? 1 : 0; feel: Water.flow; epsilon: 0.003 }
			Item {
				anchors.fill: parent
				visible: opacity > 0; opacity: Math.max(0, 1 - bell.value * 2)
				transform: Translate { y: -bell.value * 16 }
				// In the middle of its place, whether it is one line high or two.
				Moment {
					y: Math.round(((Day.nextAlarm ? 86 : 112) - height) / 2); width: parent.width
					shape: "large"
					size: Theme.type.large
					time: root.date
					live: root.live
				}
				Row {
					anchors.horizontalCenter: parent.horizontalCenter
					y: 88; height: 22; spacing: 6
					visible: Day.nextAlarm !== null
					Symbol { height: parent.height; text: "alarm"; size: 15; color: Theme.soft }
					Label {
						MouseArea {
							x: -24; width: parent.width + 28; height: parent.height
							cursorShape: Qt.PointingHandCursor
							onClicked: { root.go(1); root.choose(Day.alarms.findIndex(a => a.id === Day.nextAlarm?.id)); }
						}
						height: parent.height
						text: Day.nextAlarm
							? Qt.formatTime(new Date(Day.dueOf(Day.nextAlarm)), "HH:mm") + ", in "
								+ Words.length(Day.dueOf(Day.nextAlarm) - root.minute)
							: ""; color: Theme.soft }
				}
			}
			Item {
				anchors.fill: parent
				visible: opacity > 0; opacity: Math.max(0, bell.value * 2 - 1)
				transform: Translate { y: (1 - bell.value) * 16 }
				Title {
					width: parent.width; height: 34
					horizontalAlignment: Text.AlignHCenter
					size: Theme.type.title
					text: root.ringing.name || (root.ringing.kind === "alarm" ? "Alarm" : "Time’s up")
				}
				Label {
					y: 34; width: parent.width; height: 20
					horizontalAlignment: Text.AlignHCenter
					color: Theme.soft
					text: root.ringing.kind === "alarm" ? "It is " + Qt.formatTime(root.date, "HH:mm")
						: "After " + Day.lasts(root.ringing.at)
				}
				Honey { id: bells; anchors.fill: parent }
				Row {
					anchors.horizontalCenter: parent.horizontalCenter; y: 70; spacing: 8
					Button {
						honey: bells
						implicitHeight: 40
						text: root.ringing.kind === "alarm" ? "Snooze" : "+1 min"
						key: "S"
						onPressed: Day.later(root.ringing.kind, root.ringing.id)
						area.onDoubleClicked: { }
					}
					Button {
						honey: bells
						implicitHeight: 40
						text: "Stop"
						key: "Enter"
						primary: true
						onPressed: Day.stop(root.ringing.kind, root.ringing.id)
						area.onDoubleClicked: { }
					}
				}
			}
		}
	}

	// --- The four parts, side by side.
	Card {
		x: 274; width: 470; height: root.insideHeight; wave: 1; pad: 12
		Spring { id: place; to: root.at; feel: Water.flow; epsilon: 0.001 }
		Rectangle {
			id: tabs
			width: parent.width; height: 36; radius: Theme.round.inner + 2; color: Theme.alpha(Theme.text, 0.055)
			readonly property real wide: (width - 6) / 4
			Honey { id: partNear; anchors.fill: parent }
			Honey { id: partLit; anchors.fill: parent }
			Repeater {
				model: root.parts
				Button {
					required property var modelData
					required property int index
					x: 3 + index * tabs.wide; y: 3; width: tabs.wide; implicitHeight: 30
					honey: partNear; choice: partLit; chosen: root.at === index; rest: "transparent"
					symbol: modelData.symbol; text: modelData.name
					onPressed: root.go(index)
				}
			}
		}
		Item {
			id: pages
			y: 46; width: parent.width; height: parent.height - 46; clip: true
			component Page: Item {
				property int index: 0
				readonly property real off: index - place.value
				x: off * (pages.width + 20); width: pages.width; height: pages.height
				visible: Math.abs(off) < 0.995
				opacity: 1 - Math.abs(off) * 0.8
				enabled: root.at === index
			}
			// A row to choose.
			component Line: Press {
				property bool chosen: false
				property Honey light: null
				width: pages.width; height: 54; radius: Theme.round.inner
				scale: 1
				// No dead strip between two rows.
				area.anchors.topMargin: -3; area.anchors.bottomMargin: -3
				rest: Theme.alpha(Theme.text, 0.035)
				lit: chosen ? "transparent" : Theme.alpha(Theme.text, 0.07)
				Lies { of: parent.light; on: parent.chosen; name: String(parent.index) }
			}

			// Timers.
			Page {
				index: 0
				ListView {
					id: timerList
					width: parent.width; height: 232; clip: true; bottomMargin: -6
					Stays { id: timerStays; items: root.timers; live: root.live }
					model: ScriptModel { values: timerStays.all }
					currentIndex: -1; boundsBehavior: Flickable.StopAtBounds
					// Keeps the chosen row in sight, also while it opens.
					readonly property int now: timerStays.place(root.row)
					function see() { if (now >= 0) positionViewAtIndex(now, ListView.Contain); }
					onNowChanged: Qt.callLater(see)
					onContentHeightChanged: if (timerStays.moving) Qt.callLater(see)
					Honey { id: timerNear; z: -1; anchors.fill: parent }
					Honey { id: timerLit; z: -1; anchors.fill: parent }
					Honey { id: timerDoes; z: -1; anchors.fill: parent }
					delegate: Stay { id: oneStay; tall: 70; gap: 6; Line {
						id: one
						aloud: t.name || Day.lasts(t.total)
						honey: timerNear; light: timerLit
						readonly property int index: oneStay.at
						readonly property var t: oneStay.item ?? { id: 0, name: "", total: 1, left: 1, end: 0, hue: "sky" }
						readonly property int rest_: Day.leftOf(t)
						readonly property bool runs: t.end > 0 && rest_ > 0
						height: oneStay.room
						chosen: root.row === index
						onPressed: root.choose(index)
						Ring {
							x: 12; y: 12
							implicitWidth: 46
							implicitHeight: 46
							value: one.rest_ / one.t.total
							colour: Theme.hue(one.t.hue)
							water: "clock"
							on: one.runs
							last: one.rest_ <= 10
							symbol: one.rest_ === 0 ? "notifications_active" : one.runs ? "hourglass_top" : "pause"
						}
						// The ring is a button too. A double click counts as one.
						MouseArea {
							x: 4; width: 62; height: parent.height
							cursorShape: Qt.PointingHandCursor
							onClicked: { root.choose(one.index); Day.toggle(one.t.id); }
							onDoubleClicked: { }
						}
						// The name has the whole width, above the time and the buttons.
						Label {
							x: 72; y: 9; height: 19; width: parent.width - x - 12
							text: one.t.name || Day.lasts(one.t.total)
							font.weight: Font.Medium
						}
						Figure {
							id: rests; x: 72; y: 28; height: 34
							text: one.rest_ === 0 ? "00:00" : Day.format(one.rest_)
							size: Theme.type.figure
							color: one.rest_ === 0 ? Theme.peach : one.runs ? Theme.text : Theme.soft
						}
						Label {
							x: rests.x + rests.width + 10; y: 38; height: 17; width: act.x - x - 8
							// Whole or not at all: the question beside it may take its place.
							visible: implicitWidth <= width
							font.pixelSize: Theme.type.small
							color: Theme.soft
							text: one.rest_ === 0 ? "Time’s up" : one.runs ? "until " + Qt.formatTime(new Date(one.t.end), "HH:mm")
								: one.rest_ === one.t.total ? "Not started" : "Paused"
						}
						Row {
							id: act
							x: parent.width - width - 10; y: 31; spacing: 5
							component Tool: Button {
								visible: one.chosen && root.armed === ""
								honey: timerDoes
								width: 30
								implicitHeight: 32
							}
							Tool { symbol: "replay"; aloud: "Start again"; onPressed: { root.row = one.index; root.reset(); } area.onDoubleClicked: { } }
							Tool { symbol: "remove"; aloud: "A minute less"; enabled: one.rest_ > 60; onPressed: Day.extend(one.t.id, -60) }
							Tool { symbol: "add"; aloud: "A minute more"; onPressed: Day.extend(one.t.id, 60) }
							Button {
								readonly property bool mine: root.armed.endsWith(String(one.t.id)) && root.armed !== ""
								honey: timerDoes; visible: one.chosen; armed: mine; implicitHeight: 32
								symbol: "close"; text: !mine ? "" : root.armed.startsWith("reset") ? "Again to reset" : "Again to remove"
								aloud: text || "Remove it"
								onPressed: { root.row = one.index; if (root.armed.startsWith("reset")) root.reset(); else root.remove(); }
								area.onDoubleClicked: { }
							}
							Button {
								honey: timerDoes
								symbol: one.runs ? "pause" : "play_arrow"
								aloud: one.runs ? "Pause" : "Go on"
								implicitHeight: 32
								onPressed: { root.choose(one.index); Day.toggle(one.t.id); }
								area.onDoubleClicked: { }
							}
						}
					} }
				}
				Nothing {
					id: noTimer
					there: !root.timers.length
					anchors.horizontalCenter: parent.horizontalCenter; y: 34
					symbol: "hourglass_empty"; title: "No timer yet"
					text: "Click one of the times below, or write how long and\nwhat for (N). Several can run at once."
				}
				// How many are out of sight, below or else above. A click goes to the next of them.
				Press {
					id: others
					aloud: hidden + (below ? " more" : " above")
					readonly property int above: Math.round(timerList.contentY / 76)
					readonly property int below: Math.max(0, root.timers.length - 3 - above)
					readonly property int hidden: below || above
					readonly property bool there: root.timers.length > 3 && hidden > 0
					anchors.horizontalCenter: parent.horizontalCenter; y: 219; z: 1
					width: rest_.implicitWidth + 34; height: 21; radius: height / 2
					rest: Theme.mix(Theme.surface, Theme.text, 0.06); lit: Theme.mix(Theme.surface, Theme.text, 0.16)
					border { width: 1; color: Theme.alpha(Theme.text, 0.12) }
					enabled: there; visible: opacity > 0; opacity: seen.value
					Spring { id: seen; to: others.there ? 1 : 0; feel: Water.still; epsilon: 0.004 }
					onPressed: root.choose(below ? above + 3 : above - 1)
					Symbol {
						x: 9; height: parent.height; size: 15; color: Theme.soft
						text: others.below ? "keyboard_arrow_down" : "keyboard_arrow_up"
					}
					Label {
						id: rest_
						x: 26; height: parent.height; color: Theme.soft; font.pixelSize: Theme.type.small
						text: others.hidden + (others.below ? " more" : " above")
					}
				}
				MouseArea { anchors.fill: noTimer; visible: noTimer.there; cursorShape: Qt.PointingHandCursor; onClicked: root.write("") }
				Honey { id: longNear; anchors.fill: parent }
				Honey { id: longLit; anchors.fill: parent }
				Row {
					y: 242; spacing: 6
					Repeater {
						model: root.presets
						Button {
							required property int modelData
							required property int index
							width: (pages.width - 30) / 6; implicitHeight: 34
							text: modelData < 60 ? modelData + " min" : "1 h"
							honey: longNear; choice: longLit
							chosen: root.at === 0 && root.preset === index && !root.writing
							onPressed: { root.preset = index; Day.set(modelData * 60, true); root.row = root.timers.length - 1; }
							area.onDoubleClicked: { }
						}
					}
				}
			}

			// Alarms.
			Page {
				index: 1
				ListView {
					width: parent.width; height: 274; clip: true; bottomMargin: -6
					Stays { id: alarmStays; items: Day.alarms; live: root.live }
					model: ScriptModel { values: alarmStays.all }
					currentIndex: -1; boundsBehavior: Flickable.StopAtBounds
					readonly property int now: alarmStays.place(root.row)
					function see() { if (now >= 0) positionViewAtIndex(now, ListView.Contain); }
					onNowChanged: Qt.callLater(see)
					onContentHeightChanged: if (alarmStays.moving) Qt.callLater(see)
					Honey { id: alarmNear; z: -1; anchors.fill: parent }
					Honey { id: alarmLit; z: -1; anchors.fill: parent }
					Honey { id: alarmDoes; z: -1; anchors.fill: parent }
					delegate: Stay { id: alarmStay; tall: 80; gap: 6; Line {
						id: alarm
						aloud: a.name || "Alarm"
						honey: alarmNear; light: alarmLit
						readonly property int index: alarmStay.at
						readonly property var a: alarmStay.item ?? { id: 0, name: "", minutes: 0, days: [], on: false }
						readonly property bool mine: root.armed === "alarm" + a.id
						// A day it rings on, in the chosen row: the accent lies there twice, one over the other.
						// 4.8 and not 4.5: the panel lets a little through, so its ground is not quite this one.
						readonly property color ink: Theme.readable(
							Theme.mark, 4.8, [Theme.mix(Theme.mix(Theme.raised, Theme.goal, Theme.tint), Theme.goal, Theme.dim)]
						)
						height: alarmStay.room
						chosen: root.row === index
						// A second click on the time or the name edits the alarm.
						onPressed: e => {
							const words = chosen && root.armed === "" && e.x < tools.x - 8;
							root.choose(index);
							if (words) root.edit();
						}
						Figure {
							x: 16; height: parent.height
							text: Words.clock(alarm.a.minutes)
							size: Theme.type.figure
							color: alarm.a.on ? Theme.text : Theme.soft
						}
						Label {
							x: 116; y: 11; height: 20; width: parent.width - x - 14
							text: alarm.a.name || "Alarm"
							font.weight: Font.Medium
							color: alarm.a.on ? Theme.text : Theme.soft
						}
						Row {
							x: 116; y: 42; spacing: 4
							// The question needs their place.
							visible: alarm.a.days.length > 0 && !alarm.a.snooze && !alarm.mine
							Repeater {
								model: 7
								Rectangle {
									required property int index
									readonly property bool on: alarm.a.days.includes(index)
									width: 20; height: 20; radius: 10
									color: on ? Theme.alpha(alarm.a.on ? Theme.accent : Theme.text, alarm.a.on ? Theme.dim : 0.07)
										: "transparent"
									MouseArea {
										anchors { fill: parent; margins: -2; topMargin: -6; bottomMargin: -6 }
										cursorShape: Qt.PointingHandCursor
										onClicked: { root.choose(alarm.index); Day.dayOfAlarm(alarm.a.id, parent.index); }
										Accessible.role: Accessible.CheckBox; Accessible.checkable: true; Accessible.checked: parent.on
										Accessible.name: Qt.locale("en").dayName((parent.index + 1) % 7)
										Accessible.onPressAction: Day.dayOfAlarm(alarm.a.id, parent.index)
										onDoubleClicked: { }
									}
									Label {
										anchors.centerIn: parent
										text: "MTWTFSS"[parent.index]
										font { pixelSize: Theme.type.note; weight: parent.on ? Font.DemiBold : Font.Normal }
										color: parent.on ? (alarm.a.on ? (alarm.chosen ? alarm.ink : Theme.mark) : Theme.soft)
											: alarm.chosen ? Theme.soft : Theme.faint
									}
								}
							}
						}
						Label {
							x: 116; y: 42; height: 20; width: tools.x - x - 8
							visible: !alarm.a.days.length || !!alarm.a.snooze
							color: alarm.a.snooze ? Theme.mark : Theme.soft
							font.pixelSize: Theme.type.small
							text: alarm.a.snooze ? "Rings again at " + Qt.formatTime(new Date(alarm.a.snooze), "HH:mm")
								: alarm.a.on ? "Once, "
									+ (Words.dayOf(new Date(alarm.a.due)) === Words.dayOf(root.date) ? "today" : "tomorrow")
								: "Once, off"
						}
						Row {
							id: tools
							x: parent.width - width - 14; y: 36; spacing: 6
							Button {
								visible: alarm.chosen && !alarm.mine
								honey: alarmDoes
								symbol: "edit"
								aloud: "Change it"
								implicitHeight: 32
								onPressed: { root.row = alarm.index; root.edit(); }
							}
							Button {
								visible: alarm.chosen
								honey: alarmDoes
								armed: alarm.mine
								symbol: "delete"
								aloud: text || "Delete it"
								text: alarm.mine ? "Again to delete" : ""
								implicitHeight: 32
								onPressed: { root.row = alarm.index; root.remove(); }
								area.onDoubleClicked: { }
							}
							Item {
								width: 46; height: 32
								Spring { id: slide; to: alarm.a.on ? 1 : 0; feel: Water.drop; epsilon: 0.004 }
								Rectangle {
									y: 4; width: 44; height: 24; radius: 12
									color: Theme.mix(Theme.hover, Theme.lively, Math.max(0, Math.min(1, slide.value)))
									Rectangle {
										x: 3 + slide.value * 20; y: 3; width: 18; height: 18
										radius: 9
										color: Theme.mix(Theme.soft, Theme.overLively, Math.max(0, Math.min(1, slide.value)))
									}
								}
								MouseArea {
									anchors { fill: parent; margins: -10; leftMargin: -4 }
									cursorShape: Qt.PointingHandCursor
									onClicked: { root.choose(alarm.index); Day.toggleAlarm(alarm.a.id); }
									Accessible.role: Accessible.CheckBox; Accessible.name: "Alarm"; Accessible.checkable: true; Accessible.checked: alarm.a.on
									Accessible.onPressAction: Day.toggleAlarm(alarm.a.id)
									onDoubleClicked: { }
								}
							}
						}
					} }
				}
				MouseArea { anchors.fill: noAlarm; visible: noAlarm.there; cursorShape: Qt.PointingHandCursor; onClicked: root.write("") }
				Nothing {
					id: noAlarm
					there: !Day.alarms.length
					anchors.horizontalCenter: parent.horizontalCenter; y: 44
					symbol: "alarm_add"; title: "No alarm yet"
					text: "Click here or press N, and write when: “7:30 weekdays gym”.\nIt rings with this closed too, as long as the computer is awake."
				}
			}

			// The stopwatch.
			Page {
				index: 2
				Figure {
					y: 2; width: parent.width; height: 84
					horizontalAlignment: Text.AlignHCenter
					text: Day.format(Math.floor(Day.elapsed / 1000))
					size: Theme.type.hero
					color: Day.watch.start || Day.elapsed ? Theme.text : Theme.soft
				}
				ListView {
					id: laps
					y: 98; width: parent.width; height: 174; clip: true; bottomMargin: -3
					boundsBehavior: Flickable.StopAtBounds
					readonly property var each: Day.laps.map((l, i) => l - (Day.laps[i - 1] ?? 0))
					readonly property real most: Math.max(1, ...each)
					readonly property real least: Math.min(...each)
					// A new lap comes in at the top, and the others make room.
					Stays { id: lapStays; items: laps.each.map((ms, n) => ({ ms, n })).reverse(); key: it => it.n; live: root.live }
					model: ScriptModel { values: lapStays.all }
					delegate: Stay { id: lapStay; tall: 27; gap: 3; Item {
						id: lap
						readonly property int n: lapStay.item?.n ?? 0
						readonly property real ms: lapStay.item?.ms ?? 0
						Spring { id: share; to: lap.ms / laps.most; feel: Water.flow; epsilon: 0.002 }
						readonly property bool best: laps.each.length > 1 && ms === laps.least
						readonly property bool worst: laps.each.length > 1 && ms === laps.most && !best
						function exact(ms: real): string {
							return Day.format(Math.floor(ms / 1000)) + "." + String(Math.floor(ms % 1000 / 10)).padStart(2, "0");
						}
						width: laps.width; height: 27
						Label { x: 8; width: 52; height: parent.height; text: "Lap " + (lap.n + 1); color: Theme.soft }
						Rectangle { x: 66; y: 10; width: 180; height: 7; radius: 3.5; color: Theme.alpha(Theme.text, 0.06)
							Rectangle { width: Math.max(7, Math.min(1, share.value) * parent.width); height: 7; radius: 3.5;
								color: lap.best ? Theme.hue("green") : lap.worst ? Theme.hue("peach") : Theme.alpha(Theme.text, 0.3) } }
						Label {
							x: 256; width: 80; height: parent.height
							horizontalAlignment: Text.AlignRight
							text: lap.exact(lap.ms)
							font { weight: Font.Medium; features: ({ tnum: 1 }) }
							color: lap.best ? Theme.green : lap.worst ? Theme.peach : Theme.text
						}
						Label {
							x: 346; width: laps.width - x - 8; height: parent.height
							horizontalAlignment: Text.AlignRight
							text: lap.exact(Day.laps[lap.n] ?? 0)
							color: Theme.soft
							font.features: ({ tnum: 1 })
						}
					} }
				}
				Label {
					Spring { id: noLap; to: Day.laps.length ? 0 : 1; feel: Water.calm; epsilon: 0.004 }
					visible: opacity > 0; opacity: Math.max(0, noLap.value * 2 - 1)
					y: 128; width: parent.width; horizontalAlignment: Text.AlignHCenter; color: Theme.soft
					text: Day.watch.start ? "Press L for a lap" : Day.elapsed ? "Space goes on, R resets it"
						: "Space starts it. It keeps running when this is closed."
				}
			}

			// The world.
			Page {
				index: 3
				readonly property bool looking: root.writing && root.at === 3 && root.matches.length > 0
				ListView {
					id: cityList
					width: parent.width; height: 274; clip: true; bottomMargin: -6
					// Search results are there at once; after them the cities fade back in.
					readonly property bool hides: parent.looking
					visible: !hides; opacity: Math.min(1, back.value)
					Spring { id: back; to: cityList.hides ? 0 : 1; enabled: !cityList.hides; feel: Water.still; epsilon: 0.004 }
					Stays { id: cityStays; items: Day.cities; key: c => c.name + " " + c.zone; live: root.live }
					model: ScriptModel { values: cityStays.all }
					currentIndex: -1; boundsBehavior: Flickable.StopAtBounds
					readonly property int now: cityStays.place(root.row)
					function see() { if (now >= 0) positionViewAtIndex(now, ListView.Contain); }
					onNowChanged: Qt.callLater(see)
					onContentHeightChanged: if (cityStays.moving) Qt.callLater(see)
					Honey { id: cityNear; z: -1; anchors.fill: parent }
					Honey { id: cityLit; z: -1; anchors.fill: parent }
					delegate: Stay { id: cityStay; tall: 64; gap: 6; Line {
						id: city
						aloud: c.name
						honey: cityNear; light: cityLit
						readonly property int index: cityStay.at
						readonly property var c: cityStay.item ?? { name: "", country: "", lat: 0, lon: 0, clock: { offset: 0 } }
						readonly property double then: root.minute + root.ahead * 36e5
						readonly property int offset: Day.offsetOf(c, then)
						readonly property int here: -new Date(then).getTimezoneOffset() * 60
						// The time there, as the UTC fields of a Date.
						readonly property var wall: new Date(then + offset * 1000)
						readonly property int by: Math.floor((then + offset * 1000) / 864e5) - Math.floor((then + here * 1000) / 864e5)
						readonly property real sun: Words.sun(c.lat, c.lon, then)
						readonly property bool mine: root.armed === "city" + index
						height: cityStay.room
						chosen: root.row === index
						onPressed: root.choose(index)
						Rectangle {
							x: 12; anchors.verticalCenter: parent.verticalCenter; width: 34; height: 34; radius: 17
							color: Theme.alpha(Theme.hue(city.sun > 6 ? "yellow" : city.sun > -6 ? "peach" : "blue"), 0.17)
							Symbol {
								anchors.centerIn: parent
								size: 19
								text: city.sun > 6 ? "light_mode" : city.sun > -6 ? "wb_twilight" : "bedtime"
								color: Theme.write(city.sun > 6 ? "yellow" : city.sun > -6 ? "peach" : "blue")
							}
						}
						// The name has all that the time, or what is asked, leaves.
						Title {
							x: 58; y: 8; height: 22
							width: (city.mine ? asks.x : city.chosen ? 314 : there.x) - x - 10
							text: city.c.name
						}
						Label {
							x: 58; y: 34; height: 17; width: 148
							font.pixelSize: Theme.type.small
							color: Theme.soft
							text: Words.apart(city.offset - city.here) + (city.by ? city.by > 0 ? ", tomorrow" : ", yesterday" : "")
						}
						// The day there from midnight to midnight: light, dusk and dark, with a mark for now.
						Row {
							x: 212; y: 39; visible: !city.mine
							Repeater {
								model: 24
								Rectangle {
									required property int index
									readonly property double at: city.then
										+ (index + 0.5 - city.wall.getUTCHours() - city.wall.getUTCMinutes() / 60) * 36e5
									readonly property real h: Words.sun(city.c.lat, city.c.lon, at)
									width: 4; height: 8
									topLeftRadius: index ? 0 : 4; bottomLeftRadius: topLeftRadius
									topRightRadius: index < 23 ? 0 : 4; bottomRightRadius: topRightRadius
									color: h > 6 ? Theme.hue("yellow") : h > -6 ? Theme.hue("peach") : Theme.alpha(Theme.hue("blue"), 0.4)
								}
							}
						}
						Rectangle {
							visible: !city.mine
							x: 212 + (city.wall.getUTCHours() + city.wall.getUTCMinutes() / 60) * 4 - 1.5
							y: 35; width: 3; height: 16; radius: 1.5
							color: Theme.text
						}
						Button {
							id: asks; visible: city.mine; x: parent.width - width - 14
							anchors.verticalCenter: parent.verticalCenter
							armed: true
							text: "Again to remove"
							implicitHeight: 32
							onPressed: root.remove()
							area.onDoubleClicked: { }
						}
						Button {
							visible: city.chosen && !city.mine; x: 314
							aloud: "Remove it"
							anchors.verticalCenter: parent.verticalCenter; width: 26
							implicitHeight: 28
							symbol: "close"
							onPressed: { root.row = city.index; root.remove(); }
							area.onDoubleClicked: { }
						}
						Figure {
							id: there; visible: !city.mine; x: parent.width - width - 14
							height: parent.height
							text: Words.clock(city.wall.getUTCHours() * 60 + city.wall.getUTCMinutes())
							size: Theme.type.figure
							color: root.ahead ? Theme.mark : Theme.text
						}
					} }
				}
				Honey { id: foundNear; anchors.fill: parent; visible: parent.looking }
				Honey { id: foundLit; anchors.fill: parent; visible: parent.looking }
				Column {
					visible: parent.looking
					width: parent.width; spacing: 5
					Repeater {
						model: root.matches
						Line {
							id: found
							aloud: modelData.name
							required property var modelData
							required property int index
							honey: foundNear; light: foundLit
							height: 44; chosen: root.pick === index
							onPressed: { root.pick = index; root.done(); }
							Label {
								x: 16; height: parent.height
								text: found.modelData.name
								font.weight: Font.Medium
								font.pixelSize: Theme.type.lead
							}
							Label {
								x: parent.width - width - 16; height: parent.height
								width: Math.min(implicitWidth, 200)
								text: found.modelData.country
								color: Theme.soft
							}
						}
					}
				}
				MouseArea { anchors.fill: noCity; visible: noCity.there && !root.writing; cursorShape: Qt.PointingHandCursor; onClicked: root.write("") }
				Nothing {
					id: noCity
					there: !parent.looking && !Day.cities.length
					anchors.horizontalCenter: parent.horizontalCenter; y: 44
					symbol: root.nowhere ? "wrong_location" : "public"; title: root.nowhere ? "No city by that name" : "No city yet"
					text: root.nowhere ? "Try a larger city nearby, or the country."
						: "Click here or press N, and write a city or a country.\nThen ← and → show the time there at another hour here."
				}
			}
		}
		// The field, in the same place for every part; the stopwatch has buttons there.
		Field {
			id: field
			y: parent.height - height; width: parent.width
			visible: opacity > 0; opacity: Math.min(1, Math.abs(place.value - 2) * 2)
			enabled: root.at !== 2
			symbol: root.at === 3 ? "search" : "add"; hint: root.parts[root.at === 2 ? 1 : root.at].hint
			wrong: root.wrong
			input.onTextChanged: root.wrong = false
			input.width: Math.max(60, (told.visible ? told.x - 8 : letter.visible ? letter.x - 8 : ends.x) - 48)
			input.onActiveFocusChanged: if (input.activeFocus && !root.writing) root.write("")
			onDone: root.done()
			Component.onCompleted: input.Keys.forwardTo = [root]
			MouseArea {
				width: 40; height: parent.height
				cursorShape: Qt.IBeamCursor
				onClicked: if (root.writing) field.input.forceActiveFocus()
				else root.write("")
			}
			FieldEnd {
				id: ends; visible: root.writing
				yes: root.editing ? "Change" : root.at === 0 ? "Start" : root.at === 1 ? "Set" : "Add"
				onDone: root.done()
				onLeave: root.leave()
			}
			// The world clock an hour back or on, and undo.
			Row {
				id: tail
				x: parent.width - width - 6; anchors.verticalCenter: parent.verticalCenter; visible: !root.writing
				component Small: Press { property string symbol: ""; property string text: ""; aloud: text; width: both.implicitWidth + 12; height: 28; Row {
					id: both; anchors.centerIn: parent; spacing: 5
					Symbol { visible: parent.parent.symbol !== ""; height: 28; text: parent.parent.symbol; size: 17; color: Theme.soft }
					Label { visible: text !== ""; height: 28; text: parent.parent.text; color: Theme.soft; font.pixelSize: Theme.type.small } } }
				Small {
					visible: root.at === 3 && root.rows > 0
					symbol: "chevron_left"
					onPressed: root.ahead = Math.max(-24, root.ahead - 1)
				}
				Small { visible: root.at === 3 && root.ahead !== 0; text: "Now"; onPressed: root.ahead = 0 }
				Small {
					visible: root.at === 3 && root.rows > 0
					symbol: "chevron_right"
					onPressed: root.ahead = Math.min(24, root.ahead + 1)
				}
				Small { visible: Day.gone.length > 0; symbol: "undo"; text: "Undo"; onPressed: root.undo() }
			}
			KeyCap {
				id: letter
				visible: !root.writing && !told.visible
				x: tail.x - width - 8; anchors.verticalCenter: parent.verticalCenter
				text: "N"; ink: Theme.soft
			}
			Label {
				id: told
				// What is being written comes first: this has the room that is left beside it.
				readonly property real room: root.writing ? Math.min(230, ends.x - 64 - field.input.contentWidth) : 270
				visible: text !== "" && (room > 60 || root.wrong)
				x: (root.writing ? ends.x : tail.x) - width - 8; height: parent.height
				width: Math.min(implicitWidth, root.wrong ? 230 : Math.max(0, room))
				text: root.writing ? root.wrong
					? (root.at === 0 ? "How long? “12m tea”" : root.at === 1 ? "When? “7:30 gym”" : "No city by that name")
					: root.read
					: root.at === 3 && root.ahead
						? "It is " + Qt.formatTime(new Date(root.minute + root.ahead * 36e5), "HH:mm") + " here, "
							+ (root.ahead > 0 ? "in " + root.ahead : -root.ahead) + " h" + (root.ahead < 0 ? " ago" : "")
					: ""
				color: root.wrong ? Theme.red : root.writing || root.ahead ? Theme.mark : Theme.faint
				font.pixelSize: root.writing || root.ahead ? Theme.type.body : Theme.type.small
			}
		}
		Honey { id: watches; anchors.fill: parent; visible: starts.visible; opacity: starts.opacity }
		Row {
			id: starts
			anchors.horizontalCenter: parent.horizontalCenter
			y: parent.height - 40; spacing: 8
			visible: opacity > 0; opacity: Math.max(0, 1 - Math.abs(place.value - 2) * 2)
			enabled: root.at === 2
			Button {
				honey: watches
				implicitHeight: 40
				text: root.armed === "watch" ? "Again to reset" : "Reset"
				key: "R"
				armed: root.armed === "watch"
				enabled: Day.elapsed > 0
				onPressed: root.reset()
				area.onDoubleClicked: { }
			}
			Button {
				honey: watches
				implicitHeight: 40
				text: Day.watch.start ? "Stop" : Day.elapsed ? "Go on" : "Start"
				key: "Space"
				symbol: Day.watch.start ? "pause" : "play_arrow"
				primary: true
				onPressed: Day.stopwatch(false)
				area.onDoubleClicked: { }
			}
			Button {
				honey: watches
				implicitHeight: 40
				text: "Lap"
				key: "L"
				enabled: Day.watch.start > 0
				onPressed: Day.lap()
				area.onDoubleClicked: { }
			}
			Button {
				honey: watches
				visible: Day.gone[0]?.kind === "watch"
				implicitHeight: 40
				text: "Undo"
				key: "U"
				onPressed: root.undo()
			}
		}
	}
}
