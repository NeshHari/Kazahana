import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi
import "../today"
import "../tasks.mjs" as Todo
import "../words.mjs" as Words

// To-dos, written in plain words, with the newest notes of the scratchpad beside them.
// They are kept in Day.qml and read by tasks.mjs. A to-do that is ticked off stays
// where it is for a moment and then moves down to the done ones.
Widget {
	id: root
	insideWidth: 752; insideHeight: 396
	wants: writing ? field.input : root
	// "", "new", "edit" or "note".
	property string writing: ""
	property var chosen: null
	// The to-do being edited, and its text before the edit.
	property var editing: null
	property string said: ""
	// The to-do whose row shows the buttons for another day.
	property var asking: null
	property string armed: ""
	property bool wrong: false
	readonly property int today: Day.today
	SystemClock { id: clock; precision: SystemClock.Minutes; enabled: root.live }
	readonly property var date: root.live ? clock.date : new Date()
	keys: writing ? [["Enter", writing === "edit" ? "Change" : "Add"], ["Esc", "Back"]]
		: asking !== null ? [["← →", "Sooner, later"], ["Esc", "Back"]]
		: [
			["A", "New"],
			...(
				order.length ? [
					["Space", "Done"], ["← →", "Sooner, later"], ["Alt ↑ ↓", "Move"], ...(Stream.has("session") ? [["F", "Focus"]] : [])
				]
				: []
			),
			...(Day.before.length ? [["U", "Undo"]] : [])
		]

	says: ({
		chosen: one?.name ?? "", rows: order.length, light: lit.under?.name ?? "", still: !lit.moving, writing, text: field.text,
		asking: Day.todo(asking)?.name ?? "", armed, carried: carry !== null, list: list.y, from: list.contentY,
		at: order.map(i => [Day.todo(i)?.name ?? "", layout.at[i]]) })

	// --- Where each row is.
	readonly property int tall: 40
	// Ticked off a moment ago and not moved down yet: { id: true }.
	property var resting: ({})
	// Ticked off by the pointer, a row stays put while the pointer is on it: a second click
	// there is meant for the same row, not for the one that would have moved up.
	property bool byHand: false
	property var over: null
	onOverChanged: if (byHand && Object.keys(resting).length) rested.restart()
	Timer { id: rested; interval: 620; onTriggered: if (!root.byHand || !root.resting[root.over]) root.settle() }
	readonly property var groups: {
		const all = Todo.groups(
			(
				carry ? Todo.dropped(Day.todos, carry.id, carry.group, carry.index, today) : Day.todos
			).map(t => t.done && resting[t.id] ? Object.assign({}, t, { done: false }) : t),
			today, 30
		);
		// While a row is carried, its own group and those after it are shown even when empty.
		if (!carry) return all;
		return Todo.GROUPS.map(
			(g, i) => all.find(x => x.name === g.name) ?? (
				i >= carry.home && carry.may.includes(g.name) ? Object.assign({ count: 0, list: [] }, g) : null
			)
		).filter(g => g);
	}
	readonly property var layout: {
		const at = {}, heads = {}, order = [];
		let y = 0;
		for (const g of groups) {
			heads[g.name] = { y, title: g.title, count: g.count };
			y += 28;
			for (const t of g.list) { at[t.id] = y; order.push(t.id); y += tall + 3; }
			y += 7;
		}
		return { at, heads, order, height: Math.max(0, y - 10) };
	}
	readonly property var order: layout.order
	readonly property var one: Day.todo(chosen)
	onOrderChanged: if (!order.includes(chosen)) {
		const n = Math.max(0, Math.min(place, order.length - 1));
		chosen = order[n] ?? null;
	} else place = order.indexOf(chosen)
	property int place: 0
	onChosenChanged: { place = Math.max(0, order.indexOf(chosen)); armed = ""; if (asking !== chosen) asking = null; Qt.callLater(see); }
	property bool ready: false
	onBegins: chosen = order[0] ?? null
	Component.onCompleted: { chosen = order[0] ?? null; Qt.callLater(() => root.ready = true); if (live) { look(true); lead(); } }
	Component.onDestruction: { away(); look(false); }
	onLiveChanged: { look(live); if (live) lead(); else { armed = ""; away(); settle(); } }
	onFreshens: Utakata.foresee()
	// Chooses the to-do that was clicked in Today.
	function lead() { if (Day.wanted === null) return; if (order.includes(Day.wanted)) chosen = Day.wanted; Day.wanted = null; }
	function settle() {
		rested.stop();
		byHand = false;
		if (!Object.keys(resting).length) return;
		// The choice stays at the same place in the list, on the next open to-do.
		if (resting[chosen]) {
			const n = order.indexOf(chosen);
			chosen = order.slice(n).concat(order.slice(0, n).reverse()).find(i => !resting[i] && !Day.todo(i)?.done) ?? chosen;
		}
		resting = {};
	}
	function see() {
		const y = layout.at[chosen];
		if (y === undefined) return;
		const first = order[0] === chosen ? 0 : y - 28, last = y + tall + 6, now = scroll.moving ? scroll.to : list.contentY;
		const to = Math.max(
			0, Math.min(layout.height - list.height, first < now ? first : last > now + list.height ? last - list.height : now)
		);
		if (to === now) return;
		if (!scroll.moving) scroll.jump(list.contentY);
		scroll.to = to;
	}

	Timer { id: disarm; interval: 3000; onTriggered: root.armed = "" }
	function twice(what: string, act) { if (armed === what) { armed = ""; act(); } else { armed = what; disarm.restart(); } }
	function tick(id, hand) {
		const was = Day.todo(id)?.done;
		if (was === undefined) return;
		byHand = !!hand;
		const still = Object.assign({}, resting);
		if (was) delete still[id]; else still[id] = true;
		resting = still;
		Day.tick(id);
		rested.restart();
	}
	// A session that already runs goes on, now for this to-do.
	function focusOn(id) { if (Session.on && !Session.pause) Session.want({ task: id }); else Session.start(id); Desk.panel = "session"; }
	function undo() { resting = {}; armed = ""; asking = null; Day.takeBack(); }
	function toss(id) { twice("drop" + id, () => Day.toss(id)); }
	function ask(id) { pick(id); if (one && !one.done) { armed = ""; asking = asking === id ? null : id; } }
	function write(what: string) {
		if (what === "edit" && !one || what === "edit" && writing === "edit" && editing === chosen) return;
		keepText();
		settle();
		armed = ""; wrong = false; asking = null;
		editing = what === "edit" ? chosen : null;
		said = what === "edit" ? Todo.say(one, new Date()) : "";
		field.text = what === "edit" ? said : Day.drafts[what] ?? "";
		writing = what;
		field.input.forceActiveFocus();
	}
	// Leaving loses nothing: an edit is saved, and new text waits as a draft (Day.drafts).
	function keepText() {
		if (writing === "edit") { if (field.text !== said) Day.rewrite(editing, field.text); }
		else if (writing) Day.draft(writing, field.text);
	}
	function away() { if (!writing) return; keepText(); writing = ""; editing = null; field.text = ""; }
	// Chooses a row. A new to-do or note being written stays open; an edit of another row is saved and closed.
	function pick(id) {
		if (writing === "edit" && id !== editing) { away(); root.forceActiveFocus(); }
		chosen = id;
		if (asking !== id) asking = null;
		armed = "";
	}
	function leave() {
		if (writing !== "edit") Day.draft(writing, "");
		writing = "";
		editing = null;
		wrong = false;
		field.text = "";
		root.forceActiveFocus();
	}
	function done() {
		const text = field.text;
		// Enter on an empty line closes the field.
		if (!text.trim()) { leave(); return; }
		if (writing === "note") { pad.add(text); leave(); return; }
		if (writing === "edit") { if (text === said || Day.rewrite(editing, text)) leave(); else wrong = true; return; }
		const id = Day.add(text);
		if (!id) { wrong = true; return; }
		field.text = ""; chosen = id;
	}
	readonly property var read: writing === "new" || writing === "edit" ? Todo.understood(Todo.read(field.text, date), date) : []

	// --- Dragged to another place or another day.
	// { id, group, index, home: index of the group it came from, may: groups it can go to }
	property var carry: null
	property real carryY: 0
	function lift(id) {
		const t = Day.todo(id), g = t ? Todo.group(t, today) : "done";
		if (g === "done") return false;
		settle(); pick(id);
		carry = {
			id, group: g, index: groups.find(x => x.name === g).list.findIndex(x => x.id === id),
			home: Todo.GROUPS.findIndex(x => x.name === g), may: t.rule ? ["today", "coming"] : ["today", "coming", "some"]
		};
		return true;
	}
	// y: the upper edge of the dragged row, in the list.
	function carryTo(y: real) {
		if (!carry) return;
		carryY = Math.max(-6, Math.min(layout.height, y));
		const middle = carryY + tall / 2, all = groups.filter(g => carry.may.includes(g.name)),
			into = all.filter(g => layout.heads[g.name].y + 14 <= middle).pop() ?? all[0];
		if (!into) return;
		const index = into.list.filter(t => t.id !== carry.id && layout.at[t.id] + tall / 2 < middle).length;
		if (into.name !== carry.group || index !== carry.index) carry = Object.assign({}, carry, { group: into.name, index });
	}
	function putDown(keep: bool) {
		const c = carry;
		if (!c) return;
		if (keep) Day.carryTodo(c.id, c.group, c.index);
		carry = null;
	}
	// Scrolls the list while a row is held near an edge.
	Timer {
		interval: 16; repeat: true; running: root.carry !== null
		onTriggered: {
			const y = root.carryY - list.contentY, by = y < 6 ? -5 : y + root.tall > list.height - 6 ? 5 : 0,
				to = Math.max(0, Math.min(root.layout.height - list.height, list.contentY + by)), went = to - list.contentY;
			if (by && Math.sign(went) === Math.sign(by)) { list.contentY = to; root.carryTo(root.carryY + went); }
		}
	}

	Keys.onPressed: e => {
		if (carry) { e.accepted = true; if (e.key === Qt.Key_Escape) putDown(false); return; }
		if (writing) {
			e.accepted = e.key === Qt.Key_Escape;
			if (e.accepted) leave();
			return;
		}
		const by = along(e.key);
		const side = e.key === Qt.Key_Left || e.key === Qt.Key_H ? -1 : e.key === Qt.Key_Right || e.key === Qt.Key_L ? 1 : 0;
		if (e.modifiers & (Qt.ControlModifier | Qt.MetaModifier)) return;
		e.accepted = true;
		if (e.modifiers & Qt.AltModifier) { if (Math.abs(by) === 1 && chosen) Day.shiftTodo(chosen, by); else e.accepted = false; return; }
		if (by) { if (order.length) chosen = order[Math.max(0, Math.min(order.length - 1, order.indexOf(chosen) + by))]; armed = ""; return; }
		if (e.isAutoRepeat) return;
		if (side) { if (one && !one.done) Day.slideTodo(chosen, side); return; }
		const n = e.key - Qt.Key_1;
		if (n >= 0 && n < 9) { if (notes[n]) openNote(notes[n].id); return; }
		switch (e.key) {
		case Qt.Key_A: case Qt.Key_N: write("new"); break;
		case Qt.Key_E: case Qt.Key_Return: case Qt.Key_Enter: write("edit"); break;
		case Qt.Key_Space: if (one) tick(chosen); break;
		case Qt.Key_Escape: if (asking !== null || armed) { asking = null; armed = ""; } else e.accepted = false; break;
		case Qt.Key_D: case Qt.Key_Delete: case Qt.Key_Backspace: if (one) toss(chosen); break;
		case Qt.Key_C: if (Day.complete) twice("clear", () => Day.tossDone()); break;
		case Qt.Key_U: undo(); break;
		case Qt.Key_F: if (one && !one.done && Stream.has("session")) focusOn(chosen); break;
		case Qt.Key_W: if (pad) write("note"); break;
		default: e.accepted = false;
		}
	}

	// --- The notes, from the scratchpad. They are only watched while this widget is in sight.
	readonly property var pad: Utakata.there ? Utakata : null
	property bool looks: false
	function look(on: bool) { if (on === looks) return; looks = on; Utakata.look(on); }
	readonly property var notes: (pad?.notes ?? []).slice(0, 4)
	function openNote(id: string) { Desk.close(); pad.open(id); }
	function ago(ms: double): string {
		const m = Math.floor((date.getTime() - ms) / 60000);
		return m < 1 ? "now" : m < 60 ? m + " min" : Words.dayOf(new Date(ms)) === today ? Qt.formatTime(new Date(ms), "HH:mm")
			: Todo.dayWord(Words.dayOf(new Date(ms)), today).replace("Since ", "");
	}

	Card {
		width: 476; height: root.insideHeight; pad: 12
		title: "To-dos"; symbol: "checklist"
		about: Day.due.length ? Day.due.length + " for today" : ""
		Press {
			visible: Day.before.length > 0
			aloud: "Undo"
			x: parent.width - width + 4; y: -30; width: back.implicitWidth + 16; height: 24
			area.anchors.margins: -3
			onPressed: root.undo()
			Row {
				id: back; anchors.centerIn: parent; spacing: 5
				Symbol { height: 24; text: "undo"; size: 16; color: Theme.soft }
				Label { height: 24; text: "Undo"; color: Theme.soft; font.pixelSize: Theme.type.small }
				KeyCap { anchors.verticalCenter: parent.verticalCenter; text: "U"; ink: Theme.soft }
			}
		}

		Field {
			id: field
			width: parent.width
			symbol: root.writing === "edit" ? "edit" : root.writing === "note" ? "edit_note" : "add"
			hint: root.writing === "note" ? "A quick note" : Day.drafts.new || "Call the bank tomorrow 10:00 !"
			wrong: root.wrong
			input.onTextChanged: root.wrong = false
			input.width: width - 52 - (ends.visible ? ends.width : 14)
			input.onActiveFocusChanged: if (input.activeFocus && !root.writing) root.write("new")
			onDone: root.done()
			Component.onCompleted: input.Keys.forwardTo = [root]
			KeyCap {
				visible: !root.writing; x: parent.width - width - 14
				anchors.verticalCenter: parent.verticalCenter
				text: "A"
				ink: Theme.soft
			}
			MouseArea {
				width: 40; height: parent.height
				cursorShape: Qt.IBeamCursor
				onClicked: if (root.writing) field.input.forceActiveFocus()
				else root.write("new")
			}
			FieldEnd {
				id: ends; visible: root.writing !== ""
				yes: root.writing === "edit" ? "Change" : "Add"
				onDone: root.done()
				onLeave: root.leave()
			}
		}
		Item {
			y: 46; width: parent.width; height: 28
			visible: open.value > 0.01; opacity: Math.min(1, open.value)
			Spring { id: open; to: root.writing === "new" || root.writing === "edit" ? 1 : 0; feel: Water.flow; epsilon: 0.003 }
			Label {
				x: 4; width: parent.width - 8; height: 26; visible: !root.read.length; color: Theme.soft; font.pixelSize: Theme.type.small
				text: root.wrong ? "What is there to do?" : "With a day if you like: “Friday 10:00”, “every Monday”, “some day”"
			}
			Row {
				spacing: 6
				Repeater {
					model: ["day", "time", "rule", "some", "important"]
					Rectangle {
						id: chip
						required property string modelData
						readonly property var said: root.read.find(p => p.kind === modelData) ?? null
						property string text: ""
						property string symbol: ""
						onSaidChanged: if (said) { text = said.text; symbol = said.symbol; }
						readonly property color ink: modelData === "important" ? Theme.peach : Theme.mark
						visible: said !== null
						onVisibleChanged: if (visible) pop.from(0.7)
						scale: pop.value
						Spring { id: pop; to: 1; feel: Water.drop; epsilon: 0.003 }
						width: inner.implicitWidth + 18; height: 26; radius: 13; color: Theme.alpha(ink, Theme.lightTheme ? 0.12 : 0.16)
						Row {
							id: inner
							anchors.centerIn: parent; spacing: 5
							Symbol { height: 26; text: chip.symbol; size: 15; color: chip.ink }
							Label {
								height: 26
								text: chip.text
								color: chip.ink
								font { pixelSize: Theme.type.small; weight: Font.Medium }
							}
						}
					}
				}
			}
		}

		Flickable {
			id: list
			y: 50 + open.value * 32; width: parent.width; height: parent.height - y
			contentHeight: root.layout.height; clip: true
			boundsBehavior: Flickable.StopAtBounds; flickableDirection: Flickable.VerticalFlick
			// A mouse drags the rows; touch scrolls the list.
			acceptedButtons: Qt.NoButton
			onHeightChanged: Qt.callLater(root.see)
			Spring { id: scroll; feel: Water.flow; onValueChanged: if (moving) list.contentY = value }
			// The group headings.
			Repeater {
				model: Todo.GROUPS
				Item {
					id: head
					required property var modelData
					readonly property var here: root.layout.heads[modelData.name] ?? null
					property real goal: 0
					onHereChanged: if (here) goal = here.y
					Component.onCompleted: if (here) goal = here.y
					Spring { id: headAt; to: head.goal; feel: Water.flow; enabled: root.ready }
					Spring { id: headIn; to: head.here ? 1 : 0; feel: Water.flow; epsilon: 0.004; enabled: root.ready }
					y: headAt.value; width: list.width; height: 26; opacity: headIn.value; visible: opacity > 0
					Row {
						x: 4; spacing: 7
						Label {
							height: 26
							text: head.modelData.title
							color: head.modelData.name === "today" ? Theme.text : Theme.soft
							font { pixelSize: Theme.type.small; weight: Font.DemiBold }
						}
						Label { height: 26; text: head.here?.count ?? ""; color: Theme.faint; font.pixelSize: Theme.type.small }
					}
					Press {
						readonly property bool sure: root.armed === "clear"
						visible: head.modelData.name === "done"
						x: parent.width - width - 2; y: 2; width: clear.implicitWidth + (sure ? 40 : 18); height: 22
						lit: sure ? Theme.red : Theme.hover; full: sure; warns: sure
						aloud: sure ? "Again to clear all that is done" : "Clear all that is done"
						onPressed: root.twice("clear", () => Day.tossDone())
						area.anchors.margins: -3
						area.onDoubleClicked: { }
						Symbol { visible: parent.sure; x: 9; height: parent.height; text: "warning"; size: 15; color: Theme.base }
						Row {
							id: clear
							anchors { centerIn: parent; horizontalCenterOffset: parent.sure ? 11 : 0 } spacing: 5
							Label {
								height: 22
								text: clear.parent.sure ? "Again to clear all that is done" : "Clear"
								color: clear.parent.sure ? Theme.base : Theme.soft
								font.pixelSize: Theme.type.small
							}
							KeyCap {
								visible: !clear.parent.sure
								anchors.verticalCenter: parent.verticalCenter
								text: "C"
								ink: Theme.soft
							}
						}
					}
				}
			}
			// Highlights: the row under the pointer, the chosen row, and its buttons.
			// Under a pointer that crosses several rows it does not run after it over all of them.
			Honey { id: near; anchors.fill: parent; leap: 1.6; brisk: true }
			Honey { id: lit; anchors.fill: parent }
			Honey { id: does; anchors.fill: parent }
			// A deleted row fades out where it was, while the others close up.
			Stays { id: stays; items: root.order; key: i => i; live: root.live }
			Repeater {
				model: ScriptModel { values: stays.all.map(s => s.item) }
				Item {
					id: row
					required property var modelData
					property var t: ({ name: "", done: false })
					readonly property var now: Day.todo(modelData)
					onNowChanged: if (now) t = now
					readonly property bool picked: root.chosen === modelData
					readonly property bool sure: root.armed === "drop" + modelData
					readonly property bool late: !t.done && t.day !== undefined
						&& (t.day < root.today || t.day === root.today && t.time !== undefined && Todo.due(t) < root.date.getTime())
					readonly property var stay: stays.all.find(s => s.item === modelData) ?? null
					enabled: stay?.there ?? false
					readonly property var aim: root.layout.at[modelData]
					onAimChanged: if (aim !== undefined) goal = aim
					property real goal: 0
					width: list.width; height: root.tall
					readonly property bool held: root.carry?.id === modelData
					onHeldChanged: if (!held) at.from(root.carryY)
					z: held ? 2 : 0
					y: held ? root.carryY : at.value; opacity: stay?.seen ?? 0
					Spring { id: at; to: row.goal; feel: Water.flow }
					Component.onCompleted: { if (now) t = now; if (aim !== undefined) goal = aim; at.from(goal); }

					Rectangle {
						visible: row.held; anchors.fill: parent; radius: Theme.round.inner
						color: Theme.mix(Theme.raised, Theme.text, 0.09)
					}
					Lies { of: near; on: over.containsMouse && !row.picked; colour: Theme.alpha(Theme.text, 0.05) }
					Lies { of: lit; on: row.picked; name: row.t.name }
					// A click chooses the row, another on its text edits it, the right button asks for
					// the day, and dragging up or down moves it.
					MouseArea {
						id: over
						anchors { fill: parent; topMargin: -1.5; bottomMargin: -1.5 }
						hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton
						readonly property bool words: mouseX > 42 && mouseX < 46 + name.width
						cursorShape: row.held ? Qt.ClosedHandCursor : words && row.picked && !row.t.done ? Qt.IBeamCursor : Qt.ArrowCursor
						property real fromX: 0
						property real fromY: 0
						property bool went: false
						onContainsMouseChanged: if (containsMouse) root.over = row.modelData;
						else if (root.over === row.modelData) root.over = null
						onPressed: e => { fromX = e.x; fromY = e.y; went = false; preventStealing = false; }
						onPositionChanged: e => {
							if (!(e.buttons & Qt.LeftButton) || e.source !== Qt.MouseEventNotSynthesized) return;
							if (!went) {
								const by = Math.abs(e.y - fromY);
								if (by < 7 || by < Math.abs(e.x - fromX) || !root.lift(row.modelData)) return;
								went = true; preventStealing = true;
							}
							root.carryTo(mapToItem(list.contentItem, 0, e.y).y - fromY);
						}
						onReleased: if (went) root.putDown(true)
						onCanceled: root.putDown(false)
						onClicked: e => {
							if (went) return;
							if (e.button === Qt.RightButton) root.ask(row.modelData);
							else if (words && row.picked && !row.t.done) root.write("edit");
							else root.pick(row.modelData);
						}
						onDoubleClicked: e => {
							if (e.button === Qt.LeftButton && e.x > 42) { root.pick(row.modelData); root.write("edit"); }
						}
					}
					// The circle: a spring fills it, and a ring spreads out from it once.
					Item {
						id: circle
						x: 4; width: 34; height: parent.height
						readonly property color ink: row.t.important && !row.t.done ? Theme.peach : Theme.green
						Spring { id: fill; to: row.t.done ? 1 : 0; feel: Water.drop; epsilon: 0.004 }
						Spring { id: ring; to: 1; value: 1; feel: Water.calm; epsilon: 0.01 }
						Connections {
							target: row
							function onTChanged() { if (row.t.done && !circle.was && root.ready) ring.from(0); circle.was = row.t.done; }
						}
						property bool was: row.t.done
						Rectangle {
							anchors.centerIn: parent; visible: ring.moving
							width: 20 + ring.value * 22; height: width; radius: width / 2
							color: "transparent"
							border { width: 2; color: Theme.alpha(Theme.green, Math.max(0, 0.7 * (1 - ring.value))) }
						}
						Rectangle {
							anchors.centerIn: parent; width: 20; height: 20; radius: 10
							color: "transparent"
							border {
								width: 1.8
								color: Theme.mix(
									row.t.important ? Theme.peach : Theme.faint, Theme.green, Math.max(0, Math.min(1, fill.value))
								)
							}
						}
						Rectangle {
							anchors.centerIn: parent; width: 20; height: 20; radius: 10
							scale: Math.max(0, fill.value)
							visible: scale > 0.01
							color: Theme.green
							Symbol { anchors.centerIn: parent; text: "check"; size: 15; color: Theme.base } }
						Rectangle {
							anchors.centerIn: parent
							visible: over.containsMouse && over.mouseX < 40; width: 20; height: 20
							radius: 10
							color: Theme.alpha(circle.ink, 0.25)
						}
						// Everything left of the text. The second click of a double click does nothing.
						MouseArea {
							x: -4; y: -1.5; width: 42; height: parent.height + 3
							Accessible.role: Accessible.CheckBox; Accessible.name: row.t.name; Accessible.checkable: true; Accessible.checked: row.t.done
							Accessible.onPressAction: root.tick(row.modelData, true)
							cursorShape: Qt.PointingHandCursor
							onClicked: root.tick(row.modelData, true)
							onDoubleClicked: { }
						}
					}
					Label {
						id: name
						x: 42; height: parent.height; width: Math.max(40, Math.min(implicitWidth, (row.asks ? days.x : more.x) - x - 10))
						text: row.t.name; font.pixelSize: Theme.type.body + 1
						color: Theme.mix(Theme.text, Theme.soft, Math.max(0, Math.min(1, fill.value)))
						Rectangle {
							y: parent.height / 2 + 1; height: 1.4; radius: 1
							width: parent.width * Math.max(0, Math.min(1, fill.value))
							visible: width > 0.5
							color: Theme.soft
						}
					}
					readonly property bool asks: root.asking === modelData && !t.done
					Row {
						id: days
						visible: row.asks
						x: parent.width - width - 8; anchors.verticalCenter: parent.verticalCenter; spacing: 5
						Repeater {
							model: [["Today", 0], ["Tomorrow", 1], ["In a week", 7], ["Some day", -1]]
							Button {
								required property var modelData
								readonly property int by: modelData[1]
								visible: by >= 0 || !row.t.rule
								implicitHeight: 28; honey: does; text: modelData[0]
								chosen: by < 0 ? !!row.t.some : !row.t.some && (row.t.day ?? root.today) === root.today + by
								onPressed: {
									root.asking = null;
									Day.putTodo(
										row.modelData,
										by < 0 ? { day: null, time: null, some: true } : { day: root.today + by, some: false }
									);
								}
							}
						}
					}
					Row {
						id: more
						visible: !row.asks
						x: parent.width - width - 8; height: parent.height; spacing: 7
						Label {
							visible: !!row.t.spent && !row.sure; height: parent.height
							text: Todo.lasted(row.t.spent ?? 0)
							color: Theme.faint
							font.pixelSize: Theme.type.small
						}
						Symbol { visible: !!row.t.rule && !row.sure; height: parent.height; text: "repeat"; size: 15; color: Theme.soft }
						Symbol {
							visible: !!row.t.important && !row.t.done && !row.sure
							height: parent.height
							text: "priority_high"
							size: 17
							color: Theme.peach
						}
						Label {
							visible: text !== "" && !row.sure
							height: parent.height; font { pixelSize: Theme.type.small; weight: Font.Medium; features: ({ tnum: 1 }) }
							color: row.late ? Theme.peach : row.t.day === root.today && !row.t.done ? Theme.text : Theme.soft
							text: {
								if (row.t.done) return row.t.at ? Todo.dayWord(Words.dayOf(new Date(row.t.at)), root.today) : "";
								const s = [
									row.t.day !== undefined && row.t.day !== root.today ? Todo.dayWord(row.t.day, root.today) : "",
									row.t.time !== undefined ? Words.clock(row.t.time) : ""
								].filter(s => s).join("  ");
								// Since when it is late gives way to the buttons of the chosen row.
								return s ? row.late ? row.picked ? "Late" : "Late · " + s : s : "";
							}
							MouseArea {
								anchors { fill: parent; leftMargin: -4; rightMargin: -4 }
								enabled: !row.t.done
								cursorShape: Qt.PointingHandCursor
								onClicked: root.ask(row.modelData)
							}
						}
						Button {
							visible: row.picked && !row.sure && !row.t.done
							anchors.verticalCenter: parent.verticalCenter
							implicitHeight: 28
							honey: does
							symbol: "event"
							aloud: "Another day"
							onPressed: root.ask(row.modelData)
						}
						Button {
							visible: row.picked && !row.sure && !row.t.done && Stream.has("session")
							anchors.verticalCenter: parent.verticalCenter
							implicitHeight: 28
							honey: does
							symbol: "self_improvement"
							aloud: "Focus on it"
							onPressed: root.focusOn(row.modelData)
						}
						Button {
							visible: row.picked && !row.sure && !row.t.done
							anchors.verticalCenter: parent.verticalCenter
							implicitHeight: 28
							honey: does
							symbol: "edit"
							aloud: "Change it"
							key: "E"
							onPressed: root.write("edit")
						}
						Button {
							visible: row.picked
							armed: row.sure
							anchors.verticalCenter: parent.verticalCenter
							implicitHeight: 28
							honey: does
							symbol: "delete"
							text: row.sure ? "Again to delete" : ""
							key: "D"
							onPressed: root.toss(row.modelData)
							area.onDoubleClicked: { }
						}
					}
				}
			}
		}
		Rectangle {
			y: parent.height - height; width: parent.width; height: 26
			visible: opacity > 0; opacity: Math.max(0, Math.min(1, (list.contentHeight - list.height - list.contentY) / 26))
			gradient: Gradient {
				GradientStop { position: 0; color: Theme.alpha(Theme.raised, 0) }
				GradientStop { position: 1; color: Theme.raised }
			}
		}
		MouseArea { anchors.fill: nothing; visible: nothing.there; cursorShape: Qt.PointingHandCursor; onClicked: root.write("new") }
		Nothing {
			id: nothing
			there: !root.order.length; enaga: root
			anchors.horizontalCenter: parent.horizontalCenter; y: 104 + open.value * 14
			symbol: "checklist"; title: "Nothing to do"; room: 380
			text: "Click here or press A, and write it as you would say it.\n“Pay the rent by Friday”, “Water the plants every Monday”."
		}
	}

	// --- The day so far.
	Card {
		id: day
		x: 488; width: 264; height: 128; wave: 1; pad: 14
		readonly property int left_: Day.due.length
		readonly property int did: Day.didToday
		readonly property var next: Day.due.filter(t => Todo.due(t) > root.date.getTime()).sort((a, b) => a.time - b.time)[0] ?? null
		Ring {
			y: 2; implicitWidth: 96; implicitHeight: 96; colour: Theme.hue("green"); water: "pool"
			value: day.did + day.left_ ? day.did / (day.did + day.left_) : 0
			Figure {
				anchors.centerIn: parent; visible: day.left_ > 0
				text: day.left_
				size: day.left_ > 99 ? Theme.type.figure : Theme.type.large
			}
			// The bird sits in the ring when all is done. With no to-dos at all it is over the empty list instead.
			Item { id: tail; z: -1; x: enaga.x; y: enaga.y; opacity: enaga.shown }
			Perch {
				id: enaga; x: 48; y: 88
				size: 0.46
				behind: tail
				widget: root
				free: !day.left_ && root.order.length > 0
				greets: day.did ? "nod" : ""
			}
			Symbol {
				anchors.centerIn: parent; visible: !day.left_ && !enaga.used
				text: day.did ? "done_all" : "sunny"
				size: 34
				color: Theme.green
			}
		}
		Column {
			x: 110; width: parent.width - x; anchors.verticalCenter: parent.verticalCenter; spacing: 2
			Title { width: parent.width; text: day.left_ ? "left today" : day.did ? "All done" : "A free day" }
			Label {
				width: parent.width
				color: Theme.soft
				font.pixelSize: Theme.type.small
				// One from an older list does not say when it was done, and "none" beside its tick would be wrong.
				text: day.did ? day.did + " done today" : Day.todos.some(t => t.done && !t.at) ? Day.complete + " done" : day.left_ ? "None done today" : "Nothing is due"
			}
			Label { width: parent.width; topPadding: 6; visible: day.next !== null; text: day.next?.name ?? ""; font.weight: Font.Medium }
			Label {
				width: parent.width; visible: day.next !== null
				color: Theme.mark
				font.pixelSize: Theme.type.small
				text: day.next ? "in " + Words.length(Math.ceil((Todo.due(day.next) - root.date.getTime()) / 60000) * 60000) : ""
			}
		}
	}

	// --- Quick notes.
	Card {
		x: 488; y: 138; width: 264; height: 258; wave: 2; pad: 12
		title: "Quick notes"; symbol: "edit_note"
		Press {
			visible: root.pad !== null
			x: parent.width - width + 4; y: -30; width: 26 + w.implicitWidth; height: 24
			aloud: "Write a note"
			area.anchors.margins: -3
			onPressed: root.write("note")
			Row {
				anchors.centerIn: parent; spacing: 5
				Symbol { height: 24; text: "add"; size: 16; color: Theme.soft }
				KeyCap { id: w; anchors.verticalCenter: parent.verticalCenter; text: "W"; ink: Theme.soft }
			}
		}
		Honey { id: leaves; anchors.fill: parent }
		Column {
			width: parent.width
			Stays { id: leafs; items: root.notes; live: root.live }
			Repeater {
				model: ScriptModel { values: leafs.all }
				Stay { id: leaf; tall: 48; gap: 4; Press {
					id: note
					aloud: n.title || "Untitled"
					// Kept while a row fades out.
					property int index: 0
					readonly property int now: leaf.at
					onNowChanged: if (now >= 0) index = now
					Component.onCompleted: index = Math.max(0, now)
					readonly property var n: leaf.item ?? { title: "", more: "", changed: 0, locked: false }
					y: leaf.slip; width: leaf.width; height: leaf.room; radius: Theme.round.inner
					honey: leaves; rest: Theme.alpha(Theme.text, 0.035); lit: Theme.alpha(Theme.text, 0.07)
					onPressed: root.openNote(n.id)
					Label { x: 10; y: 6; height: 19; width: parent.width - 84; text: note.n.title || "Untitled"; font.weight: Font.Medium }
					Label {
						x: 10; y: 25; height: 17; width: parent.width - 44
						text: note.n.locked ? "Locked" : String(note.n.more ?? "").replace(/\s*\n\s*/g, "  ")
						color: Theme.soft
						font.pixelSize: Theme.type.small
					}
					Label {
						x: parent.width - width - 10; y: 6; height: 19
						text: root.ago(note.n.changed)
						color: Theme.soft
						font.pixelSize: Theme.type.note
					}
					Label {
						x: parent.width - width - 10; y: 25; height: 17
						text: note.index + 1
						color: Theme.faint
						font.pixelSize: Theme.type.note
					}
				} }
			}
		}
		MouseArea {
			anchors.fill: blank; visible: blank.there && root.pad !== null
			cursorShape: Qt.PointingHandCursor
			onClicked: root.write("note")
		}
		Nothing {
			id: blank
			there: !root.notes.length
			anchors.horizontalCenter: parent.horizontalCenter; y: 26; room: parent.width
			symbol: "edit_note"; title: root.pad ? "No notes yet" : "No scratchpad"
			text: root.pad ? "Click or press W to write one."
				: Without.out("utakata") ? "Utakata is left out. The settings bring it back."
				: "Utakata is not installed. Run ./setup.sh utakata in your Kazahana folder."
		}
	}
}
