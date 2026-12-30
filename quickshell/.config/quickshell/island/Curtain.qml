import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Widgets
import QtQuick
import QtQuick.Effects
import QtQuick.Shapes
import qs.seseragi
import qs.seseragi.effects
import "shelf.mjs" as Said

// What was there a moment ago, held over everything while all of it changes.
//
// Coming from another desktop: watari has taken a picture of that one, and the
// island opens under it. Then a wave runs out from the island (Plunge.qml, only its ring),
// and behind it lies the desktop below, with its windows and its bar in their places. Only
// a window that is not back by then stays in sight as its picture, which glides to the
// window once that is there, and becomes it.
//
// Another theme: as soon as it is asked for, a drop of its accent wells up where that was done
// (Wash.qml), and goes on until everything has changed: so there is no moment in which the screen
// stands still. Below it watari asks for the curtain ("curtain"). It says that nothing else moves,
// watari takes the picture and says so, and once that is on the screen the curtain says
// "there". Now watari changes everything below, and lets it go ("curtain off"). The drop
// opens, and its ring leaves behind it windows, terminals and wallpaper that are all done
// already. While it opens it can be asked for again: it stops as far as it is, and the
// picture of that is what the next one opens from.
PanelWindow {
	id: root
	// Where watari keeps the picture.
	readonly property string picture: Said.uri(Arrival.picture || Desk.runtime + "/watari/last.ppm")
	property bool held: Arrival.coming
	// The windows in the picture of this screen. They stay on top of it.
	readonly property var pieces: !Arrival.coming || !mine ? [] : Arrival.before.windows.map((w, i) => {
		const s = mine, k = root.width / s.w, l = root.height / s.h;
		return { at: i, x: (w.x - s.x) * k, y: (w.y - s.y) * l, w: w.w * k, h: w.h * l };
	})
		.filter(p => p.x < root.width && p.y < root.height && p.x + p.w > 0 && p.y + p.h > 0)
		.filter(p => !card || !(p.x < card.x + card.w && p.y < card.y + card.h && p.x + p.w > card.x && p.y + p.h > card.y))
	// What they are cut out of: the picture without the card that says which desktop is starting. Where there is none,
	// a window with the card on it does not glide, or it would take a part of the card along.
	readonly property string bare: Arrival.before.bare ? picture.replace(/[^/]*$/, "bare.ppm") : picture
	readonly property var card: {
		const c = Arrival.before.over;
		if (!c || !mine) return null;
		const k = width / mine.w, l = height / mine.h;
		return { x: (c[0] - mine.x) * k, y: (c[1] - mine.y) * l, w: c[2] * k, h: c[3] * l };
	}
	// How many of them are still seen. Each says so for itself, also one that is made anew
	// because the screen has changed: the curtain may never wait for one that is not there.
	property int flying: 0
	// Those that were not back as the picture opened, by their numbers. The others need no picture:
	// what opens shows them, and a second one over it would be the same window twice.
	property var late: []
	readonly property bool gliding: flying > 0

	readonly property bool up: drawn > 0.002 || held || gliding || wave.moving || wash.opens
	anchors { top: true; bottom: true; left: true; right: true }
	visible: up || wash.wells || ready
	// A new window of this size holds everything up for a moment, 55 ms on an NVIDIA card, and so may its end. So where
	// themes are chosen it is there before the click, empty. It comes once nothing but the wallpaper moves, and goes when the panel has gone.
	readonly property bool near: (Desk.panel === "control" || Desk.panel === "settings") && !Idle.locked && !Idle.dark
	property bool ready: false
	Timer {
		running: root.ready !== root.near && !root.up && (!root.near || Water.moving <= Water.behind)
		interval: root.near ? 300 : 1500
		onTriggered: root.ready = root.near
	}
	exclusionMode: ExclusionMode.Ignore
	WlrLayershell.layer: WlrLayer.Overlay
	WlrLayershell.namespace: "island-curtain"
	WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
	color: "transparent"
	// While windows are still on their way one can already use what is there.
	mask: Region { item: root.full ? cover : null }

	// There at once: it is what the screen shows already. It goes like a breath.
	readonly property bool full: held && still.status === Image.Ready
	readonly property real drawn: full ? 1 : going.value
	Spring { id: going; feel: root.opening ? [0.7, 0] : Water.calm; epsilon: 0.002 }
	// The only way to let go: it is on its way before `held` is off, so that not
	// one frame is without it.
	function release() {
		Arrival.lays(screen);
		if (tied) { watari.write("lifting" + Arrival.steps + "\n"); watari.flush(); }
		late = Arrival.over ? [] : Arrival.now.map((w, i) => w ? -1 : i).filter(i => i >= 0);
		if (full && worn && !Water.reduced) { going.jump(0); wash.flow(source, Theme.goal, Theme.lightTheme); }
		else { going.release(); if (full) going.from(1); wash.go(); wash.ebb(); }
		held = asked = shown = false;
	}
	// Coming from another desktop, watari stays connected until the last of the picture has
	// gone: should this hang before, watari ends it, or the picture would lie there for ever.
	property bool tied: false
	// Asked for, and there is no picture yet.
	property bool asked: false
	property bool stands: false
	// What is on the screen now has to be in the picture, and what still flows to its place in the control
	// centre has to be there: the picture would show it on its way, and what opens would show it arrived.
	property bool calm: false
	function stand() {
		turn.stop();
		// It is asked by another watari now, at another door.
		tied = calm = false;
		if (up) { going.hold(); wash.stop(); }
		asked = true;
		standing.interval = up ? 34 : 0;
		standing.restart(); enough.restart();
	}
	function settle() { if (asked && calm && (!Desk.pours || !enough.running)) stands = true; }
	Timer { id: standing; onTriggered: { root.calm = true; root.settle(); } }
	// Whoever goes on and on in there with the arrows is not waited for.
	Timer { id: enough; interval: 400 / Math.max(0.05, Water.speed); onTriggered: root.settle() }

	// Where the new theme was asked for. The drop is on that screen only: on the others the ring comes in from
	// the side of it.
	property point source: island
	readonly property point island: Desk.rail ? Qt.point(24, high / 2) : Qt.point(wide / 2, 24)
	// Until it is on the screen this window does not know how large it will be.
	readonly property real wide: screen?.width ?? width
	readonly property real high: screen?.height ?? height
	Connections {
		target: Theme
		function onWells(name, place) {
			if (!name) { wash.ebb(); return; }
			const s = root.screen, u = Quickshell.screens.find(o => Desk.isHere(o)) ?? s, inside = (x, most) => Math.max(0, Math.min(most, x));
			root.source = u === s ? place ?? root.island
				: Qt.point(inside(u.x + u.width / 2 - s.x, s.width), inside(u.y + u.height / 2 - s.y, s.height));
			if (u === s && !Idle.away && !Idle.dark) wash.well(root.source, Theme.accentOf(name), !!Theme.about(name).light || Theme.lightTheme);
		}
	}
	// It was asked for, and never came.
	Timer { running: wash.wells && !root.asked && !root.held; interval: 4000 * Arrival.slow; onTriggered: wash.ebb() }
	// The picture is one of this desktop, below another theme.
	property bool worn: false
	// Under the same name it is another picture now.
	property bool renewing: false
	function take(w: real, h: real) {
		renewing = true; quick = !up; worn = true;
		size = [w, h]; screens = [];
		shown = opening = false;
		held = true;
		renewing = asked = false;
	}
	// It opens, rather than fades.
	property bool opening: false
	// Desk.covered, for whoever needs to know that the desktop is seen.
	property bool counted: false
	function count() { if (up !== counted) { counted = up; Desk.covered += up ? 1 : -1; } }
	onUpChanged: { count(); if (!up) tied = false; }
	Component.onCompleted: count()
	Component.onDestruction: if (counted) Desk.covered--

	// Only the picture is drawn. A colour fading under it would show through while
	// both are half there, and the whole screen would dip towards it.
	Item { id: cover; anchors.fill: parent }
	// Read beside everything else, so that the drop goes on; over a picture that is there already it has to
	// take that one's place at once.
	property bool quick: false
	component Picture: Image {
		source: root.picture
		sourceClipRect: root.part
		asynchronous: root.quick
		smooth: true
	}
	// The picture covers every screen, as fine as the finest; this one shows its own part.
	// How fine that is follows from its size: Qt knows a screen's scale only as a whole number.
	property var size: Arrival.before.size ?? null
	// The screens as they were in it; none, and they are as now.
	property var screens: Arrival.before.screens
	readonly property var laid: screens.length ? screens : Quickshell.screens.map(s => ({ x: s.x, y: s.y, w: s.width, h: s.height }))
	// Null while its screen goes, until this window goes with it.
	readonly property var mine: !screen ? null
		: laid.find(s => s.x === screen.x && s.y === screen.y) ?? laid[Quickshell.screens.indexOf(screen)] ?? laid[0]
	readonly property rect part: {
		if (!size || !mine) return Qt.rect(0, 0, 0, 0);
		const least = (at) => Math.min(...laid.map(s => s[at])), most = (at, far) => Math.max(...laid.map(s => s[at] + s[far]));
		const k = size[0] / (most("x", "w") - least("x")), l = size[1] / (most("y", "h") - least("y"));
		return Qt.rect(
			Math.round((mine.x - least("x")) * k), Math.round((mine.y - least("y")) * l), Math.round(mine.w * k), Math.round(mine.h * l)
		);
	}
	// Dot on dot: 1280 dots at a scale of 1.5 are not a whole number of units.
	function exact(dots: real, units: real): real { const u = dots / devicePixelRatio; return Math.abs(u - units) < 1 ? u : units; }
	readonly property real across: exact(part.width, width)
	readonly property real down: exact(part.height, height)
	// Below the picture of everything: that has the card on it, and goes as a whole.
	Repeater {
		model: root.pieces
		ClippingRectangle {
			id: piece
			required property var modelData
			readonly property bool waited: root.late.includes(modelData.at)
			readonly property var goal: waited ? Arrival.now[modelData.at] ?? null : null
			// Where that is. Of a tile niri says it only nearly (watari/src/wm.rs, niri_near).
			readonly property var place: goal?.w > 1 ? goal
				: goal?.near ?? ({ x: modelData.x + root.screen.x, y: modelData.y + root.screen.y, w: modelData.w, h: modelData.h })
			// Its window is there and this lies on it, or it did not come.
			readonly property bool done: waited && (goal !== null || Arrival.over)
			x: left.value; y: up.value
			width: Math.max(1, wide.value); height: Math.max(1, high.value)
			radius: 8
			color: "transparent"
			opacity: seen.value
			visible: waited && opacity > 0.002
			// Once it has arrived it goes with its window, wherever that is moved.
			Spring { id: left; to: piece.place.x - root.screen.x; feel: Water.calm }
			Spring { id: up; to: piece.place.y - root.screen.y; feel: Water.calm }
			Spring { id: wide; to: piece.place.w; feel: Water.calm }
			Spring { id: high; to: piece.place.h; feel: Water.calm }
			Spring { id: seen; to: piece.done ? 0 : 1; feel: Water.calm; epsilon: 0.002 }
			readonly property bool here: waited && (!done || seen.value > 0.002)
			property bool told: false
			function tell(now: bool) { if (now !== told) { told = now; root.flying += now ? 1 : -1; Arrival.flying += now ? 1 : -1; } }
			onHereChanged: tell(here)
			Component.onCompleted: tell(here)
			Component.onDestruction: tell(false)
			Picture {
				source: root.bare
				readonly property real across: piece.width / piece.modelData.w
				readonly property real down: piece.height / piece.modelData.h
				x: -piece.modelData.x * across; y: -piece.modelData.y * down
				width: root.across * across; height: root.down * down
				// All of them share one picture in memory.
				cache: true
			}
		}
	}

	Picture {
		id: still
		width: root.across; height: root.down
		source: (root.held || root.drawn > 0 || wash.opens) && !root.renewing ? root.picture : ""
		cache: false
		opacity: root.opening ? 1 : root.drawn
		// Drawn by the opening then.
		visible: !root.opening && !wash.opens
		// It has the drop in it from now on.
		onStatusChanged: if (status === Image.Ready && root.worn && root.held) wash.hold()
	}

	// The hole in it that grows from the island. Its edge is soft, so it is drawn
	// in small.
	Loader {
		width: root.across; height: root.down
		active: root.opening && root.up
		sourceComponent: MultiEffect {
			source: still
			maskEnabled: true
			maskInverted: true
			maskSource: hole
			// As soft as it is drawn; without these it is cut out along one line.
			maskThresholdMin: 0.5
			maskSpreadAtMin: 1
			Item {
				id: hole
				width: root.width; height: root.height
				visible: false
				layer.enabled: true
				layer.smooth: true
				layer.textureSize: Qt.size(480, Math.max(1, Math.round(480 * height / Math.max(1, width))))
				Shape {
					id: disc
					readonly property point from: Desk.rail ? Qt.point(24, root.height / 2) : Qt.point(root.width / 2, 24)
					// Past the farthest corner, with its edge.
					readonly property real most: 1.3 * Math.hypot(
						Math.max(from.x, root.width - from.x), Math.max(from.y, root.height - from.y)
					)
					readonly property real far: most * (1 - root.drawn)
					width: 2 * most; height: 2 * most
					x: from.x - most; y: from.y - most
					ShapePath {
						strokeWidth: -1
						fillGradient: RadialGradient {
							centerX: disc.most; centerY: disc.most; focalX: centerX; focalY: centerY
							centerRadius: Math.max(1, disc.far)
							GradientStop { position: 0; color: "white" }
							GradientStop { position: 0.78; color: "white" }
							GradientStop { position: 1; color: "transparent" }
						}
						PathRectangle { width: disc.width; height: disc.height }
					}
				}
			}
		}
	}

	// The drop of a new theme and its ring.
	Wash { id: wash; width: root.exact(root.part.width, root.wide); height: root.exact(root.part.height, root.high); before: still; rim: Theme.goal }

	// The wave the new desktop comes with. It lies on everything, and there is nothing of it before and after.
	Plunge {
		id: wave
		anchors.fill: parent
		bare: true; day: Theme.lightTheme; rim: Theme.goal; dye: Theme.goal
		at: root.island
		home: at
		// It has touched down: now the picture opens behind it.
		onReached: { root.opening = !Water.reduced; root.release(); Arrival.open(); }
	}

	// Tell watari once it is on the screen: only then does it change anything, or
	// take away its own picture over a desktop that begins.
	property bool shown: false
	Connections {
		target: cover.Window.window
		enabled: root.full && !root.shown
		// With a drop on it, a frame from before the picture may be on its way still.
		function onFrameSwapped() { if (++root.swaps > (root.worn ? 1 : 0)) root.shown = true; }
	}
	property int swaps: 0
	onFullChanged: swaps = 0
	// It stands still, so there may be one frame only, before anybody listens.
	FrameAnimation { running: root.full && !root.shown; onTriggered: cover.Window.window?.update() }
	Socket {
		path: Desk.runtime + "/watari/curtain.sock"
		connected: root.shown || root.stands || root.tied
		parser: SplitParser {
			onRead: said => { const word = said.split(" "); if (word[0] === "picture") root.take(Number(word[1]), Number(word[2])); }
		}
		// Nobody waits for it when it was asked for by hand.
		onError: {}
		id: watari
	}
	onShownChanged: {
		if (shown) { Desk.stood(screen); Arrival.lays(screen); }
		if (shown && stands) { watari.write("there\n"); watari.flush(); }
		else if (shown) tied = true;
	}

	// Arrived: lift it as soon as there is a desktop below, which is so once the wallpaper has
	// been handed to the screen (Backdrop.qml), and the windows are in their places. One that takes long need not be
	// back (Arrival.whole); its picture waits for it.
	readonly property bool arrived: Arrival.coming && held && !Desk.curtain && (shown || still.status === Image.Error) && Arrival.ready && Arrival.whole
	onArrivedChanged: if (arrived) Qt.callLater(() => { if (arrived) wave.land(Theme.goal); })
	// Never more than this, whatever happens.
	Timer { running: root.held || root.asked; interval: 6000 * Arrival.slow; onTriggered: root.release() }
	Connections {
		target: Desk
		function onPoursChanged() { root.settle(); }
		function onCurtainChanged() {
			if (Desk.curtain) root.stand();
			else { root.stands = false; if (root.held) { Theme.awaited = Theme.dressing; turn.begin(); } else root.release(); }
		}
	}
	// The island has to be in its new colours, and the new wallpaper has to be read; not for ever. Then two
	// frames more, so that what lies below has drawn them before anything of it is seen.
	FrameAnimation {
		id: turn
		property int done: 0
		property double since: 0
		function begin() { done = 0; since = Date.now(); start(); }
		onTriggered: {
			if ((Theme.dressing || Wallpaper.pending > 0) && Date.now() - since < 600) { done = 0; return; }
			if (++done <= 2) return;
			stop();
			root.release();
		}
	}
}
