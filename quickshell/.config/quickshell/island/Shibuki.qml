import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import qs.seseragi
import qs.seseragi.effects

// Shibuki (飛沫, the spray of a breaking wave) plays when the accent changes. A large drop falls
// from the island into the middle of the screen and bursts, and a ring carries the new colour
// outwards (seseragi/effects/Plunge.qml). Until the ring reaches the island, everything keeps the
// old colour (Theme.held). On the other screens the ring comes in from the side of the focused one.
//
// It never takes a click or a key, and its window exists only while it plays. It does not play
// with a new theme, which has its curtain, behind the lock, with reduced motion, or over a
// fullscreen window, unless the island is open over that. Then the colour just changes.
Scope {
	id: root
	readonly property bool free: Desk.ready && !Water.reduced && !Desk.curtain && Desk.covered === 0 && !Idle.away && !Idle.dark
	readonly property bool may: free && (clear(focus) || asks)
	readonly property ShellScreen focus: Quickshell.screens.find(s => Desk.isHere(s)) ?? null
	Binding { target: Theme; property: "splashes"; value: root.may }

	// The accent was chosen in the open island. The splash then plays to its end even if the island closes.
	property bool asks: false
	// Whether the island is visible on a screen, as in Bar.qml: not over a film or a game, nor in deep focus.
	// If it is open, it is visible whatever is below.
	function clear(screen: ShellScreen): bool {
		const s = screen ? Desk.on(screen) : null, ws = s ? Desk.ws[s.ws] : null;
		if (!s) return false;
		if (Desk.panel !== "" && Desk.isHere(screen)) return true;
		return s.over !== true && !Focus.on(ws?.layout ?? "")
			&& !(ws?.wins ?? []).some(w => w.x <= s.x && w.y <= s.y && w.w >= s.w && w.h >= s.h);
	}

	// The screens it plays on, and the one it fell on.
	property var wet: []
	property ShellScreen under: null
	// How many more accents were chosen while it plays.
	property int asked: 0
	readonly property bool plays: wet.length > 0
	// For the check: how often it played, and how many frames were drawn.
	property int times: 0
	property int drawn: 0

	function stop() { wet = []; under = null; Theme.held = null; Theme.splashing = false; asks = false; }
	function reached(colour: color) {
		Theme.splashing = true;
		// Once the accent itself has arrived, nothing is held back.
		Theme.held = Qt.colorEqual(colour, Theme.aim) ? null : colour;
	}
	Connections {
		target: Theme
		function onSplash() {
			// A splash that is playing gets it through onAimChanged.
			if (root.plays) return;
			// The same accent was chosen again.
			if (Qt.colorEqual(Theme.aim, Theme.goal)) { Theme.held = null; return; }
			root.asks = Desk.panel !== "";
			root.under = root.focus;
			root.wet = Quickshell.screens.filter(s => s === root.focus || root.clear(s));
			root.times++;
		}
		// Another accent on top, or the wallpaper's, which takes a moment to find.
		function onAimChanged() { if (root.plays) root.asked++; }
		function onNameChanged() { root.stop(); }
	}
	// Anything that comes in between ends it: the curtain's picture must not have the splash in it.
	onFreeChanged: if (!free) stop()
	onMayChanged: if (!may && plays && !asks) stop()
	// If the main screen is gone, nothing would report that the splash is over.
	Connections { target: Quickshell; function onScreensChanged() { if (root.plays) root.stop(); } }

	Variants {
		model: root.wet
		PanelWindow {
			id: window
			required property ShellScreen modelData
			readonly property bool main: modelData === root.under
			screen: modelData
			anchors { top: true; bottom: true; left: true; right: true }
			exclusionMode: ExclusionMode.Ignore
			WlrLayershell.layer: WlrLayer.Overlay
			WlrLayershell.namespace: "island-splash"
			WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
			color: "transparent"
			mask: Region { }
			Plunge {
				id: plunge
				anchors.fill: parent
				day: Theme.lightTheme
				bare: !window.main
				rim: Theme.aim
				home: Desk.rail ? Qt.point(24, height / 2) : Qt.point(width / 2, 24)
				// On other screens, from the edge nearest the main one.
				at: {
					if (window.main || !root.under) return Qt.point(width / 2, height / 2);
					const s = window.modelData, u = root.under, inside = (x, most) => Math.max(0, Math.min(most, x));
					return Qt.point(inside(u.x + u.width / 2 - s.x, s.width), inside(u.y + u.height / 2 - s.y, s.height));
				}
				onReached: colour => { if (window.main) root.reached(colour); }
				onDone: if (window.main) root.stop()
				readonly property int asked: root.asked
				property bool ready: false
				onAskedChanged: if (ready) press(Theme.aim)
				Component.onCompleted: { ready = true; press(Theme.aim); }
			}
			Connections { target: plunge.Window.window; function onFrameSwapped() { if (window.main) root.drawn++; } }
		}
	}

	// qs ipc -c island call splash state: for the check.
	IpcHandler {
		target: "splash"
		function state(): string {
			return JSON.stringify({
				may: root.may, plays: root.plays, screens: root.wet.length, times: root.times, drawn: root.drawn, choice: Theme.choice,
				aim: Theme.aim.toString(), worn: Theme.goal.toString()
			});
		}
	}
}
