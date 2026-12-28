pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import "shelf.mjs" as Said

// Your own widgets and panels, from ~/.config/island/own/NAME/, and the order of the stream.
// scripts/shell.sh lists that folder when it starts the island (ISLAND_OWN); it is not watched,
// and without it nothing is read here. What loads joins the lists in Stream.qml and Panels.qml;
// what does not is left out, and one notice says why. docs/WIDGETS.md explains how to make one.
Singleton {
	id: root
	readonly property string folder: (Quickshell.env("XDG_CONFIG_HOME") || Desk.home + "/.config") + "/island/own/"
	property var good: []
	// Each { name, why }.
	property var wrong: []
	property var hide: []
	property var order: []

	// Called by shell.qml once Stream and Panels have their lists.
	function begin() {
		const there = (Quickshell.env("ISLAND_OWN") || "").split("\n").filter(n => n);
		const words = [...Stream.ours.map(w => w.name), ...Panels.ours.map(p => p.name), ...Object.keys(Stream.others), ...Desk.said];
		for (const name of there) {
			try {
				if (name === "stream.json") arrange(json(name));
				else take(name, words);
			} catch (e) { leave(name, e.message); }
		}
		tell();
	}
	function json(file: string): var {
		const f = reader.createObject(root, { path: folder + file }), text = f.text();
		f.destroy();
		if (!text) throw new Error("there is no " + file);
		let d;
		try {
			d = JSON.parse(text);
		} catch (e) {
			throw new Error(file + " has a mistake in it: " + e.message.replace("JSON.parse: ", ""));
		}
		if (!d || typeof d !== "object" || Array.isArray(d)) throw new Error(file + " has to be { … }");
		return d;
	}
	function arrange(d) {
		for (const key of ["hide", "order"]) if (!Array.isArray(d[key] ?? [])) throw new Error(key + " has to be a list of names");
		hide = d.hide ?? []; order = d.order ?? [];
	}
	function take(name: string, words: var) {
		if (!/^[a-z]+$/.test(name)) throw new Error("a name has only lower-case letters");
		if (words.includes(name)) throw new Error("the island already has something with that name");
		const d = json(name + "/about.json");
		if (d.kind !== "widget" && d.kind !== "panel") throw new Error("kind in about.json has to be widget or panel");
		for (const key of ["title", "symbol"]) if (typeof d[key] !== "string" || !d[key]) throw new Error("about.json has no " + key);
		if (d.after !== undefined && !Stream.ours.some(w => w.name === d.after))
			throw new Error("after in about.json has to be one of the island’s widgets, and " + d.after + " is not");
		const file = name[0].toUpperCase() + name.slice(1) + ".qml";
		const made = Qt.createComponent(Said.uri(folder + name + "/" + file), Component.Asynchronous);
		const one = {
			name: name, kind: d.kind, title: d.title, symbol: d.symbol, about: String(d.about ?? ""),
			after: d.after ?? Stream.ours[Stream.ours.length - 2].name, wide: d.wide === true, again: d.again === true, url: made.url
		};
		const done = () => {
			if (made.status === Component.Ready) good = [...good, one].sort((a, b) => a.name < b.name ? -1 : 1);
			else if (made.status === Component.Error) leave(name, plain(made.errorString()));
			else return;
			waiting--;
			tell();
		};
		waiting++;
		if (made.status === Component.Loading) made.statusChanged.connect(done);
		else done();
	}
	// "file:///…/own/tides/Tides.qml:7 Expected token" for people.
	function plain(error: string): string {
		const line = error.trim().split("\n").pop(), m = line.match(/([^\/]+\.\w+):(\d+)(?::\d+)?:? *(.*)$/);
		return m ? m[1] + ", line " + m[2] + ": " + m[3] : line;
	}

	// The island's lists with your own added. Without any, they stay as they are.
	function stream(ours: var): var {
		const mine = good.filter(o => o.kind === "widget"), all = ours.filter(w => !Without.out("widget-" + w.name));
		if (!mine.length && !hide.length && !order.length) return all;
		for (const o of [...mine].reverse()) all.splice(all.findIndex(w => w.name === o.after) + 1 || all.length - 1, 0, o);
		const shown = all.filter(w => !hide.includes(w.name));
		const first = order.map(n => shown.find(w => w.name === n)).filter(w => w);
		return shown.length ? [...first, ...shown.filter(w => !first.includes(w))] : all;
	}
	function panels(ours: var): var {
		return [...ours.filter(p => !p.part || !Without.out(p.part)), ...good.filter(o => o.kind === "panel")];
	}

	// The stream and the bar call this for each one they load, to drop it if it did not work.
	function look(name: string, loader: Loader) {
		const o = good.find(g => g.name === name), item = loader.item;
		if (!o) return;
		if (loader.status === Loader.Error) Qt.callLater(root.drop, name, "it did not load; ~/.local/state/island.log says why");
		else if (loader.status !== Loader.Ready) return;
		else if (o.kind === "widget" && !item.isWidget) Qt.callLater(root.drop, name, "a widget begins with Widget { … }");
		else if (!(item.implicitWidth > 0 && item.implicitHeight > 0))
			Qt.callLater(root.drop, name, "it does not say how big it is: implicitWidth and implicitHeight");
	}
	function drop(name: string, why: string) {
		if (!good.some(g => g.name === name)) return;
		if (Desk.panel === name) Desk.close();
		good = good.filter(g => g.name !== name);
		leave(name, why);
		tell();
	}

	property int waiting: 0
	property int told: 0
	function leave(name: string, why: string) {
		wrong = [...wrong, { name: name, why: why }];
		console.warn("own/" + name + " is left out:", why);
	}
	// Everything found in one go makes one notice.
	function tell() {
		const fresh = wrong.slice(told);
		if (waiting || !fresh.length) return;
		told = wrong.length;
		notice.createObject(root, {
			app: "Island",
			title: fresh.length === 1 ? "Your own “" + fresh[0].name + "” is left out" : fresh.length + " of your own are left out",
			body: fresh.map(w => (fresh.length === 1 ? "" : w.name + ": ") + w.why).join("\n") });
	}
	// For watari doctor and the check: qs ipc -c island call island own
	function state(): string { return JSON.stringify({ good: good.map(g => g.name), wrong: wrong }); }
	Component { id: notice; Tell { } }
	Component { id: reader; FileView { blockLoading: true; printErrors: false } }
}
