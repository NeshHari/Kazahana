import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi
// By folder: Quickshell has no qs.today, since only a widget uses it.
import "../today"
import "../today/layout.mjs" as Layout
import "../sky.mjs" as Sky
import "../tasks.mjs" as Todo
import "../words.mjs" as Words

// The day at a glance: a picture of it with the time, the events and what comes next,
// and below it cards for to-dos, weather, timers, music, notices and habits. A card with
// nothing to show is left out and the others take its room (today/layout.mjs); with no
// cards the picture fills the widget. The arrows move the choice, Space does the obvious
// thing with it, and Enter opens its widget.
Widget {
	id: root
	insideWidth: 720; insideHeight: 420
	wants: writing ? field.input : root

	// --- The time. Seconds only while a focus session runs.
	SystemClock { id: clock; precision: SystemClock.Minutes; enabled: root.live }
	readonly property double time: { clock.date; live; return Date.now(); }
	readonly property var date: new Date(time)
	readonly property real hour: date.getHours() + date.getMinutes() / 60
	property double tick_: Date.now()
	Timer {
		interval: 1000
		repeat: true
		triggeredOnStart: true
		running: root.live && Session.on && !Session.held
		onTriggered: root.tick_ = Date.now()
	}
	property bool watched: false
	readonly property bool watches: live && Music.player !== null
	onWatchesChanged: watch(watches)
	function watch(on: bool) { if (on !== watched) { watched = on; Music.watch(on); } }
	// The widget may be made long before it is seen, when there was nothing to choose yet.
	property bool touched: false
	onLiveChanged: { if (live) { WeatherState.refresh(); if (!touched) chosen = first(); } else { settle(); away(); } }
	onFreshens: { WeatherState.refresh(); Music.look(); }
	Component.onCompleted: {
		WeatherState.refresh();
		watch(watches);
		if (!stops.some(s => s.id === chosen)) chosen = first();
		Qt.callLater(() => root.ready = true);
	}
	Component.onDestruction: { away(); watch(false); }
	property bool ready: false

	readonly property var weather: WeatherState.weather
	readonly property bool whole: Sky.whole(weather)
	readonly property var forecast: whole ? Sky.days(weather, time)[0] ?? null : null
	readonly property var sun: Layout.light(
		forecast,
		forecast ? !(Sky.hour(weather, Math.round((forecast.at - Sky.read(weather.hours.start)) / 3600000) + 12)?.night ?? true) : false,
		weather?.offset, -date.getTimezoneOffset() * 60
	)
	readonly property int dayOfYear: Words.dayOf(date) - Words.day(date.getFullYear(), 1, 1) + 1
	readonly property var timed: Agenda.today.filter(e => !e.allDay)
	readonly property var whole_: Agenda.today.filter(e => e.allDay)
	// The hour of a moment as the clock shows it, also on days when the clocks change.
	// It depends on dayNow, not on "date": that changes every minute, and DayLine would rebuild its events each time.
	readonly property int dayNow: Words.dayOf(date)
	function wall(ms: double): real {
		const d = new Date(ms), by = Words.dayOf(d) - dayNow;
		return by < 0 ? 0 : by > 0 ? 24 : d.getHours() + d.getMinutes() / 60;
	}
	readonly property var next: Agenda.next
	// From 16:00 on, when nothing is left today: the first event of tomorrow.
	readonly property var tomorrow: !next && hour >= 16 ? Agenda.on(Agenda.day + 1).find(e => !e.allDay) ?? null : null
	readonly property var coming: next ?? tomorrow

	// --- To-dos: open ones for today, then those done today.
	property var resting: ({})
	// Ticked off by the pointer, a row stays while the pointer is on it, as in Tasks.
	property bool byHand: false
	Timer { id: rested; interval: 620; onTriggered: if (!root.byHand || !root.resting[dues.over]) root.settle() }
	function doneNow(t): bool { return t.done && !resting[t.id]; }
	readonly property var did: Day.todos.filter(t => t.done && t.at && Words.dayOf(new Date(t.at)) === Day.today)
	readonly property var due: [
		...Day.todos.filter(t => !doneNow(t) && Todo.group(Object.assign({}, t, { done: false }), Day.today) === "today"),
		...did.filter(doneNow).sort((a, b) => b.at - a.at)
	].map(t => t.id)

	// --- Timers, alarms and the focus session, the most pressing first.
	readonly property var runs: {
		const out = Day.ringing.filter(r => r.kind === "alarm").map(
			r => ({ kind: "alarm", id: r.id, name: r.name || "Alarm", left: 0, total: 1, hue: "red", still: false, over: true })
		);
		const all = Day.timers.map(
			t => ({
				kind: "timer", id: t.id, name: t.name || Day.lasts(t.total) + " timer", left: Day.leftOf(t), total: t.total, hue: t.hue,
				still: !t.end, over: Day.leftOf(t) === 0
			})
		).filter(t => !t.still || t.left < t.total);
		out.push(...all.filter(t => t.over));
		if (Session.on) out.push({
			kind: "session", id: 0, name: Session.pause ? "Break" : Session.task?.name ?? "Focus", total: Session.total,
			still: Session.held, over: false, hue: Session.pause ? "green" : "mauve",
			left: Session.held ? Session.left
				: Math.max(0, Math.min(Session.total, Math.ceil((Session.run.end - Math.max(tick_, Session.now)) / 1000))) });
		out.push(...all.filter(t => !t.over && !t.still).sort((a, b) => a.left - b.left), ...all.filter(t => t.still));
		return out;
	}

	// --- The cards that have something to show, the most important first, and where each goes.
	readonly property string speaking: [
		due.length ? "due" : "", WeatherState.now ? "sky" : "", runs.length ? "run" : "",
		Music.player && (Music.title || Music.playing) ? "song" : "",
		Notices.all.length ? "notices" : "", Habits.all.length ? "habits" : ""].filter(s => s && (Stream.has(opens[s]) || s === "run" && focuses)).join(" ")
	readonly property var layout: Layout.places(speaking.split(" ").filter(s => s), insideWidth, insideHeight)
	// Whether the widgets behind them are there, or left out (Without.qml).
	readonly property bool writes: Stream.has("tasks")
	readonly property bool focuses: Stream.has("session")
	readonly property bool free: speaking === ""
	readonly property var slots: layout.at
	readonly property int most: slots.due ? (r => r.across * r.down)(Layout.rows(slots.due)) : 0
	readonly property var listed: due.slice(0, most)

	// --- What the arrows can reach: { id, card, key, x, y, w, h }
	readonly property var stops: {
		const out = [{ id: "day", card: "day", key: null, x: 0, y: 0, w: insideWidth, h: layout.day }];
		if (free) {
			let x = 18;
			for (const b of [write_, focus_, where_].filter(b => b.there)) {
				out.push({ id: b.name, card: b.name, key: null, x, y: layout.day - 52, w: b.width, h: b.height });
				x += b.width + 10;
			}
		}
		for (const card in slots) {
			const s = slots[card], all = card === "due" ? listed : card === "habits" ? Habits.all.map(h => h.id) : null;
			if (!all) { out.push({ id: card, card, key: null, x: s.x, y: s.y, w: s.w, h: s.h }); continue; }
			all.forEach((key, i) => {
				const r = card === "due" ? Layout.row(s, i) : Layout.habit(s, i, all.length);
				out.push({ id: card + " " + key, card, key, x: s.x + r.x, y: s.y + r.y, w: r.w, h: r.h });
			});
		}
		return out;
	}
	property string chosen: ""
	// Its index in stops, and the stop chosen before the picture of the day.
	property int place: 0
	property string before: ""
	readonly property var stop: stops.find(s => s.id === chosen) ?? stops[0]
	function first(): string { return (stops[1] ?? stops[0]).id; }
	onStopsChanged: {
		const n = stops.findIndex(s => s.id === chosen);
		if (n >= 0) { place = n; return; }
		if (!ready || !chosen) return;
		chosen = stops[Math.max(0, Math.min(stops.length - 1, place))].id;
	}
	function step(dx: int, dy: int) {
		touched = true;
		// The picture spans the whole width: down from it goes back to the last stop.
		let to = chosen === "day" ? (dy > 0 ? stops.find(s => s.id === before)?.id ?? first() : chosen)
			: Layout.step(stops, chosen, dx, dy);
		if (to === chosen && dy < 0) to = "day";
		if (to === chosen) return;
		if (chosen !== "day") before = chosen;
		chosen = to; place = stops.findIndex(s => s.id === to);
	}

	readonly property var opens: ({
		day: "calendar", due: "tasks", sky: "weather", run: "clock", song: "music", notices: "notifications", habits: "session",
		write: "tasks", focus: "session", where: "weather"
	})
	readonly property string to: stop.card === "run" && runs[0]?.kind === "session" ? "session" : opens[stop.card]
	function go(card) {
		if (card === "day") Day.wantedDay = Agenda.day;
		lead(card === "run" && runs[0]?.kind === "session" ? "session" : opens[card]);
	}
	function lead(name: string) { if (Stream.has(name)) Desk.panel = name; else Sounds.play("no"); }
	function enter() { if (stop.card === "write" || stop.card === "focus") act(); else lead(to); }
	function show(id) { Day.wanted = id; go("due"); }
	function tick(id, hand) {
		byHand = !!hand; touched = true;
		const was = Day.todo(id)?.done;
		if (was === undefined) return;
		const still = Object.assign({}, resting);
		if (was) delete still[id]; else still[id] = true;
		resting = still;
		awayLast = false;
		Day.tick(id);
		rested.restart();
	}
	function settle() {
		rested.stop();
		byHand = false;
		if (!Object.keys(resting).length) return;
		// The choice stays at the same place in the list, on the next open to-do.
		if (stop.card === "due" && resting[stop.key]) {
			const n = due.indexOf(stop.key), open = i => !resting[i] && !Day.todo(i)?.done,
				on = due.slice(n).find(open) ?? due.slice(0, n).reverse().find(open);
			if (on !== undefined) chosen = "due " + on;
		}
		resting = {};
	}
	function run() {
		const r = runs[0];
		if (!r) return;
		if (r.over) Day.stop(r.kind, r.id);
		else if (r.kind === "session") Session.toggle();
		else Day.toggle(r.id);
	}
	function openLink() { if (next?.link) { Desk.close(); Desk.start(["xdg-open", next.link]); } }
	// Puts away the newest notice, the one shown. Undo brings it back for a few seconds.
	property bool awayLast: false
	function putAway() {
		const all = Notices.all;
		if (!all.length) return;
		Notices.putAway([all[all.length - 1]], 1, "Put away");
		awayLast = true;
	}
	function undo() {
		if (awayLast && Notices.lastAway) { Notices.takeBack(); return; }
		resting = {}; Day.takeBack();
	}
	function act() { does(stop.card, stop.key); }
	function does(card: string, key) {
		switch (card) {
		case "day": openLink(); break;
		case "due": tick(key); break;
		case "sky": if (WeatherState.places.length > 1) WeatherState.step(1); else WeatherState.ask(0); break;
		case "run": run(); break;
		case "song": Music.toggle(); break;
		case "notices": putAway(); break;
		case "habits": Habits.tick(key, Day.today); break;
		case "write": write(); break;
		case "focus": Session.start(); break;
		case "where": Desk.panel = "weather"; break;
		}
	}
	readonly property string word: {
		switch (stop.card) {
		case "day": return next?.link ? "Open link" : "";
		case "due": return Day.todo(stop.key)?.done ? "Open again" : "Done";
		case "sky": return WeatherState.places.length > 1 ? "Next place" : "Ask again";
		case "run": return runs[0]?.over ? "Stop" : runs[0]?.still ? "Go on" : "Pause";
		case "song": return Music.playing ? "Pause" : "Play";
		case "notices": return "Put away";
		case "habits": return Habits.all.find(h => h.id === stop.key)?.days.includes(Day.today) ? "Not done" : "Done";
		default: return "";
		}
	}

	// --- Writing a to-do.
	property bool writing: false
	property bool wrong: false
	// What was written for another day is not on this page: the empty field says where it went.
	property string kept: ""
	readonly property var read: writing ? Todo.understood(Todo.read(field.text, date), date) : []
	function write() { settle(); wrong = false; kept = ""; field.text = Day.drafts.new ?? ""; writing = true; field.input.forceActiveFocus(); }
	function leave() { if (!writing) return; writing = false; wrong = false; Day.draft("new", ""); root.forceActiveFocus(); }
	// Unfinished text is kept as a draft, here and in Tasks.
	function away() { if (!writing) return; writing = false; wrong = false; Day.draft("new", field.text); }
	function done() {
		if (!field.text.trim()) { leave(); return; }
		awayLast = false;
		const id = Day.add(field.text);
		if (!id) { wrong = true; return; }
		field.text = "";
		if (due.includes(id)) { chosen = "due " + id; kept = ""; } else kept = "“" + Day.todo(id).name + "” is in To-dos now";
	}

	// The hints show Undo or Focus, not both: the line would wrap, and the panel would grow under the pointer.
	readonly property bool backs: Day.before.length > 0 || awayLast && Notices.lastAway !== null
	keys: writing ? [["Enter", field.text.trim() ? "Add" : "Done"], ["Esc", "Back"]]
		: [
			["← ↑ ↓ →", "Choose"], ...(word ? [["Space", word]] : []),
			...(
				stop.card === "write" ? [["Enter", "Write"]] : stop.card === "focus" ? [["Enter", "Start"]]
				: Stream.has(to) ? [["Enter", Stream.about(to).title]] : []
			),
			...(free || !writes ? [] : [["A", "New to-do"]]),
			...(backs ? [["U", "Undo"]] : free || Session.on || !focuses ? [] : [["F", "Focus"]])]
	says: !live ? null : ({
		chosen, word, to, cards: speaking, stops: stops.map(s => s.id), next: coming?.title ?? "", writing, whole: song_.whole,
		day: layout.day, sun: { rise: sun.rise, set: sun.set, known: sun.known }, hour, greeting: greets.text, text: field.text,
		link: link.visible,
		light: (stop.card === "due" ? dues.lit : stop.card === "habits" ? habits.lit : freeLit).under?.name ?? "", marks,
		still: !dues.lit.moving && !habits.lit.moving && !freeLit.moving,
		slots: Object.keys(slots).map(k => [k, slots[k].x, slots[k].y, slots[k].w, slots[k].h]) })
	Keys.onPressed: e => {
		if (writing) { e.accepted = e.key === Qt.Key_Escape; if (e.accepted) leave(); return; }
		if (e.modifiers & (Qt.ControlModifier | Qt.MetaModifier | Qt.AltModifier)) return;
		e.accepted = true;
		switch (e.key) {
		case Qt.Key_Left: case Qt.Key_H: step(-1, 0); return;
		case Qt.Key_Right: case Qt.Key_L: step(1, 0); return;
		case Qt.Key_Up: case Qt.Key_K: step(0, -1); return;
		case Qt.Key_Down: case Qt.Key_J: step(0, 1); return;
		}
		if (e.isAutoRepeat) return;
		switch (e.key) {
		case Qt.Key_Space: act(); break;
		case Qt.Key_Return: case Qt.Key_Enter: enter(); break;
		case Qt.Key_A: case Qt.Key_N: if (writes) write(); else e.accepted = false; break;
		case Qt.Key_F: if (!focuses) e.accepted = false; else if (Session.on) Session.toggle(); else Session.start(); break;
		case Qt.Key_W: if (free && where_.there) Desk.panel = "weather"; else e.accepted = false; break;
		case Qt.Key_U: undo(); break;
		default: e.accepted = false;
		}
	}

	// --- The card to outline as chosen. Rows within a card have their own highlight instead,
	// which moves from one to the next.
	readonly property string marks: !writing && stop.key === null ? stop.card : ""
	// --- The picture of the day and the text on it.
	DayLine {
		id: day
		width: root.insideWidth; height: tall.value
		Spring { id: tall; to: root.layout.day; feel: Water.flow; enabled: root.ready && root.live }
		Spring { id: deep; to: root.free ? 150 : root.layout.day > 200 ? 74 : 54; feel: Water.flow; enabled: root.ready && root.live }
		sea: deep.value; live: root.live
		hour: root.hour; sun: root.sun; moonAge: Sky.moon(root.time).age
		noon: WeatherState.place ? Layout.noon(Number(WeatherState.place.lat), root.dayOfYear) : 40
		events: root.timed.map(
			e => ({ from: root.wall(e.start), to: Math.max(root.wall(e.start), root.wall(e.end)), hue: e.colour, name: e.title })
		)
		dots: Day.due.filter(t => t.time !== undefined && (t.day ?? Day.today) === Day.today).map(t => ({ at: t.time / 60, hue: "peach" }))
		written: root.free
		// The sun and the moon keep clear of what is written in the sky.
		words: [greets, ...(comes.visible ? [title, soon, where, link] : []), birthday].filter(t => t.visible)
			.map(t => {
				const by = t === greets || t === birthday ? null : comes;
				return { x: t.x + (by?.x ?? 0), y: t.y + (by?.y ?? 0), w: t.width, h: t.height };
			}).concat({ x: 18, y: moment.y, w: moment.wide, h: moment.height })
		MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.go("day") }
		Edge { z: 5; on: root.marks === "day" }

		// The time over the date, and the greeting beside them, not below, where the sun rises.
		Moment {
			id: moment
			readonly property real grown: Math.max(0, Math.min(1, (day.height - 200) / 110))
			// It stands in the middle of its width; what is seen of it begins at the margin.
			readonly property real wide: Math.max(clockWidth, page.width)
			x: Math.round(18 - (width - wide) / 2); y: 16; width: 200 + 40 * grown
			shape: "large"; size: Math.round(48 + 12 * grown); time: root.date; live: root.live
		}
		Title {
			id: greets; x: 18 + moment.wide + 18; y: 12; height: 28
			text: Layout.greeting(root.hour, root.sun)
			size: Theme.type.title
		}

		// What comes next, and how long until then.
		Item {
			id: comes
			x: parent.width - width - 18; y: 12; width: Math.min(280, parent.width - 36 - greets.x - greets.width)
			visible: root.coming !== null
			Title {
				id: title; anchors.right: parent.right; width: Math.min(implicitWidth, parent.width)
				height: 28
				text: root.coming?.title ?? ""
				size: Theme.type.title
			}
			Label {
				id: soon
				y: 28; anchors.right: parent.right; height: 22; color: Theme.mark; font { pixelSize: Theme.type.lead; weight: Font.Medium }
				readonly property string when: root.coming ? Words.when(root.coming, root.time) : ""
				text: root.tomorrow ? "tomorrow at " + Qt.formatTime(new Date(root.tomorrow.start), "HH:mm")
					: when === "now" ? "now, until " + Qt.formatTime(new Date(root.coming.end), "HH:mm") : when
			}
			// The link stands beside it, not below, where it would be in the sun's way.
			Label {
				id: where
				y: link.visible ? 56 : 50; anchors { right: link.visible ? link.left : parent.right; rightMargin: link.visible ? 10 : 0 }
				width: Math.min(implicitWidth, parent.width - (link.visible ? link.width + 10 : 0)); height: 18; color: Theme.soft
				readonly property string at: root.coming?.place?.includes("://") ? "Video call" : root.coming?.place ?? ""
				text: [
					root.next && root.next.start > root.time
						? Qt.formatTime(new Date(root.next.start), "HH:mm") + " to " + Qt.formatTime(new Date(root.next.end), "HH:mm")
						: "",
					at
				].filter(s => s).join("   ·   ")
				visible: text !== ""
			}
			Press {
				id: link
				aloud: "Open its link"
				y: 52; anchors.right: parent.right
				visible: !!root.next?.link
				width: open.implicitWidth + 20; height: 26; rest: Theme.alpha(Theme.base, 0.35)
				onPressed: root.openLink()
				Row {
					id: open; anchors.centerIn: parent; spacing: 6
					Symbol { height: 26; text: "open_in_new"; size: 15; color: Theme.soft }
					Label { height: 26; text: "Open link"; font.pixelSize: Theme.type.small }
				}
			}
		}
		// An all-day event, such as a birthday.
		Row {
			id: birthday
			visible: root.whole_.length > 0 && !root.coming
			x: parent.width - width - 18; y: 16; height: 22; spacing: 7
			Rectangle {
				anchors.verticalCenter: parent.verticalCenter; width: 8; height: 8; radius: 4
				color: Theme.hue(root.whole_[0]?.colour ?? "peach")
			}
			Label {
				height: 22; width: Math.min(implicitWidth, 265)
				text: (root.whole_[0]?.title ?? "") + (root.whole_[0]?.calendar ? "   ·   " + root.whole_[0].calendar : "")
				font.weight: Font.Medium
			}
		}

		// Shown when there are no cards.
		Item {
			x: 18; y: parent.height - 132; width: parent.width - 36; height: 114
			visible: opacity > 0; opacity: Math.max(0, Math.min(1, calm.value))
			Spring { id: calm; to: root.free && !root.writing ? 1 : 0; feel: Water.still; epsilon: 0.004; enabled: root.ready }
			Title { y: 14; height: 28; text: root.next ? "Nothing else today" : Layout.free(root.hour, root.sun); size: Theme.type.title }
			Label { y: 46; height: 18; text: "What you plan, play or start shows up here."; color: Theme.soft }
			Honey { id: near; anchors.fill: parent }
			Honey { id: freeLit; anchors.fill: parent }
			Row {
				y: 80; spacing: 10
				Button {
					id: write_
					readonly property string name: "write"
					readonly property bool there: root.writes
					visible: there
					honey: near
					choice: freeLit
					chosen: root.free && root.marks === name
					text: "Write a to-do"
					symbol: "add"
					key: "A"
					onPressed: root.write()
				}
				Button {
					id: focus_
					readonly property string name: "focus"
					readonly property bool there: root.focuses
					visible: there
					honey: near
					choice: freeLit
					chosen: root.free && root.marks === name
					text: "Focus for " + Session.work + " min"
					symbol: "self_improvement"
					key: "F"
					onPressed: Session.start()
				}
				Button {
					id: where_
					readonly property string name: "where"
					readonly property bool there: !WeatherState.place && Stream.has("weather")
					visible: there
					honey: near
					choice: freeLit
					chosen: root.free && root.marks === name
					text: "Choose a place for the weather"
					symbol: "partly_cloudy_day"
					key: "W"
					onPressed: Desk.panel = "weather"
				}
			}
		}
	}

	// --- The cards.
	DueCard {
		id: dues
		slot: root.slots.due ?? null
		chosen: !root.writing && root.stop.card === "due" ? root.stop.key : null
		ids: root.listed
		time: root.time
		backs: root.backs
		onTick: id => root.tick(id, true)
		onWrite: root.write()
		onGo: root.go("due")
		onShow: id => root.show(id)
		onUndo: root.undo()
		onFocus_: Session.start()
		onOverChanged: if (root.byHand && Object.keys(root.resting).length) rested.restart() }
	SkyCard { slot: root.slots.sky ?? null; marked: root.marks === "sky"; time: root.time; onGo: root.go("sky"); onQuick: root.does("sky") }
	RunCard {
		slot: root.slots.run ?? null
		marked: root.marks === "run"
		all: root.runs
		onAct: root.run()
		onGo: root.go("run")
		onQuick: root.run()
	}
	SongCard {
		id: song_
		live: root.live
		slot: root.slots.song ?? null
		marked: root.marks === "song"
		onGo: root.go("song")
		onQuick: Music.toggle()
	}
	NoticesCard {
		live: root.live
		slot: root.slots.notices ?? null
		marked: root.marks === "notices"
		time: root.time
		onGo: root.go("notices")
		onQuick: root.putAway()
		onAway: root.putAway()
	}
	HabitsCard {
		id: habits
		slot: root.slots.habits ?? null
		chosen: !root.writing && root.stop.card === "habits" ? root.stop.key : null
		onGo: root.go("habits")
	}

	// --- The field for a new to-do, over the sea.
	Field {
		id: field
		x: 12; width: root.insideWidth - 24; y: day.height - height - 7 + (1 - out.value) * 14
		Spring { id: out; to: root.writing ? 1 : 0; feel: Water.flow; epsilon: 0.004 }
		visible: out.value > 0.004; opacity: Math.max(0, Math.min(1, out.value)); enabled: root.writing
		symbol: "add"; hint: root.kept || "Call the bank tomorrow 10:00 !"; wrong: root.wrong
		input.onTextChanged: root.wrong = false
		input.width: width - 52 - ends.width - (understood.text ? understood.width + 14 : 0)
		onDone: root.done()
		Component.onCompleted: input.Keys.forwardTo = [root]
		FieldEnd { id: ends; onDone: root.done(); onLeave: root.leave() }
		Label {
			id: understood; x: ends.x - width - 12; height: parent.height
			text: root.read.map(p => p.text).filter(t => t).join("   ·   ")
			color: Theme.mark
			font { pixelSize: Theme.type.small; weight: Font.Medium }
		}
	}
}
