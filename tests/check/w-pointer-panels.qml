//@ pragma UseQApplication
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import qs
import qs.panels
import qs.picker
import qs.parts
import qs.seseragi

// Shows one panel at a time in a window as large as the screen, for tests/check/w-pointer-panels,
// which asks this where something is, sends a real pointer there, and reads the result.
PanelWindow {
	id: win
	WlrLayershell.layer: WlrLayer.Overlay
	WlrLayershell.namespace: "table"
	WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
	exclusionMode: ExclusionMode.Ignore
	anchors { top: true; left: true; right: true; bottom: true }
	color: Theme.base
	readonly property var panel: stage.item
	// Results that the check has signals write here, to read them.
	property var heard: []
	Loader { id: stage; x: 100; y: 60; focus: true; onLoaded: item.wants?.forceActiveFocus() }

	function all(of: Item, good: var): var {
		const out = [];
		const look = i => { if (!i.visible) return; if (good(i)) out.push(i); for (const c of i.children) look(c); };
		if (of) look(of);
		return out;
	}
	function find(good: var): Item { return all(panel, good)[0] ?? null; }
	function text(said: string): Item { return find(i => i.text === said && i.opacity > 0); }

	IpcHandler {
		target: "table"
		// Where Qt is still reading the file, the panel comes a moment later: the check waits for it.
		function put(file: string, given: string): string {
			stage.setSource(""); win.heard = [];
			Desk.panel = "";
			stage.setSource(Qt.resolvedUrl(file + ".qml"), JSON.parse(given || "{}"));
			return stage.status === Loader.Error ? "not made" : "";
		}
		// The value of any expression, as JSON.
		function ask(what: string): string { try { return JSON.stringify(eval(what)) ?? "null"; } catch (e) {
			return JSON.stringify("WRONG " + e);
		} }
		// An item's place on the screen: x, y, width, height.
		function where(what: string): string {
			try {
				const i = eval(what), a = i.mapToItem(null, 0, 0), b = i.mapToItem(null, i.width, i.height);
				return JSON.stringify([a.x, a.y, b.x - a.x, b.y - a.y]);
			} catch (e) { return JSON.stringify("WRONG " + e); }
		}
		function moving(): int { return Water.moving; }
	}
}
