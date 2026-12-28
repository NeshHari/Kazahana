pragma Singleton

import Quickshell
import Quickshell.Io
import QtQuick
import qs.seseragi
import "yutori.mjs" as Sums

// Yutori (ゆとり, room to spare): what keeps the island light on a machine that has little of it.
//
// What can be made ahead is given to later(), and is done a piece at a time while nothing moves
// and no panel is open. And it sees how long the pictures of each movement take: where they come
// late three movements in a row, what costs most and says least is left out, a step at a time, and
// comes back after a while in which they are in time. A machine that keeps up never hears of it.
//
// Whether anything is made ahead at all is Watari's word (watari/src/yutori.rs): how much memory and work there is to
// spare. may(name) says it for one thing: all of it with enough of both; with little of either only what is opened often;
// and nothing where no memory is left, or a film or a game has the screen. Whoever makes something ahead asks that, and it
// is asked anew whenever something changes. `soon` is for what was used just now, or lies beside what is open.
// `scarce` is the word to give back what comes back at once: the window under the bar, and all that is ready in it for the
// bubbles. It comes again by itself. A widget that is there stays: letting go of it gives nothing back (yutori.mjs).
//
//   Yutori.level   0  all there is
//                  1  without the light that passes over a panel and its ground glass; the
//                     wallpapers as on battery (Living.quality)
//                  2  the wallpapers are still pictures (Living.lowPower), and a panel has an
//                     even shade behind it and no shadow
//
// ISLAND_YUTORI=0, 1 or 2 holds it there: for a film, and for the checks, whose machine is slow.
Singleton {
	id: root
	readonly property string held: Quickshell.env("ISLAND_YUTORI") || ""
	readonly property int level: held !== "" ? Math.max(0, Math.min(Sums.SEEN.steps, Number(held) || 0)) : step
	property int step: 0
	// The same for the wallpapers. One that changes over is drawn anew for two seconds: so that waits
	// until nothing else goes on, and is not beside the next panel.
	property int walls: 0
	Component.onCompleted: walls = level
	onLevelChanged: later(() => root.walls = root.level)

	// --- Work ahead.
	// `name` is what it is for, a panel or a widget or one of those in yutori.mjs; without one it is done in any case.
	property var waits: []
	// `small`: it keeps no memory worth speaking of.
	function later(work: var, name: var, small: var) { waits = [...waits, { work: work, name: name ?? "", small: small ?? false }]; }
	readonly property var due: waits.filter(
		w => !w.name || Sums.may(w.name, machine, n => often(n), w.small)
	).sort((a, b) => likely(b.name) - likely(a.name))
	readonly property var machine: held !== "" ? null : done ? said : Sums.starting(said)
	property var said: null
	function may(name: string): bool { return Sums.may(name, machine, n => often(n)); }
	readonly property bool soon: Sums.soon(machine)
	readonly property bool scarce: Sums.scarce(machine, !done)
	// Which widget beside the one in sight is to ask anew for what it shows, or "" (yutori.mjs, StreamView.qml).
	function stale(names: var, at: int, way: int, asked: var): string {
		return Sums.stale(names, at, way, asked, Date.now(), machine, n => often(n));
	}
	function likely(name: string): real { return held !== "" ? 0 : name ? Sums.chance(name, n => often(n)) : 1; }
	// Not there, or taken away: then nobody knows, and all is as it was before anybody could.
	Watched {
		path: Desk.runtime + "/watari/yutori"
		blockLoading: true
		Component.onCompleted: root.said = Sums.heard(text())
		onLoaded: root.said = Sums.heard(text())
		onLoadFailed: root.said = null
	}

	// What this person opens how often, by the time of the day: names and numbers, beside the rest in island.json. "Forget
	// which panels, programs and emoji I use" in the launcher empties it. What is only passed on the way to the next one does not count.
	readonly property var opened: held !== "" ? null : Memory.data.opened ?? null
	readonly property real known: Sums.known(opened, Date.now())
	function often(name: string): real { return Sums.likely(opened, name, Date.now(), known); }
	Connections { target: Desk; function onPanelChanged() { stays.restart(); } }
	Timer {
		id: stays
		// By then the panel has come to rest: writing it down is not beside its movement.
		interval: 1500
		onTriggered: {
			const name = Panels.first(Desk.panel);
			if (name && root.held === "") Memory.put("opened", Sums.opened(root.opened, name, Date.now()));
		}
	}

	// What is only drawn ahead keeps some 80 MB from then on. Where little is free it is left out, and the first opening
	// halts for a moment instead. Where Watari says nothing it is asked here, once for each, when its turn has come.
	property int drawn: 0
	property int left: 0
	function room(): bool {
		if (machine) { drawn++; return true; }
		memory.reload();
		const has = Sums.roomy(memory.text());
		if (has) drawn++;
		else left++;
		return has;
	}
	// ISLAND_MEMINFO: another file, for the checks.
	FileView {
		id: memory
		path: Quickshell.env("ISLAND_MEMINFO") || "/proc/meminfo"
		preload: false
		blockAllReads: true
		printErrors: false
	}
	// The start itself is busy enough: this begins once it has come to rest.
	property bool begun: false
	// All for the first opening is there. Until then nothing is given back or lowered, except where no memory is left.
	property bool done: false
	readonly property bool prepared: begun && due.length === 0 && (Stream.view?.ready ?? false)
		&& Stream.names.every(n => Stream.read(n) || !may(n))
		&& (Living.warmed >= Quickshell.screens.length || !Living.enabled || Living.lowPower || !may("scenes"))
	readonly property double born: Date.now()
	property double began: 0
	property double ended: 0
	onBegunChanged: began = Date.now() - born
	// Watari waits for this before it asks for anything back (watari/src/yutori.rs).
	onDoneChanged: { ended = Date.now() - born; told.setText("1"); }
	FileView { id: told; path: Desk.runtime + "/watari/started-" + Desk.display; preload: false; printErrors: false }
	Timer {
		property double since: -1
		interval: 50; repeat: true; running: !root.done
		onTriggered: {
			const now = Date.now() - root.born;
			if (!root.begun) {
				since = Sums.rests(
					since,
					{
						landed: Activities.bar?.landed ?? false,
						painted: Living.walls.length >= Quickshell.screens.length && Living.walls.every(w => w.started),
						arrived: Arrival.over, moving: Water.moving > Water.behind || Desk.panel !== ""
					},
					now
				);
				root.begun = Sums.begins(since, now);
			}
			if (root.prepared || now >= Sums.START.longest) root.done = true;
		}
	}
	// A panel that is opened before it is all done makes what it needs itself, and the rest waits until it is closed:
	// the same made here beside it only held up its first picture.
	Timer {
		property int put: 0
		interval: root.done ? Sums.START.later : Sums.START.pace; repeat: true
		running: root.begun && root.due.length > 0 && Desk.panel === "" && !Idle.away
		onTriggered: {
			// What always moves a little must not keep it from being done at all.
			if (Water.moving > Water.behind && ++put * interval < Sums.START.patient) return;
			put = 0;
			const next = root.due[0];
			root.waits = root.waits.filter(w => w !== next);
			next.work();
		}
	}

	// --- Tidying up. After some 15 s of movement Qt looks through its memory for what nobody needs any more, in the middle of
	// the movement, and the last part of that is done in one go: 13 to 20 ms on a fast machine. Done here at rest, where it
	// holds nothing up, it does not come due then.
	property int tidied: 0
	readonly property bool rests: Water.moving <= Water.behind
	onRestsChanged: if (rests && Water.steps - tidied > 150) tidy.restart(); else tidy.stop()
	Timer { id: tidy; interval: 700; onTriggered: { gc(); root.tidied = Water.steps; } }

	// --- How long the pictures take (yutori.mjs).
	readonly property var seen: Sums.watch()
	// Bar.qml says when a picture of a panel that comes or goes was shown, and when it is there. The
	// clock of the springs would not do: it goes on evenly while the pictures are late.
	property double before: 0
	function shown() { const now = Date.now(); if (Sums.count(seen, (now - before) / 1000)) judge(); before = now; }
	function judge() {
		// While it starts, and in slow motion, that says nothing about the machine.
		if (done && Water.speed === 1) step = Sums.judge(seen, Date.now()); else Sums.forget(seen);
	}

	// For the checks: qs ipc -c island call yutori state; and as if a movement had so many pictures of so many ms.
	IpcHandler {
		target: "yutori"
		function state(): string {
			return JSON.stringify(
				Object.assign(
					{
						level: root.level, begun: root.begun, began: root.began, done: root.done, ended: root.ended, waits: root.due.length,
						later: root.waits.length - root.due.length, machine: root.machine, scarce: root.scarce, drawn: root.drawn,
						left: root.left
					},
					root.seen
				)
			);
		}
		function often(): string { return JSON.stringify(root.opened ?? {}); }
		function moved(pictures: int, ms: real): void {
			for (let i = 0; i <= pictures; i++) Sums.count(root.seen, ms / 1000);
			root.judge();
		}
	}
}
