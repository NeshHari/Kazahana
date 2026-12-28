import Quickshell
import QtQuick
import qs
import qs.parts
import qs.seseragi
import qs.notices
import "../notices/said.mjs" as Said

// Every notification, in a stack for each program: the newest on top, the rest under it
// until the stack is opened. One that is put away slides aside and can be brought back
// for a few seconds. "layout" works out every place; the notices (notices/Slip.qml) and
// the cards behind them flow there.
Widget {
	id: root
	insideWidth: 752; insideHeight: 420
	readonly property real across: 490
	property Item typing: null
	wants: writing >= 0 && typing ? typing : root
	// What it lists. Out of sight it hears of a new one when nothing moves, and not beside the one that comes out of the
	// pill; of one that has gone at once, and of all of them before it is seen.
	property var kept: []
	property bool due: false
	readonly property var now_: Notices.kept
	onNow_Changed: hear()
	function hear() {
		if (live || kept.some(n => !now_.includes(n))) kept = now_;
		else if (!due) { due = true; Yutori.later(() => { if (root) root.catchUp(); }, "", true); }
	}
	function catchUp() { due = false; if (kept !== now_) kept = now_; }
	// Opened before that: then it is all in its place at once, and nothing of it is seen to come.
	property bool catching: false
	function atOnce() {
		if (!due) return;
		catching = true; catchUp(); catching = false;
		rise.from(dawn); foot_.from(floor);
	}
	readonly property var all: kept.filter(n => n && Notices.limbo[n.id] === undefined)
	readonly property var groups: Notices.grouped(all)
	readonly property int count: all.length
	readonly property var one: all.find(n => n.id === chosen) ?? null
	readonly property var mine: one ? groups.find(g => g.app === Notices.appOf(one)) ?? null : null
	property int chosen: -1
	property var opened: ({})
	property int whole: -1
	property int writing: -1
	property bool armed: false
	property string told: ""
	keys: writing >= 0 ? [["Enter", "Send"], ["Esc", "Back"]]
		: count ? [
			["Enter", "Open"], ...(whole === chosen ? [["Space", "Less"]] : longer(chosen) ? [["Space", "Read"]] : []),
			...(mine?.list.length > 1 ? [["← →", "Stack"]] : []), ["Del", "Put away"],
			...(mine?.list.length > 1 ? [["Shift Del", "The stack"]] : []), ...(Notices.lastAway ? [["U", "Undo"]] : Notices.gone.length ? [["U", "Bring back"]] : []),
			...(Notices.quiet ? [["− +", "How long"]] : []), ...(armed || whole >= 0 ? [["Esc", "Back"]] : [])
		]
		: [
			...(Notices.lastAway ? [["U", "Undo"]] : Notices.gone.length ? [["U", "Bring back"]] : []),
			...(Notices.quiet ? [["− +", "How long"]] : [])
		]
	says: !live ? null : ({
		chosen: one?.summary ?? "", app: mine?.app ?? "", rows: order.length, count, open: Object.keys(opened).filter(a => opened[a]),
		whole: whole >= 0, writing: writing >= 0, armed, quiet: Notices.quiet, hushed: Notices.term, undo: Notices.lastAway?.say ?? "", told, calm: count === 0,
		scene: visibleScene, top: Math.round(list.contentY), light: root.all.find(n => String(n.id) === lit.under?.name)?.summary ?? "",
		face: whose.under?.name ?? "", still: !lit.moving && !whose.moving,
		gone: Notices.gone.length,
		spots: looks && Water.moving === 0
			? { all: spot(everyone), back: spot(takes), gone: spot(past_, 60, 15), hush: spot(hushed), sum: spot(sum, 120, 10) }
			: null,
		// Where the list begins on the screen and its scale, so that a check can point at it.
		at: looks && Water.moving === 0
			? ((p, q) => [p.x, p.y, (q.x - p.x) / 100])(list.mapToItem(null, 0, 0), list.mapToItem(null, 100, 0))
			: null,
		places: order.map(i => [Math.round(layout.at[i]?.y ?? 0), Math.round(heights[i] ?? 0)]) })

	function spot(what: Item, x: var, y: var): var {
		const p = what.mapToItem(null, x ?? what.width / 2, y ?? what.height / 2);
		return [Math.round(p.x), Math.round(p.y)];
	}

	// --- The time, and when the list was last looked at.
	property double now: Date.now()
	SystemClock { id: clock; precision: SystemClock.Minutes; enabled: root.live }
	readonly property int minute: clock.minutes
	onMinuteChanged: now = Date.now()
	property double lookedAt: 0
	readonly property bool looks: live && Math.abs(drift) < 0.02
	onLooksChanged: {
		if (looks) { lookedAt = Notices.readAt; now = Date.now(); Notices.look(); want(); }
		else { Notices.read(); Notices.commit(); armed = false; }
	}
	onCountChanged: { now = Date.now(); if (looks) Notices.look(); }
	onLiveChanged: { if (live) { atOnce(); now = Date.now(); } else { writing = -1; whole = -1; told = ""; } }
	onFreshens: now = Date.now()
	// Notices.answer(): Reply was pressed on the notice that hangs from the island.
	Connections {
		target: Notices
		function onWantedChanged() { if (root.looks) root.want(); }
		function onCame(id) {
			Qt.callLater(() => {
				const n = root.all.find(n => n.id === id);
				if (!n) return;
				if (groups.find(g => g.app === Notices.appOf(n))?.list[0] !== n) toggle(Notices.appOf(n), true);
				chosen = id;
			});
		}
	}
	function want() {
		const n = root.all.find(n => n.id === Notices.wanted);
		Notices.wanted = -1;
		if (!n) return;
		const app = Notices.appOf(n);
		if (groups.find(g => g.app === app)?.list[0] !== n) toggle(app, true);
		chosen = n.id;
		if (n.hasInlineReply) write(n.id);
	}

	// --- The places.
	property var heights: ({})
	property int measured: 0
	function measure(id: int, h: real) { if (heights[id] === h) return; heights[id] = h; measured++; }
	readonly property var layout: {
		measured;
		const at = {}, all = {}, order = [];
		let y = 0;
		for (const g of groups) {
			const many = g.list.length, on = many > 1 && !!opened[g.app], first = heights[g.list[0].id] ?? 84, top = y;
			g.list.forEach((n, i) => {
				const out = i === 0 || on, h = heights[n.id] ?? 84;
				// Hidden ones wait under the first.
				at[n.id] = { y: out ? y : top + Math.max(0, first - 40), first: i === 0, hidden: !out, many: many > 1, urgent: Notices.urgent(g.list[0]) };
				if (out) { order.push(n.id); y += h; }
			});
			const behind = on ? 0 : Math.min(2, many - 1);
			all[g.app] = {
				y: top, h: y - top, many, on, behind, urgent: Notices.urgent(g.list[0]),
				thread: on ? at[g.list[many - 1].id].y - top + 18 : 40
			};
			y += behind * 6 + 10;
		}
		return { at, all, order, height: Math.max(0, y - 10) };
	}
	readonly property var order: layout.order
	property int rank: 0
	property string near: ""
	// Later, or reading the order would change it.
	onOrderChanged: Qt.callLater(choose)
	function choose() {
		if (order.includes(chosen)) { rank = order.indexOf(chosen); return; }
		// It has gone, or a newer one covers it: the first of the same program, or whatever is in its place now.
		const same = groups.find(g => g.app === near)?.list[0]?.id;
		const stays = root.all.some(n => n.id === chosen);
		chosen = stays && same !== undefined ? same : order[Math.max(0, Math.min(order.length - 1, rank))] ?? -1;
	}
	onChosenChanged: {
		rank = Math.max(0, order.indexOf(chosen));
		near = mine?.app ?? "";
		if (whole >= 0) whole = -1;
		armed = false;
		Qt.callLater(see);
	}
	onMineChanged: if (mine) near = mine.app
	property bool ready: false
	// The one that came a moment ago is not in the list yet, and it is the one that the first key is meant for.
	onBegins: { atOnce(); chosen = order[0] ?? -1; }
	Component.onCompleted: {
		catchUp();
		chosen = order[0] ?? -1;
		rise.jump(dawn);
		rise.to = Qt.binding(() => root.dawn);
		foot_.jump(floor);
		foot_.to = Qt.binding(() => root.floor);
		Qt.callLater(() => root.ready = true);
	}
	onHeightsChanged: Qt.callLater(see)
	onMeasuredChanged: Qt.callLater(see)
	// The pill covers the end of the list, so there is that much more to scroll.
	readonly property real pad: pill.want ? 52 : 0
	onPadChanged: Qt.callLater(see)
	function see() {
		const p = layout.at[chosen];
		if (!p) return;
		const h = heights[chosen] ?? 84, first = rank === 0 ? 0 : p.y - 14, last = Math.min(layout.height, p.y + h + 34) + pad,
			from = scroll.moving ? scroll.to : list.contentY;
		// Of one too long to fit, show the beginning.
		const to = Math.max(
			0,
			Math.min(
				Math.max(0, layout.height + pad - list.height),
				first < from ? first : last > from + list.height ? Math.min(first, last - list.height) : from
			)
		);
		if (Math.abs(to - from) < 0.5) return;
		if (!scroll.moving) scroll.jump(list.contentY);
		scroll.to = to;
	}

	// --- Actions.
	function step(by: int) { if (order.length) chosen = order[Math.max(0, Math.min(order.length - 1, order.indexOf(chosen) + by))]; }
	function toggle(app: string, on: bool) {
		if (!!opened[app] === on) return;
		if (!on && mine?.app === app) chosen = mine.list[0].id;
		opened = Object.assign({}, opened, { [app]: on });
	}
	function go(id: int) { const n = root.all.find(n => n.id === id); chosen = id; if (!Notices.open(n)) read(id); }
	// A double click does it once.
	property double did: 0
	function once(): bool { const now = Date.now(), first = now - did > 350; if (first) did = now; return first; }
	function read(id: int) { if (!once()) return; chosen = id; unfold(id); }
	// One that shows everything already has nothing to unfold, and Escape nothing to fold.
	function longer(id: int): bool { const c = list.slip(id)?.card; return !!c && (c.hasMore || c.pictured); }
	function unfold(id: int) { whole = whole !== id && longer(id) ? id : -1; }
	readonly property bool busy: writing >= 0
	function awayStack(id: int) { const g = groups.find(g => g.list.some(n => n.id === id)); if (g) away(g.list, 1); }
	function away(some: var, side: int) {
		if (!some.length) return;
		const app = Said.called(Notices.appOf(some[0])), all = some.length === count && some.length > 1;
		if (writing >= 0) leave();
		told = "";
		Notices.putAway(
			some, side,
			all ? "All " + some.length + " put away" : some.length > 1 ? some.length + " from " + app + " put away" : app + " put away"
		);
		if (!count) calm.ring();
	}
	Timer { id: disarm; interval: 3000; onTriggered: root.armed = false }
	function awayAll() {
		if (!count) return;
		if (!armed) { armed = true; disarm.restart(); return; }
		armed = false; away([...root.all], 1);
	}
	// What was put away last; after that, one after another, the last ones dealt with.
	function takeBack() {
		if (!Notices.lastAway) { if (Notices.gone.length && !Notices.returning) Notices.bring(Notices.gone[0]); return; }
		const ids = Notices.takeBack(); if (order.includes(ids[0])) chosen = ids[0];
	}
	function write(id: int) { const n = root.all.find(n => n.id === id); if (!n?.hasInlineReply) return; chosen = id; writing = id; }
	function leave() { writing = -1; typing = null; root.forceActiveFocus(); }
	function send(n: var, text: string) { const to = n.summary || Said.called(Notices.appOf(n)); leave(); n.sendInlineReply(text); tell("Sent to " + to); }
	function tell(what: string) { told = what; hush.restart(); }
	Timer { id: hush; interval: 2600; onTriggered: root.told = "" }
	function acted(word: string) { if (Said.leads(word)) Desk.close(); }

	Keys.onPressed: e => {
		if (e.modifiers & (Qt.AltModifier | Qt.MetaModifier)) return;
		e.accepted = true;
		const again = e.isAutoRepeat, ctrl = e.modifiers & Qt.ControlModifier, shift = e.modifiers & Qt.ShiftModifier, n = e.key - Qt.Key_1;
		if (writing >= 0) { if (e.key === Qt.Key_Escape) leave(); else e.accepted = false; return; }
		if (ctrl && e.key !== Qt.Key_Delete && e.key !== Qt.Key_Backspace) { e.accepted = false; return; }
		if (n >= 0 && n < 9) { if (!again) list.slip(chosen)?.card?.press(n); return; }
		if (along(e.key)) { step(along(e.key)); return; }
		switch (e.key) {
		case Qt.Key_Right: case Qt.Key_L: if (mine) { if (mine.list.length > 1) toggle(mine.app, true); else if (whole !== chosen) unfold(chosen); } break;
		case Qt.Key_Left: case Qt.Key_H: if (whole >= 0) whole = -1; else if (mine) toggle(mine.app, false); break;
		case Qt.Key_Space: if (!again && one) unfold(chosen); break;
		case Qt.Key_Return: case Qt.Key_Enter: if (!again && one) go(chosen); break;
		case Qt.Key_Delete: case Qt.Key_Backspace: case Qt.Key_X:
			if (again) break;
			if (ctrl) awayAll();
			else if (shift && mine) away(mine.list, 1);
			else if (one) away([one], 1);
			break;
		case Qt.Key_R: if (!again) write(chosen); break;
		case Qt.Key_U: if (!again) takeBack(); break;
		case Qt.Key_D: if (!again) Notices.hush(!Notices.quiet, 0); break;
		case Qt.Key_Plus: case Qt.Key_Equal: if (!again) Notices.longer(1); break;
		case Qt.Key_Minus: if (!again) Notices.longer(-1); break;
		case Qt.Key_Escape: if (armed) armed = false; else if (whole >= 0) whole = -1; else e.accepted = false; break;
		default: e.accepted = false;
		}
	}

	// --- The water, below the list while there is room, with the sun half up. When the
	// last notice goes, the sun rises and the scene fills the list's place.
	readonly property real floor: count ? layout.height + 10 : 0
	readonly property bool visibleScene: count === 0 || insideHeight - floor >= 120
	readonly property real dawn: count === 0 ? 1 : visibleScene ? 0.42 : 0
	Spring { id: rise; feel: Water.calm; epsilon: 0.002 }
	Spring { id: foot_; feel: Water.calm }
	Calm {
		id: calm
		y: Math.max(0, Math.min(root.insideHeight - 40, foot_.value)); width: root.across; height: root.insideHeight - y
		visible: rise.value > 0.002; opacity: Math.max(0, Math.min(1, rise.value * 2.4))
		up: rise.value; moon: Notices.quiet; enaga: root.count ? null : root
		text: {
			const last = Notices.gone[0];
			return Notices.quiet ? "Nothing is waiting. Only urgent ones will show."
				: last ? "The last was “" + Said.short(Said.headline(last.summary, last.body, last.app), 40) + "”, " + Said.ago(last.when, root.now) + "."
				: "Nothing wants anything from you.";
		}
	}

	Flickable {
		id: list
		width: root.across; height: root.insideHeight
		contentHeight: root.layout.height + root.pad; clip: true
		boundsBehavior: Flickable.StopAtBounds; flickableDirection: Flickable.VerticalFlick
		// The wheel stops the scroll to the chosen one.
		onMovementStarted: scroll.jump(contentY)
		function slip(id: int): var {
			for (let i = 0; i < slips.count; i++) if (slips.itemAt(i)?.ident === id) return slips.itemAt(i);
			return null;
		}
		Spring { id: scroll; feel: Water.flow; onValueChanged: if (moving) list.contentY = value }

		// The card behind each stack, and the edges of those under the first.
		Repeater {
			model: ScriptModel { values: Notices.grouped(root.kept).map(g => g.app) }
			Item {
				id: ground
				required property string modelData
				readonly property var place: root.layout.all[modelData] ?? null
				property var was: ({ y: 0, h: 84, many: 1, on: false, behind: 0, urgent: false, thread: 40 })
				onPlaceChanged: if (place) was = place
				Component.onCompleted: { if (place) was = place; if (root.ready && !root.catching) seen.from(0); }
				readonly property int side: place ? 0 : Notices.limbo[root.kept.find(n => Notices.appOf(n) === modelData)?.id] ?? 0
				Spring { id: at; to: ground.was.y; feel: Water.flow; enabled: root.ready }
				Spring { id: high; to: ground.was.h; feel: Water.flow; enabled: root.ready }
				Spring { id: under; to: ground.was.behind; feel: Water.flow; epsilon: 0.01; enabled: root.ready }
				Spring { id: seen; to: 1; feel: Water.flow; epsilon: 0.004; enabled: root.ready }
				Spring { id: aside; to: ground.side * (ground.width + 40); feel: to ? [0.36, 0] : Water.drop }
				x: aside.value; y: at.value; width: root.across; height: high.value
				opacity: Math.max(0, seen.value) * (1 - Math.min(1, Math.abs(aside.value) / (width * 0.9))); visible: opacity > 0.004
				component Sheet: Rectangle {
					property int depth: 0
					readonly property real out: Math.max(0, Math.min(1, under.value - depth + 1))
					visible: depth === 0 || out > 0.01
					x: depth * 9 * out; width: parent.width - 2 * x
					y: depth ? parent.height - height + 6 * (Math.min(depth, under.value)) : 0; height: depth ? 30 : parent.height
					radius: Theme.round.card
					color: Theme.mix(Theme.raised, Theme.text, depth ? 0.03 * depth : 0)
					border { width: 1; color: Theme.alpha(Theme.text, Theme.lightTheme ? 0.08 : 0.055 + depth * 0.02) }
				}
				Sheet { depth: 2 }
				Sheet { depth: 1 }
				Sheet {
					gradient: Gradient {
						GradientStop {
							position: 0
							color: ground.was.urgent ? Theme.mix(Theme.raised, Theme.red, Theme.lightTheme ? 0.12 : 0.14) : Theme.mix(Theme.raised, Theme.text, 0.018)
						}
						GradientStop { position: 1; color: ground.was.urgent ? Theme.mix(Theme.raised, Theme.red, 0.06) : Theme.raised }
					}
					border {
						width: 1
						color: ground.was.urgent ? Theme.alpha(Theme.red, 0.5) : Theme.alpha(Theme.text, Theme.lightTheme ? 0.08 : 0.055)
					}
				}
				// In an open stack, a thread from the icon down to the last one.
				Rectangle {
					x: 33; y: 58; width: 2; height: Math.max(0, thread.value - y); radius: 1
					visible: height > 0
					color: Theme.mix(Theme.raised, Theme.text, 0.16)
				}
				Spring { id: thread; to: ground.was.thread; feel: Water.flow; enabled: root.ready }
			}
		}
		// The highlight of the chosen one, above the cards and below the text.
		Honey { id: lit; anchors.fill: parent }
		Repeater {
			model: ScriptModel { values: root.order }
			Item {
				id: spot
				required property var modelData
				readonly property var place: root.layout.at[modelData] ?? null
				property real goal: 0
				property real tall: 84
				function follow() { if (place) { goal = place.y; tall = root.heights[modelData] ?? 84; } }
				onPlaceChanged: follow()
				Component.onCompleted: follow()
				Spring { id: spotAt; to: spot.goal; feel: Water.flow; enabled: root.ready }
				Spring { id: spotHigh; to: spot.tall; feel: Water.flow; enabled: root.ready }
				y: spotAt.value; width: root.across; height: spotHigh.value
				Lies {
					of: lit
					on: root.chosen === spot.modelData
					radius: Theme.round.card
					// On the red of an urgent one the accent would turn muddy, and more red would swallow the words.
					colour: spot.place?.urgent ? Theme.alpha(Theme.red, Theme.lightTheme ? 0.09 : 0.1) : Theme.picked
					name: String(spot.modelData)
				}
			}
		}
		Repeater {
			id: slips
			model: ScriptModel { values: root.kept }
			Slip { list: root }
		}
		// How many are in the stack. A press opens it.
		Repeater {
			model: ScriptModel { values: root.groups.filter(g => g.list.length > 1).map(g => g.app) }
			Press {
				id: chip
				aloud: was.many
				required property string modelData
				readonly property var place: root.layout.all[modelData] ?? null
				property var was: ({ y: 0, many: 2, on: false })
				onPlaceChanged: if (place) was = place
				Component.onCompleted: if (place) was = place
				z: 2; x: root.across - width - 10; y: chipAt.value + 8
				Spring { id: chipAt; to: chip.was.y; feel: Water.flow; enabled: root.ready }
				Spring { id: tip; to: chip.was.on ? 180 : 0; feel: Water.drop; enabled: root.ready }
				width: inner.width + 16; height: 23
				area.anchors.topMargin: -3; area.anchors.bottomMargin: -3
				rest: Theme.mix(Theme.surface, Theme.text, 0.06)
				onPressed: root.toggle(modelData, !was.on)
				Row {
					id: inner
					anchors.centerIn: parent; spacing: 2
					Label {
						height: 23
						text: chip.was.many
						font { pixelSize: Theme.type.small; weight: Font.Medium; features: ({ tnum: 1 }) }
					}
					Symbol { height: 23; text: "keyboard_arrow_down"; size: 16; color: Theme.soft; rotation: tip.value }
				}
			}
		}
	}
	// A fade where the list goes on past the edge.
	component Mist: Rectangle {
		property bool low: false
		y: low ? root.insideHeight - height : 0; width: root.across; height: 30; visible: opacity > 0.01
		gradient: Gradient {
			GradientStop { position: low ? 1 : 0; color: Theme.base }
			GradientStop { position: low ? 0 : 1; color: Theme.alpha(Theme.base, 0) }
		}
	}
	Mist { opacity: Math.max(0, Math.min(1, list.contentY / 30)) }
	Mist { low: true; opacity: Math.max(0, Math.min(1, (list.contentHeight - list.height - list.contentY) / 30)) }

	// What was just done, and Undo.
	Rectangle {
		id: pill
		readonly property string want: Notices.lastAway?.say ?? root.told
		property string text: ""
		property bool back: false
		onWantChanged: if (want) { text = want; back = Notices.lastAway !== null; }
		Spring { id: float_; to: pill.want ? 1 : 0; feel: to ? Water.drop : Water.flow; epsilon: 0.003 }
		visible: float_.value > 0.01; opacity: Math.min(1, float_.value)
		x: (root.across - width) / 2; y: root.insideHeight - 50 * float_.value
		width: line.width + (back ? 20 : 30); height: 40; radius: 20
		color: Theme.mix(Theme.surface, Theme.text, 0.06)
		border { width: 1; color: Theme.alpha(Theme.text, 0.12) }
		// It stays while the pointer is on it.
		HoverHandler { enabled: pill.want !== ""; onHoveredChanged: Notices.thinks = hovered }
		Component.onDestruction: Notices.thinks = false
		Row {
			id: line
			x: 16; height: parent.height; spacing: 10
			Symbol { height: parent.height; text: pill.back ? "check" : "send"; size: 16; color: Theme.soft }
			Label { height: parent.height; text: pill.text }
			Button {
				id: takes; visible: pill.back; anchors.verticalCenter: parent.verticalCenter
				implicitHeight: 28
				radius: 14
				text: "Undo"
				key: "U"
				onPressed: root.takeBack()
			}
		}
	}

	// --- How many, and from which programs.
	Card {
		id: sum
		x: 500; width: 252; height: 158; wave: 1
		readonly property int urgent: root.all.filter(n => Notices.urgent(n)).length
		Figure { id: big; y: -4; height: 50; text: root.count; size: Theme.type.large }
		Column {
			x: big.width + 12; y: 1; width: parent.width - x; spacing: 1
			Title { width: parent.width; text: root.count === 1 ? "notice" : "notices" }
			Label {
				width: parent.width
				color: sum.urgent ? Theme.red : Theme.soft
				font.pixelSize: Theme.type.small
				text: root.count ? "from " + Said.many(root.groups.length, "program") + (sum.urgent ? ", " + sum.urgent + " urgent" : "")
					: "All dealt with"
			}
		}
		// The program of the chosen one.
		Honey { id: whose; anchors.fill: parent }
		Row {
			y: 53
			Stays { id: faces; items: root.groups.slice(0, root.groups.length > 7 ? 6 : 7); key: g => g.app; live: root.live }
			Repeater {
				model: ScriptModel { values: faces.all }
				Item {
					id: slot
					required property var modelData
					width: 33 * (modelData?.part ?? 0); height: 25; opacity: modelData?.seen ?? 0; enabled: modelData?.there ?? false
				Item {
					id: who
					readonly property var modelData: slot.modelData.item
					readonly property bool here: root.mine?.app === modelData.app
					readonly property bool urgent: modelData.list.some(n => Notices.urgent(n))
					width: 25; height: 25
					Lies {
						of: whose
						anchors.margins: -4; radius: Theme.round.inner
						on: who.here
						colour: Theme.quiet
						name: who.modelData.app
					}
					Face {
						width: 25
						app: who.modelData.app
						entry: who.modelData.list[0].desktopEntry || ""
						icon: who.modelData.icon
						urgent: who.urgent
					}
					Rectangle {
						visible: who.urgent
						anchors { right: parent.right; top: parent.top; rightMargin: -4; topMargin: -4 }
						width: Theme.type.small + 2; height: width; radius: width / 2; color: Theme.raised
						Symbol { anchors.centerIn: parent; text: "error"; size: Theme.type.small; color: Theme.red }
					}
					MouseArea {
						anchors { fill: parent; margins: -4 }
						cursorShape: Qt.PointingHandCursor
						onClicked: root.chosen = who.modelData.list[0].id
					}
				}
				}
			}
			Label {
				visible: root.groups.length > 7; height: 25
				text: "+" + (root.groups.length - 6)
				color: Theme.soft
				font.weight: Font.Medium
			}
		}
		Label {
			visible: !root.count
			y: 58; width: parent.width; wrapMode: Text.Wrap; lineHeight: 1.2; color: Theme.soft
			text: "New ones appear here, and the bell in the bar counts them."
		}
		Button {
			id: everyone
			visible: root.count > 0
			y: 96; width: parent.width
			rest: Theme.mix(Theme.raised, Theme.text, Theme.lightTheme ? 0.1 : 0.14)
			symbol: "clear_all"; armed: root.armed
			text: root.armed ? "Again to put " + (root.count === 1 ? "it" : "all " + root.count) + " away" : "Put all away"
			key: root.armed ? "" : "Ctrl Del"
			onPressed: if (root.once()) root.awayAll()
		}
	}

	// --- Do not disturb.
	Press {
		id: hushed
		aloud: "Do not disturb"
		Accessible.role: Accessible.CheckBox; Accessible.checkable: true; Accessible.checked: on
		x: 500; y: 168; width: 252; height: 88
		readonly property bool on: Notices.quiet
		radius: Theme.round.card
		rest: Theme.mix(Theme.raised, Theme.hue("lavender"), 0.16 * night.value); lit: Theme.mix(rest, Theme.text, 0.05)
		border { width: 1; color: Theme.mix(rest, Theme.text, Theme.lightTheme ? 0.06 : 0.045) }
		transform: Translate { x: root.drift * 52 }
		onPressed: Notices.hush(!Notices.quiet, 0)
		Spring { id: night; to: hushed.on ? 1 : 0; feel: Water.drop; epsilon: 0.003 }
		Symbol {
			x: 14; y: 11; height: 22
			text: hushed.on ? "do_not_disturb_on" : "notifications_active"
			size: 18
			color: hushed.on ? Theme.mark : Theme.soft
		}
		Title { x: 39; y: 11; height: 22; text: "Do not disturb" }
		Rectangle {
			x: parent.width - width - 14; y: 12; width: 38; height: 21; radius: height / 2
			color: Theme.mix(Theme.hover, Theme.hue("lavender"), Math.max(0, Math.min(1, night.value)))
			Rectangle { x: 3 + 17 * night.value; y: 3; width: 15; height: 15; radius: 7.5; color: hushed.on ? Theme.base : Theme.soft }
		}
		Label {
			x: 14; y: 33; width: parent.width - 28; height: 18
			color: Theme.soft
			font.pixelSize: Theme.type.small
			text: !hushed.on ? "Off: new ones show as they come."
				: Notices.term ? Notices.said + ", but urgent ones show."
				: Session.hushes ? "Until this session ends, but urgent ones show." : "They wait here. Only urgent ones show."
		}
		Honey { id: spanNear; x: 10; y: 54; width: parent.width - 20; height: 26 }
		Honey { id: spanLit; x: 10; y: 54; width: parent.width - 20; height: 26 }
		Row {
			x: 10; y: 54; spacing: 6
			Repeater {
				model: ["For an hour", "Until tomorrow"]
				Button {
					required property string modelData
					required property int index
					objectName: modelData
					width: (hushed.width - 26) / 2; implicitHeight: 26
					honey: spanNear; choice: spanLit; chosen: Notices.span === index + 1
					text: modelData
					onPressed: Notices.hushFor(index + 1)
					area.onDoubleClicked: { }
				}
			}
		}
		KeyCap { x: parent.width - width - 60; y: 14; text: "D"; ink: Theme.soft }
	}

	// --- The last ones dealt with.
	Card {
		x: 500; y: 266; width: 252; height: 154; wave: 2; pad: 14
		title: "Dealt with"; symbol: "history"; about: Notices.gone.length > 3 ? Notices.gone.length : ""
		ListView {
			id: past_
			width: parent.width; height: 102; bottomMargin: -3; clip: true; boundsBehavior: Flickable.StopAtBounds
			Stays { id: pastStays; items: Notices.gone; key: g => g.when + g.app + g.summary; live: root.live }
			model: ScriptModel { values: pastStays.all }
			delegate: Stay { id: pastStay; tall: 31; gap: 3; Press {
					id: past
					aloud: "Bring back " + Said.headline(modelData.summary, modelData.body, modelData.app)
					readonly property var modelData: pastStay.item
					width: past_.width; height: pastStay.room; radius: Theme.round.inner
					onPressed: if (root.once()) Notices.bring(modelData)
					Symbol {
						anchors { right: parent.right; rightMargin: 6 }
						height: parent.height; visible: past.area.containsMouse
						text: "undo"
						size: 16
						color: Theme.soft
					}
					Face {
						y: 3; width: 24
						app: past.modelData.app
						entry: past.modelData.entry
						icon: past.modelData.icon
						urgent: past.modelData.urgent ?? false
					}
					Words {
						x: 34; width: parent.width - (past.area.containsMouse ? 60 : 38); height: 16
						lines: 1
						full: Said.headline(past.modelData.summary, past.modelData.body, past.modelData.app)
						font.pixelSize: Theme.type.small
					}
					Label {
						x: 34; y: 16; width: parent.width - 34; height: 15
						color: Theme.faint
						font.pixelSize: Theme.type.note
						text: Said.ago(past.modelData.when, root.now)
					}
			} }
		}
		Label {
			visible: !Notices.gone.length; width: parent.width
			wrapMode: Text.Wrap
			color: Theme.soft
			font.pixelSize: Theme.type.small
			lineHeight: 1.2
			text: "What you put away is listed here for a while, and a click brings it back."
		}
	}
}
