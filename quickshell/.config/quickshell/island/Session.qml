pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import "words.mjs" as Words

// Focus sessions: work, a break, and work again. The running one is saved as the time it
// ends, so it survives a closed widget, a restart and sleep, and no timer has to count
// the seconds while nothing shows them.
Singleton {
	id: root
	property double now: Date.now()

	// The running session: { kind: "focus" or "break", end (its time, or 0 while held), left
	// and total (seconds), extra (true for 5 minutes added from the break), since, hushed (it turned
	// notices off), was (whether they were off before) }
	readonly property var run: Memory.data.session ?? null
	readonly property bool on: run !== null
	readonly property bool pause: run?.kind === "break"
	// Paused by hand.
	readonly property bool held: on && !run.end
	// Seconds left, and seconds in all.
	readonly property int left: !on ? 0 : run.end ? Math.max(0, Math.min(run.total, Math.ceil((run.end - now) / 1000))) : run.left
	readonly property int total: run?.total ?? work * 60
	readonly property bool hushes: run?.hushed ?? false

	// The settings: minutes of work and break, the to-do, and whether it also switches deep
	// focus on (`watari focus`: the window alone on the screen).
	readonly property var wish: Memory.data.focus ?? ({})
	readonly property int work: wish.work ?? 25
	readonly property int rest: wish.rest ?? 5
	readonly property bool deep: wish.deep ?? false
	readonly property var task: { const t = Day.todo(wish.task); return t && !t.done ? t : null; }
	readonly property int rounds: 4
	function want(what) { Memory.put("focus", Object.assign({}, wish, what)); }
	// After every fourth session the break is three times as long.
	readonly property int nextRest: rest * (doneToday > 0 && doneToday % rounds === 0 ? 3 : 1)

	// The log by day (words.mjs): [seconds of work, sessions finished].
	readonly property var log: Memory.data.focused ?? ({})
	readonly property int today: Day.today
	readonly property int doneToday: log[today]?.[1] ?? 0
	readonly property int secondsToday: (log[today]?.[0] ?? 0) + (on && !pause ? run.total - left : 0)
	function count(seconds: int, whole: bool) {
		const day = Words.dayOf(new Date());
		if (seconds <= 0) return;
		const had = log[day] ?? [0, 0], next = {};
		for (const d in log) if (Number(d) > day - 800) next[d] = log[d];
		next[day] = [had[0] + seconds, had[1] + (whole ? 1 : 0)];
		Memory.put("focused", next);
		if (task) Day.spend(task.id, seconds);
	}

	// --- Notices are off during work, and afterwards as they were before.
	function quieten(r, on: bool) {
		if (on && !r.hushed) { r.was = Notices.quiet; r.hushed = true; r.since = Date.now(); if (!r.was) Notices.hush(true, 0); }
		if (!on && r.hushed) { r.hushed = false; if (!r.was && Notices.quiet) Notices.hush(false, 0); }
		return r;
	}
	// Notices that arrived meanwhile, without those of the clock, the to-dos and focus, which come through.
	readonly property int came: hushes ? cameSince(run.since) : 0
	function cameSince(since: double): int {
		return Notices.all.filter(n => (Notices.when[n.id] ?? 0) > since && !["Clock", "To-dos", "Focus"].includes(n.appName)).length;
	}
	function alone(on: bool) { if (deep && !Desk.live) Quickshell.execDetached(["watari", "focus", on ? "in" : "out"]); }

	function put(r) { now = Date.now(); Memory.put("session", r); }
	function stretch(kind: string, seconds: int, from) {
		const at = from ?? Date.now();
		return { kind, end: at + seconds * 1000, left: seconds, total: seconds, extra: false, since: at, hushed: false, was: false };
	}
	function start(id) {
		if (on) leave();
		if (id !== undefined) want({ task: id });
		put(quieten(stretch("focus", work * 60), true));
		alone(true);
	}
	// Start, hold, and go on.
	function toggle() {
		if (!on) { start(); return; }
		now = Date.now();
		const r = Object.assign({}, run, { left: left, end: run.end ? 0 : now + left * 1000 });
		put(r.kind === "focus" ? quieten(r, r.end > 0) : r);
	}
	// From work to the break, or from the break to work.
	function skip() {
		if (!on) return;
		if (pause) { start(); return; }
		leave();
		put(stretch("break", rest * 60));
	}
	function more() {
		if (on) {
			now = Date.now();
			put(Object.assign({}, run, { total: run.total + 300, left: left + 300, end: run.end ? run.end + 300000 : 0 }));
		}
	}
	// From the break back to work for 5 more minutes. That does not count as a new session.
	function again() {
		if (!pause) return;
		put(quieten(Object.assign(stretch("focus", 300), { extra: true }), true));
		alone(true);
	}
	function stop() { if (on) { leave(); put(null); } }
	// Ends what runs; the work so far is counted.
	function leave() {
		if (!on) return;
		now = Date.now();
		if (!pause) { count(run.total - left, false); quieten(Object.assign({}, run), false); alone(false); }
	}

	// --- The end of work or break. A desktop running inside another leaves this to the outer one.
	readonly property bool loud: !Desk.live
	function check() {
		now = Date.now();
		if (loud && on && run.end && run.end <= now) {
			const r = run, late = now - r.end > 900000;
			if (r.kind === "focus") {
				count(r.total, !r.extra);
				const n = r.hushed && !r.was ? cameSince(r.since) : 0, minutes = Math.round(r.total / 60);
				quieten(Object.assign({}, r), false);
				alone(false);
				const b = stretch("break", (r.extra ? rest : nextRest) * 60, r.end);
				put(b.end > now ? b : null);
				if (!late)
					say(
						"Time for a break",
						minutes + " min" + (task ? " on “" + task.name + "”" : " of focus")
							+ (n ? ". " + n + (n === 1 ? " notice" : " notices") + " came meanwhile" : ""),
						[["again", "5 more minutes"], ["skip", "Skip the break"]]
					);
			} else {
				put(null);
				if (!late)
					say(
						"The break is over", task ? "Ready to go on with “" + task.name + "”?" : "Ready for another " + work + " min?",
						[["start", "Start"]]
					);
			}
		}
		plan();
	}
	function say(title: string, body: string, actions) {
		chime.running = true;
		tell.createObject(root, { app: "Focus", title, body, actions }).chosen.connect(what => {
			if (what === "again" && root.pause) root.again();
			if (what === "skip" && root.pause) root.skip();
			if (what === "start" && !root.on) root.start();
		});
	}
	Component { id: tell; Tell { } }
	Process { id: chime; command: ["watari", "sounds", "bell", "0.4"] }
	// The next update: every second while the widget is open, every minute for the bar, and
	// only at the end while the screen is dark.
	readonly property bool watched: Desk.panel === "session"
	function plan() {
		if (!on || !run.end) { beat.stop(); return; }
		const rest = run.end - Date.now();
		if (rest <= 0 && !loud) { beat.stop(); return; }
		beat.interval = Math.max(1, Math.min(rest, watched ? rest % 1000 || 1000 : Idle.dark ? 86400000 : rest % 60000 || 60000) + 4);
		beat.restart();
	}
	Timer { id: beat; onTriggered: root.check() }
	onRunChanged: Qt.callLater(plan)
	onWatchedChanged: check()
	Connections { target: Idle; function onDarkChanged() { root.check(); } }
	Connections { target: Agenda; function onClockSet() { root.check(); } }
	Component.onCompleted: check()

	// For scripts and tests/check/w-tasks: qs ipc -c island call focus toggle
	IpcHandler {
		target: "focus"
		function toggle(): void { root.toggle(); }
		function stop(): void { root.stop(); }
		function state(): string {
			return JSON.stringify({
				on: root.on, pause: root.pause, held: root.held, left: root.left, total: root.total, done: root.doneToday,
				seconds: root.secondsToday, work: root.work, rest: root.rest, deep: root.deep,
				task: root.task?.name ?? "", quiet: Notices.quiet, came: root.came, beat: beat.running ? beat.interval : 0,
				habits: Habits.all });
		}
	}
}
