import QtQuick
import Quickshell
import qs
import qs.parts
import qs.seseragi

// The row of bubbles, a wallpaper in each: the current one large in the middle, the others at its
// sides. Foam places and moves them, Soap draws them. This file handles the pointer and the keys,
// and decides which picture is in which bubble.
//
// A new one is made ahead for each opening (Shabon.qml) and stays hidden until then.
Item {
	id: root
	property bool open: false
	// Without the words, the keys, the tick and the pointer (Shabon.qml).
	property bool plain: false
	signal gone()

	// The window it hangs in, and that window's screen.
	property var host: null
	readonly property ShellScreen screen: host?.screen ?? null
	readonly property real devicePixelRatio: host?.devicePixelRatio ?? 1
	// The size of the screen, not of the window: a new window learns its size only after the bubbles have started.
	readonly property size room: Qt.size(screen?.width ?? 0, screen?.height ?? 0)
	width: room.width; height: room.height
	readonly property bool covered: Activities.bar?.covered ?? false

	// --- The pictures.
	readonly property var all: Wallpaper.choices
	readonly property int n: all.length
	// The bubble in the middle. It starts at the current wallpaper. `held` is the path moved to since,
	// which stays in the middle even when the list of pictures changes.
	property int index: 0
	property string held: ""
	readonly property string path: all[index] ?? ""
	function called(p: string): string {
		const n = p.split("/").pop().replace(/\.[^.]+$/, "").replace(/[-_]+/g, " ");
		return n.charAt(0).toUpperCase() + n.slice(1);
	}
	function theirs(p: string): string { return Theme.about(p.split("/").slice(-2)[0] ?? "").label ?? "Your own"; }
	// Shortened for the hints, where a very long name would run off the screen.
	function brief(p: string): string { const c = called(p); return c.length > 32 ? c.slice(0, 31).trim() + "…" : c; }
	readonly property string whose: theirs(path)
	readonly property bool lives: Living.enabled && !!Living.sceneFor(path)
	// Watari writes the resolved path, while the list has the one through the home folder. So two
	// paths with the same theme folder and file name are the same picture.
	function same(a: string, b: string): bool {
		return a === b || a !== "" && a.split("/").slice(-2).join("/") === b.split("/").slice(-2).join("/");
	}
	readonly property bool up: same(path, Wallpaper.current)
	function find(turns: bool) {
		const want = held || Wallpaper.current, exact = all.indexOf(want), i = exact >= 0 ? exact : all.findIndex(p => same(p, want));
		index = Math.max(0, i);
		if (strand.place === index) return;
		strand.place = index;
		// Bubbles still seen on their way back glide there. After a new list the numbers mean other pictures, so jump.
		if (!turns) strand.jump();
	}
	onAllChanged: find(false)
	Connections { target: Wallpaper; function onCurrentChanged() { if (!root.held) root.find(false); } }
	function look(i: int): bool {
		const to = Math.max(0, Math.min(n - 1, i));
		if (to === index || !n) return false;
		way = to > index ? 1 : -1;
		index = to;
		held = all[to];
		Sounds.stepped(way);
		return true;
	}
	function go(i: int) { if (look(i)) strand.place = index; }
	// The direction of the last step, which a living wallpaper reacts to.
	property int way: 1
	// The index of each theme's first picture.
	readonly property var firsts: all.map((p, i) => i).filter(i => i === 0 || theirs(all[i]) !== theirs(all[i - 1]))
	function theme(by: int) {
		let k = 0;
		while (k + 1 < firsts.length && firsts[k + 1] <= index) k++;
		go(firsts[Math.max(0, Math.min(firsts.length - 1, k + by))] ?? 0);
	}

	// Space tries a wallpaper on without closing, and takes it off again. `before` is the wallpaper from
	// before that, for Escape. When the theme changes, it becomes that theme's version of the same picture.
	property string before: ""
	Connections { target: Theme; function onNameChanged() { root.before = Wallpaper.paired(root.before); } }
	readonly property bool tried: before !== "" && !same(before, Wallpaper.current)
	// The wallpaper that is on the wall, out of its bubble.
	property string spilt: ""
	function world(i: int): World { return worlds.of(i); }
	function ball(i: int): var {
		const b = strand.at(i), w = world(i);
		return { screen: root.screen, x: b.x, y: b.y, r: b.r, heart: w?.heart, close: w?.close, live: w?.scene ?? null };
	}
	// Whether a window lies behind the middle bubble. The wall could not be seen through it, so the
	// picture stays in the bubble and only a tick says that it is on.
	function behind(b: var): bool {
		const bar = Activities.bar, m = bar?.mine;
		return !!m && (
			Desk.seen(m.ws).some(w => w.x < m.x + b.x && w.y < m.y + b.y && w.x + w.w > m.x + b.x && w.y + w.h > m.y + b.y)
		);
	}
	function put() {
		arrived(); tear(); after = -1;
		const from = ball(index);
		if (spilt) strand.refill(all.indexOf(spilt));
		if (behind(from)) { spilt = ""; Wallpaper.open(path, from); return; }
		spilt = path;
		torn = index; late.restart();
		Wallpaper.open(path, from);
	}
	function off() {
		const i = all.indexOf(spilt);
		torn = -1;
		if (i >= 0) strand.refill(i);
		if (i < 0 || Water.reduced) { Wallpaper.set(before); spilt = ""; return; }
		homing = true; after = i; goal = before; late.restart();
		Wallpaper.back(before, ball(i));
	}
	// The bubble bursts once its picture is ready on the wall, not while it is still loading.
	property int torn: -1
	function tear() {
		if (torn < 0) return;
		const i = torn;
		torn = -1;
		late.stop();
		strand.burst(i);
		Sounds.play("burst", hand, strand.at(i).x);
		leave();
	}
	// The picture goes from the wall back into its bubble. The bubble may move meanwhile, even into the
	// pill, and the wall's circle follows it until it is gone.
	property bool homing: false
	property int after: -1
	property string goal: ""
	function arrived() { if (!homing) return; homing = false; late.stop(); spilt = ""; leave(); }
	// The bubbles go back into the island only after the change on the wall is done.
	function leave() { if (!open && began && !homing && torn < 0) strand.out = false; }
	Timer { id: late; interval: 1500; onTriggered: { root.arrived(); root.tear(); } }
	Connections {
		target: Wallpaper
		enabled: root.homing || root.torn >= 0 || root.after >= 0
		function onOpeningChanged() {
			if (root.torn >= 0) { if (Wallpaper.opening > 0) root.tear(); return; }
			if (Wallpaper.opening === 0) root.arrived();
		}
		// The wall keeps the circle for a moment after it has closed.
		function onPouringChanged() { if (!Wallpaper.pouring) root.after = -1; }
	}
	Connections {
		target: strand
		enabled: root.after >= 0
		function onStepsChanged() { const b = root.ball(root.after); if (b.r > 1) Wallpaper.back(root.goal, b); }
	}
	// The one in the middle cannot be read: it is passed, but never put on the wall.
	readonly property bool broken: !up && (worlds.of(index)?.broken ?? false)
	function attempt() { if (!path || broken) return; if (up) { if (tried) off(); return; } if (!before) before = Wallpaper.current; put(); }
	function take() { if (broken) return; if (path && !up) put(); Desk.close(); }
	function back() { if (tried) off(); Desk.close(); }

	// --- Opening and closing.
	property bool began: false
	// It has been opened at least once.
	property bool woken: false
	function wake() { woken = true; Desk.over = root; Wallpaper.look(); if (ready && !began) begin(); }
	onOpenChanged: {
		if (open && !woken) { wake(); return; }
		if (!open) { if (!began) gone(); else leave(); return; }
		// Opened again while the last bubbles are still going back: turn them round.
		if (began) begin();
	}
	function begin() {
		// A bubble painted on the current wallpaper is there already, unless something covers it.
		if (!began) {
			held = "";
			find(false);
			strand.stands = up && note.painted && !covered
				&& !behind({ x: room.width / 2, y: room.height * strand.middle, r: strand.large })
				? index
				: -1;
			began = true;
		}
		else {
			torn = -1;
			if (spilt) strand.refill(all.indexOf(spilt));
			held = before = spilt = "";
			if (returned) strand.stands = -1;
			find(true);
		}
		returned = false; strand.out = true;
		Activities.bar?.swell(1);
		for (const e of early.splice(0)) hear(e);
	}
	// Keys pressed before it has begun, when it does not know the current wallpaper yet. They are
	// played back once it has. Only Escape works at once.
	property var early: []
	function hear(e: var) {
		if (began || !open || e.key === Qt.Key_Escape) { act(e); return; }
		e.accepted = true; early.push({ key: e.key, isAutoRepeat: e.isAutoRepeat });
	}
	readonly property bool seen: host?.backingWindowVisible ?? false
	// A wallpaper added a moment ago may not be in the list yet; wait until the search is over.
	readonly property bool ready: seen && (!Wallpaper.looking || all.some(p => same(p, Wallpaper.current)))
	onReadyChanged: if (ready && open && woken && !began) begin();
	Component.onCompleted: if (open && !woken) wake()
	Component.onDestruction: if (Desk.over === root) Desk.over = null
	readonly property bool empty: began && !open && returned && veil.value === 0
	property bool returned: false
	onEmptyChanged: if (empty) gone()

	// Not called "foam": Soap and World have a property of that name.
	Foam {
		id: strand
		count: root.n
		area: root.room
		// The radius: the bubble takes a little more than half the height, less on a portrait screen.
		large: Math.round(Math.min(root.room.height * 0.29, root.room.width * 0.28))
		middle: 0.44
		small: Math.round(large * 0.28)
		// Ignore the pill until it is opened.
		home: root.woken && Activities.bar?.pill || Qt.rect(root.room.width / 2 - 100, 8, 200, 34)
		out: false
		// Also sent when the pill moves while all of them are inside it.
		onGone: { if (!root.began || root.open || root.returned) return; root.returned = true; Activities.bar?.swell(0.6); }
	}

	// --- What is seen.
	Item { id: everything; anchors.fill: parent }
	property var counted: ({ frames: 0 })
	Connections { target: everything.Window.window; function onFrameSwapped() { root.counted.frames++; } }
	Loader { active: Quickshell.env("ISLAND_FRAMES") === "1"; x: 18; y: 86; z: 9; sourceComponent: Frames { what: "strand" } }

	// The desktop goes dark, almost fully at the bottom, where the words are. A bubble painted on the
	// wall must not go dark before the real one has taken its place, so the veil waits for that, or
	// until another bubble is chosen.
	property bool formed: false
	readonly property bool waited: strand.stands < 0 || formed || strand.place !== strand.stands
		|| (worlds.of(strand.stands)?.done ?? false)
	// Read when it opens, not ahead, since the wallpaper may change before that. begin() needs it at once.
	Loader {
		id: note
		readonly property var painted: item?.painted ?? null
		active: root.woken
		sourceComponent: Note { picture: Living.sceneFor(Wallpaper.current) ? "" : Wallpaper.current }
	}
	Spring { id: veil; to: root.open && root.began && root.waited ? 1 : 0; feel: Water.calm; epsilon: 0.004 }
	// Lighter while the middle one is tried on, so that the wall can be seen.
	Spring { id: thin; to: root.spilt !== "" && root.spilt === root.path && !root.homing ? 1 : 0; feel: Water.calm; epsilon: 0.01 }
	// Darker over a wallpaper with a painted bubble, or its picture would be seen twice, and behind the words where there is no bubble.
	Spring { id: deep; to: note.painted || root.n === 0 ? 1 : 0; feel: Water.calm; epsilon: 0.004 }
	function dark(part: real, less: real, most: real): color {
		const a = part - less * thin.value;
		return Theme.alpha(Theme.base, a + (most - a) * deep.value * (1 - thin.value));
	}
	Rectangle {
		anchors.fill: parent
		visible: veil.value > 0
		opacity: veil.value
		gradient: Gradient {
			id: shades
			// Without words there is nothing to read on it, and the wallpaper keeps its colours.
			readonly property color light: root.dark(0.34, 0.31, 0.6)
			GradientStop { position: 0; color: root.plain ? shades.light : root.dark(0.6, 0.56, 0.86) }
			GradientStop { position: 0.62; color: root.plain ? shades.light : root.dark(0.72, 0.6, 0.97) }
			GradientStop { position: 0.8; color: root.plain ? shades.light : root.dark(0.96, 0.14, 1) }
			GradientStop { position: 1; color: root.plain ? shades.light : root.dark(0.99, 0.03, 1) }
		}
	}

	MouseArea {
		id: hand
		anchors.fill: parent
		enabled: root.open
		hoverEnabled: true
		property int over: -1
		property point from
		property bool drags: false
		// When and where the last click that chose another bubble was.
		property double went: 0
		property point whence
		// The bubble under a point. Where two overlap, the one nearer the middle.
		function under(x: real, y: real): int {
			let best = -1, near = -1;
			for (let i = strand.from; i <= strand.till; i++) {
				const b = strand.at(i);
				if (Math.hypot(x - b.x, y - b.y) < b.r && b.near > near) { best = i; near = b.near; }
			}
			return best;
		}
		function hover(x: real, y: real) {
			const was = over;
			over = containsMouse && !drags ? under(x, y) : -1;
			if (was !== over && was >= 0) strand.poke(was, x, y, 0);
			if (over >= 0) strand.poke(over, x, y, -0.4);
		}
		cursorShape: root.plain ? Qt.BlankCursor : drags ? Qt.ClosedHandCursor : over >= 0 ? Qt.PointingHandCursor : Qt.ArrowCursor
		onExited: hover(0, 0)
		onPressed: e => {
			from = Qt.point(e.x, e.y);
			drags = false;
			const i = under(e.x, e.y);
			if (i >= 0) { strand.poke(i, e.x, e.y, 0.6); Sounds.play("press", hand, e.x); }
		}
		onPositionChanged: e => {
			if (!pressed) { hover(e.x, e.y); return; }
			if (!drags && Math.abs(e.x - from.x) > 8 && root.n > 1) { drags = true; strand.take(from.x, from.y); }
			if (!drags) return;
			strand.drag(e.x, e.y);
			// The name below is always that of the bubble in the middle.
			let best = root.index, near = -1;
			for (let i = strand.from; i <= strand.till; i++) if (strand.at(i).near > near) { best = i; near = strand.at(i).near; }
			root.look(best);
		}
		onReleased: e => {
			if (drags) { settle(); return; }
			const pressedOn = under(from.x, from.y);
			if (pressedOn >= 0) strand.poke(pressedOn, e.x, e.y, containsMouse ? -0.4 : 0);
			const i = under(e.x, e.y);
			if (i !== under(from.x, from.y)) return;
			// Ignore the second half of a double click: the strand is moving, and it would hit another
			// bubble or none.
			if (Date.now() - went < 400 && Math.hypot(e.x - whence.x, e.y - whence.y) < 12) return;
			// A click beside the bubbles closes it and keeps the current wallpaper.
			if (i < 0) Desk.close();
			else if (i !== root.index) { went = Date.now(); whence = Qt.point(e.x, e.y); root.go(i); }
			else root.take();
		}
		onCanceled: if (drags) settle(); else if (over >= 0) strand.poke(over, 0, 0, 0)
		function settle() { drags = false; root.look(strand.letGo()); strand.place = root.index; hover(mouseX, mouseY); }
	}
	// The wheel, or two fingers in either direction, anywhere.
	component Turn: WheelHandler {
		acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
		enabled: root.open
		property real sum: 0
		property double then: 0
		onWheel: e => {
			const now = Date.now();
			if (now - then > 250) sum = 0;
			then = now; sum += orientation === Qt.Vertical ? e.angleDelta.y : e.angleDelta.x;
			if (Math.abs(sum) >= 100) { root.go(root.index + (sum < 0 ? 1 : -1)); sum = 0; }
		}
	}
	Item { anchors.fill: parent; Turn { orientation: Qt.Vertical } Turn { orientation: Qt.Horizontal } }

	// The bubbles reflect the wallpaper, from the small copy the bar has loaded already.
	readonly property Item small: Image {
		parent: everything
		width: 240; height: 240 * root.height / Math.max(1, root.width); visible: false; mipmap: true
		layer { enabled: true; smooth: true; textureSize: Qt.size(24, 15) }
		source: Living.small(Wallpaper.current)
		sourceSize: Qt.size(240, 0); fillMode: Image.PreserveAspectCrop; asynchronous: true; retainWhileLoading: true
	}
	// The light comes from the moon or the sun in the wallpaper, or from above where there is none.
	readonly property var sky: Living.sceneFor(Wallpaper.current)
	readonly property point lamp: sky?.name === "yoake" ? Qt.point(0.67, 0.31) : sky?.name === "susuki" ? Qt.point(0.29, 0.49)
		: Qt.point(0.34, -0.5)
	readonly property color shine: lamp.y < 0 ? "#ffffff" : sky.light ? "#ffd2b0" : "#fdf3da"
	// With another wallpaper the highlights glide to their new place.
	readonly property point sun: Qt.point(east.value, south.value)
	readonly property color glow: Qt.rgba(1, green.value, blue.value, 1)
	Spring { id: east; to: root.lamp.x; feel: Water.calm; epsilon: 0.002 }
	Spring { id: south; to: root.lamp.y; feel: Water.calm; epsilon: 0.002 }
	Spring { id: green; to: root.shine.g; feel: Water.calm; epsilon: 0.004 }
	Spring { id: blue; to: root.shine.b; feel: Water.calm; epsilon: 0.004 }

	// The necks by which the bubbles hang from the pill while they come out, in its colour.
	readonly property color pill: Theme.alpha(Theme.base, 0.92)
	Spout { foam: strand; color: root.pill; edge: Theme.alpha(Theme.text, Theme.lightTheme ? 0.19 : 0.16); radius: 16 }

	// Seven at most, as many as are ever in sight. Each is reused for another bubble once its own is
	// out of sight.
	Item {
		id: worlds
		anchors.fill: parent
		readonly property int pool: Math.min(7, root.n)
		readonly property int base: Math.max(0, Math.min(root.n - pool, strand.from))
		// First the middle one, then its neighbours one after another: drawing seven for the first
		// time in one frame would stutter just as they come out.
		property int begun: 0
		Timer { running: worlds.begun > 0 && worlds.begun < 4; interval: 34; repeat: true; onTriggered: worlds.begun++ }
		// of() reads it, so that its bindings run again once a delegate is made.
		property int made: 0
		function of(i: int): World { return made < 0 || i < base || i >= base + pool ? null : each.itemAt(i % pool) ?? null; }
		Repeater {
			id: each
			model: worlds.pool
			onItemAdded: worlds.made++
			World {
				required property int index
				i: worlds.base + ((index - worlds.base) % worlds.pool + worlds.pool) % worlds.pool
				foam: strand
				wall: root
				path: root.all[i] ?? ""
				looked: i === root.index
				stands: i === strand.stands
				beside: Math.abs(i - root.index) < 2
				waits: !root.began || !looked && Math.abs(i - root.index) >= worlds.begun && worlds.begun < 4
				spilt: path !== "" && path === root.spilt
				marked: root.tried && root.same(path, Wallpaper.current)
				comes: spilt && root.homing
				onHere: if (looked && !worlds.begun) worlds.begun = 1
			}
		}
	}

	Nothing {
		visible: root.n === 0 && root.began; opacity: veil.value; anchors.centerIn: parent
		symbol: "wallpaper"
		title: "No pictures yet"
		text: "Put some in ~/wallpapers or ~/Pictures/Wallpapers."
	}

	// --- The words.
	Item {
		anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
		height: root.height * 0.27
		opacity: Math.max(0, veil.value * 2 - 1)
		visible: opacity > 0 && !root.plain
		enabled: root.open
		Column {
			visible: root.n > 0
			anchors { horizontalCenter: parent.horizontalCenter; bottom: hints.top; bottomMargin: Math.round(root.height * 0.024) }
			spacing: 2
			opacity: anew.value
			// A new name is there at once and fades in.
			Spring { id: anew; to: 1; feel: Water.still; epsilon: 0.01 }
			Connections { target: root; function onPathChanged() { anew.from(0.3); } }
			Title {
				anchors.horizontalCenter: parent.horizontalCenter
				width: Math.min(implicitWidth, root.width - 120, strand.large * 4)
				size: Theme.type.large
				text: root.called(root.path)
			}
			Row {
				anchors.horizontalCenter: parent.horizontalCenter
				Label { text: root.whose; color: Theme.mark; font.pixelSize: Theme.type.lead }
				Label {
					text: (root.whose ? "   ·   " : "")
						+ [
							root.up ? "On the wall" : "", root.broken ? "Cannot be read" : root.lives ? "Living" : "Still",
							root.n > 1 ? (root.index + 1) + " of " + root.n : ""
						].filter(t => t).join("   ·   ")
					color: Theme.soft
					font.pixelSize: Theme.type.lead
				}
			}
		}
		Hints {
			id: hints
			room: root.width - 60
			anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: Math.round(root.height * 0.035) }
			keys: root.n === 0 ? [["Esc", "Close", root.back]] : [["← →", "Choose"], ...(root.firsts.length > 1 ? [["↑ ↓", "Theme"]] : []),
				...(root.broken ? [] : root.up ? root.tried ? [["Space", "Take it down", root.attempt]] : [] : [["Space", "Try it", root.attempt]]),
				...(root.broken ? [] : [["Enter", root.up ? "Keep it" : "Put it up", root.take]]),
				["Esc", root.tried ? "Back to " + root.brief(root.before) + (root.called(root.before) === root.called(Wallpaper.current) ? ", " + root.theirs(root.before) : "") : "Close", root.back]]
		}
	}

	function act(e: var) {
		e.accepted = true;
		if (!open) return;
		if (e.key === Qt.Key_Left || e.key === Qt.Key_Backtab || e.key === Qt.Key_H) go(index - 1);
		else if (e.key === Qt.Key_Right || e.key === Qt.Key_Tab || e.key === Qt.Key_L) go(index + 1);
		else if (e.key === Qt.Key_Down || e.key === Qt.Key_J) theme(1);
		else if (e.key === Qt.Key_Up || e.key === Qt.Key_K) theme(-1);
		else if (e.key === Qt.Key_Home) go(0);
		else if (e.key === Qt.Key_End) go(n - 1);
		else if (e.key === Qt.Key_Space) { if (!e.isAutoRepeat) attempt(); }
		else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) take();
		else if (e.key === Qt.Key_Escape) back();
		else e.accepted = false;
	}

	function said(): var {
		const list = [];
		for (let i = strand.from; i <= strand.till && i < n; i++) {
			const b = strand.at(i);
			list.push({ i: i, x: Math.round(b.x), y: Math.round(b.y), r: Math.round(b.r), near: +b.near.toFixed(3) });
		}
		return {
			there: true, open: open, index: index, path: path, count: n, up: up, tried: tried, before: before, spilt: spilt,
			moving: strand.moving, bubbles: list, stands: strand.stands, veil: +veil.value.toFixed(3),
			hints: hints.keys.map(k => k[0] + " " + k[1])
		};
	}
}
