pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import qs.seseragi

// The machine's readings, 0 to 1 except for the temperature. They are read only while
// something shows them: Machine.watch(true), and watch(false) after. "watari monitor" does
// the reading: one process that answers each line it gets with one line, and ends when
// nothing watches.
Singleton {
	id: root
	property int watchers: 0
	function watch(on: bool) { watchers = Math.max(0, watchers + (on ? 1 : -1)); }
	readonly property bool wanted: watchers > 0
	property bool watched: false
	onWantedChanged: if (!wanted) watched = glimpse = false
	// One reading for a widget that may soon be seen, so that its figures are there when it is.
	property bool glimpse: false
	function foresee() { if (!wanted) glimpse = true; }
	// The process starts only after 450 ms, not for a widget that is just scrolled past, and once that has come to rest:
	// a start holds everything up for a moment, and so do the first figures. What always moves a little must not keep it.
	Timer {
		property int waited: 0
		interval: 450; repeat: true; running: root.wanted && !root.watched
		onRunningChanged: { interval = 450; waited = 0; }
		onTriggered: if (Water.moving > Water.behind && ++waited < 11) interval = 50; else root.watched = true
	}
	onWatchedChanged: if (!watched) { paused = false; waiting = false; ended = null; }

	readonly property real cpu: now?.cpu ?? 0
	readonly property real memory: now?.memory ? now.memory.used / now.memory.all : 0
	readonly property real disk: disks.length ? full(disks[0]) : 0
	readonly property real heat: now?.heat?.now ?? 0

	// The last answer as watari/src/monitor.rs writes it. It is kept when nothing watches,
	// to show at once the next time.
	property var now: null
	readonly property var disks: now?.disks ?? []
	property var programs: ({ count: 0, cpu: [], memory: [] })
	// How full a disk is, as df counts it.
	function full(d: var): real { return d.used / Math.max(1, d.used + d.free); }

	// The last two minutes, in seconds. Readings from before a pause keep their time.
	readonly property int span: 121
	property var past: []
	readonly property var links: now?.links ?? []
	// The network shown: the one in use, or the one chosen by name.
	property string chosen: ""
	readonly property var link: links.find(l => l.name === chosen) ?? links[0] ?? null
	function turn(by: int) {
		const n = links.length;
		if (n) chosen = links[((links.indexOf(link) + by) % n + n) % n].name;
	}

	property bool paused: false
	property bool failed: false
	property bool waiting: false
	// Goes from 0 to 1 with each reading; everything drawn from it moves along.
	readonly property alias beat: wave.value
	Spring { id: wave; to: 1; feel: [0.62, 0]; epsilon: 0.004 }

	// The last program asked to close: { name, asked, why, at }.
	property var ended: null
	function end(name: string) { if (reader.running) reader.write("end " + name + "\n"); }

	function ask() {
		if (!reader.running || waiting) return;
		waiting = true;
		reader.write("tick\n");
	}
	function accept(line: string) {
		let a = null;
		try { a = JSON.parse(line); } catch (e) { console.warn("Machine:", e); waiting = false; return; }
		if (a.end) { ended = Object.assign({ at: Date.now() }, a.end); return; }
		waiting = false; failed = false;
		if (a.programs) programs = a.programs;
		const kept = past.filter(p => a.at - p.at < span * 1000 && p.at < a.at), links = {};
		for (const l of a.links) links[l.name] = [l.down, l.up];
		kept.push({ at: a.at, cpu: a.cpu, links: links });
		past = kept;
		now = a;
		if (wanted) wave.from(0); else glimpse = false;
	}
	Process {
		id: reader
		command: ["watari", "monitor"]
		stdinEnabled: true
		running: root.watched || root.glimpse
		onStarted: { root.waiting = false; root.ask(); }
		onExited: code => { root.glimpse = false; if (code && root.watched) root.failed = true; }
		stdout: SplitParser { onRead: line => root.accept(line) }
	}
	Timer { interval: 1000; repeat: true; running: reader.running && !root.paused; onTriggered: root.ask() }

	// Which program the widget has chosen, and whether the next press closes it.
	property string picked: ""
	property bool armed: false

	// For tests: qs ipc -c island call machine state
	IpcHandler {
		target: "machine"
		function state(): string {
			return JSON.stringify({
				watchers: root.watchers, running: reader.running, paused: root.paused, cpu: root.cpu, memory: root.memory, disk: root.disk,
				heat: root.heat,
				past: root.past.length, link: root.link?.name ?? "", down: root.link?.down ?? 0, up: root.link?.up ?? 0,
				cores: root.now?.cores?.length ?? 0, ended: root.ended, picked: root.picked, armed: root.armed,
				byCpu: root.programs.cpu.map(p => p.name), byMemory: root.programs.memory.map(p => p.name), at: root.now?.at ?? 0 });
		}
	}
}
