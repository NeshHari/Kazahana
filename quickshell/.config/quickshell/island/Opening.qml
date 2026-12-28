import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import qs.parts
import qs.seseragi

// The island's end of the lock. The lock is a separate program that knows nothing
// of the desktop, so what passes between the two is here:
//
// Glance: counts and times for the lock's edge. Never a title, a name or a text,
// except the song's, and "lockTitle": false in island.json hides that too.
//
// Out: the lock stops where the bird is about to take off and sends its state. The island
// draws the same picture in the same state over the desktop (parts/DoorWay), the lock lets
// go, and the animation goes on from there: the desktop appears through the sun. You can type
// at once.
//
// In: lock.sh writes to "locking" when it starts, and while the lock is loading the
// windows fade into the light of the wallpaper. What is left is the wallpaper, which
// is also the lock's first frame. The lock waits for none of it.
Scope {
	id: root
	readonly property string run: Desk.runtime + "/island"

	// --- The line to the lock.
	property var callers: []
	readonly property bool heard: callers.length > 0
	function tell(caller, what: var) { caller.write(JSON.stringify(what) + "\n"); caller.flush(); }
	SocketServer {
		active: !Desk.live
		path: root.run + "/door-" + Desk.display + ".sock"
		handler: Socket {
			id: caller
			// The socket exists before it is connected, and anything written until then is lost.
			Component.onCompleted: { root.callers = [...root.callers, caller]; WeatherState.refresh(); if (connected) greet(); }
			Component.onDestruction: root.leaves(caller)
			onConnectedChanged: if (connected) greet(); else root.leaves(caller)
			function greet() { root.tell(caller, { known: root.known }); }
			parser: SplitParser {
				onRead: text => { let said; try { said = JSON.parse(text); } catch (e) { return; } root.hear(caller, said); }
			}
		}
	}
	function leaves(caller) {
		if (!callers.includes(caller)) return;
		callers = callers.filter(c => c !== caller);
		had = "";
		// The lock opened or crashed: either way the picture goes.
		if (caller === from) { from = null; away(); }
		// It never sent its picture, so a prepared copy is not needed.
		else if (!shots.length) dropped();
	}
	function hear(caller, said: var) {
		// A password is being checked. The island is not told whether it was right.
		if (said.prepare) { prepared++; return; }
		if (said.open) { from = caller; begin(said.open); return; }
		if (said.late) { up = 0; away(); return; }
		if (said.go) { away(); return; }
		switch (said["do"]) {
		case "play": Music.toggle(); break;
		case "next": Music.next(); break;
		case "previous": Music.previous(); break;
		case "volume 5": Audio.change(0.05); break;
		case "volume -5": Audio.change(-0.05); break;
		case "mute": Audio.toggle(); break;
		}
	}

	// --- What is worth a glance. Not worked out while no lock is connected.
	function clock(ms: double): string { return Qt.formatTime(new Date(ms), "HH:mm"); }
	readonly property var known: {
		if (!heard) return {};
		const k = {}, now = WeatherState.now, b = Charge.now, e = Agenda.next;
		if (now)
			k.weather = {
				code: now.code ?? WeatherState.weather?.code ?? -1, night: !!now.night, symbol: now.symbol, words: now.words,
				degrees: WeatherState.degrees(now.temperature)
			};
		if (e && !e.allDay && e.start > Agenda.now) k.next = clock(e.start);
		if (Day.over.length) k.over = true;
		const t = Day.timers.filter(t => t.end > 0).sort((x, y) => x.end - y.end)[0];
		if (t) k.timer = clock(t.end);
		if (Recorder.on) k.recording = true;
		if (b.there) {
			const p = Math.round(b.part * 100), low = b.how === "falling" && p <= 20;
			if (low || b.how === "charging" && p < 98)
				k.battery = {
					low, words: low ? "Battery " + p + "%" : "Charging, " + p + "%", symbol: low ? "battery_alert" : "battery_charging_full"
				};
		}
		if (Notices.all.length) k.notices = Notices.all.length;
		if (Music.player && Music.title) {
			const named = Memory.data.lockTitle ?? true;
			k.music = {
				playing: Music.playing !== null, art: named ? Music.own : "", title: named ? Music.title.slice(0, 200) : "",
				artist: named ? Music.artist.slice(0, 200) : ""
			};
		}
		return k;
	}
	property string had: ""
	onKnownChanged: if (heard) Qt.callLater(send)
	function send() {
		const now = JSON.stringify(known);
		if (now === had) return;
		had = now;
		for (const c of callers) tell(c, { known });
	}
	SystemClock { precision: SystemClock.Hours; enabled: root.heard; onDateChanged: if (root.heard) WeatherState.refresh() }

	// --- Out. `shots` is the state of the lock's picture on each screen.
	property int prepared: 0
	property var shots: []
	signal dropped()
	property var from: null
	property bool open: false
	property int turn: 0
	property int up: 0
	function begin(list: var) {
		veil = false; open = false; up = 0; warming = false; practice.stop();
		shots = list; since = Date.now(); turn++;
		late.restart();
	}
	// The desktop is back. A picture that is not up by now is too late and would only flicker over it.
	function away() { if (up < shots.length) { shots = []; late.stop(); } open = true; }
	// The very first frame may take a second on a slow machine, and the island handles no messages
	// meanwhile. The lock waits only 700 ms (its "patience"), so after 650 ms the picture is dropped.
	property double since: 0
	function shown() {
		if (Date.now() - since > 650 / Math.min(1, Water.speed)) { up = 0; away(); return; }
		if (++up >= shots.length && from) tell(from, { shown: true });
	}
	// A limit, in case nothing more comes from the lock.
	Timer { id: late; interval: 3000 / Math.min(1, Water.speed); onTriggered: root.open = true }
	// A screen that comes back during the opening gets a new window, which never plays it. This clears that one too.
	Timer { interval: 6000 / Math.min(1, Water.speed); running: root.shots.length > 0; onTriggered: root.shots = [] }
	function over() { if (open) { shots = []; late.stop(); } }
	// The first time, compiling the shaders takes longer than the lock waits. So the picture is
	// drawn once during the first lock, out of sight.
	property bool warm: false
	property bool warming: false
	property int practised: 0
	Timer { id: practice; interval: 1200; onTriggered: if (Idle.locked) { root.practised = 0; root.warming = true; } }
	function drawn() { if (warming && ++practised >= Quickshell.screens.length) { warming = false; warm = true; } }

	// --- In.
	property bool veil: false
	// The wallpaper of each screen and its state, for the lock to start with the same picture (DoorPaper.qml).
	property var papers: ({})
	function home(screen: var): point {
		if (!screen) return Qt.point(0, 0);
		return Desk.rail ? Qt.point(24, screen.height / 2) : Qt.point(screen.width / 2, 24);
	}
	function note() {
		const all = {};
		for (const s of Quickshell.screens) { const h = home(s); all[s.name] = Object.assign(Living.wall(s.name), { home: [h.x, h.y] }); }
		papers = all;
		paper.setText(JSON.stringify({ at: Date.now(), chosen: Wallpaper.written(), screens: all }));
	}
	FileView { id: paper; path: root.run + "/wall.json"; blockWrites: true; printErrors: false }
	onVeilChanged: Idle.dusk = veil
	Watched {
		id: locking
		property bool begun: false
		path: root.run + "/locking"
		onLoaded: {
			if (begun && !Desk.live && Date.now() - Number(text()) < 2000) { root.note(); root.veil = true; lift.restart(); }
			begun = true;
		}
		// A file can only be watched once it exists.
		onLoadFailed: setText("0\n")
		onSaved: { watchChanges = false; watchChanges = true; begun = true; }
	}
	Timer { id: lift; interval: 2500; onTriggered: root.veil = false }
	Connections {
		target: Idle
		function onLockedChanged() {
			practice.stop();
			if (!Idle.locked) { root.warming = false; return; }
			root.veil = false;
			if (!root.warm && !Desk.live) practice.start();
		}
	}

	Variants {
		model: Quickshell.screens
		PanelWindow {
			id: pane
			required property ShellScreen modelData
			// modelData is null for a moment when a screen is unplugged.
			readonly property string named: modelData?.name ?? ""
			readonly property var shot: root.shots.find(s => s.screen === named) ?? null
			screen: modelData
			anchors { top: true; bottom: true; left: true; right: true }
			exclusionMode: ExclusionMode.Ignore
			WlrLayershell.layer: WlrLayer.Overlay
			WlrLayershell.namespace: "island-opening"
			// While the windows fade it already looks locked, so typing must not reach them.
			WlrLayershell.keyboardFocus: root.veil ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
			color: "transparent"
			// Not shown any earlier: under a lock the compositor may let a window draw one frame and no second.
			visible: shot !== null || root.veil || dusk.there || root.warming
			// Empty: clicks go to the windows below.
			mask: Region { }

			DoorDusk {
				id: dusk
				anchors.fill: parent
				on: root.veil
				paper: root.papers[pane.named] ?? null
				onOnChanged: if (!on && Idle.locked) drop()
			}
			DoorWay {
				id: way
				anchors.fill: parent
				home: root.home(pane.modelData)
				paper: root.papers[pane.named] ?? null
				onOver: root.over()
				onWallChanged: if (pane.named) Living.leaving = Object.assign({}, Living.leaving, { [pane.named]: wall })
			}
			Connections {
				target: root
				function onPreparedChanged() { way.prepare(); }
				function onWarmingChanged() {
					if (root.warming) { pane.told = false; pane.practice = 0; way.practise(); } else if (!pane.shot) way.rest();
				}
				function onDropped() { if (!way.up) way.rest(); }
				function onTurnChanged() { if (pane.shot) { pane.told = false; way.begin(pane.shot.state); } }
				function onOpenChanged() { if (root.open && pane.shot) way.go(); }
			}
			onShotChanged: if (!shot && way.up) way.rest()

			// The lock is told once the picture really is on the screen.
			property bool told: false
			property int practice: 0
			Connections {
				target: way.Window.window
				enabled: way.up && way.ready && !pane.told
				function onFrameSwapped() {
					if (pane.shot) { pane.told = true; root.shown(); }
					else if (++pane.practice > 2) { pane.told = true; root.drawn(); }
				}
			}
			FrameAnimation { running: way.up && !pane.told; onTriggered: way.Window.window?.update() }
		}
	}
}
