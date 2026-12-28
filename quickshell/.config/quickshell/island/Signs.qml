pragma Singleton

import Quickshell
import Quickshell.Services.SystemTray
import QtQuick
import "signs.mjs" as Row

// What stands in the bar: which signs are shown, which wait behind the arrow and which are off, and their order
// (signs.mjs). One choice for all screens, under "signs" in island.json. bar/Status.qml draws it, and it is changed
// there by hand or in panels/BarList.qml.
Singleton {
	id: root
	// As words: they stay the same when anything else is remembered, and no bar is laid out anew for that.
	readonly property string stored: JSON.stringify(Memory.data.signs ?? null)
	readonly property var saved: Row.read(JSON.parse(stored) ?? undefined)
	// While a sign is carried: what it would be if it were let go now. Every bar and the list show it.
	property var trial: null
	readonly property var said: trial ?? saved
	readonly property bool chosen: saved.order.length > 0 || Object.keys(saved.places).length > 0
	// The programs in the tray, each { id, item, name, urgent }, in the order they came. The tray itself lists them in any
	// order, and those that start with the desktop come in another one each time: these stand by name.
	property var came: ({})
	readonly property double born: Date.now()
	readonly property var tray: {
		const items = Array.from(SystemTray.items.values),
			ids = Row.keys(items.map(i => ({ id: i.id, title: i.title, tip: i.tooltipTitle })));
		for (const id of ids) if (came[id] === undefined) came[id] = Date.now() - born < 20000 ? 0 : Date.now();
		return items.map(
			(item, i) => ({ id: ids[i], item: item, name: Row.called(ids[i], item.title), urgent: item.status === Status.NeedsAttention })
		).sort((a, b) => came[a.id] - came[b.id] || (a.id < b.id ? -1 : 1));
	}
	readonly property var trays: tray.map(t => t.id)
	readonly property var row: Row.row(said, trays)
	readonly property var running: row.filter(id => trays.includes(id))
	function place(id: string): string { return Row.place(said, id, running); }
	// Whether something at the other end of the bar is to be seen, with the row open or not.
	function seen(id: string, open: bool): bool { const at = place(id); return at === "shown" || at === "tucked" && open; }
	function save(it: var) {
		// A program that does not run now is still called by its name in the list.
		const names = Object.assign({}, it.names);
		for (const t of tray) if (it.order.includes(t.id) || it.places[t.id]) names[t.id] = t.name;
		Memory.put("signs", { order: it.order, places: it.places, names: names });
		trial = null;
	}
	// `next` as in signs.mjs.
	function put(id: string, where: var, next: var) { save(Row.put(saved, id, where, next, trays)); }
	function reset() { trial = null; Memory.put("signs", undefined); }
	// Where Escape in the list goes back to.
	property string back: ""
	Connections { target: Desk; function onPanelChanged() { if (Desk.panel !== "bar") root.back = ""; } }

	// How each is called and drawn in the list, and when it is there at all.
	readonly property var about: ({
		bell: ["Notices", "notifications", "When there are new ones"],
		keyboard: ["Keyboard language", "language", "With more than one language"],
		quiet: ["Do not disturb", "do_not_disturb_on", "While it is on"],
		awake: ["Keep awake", "coffee", "While it is on"], mic: ["Microphone", "mic_off", "While it is muted"],
		bluetooth: ["Bluetooth", "bluetooth_connected", "While something is connected"],
		weather: ["Weather", "partly_cloudy_day", ""], link: ["Network", "wifi", "Comes out when it is lost"],
		sound: ["Sound", "volume_up", ""], battery: ["Battery", "battery_5_bar", "Comes out when it is low"],
		layout: ["Layout", "dashboard", "The windows of this workspace, drawn"],
		desk: ["Name of the desktop", "flip_to_front", "At the other end, with more than one desktop"],
		title: ["Title of the window", "title", "At the other end, in the bar at the top"]
	})
	function tells(id: string): var {
		const t = tray.find(t => t.id === id), a = about[id];
		if (a) return { id: id, name: a[0], symbol: a[1], line: a[2], icon: "", there: true };
		return {
			id: id, name: t?.name ?? said.names[id] ?? Row.called(id), symbol: "widgets",
			line: t ? "A program in the tray" : "In the tray, not running now", icon: t?.item.icon ?? "", there: !!t
		};
	}
	// A widget that is left out has no sign either.
	readonly property var list: [
		...row.filter(id => !(id === "bell" && !Stream.has("notifications") || id === "weather" && !Stream.has("weather"))), ...Row.ENDS
	]
}
