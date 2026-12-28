import Quickshell
import Quickshell.Services.SystemTray
import QtQuick
import qs
import qs.parts
import qs.seseragi
import "../signs.mjs" as Row

// The status signs, in a row or in a column. They are one body: each begins where the next one ends, and one that comes,
// goes or gets longer pulls its neighbours along. Which are here, and in which order, is in Signs.qml. What is tucked
// away or has no room waits behind the arrow at the inner end: a click on that lets it flow out beyond the arrow, so
// that those that are shown stay where they are, or into a second row if there is no room for that. Any sign can be
// carried to another place.
Item {
	id: root
	property bool upright: false
	property string layout: ""
	property int windows: 1
	property bool here: true
	property var window: null
	// How long it may be, and how long while it is opened.
	property real room: 9999
	property real long: 9999
	// Something is tucked away at the other end of the bar, and comes out there with the rest.
	property bool beyond: false
	// What it stands on, for the second row.
	property Rectangle face: null
	readonly property real length: total + 12
	// The length it is on its way to.
	readonly property real goal: (goals[goals.length - 1] ?? 0) + 12
	width: upright ? 34 : length; height: upright ? length : 34
	readonly property var battery: Activities.battery
	// For the check: where each sign is, by its symbol, and what the row does.
	function places(): var {
		const at = {};
		for (const c of signs)
			if (c.length > 4 && c.on && c.name) at[c.name] = [Math.round(c.x + c.width / 2), Math.round(c.y + c.height / 2)];
		return at;
	}
	function said(): var {
		const by = {};
		for (const c of signs) if (c.placed) by[c.what] = [Math.round(c.x + c.width / 2), Math.round(c.y + c.height / 2)];
		return {
			open: opened, below: plan.below, brief: plan.brief, shown: plan.shown, hidden: plan.hidden, arrow: more.on, at: at,
			held: hand?.what ?? "", by: by, second: under ? [under.x, under.y, under.width, under.height].map(Math.round) : null
		};
	}
	function volume(by: int) { Audio.change(by * 0.02); }

	// --- What is seen, and where each begins, measured from the end that stands still.
	// A program's sign counts once it is wholly made: asked before, its values would change while the row is worked out.
	readonly property var every: [...Array.from(line.children), ...Array.from(trays.children).filter(c => c.ready)]
	// From the inner end to the outer. A program that has gone and is known no more closes its place at the inner end.
	readonly property var row: [
		...every.filter(c => c !== more && !Signs.row.includes(c.what)),
		...[].concat(...Signs.row.map(id => every.filter(c => c.what === id)))
	]
	readonly property var plan: Row.plan(
		Signs.said, row.map(c => ({ id: c.what, says: c.says, urgent: c.urgent, loose: c.loose, tight: c.tight })),
		{ room: room, open: long, arrow: more.wants, beyond: beyond }
	)
	readonly property var signs: [
		...row.filter(c => plan.hidden.includes(c.what)), more, ...row.filter(c => !plan.hidden.includes(c.what))
	].reverse()
	// What is carried has a place beyond the arrow as well, or the row would draw away from under it.
	readonly property var goals: { let sum = 0; return signs.map(c => sum += c.on && !c.below ? c.wants : 0); }
	readonly property var lower: { let sum = 0; return signs.map(c => sum += c.on && c.below ? c.wants : 0); }
	readonly property real total: Math.max(0, edges.values[edges.values.length - 1] ?? 0)
	readonly property real second: Math.max(0, hung.values[hung.values.length - 1] ?? 0)
	property var seated: []
	Body { id: edges }
	Body { id: hung }
	onGoalsChanged: lay()
	onLowerChanged: lay()
	Component.onCompleted: { lay(); edges.jump(); hung.jump(); }
	function lay() {
		const all = signs, had = seated;
		if (all.length !== goals.length || all.length !== lower.length) return;
		if (all.length !== had.length || all.some((c, i) => c !== had[i])) {
			// Each keeps its length and its speed, and is still seen where it was: from there it glides to its new place.
			const from = all.map(c => had.includes(c) ? c.begins : null);
			for (const b of [edges, hung]) {
				let sum = 0;
				const at = all.map(c => {
					const k = had.indexOf(c);
					return sum += k < 0 ? 0 : (b.values[k] ?? 0) - (b.values[k - 1] ?? 0);
				});
				const speeds = all.map(c => b.velocities[had.indexOf(c)] ?? 0);
				b.values = at; b.velocities = speeds;
			}
			seated = all;
			all.forEach((c, i) => c.seat = i);
			all.forEach((c, i) => { if (from[i] !== null && from[i] !== c.begins && c.length > 0.5) c.glide.shift(from[i] - c.begins); });
		}
		edges.to = goals; hung.to = lower;
	}

	// --- Opened by a click or a key, and closed by the same, by Escape, or a moment after the pointer has left.
	property bool opened: false
	readonly property bool pointed: every.some(c => c.area.containsMouse)
	// The pointer has been on it since. Opened by a key it stays until that has come and gone, or for another key.
	property bool been: false
	// The sign the keys are on.
	property string at: ""
	// It wants the keys: to choose from what is out, and Escape puts back what is carried.
	readonly property bool wants: opened || hand !== null
	function toggle(keys: bool) {
		if (opened) { opened = false; return; }
		// With nothing behind the arrow there is nothing to open: then the list, where that can be changed.
		if (!plan.arrow) { if (keys) Desk.open("bar"); return; }
		if (Desk.panel) Desk.close();
		been = pointed; opened = true;
		at = keys ? plan.hidden[plan.hidden.length - 1] ?? "more" : "";
	}
	onPointedChanged: if (pointed) been = true
	onAtChanged: if (at) been = false
	onOpenedChanged: if (!opened) at = ""
	Timer { running: root.opened && root.been && !root.pointed && root.hand === null; interval: 900; onTriggered: root.opened = false }
	// Another window, or a panel: it is out of the way.
	readonly property string front: String(Desk.active?.id ?? "")
	onFrontChanged: opened = false
	Connections { target: Desk; function onPanelChanged() { if (Desk.panel) root.opened = false; } }
	// The second row stays one until it is empty.
	property bool hangs: false
	readonly property bool falls: opened && plan.below
	onFallsChanged: if (falls) hangs = true
	Spring {
		id: fall
		to: root.falls ? 1 : 0
		feel: root.falls ? Water.flow : Water.snap
		epsilon: 0.004
		onSettled: if (!root.falls) root.hangs = false
	}
	readonly property Item under: pane.visible ? pane : null
	// It hangs from the arrow, and goes on past the outer signs only as far as it must.
	readonly property real aft: Math.max(0, total - second)
	Rectangle {
		id: pane
		readonly property real long: root.second + 12
		readonly property real off: 40 * fall.value
		visible: root.hangs && fall.value > 0.01
		x: root.upright ? off : root.total - root.second - root.aft; y: root.upright ? root.total - root.second - root.aft : off
		width: root.upright ? 34 : long; height: root.upright ? long : 34
		radius: root.face?.radius ?? 16; color: root.face?.color ?? "transparent"
		border { width: 2; color: root.face?.border.color ?? "transparent" }
		opacity: Math.max(0, Math.min(1, fall.value * 2 - 0.4))
		MouseArea { anchors.fill: parent; hoverEnabled: true }
	}

	Keys.onPressed: e => {
		const seen = [...signs].reverse().filter(c => c.placed), i = seen.findIndex(c => c.what === at), own = seen[i];
		const by = [Qt.Key_Left, Qt.Key_Up, Qt.Key_H, Qt.Key_K, Qt.Key_Backtab].includes(e.key) ? -1
			: [Qt.Key_Right, Qt.Key_Down, Qt.Key_L, Qt.Key_J, Qt.Key_Tab].includes(e.key) ? 1 : 0;
		e.accepted = true;
		if (e.key === Qt.Key_Escape) { if (hand) drop(true); else opened = false; }
		else if (hand) return;
		else if (by && e.modifiers & Qt.ShiftModifier && e.key !== Qt.Key_Backtab) { if (own && own !== more) shove(own, by); }
		else if (by) at = (seen[i < 0 ? seen.indexOf(more) : (i + by + seen.length) % seen.length] ?? more).what;
		else if ([Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(e.key)) {
			if (!own || e.isAutoRepeat) return;
			opened = false;
			if (own !== more) { if (e.modifiers & Qt.ShiftModifier) own.quick(); else own.pressed(); }
		}
		else if (e.key === Qt.Key_E) Desk.open("bar");
		// Whoever types on is not looking at this.
		else if (e.key < Qt.Key_Escape) opened = false;
	}

	// --- Carried to another place. The choice it would make is on trial meanwhile, so that the others make room for it.
	property Item hand: null
	property real grip: 0
	property var from: null
	function far(p: point): real { return (upright ? height - p.y : width - p.x) - 6; }
	function origin(c: Item): var { return { place: Signs.place(c.what), hidden: plan.hidden.includes(c.what) }; }
	// `others`: what is seen beside it, from the inner end to the outer; `n`: the one it is put before.
	function choose(c: Item, others: var, n: int, was: var): var {
		const to = Row.aim(others.map(x => x.what), n, Signs.row, c.what);
		// Only what was changed is a choice; a program in the tray keeps its place by one, or another would take it.
		const same = to.where === was.place && was.hidden === (to.where === "tucked") && !Row.isTray(c.what);
		return Row.put(Signs.saved, c.what, same ? undefined : to.where, to.next, Signs.trays);
	}
	function shove(c: Item, by: int) {
		const seen = [...signs].reverse().filter(x => x.placed), others = seen.filter(x => x !== c), n = seen.indexOf(c) + by;
		if (n >= 0 && n <= others.length) Signs.save(choose(c, others, n, origin(c)));
	}
	function take(c: Item, p: point) {
		if (c === more || hand) return;
		from = origin(c);
		grip = far(p) - (c.along - c.length / 2);
		c.free = far(p) - grip; c.held = true; hand = c;
	}
	function carry(p: point) {
		const c = hand;
		if (!c) return;
		c.free = far(p) - grip;
		// It hardly leaves the row, but for the second one.
		const down = (upright ? p.x : p.y) - 17;
		c.cross.jump(falls ? Math.max(-4, Math.min(44, down)) - (c.below ? 40 : 0) : Math.max(-4, Math.min(5, down * 0.25)));
		const others = signs.filter(x => x !== c && x.placed), near = c.free - c.wants / 2;
		const low = falls && down > 20, over = others.filter(x => x.below === low).map(x => x.wants);
		const to = choose(c, others.slice().reverse(), (low ? over.length : others.length) - Row.slot(over, near - (low ? aft : 0)), from);
		if (JSON.stringify(to) !== JSON.stringify(Signs.trial)) Signs.trial = to;
	}
	function drop(back: bool) {
		const c = hand, to = Signs.trial, now = Signs.saved;
		if (!c) return;
		const news = !back && to
			&& (
				JSON.stringify(to.places) !== JSON.stringify(now.places)
				|| Row.row(to, Signs.trays).join() !== Row.row(now, Signs.trays).join()
			);
		if (news) Signs.save(to); else Signs.trial = null;
		if (c.placed) c.glide.from(c.free + c.length / 2 - c.begins);
		// Into the arrow, which closes over it.
		else { c.sinks = true; c.way.from(c.free); }
		hand = null; c.held = false; c.cross.to = 0;
		if (c.faded) c.sinks = false;
	}
	Component.onDestruction: if (hand) Signs.trial = null

	component One: Sign {
		id: one
		honey: light
		// Its name in Signs.qml.
		property string what: ""
		property string name: symbol
		aloud: what === "more" ? "More" : what ? Signs.tells(what).name : ""
		property bool says: true
		// It comes out from behind the arrow by itself.
		property bool urgent: false
		property int seat: -1
		readonly property bool tucked: root.plan.hidden.includes(what)
		property bool placed: says && (tucked ? root.opened : root.plan.shown.includes(what))
		readonly property bool below: root.hangs && tucked
		readonly property var values: below ? hung.values : edges.values
		readonly property real begins: (values[seat] ?? 0) + (below ? root.aft : 0)
		// Where its middle is while it is carried, and on its way into the arrow.
		property real free: 0
		property bool sinks: false
		readonly property Spring glide: Spring { to: 0; feel: Water.flow }
		readonly property Spring cross: Spring { to: 0; feel: Water.flow }
		readonly property Spring way: Spring { enabled: one.sinks; to: more.begins - more.length / 2; feel: Water.snap }
		readonly property real along: held ? free + length / 2 : sinks ? way.value + length / 2 : begins + glide.value
		readonly property real across: (below ? pane.off : 0) + cross.value
		upright: root.upright; brief: tucked ? root.plan.dense : root.plan.brief; holds: says; on: placed || held
		length: held || sinks ? wants : Math.max(0, (values[seat] ?? 0) - (values[seat - 1] ?? 0))
		lit: root.at !== "" && root.at === what
		reach: below ? 0 : 8
		z: held || sinks ? 2 : 0
		x: root.upright ? across : 6 + root.total - along
		y: root.upright ? 6 + root.total - along : across
		onFadedChanged: if (faded) sinks = false
		onBegun: p => root.take(one, mapToItem(root, p.x, p.y))
		onCarried: p => root.carry(mapToItem(root, p.x, p.y))
		onLanded: root.drop(false)
	}
	// The programs in the tray. One that has gone is kept until its place has closed.
	property var tray: []
	property var leaving: []
	readonly property var trayed: SystemTray.items.values
	onTrayedChanged: gather()
	function gather() {
		const now = Array.from(trayed);
		leaving = tray.filter(x => !now.includes(x));
		tray = [...tray, ...now.filter(x => !tray.includes(x))];
	}
	function forget(it: var) { if (leaving.includes(it)) { tray = tray.filter(x => x !== it); leaving = leaving.filter(x => x !== it); } }
	Honey { id: light; anchors.fill: parent }
	Item {
		id: trays
		anchors.fill: parent
		Repeater {
			model: ScriptModel { values: root.tray }
			One {
				id: entry
				required property var modelData
				required property int index
				readonly property SystemTrayItem item: root.leaving.includes(modelData) ? null : modelData
				readonly property var known: Signs.tray.find(t => t.item === modelData) ?? null
				function meet() { if (known) what = known.id; }
				onKnownChanged: meet()
				property bool ready: false
				property string icon: ""
				readonly property string has: item?.icon ?? ""
				onHasChanged: if (has) icon = has
				name: what
				says: item !== null
				urgent: known?.urgent ?? false
				Component.onCompleted: { if (has) icon = has; meet(); come(); ready = true; }
				onGoneChanged: if (gone && !says) Qt.callLater(root.forget, modelData)
				function menu() {
					const at = mapToItem(null, root.upright ? width : 0, root.upright ? 0 : height);
					item.display(root.window, at.x, at.y);
				}
				onPressed: if (!item) return; else if (item.onlyMenu && item.hasMenu) menu(); else item.activate()
				onQuick: if (!item) return; else if (item.hasMenu) menu(); else item.secondaryActivate()
				TrayIcon { width: 17; height: 17; icon: entry.icon }
			}
		}
	}
	Item {
		id: line
		anchors.fill: parent
		// The control centre is always there, where the widget is left out.
		function go(name: string) { Desk.open(Stream.has(name) ? name : "control"); }
		// What waits is behind this. It points to where that comes out, and back once it is out. What is carried goes in here.
		One {
			id: more
			what: "more"; name: "more"
			placed: root.plan.arrow || root.hand !== null
			brief: false
			lit: root.at === what || root.hand !== null && root.hand.tucked && !root.opened
			onPressed: root.toggle(false); onQuick: Desk.open("bar")
			Item {
				width: 14; height: root.upright ? 15 : 17
				Symbol {
					anchors.centerIn: parent; width: 18; height: 18
					size: 18
					text: "chevron_left"
					color: Theme.soft
					rotation: (root.plan.below ? (root.upright ? 180 : -90) : root.upright ? 90 : 0) + 180 * turned.value
				}
				Spring { id: turned; to: root.opened ? 1 : 0; feel: Water.drop; epsilon: 0.002 }
			}
		}
		One {
			what: "bell"
			says: Notices.unseen > 0 && Stream.has("notifications")
			symbol: "notifications"; ink: Theme.mark
			text: Notices.unseen > 99 ? "99+" : Notices.unseen > 0 ? String(Notices.unseen) : ""
			onPressed: Desk.open("notifications"); onQuick: Notices.read()
		}
		One {
			what: "keyboard"
			says: Activities.keyboard !== ""
			text: Activities.keyboard.toUpperCase()
			onPressed: Desk.open("control")
			onQuick: Desk.open("keys")
		}
		One {
			what: "quiet"
			says: Notices.quiet
			symbol: "do_not_disturb_on"
			onPressed: Desk.open("control")
			onQuick: Notices.hush(false, 0)
		}
		One { what: "awake"; says: Activities.awake; symbol: "coffee"; onPressed: Desk.open("control"); onQuick: Idle.keep("off") }
		One {
			what: "mic"
			says: Activities.silenced
			symbol: "mic_off"
			ink: Theme.red
			onPressed: line.go("sound")
			onQuick: Audio.toggleSource()
		}
		One {
			what: "bluetooth"
			says: Activities.bluetooth
			symbol: "bluetooth_connected"
			onPressed: line.go("links")
			onQuick: line.go("links")
		}
		One {
			what: "weather"
			says: Activities.degrees !== ""
			name: "weather"
			size: 19
			symbol: Activities.sky
			text: Activities.degrees
			onPressed: Desk.open("weather")
			onQuick: Memory.put("fahrenheit", !WeatherState.fahrenheit)
		}
		One {
			what: "link"
			urgent: Activities.link === "wifi_off"
			says: Activities.link !== ""
			name: "link"
			symbol: Activities.link || "wifi"
			ink: Activities.link === "wifi_off" ? Theme.red : Theme.soft
			onPressed: line.go("links")
			onQuick: Desk.open("control")
		}
		One {
			what: "sound"
			says: Activities.sound
			symbol: Activities.muted || Activities.volume < 0.005 ? "volume_off" : Activities.volume < 0.5 ? "volume_down" : "volume_up"
			ink: Activities.muted ? Theme.faint : Theme.soft
			onPressed: line.go("sound"); onQuick: Audio.toggle(); onWheeled: by => root.volume(by)
		}
		One {
			what: "battery"; urgent: Activities.low
			says: root.battery.there; name: "battery"
			text: Math.round(root.battery.part * 100) + (root.upright ? "" : "%")
			ink: cell.ink
			onPressed: line.go("monitor"); onQuick: Desk.open("power")
			Battery { id: cell; upright: root.upright; part: root.battery.part; charging: root.battery.charging }
		}
		// This screen's layout, drawn. It is always there, unless it was put away.
		One {
			what: "layout"
			says: root.layout !== ""; name: "layout"
			onPressed: Desk.open("control"); onQuick: Desk.open("overview")
			Shape {
				width: 17; height: 13
				layout: root.layout
				windows: root.windows
				color: root.here && Desk.flash ? Theme.mark : Theme.soft
			}
		}
	}
}
