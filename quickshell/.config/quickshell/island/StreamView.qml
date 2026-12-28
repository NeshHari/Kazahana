import QtQuick
import Quickshell
import qs
import qs.parts
import qs.seseragi
import qs.seseragi.effects

// The stream of widgets, and the row of their symbols on top.
//
// Everything here follows two numbers. "flow" is a place on a line where the
// widgets lie side by side, one apart; what is seen is what is near it. "along"
// is the same in the row of symbols. A key sets where they go, a finger or the
// wheel moves them itself and lets go with the speed it had. So any movement
// can be taken over or turned round at any point.
Item {
	id: root
	// Which one is asked for, whether the island is open, and the room there is.
	property string want: ""
	property bool open: true
	// Something of it can be seen, also while it goes.
	property bool shows: true
	property real room: 1600
	readonly property real shore: 56

	implicitWidth: Math.round(sizes.width + stretch)
	implicitHeight: Math.round(shore + sizes.height - stretch * 0.25)
	readonly property Item wants: current?.item?.wants ?? root
	readonly property bool flowing: flow.moving || rush.moving || held

	// The liquid is carried along: it runs up against the side the widgets go to,
	// and draws in below. Both come from the speed alone, a moment late, as it has a
	// weight of its own: a hand that shakes does not shake it.
	readonly property real stretch: Math.min(44, Math.abs(rush.value) * 8)
	readonly property real lean: -Math.max(-22, Math.min(22, rush.value * 4))
	Spring { id: rush; to: flow.velocity; feel: [0.16, 0]; epsilon: 0.02 }

	property int k: 0
	readonly property var feel: [0.44, 0.012]
	Spring { id: flow; to: root.k; feel: root.feel; epsilon: 0.0008 }
	Spring { id: along; to: Math.max(0, Stream.at(root.want)); feel: root.feel; epsilon: 0.0008 }
	readonly property real place: flow.value
	readonly property Cell current: cells.find(c => c.placed && c.place === k) ?? null
	// One for each widget, whether it is made yet or not.
	property list<Cell> cells

	readonly property var sizes: {
		const low = Math.floor(place), f = place - low, s = f * f * (3 - 2 * f);
		const a = root.at(low), b = root.at(low + 1), c = a?.item ?? b?.item, d = b?.item ?? a?.item;
		if (!c) return { width: 680, height: 420, gap: 720 };
		return {
			width: c.implicitWidth + (d.implicitWidth - c.implicitWidth) * s,
			height: c.implicitHeight + (d.implicitHeight - c.implicitHeight) * s,
			gap: (c.implicitWidth + d.implicitWidth) / 2 + 36
		};
	}
	function of(name: string): Cell { return cells.find(c => c.name === name) ?? null; }
	function at(place: int): var { return cells.find(c => c.placed && c.place === place) ?? null; }
	function seen(cell: Cell): bool { return cell !== null && cell.placed && Math.abs(cell.place - place) < 1; }

	// A widget at a place, and whatever was there goes. It is there at once, made or not.
	function put(name: string, where: int) {
		const cell = of(name), there = at(where);
		if (!cell) return;
		if (there && there !== cell) there.placed = false;
		cell.need();
		cell.place = where; cell.placed = true; cell.called = !cell.near;
	}
	// The island asks for one. Where nothing of the stream is to be seen it is simply there;
	// else it flows there, from wherever it is and as fast as it goes.
	function show(name: string, anew: bool) {
		if (!Stream.has(name)) return;
		hand.letGo(); hand2.letGo();
		want = name; Stream.last = name;
		const turn = Stream.turn;
		Stream.turn = 0;
		if (anew || !current) {
			for (const c of cells) {
				c.placed = false;
				// Opened again before it was made anew.
				if (c.used) c.drop();
			}
			k = 0; put(name, 0);
			flow.from(0); rush.from(0); along.from(Stream.at(name)); plate.jump(Stream.at(name));
			for (let i = 0; i < labels.count; i++) labels.itemAt(i)?.begin();
			if (open) come.again();
			return;
		}
		if (current.name === name) return;
		const by = turn || Math.sign(Stream.at(name) - Stream.at(current.name));
		// Back to one that is still in sight: it turns round.
		const back = of(name);
		if (seen(back)) { k = back.place; return; }
		// The next place that way, but never so far ahead that there would be
		// nothing to see on the way: then the one not yet seen gives way to it.
		let next = Math.abs(k - place) < 1 ? k + by : k;
		while (cells.some(c => c.place === next && seen(c))) next += by;
		put(name, next);
		heading = by;
		k = next;
	}

	// All of them are made ahead, where there is room (Yutori), one after another while nothing moves, what is
	// opened often and then the nearest first, and
	// where there is little, those that are opened often, those beside the open one, and what was used. They
	// stay: a step makes nothing, however quick it comes after the one before. Out of sight
	// they are not live, and nothing of them is drawn. Each is shown to the window once where
	// nobody sees it, so that its letters and pictures lie ready as well. What somebody has
	// used is made anew once the island is closed, so that it opens as it always does.
	property bool ahead: true
	// Where those lie that are not to be seen: somewhere that stands still. Whatever moves takes
	// along all that lies in it, seen or not, and that is far more than all the rest of a step.
	property Item berth: null
	// How many were made since the start, for the check: no step may add to it.
	property int times: 0
	readonly property bool warming: cells.some(c => c.warming)
	readonly property Cell due: {
		if (!ahead || cells.some(c => c.busy)) return null;
		const n = cells.length, from = Math.max(0, Stream.at(Stream.last || "today"));
		let best = null, far = Infinity;
		for (const c of cells) {
			if (!Stream.read(c.name) || c.item && (open || shows || just.running || !c.used)) continue;
			if (!Yutori.may(c.name) && !(Yutori.soon && c.used) && !Stream.near.includes(c.name)) continue;
			const d = Math.abs(Stream.at(c.name) - from), way = Math.min(d, n - d) - n * Yutori.likely(c.name) + (c.item ? 2 * n : 0);
			if (way < far) { far = way; best = c; }
		}
		return best;
	}
	// Out of sight, those that were seen are made anew in a row, a moment later. The file of one that was made
	// as it was asked for is known by now, and is only to be kept.
	onShowsChanged: if (!shows) just.restart()
	Timer { id: just; interval: 300; onTriggered: { for (const c of root.cells) if (!root.shows && c.used) Stream.learn(c.name); } }
	readonly property bool ready: due === null && !shows && !just.running && !cells.some(c => c.busy)
	Timer {
		property int waited: 0
		// Not behind the lock: a frame that nobody sees takes seconds there, and Qt draws every other
		// window along with it, the wallpaper too. It goes on once it is open.
		running: root.due !== null && !Idle.locked
		interval: 90; repeat: true
		onTriggered: {
			// Something that always moves a little must not keep them from being made at all.
			if (root.flowing || Water.moving > Water.behind && ++waited < 11) return;
			waited = 0;
			root.due.make();
		}
	}

	// And what they show is asked for before anybody gets there, while one is open and nothing moves: the next
	// one the way it goes, then its neighbours, then the others, as far and as often as Yutori has room for.
	property int heading: 1
	// When each was asked last.
	readonly property var asked: ({})
	Timer {
		property int waited: 0
		running: root.open && root.shows && !Idle.locked
		interval: 150; repeat: true
		onRunningChanged: { interval = 150; waited = 0; }
		onTriggered: {
			// Not while the panel is still on its way, but something that always moves a little must not keep it.
			if (root.flowing || Water.moving > Water.behind && ++waited < 11) { interval = 150; return; }
			const at = Stream.at(root.want), now = Date.now(),
				cell = root.of(Yutori.stale(Stream.names.map(n => root.of(n)?.item?.isWidget ? n : ""), at, root.heading, root.asked));
			// The one in sight asks for itself.
			root.asked[root.want] = now;
			if (cell) { root.asked[cell.name] = now; cell.item.freshens(); }
			interval = cell ? 150 : 1500;
		}
	}

	// A finger, a drag or the wheel.
	readonly property bool held: hand.held
	Hand {
		id: hand
		spring: flow
		gain: -1 / root.sizes.gap
		low: Math.min(root.k - 1, root.taken)
		high: Math.max(root.k + 1, root.taken)
		give: 0.12
		clock: root.time
	}
	// By two fingers on a touchpad.
	property bool rolling: false
	// Where it was taken, and how far it had yet to go.
	property real taken: 0
	Hand { id: hand2; spring: along; gain: hand.gain; low: 0; high: Stream.list.length - 1; give: 0.4; clock: root.time }
	// The hand's own clock. Qt does not say when the hand did something, only the island when it is
	// told, and where that was held up it is told late and all at once. So of the time before it is
	// told of something no more counts than a frame, or a swipe would look like a hand that has
	// stopped. What went by with nothing to tell counts in full, or one that has stopped would throw:
	// up to the last frame, or after a long one to the one before it, as something may still lie behind that.
	property double tick: 0
	property double real: 0
	// The last frame, and the one before it.
	property double once: 0
	property double twice: 0
	readonly property var time: () => root.tick / 1000
	function pass(least: int) { const now = Date.now(); tick += Math.max(least, Math.min(17, now - real)); real = once = twice = now; }
	function wait() {
		const now = Date.now(), sure = now - twice < 50 ? once : twice;
		tick += sure - real; real = sure; twice = once; once = now;
	}
	FrameAnimation { running: root.held; onTriggered: root.wait() }
	function hold() {
		real = once = twice = Date.now();
		taken = flow.value;
		hand.take(0); hand2.take(0);
		beside();
	}
	// What lies on either side: what is still to be seen there, or the ones it stands between.
	function beside() {
		for (const by of [1, -1]) {
			const name = Stream.beside(want, by);
			if (seen(at(k + by)) || at(k + by)?.name === name || name === want || Stream.list.length < 3 && (flow.value - k) * by <= 0)
				continue;
			put(name, k + by);
		}
	}
	function drag(by: real) { hand.move(by); hand2.move(by); if (Stream.list.length < 3) beside(); }
	function letGo() {
		let by = 0;
		pass(0);
		hand.letGo(end => {
			// Only ever the way it was moved, also where what the hand was put on is still far behind k. Of
			// two swipes in one long picture Qt gives only the sum: on and back is nothing, whatever the speed.
			const way = Math.sign(flow.value - taken);
			if ((end - k) * way > 0.42) by = way;
			// Swiped again while it was still on its way: that is one more, not the same again.
			else if ((k - taken) * way > 0.3 && (end - taken) * way > 0.3) by = way;
		});
		hand2.letGo();
		if (!by) return;
		Stream.turn = by;
		Desk.panel = at(k + by)?.name ?? Stream.beside(want, by);
	}
	DragHandler {
		id: finger
		target: null
		yAxis.enabled: false
		dragThreshold: 14
		enabled: root.open
		property real had: 0
		onActiveChanged: {
			if (active) { had = activeTranslation.x; root.rolling = false; root.hold(); }
			else if (root.held) root.letGo();
		}
		onActiveTranslationChanged: if (active) {
			const d = activeTranslation.x - had;
			had = activeTranslation.x;
			root.pass(0);
			root.drag(d);
		}
	}
	// Two fingers sideways. They hold it, also resting, until they are lifted.
	WheelHandler {
		orientation: Qt.Horizontal
		acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
		enabled: root.open
		onWheel: e => {
			const d = steps.fine(e).x;
			// A wheel with steps goes one widget a step.
			if (!d) { for (let n = steps.left(e); n; n -= Math.sign(n)) Stream.step(-Math.sign(n)); return; }
			if (!root.held) { root.rolling = true; root.hold(); }
			// No touchpad says more than one thing in 6 ms.
			root.pass(6);
			root.drag(d);
			silence.restart();
		}
	}
	// That they are lifted comes as a turn of nothing, which no WheelHandler passes on.
	MouseArea {
		anchors.fill: parent; z: 9
		acceptedButtons: Qt.NoButton; enabled: root.open
		onWheel: e => { e.accepted = false; if (e.phase === Qt.ScrollEnd && root.rolling) { silence.stop(); root.lift(); } }
	}
	Notches { id: steps }
	// In case it is never said: the pointer has been taken elsewhere meanwhile.
	Timer { id: silence; interval: 1200; onTriggered: root.lift() }
	function lift() { if (held && !finger.active) letGo(); }

	Component.onCompleted: Stream.view = root
	onOpenChanged: if (open) Stream.view = root
	Component.onDestruction: if (Stream.view === root) Stream.view = null
	// How much of the middle is empty: 0, or something is wrong. For the check.
	readonly property real blank: open && !cells.some(c => c.item && Math.abs(c.off) <= 0.5001) ? 1 : 0

	focus: true
	Keys.onEscapePressed: Desk.close()
	Keys.onTabPressed: e => Stream.step(e.modifiers & Qt.ShiftModifier ? -1 : 1)
	Keys.onBacktabPressed: Stream.step(-1)

	component Maker: Loader {
		id: maker
		required property Cell of
		active: false; visible: of.front === maker && (of.shown || of.warming)
		parent: of.home || !root.berth ? of : root.berth
		x: -width / 2
		source: Stream.url(of.name)
		onStatusChanged: of.made(maker)
	}
	// A scope of its own: one that is made in the background must not take the
	// keyboard from the one in use.
	component Cell: FocusScope {
		id: cell
		required property string modelData
		readonly property string name: modelData
		property int place: 0
		property bool placed: false
		// Two places to make it in: the new one is made before the one there was goes.
		property Loader front: one
		readonly property Loader back: front === one ? two : one
		readonly property Item item: front.item
		readonly property real off: placed ? place - flow.value : 9
		readonly property bool near: root.shows && placed && Math.abs(off) < 0.998
		// In here already before it is seen: it gets the keys as it sets out, and would lose them
		// on the way in.
		property bool called: false
		onNearChanged: { if (near) called = false; settle(); }
		onCalledChanged: settle()
		// And it stays until nothing moves any more: to and fro it is out of sight and back at once.
		property bool home: false
		readonly property bool gone: !root.shows || !root.flowing || Math.abs(off) > 1.5
		onGoneChanged: settle()
		function settle() { home = near || root.shows && called || home && !gone; }
		readonly property bool live: root.open && placed && (place === root.k || near)
		// Somebody has seen it since it was made.
		property bool used: false
		// It is told so only after it has begun, so that a wish it is opened with comes last.
		property bool told: false
		onLiveChanged: { if (live && !used) { used = true; if (item?.isWidget) item.begins(); } told = live; }
		readonly property bool busy: warming || one.status === Loader.Loading || two.status === Loader.Loading
		readonly property bool warming: warm > 0
		property int warm: 0

		// There now, and if that makes one wait.
		function need() { if (front.item) return; front.asynchronous = false; front.active = true; }
		function drop() { front.active = false; used = false; }
		function make() {
			const to = front.item ? back : front;
			to.asynchronous = true; to.active = true;
		}
		function made(loader: Loader) {
			Own.look(name, loader);
			if (loader.status !== Loader.Ready) return;
			root.times++;
			if (loader !== front && live) { Qt.callLater(() => loader.active = false); return; }
			if (loader !== front) { const old = front; front = loader; old.active = false; used = false; }
			if (!near) warm = root.ahead ? 2 : 0;
		}
		// Once in the picture, and it is known to the window. The first frame to be told of may
		// have been on its way already.
		Connections {
			target: cell.warming ? cell.Window.window : null
			function onFrameSwapped() { if (cell.warm > 0 && --cell.warm) target.update(); }
		}

		readonly property bool shown: near || home && !gone
		visible: shown || warming && !root.berth
		x: root.width / 2 + off * root.sizes.gap - course.x
		y: root.shore
		// It is gone a little before it reaches the edge.
		opacity: near ? Math.max(0, 1 - Math.pow(Math.abs(off), 1.4) * 1.15) : 0
		enabled: root.open && placed && place === root.k && !root.held
		Maker { id: one; of: cell }
		Maker { id: two; of: cell }
		Binding {
			target: cell.item
			property: "drift"
			value: cell.off
			when: cell.near && (cell.item?.isWidget ?? false)
			restoreMode: Binding.RestoreNone
		}
		Binding {
			target: cell.item
			property: "live"
			value: cell.told
			when: cell.item?.isWidget ?? false
			restoreMode: Binding.RestoreNone
		}
	}
	// Where they flow. Its own corners lie on the round ones of the panel, 15 (1 - 1/√2) from either side, so that a
	// widget higher than the panel still is does not stand out of them.
	Item {
		id: course
		readonly property real rim: root.flowing ? 4.4 / (root.parent?.scale ?? 1) : 0
		x: root.flowing ? root.lean + rim : 0
		width: root.width - 2 * rim; height: root.height - rim
		clip: root.flowing
		Repeater {
			model: ScriptModel { values: Stream.names }
			delegate: Cell { }
			onItemAdded: (i, it) => root.cells = [...root.cells, it]
			onItemRemoved: (i, it) => root.cells = [...root.cells].filter(c => c !== it)
		}
	}
	// On its way out it sinks into the liquid at the edge, and is not cut off there.
	component Edge: Rectangle {
		property bool far: false
		// Within the panel's own line and its round corner, also while that leans: what flows in it stays behind then
		// (Bar.qml).
		readonly property real line: 1 / (root.parent?.scale ?? 1)
		bottomLeftRadius: far ? 0 : 15 * line; bottomRightRadius: far ? 15 * line : 0
		readonly property real f: root.place - Math.floor(root.place)
		x: root.lean + (far ? root.width - width - line : line)
		y: root.shore; width: 84; height: root.height - root.shore - line
		visible: root.flowing
		// Whole as soon as what flows is over the edge, and not by how far it has got.
		opacity: Math.min(1, Math.min(f, 1 - f) * root.sizes.gap / 28)
		gradient: Gradient {
			orientation: Gradient.Horizontal
			GradientStop { position: far ? 1 : 0; color: Theme.base }
			GradientStop { position: far ? 0.75 : 0.25; color: Theme.alpha(Theme.base, 0.8) }
			GradientStop { position: far ? 0 : 1; color: Theme.alpha(Theme.base, 0) }
		}
	}
	Edge { }
	Edge { far: true }

	// There is more on either side: the edge of what lies there shows a little.
	// Under the pointer it comes out further, and a click goes to it. The panel's
	// own line stays whole beside it.
	component Beyond: Item {
		id: beyond
		property bool far: false
		readonly property real f: root.place - Math.floor(root.place)
		x: far ? root.width - width - 2 : 2
		anchors.verticalCenter: root.verticalCenter
		anchors.verticalCenterOffset: root.shore / 2 - Theme.room.edge
		width: Theme.room.edge - 4; height: Math.min(220, (root.height - root.shore) * 0.5)
		// Gone while they are on their way: then one sees them themselves.
		opacity: Math.max(0, 1 - Math.sin(Math.PI * f) * 5)
		visible: opacity > 0
		clip: true
		Rectangle {
			x: beyond.far ? parent.width - 5 - out.value : out.value + 5 - width
			width: 40; height: parent.height; radius: Theme.round.card
			color: Theme.mix(Theme.mix(Theme.raised, Theme.text, 0.05), Theme.accent, Math.min(1, out.value / 5) * 0.35)
			border { width: 1; color: Theme.alpha(Theme.text, 0.1) }
			Spring { id: out; to: touch.containsMouse ? 5 : 0; feel: Water.drop; epsilon: 0.02 }
		}
		MouseArea {
			id: touch; anchors.fill: parent
			hoverEnabled: true
			cursorShape: Qt.PointingHandCursor
			onClicked: Stream.step(beyond.far ? 1 : -1)
		}
	}
	Beyond { }
	Beyond { far: true }

	// The accent under the chosen symbol, for the check.
	readonly property alias plate: plate
	readonly property alias row: row
	// The row of symbols. The one in the middle opens to hold its name, and what
	// is chosen runs from one to the next: its front first, then its back.
	Item {
		id: row
		readonly property real step: 36
		// Where each begins, and at last where they all end. In one pass: it is worked
		// out on every step, and again as each name is there to be measured.
		property int made: 0
		readonly property var starts: {
			made;
			const all = [0];
			for (let i = 0; i < Stream.list.length; i++)
				all.push(all[i] + step + (labels.itemAt(i)?.grown ?? Math.max(0, 1 - Math.abs(i - along.value)) * 60));
			return all;
		}
		width: step * Stream.list.length + 0
		// They come from the one that is chosen outward, and go back to it.
		Wave {
			id: come
			count: Stream.list.length
			on: root.open
			from: Math.max(0, Stream.at(root.want))
			gap: 0.022
			within: 0.12
			feel: Water.flow
		}
		x: Math.round((root.width - starts[starts.length - 1]) / 2)
		y: 11; height: 34
		// Where place `at` begins, or with one more, ends; also between two.
		function edge(at: real, more: int): real {
			const last = Stream.list.length - 1, i = Math.max(0, Math.min(last, Math.floor(at))), n = Math.min(last, i + 1);
			return starts[i + more] + (starts[n + more] - starts[i + more]) * Math.max(0, Math.min(1, at - i));
		}
		// The pointer's light on the others. Under the chosen one it is gone.
		Honey { id: light; anchors.fill: parent }
		Item {
			id: plate
			// Its two sides, as places in the row: the one in front hurries, the one behind
			// lets go late. Under a finger both are where that has them.
			readonly property bool held: along.held
			readonly property real goal: held ? along.value : along.to
			onHeldChanged: aim()
			onGoalChanged: aim()
			property bool led: false
			property bool up: true
			property real far: 1
			// How far its front has to go.
			property real way: 1
			// In this order: a side that follows takes each change of its goal for a step of the
			// finger, and would leap to where it is to go when it is taken or let go.
			function aim() {
				if (!held) {
					led = false;
					const by = goal - (low.value + high.value) / 2;
					if (Math.abs(by) > 0.01) up = by > 0;
					far = Math.min(1, Math.abs(by) / 5);
					way = Math.abs(goal - (up ? high.value : low.value));
				}
				low.to = goal; high.to = goal;
				if (held) led = true;
			}
			function jump(x: real) { low.jump(x); high.jump(x); }
			readonly property var quick: [0.22 + 0.08 * far, 0]
			readonly property var slow: [0.44 + 0.05 * far, 0]
			component End: Spring { follow: plate.led; epsilon: 0.002 }
			End { id: low; feel: plate.led ? Water.snap : plate.up ? plate.slow : plate.quick }
			End { id: high; feel: plate.led ? Water.snap : plate.up ? plate.quick : plate.slow }
			Component.onCompleted: jump(goal)
			readonly property bool moving: low.moving || high.moving
			readonly property real from: low.value
			readonly property real till: high.value
			x: row.edge(Math.min(low.value, high.value), 0) + 1
			width: Math.max(28, row.edge(Math.max(low.value, high.value), 1) - x - 1)
			height: parent.height
			// Its shape is honey's (seseragi/Pour.qml), between these two sides.
			readonly property real middle: (low.value + high.value) / 2
			readonly property real thick: Math.min(width, Math.max(28, row.edge(middle, 1) - row.edge(middle, 0) - 2))
			readonly property real gone: Math.max(0, Math.min(1, 1 - Math.abs(goal - (up ? high.value : low.value)) / Math.max(0.01, way)))
			readonly property var form: [x, width, height, thick, up, gone]
			onFormChanged: shape.hold(x, x + width, 0, height, Theme.round.inner, thick, up, gone)
		}
		Pour { id: shape }
		Poured { pour: shape; color: Theme.quiet; trail: Theme.alpha(Theme.companion, Theme.dim) }
		Repeater {
			id: labels
			model: Stream.list
			onItemAdded: row.made++
			Item {
				id: mark
				required property var modelData
				required property int index
				readonly property real need: name.implicitWidth + 12
				// How far it has opened to hold its name. By itself, and not by who passes: on a
				// long way those in between stay shut, and the row does not shake.
				Spring {
					id: opens
					to: along.held ? Math.max(0, 1 - Math.abs(mark.index - along.value)) : mark.index === along.to ? 1 : 0
					follow: along.held
					feel: along.held ? Water.snap : root.feel
					epsilon: 0.001
				}
				function begin() { opens.from(opens.to); }
				readonly property real near: opens.value
				readonly property real grown: opens.value * need
				readonly property bool taken: near > 0.5
				readonly property real came: come.values[index] ?? 1
				opacity: Math.max(0, Math.min(1, came)); y: 12 * (1 - came)
				x: row.starts[index]; width: row.starts[index + 1] - row.starts[index]; height: row.height
				component Sign: Symbol {
					height: mark.height; size: 18
					text: mark.modelData.symbol; filled: mark.near > 0.5 || over.containsMouse
					scale: hop.value
				}
				Spring { id: hop; to: over.containsMouse && mark.near < 0.5 ? 1.18 : 1; feel: Water.drop; epsilon: 0.002 }
				Sign { x: 9; visible: inked.x > 9 || inked.x + inked.width < 27; color: over.containsMouse ? Theme.text : Theme.soft }
				// What lies on the plate is written in the accent, exactly as far as that goes:
				// so it can be read wherever the plate is on its way.
				Item {
					id: inked
					x: Math.max(0, plate.x - mark.x); width: Math.max(0, Math.min(mark.width, plate.x + plate.width - mark.x) - x)
					height: parent.height; visible: width > 0; clip: true
					Sign { x: 9 - inked.x; color: Theme.mark }
					Item {
						x: 33 - inked.x; width: Math.max(0, mark.width - 38); height: parent.height; clip: true
						opacity: Math.max(0, mark.near * 2 - 1)
						Label { id: name; height: parent.height; text: mark.modelData.title; font.weight: Font.Medium; color: Theme.mark }
					}
				}
				Item {
					id: spot
					readonly property real radius: Theme.round.inner
					x: 1; width: parent.width - 2; height: parent.height
					readonly property bool pointed: over.containsMouse && root.open
					readonly property color lit: Theme.alpha(Theme.hover, mark.taken ? 0 : over.pressed ? 1 : 0.8)
					function tell() { if (pointed) light.over(spot, lit); else light.off(spot); }
					onPointedChanged: tell()
					onLitChanged: if (pointed) tell()
					Component.onDestruction: light?.off(spot)
				}
				MouseArea {
					id: over
					Accessible.role: Accessible.PageTab; Accessible.name: mark.modelData.title; Accessible.selected: mark.taken
					Accessible.onPressAction: Desk.panel = mark.modelData.name
					anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
					onClicked: Desk.panel = mark.modelData.name
				}
			}
		}
		WheelHandler {
			orientation: Qt.Vertical
			acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
			onWheel: e => { for (let n = turns.up(e); n; n -= Math.sign(n)) Stream.step(-Math.sign(n)); }
		}
		Notches { id: turns; every: 40 }
	}
}
