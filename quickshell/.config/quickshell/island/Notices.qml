pragma Singleton

import Quickshell
import Quickshell.Io
import Quickshell.Services.Notifications
import QtQuick
import "notices/said.mjs" as Said

// Notifications: the one on show, those queued behind it, and all not dealt with yet. A
// notice put away in the list is only hidden for a few seconds, so that it can be brought
// back. After that its program is told.
Singleton {
	id: root

	readonly property var kept: (server?.trackedNotifications.values ?? []).filter(n => n)
	readonly property var all: kept.filter(n => limbo[n.id] === undefined)
	property var queue: []
	readonly property Notification current: queue[0] ?? null
	// Do not disturb, and until when: a time, or 0 for as long as nobody turns it off.
	readonly property bool quiet: Memory.data.quiet ?? false
	readonly property double until: quiet ? Memory.data.quietUntil ?? 0 : 0
	readonly property string term: !until ? "" : Said.term(until, Date.now(), Day.today)
	readonly property string said: term.replace("u", "U")
	// 0 off, 1 for an hour, 2 until tomorrow, 3 without an end.
	readonly property int span: !quiet ? 0 : !until ? 3 : Said.atMorning(until) ? 2 : 1
	function hush(on: bool, end: double) {
		// Asked for by hand during a focus session (Session.qml), it outlasts that.
		if (on && end && Session.hushes) Memory.put("session", Object.assign({}, Session.run, { was: true }));
		Memory.put("quietUntil", on ? end : 0);
		Memory.put("quiet", on);
	}
	function hushFor(span: int) { hush(span > 0, span === 1 ? Date.now() + 3600000 : span === 2 ? Said.morning(Date.now()) : 0); }
	function longer(by: int) { const to = Math.max(0, Math.min(3, span + by)); if (to !== span) hushFor(to); }
	// The end has come, perhaps while the machine slept. A session that goes on keeps it on for itself.
	function lapse() {
		if (!until) return;
		const rest = until - Date.now();
		if (rest > 0) { lull.interval = Math.min(86400000, rest + 4); lull.restart(); }
		else if (Session.hushes) { Memory.put("session", Object.assign({}, Session.run, { was: false })); Memory.put("quietUntil", 0); }
		else hush(false, 0);
	}
	onUntilChanged: { lull.stop(); Qt.callLater(lapse); }
	Component.onCompleted: lapse()
	Timer { id: lull; onTriggered: root.lapse() }
	Connections { target: Agenda; function onClockSet() { root.lapse(); } }
	// How many came since the list was last read.
	readonly property int unseen: all.filter(n => (when[n.id] ?? 0) > readAt).length

	function urgent(n): bool { return n?.urgency === NotificationUrgency.Critical; }
	// The progress a notice shows, 0 to 1, or -1 for none.
	function share(n): real { const v = n?.hints?.value; return typeof v === "number" && v >= 0 ? Math.min(1, v / 100) : -1; }

	function next() {
		const was = current;
		queue = queue.slice(1);
		// A transient notice is not meant to be kept, and it has been shown.
		if (was?.transient) was.expire();
	}
	function dismiss() { if (current) current.dismiss(); }
	function read() { readAt = Date.now(); }
	// The list is open, so the queue has been seen. Only urgent ones still show.
	function look() { read(); const rest = queue.filter(n => urgent(n)); if (rest.length !== queue.length) queue = rest; }

	// When each came, by id. Kept over a reload, as text: an object does not survive one.
	property var when: ({})
	property alias readAt: lasting.readAt
	onWhenChanged: write()
	function write() { lasting.when = JSON.stringify(when); }
	PersistentProperties {
		id: lasting
		reloadableId: "notices"
		property string when: "{}"
		property double readAt: 0
		onReloaded: root.when = JSON.parse(when)
	}
	property var gone: []
	// Puts one that has gone back into the list, with its text and time. Its buttons are
	// lost.
	property var returning: null
	function bring(one: var) {
		if (!one || sender.running) return;
		// The list may hand over a copy.
		returning = gone.find(g => g.when === one.when && g.app === one.app && g.summary === one.summary) ?? one;
		sender.command = [
			"notify-send", "-a", one.app, ...(one.icon ? ["-i", one.icon] : []), ...(one.urgent ? ["-u", "critical"] : []),
			...(one.entry ? ["-h", "string:desktop-entry:" + one.entry] : []), "--", one.summary, one.body
		];
		sender.running = true;
	}
	Process { id: sender; onExited: root.returning = null }
	function since(n): real { return when[n?.id] ?? Date.now(); }
	// By app, the one with the newest first, and the newest first within each.
	readonly property var groups: grouped(all)
	function appOf(n): string { return n.appName || (n.desktopEntry ? Programs.byId(n.desktopEntry)?.name : "") || "Other"; }
	function grouped(some): var {
		const by = new Map();
		// Qt's sort is not stable, so the index keeps those of one moment in order.
		for (const [n] of some.map((n, i) => [n, i, since(n)]).sort((a, b) => b[2] - a[2] || b[1] - a[1])) {
			const app = appOf(n);
			if (!by.has(app)) by.set(app, []);
			by.get(app).push(n);
		}
		return [...by.entries()].map(([app, list]) => ({ app: app, icon: list[0].appIcon || "", list: list }));
	}

	signal came(int id)

	// --- Put away, and brought back.
	// By id, the side each went to: 1 or -1.
	property var limbo: ({})
	// What was put away together, the latest last: { ids, say }.
	property var batches: []
	readonly property var lastAway: batches[batches.length - 1] ?? null
	function putAway(some, side: int, say: string) {
		const ids = some.filter(n => n && limbo[n.id] === undefined).map(n => n.id);
		if (!ids.length) return;
		const l = Object.assign({}, limbo);
		for (const i of ids) l[i] = side || 1;
		limbo = l;
		queue = queue.filter(n => !ids.includes(n.id));
		// An urgent one goes at once and cannot be brought back, so that an alarm stops ringing.
		const soon = some.filter(n => urgent(n)).map(n => n.id);
		if (soon.length) hurry.restart();
		const back = ids.filter(i => !soon.includes(i));
		if (back.length) { batches = [...batches, { ids: back, say: say }]; wait(); }
	}
	function takeBack(): var {
		const b = lastAway;
		if (!b) return [];
		batches = batches.slice(0, -1);
		limbo = only(limbo, i => !b.ids.includes(i));
		if (!batches.length) settle.stop(); else wait();
		return b.ids;
	}
	// The pointer is on Undo, so the time stands still.
	property bool thinks: false
	onThinksChanged: if (batches.length) wait()
	function wait() { if (thinks) settle.stop(); else settle.restart(); }
	function commit() {
		settle.stop();
		const ids = [].concat(...batches.map(b => b.ids));
		batches = [];
		for (const n of kept.filter(n => ids.includes(n.id) && limbo[n.id] !== undefined)) n.dismiss();
	}
	Timer { id: settle; interval: 6000; onTriggered: root.commit() }
	Timer {
		id: hurry
		interval: 380
		onTriggered: { for (const n of root.kept.filter(n => root.limbo[n.id] !== undefined && root.urgent(n))) n.dismiss(); }
	}

	// --- Opening one: its default action, else the program's window, else the program is started.
	function entryOf(n): var {
		return Said.own(n.appName) ? null
			: (n.desktopEntry ? Programs.byId(n.desktopEntry) : null) ?? (n.appName ? Programs.of(n.appName) : null);
	}
	function windowOf(n): var {
		const e = entryOf(n), names = [n.desktopEntry, n.appName, e?.id, e?.startupClass].filter(s => s).map(s => s.toLowerCase());
		return Said.own(n.appName) ? null : Desk.windows.find(w => names.includes((w.app ?? "").toLowerCase())) ?? null;
	}
	function open(n): bool {
		if (!n) return false;
		const main = n.actions.find(a => a.identifier === "default"), widget = Said.own(n.appName)?.widget,
			w = main || widget ? null : windowOf(n);
		if (main) { if (!windowOf(n)) mute.wait(n); main.invoke(); Desk.close(); return true; }
		if (widget) { Desk.panel = widget; return true; }
		if (w) Desk.focusWindow(w.id);
		else { const e = entryOf(n); if (!e) return false; Desk.start(e.command, e.workingDirectory); }
		n.dismiss(); Desk.close();
		return true;
	}
	// A program that has ended meanwhile hears nothing of a press. If no window came or was gone to after 3 s, it is started.
	Timer {
		id: mute
		property var by: null
		property string had: ""
		function seen(): string { return JSON.stringify([Desk.active?.id ?? 0, Desk.windows.map(w => w.id)]); }
		function wait(n) {
			by = entryOf(n) ? { appName: n.appName, desktopEntry: n.desktopEntry } : null;
			had = seen();
			if (by) restart(); else stop();
		}
		interval: 3000
		onTriggered: {
			const e = seen() === had && !root.windowOf(by) ? root.entryOf(by) : null;
			if (e) Desk.start(e.command, e.workingDirectory);
		}
	}
	// The id of the one to answer in the list, since the drop has no keyboard.
	property int wanted: -1
	function answer(n) { if (n) { wanted = n.id; Desk.panel = "notifications"; } }

	// --- What the list needs of each and nobody sees yet, one after another while nothing moves (notices/Slip.qml).
	property var jobs: []
	function ahead(job: var) { jobs.push(job); if (jobs.length === 1) Yutori.later(work); }
	// Each says whether there was anything to do.
	function work() {
		while (jobs.length && !jobs[0]()) jobs.shift();
		jobs.shift();
		if (jobs.length) Yutori.later(work);
	}

	// --- Showing them.
	function show(n) { queue = urgent(n) ? [n, ...queue.filter(x => x !== n)] : [...queue.filter(x => x !== n), n]; }
	// Its text has changed, so it counts as new. One that only shows progress does not.
	function renewed(n) {
		if (!n || !kept.includes(n)) return;
		if (share(n) >= 0) return;
		when = Object.assign({}, when, { [n.id]: Date.now() });
		if (limbo[n.id] !== undefined) {
			limbo = only(limbo, i => i !== n.id);
			batches = batches.map(b => Object.assign({}, b, { ids: b.ids.filter(i => i !== n.id) })).filter(b => b.ids.length);
		}
		if (queue.includes(n)) { if (patience.running) patience.restart(); }
		else if (!quiet || urgent(n)) show(n);
	}

	function only(all: var, may: var): var { const o = {}; for (const i in all) if (may(Number(i))) o[i] = all[i]; return o; }
	// Forgets those that have gone.
	function sweep() {
		const here = kept.map(n => n.id), stays = i => here.includes(Number(i));
		if (!Object.keys(when).every(stays)) when = only(when, stays);
		if (!Object.keys(limbo).every(stays)) limbo = only(limbo, stays);
	}

	// A desktop shown live in a window leaves the notices to the island around it.
	readonly property NotificationServer server: maker.item
	LazyLoader {
		id: maker
		active: !Desk.live
		NotificationServer {
			keepOnReload: true
			actionsSupported: true
			bodyMarkupSupported: true
			imageSupported: true
			persistenceSupported: true
			inlineReplySupported: true
			onNotification: n => {
				const back = root.returning && n.summary === root.returning.summary && root.appOf(n) === root.returning.app ? root.returning
					: null;
				// Its time first, and without telling anybody: `kept` changes with the next line, and then all is worked out
				// once and not twice.
				if (!n.lastGeneration || root.when[n.id] === undefined) { root.when[n.id] = back?.when ?? Date.now(); root.write(); }
				n.tracked = true;
				if (back) { root.gone = root.gone.filter(g => g !== back); root.returning = null; root.came(n.id); }
				else if (!n.lastGeneration && (!root.quiet || root.urgent(n))) root.show(n);
				// Title and text change one after the other: one call for both.
				let due = false;
				const changed = () => { if (due) return; due = true; Qt.callLater(() => { due = false; root.renewed(n); }); };
				n.summaryChanged.connect(changed); n.bodyChanged.connect(changed);
				const id = n.id;
				n.closed.connect(() => {
					root.queue = root.queue.filter(x => x && x !== n);
					root.gone = [
						{
							app: root.appOf(n), icon: n.appIcon || "", entry: n.desktopEntry || "", summary: n.summary, body: n.body,
							urgent: root.urgent(n), when: root.when[id] ?? Date.now()
						},
						...root.gone
					].slice(0, 30);
					Qt.callLater(root.sweep);
				});
				// At most sixty are kept.
				if (root.kept.length > 60) (root.kept.find(x => !root.urgent(x)) ?? root.kept[0]).expire();
			}
		}
	}

	Timer {
		id: patience
		running: root.current !== null && !root.urgent(root.current) && Desk.panel === "" && !root.held
		interval: root.current?.expireTimeout > 0 ? Math.min(root.current.expireTimeout, 15000)
			: Said.patience(root.current?.summary, root.current?.body, root.queue.length > 1)
		onTriggered: root.next()
	}
	property bool held: false
}
