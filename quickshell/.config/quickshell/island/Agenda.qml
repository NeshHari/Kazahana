pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import "words.mjs" as Words

// The events of the calendars. The bar and Today read `next` and `today`, the
// calendar reads the rest. An event: { id, title, start, end (both in
// milliseconds), allDay, place, colour (a name, see Theme.hue), calendar }, and
// for the calendar: uid, key (which one of a series), mine, series, rule, note, link.
//
// "watari agenda" reads the calendars, and reports when one of them changed or the clock was
// set. In between there is one timer, for the next thing that changes.
Singleton {
	id: root
	property var today: []
	// The event that is on or comes next, today.
	property var next: null
	// Today as a number (see words.mjs), and when that was last checked.
	property int day: Words.dayOf(new Date())
	property double now: Date.now()
	// Why something could not be read or written, or "".
	property string problem: ""
	property bool ready: false
	// The clock was set, the machine woke up, or it is in another time zone.
	signal clockSet()
	// A SystemClock counts to its next minute or hour, and that stands still while the machine sleeps: for so
	// long it would show the time from before. With "enabled: Agenda.steady" it reads the clock anew.
	property bool steady: true
	// A new time zone moves the events to other days.
	property int zone: new Date().getTimezoneOffset()
	function jumped() {
		steady = false; steady = true;
		clockSet(); tick();
		const at = new Date().getTimezoneOffset();
		if (at !== zone) { zone = at; had = ""; reload(); }
	}

	// The days around today, and those around a day far from it that is being looked at.
	property var near: ({ from: 0, to: 0, days: {} })
	property var far: ({ from: 0, to: 0, days: {} })
	function on(d: int): var { return (d >= near.from && d < near.to ? near : far).days[d] ?? []; }
	function look(d: int) {
		const has = r => d - 45 >= r.from && d + 45 < r.to;
		if (!has(near) && !has(far)) ask("far", d - 100, d + 100);
	}
	// In words: "in 12 min", "now".
	function when(e, at): string { return e ? Words.when(e, at ?? now) : ""; }

	function sort(events: var): var {
		const days = {};
		for (const e of events) {
			const last = Words.dayOf(new Date(Math.max(e.start, e.end - 1)));
			for (let d = Words.dayOf(new Date(e.start)); d <= last; d++) { if (!days[d]) days[d] = []; days[d].push(e); }
		}
		for (const d in days) days[d].sort((a, b) => b.allDay - a.allDay || a.start - b.start || a.end - b.end);
		return days;
	}

	// Reads and writes, done one after the other in the order they came.
	property var jobs: []
	readonly property bool busy: jobs.length > 0
	function ask(what: string, from: int, to: int) {
		if (jobs.slice(1).some(j => j.what === what)) {
			jobs = jobs.map(
				(j, i) => i && j.what === what
					? Object.assign(j, { from, to, command: ["watari", "agenda", Words.iso(from), Words.iso(to)] })
				: j
			);
			return;
		}
		put({ what, from, to, command: ["watari", "agenda", Words.iso(from), Words.iso(to)] });
	}
	function put(j) { jobs = [...jobs, j]; if (jobs.length === 1) start(); }
	function start() {
		const input = jobs[0].input ?? "";
		job.command = jobs[0].command;
		job.stdinEnabled = input !== "";
		job.running = true;
		if (input) { job.write(input); job.stdinEnabled = false; }
	}
	function reload() {
		ask("near", day - 70, day + 140);
		if (far.to) ask("far", far.from, far.to);
	}
	Process {
		id: job
		stdout: StdioCollector { id: reply; waitForEnd: true }
		stderr: StdioCollector { id: wrong; waitForEnd: true }
		onExited: code => {
			const j = root.jobs[0];
			const failed = code === 0 ? "" : wrong.text.trim().replace(/^watari: /, "") || "The calendars could not be read";
			root.problem = failed;
			if (!failed && j.what !== "write") root.got(j, reply.text);
			// `done` is called after the reload, so that the change is on the screen by then.
			if (j.what === "write") {
				if (!failed) root.reload();
				if (j.done) root.jobs = [...root.jobs, { what: "tell", done: j.done, failed, said: reply.text.trim() }];
			}
			do {
				root.jobs = root.jobs.slice(1);
				if (root.jobs[0]?.what === "tell") root.jobs[0].done(root.jobs[0].failed, root.jobs[0].said);
			} while (root.jobs[0]?.what === "tell");
			if (root.jobs.length) Qt.callLater(root.start);
		}
	}
	property string had: ""
	function got(j, text: string) {
		try {
			// A change of ours causes two reloads: from here, and from the watch.
			if (j.what === "near") { if (text === had && near.from === j.from) { tick(); return; } had = text; }
			const all = JSON.parse(text);
			root[j.what] = { from: j.from, to: j.to, days: sort(all.events) };
			ready = true;
			tick();
		} catch (e) { console.warn("agenda", e); }
	}

	// { title, start, end, place, rule } as words.mjs makes them. `all` means the whole series.
	// `done` gets the error, or "", and what was printed.
	function add(e, done) { put({ what: "write", done, command: ["watari", "agenda", "add", JSON.stringify(e)] }); }
	function change(old, all: bool, e, done) {
		// To bring back a part of it from before would take back this change too.
		gone = gone.filter(g => g.uid !== old.uid);
		put({ what: "write", done, command: ["watari", "agenda", "change", old.uid, old.key, all ? "all" : "one", JSON.stringify(e)] });
	}
	function remove(old, all: bool, done) {
		put({ what: "write", done, command: ["watari", "agenda", "remove", old.uid, old.key, all ? "all" : "one"] });
	}

	function restore(was: string, done) { put({ what: "write", done, command: ["watari", "agenda", "restore"], input: was }); }

	// What was deleted here, the last one first, for undo (Calendar): { uid, was, day }, `was` as `watari agenda remove` printed it.
	property var gone: []

	readonly property int ahead: 600000
	function tick() {
		now = Date.now();
		const d = Words.dayOf(new Date(now));
		if (d !== day) { day = d; reload(); }
		const list = on(d);
		if (JSON.stringify(list) !== JSON.stringify(today)) today = list;
		const timed = list.filter(e => !e.allDay && e.end > now);
		const soon = timed.find(e => e.start > now && e.start - now <= ahead);
		const best = soon ?? timed[0] ?? null;
		// Compared as a whole: its end, place and link are shown as well.
		if (JSON.stringify(best) !== JSON.stringify(next)) next = best;
		remind();
		// The next change: midnight, a beginning, an end, or ten minutes before a beginning.
		let then = Words.dateOf(d + 1).getTime();
		for (const e of [...list, ...on(d + 1)])
			if (!e.allDay) for (const t of [e.start - ahead, e.start, e.end]) if (t > now && t < then) then = t;
		wake.interval = Math.max(50, then - now + 20);
		wake.restart();
	}
	Timer { id: wake; onTriggered: root.tick() }

	// Reminds ten minutes before, and only once, even if the island restarts in between.
	function remind() {
		if (Desk.live) return;
		const told = Memory.data.reminded ?? [];
		const due = [...on(day), ...on(day + 1)].filter(
			(e, i, all) => !e.allDay && e.start - now <= ahead && e.start > now - 60000 && all.findIndex(x => x.id === e.id) === i
			&& !told.includes(e.id + e.start)
		);
		if (!due.length) return;
		Memory.put("reminded", [...told, ...due.map(e => e.id + e.start)].slice(-20));
		for (const e of due) {
			const m = Math.round((e.start - now) / 60000);
			const t = tell.createObject(root, {
				app: "Calendar", title: e.title, icon: "x-office-calendar",
				body: [
					m < 1 ? "Now" : "In " + m + " min, at " + Qt.formatTime(new Date(e.start), "HH:mm"),
					e.place && !e.place.includes("://") ? e.place : ""
				].filter(Boolean).join(" · "),
				actions: e.link ? [["open", "Open link"]] : []
			});
			t.chosen.connect(what => { if (what === "open") Desk.start(["xdg-open", e.link]); });
		}
	}
	Component { id: tell; Tell { } }

	Process {
		id: watch
		property int failed: 0
		command: ["watari", "agenda", "watch"]
		running: true
		stdout: SplitParser {
			onRead: line => {
				watch.failed = 0;
				if (line === "clock") root.jumped();
				else root.reload();
			}
		}
		onExited: if (failed++ < 5) again.restart()
	}
	Timer { id: again; interval: 5000; onTriggered: watch.running = true }

	IpcHandler {
		target: "agenda"
		function state(): string {
			return JSON.stringify({
				ready: root.ready, today: root.today.map(e => e.title), next: root.next?.title ?? "", day: Words.iso(root.day),
				wake: wake.interval, problem: root.problem
			});
		}
		function on(day: string): string { return JSON.stringify(root.on(Words.day(...day.split("-").map(Number)))); }
	}
}
