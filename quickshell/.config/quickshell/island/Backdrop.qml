import Quickshell
import Quickshell.Wayland
import QtQuick
import qs.parts
import qs.seseragi
import "shelf.mjs" as Said

// The wallpaper. A new one spreads from the island like a ring in water. Behind
// tiles it steps back, darker and out of focus. Windows that float leave it as it is,
// so a clock or a note lies on a living picture, unless one of them hides most of it.
PanelWindow {
	id: root

	readonly property var mine: Desk.on(screen)
	readonly property int count: mine ? Desk.seen(mine.ws).filter(steps).length : 0
	function steps(w: var): bool { return !w.float || w.w * w.h > 0.6 * mine.w * mine.h; }
	// Windows that are on their way from another desktop count as there.
	readonly property bool busy: count > 0
		|| (
			Arrival.waiting
			&& Arrival.before.windows.some(
				w => screen && !w.float && w.x >= screen.x && w.x < screen.x + screen.width && w.y >= screen.y && w.y < screen.y + screen.height
			)
		)
	readonly property bool covered: mine !== null
		&& (
			mine.over === true
			|| (
				Desk.seen(mine.ws).some(
					w => w.full && w.front || w.x <= mine.x && w.y <= mine.y && w.w >= mine.w && w.h >= mine.h
				)
			)
		)
	property bool started: false
	// After a move from another desktop: the frames left until the wallpaper is surely on the screen.
	// The frame that was just being drawn does not have it yet.
	property int painting: 0
	// Living wallpapers are on, and power is not low.
	readonly property bool lively: Living.enabled && !Living.lowPower
	// The picture would move unseen, so it holds still.
	readonly property bool liveFrozen: Water.reduced || Idle.locked || Idle.dark || covered || deep || Desk.covered > 0
		|| (busy && clear < 0.005)
	// How much of the picture is in focus: 1 on an empty workspace, 0 behind windows.
	readonly property real clear: softOf(scene.shown)?.here ? 1 - away.value * (1 - deepness.value * (1 - Math.min(1, softness.value * 5)))
		: 1
	// One picture is taking over from another.
	readonly property bool rippling: scene.previous !== null || wave.value < 1
	// The wallpaper is opening out of a bubble, or going back into one (Wallpaper.open, back).
	property bool bursting: false
	// Its first frame, which looks exactly like the bubble, is on its way to the screen.
	property bool standing: false
	// The next swap may still be of a frame drawn before `standing` was set. True once it has passed.
	property bool stood: false
	onStandingChanged: stood = false
	onBurstingChanged: Wallpaper.pouring = bursting
	// The last frame: the bubble closes over it before it goes.
	property bool homing: false
	function wayTo(path: string): var {
		const way = Wallpaper.way;
		return way?.path === path && way.screen === root.screen?.name ? way : null;
	}
	// Counts the frames this window really draws, so that a check can see that a wallpaper at rest
	// draws none.
	Connections {
		target: scene.Window.window
		function onFrameSwapped() {
			Living.frameDrawn();
			if (root.painting > 0) { if (--root.painting === 0) Arrival.painted++; else scene.update(); }
			if (!root.standing) return;
			if (root.stood) root.pour();
			else { root.stood = true; scene.update(); }
		}
	}
	anchors { top: true; bottom: true; left: true; right: true }
	exclusionMode: ExclusionMode.Ignore
	WlrLayershell.layer: WlrLayer.Background
	WlrLayershell.namespace: "island-wallpaper"
	color: Theme.base
	surfaceFormat.opaque: true
	Item { anchors.fill: parent; PointHandler { acceptedButtons: Qt.AllButtons; onActiveChanged: if (active) Desk.look(root.screen) } }

	component Picture: Image {
		id: picture
		property string path: ""
		readonly property var spec: Living.sceneFor(path)
		// Its living scene draws all of it, so the file need not be read, decoded or kept.
		readonly property bool drawn: spec !== null && root.lively && alive.value >= 1
		readonly property bool here: status === Image.Ready
		source: path && !drawn ? Said.uri(path) : ""
		fillMode: Image.PreserveAspectCrop
		sourceSize: Qt.size(root.width * root.devicePixelRatio, root.height * root.devicePixelRatio)
		asynchronous: true
		cache: false
		visible: false
		// How long it took to read, for the lock, which has no time to wait for a slow one.
		property double began: 0
		property real took: 0
		onSourceChanged: began = Date.now()
		// Not in onStatusChanged: `here` may update only after that, and a picture whose soft copy came
		// first would be taken for missing, and never be requested again.
		onHereChanged: if (here) { took = Date.now() - began; root.arrived(picture); }
		onStatusChanged: {
			if (status !== Image.Error) return;
			if (picture === root.next && path !== root.early && path !== Wallpaper.fallback) Wallpaper.set(Wallpaper.fallback);
			else if (picture === scene.previous) root.arrived(picture);
		}
	}
	// One is on show. The other is empty, except while one takes over from the other, so that only one
	// picture stays in memory.
	Picture { id: one }
	Picture { id: two }
	property Picture next: null
	readonly property bool reading: next !== null && next !== scene.shown && next.path !== early
	// Another theme was just asked for, and this will be its wallpaper. To unpack one takes up to half a second, so it
	// begins at once, but it is shown only when it is the wallpaper. A living scene needs no file.
	property string early: ""
	Connections { target: Theme; function onWells(name, place) { root.expect(name); } }
	Timer { running: root.early !== ""; interval: 10000; onTriggered: root.expect("") }
	function expect(theme: string) {
		if (early && next?.path === early) { const gone = next; next = scene.shown; gone.path = ""; }
		early = "";
		if (!theme || lively || !scene.shown || next !== scene.shown || scene.previous) return;
		const path = Wallpaper.under(Wallpaper.current, theme);
		if (path === Wallpaper.current) return;
		early = path;
		next = scene.shown === one ? two : one;
		next.path = path;
	}
	onReadingChanged: Wallpaper.pending += reading ? 1 : -1

	// The living scene of each, where it has one. The still picture is the same scene, drawn by the same
	// shader at noon (seseragi/still.qml). While one picture takes over from another the ripple draws
	// the scenes, so that what it uncovers is what stays. After that the scene is shown by itself.
	component Scene: Loader {
		id: slot
		required property Picture of
		readonly property bool shown: of === scene.shown
		readonly property bool alone: shown && !root.rippling
		// What the ripple draws of it: the scene, or the still picture. Behind the scene the ripple is not
		// seen, but it still needs a picture.
		readonly property bool own: item !== null && (root.lively || !of.here)
		// While it fades in, the still picture is under it, with the moon at the same place.
		readonly property Item texture: !own || !root.rippling && of.here && alive.value < 0.03 ? of : root.rippling ? item
			: root.softOf(of)
		// It covers everything below.
		readonly property bool whole: alone && item !== null && opacity >= 1
		// The scene is there, and no file is needed.
		readonly property string ready: of.drawn && item ? of.path : ""
		onReadyChanged: if (ready) Qt.callLater(root.arrived, of)
		anchors.fill: parent
		// Switched off, it stays until the still picture is there.
		active: of.spec !== null && (root.lively || alive.value > 0 || !of.here)
		// In front of the soft picture, and fades with the focus.
		visible: alone && opacity > 0.005
		opacity: (of.here ? Math.min(1, alive.value * 50) : 1) * root.clear
		onLoaded: if (alone && root.started) item.fromStill()
		scale: scene.scale
		sourceComponent: LivingScene {
			layer.enabled: root.rippling
			// In the bubble it is shown smaller than it is drawn.
			layer.smooth: root.bursting
			sceneName: slot.of.spec?.name ?? ""
			isLight: slot.of.spec?.light ?? false
			dress: slot.of.spec?.dress ?? 0
			fine: Living.quality
			frozen: root.liveFrozen
			dpr: root.devicePixelRatio
			hourArc: root.lively ? Living.hourArc : 0
			windSpeed: root.lively ? WeatherState.wind : 0
		}
	}
	// The state of the wallpaper, for the lock (Living.wall).
	function stands(): var {
		const path = scene.shown?.path || Wallpaper.current;
		return {
			path: path, living: lively, fine: Living.quality, gone: living(scene.shown)?.item?.gone ?? 0, arc: Living.hourArc,
			wind: WeatherState.wind, bright: Theme.light, dots: devicePixelRatio, took: scene.shown?.took ?? 0
		};
	}
	function living(picture: Picture): Scene { return picture === one ? liveOne : picture === two ? liveTwo : null; }
	// Switched on, the moon sets out from where the still picture has it; switched off, it goes back
	// there first. Only then does one fade into the other.
	Spring { id: alive; to: root.lively ? 1 : 0; feel: [2.6, 0]; epsilon: 0.002 }

	// Out of focus: a small copy of the picture, blurred once and stretched. That costs next to nothing,
	// where blurring the large one at every frame would. Each picture has its own, so that one takes
	// over from the other out of focus too. It is only there while its picture is on show.
	component Soft: Blur {
		id: blurred
		required property Picture of
		readonly property Item live: root.living(of)?.item ?? null
		readonly property bool here: scenery.sourceItem !== null || small.status === Image.Ready
		// Nothing more to wait for, also where the file cannot be read.
		readonly property bool done: here || small.status === Image.Error
		onDoneChanged: if (done) Qt.callLater(root.arrived, of)
		sourceImage: scenery.sourceItem ? scenery : small
		radiusPixels: 8 + deepness.value * (24 * softness.value - 8)
		anchors.fill: undefined
		width: 240; height: 240 * root.height / Math.max(1, root.width)
		Image {
			id: small
			width: blurred.width; height: blurred.height
			source: blurred.of.source.toString() ? Living.small(blurred.of.path) : ""
			fillMode: Image.PreserveAspectCrop
			sourceSize: Qt.size(240, 0)
			asynchronous: true
			cache: false
			visible: false
			layer.enabled: true
		}
		// The same for a living scene, so that the moon stays where it was as it goes out of focus. Drawn
		// only while something of it is seen.
		ShaderEffectSource {
			id: scenery
			width: blurred.width; height: blurred.height
			textureSize: Qt.size(240, Math.max(1, Math.round(height)))
			sourceItem: root.lively || alive.value > 0 || small.status !== Image.Ready ? blurred.live : null
			live: root.clear < 1 || root.rippling
			visible: false
		}
	}
	Loader { id: softOne; active: one.path !== ""; sourceComponent: Soft { of: one } }
	Loader { id: softTwo; active: two.path !== ""; sourceComponent: Soft { of: two } }
	function softOf(picture: Picture): Soft { return picture === one ? softOne.item : picture === two ? softTwo.item : null; }
	Spring { id: softness; to: Focus.blur; feel: Water.snap; epsilon: 0.001 }
	Spring { id: film; to: Focus.grain; feel: Water.snap; epsilon: 0.001 }

	Ripple {
		id: scene
		anchors.fill: parent
		visible: shown !== null && !(root.living(shown)?.whole ?? false)
		at: Qt.point(0.5, 24 / Math.max(1, height))
		part: root.bursting ? burst.value : wave.value
		bubble: root.bursting
		// The bubble is in the screen's coordinates; in deep focus this item is scaled up a little.
		middle: Qt.point(width / 2 + (spotX.value - width / 2) / scale, height / 2 + (spotY.value - height / 2) / scale)
		radius: spotR.value / scale
		dots: root.devicePixelRatio * scale
		onEdgeChanged: if (root.bursting) Wallpaper.edge = edge * scale
		had: previous && (previous.here || root.living(previous).own) ? 1 : 0
		ground: Theme.base
		soft: root.softOf(shown)
		// The old picture stays as far out of focus as it was.
		readonly property Item softOld: root.softOf(previous)
		softHad: had && softOld?.here ? 1 : 0
		softBefore: softHad ? softOld : soft
		// Under a living scene that fades there is only the soft picture: the still one would show through,
		// with its moon at noon.
		depth: root.clear < 1 && !root.rippling && alive.value >= 1 && root.living(shown)?.item ? 1 : 1 - root.clear
		dim: 0.14
		// A gentle swell. Only out of a bubble is it a splash.
		bend: root.bursting ? 0.021 : 0.014
		beforeFit: cut(before)
		afterFit: cut(after)
		// A scene is as large as the screen; a picture is cut to it.
		function cut(item: Item): size { return item instanceof Image ? fit(item.implicitWidth, item.implicitHeight) : Qt.size(1, 1); }
		// Keep the shader sampler bound even on the first frame and after
		// releasing the previous texture. With had = 0 it reads only ground.
		property Picture previous: null
		property Picture shown: null
		readonly property Item own: root.living(shown)?.texture ?? null
		before: previous ? root.living(previous).texture : own
		after: own
		// Deep focus: the wallpaper grows a little and goes soft, so that the one window left is the only
		// sharp thing there.
		scale: 1 + 0.035 * deepness.value
	}
	Scene { id: liveOne; of: one }
	Scene { id: liveTwo; of: two }
	function reactLiving(kind: string, dir: real, ox: real, oy: real) {
		living(scene.shown)?.item?.react(kind, dir, ox, oy);
	}
	// Tells a living wallpaper what happens on this screen: another workspace (and which way), a
	// window opened or closed (and where its middle is, from 0 to 1), and the unlocking.
	property int lastWs: -1
	property var lastWins: []
	function syncDeskEvents() {
		const m = root.mine;
		if (!m) return;
		const curWs = m.ws;
		const curWins = Desk.ws[curWs]?.wins ?? [];
		if (lastWs < 0) {
			lastWs = curWs;
			lastWins = curWins.slice();
			return;
		}
		if (curWs !== lastWs) {
			const dir = curWs > lastWs ? 1 : -1;
			lastWs = curWs;
			lastWins = curWins.slice();
			Living.sampleHour();
			reactLiving("workspace", dir, 0.5, 0.5);
			return;
		}
		const prevIds = new Set(lastWins.map(w => w.id));
		const nextIds = new Set(curWins.map(w => w.id));
		const closed = lastWins.filter(w => !nextIds.has(w.id));
		const opened = curWins.filter(w => !prevIds.has(w.id));
		lastWins = curWins.slice();
		const middle = w => ({
			x: m.w > 0 ? ((w.x ?? m.x) + (w.w ?? m.w) * 0.5 - m.x) / m.w : 0.5,
			y: m.h > 0 ? ((w.y ?? m.y) + (w.h ?? m.h) * 0.5 - m.y) / m.h : 0.5
		});
		if (closed.length > 0) {
			const c = middle(closed[0]);
			Living.sampleHour();
			reactLiving("close", 1, c.x, c.y);
		} else if (opened.length > 0) {
			const c = middle(opened[0]);
			Living.sampleHour();
			reactLiving("open", 1, c.x, c.y);
		}
	}
	Connections { target: Desk; function onScreensChanged() { root.syncDeskEvents(); } function onWsChanged() { root.syncDeskEvents(); } }
	Connections { target: Idle; function onLockedChanged() { if (!Idle.locked) { Living.sampleHour(); root.unlocked(); } } }
	// The lock's own wallpaper still covers this one and opens onto it, so this one takes over its
	// state.
	function unlocked() {
		const item = living(scene.shown)?.item, before = Living.leaving[screen?.name ?? ""];
		if (!item || !before?.live || before.path !== scene.shown.path) reactLiving("unlock", 1, 0.5, 0.5);
		else if (!liveFrozen) item.follow(before.live);
	}
	Connections { target: Living; function onImpulse(kind, dir, ox, oy) { root.reactLiving(kind, dir, ox, oy); } }
	readonly property bool deep: Focus.on(Desk.ws[mine?.ws]?.layout ?? "")
	// Slowly in, out a little quicker.
	Spring { id: deepness; to: root.deep ? 1 : 0; feel: root.deep ? Water.calm : Water.flow; epsilon: 0.002 }
	// Darker in the dark theme, paler in the light one.
	Rectangle { anchors.fill: parent; color: Theme.base; opacity: 0.3 * deepness.value; visible: opacity > 0 }
	// Film grain from parts/grain.py, laid over it in tiles, and still. One pixel of it is one pixel of
	// the screen at any scale, or some would be wider than others.
	Image {
		width: Math.ceil(root.width * root.devicePixelRatio); height: Math.ceil(root.height * root.devicePixelRatio)
		scale: 1 / root.devicePixelRatio; transformOrigin: Item.TopLeft
		source: Qt.resolvedUrl("parts/grain.png")
		fillMode: Image.Tile
		smooth: false
		opacity: deepness.value * film.value * 0.55
		visible: opacity > 0.002
	}
	// 0 in focus, 1 behind windows
	Spring { id: away; to: root.busy ? 1 : 0; feel: [0.78, 0]; epsilon: 0.002 }
	Spring {
		id: wave
		to: 1; feel: [root.hurried ? root.hurry : 1.66, 0]; epsilon: 0.002
		onSettled: {
			if (scene.previous) { const old = scene.previous; scene.previous = null; old.path = ""; }
			const first = !root.started;
			root.started = true;
			if (root.hurried) { root.hurried = false; root.load(); if (root.reading) return; }
			if (first) root.stirs();
		}
	}
	Spring {
		id: burst
		to: 1; feel: [root.hurried ? root.hurry : scene.homeward ? 0.95 : 1.9, 0]; epsilon: scene.homeward ? 0.0006 : 0.002
		// If another picture is waited for already, this one no longer reports how far it is.
		onValueChanged: if (root.bursting && !root.hurried) Wallpaper.opening = Math.max(0, Math.min(1, value / scene.whole))
		onSettled: {
			if (!root.bursting) return;
			if (scene.homeward && !Water.reduced && !root.hurried) root.homing = true;
			else root.poured();
		}
	}
	Spring { id: spotX }
	Spring { id: spotY }
	Spring { id: spotR }
	readonly property bool pouredOut: bursting && (scene.homeward ? hurried && burst.value < 0.004 : burst.value >= scene.whole)
	onPouredOutChanged: if (pouredOut) Qt.callLater(() => { if (pouredOut) poured(); })
	function place(way: var, at: bool) {
		for (const [spring, to] of [[spotX, way.x], [spotY, way.y], [spotR, way.r]]) at ? spring.jump(to) : spring.to = to;
	}
	function pour() { if (standing) { standing = false; burst.to = 1; stirs(); } }
	// The scene moves as soon as it begins to show, not only once it is all there.
	function stirs() { if (lively) { Living.sampleHour(); reactLiving("arrive", 1, 0.5, 0.5); } }
	// Goes on even if no frame is drawn, as on a screen that is off. Long enough for a slow machine: if
	// it began before that frame is there, the opening would show the old wallpaper.
	Timer {
		interval: root.homing ? 100 : 1000
		running: root.standing || root.homing
		onTriggered: root.homing ? root.poured() : root.pour()
	}
	function poured() {
		const home = scene.homeward;
		bursting = standing = homing = false;
		scene.homeward = false;
		burst.jump(1);
		if (!hurried) Wallpaper.opening = home ? 0 : 1;
		else if (!Wallpaper.way) Wallpaper.opening = 1;
		wave.settled();
	}
	// Another picture was chosen while one still spreads. The ring has left the screen before its spring
	// comes to rest.
	property bool hurried: false
	// Twice as fast as by itself, and still a movement: in 40 ms it takes a sixth of the screen. At 0.45
	// it was a third, which looks like a jump.
	readonly property real hurry: 0.9
	readonly property bool ranOut: hurried && wave.value > 0.985
	onRanOutChanged: if (ranOut) Qt.callLater(() => { if (hurried && !bursting) { wave.jump(1); wave.settled(); } })

	// One scene takes over the state of another. The panel may have closed, and its bubble be on its
	// way out with all it could do: then there is nothing to take over.
	function goesOn(scene: Item, from: Item) { if (scene?.follow && from?.follow) scene.follow(from); }

	function load() {
		const path = Wallpaper.current;
		if (!path) return;
		const way = wayTo(path);
		// Turned round on its way out of the bubble, or back into it.
		if (bursting && way && scene.previous?.path === path) {
			const old = scene.previous;
			scene.previous = scene.shown;
			scene.shown = old;
			next = old;
			hurried = homing = standing = false;
			scene.homeward = !scene.homeward;
			if (scene.homeward) goesOn(way.live, living(scene.previous)?.item);
			place(way, false);
			burst.to = scene.homeward ? 0 : 1;
			// Turned round before it moved at all: it is home already, so no spring will report it.
			if (scene.homeward && !burst.moving) homing = true;
			return;
		}
		// Changed back before the new one was read.
		if (way && !scene.previous && next !== scene.shown && scene.shown?.path === path) {
			const other = next;
			next = scene.shown;
			other.path = "";
			return;
		}
		const known = early === path && next?.path === path;
		early = "";
		if (known && next.status === Image.Error) next.path = "";
		else if (known) { arrived(next); return; }
		if (next?.path === path) return;
		if (next && !scene.shown) { next.path = path; return; }
		// Nothing of the last one is seen yet, only a dot under the island: it is taken back.
		if (scene.previous && !bursting && Desk.covered === 0 && wave.value < 0.02) {
			const unseen = scene.shown;
			next = scene.shown = scene.previous;
			scene.previous = null;
			hurried = false;
			wave.jump(1);
			unseen.path = "";
			if (next.path === path) return;
		}
		// While one still spreads, that one runs out first, faster, and this one follows it.
		if (scene.previous && Desk.covered === 0) { hurried = true; if (bursting && (standing || homing)) poured(); return; }
		if (scene.previous) { if (bursting) poured(); else { wave.jump(1); wave.settled(); } }
		next = scene.shown === one ? two : one;
		next.path = path;
	}
	function arrived(picture: Picture) {
		if (picture !== next || scene.shown === picture || picture.path === early) return;
		if (!picture.here && !living(picture)?.ready) return;
		// Behind windows only the soft copy is seen, so that has to be there as well.
		if (scene.shown && !softOf(picture)?.done) return;
		// After a move from another desktop the curtain still covers it, and it is the same picture as
		// there: no ripple.
		if (Arrival.coming && !scene.shown) { scene.shown = picture; wave.jump(1); started = true; painting = 2; scene.update(); return; }
		// Under the curtain of a new theme: no ripple either, as the curtain opens on it.
		if (Desk.covered > 0 && scene.shown) {
			const old = scene.shown;
			scene.shown = picture;
			wave.jump(1);
			old.path = "";
			if (wayTo(picture.path)) Wallpaper.opening = Wallpaper.way.home ? 0 : 1;
			return;
		}
		const way = scene.shown ? wayTo(picture.path) : null;
		scene.previous = scene.shown;
		scene.shown = picture;
		if (way) {
			place(way, true);
			scene.seed = Qt.vector4d(...[1, 2, 3, 4].map(() => Math.random() * 6.28));
			scene.homeward = way.home;
			scene.heart = Qt.point(way.heart?.x ?? 0.5, way.heart?.y ?? 0.5);
			scene.close = way.close ?? 1;
			// The scene in the bubble is the same as on the wall: the new one takes over the old one's state.
			const wall = living(way.home ? scene.previous : scene.shown)?.item;
			way.home ? goesOn(way.live, wall) : goesOn(wall, way.live);
			bursting = true;
			burst.jump(way.home ? scene.whole : 0);
			if (way.home) { burst.to = 0; if (burst.moving) burst.push(-1.2); }
			else if (Water.reduced) burst.to = 1;
			else standing = true;
			return;
		}
		wave.jump(0);
		wave.to = 1;
		if (scene.previous) stirs();
	}
	Connections {
		target: Wallpaper
		function onCurrentChanged() { root.load(); }
		// The bubble it goes back into moves by itself.
		function onWayChanged() {
			const way = root.wayTo(Wallpaper.current);
			if (root.bursting && scene.homeward && way?.home) root.place(way, false);
		}
	}
	readonly property int kept: (one.path !== "" ? 1 : 0) + (two.path !== "" ? 1 : 0)
	property int keptTold: 0
	onKeptChanged: { Wallpaper.kept += kept - keptTold; keptTold = kept; }
	Component.onCompleted: { load(); Living.walls = [...Living.walls, root]; }

	// The first use of a shader makes the graphics system prepare it, and all windows wait for that. So
	// after the start each scene is drawn twice, by itself and as the ripple has it, in one hidden
	// pixel, while nothing moves.
	Loader {
		id: warm
		property int next: 0
		active: root.started && root.lively && !done && Yutori.may("scenes")
		width: 1; height: 1; z: 1
		opacity: 0.004
		readonly property bool done: next >= 2 * Living.supported.length
		onDoneChanged: Living.warmed++
		sourceComponent: LivingScene { frozen: true; layer.enabled: warm.next % 2 === 1; sceneName: Living.supported[warm.next >> 1] ?? "" }
	}
	// Each holds up drawing for a moment, so never while a panel is open.
	Timer { interval: 600; repeat: true; running: warm.active && Water.moving === 0 && Desk.panel === ""; onTriggered: warm.next++ }

	// How many springs move only this window.
	readonly property int moves: [alive, softness, film, deepness, away, wave, burst].reduce((n, s) => n + (s.moving ? 1 : 0), 0)
		+ (liveOne.item?.moving ?? 0) + (liveTwo.item?.moving ?? 0)
	property int told: 0
	onMovesChanged: { Water.behind += moves - told; told = moves; }
	Component.onDestruction: {
		Living.walls = Living.walls.filter(w => w !== root);
		Water.behind -= told;
		Wallpaper.kept -= keptTold;
		if (bursting) { Wallpaper.pouring = false; Wallpaper.opening = 1; }
	}
	Loader {
		active: Quickshell.env("ISLAND_FRAMES") === "1"
		x: 18; y: 68; z: 1
		sourceComponent: Frames { what: "wallpaper"; moving: root.moves > 0 }
	}
}
