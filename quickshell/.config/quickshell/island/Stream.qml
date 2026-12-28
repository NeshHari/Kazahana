pragma Singleton

import QtQuick
import Quickshell
import qs.seseragi

// The widgets that lie side by side in the island, in this order, as one
// stream: Tab, a swipe, the wheel or a drag goes to the one beside it, and a key
// or a click to any of them. StreamView.qml moves it. Each is a file in stream/
// made of a Widget (parts/Widget.qml). "list" is the only one: the row of symbols,
// the launcher, the keys and the checks all go by it. It is "ours", with what
// somebody has of their own and without what they leave out (Own.qml, Without.qml).
// `tests/dev/new widget NAME` writes a line and all that belongs to it.
Singleton {
	id: root
	readonly property var ours: [
		{ name: "today", file: "Today", title: "Today", symbol: "wb_twilight", about: "The day at a glance" },
		{ name: "calendar", file: "Calendar", title: "Calendar", symbol: "calendar_month", about: "The month, and what is on" },
		{ name: "tasks", file: "Tasks", title: "To-dos", symbol: "checklist", about: "To-dos and quick notes" },
		{ name: "clock", file: "Clock", title: "Clock", symbol: "schedule", about: "Timers, alarms, stopwatch and world clock" },
		{ name: "session", file: "Session", title: "Focus", symbol: "self_improvement", about: "Focus sessions and habits" },
		{ name: "music", file: "Player", title: "Music", symbol: "music_note", about: "What is playing" },
		{ name: "sound", file: "Mixer", title: "Sound", symbol: "graphic_eq", about: "Speakers, microphones and every program" },
		{ name: "weather", file: "Weather", title: "Weather", symbol: "partly_cloudy_day", about: "By the hour and by the day" },
		{ name: "convert", file: "Convert", title: "Convert", symbol: "calculate", about: "Sums, units and currencies" },
		{ name: "shelf", file: "Shelf", title: "Shelf", symbol: "inventory_2", about: "Screenshots, recordings and downloads" },
		{ name: "notifications", file: "Notifications", title: "Notices", symbol: "notifications", about: "Every notice, by program" },
		{ name: "links", file: "Links", title: "Connections", symbol: "wifi", about: "Wi-Fi, Bluetooth and VPN" },
		{ name: "monitor", file: "System", title: "System", symbol: "monitor_heart", about: "Processor, memory, network and battery" },
		{ name: "control", file: "Control", title: "Control centre", symbol: "tune", about: "Switches, sliders, theme and accent" }
	]
	readonly property var list: Own.stream(ours)
	readonly property var names: list.map(w => w.name)
	// Names from before, which keys and scripts may still say.
	readonly property var others: ({ day: "clock", stream: "", system: "monitor" })

	function has(name: string): bool { return names.includes(name); }
	function at(name: string): int { return names.indexOf(name); }
	function about(name: string): var { return list[at(name)] ?? null; }
	function url(name: string): url { const w = about(name); return !w ? "" : w.url ?? Qt.resolvedUrl("stream/" + w.file + ".qml"); }
	// The one so many further on; it goes round.
	function beside(name: string, by: int): string { const n = names.length; return names[((at(name) + by) % n + n) % n]; }
	// What a name means: "stream" is the one looked at last.
	function named(name: string): string {
		if (name === "stream") return has(last) ? last : has("today") ? "today" : names[0];
		return others[name] ?? name;
	}
	property string last: ""
	// Which way a step went, for going round the end: -1, 1, or 0 for by the order.
	property int turn: 0
	// The one on the screen in use, for the check: qs ipc -c island call island stream
	property var view: null
	function state(): string {
		const made = view?.cells.filter(c => c.item).map(c => c.name) ?? [], times = view?.times ?? 0, ready = view?.ready ?? false,
			asked = Object.keys(view?.asked ?? {});
		if (!view?.shows) return JSON.stringify({ read: names.filter(read).length, made, times, ready, asked });
		return JSON.stringify({
			read: names.filter(read).length, name: view.current?.name ?? "", place: view.place, k: view.k, flowing: view.flowing,
			says: view.current?.item?.says ?? null,
			made, times, asked, seen: view.cells.filter(c => c.near).map(c => c.name) });
	}
	// Read and understood ahead, one at a time while nothing moves, so that the
	// first opening after the start is as quick as any other. StreamView makes them then.
	property var ready: ({})
	function read(name: string): bool { return ready[name]?.status === Component.Ready; }
	function learn(name: string) {
		if (!ready[name]) ready = Object.assign({}, ready, { [name]: Qt.createComponent(url(name), Component.Asynchronous) });
	}
	// On either side of the open one, where the next step goes: made while it is open, also where little is made ahead.
	readonly property var near: Yutori.soon && has(Desk.panel) ? [beside(Desk.panel, 1), beside(Desk.panel, -1)] : []
	// Nothing is kept of a widget that is left out (Without.qml).
	onNamesChanged: {
		Desk.gone();
		if (Object.keys(ready).some(n => !has(n)))
			ready = names.filter(n => ready[n]).reduce((kept, n) => Object.assign(kept, { [n]: ready[n] }), {});
	}
	Timer {
		readonly property string next: root.near.find(n => !root.ready[n]) ?? root.names.filter(n => !root.ready[n] && Yutori.may(n)).sort(
			(a, b) => Yutori.likely(b) - Yutori.likely(a)
		)[0] ?? ""
		running: next !== "" && !Idle.locked && (Desk.panel === "" || root.near.includes(next))
		interval: Object.keys(root.ready).length ? 250 : Desk.panel ? 1000 : 5000; repeat: true
		onTriggered: if (Water.moving <= Water.behind) root.learn(next)
	}
	// The screen whose island has them, all made (Bar.qml): there is only one.
	property var home: null
	function step(by: int) { turn = by; Desk.panel = beside(Desk.panel, by); }
}
