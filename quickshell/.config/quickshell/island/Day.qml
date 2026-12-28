pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import "words.mjs" as Words
import "tasks.mjs" as Todo

// Timers, alarms, the stopwatch, the cities of the world clock, and to-dos.
//
// Everything is kept as timestamps, not counted in ticks: a stopwatch out of sight
// costs no wakeups, and a countdown is right again after sleep or a restart.
Singleton {
	id: root
	property double now: Date.now()

	// --- Timers: { id, name, total, left (both in seconds), end (when, or 0 while
	// it stands still), hue, rang }. Older files have a single "timer", which is taken over.
	readonly property var timers: Memory.data.timers ?? (
		Memory.data.timer && (Memory.data.timer.end || Memory.data.timer.left !== Memory.data.timer.total)
		? [Object.assign({ id: 1, name: "", hue: "peach" }, Memory.data.timer)] : [])
	function leftOf(t): int { return t.end ? Math.max(0, Math.ceil((t.end - now) / 1000)) : t.left; }
	readonly property var over: timers.filter(t => leftOf(t) === 0)
	// The ones that run, the first to end first: { id, name, left, total, hue }
	readonly property var running: timers.filter(t => t.end && leftOf(t) > 0).sort((a, b) => a.end - b.end)
		.map(t => ({ id: t.id, name: t.name, left: leftOf(t), total: t.total, hue: t.hue }))
	// The timer meant when none is named: one that is over, else the next to end, else the first.
	readonly property var timer: over[0] ?? timers.find(t => t.id === running[0]?.id) ?? timers[0] ?? ({
		id: 0, name: "", total: 1500, left: 1500, end: 0
	})
	readonly property int left: leftOf(timer)
	readonly property bool finished: left === 0
	readonly property string badge: finished ? "Time’s up" : running.length ? format(running[0].left) : ""
	function format(s) {
		const two = n => String(Math.floor(n)).padStart(2,"0");
		return (s >= 3600 ? Math.floor(s/3600) + ":" : "") + two(s/60%60) + ":" + two(s%60);
	}
	readonly property var hues: ["peach", "sky", "green", "mauve", "pink", "teal", "yellow", "blue"]
	// A length in words, to the second: "12 min", "1 min 30 s".
	function lasts(s: int): string {
		return s < 60 ? s + " s" : Words.length(Math.floor(s / 60) * 60000) + (s % 60 ? " " + s % 60 + " s" : "");
	}
	function set(seconds, start, name) {
		now = Date.now();
		const id = Math.max(now, ...timers.map(t => t.id + 1)),
			hue = hues.find(h => !timers.some(t => t.hue === h)) ?? hues[timers.length % hues.length];
		Memory.put(
			"timers", [...timers, { id, name: name ?? "", total: seconds, left: seconds, end: start ? now + seconds*1000 : 0, hue }]
		);
		return id;
	}
	function alter(id, what) { Memory.put("timers", timers.map(t => t.id === id ? Object.assign({}, t, what) : t)); }
	// Pauses it or lets it go on. One that is over starts again.
	function toggle(id) {
		now = Date.now();
		const t = timers.find(t => t.id === (id ?? timer.id));
		if (!t) { if (id === undefined) set(1500, true); return; }
		const rest = leftOf(t);
		silence("timer", t.id);
		if (!rest) alter(t.id, { left: t.total, end: now + t.total*1000, rang: false });
		else alter(t.id, { left: rest, end: t.end ? 0 : now + rest*1000 });
	}
	function restart(id) {
		silence("timer", id);
		const t = timers.find(t => t.id === id);
		if (t) alter(id, { left: t.total, end: 0, rang: false });
	}
	// Adds or takes away seconds. A timer that is over runs again for that long.
	function extend(id, seconds) {
		now = Date.now();
		const t = timers.find(t => t.id === id);
		if (!t) return;
		const rest = Math.min(86400, leftOf(t) + seconds);
		if (rest <= 0) return;
		const on = t.end > 0;
		silence("timer", id);
		alter(id, { left: rest, total: Math.max(t.total, rest), end: on ? now + rest*1000 : 0, rang: false });
	}
	function drop(id) {
		const at = timers.findIndex(t => t.id === id), t = timers[at];
		silence("timer", id);
		if (!t) return;
		now = Date.now();
		// Undo brings back one that is over as if it had not started.
		went("timer", leftOf(t) ? t : Object.assign({}, t, { left: t.total, end: 0, rang: false }), at);
		Memory.put("timers", timers.filter(t => t.id !== id));
	}

	// --- What was removed here, the last one first, for undo: { kind, it, at }.
	property var gone: []
	function went(kind: string, it, at: int) { gone = [{ kind, it, at }, ...gone].slice(0, 20); }
	// Gives its kind: "timer", "alarm", "city", "watch", or "" if there was nothing.
	function bringBack(): string {
		const last = gone[0];
		if (!last) return "";
		gone = gone.slice(1);
		const into = (list, it) => [...list.slice(0, last.at), it, ...list.slice(last.at)], it = last.it;
		switch (last.kind) {
		case "timer": Memory.put("timers", into(timers, it)); break;
		case "alarm": Memory.put(
			"alarms", into(alarms, Object.assign({}, it, { snooze: 0, due: it.on ? Words.rings(it.minutes, it.days, new Date()) : 0 }))
		);
		break;
		case "city": if (!cities.some(c => c.name === it.name && c.zone === it.zone)) Memory.put("cities", into(cities, it)); break;
		case "watch": Memory.put("watch", it); break;
		}
		return last.kind;
	}

	// --- The stopwatch: { start, elapsed, laps }, all in milliseconds, laps from the start.
	readonly property var watch: Memory.data.watch ?? ({start: 0, elapsed: 0})
	readonly property var laps: watch.laps ?? []
	readonly property real elapsed: watch.elapsed + (watch.start ? Math.max(0,now-watch.start) : 0)
	function stopwatch(reset) {
		now = Date.now();
		if (reset && elapsed > 0) went("watch", { start: 0, elapsed, laps }, 0);
		// Once it runs again from zero, the run before cannot come back.
		if (!reset && !watch.start && !elapsed) gone = gone.filter(g => g.kind !== "watch");
		Memory.put("watch", {start:reset || watch.start ? 0 : now, elapsed:reset ? 0 : elapsed, laps:reset ? [] : laps});
	}
	function lap() {
		if (!watch.start) return;
		now = Date.now();
		Memory.put("watch", Object.assign({}, watch, { laps: [...laps, elapsed].slice(-99) }));
	}

	// --- Alarms: { id, name, minutes (of the day), days (0 is Monday; none means
	// once), on, due (when it rings next), snooze (when it rings again, or 0) }
	readonly property var alarms: Memory.data.alarms ?? []
	readonly property var nextAlarm: alarms.filter(a => a.on).sort((a, b) => dueOf(a) - dueOf(b))[0] ?? null
	function dueOf(a): double { return a.snooze || a.due; }
	function setAlarm(minutes, days, name, id) {
		const was = alarms.find(a => a.id === id);
		const a = {
			id: was ? id : Math.max(Date.now(), ...alarms.map(a => a.id + 1)), name, minutes, days, on: true,
			due: Words.rings(minutes, days, new Date()), snooze: 0
		};
		if (was) silence("alarm", id);
		Memory.put("alarms", [...alarms.filter(x => x.id !== a.id), a].sort((a, b) => a.minutes - b.minutes));
		return a.id;
	}
	function alterAlarm(id, what) { Memory.put("alarms", alarms.map(a => a.id === id ? Object.assign({}, a, what) : a)); }
	function toggleAlarm(id) {
		const a = alarms.find(a => a.id === id);
		if (!a) return;
		silence("alarm", id);
		alterAlarm(id, { on: !a.on, snooze: 0, due: a.on ? 0 : Words.rings(a.minutes, a.days, new Date()) });
	}
	function dropAlarm(id) {
		const at = alarms.findIndex(a => a.id === id);
		silence("alarm", id);
		if (at < 0) return;
		went("alarm", alarms[at], at);
		Memory.put("alarms", alarms.filter(a => a.id !== id));
	}
	// Adds or removes a day of the week. It stays on or off as it is.
	function dayOfAlarm(id, day: int) {
		const a = alarms.find(a => a.id === id);
		if (!a) return;
		const days = (a.days.includes(day) ? a.days.filter(d => d !== day) : [...a.days, day]).sort((x, y) => x - y);
		alterAlarm(id, { days, snooze: 0, due: a.on ? Words.rings(a.minutes, days, new Date()) : 0 });
	}

	// --- What rings now: { kind: "timer" or "alarm", id, name, at }.
	// `at` is when an alarm was due, and how many seconds a timer was set to.
	property var ringing: []
	readonly property int snoozes: 10
	// A desktop shown live in a window leaves the ringing to the island around it.
	readonly property bool loud: !Desk.live
	// What was due longer ago than this does not ring: alarms and to-dos are reported as missed.
	readonly property int late: 900000
	function ring(kind, id, name, at) {
		if (ringing.some(r => r.kind === kind && r.id === id)) return;
		ringing = [...ringing, { kind, id, name, at }];
		quiet.restart();
		const alarm = kind === "alarm";
		tell.createObject(root, {
			app: "Clock", urgent: true, title: name || (alarm ? "Alarm" : "Time’s up"), icon: alarm ? "alarm-symbolic" : "",
			body: alarm ? "It is " + Qt.formatTime(new Date(), "HH:mm") : (name ? "Time’s up: " : "") + lasts(at),
			actions: alarm ? [["snooze", "Snooze " + snoozes + " min"], ["stop", "Stop"]] : [["more", "One more minute"], ["stop", "Stop"]]
		}).chosen.connect(what => {
			// Already answered in the widget, which puts the notification away.
			if (!root.ringing.some(r => r.kind === kind && r.id === id)) return;
			if (what === "snooze" || what === "more") root.later(kind, id); else root.stop(kind, id);
		});
	}
	function silence(kind, id) {
		const r = ringing.find(r => r.kind === kind && r.id === id);
		if (!r) return;
		ringing = ringing.filter(x => x !== r);
		const title = r.name || (kind === "alarm" ? "Alarm" : "Time’s up");
		for (const n of Notices.all.filter(n => n.appName === "Clock" && n.summary === title)) n.dismiss();
	}
	// Stopping removes a timer; an alarm waits for its next day.
	function stop(kind, id) { if (kind === "timer") drop(id); else silence(kind, id); }
	function later(kind, id) {
		if (kind === "timer") { extend(id, 60); return; }
		silence(kind, id);
		alterAlarm(id, { on: true, snooze: Date.now() + snoozes*60000 });
	}
	// The bell repeats until it is answered, louder each time, and gives up when `quiet` runs out.
	Process { running: root.ringing.length > 0 && quiet.running; command: ["watari", "sounds", "ring"] }
	Timer { id: quiet; interval: root.ringing.some(r => r.kind === "alarm") ? 300000 : 60000 }
	Component { id: tell; Tell { } }

	// Rings what is due. An alarm that came due while the machine slept is only reported.
	function check() {
		now = Date.now();
		if (loud) for (const t of timers.filter(t => t.end && t.end <= now && !t.rang)) {
			alter(t.id, { rang: true });
			if (now - t.end < late) ring("timer", t.id, t.name, t.total);
		}
		for (const a of alarms.filter(a => a.on && dueOf(a) <= now)) {
			const due = dueOf(a), once = !a.days.length;
			alterAlarm(a.id, { on: !once, snooze: 0, due: once ? 0 : Words.rings(a.minutes, a.days, new Date(now)) });
			if (!loud) continue;
			if (now - due < late) ring("alarm", a.id, a.name, due);
			else tell.createObject(
				root,
				{
					app: "Clock", title: a.name || "Alarm",
					body: "Missed at " + Qt.formatTime(new Date(due), "HH:mm") + ": the computer was asleep or off"
				}
			);
		}
		plan();
	}
	// Waits for the next moment something on the screen changes or an alarm is due.
	function plan() {
		const at = Date.now(), all = [];
		const end = Math.min(...timers.filter(t => t.end && t.end > at).map(t => t.end));
		// Counted from what is shown, not from this moment: a second may have begun in between.
		if (isFinite(end)) all.push(Words.falls(end, now, at));
		if (watch.start && Desk.panel === "clock") all.push(Words.rises(watch.start - watch.elapsed, now, at));
		if (nextAlarm) all.push(dueOf(nextAlarm) - at);
		if (timers.some(t => t.end && t.end <= at && !t.rang) && loud) all.push(1);
		if (!all.length) { beat.stop(); return; }
		beat.interval = Math.max(1, Math.min(86400000, Math.min(...all) + 4));
		beat.restart();
	}
	Timer { id: beat; onTriggered: root.check() }
	onTimersChanged: Qt.callLater(plan)
	onAlarmsChanged: Qt.callLater(plan)
	onWatchChanged: Qt.callLater(plan)
	Connections { target: Desk; function onPanelChanged() { if (Desk.panel === "clock") { root.now = Date.now(); root.plan(); } } }
	Connections {
		target: Agenda
		// When the clock was changed, an alarm may be due at another time than planned.
		function onClockSet() {
			for (const a of root.alarms.filter(a => a.on && !a.snooze && a.due > Date.now()))
				root.alterAlarm(a.id, { due: Words.rings(a.minutes, a.days, new Date()) });
			root.check();
		}
	}
	Component.onCompleted: {
		// "3/4" in an appointment or a to-do is read as this region writes it.
		Words.order(/^[^dy]*M/.test(Qt.locale().dateFormat(Locale.ShortFormat)));
		check();
	}

	// --- Cities: { name, country, zone, lat, lon, clock: { offset, until, after } }, the
	// clock in seconds: its offset from UTC, until when that holds, and the offset after it.
	readonly property var cities: Memory.data.cities ?? []
	// The cities Watari knows, read when one is first looked for.
	property var places: []
	function offsetOf(c, ms): int { return c.clock.until && ms / 1000 >= c.clock.until ? c.clock.after : c.clock.offset; }
	function addCity(c) { if (!cities.some(x => x.name === c.name && x.zone === c.zone)) Memory.put("cities", [...cities, c]); }
	function dropCity(i) { if (cities[i]) went("city", cities[i], i); Memory.put("cities", cities.filter((c, n) => n !== i)); }
	function findPlaces() { if (!places.length && !finder.running) finder.running = true; }
	Process {
		id: finder
		command: ["watari", "agenda", "cities"]
		stdout: StdioCollector { onStreamFinished: try { root.places = JSON.parse(text); } catch (e) { } }
	}
	// For cities whose clocks have changed since, fetches when they change next.
	function freshen() {
		if (!clocks.running && cities.some(c => c.clock.until && Date.now() / 1000 >= c.clock.until)) clocks.running = true;
	}
	Process {
		id: clocks
		command: ["watari", "agenda", "zones", ...root.cities.map(c => c.zone)]
		stdout: StdioCollector {
			onStreamFinished: try {
				const all = JSON.parse(text);
				Memory.put("cities", root.cities.map(c => all[c.zone] ? Object.assign({}, c, { clock: all[c.zone] }) : c));
			} catch (e) { }
		}
	}

	// To-dos: { id, name, done } and the other fields of tasks.mjs. Lists in older files have no
	// ids: they get them here, and keep them from the first change on.
	readonly property var tasks: Memory.data.tasks ?? []
	readonly property var todos: tasks.map((t, i) => t.id ? t : Object.assign({ id: "n" + i }, t))
	readonly property int complete: tasks.filter(t => t.done).length
	// How many were ticked off today, those included that were cleared or deleted since: { day, n }.
	readonly property int swept: Memory.data.swept?.day === today ? Memory.data.swept.n : 0
	readonly property int didToday: todos.filter(didNow).length + swept
	function didNow(t): bool { return !!t.done && !!t.at && Words.dayOf(new Date(t.at)) === today; }
	function sweep(some) { const n = some.filter(didNow).length; if (n) Memory.put("swept", { day: today, n: swept + n }); }
	SystemClock { id: hours; precision: SystemClock.Hours; enabled: Agenda.steady }
	// Today as a number (words.mjs), and what is open today, the late ones included.
	readonly property int today: { hours.date; return Words.dayOf(new Date()); }
	readonly property var due: todos.filter(t => Todo.group(t, today) === "today")
	function todo(id): var { return todos.find(t => t.id === id) ?? null; }

	// The to-do to show when the list opens, set by whatever opens it.
	property var wanted: null
	// The day to show when the calendar opens.
	property int wantedDay: 0
	// Unfinished text from the fields of Tasks, Today, Clock and Calendar, by the name of the
	// field, so that going elsewhere loses nothing.
	property var drafts: ({})
	function draft(name: string, text: string) { if ((drafts[name] ?? "") !== text) drafts = Object.assign({}, drafts, { [name]: text }); }

	// The list before each change, the last one first, for undo.
	property var before: []
	function keep(list, what: string) {
		if (what) before = [{ what, list: todos, swept: swept, day: today }, ...before].slice(0, 30);
		Memory.put("tasks", list);
	}
	function takeBack(): string {
		const last = before[0];
		if (!last) return "";
		before = before.slice(1);
		if (last.day === today && last.swept !== swept) Memory.put("swept", { day: today, n: last.swept });
		// A reminder already given is not given again, and time worked since still counts.
		Memory.put("tasks", last.list.map(t => {
			const n = todo(t.id), more = {};
			if (n?.told && n.day === t.day && n.time === t.time) more.told = true;
			if (n?.spent > (t.spent ?? 0)) more.spent = n.spent;
			return Object.assign({}, t, more);
		}));
		return last.what;
	}
	// Without the empty fields, so that they are not written to the file.
	function slim(t) {
		const o = {};
		for (const k in t) if (k === "done" || t[k] || t[k] === 0 && (k === "day" || k === "time")) o[k] = t[k];
		return o;
	}
	function freshId() { return Math.max(Date.now(), ...todos.map(t => Number(t.id) + 1 || 0)); }
	// "Call the bank tomorrow 10:00 !". Important ones go to the top. Gives the id, or 0.
	function add(text: string): double {
		const r = Todo.read(text, new Date());
		if (!r) return 0;
		const t = slim(Object.assign({ id: freshId(), done: false }, r));
		const at = Todo.due(t);
		if (at && at <= Date.now()) t.told = true;
		keep(t.important ? [t, ...todos] : [...todos, t], "Written");
		return t.id;
	}
	function rewrite(id, text: string): bool {
		const r = Todo.read(text, new Date()), t = todo(id);
		if (!r || !t) return false;
		const n = Object.assign({}, t, r, { again: 0 });
		n.told = Todo.due(n) > 0 && (Todo.due(n) <= Date.now() || t.told && Todo.due(n) === Todo.due(t));
		hush(t);
		keep(todos.map(x => x === t ? slim(n) : x), "Changed");
		return true;
	}
	function alterTodo(id, what, said) { keep(todos.map(t => t.id === id ? slim(Object.assign({}, t, what)) : t), said ?? ""); }
	// Done, or open again. One that repeats adds its next one to the list.
	function tick(id) {
		const t = todo(id);
		if (!t) return;
		hush(t);
		let list = todos;
		if (t.done) {
			const after = todo(t.next);
			list = list.filter(x => x !== after || x.done);
			keep(
				list.map(
					x => x === t ? slim(Object.assign({}, t, { done: false, at: 0, next: 0, again: 0, rule: after?.done ? "" : t.rule }))
					: x
				),
				"Open again"
			);
			Sounds.ticked(false, 1);
			return;
		}
		const counts = due.includes(t), n = Todo.following(t, today), id2 = n ? freshId() : 0;
		list = list.map(x => x === t ? slim(Object.assign({}, t, { done: true, at: Date.now(), again: 0, next: id2 })) : x);
		if (n) list.push(slim(Object.assign({}, t, { id: id2, day: n.day, rule: n.rule, told: false, again: 0, spent: 0 })));
		keep(list, "Ticked off");
		// Today is finished only if this belonged to it.
		Sounds.ticked(true, counts ? due.length : 1);
	}
	function toss(id) { const t = todo(id); if (!t) return; hush(t); keep(todos.filter(x => x !== t), "Deleted"); sweep([t]); }
	function tossDone() { const all = todos.filter(t => t.done); if (all.length) { keep(todos.filter(t => !t.done), "Cleared"); sweep(all); } }
	function shiftTodo(id, by: int): bool {
		const next = Todo.moved(todos, id, by, today);
		if (next === todos) return false;
		keep(next, "Moved");
		return true;
	}
	// Dragged to a place in a group (tasks.mjs).
	function carryTodo(id, group: string, index: int): bool {
		const t = todo(id), next = Todo.dropped(todos, id, group, index, today);
		if (!t || next === todos) return false;
		const n = next.find(x => x.id === id);
		if (n.day !== t.day) hush(t);
		keep(
			next.map(
				x => x.id === id && (x.day !== t.day || !!x.some !== !!t.some)
					? slim(Object.assign(x, { again: 0, told: Todo.due(x) > 0 && Todo.due(x) <= Date.now() }))
				: x
			),
			"Moved"
		);
		return true;
	}
	function slideTodo(id, by: int) { const t = todo(id), s = t && !t.done ? Todo.slid(t, by, today) : null; if (s) putTodo(id, s); }
	// To another day: { day, some }. `some` is some day, which has no time either.
	function putTodo(id, s) {
		const t = todo(id);
		if (!t || t.done || (s.some ? t.some : !t.some && (t.day ?? today) === s.day)) return;
		hush(t);
		const n = Object.assign({}, t, s, { again: 0 }), at = Todo.due(n);
		alterTodo(id, Object.assign({}, s, { again: 0, told: at > 0 && at <= Date.now() }), "Moved");
	}
	// Adds the time worked on it (Session.qml).
	function spend(id, seconds: int) { const t = todo(id); if (t && seconds > 0) alterTodo(id, { spent: (t.spent ?? 0) + seconds }); }

	// A to-do with a time gets a reminder then. One timer waits for the next of them;
	// those missed while the machine was off or asleep share one notification.
	function dueAt(t): double { return t.done ? 0 : t.again || (t.told ? 0 : Todo.due(t)); }
	function dueOn(day: int): string {
		return day === today ? "today" : day === today - 1 ? "yesterday" : "on " + Todo.dayWord(day, today).replace("Since ", "");
	}
	function remind() {
		if (!loud) return;
		const at = Date.now(), all = todos.filter(t => { const d = dueAt(t); return d > 0 && d <= at; });
		if (all.length) {
			keep(todos.map(t => all.includes(t) ? slim(Object.assign({}, t, { told: true, again: 0 })) : t));
			const missed = all.filter(t => at - dueAt(t) >= late);
			for (const t of all) if (!missed.includes(t)) tellOf(t);
			if (missed.length)
				tell.createObject(
					root,
					{
						app: "To-dos", title: missed.length === 1 ? missed[0].name : missed.length + " to-dos came due",
						body: missed.length === 1 ? "It was due " + dueOn(missed[0].day) + " at " + Words.clock(missed[0].time)
							: missed.map(t => t.name).join(", ")
					}
				);
		}
		const next = Math.min(...todos.map(dueAt).filter(d => d > at));
		if (!isFinite(next)) { reminder.stop(); return; }
		reminder.interval = Math.max(1, Math.min(86400000, next - at + 4));
		reminder.restart();
	}
	// A reminder comes through the quiet of a focus session, since it was set for this very
	// moment, but not through "do not disturb".
	function tellOf(t) {
		tell.createObject(
			root,
			{
				app: "To-dos", urgent: !!t.important || Session.hushes, title: t.name,
				body: Words.clock(t.time) + ", " + Todo.dayWord(t.day, today).toLowerCase(),
				actions: [["later", "In 10 minutes"], ["done", "Done"]]
			}
		)
			.chosen.connect(what => {
				if (what === "done" && !root.todo(t.id)?.done) root.tick(t.id);
				if (what === "later" && root.todo(t.id)) root.alterTodo(t.id, { again: Date.now() + 600000 });
			});
	}
	function hush(t) { if (t.told) for (const n of Notices.all.filter(n => n.appName === "To-dos" && n.summary === t.name)) n.dismiss(); }
	Timer { id: reminder; onTriggered: root.remind() }
	onTasksChanged: Qt.callLater(remind)
	Connections { target: Agenda; function onClockSet() { root.remind(); } }

	// For scripts and tests/check/w-tasks: qs ipc -c island call todo add "Buy milk tomorrow"
	IpcHandler {
		target: "todo"
		function add(text: string): void { root.add(text); }
		function state(): string {
			return JSON.stringify({
				all: root.todos, today: root.today, due: root.due.length, waits: reminder.running ? reminder.interval : 0,
				back: root.before.length
			});
		}
	}

	IpcHandler {
		target: "clock"
		function state(): string {
			return JSON.stringify({
				timers: root.timers.map(t => ({ name: t.name, left: root.leftOf(t), on: t.end > 0 })), running: root.running,
				alarms: root.alarms,
				ringing: root.ringing, elapsed: root.elapsed, laps: root.laps, cities: root.cities.map(c => c.name),
				gone: root.gone.map(g => g.kind), beat: beat.running ? beat.interval : 0 });
		}
	}
}
