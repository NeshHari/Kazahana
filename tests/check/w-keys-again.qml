// A panel closed and opened again at once, 64 times, with the program busy in
// between: does Qt still give it the keys? tests/check/w-keys-again replaces
// @KEYBOARD@ with the island's own lines about the keyboard, from Bar.qml.
import Quickshell
import Quickshell.Wayland
import QtQuick

ShellRoot {
	id: root
	property int tries: 0
	property int late: 0
	property int lost: 0
	readonly property int all: 64
	readonly property bool active: everything.Window.active

	function busy(ms: int) { const end = Date.now() + ms; while (Date.now() < end); }

	PanelWindow {
		id: panel
		property bool open: true
		readonly property bool wants: open
		readonly property bool picks: false
		implicitWidth: 200; implicitHeight: 100
		color: "#1e1e2e"
		WlrLayershell.layer: WlrLayer.Overlay
@KEYBOARD@
		Item { id: everything; anchors.fill: parent; focus: true }
	}

	// The panel closes, and the program is busy in pieces, each queued behind the
	// events that came in during the one before. At the start of the first or the
	// second piece the panel opens again. So Qt reads "focus gone" just before
	// that, and handles it only after the panel has asked again.
	property int piece: 0
	readonly property int at: 1 + tries % 2
	readonly property int long: 6 + 2 * ((tries >> 1) % 8)
	Timer { id: start; interval: 1500; running: true; onTriggered: root.again() }
	function work() { if (++piece === at) panel.open = true; busy(long); if (piece < 5) Qt.callLater(work); }
	Timer { id: look; interval: 330; onTriggered: root.judge() }
	Timer { id: mend; interval: 300; onTriggered: { panel.open = true; start.interval = 300; start.start(); } }

	function again() {
		if (!active) { if (++late > 20) { console.warn("KEYS never came"); Qt.quit(); } mend.start(); panel.open = false; return; }
		panel.open = false; piece = 0; Qt.callLater(work); look.start();
	}
	function judge() {
		const bad = !active;
		if (bad) { lost++; console.warn("KEYS lost, piece", at, "of", long); }
		if (++tries === all) { console.warn("KEYS done", lost, "of", all); Qt.quit(); return; }
		if (bad) { panel.open = false; mend.start(); } else again();
	}
}
