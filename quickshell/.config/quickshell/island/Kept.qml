pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
// Not used here, but needed: Quickshell only knows folders imported on the way from
// shell.qml, and stream/Shelf.qml, which uses this one, is loaded by its address.
import qs.shelf
import "shelf.mjs" as Said

// What is on the shelf: screenshots, recordings and downloads, newest first. "watari shelf
// watch" lists them, makes the small pictures and reports changes; in between it costs
// nothing. An item: { path, name, kind (shot, recording, download), type, ext, when, size, w,
// h, seconds, picture, coming }.
Singleton {
	id: root
	property var listed: []
	// Pinned items stand in front, and stay when they are no longer among the newest.
	readonly property var pins: Memory.data.shelfPins ?? none
	readonly property var none: []
	property var lost: ({})
	readonly property var items: [
		...pins.map(p => listed.find(i => i.path === p.path) ?? (lost[p.path] ?? true ? null : p)).filter(p => p),
		...listed.filter(i => !pinned(i))
	]
	function pinned(item): bool { return !!item && pins.some(p => p.path === item.path); }
	function pin(some: var) {
		const on = !some.every(pinned);
		const all = on ? [...some.filter(i => !pinned(i)), ...pins] : [];
		Memory.put("shelfPins", on ? all.slice(0, 12) : pins.filter(p => !some.some(i => i.path === p.path)));
		say(
			all.length > 12 ? "Pinned. Twelve is the most, so the oldest " + (all.length > 13 ? "were" : "was") + " unpinned"
				: on ? some.length > 1 ? "Pinned: they stay in front" : "Pinned: it stays in front" : "Unpinned",
			false
		);
	}
	// Checks whether pinned files that Watari does not list still exist.
	function seek() {
		const far = pins.filter(p => !listed.some(i => i.path === p.path)).map(p => p.path);
		if (!far.length || !ready) return;
		seeker.running = false; seeker.far = far;
		seeker.command = ["sh", "-c", 'for f; do [ -e "$f" ] && echo 1 || echo 0; done', "sh", ...far];
		seeker.running = true;
	}
	onPinsChanged: Qt.callLater(seek)
	onListedChanged: Qt.callLater(seek)
	Process {
		id: seeker
		property var far: []
		stdout: StdioCollector { id: seen; waitForEnd: true }
		onExited: {
			const now = {};
			seen.text.trim().split("\n").forEach((s, i) => now[seeker.far[i]] = s !== "1");
			if (JSON.stringify(now) !== JSON.stringify(root.lost)) root.lost = now;
		}
	}
	property var folders: ({})
	property bool ready: false
	readonly property bool coming: items.some(i => i.coming)
	// What was put into the bin together, the last at the end, for undo: lists of { path, bin }.
	property var bins: []
	readonly property var binned: bins[bins.length - 1] ?? null
	// What is on its way to the bin: nothing else can be done with it.
	property var going: []
	function free(item): bool { return !!item && !item.coming && !going.includes(item.path); }
	// What was done or went wrong last, shown for a few seconds.
	property string said: ""
	property bool wrong: false
	function say(what: string, failed: bool) { said = what; wrong = failed; unsay.interval = failed ? 6000 : 3500; unsay.restart(); }
	Timer { id: unsay; onTriggered: root.said = "" }

	function find(path: string): var { return items.find(i => i.path === path) ?? null; }
	// The path of the item the shelf is to open on.
	property string wanted: ""
	function show(path: string) { wanted = path; Desk.panel = "shelf"; }
	// Reads again: the progress of a download is only followed while the shelf is in sight.
	function look() { if (watch.running) watch.write("look\n"); }

	// Those of one or several items that can be used now.
	function all(some: var): var { return (Array.isArray(some) ? some : [some]).filter(free); }
	function open(some) {
		const them = all(some);
		if (!them.length) return;
		Desk.close();
		for (const i of them) Desk.start(["xdg-open", i.path]);
	}
	function openFolder(item) {
		const dir = item ? item.path.slice(0, item.path.lastIndexOf("/")) : folders.download;
		if (dir) { Desk.close(); Desk.start(["xdg-open", dir]); }
	}
	signal copied()
	function copy(some, asFile: bool) {
		const them = all(some), item = them[0];
		if (!item) return;
		if (them.length > 1) {
			Quickshell.execDetached(["wl-copy", "--type", "text/uri-list", "--", them.map(i => Said.uri(i.path) + "\r\n").join("")]);
			say(them.length + " files are copied", false); copied();
			return;
		}
		const picture = item.type === "image" && item.ext !== "gif" && !asFile;
		run(["copy", ...(asFile ? ["--file"] : []), item.path], () => {
			say(picture ? "The picture is copied" : "The file is copied", false);
			copied();
		});
	}
	function bin(some) {
		const them = all(some), done = [];
		if (!them.length) return;
		going = [...going, ...them.map(i => i.path)];
		// One after the other. An item that fails stays on the shelf.
		const next = n => {
			const item = them[n];
			if (!item) {
				if (done.length) {
					bins = [...bins, done].slice(-20);
					say(done.length > 1 ? done.length + " are in the bin" : "In the bin", false);
					seek();
				}
				return;
			}
			run(["bin", item.path], r => { done.push({ path: item.path, bin: r.bin }); next(n + 1); }, () => {
				going = going.filter(p => p !== item.path);
				next(n + 1);
			});
		};
		next(0);
	}
	function back() {
		const b = binned;
		if (!b) return;
		bins = bins.slice(0, -1);
		const not = [];
		const next = n => {
			if (!b[n]) {
				if (not.length) bins = [...bins, not];
				if (not.length < b.length) say(b.length > 1 ? "They are back" : "It is back", false);
				seek();
				return;
			}
			run(["back", b[n].bin], r => { going = going.filter(p => p !== b[n].path); if (n === 0) returned(r.path); next(n + 1); }, () => {
				not.push(b[n]);
				next(n + 1);
			});
		};
		next(0);
	}
	// Files dropped here are copied to the downloads. Nothing there is written over, not even
	// a file of the same name that appears while the copy is made.
	function take(urls: var) {
		// `path` gives "" for a name that is not UTF-8.
		const given = urls.map(u => String(u)).filter(u => u.startsWith("file://")).map(u => Said.path(u));
		if (given.includes("")) { say("One of those names cannot be read, so nothing was copied", true); return; }
		if (!given.length) { say("Only files can be copied here", true); return; }
		const files = given.filter(f => !find(f));
		if (!files.length) { wanted = given[0]; say(given.length > 1 ? "They are here already" : "It is here already", false); return; }
		if (taker.running) { say("The last ones are still being copied. Try again in a moment.", true); return; }
		if (!folders.download) { say("There is no folder for downloads yet", true); return; }
		taker.many = files.length;
		taker.command = [
			"sh", "-c",
			'd=$1; shift; for f; do f=${f%/}; n=${f##*/}; b=${n%.*} e=.${n##*.}; case $n in ?*.*) ;; *) b=$n e= ;; esac; t=$d/$n i=2; while [ -e "$t" ] || [ -e "$t.part" ]; do t="$d/$b ($i)$e"; i=$((i + 1)); done; cp -r -- "$f" "$t.part" && mv -nT -- "$t.part" "$t" && [ ! -e "$t.part" ] || { rm -rf -- "$t.part"; exit 1; }; done; printf %s "$t"',
			"sh", folders.download, ...files
		];
		taker.running = true;
	}
	Process {
		id: taker
		property int many: 0
		stdout: StdioCollector { id: taken; waitForEnd: true }
		onExited: code => {
			if (code) root.say("That could not be copied here", true);
			else { root.say(many > 1 ? many + " copied to your downloads" : "Copied to your downloads", false); root.wanted = taken.text; }
		}
	}
	signal returned(string path)

	// Runs one "watari shelf" command. `done` gets its answer. If it fails, the error is
	// shown here and `undo` is called.
	function run(words: var, done, undo) { asked.createObject(root, { command: ["watari", "shelf", ...words], done: done, undo: undo }); }
	Component {
		id: asked
		Process {
			property var done
			property var undo
			running: true
			stdout: StdioCollector { id: reply; waitForEnd: true }
			stderr: StdioCollector { id: failed; waitForEnd: true }
			onExited: code => {
				if (code) { root.say(failed.text.trim().replace(/^watari: /, "") || "That did not work. Run watari doctor in a terminal to see why.", true); if (undo) undo(); }
				else if (done) done(reply.text.trim() ? JSON.parse(reply.text) : {});
				destroy();
			}
		}
	}

	Process {
		id: watch
		property int failed: 0
		command: ["watari", "shelf", "watch"]
		running: true
		stdinEnabled: true
		stdout: SplitParser {
			onRead: line => {
				let d;
				try { d = JSON.parse(line); } catch (e) { console.warn("shelf", e); return; }
				root.folders = d.folders; root.ready = true; root.listed = d.items; watch.failed = 0;
				root.going = root.going.filter(p => root.find(p));
			}
		}
		onExited: if (failed++ < 5) again.restart()
	}
	Timer { id: again; interval: 5000; onTriggered: watch.running = true }

	// Drags items out into a program. It lives here and not in the widget, because the island
	// closes to show what is behind it, and the drag has to go on.
	function drag(some, picture: url) {
		carried.Drag.mimeData = { "text/uri-list": all(some).map(i => Said.uri(i.path) + "\r\n").join("") };
		carried.Drag.imageSource = picture;
		dragging = true;
		Desk.close();
		// This blocks until the drag has ended.
		carried.Drag.active = true;
	}
	property bool dragging: false
	Item { id: carried; Drag.dragType: Drag.Automatic; Drag.supportedActions: Qt.CopyAction; Drag.onDragFinished: root.dragging = false }

	// For the check: qs ipc -c island call shelf state
	property var view: null
	IpcHandler {
		target: "shelf"
		function state(): string {
			return JSON.stringify(Object.assign({
				ready: root.ready,
				items: root.items.map(i => ({ name: i.name, kind: i.kind, picture: i.picture !== "", coming: i.coming, w: i.w, h: i.h })),
				said: root.said, wrong: root.wrong, dragging: root.dragging, pinned: root.items.filter(root.pinned).map(i => i.name), bins: root.bins.length }, root.view?.said() ?? {}));
		}
	}
}
