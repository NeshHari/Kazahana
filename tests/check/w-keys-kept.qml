// A panel opened and closed again at once, 100 times, with the program busy in
// between: does it know afterwards that the keyboard has gone? And opened once
// more, does it get it? tests/check/w-keys-kept replaces @KEYBOARD@ with the
// island's own lines about the keyboard, from Bar.qml.
import Quickshell
import Quickshell.Wayland
import QtQuick

ShellRoot {
	id: root
	property int tries: 0
	property int lost: 0
	readonly property int all: 100
	readonly property bool active: everything.Window.active

	function busy(ms: int) { const end = Date.now() + ms; while (Date.now() < end); }

	PanelWindow {
		id: panel
		property bool open: false
		readonly property bool wants: open
		readonly property bool picks: false
		implicitWidth: 200; implicitHeight: 100
		color: "#1e1e2e"
		WlrLayershell.layer: WlrLayer.Overlay
@KEYBOARD@
		Item { id: everything; anchors.fill: parent; focus: true }
	}
	// Takes the keyboard for a moment, after which Qt is right again about who has it.
	PanelWindow {
		id: other
		visible: false
		implicitWidth: 20; implicitHeight: 20
		anchors.top: true
		WlrLayershell.layer: WlrLayer.Overlay
		WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
	}

	// The panel opens, and the program is busy in pieces, each queued behind the
	// events that came in during the one before. The panel closes at the start of one.
	property int piece: 0
	readonly property int at: 1 + tries % 2
	readonly property int long: 5 + (tries >> 1) % 15
	function work() { if (++piece === at) panel.open = false; busy(long); if (piece < 7) Qt.callLater(work); }
	function again() { panel.open = true; piece = 0; Qt.callLater(work); shut.start(); }
	Timer { id: start; interval: 1500; running: true; onTriggered: root.again() }
	Timer { id: shut; interval: 260; onTriggered: root.judge() }
	// On a busy machine the answer may just be late. It counts as lost if nothing has changed a second later.
	property bool late: false
	Timer { id: look; interval: 1000; onTriggered: root.judge() }
	Timer { id: took; interval: 200; onTriggered: { other.visible = false; start.interval = 200; start.start(); } }
	function judge() {
		if (active && !late) { late = true; look.start(); return; }
		const bad = active;
		if (late && !bad) console.warn("KEYS late, not lost, piece", at, "of", long);
		late = false;
		if (bad) { lost++; console.warn("KEYS believed to be here, piece", at, "of", long); }
		if (++tries === all) { console.warn("KEYS done", lost, "of", all); Qt.quit(); return; }
		if (bad) { other.visible = true; took.start(); } else again();
	}
}
